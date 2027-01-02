//! The guides in a player's own game: which are there, the open one, and going from page to page. `GuideNavigation`,
//! `GuideScreen` and `GuideSearchScreen` where they reach outside themselves.
use super::aside::{self, Wish};
use super::brush::WRITTEN;
use super::field::Field;
use super::found;
use super::frame::Cuts;
use super::game::Real;
use super::history::History;
use super::hotkey::{self, Hotkey};
use super::letters::{Letters, Measure};
use super::load::{self, Guides, Where};
use super::nav::Nav;
use super::paint::Around;
use super::recipes::Book;
use super::screen::{self, Act, Here, Open, Part, SEARCH, Shown, View, Way, Window};
use super::show::Frame;
use super::stage::Shapes;
use crate::engine;
use crate::guides::{Guide, Page};
use crate::layout::tree::{Anchor, Document, Link};
use crate::page::compile::compile;
use crate::page::game::Game;
use crate::page::ids;
use crate::search::index::Search;
use crate::writers::{self, Options};
use crate::{ID, config_file, config_page, item, settings, spoken};
use mod_api::{
    ClientHost, ConfigPath, Flow, Identifier, ItemTooltipEvent, ScreenCharTypedPreEvent,
    ScreenKeyPressedPreEvent, ScreenMouseButtonPressedPreEvent, ScreenMouseButtonReleasedPreEvent,
    ScreenMouseDraggedPreEvent, ScreenMouseScrolledPreEvent, ScreenRenderPostEvent, SoundPlay,
};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, LockResult, Mutex, MutexGuard, PoisonError, RwLock};

/// Two clicks within this many thousandths of a second are a double one.
const DOUBLE: u64 = 250;

#[derive(Default)]
pub struct Ui {
    /// On its own, because the game asks for a guide's name while something of ours is being drawn.
    guides: RwLock<Arc<Guides>>,
    state: Mutex<State>,
    hotkey: Mutex<Hotkey>,
}

/// The pictures of the open page.
#[derive(Default)]
struct Pictures {
    /// Where each is among the files of the game.
    known: HashMap<String, Option<Identifier>>,
    /// Those from the folder of somebody who writes the guide. The game takes them before the next frame.
    wanted: Vec<(String, Vec<u8>)>,
    made: Vec<Identifier>,
    /// Of a page before this one.
    old: Vec<Identifier>,
}

impl Pictures {
    /// `releaseUsedTextures`.
    fn forget(&mut self) {
        self.known.clear();
        self.wanted.clear();
        self.old.append(&mut self.made);
    }

    fn find(
        &mut self,
        id: &str,
        find: impl FnOnce() -> Option<(Where, Vec<u8>)>,
    ) -> Option<Identifier> {
        if let Some(known) = self.known.get(id) {
            return known.clone();
        }
        let found = match find() {
            Some((Where::Game(file), _)) => Some(file),
            Some((Where::Folder, bytes)) => {
                self.wanted.push((id.to_owned(), bytes));
                None
            }
            None => None,
        };
        self.known.insert(id.to_owned(), found.clone());
        found
    }

    fn work(&mut self, host: &mut dyn ClientHost) {
        for id in self.old.drain(..) {
            if let Err(why) = host.free_dynamic_texture(&id) {
                say!("[guideme] the picture {id} wasn't let go: {why:?}");
            }
        }
        for (name, bytes) in std::mem::take(&mut self.wanted) {
            let made = engine::ask(host, move |engine| engine.picture(&bytes)).flatten();
            let id = format!(
                "guideme:{WRITTEN}{}/{}",
                ids::namespace(&name),
                ids::path(&name)
            );
            let (Some((wide, high, dots)), Ok(id)) = (made, Identifier::parse(&id)) else {
                say!("[guideme] Failed to read image {name}");
                continue;
            };
            if let Err(why) = host.create_dynamic_texture(&id, wide, high, &dots) {
                say!("[guideme] Failed to read image {name}: {why:?}");
                continue;
            }
            self.made.push(id.clone());
            self.known.insert(name, Some(id));
        }
    }
}

#[derive(Default)]
struct State {
    /// The guides were read since the game's files last changed.
    read: bool,
    /// What somebody who writes guides asked for. None until it was read.
    options: Option<Options>,
    /// That was done at the first title screen.
    started: bool,
    book: Arc<Book>,
    /// The recipes as long as there is no world.
    fallback: Arc<Book>,
    histories: HashMap<Arc<str>, History>,
    open: Option<Open>,
    /// The guide goes back to the game when it is closed, and not to the screen it was opened over.
    lost: bool,
    /// The screen it was opened over, when Horizon had to close that and it opens again afterwards.
    under: Under,
    letters: Letters,
    search: Search,
    shapes: RefCell<Shapes>,
    pictures: RefCell<Pictures>,
    /// The box round a tooltip.
    frame: [Cuts; 2],
    behind: Cuts,
    /// Nobody has used the list at the left since the game was started.
    used: bool,
    /// What the player asked for, done before the next frame: input may only look.
    asked: Vec<Act>,
    clicked: Option<(u64, i32)>,
    focused_at: u64,
}

/// What is behind a lock, also when somebody fell over while they had it.
fn lock<T>(got: LockResult<MutexGuard<'_, T>>) -> MutexGuard<'_, T> {
    got.unwrap_or_else(PoisonError::into_inner)
}

fn is_open(host: &dyn ClientHost) -> bool {
    host.mod_screen() == Some(ID)
}

fn window(host: &dyn ClientHost) -> Window {
    Window {
        size: host
            .window_size()
            .unwrap_or_default()
            .map(|side| side as i32),
        scale: host.gui_scale().map_or(1, |scale| scale as i32),
    }
}

fn sound(host: &dyn ClientHost, act: &Act) -> bool {
    let name = match act {
        Act::ClickSound => "minecraft:ui.button.click",
        Act::PageSound => "guideme:guide.click",
        _ => return false,
    };
    host.play_local_sound(&SoundPlay::ui(name).with_volume(0.25), 0);
    true
}

/// `getExternalSourceName`: which mod or pack a page comes from, when it isn't the guide's own.
fn source(host: &dyn ClientHost, guide: &Guide, page: &Page) -> Option<String> {
    let own = ids::namespace(&guide.id);
    let pack = page.pack.as_str();
    if let Some(id) = pack
        .strip_prefix("mod:")
        .or_else(|| pack.strip_prefix("mod/"))
    {
        if id == own {
            return None;
        }
        let mods = host.mods();
        return mods.get(id).map(|_| mods.display_name(id).to_owned());
    }
    if pack == own {
        return None;
    }
    let pack = pack.to_owned();
    engine::ask(host, move |engine| engine.pack_told(&pack)).flatten()
}

impl Ui {
    pub fn guides(&self) -> Arc<Guides> {
        self.guides
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// The game's files changed.
    pub fn stale(&self) {
        lock(self.state.lock()).read = false;
    }

    /// Reads the guides when that has to be done.
    pub fn read(&self, host: &dyn ClientHost) {
        let mut state = lock(self.state.lock());
        if state.read {
            return;
        }
        state.read = true;
        let none = Options::default();
        let state = &mut *state;
        let options = state.options.as_ref().unwrap_or(&none);
        let guides = Guides::read(
            host,
            &crate::api::guides(),
            settings::now().ignore_translated,
            options,
        );
        *self.guides.write().unwrap_or_else(PoisonError::into_inner) = Arc::new(guides);
        state.frame = Cuts::read(host);
        state.behind = Cuts::behind(host);
        state.letters.forget();
        state.shapes.get_mut().forget();
        state.pictures.get_mut().forget();
        // An open guide keeps the pages it had, as in the original.
        if let Some(open) = &mut state.open {
            open.forget();
        }
    }

    /// The world's recipes came, or went.
    pub fn recipes(&self, book: Book) {
        lock(self.state.lock()).book = Arc::new(book);
    }

    pub fn left(&self) {
        let mut state = lock(self.state.lock());
        state.book = state.fallback.clone();
    }

    /// `GuideOnStartup`, at the first title screen.
    fn start(&self, host: &mut dyn ClientHost) {
        let options = {
            let mut state = lock(self.state.lock());
            if state.options.is_none() {
                // The game only gives its files of settings once it runs.
                let file =
                    ConfigPath::new(writers::FILE).and_then(|path| host.config_files().read(&path));
                let options = Options::read(&String::from_utf8_lossy(&file.unwrap_or_default()));
                state.read &= options.is_empty();
                state.options = Some(options);
            }
            if state.started || host.current_screen().is_none_or(|open| open.id != "title") {
                return;
            }
            state.started = true;
            state.options.clone().unwrap_or_default()
        };
        let (checked, shown) = (options.checked(), options.shown());
        if checked.is_empty() && shown.is_none() {
            return;
        }
        self.read(host);
        let guides = self.guides();
        let book = Arc::new(Book::without_world(host));
        {
            let mut state = lock(self.state.lock());
            (state.book, state.fallback) = (book.clone(), book.clone());
        }
        for id in checked {
            let id = match id {
                Ok(id) => id,
                Err(why) => {
                    say!("[guideme] Cannot validate a guide: {why:?}");
                    continue;
                }
            };
            let Some(guide) = guides.get(&id) else {
                say!("[guideme] Cannot validate guide '{id}' since it does not exist.");
                continue;
            };
            for page in guides
                .live
                .get(&*id)
                .into_iter()
                .flat_map(|live| live.own.keys())
            {
                say!("[guideme] Compiling {page}");
                put_together(host, &guides, &book, guide, &Anchor::page(page.clone()));
            }
        }
        match shown {
            None => {}
            Some(Err(why)) => say!("[guideme] Cannot show a guide: {why:?}"),
            Some(Ok((id, anchor))) => match guides.get(&id) {
                None => say!("[guideme] Cannot show guide '{id}' since it does not exist."),
                Some(guide) => {
                    let anchor = anchor.unwrap_or_else(|| Anchor::page(guide.start.clone()));
                    self.open(host, guide, Some(anchor));
                }
            },
        }
    }

    /// `openGuideAtPreviousPage`, or `openGuideAtAnchor` when there is one.
    pub fn open(&self, host: &mut dyn ClientHost, guide: &Arc<Guide>, anchor: Option<Anchor>) {
        let guides = self.guides();
        let mut state = lock(self.state.lock());
        let anchor = anchor.unwrap_or_else(|| {
            let last = state.histories.get(&guide.id).and_then(History::current);
            last.cloned()
                .unwrap_or_else(|| Anchor::page(guide.start.clone()))
        });
        state.go(host, &guides, guide, anchor);
    }

    /// `GuideMEClientProxy.openGuide`. Whether the guide opened.
    pub fn open_by_name(
        &self,
        host: &mut dyn ClientHost,
        guide: &str,
        anchor: Option<Anchor>,
    ) -> bool {
        // The item can be used before the first tick after the game's files changed.
        self.read(host);
        let Some(guide) = self.guides().all.get(guide).cloned() else {
            if let Err(error) = host.show_action_bar(item::unknown(guide)) {
                say!("[guideme] the player wasn't told: {error:?}");
            }
            return false;
        };
        self.open(host, &guide, anchor);
        is_open(host)
    }

    /// Twenty times a second.
    pub fn tick(&self, host: &mut dyn ClientHost) {
        if load::current_language(host) != self.guides().language {
            self.stale();
        }
        self.start(host);
        if let Some((guides, changed)) = self.guides().changed(host) {
            let guides = Arc::new(guides);
            *self.guides.write().unwrap_or_else(PoisonError::into_inner) = guides.clone();
            lock(self.state.lock()).renew(host, &guides, &changed);
        }
        lock(self.hotkey.lock()).tick();
        let mut state = lock(self.state.lock());
        state.search.work();
        if state.open.is_some() && state.under.aside && !aside::wish(host, Wish::Look) {
            std::mem::take(&mut state.under).forget(host);
            host.mod_screen_close(ID);
            state.closed(host);
        }
        let State {
            open: Some(open),
            letters,
            histories,
            ..
        } = &mut *state
        else {
            return;
        };
        let measure = Measure { host, letters };
        if let Some(history) = histories.get(&open.guide.id) {
            open.tick(here(&measure, history));
        }
    }

    /// Before each frame: what the player asked for.
    pub fn frame(&self, host: &mut dyn ClientHost) {
        self.read(host);
        let guides = self.guides();
        let mut state = lock(self.state.lock());
        if state.open.is_some() && !is_open(host) {
            state.closed(host);
        }
        for act in std::mem::take(&mut state.asked) {
            state.act(host, &guides, act);
        }
        state.resize(host);
        state.pictures.get_mut().work(host);
        let mut hotkey = lock(self.hotkey.lock());
        if let Some((guide, anchor)) = hotkey.frame(host.millis())
            && let Some(guide) = guides.all.get(&guide)
        {
            // The hints of items are asked for again in there.
            drop(hotkey);
            state.go(host, &guides, guide, anchor);
            hotkey = lock(self.hotkey.lock());
        }
        let open = state.open.as_ref();
        hotkey.shown =
            open.and_then(|open| Some((open.guide.id.clone(), open.shown()?.page.id.clone())));
    }

    /// Under an item's name: that its page can be opened from here.
    pub fn tooltip(&self, host: &dyn ClientHost, event: &mut ItemTooltipEvent<'_>) {
        let guides = self.guides();
        let real = Real {
            host,
            quiet: true,
            book: Arc::default(),
        };
        let line = lock(self.hotkey.lock()).line(host, &guides, &real, event.stack);
        if let Some(line) = line {
            event
                .lines
                .insert(event.lines.len().min(1), (line, u32::MAX));
        }
    }

    // The mouse and the keys.

    /// Lets the open guide take an input. `take` says whether it did.
    fn with(
        &self,
        host: &dyn ClientHost,
        take: impl FnOnce(&mut Open, Here<'_>, &mut Vec<Act>) -> bool,
    ) -> Flow {
        // The question about a link takes everything itself.
        if !is_open(host) || spoken::is_asking() {
            return Flow::Continue;
        }
        let mut state = lock(self.state.lock());
        let State {
            open: Some(open),
            letters,
            histories,
            asked,
            focused_at,
            ..
        } = &mut *state
        else {
            return Flow::Continue;
        };
        let Some(history) = histories.get(&open.guide.id) else {
            return Flow::Continue;
        };
        let measure = Measure { host, letters };
        let (focus, words) = (open.focus, open.words().map(str::to_owned));
        let mut acts = Vec::new();
        let taken = take(open, here(&measure, history), &mut acts);
        if open.focus != focus {
            *focused_at = host.millis();
        }
        if open.words() != words.as_deref() {
            acts.push(Act::Typed);
        }
        asked.extend(acts.into_iter().filter(|act| !sound(host, act)));
        if taken { Flow::Cancel } else { Flow::Continue }
    }

    pub fn press(
        &self,
        host: &dyn ClientHost,
        event: &ScreenMouseButtonPressedPreEvent<'_>,
    ) -> Flow {
        let now = host.millis();
        let last = if is_open(host) {
            lock(self.state.lock()).clicked.replace((now, event.button))
        } else {
            None
        };
        let double = last.is_some_and(|(at, button)| button == event.button && now - at < DOUBLE);
        self.with(host, |open, here, acts| {
            let shift = event.modifiers & 1 != 0;
            acts.extend(open.press(event.screen.mouse, event.button, double, shift, here));
            true
        })
    }

    pub fn release(
        &self,
        host: &dyn ClientHost,
        event: &ScreenMouseButtonReleasedPreEvent<'_>,
    ) -> Flow {
        self.with(host, |open, _, _| {
            open.release(event.button);
            true
        })
    }

    pub fn drag(&self, host: &dyn ClientHost, event: &ScreenMouseDraggedPreEvent<'_>) -> Flow {
        self.with(host, |open, here, _| {
            open.drag(event.screen.mouse, event.delta, event.button, here.metrics);
            true
        })
    }

    pub fn wheel(&self, host: &dyn ClientHost, event: &ScreenMouseScrolledPreEvent<'_>) -> Flow {
        self.with(host, |open, _, _| {
            open.wheel(event.screen.mouse, event.scroll[1]);
            true
        })
    }

    /// Escape is left to the game, which closes the screen.
    pub fn key(&self, host: &dyn ClientHost, event: &ScreenKeyPressedPreEvent<'_>) -> Flow {
        self.with(host, |open, here, acts| {
            let key = event.key.trim_start_matches("key.keyboard.");
            let (shift, control) = (event.modifiers & 1 != 0, event.modifiers & 2 != 0);
            let alt = event.modifiers & 4 != 0;
            if key == "escape" {
                return false;
            }
            if open.focus == Some(Part::Field)
                && let Some(field) = open.field_mut()
                && field.key(host, key, [shift, control, alt], here.metrics)
            {
                return true;
            }
            if matches!(key, "enter" | "keypad.enter" | "space")
                && let Some(pressed) = open.enter()
            {
                acts.extend(pressed);
                return true;
            }
            match key {
                "tab" => open.tab(!shift),
                "up" => open.arrow(Way::Up),
                "down" => open.arrow(Way::Down),
                "left" => open.arrow(Way::Left),
                "right" => open.arrow(Way::Right),
                // Letters come once more as text.
                _ => return open.focus == Some(Part::Field),
            }
            true
        })
    }

    pub fn typed(&self, host: &dyn ClientHost, event: &ScreenCharTypedPreEvent<'_>) -> Flow {
        self.with(host, |open, here, _| {
            let typing = open.focus == Some(Part::Field);
            if typing && let Some(field) = open.field_mut() {
                field.typed(event.c, here.metrics);
            }
            typing
        })
    }

    pub fn draw(&self, host: &dyn ClientHost, event: &mut ScreenRenderPostEvent<'_>) {
        if !is_open(host) {
            return;
        }
        let guides = self.guides();
        let mut state = lock(self.state.lock());
        let State {
            open: Some(open),
            letters,
            shapes,
            histories,
            pictures,
            frame,
            behind,
            used,
            focused_at,
            ..
        } = &mut *state
        else {
            return;
        };
        let Some(history) = histories.get(&open.guide.id) else {
            return;
        };
        let [width, height] = event.draw.size();
        event.draw.blur_behind();
        if spoken::is_asking() {
            open.missed(event.screen.mouse);
            return;
        }
        event
            .draw
            .draw_menu_background([0.0, 0.0, width, height], host.local_player().is_some());
        let guide = open.guide.clone();
        let picture = |id: &str| {
            pictures
                .borrow_mut()
                .find(id, || guides.files(host, &guide).found(id))
        };
        let measure = Measure { host, letters };
        let here = here(&measure, history);
        let mut untouched = !*used;
        let frame = Frame {
            around: Around {
                host,
                shapes,
                metrics: &measure,
                picture: &picture,
                now: host.millis(),
                mouse: None,
                frame,
                behind,
                debug: here.settings.debug,
            },
            here,
            mouse: event.screen.mouse,
            untouched: &mut untouched,
            focused_at: *focused_at,
        };
        open.draw(&mut *event.draw, frame);
        *used = !untouched;
    }
}

fn here<'a>(measure: &'a Measure<'_>, history: &'a History) -> Here<'a> {
    Here {
        metrics: measure,
        settings: settings::now(),
        history,
        keyboard: spoken::was_keyboard(),
    }
}

impl State {
    fn act(&mut self, host: &mut dyn ClientHost, guides: &Arc<Guides>, act: Act) {
        let Some(open) = &self.open else { return };
        let guide = open.guide.clone();
        match act {
            Act::ClickSound | Act::PageSound => {}
            Act::Go(anchor) | Act::Follow(Link::Page(anchor)) if open.is_search() => {
                self.found(host, guides, &guide, anchor);
            }
            Act::Go(anchor) | Act::Follow(Link::Page(anchor)) => {
                self.go(host, guides, &guide, anchor);
            }
            Act::History { forward } => {
                let history = self.histories.get_mut(&guide.id);
                if let Some(anchor) = history.and_then(|history| history.go(forward)) {
                    self.go(host, guides, &guide, anchor);
                }
            }
            Act::Follow(Link::Outside(address)) => {
                if host.open_url(&address) {
                    spoken::link(Some(address));
                } else {
                    say!("[guideme] can't open {address}");
                }
            }
            Act::Follow(Link::Command { command, close }) => self.send(host, &command, close),
            Act::Follow(Link::Dead) => {}
            Act::Close => {
                host.mod_screen_close(ID);
                self.closed(host);
            }
            Act::ToggleWidth => self.toggle_width(host),
            Act::Typed => self.search(host, guides),
        }
    }

    /// The guide's screen is gone.
    fn closed(&mut self, host: &mut dyn ClientHost) {
        let mouse = self.open.take().and_then(|open| open.mouse());
        self.asked.clear();
        spoken::link(None);
        self.shapes.get_mut().forget();
        self.pictures.get_mut().forget();
        // What stood under it comes back by itself, but the original has forgotten it by now.
        hotkey::set_over_inventory(false);
        let under = std::mem::take(&mut self.under);
        if std::mem::take(&mut self.lost) {
            if host.current_screen().is_some() {
                host.close_screen();
            }
            under.forget(host);
        } else if host.current_screen().is_none() {
            under.open(host);
            keep_mouse(host, mouse);
        } else {
            under.forget(host);
        }
    }

    /// `GuideNavigation.navigateTo`.
    fn go(
        &mut self,
        host: &mut dyn ClientHost,
        guides: &Arc<Guides>,
        guide: &Arc<Guide>,
        anchor: Anchor,
    ) {
        if &*anchor.page == SEARCH {
            self.open_search(host, guides, guide, anchor);
            return;
        }
        let showing = is_open(host)
            .then_some(self.open.as_mut())
            .flatten()
            .filter(|open| Arc::ptr_eq(&open.guide, guide));
        let Some((open, shown)) = showing.and_then(|open| {
            let page = open.shown()?.page.id.clone();
            Some((open, page))
        }) else {
            self.open_page(host, guides, guide, anchor);
            return;
        };
        let history = self.histories.entry(guide.id.clone()).or_default();
        if shown == anchor.page {
            if anchor.place.is_none() {
                open.bar.scroll_to(0);
            } else {
                history.push(anchor.clone());
            }
            if let Some(shown) = open.shown_mut() {
                shown.wanted = anchor.place;
            }
            return;
        }
        let Some((page, mut document)) = put_together(host, guides, &self.book, guide, &anchor)
        else {
            return;
        };
        history.push(anchor.clone());
        self.shapes.get_mut().forget();
        self.pictures.get_mut().forget();
        let title = screen::take_title(&mut document);
        let source = source(host, guide, &page);
        let measure = Measure {
            host,
            letters: &self.letters,
        };
        open.show(page, title, document, source, &measure);
        open.bar.scroll_to(0);
        if let Some(shown) = open.shown_mut() {
            shown.wanted = anchor.place;
        }
    }

    /// The open guide, when its pages changed on the computer.
    fn renew(
        &mut self,
        host: &mut dyn ClientHost,
        guides: &Arc<Guides>,
        changed: &HashMap<Arc<str>, HashSet<String>>,
    ) {
        let Some(open) = &mut self.open else { return };
        let (Some(pages), Some(guide)) = (changed.get(&open.guide.id), guides.get(&open.guide.id))
        else {
            return;
        };
        open.guide = guide.clone();
        let game = real(host, &self.book);
        let Some(shown) = open.shown_mut() else {
            return;
        };
        shown
            .nav
            .renew(&guide.navigation.roots, &|icon| game.icon(icon));
        let id = shown.page.id.clone();
        if !pages.contains(&*id) {
            return;
        }
        // `reloadPage`: it stays where it was scrolled to.
        let Some((page, mut document)) =
            put_together(host, guides, &self.book, guide, &Anchor::page(id))
        else {
            return;
        };
        self.shapes.get_mut().forget();
        self.pictures.get_mut().forget();
        let title = screen::take_title(&mut document);
        let source = source(host, guide, &page);
        let measure = Measure {
            host,
            letters: &self.letters,
        };
        open.show(page, title, document, source, &measure);
    }

    /// `GuideScreen.openNew`.
    fn open_page(
        &mut self,
        host: &mut dyn ClientHost,
        guides: &Arc<Guides>,
        guide: &Arc<Guide>,
        anchor: Anchor,
    ) {
        let history = self.histories.entry(guide.id.clone()).or_default();
        history.push(anchor.clone());
        let Some((page, mut document)) = put_together(host, guides, &self.book, guide, &anchor)
        else {
            return;
        };
        let game = real(host, &self.book);
        let nav = Nav::new(&guide.navigation.roots, &|icon| game.icon(icon));
        let view = View::Page(Box::new(Shown {
            title: screen::take_title(&mut document),
            source: source(host, guide, &page),
            page,
            nav,
            wanted: anchor.place,
        }));
        self.set_open(host, guide, view, document);
    }

    /// `GuideSearchScreen.open`.
    fn open_search(
        &mut self,
        host: &mut dyn ClientHost,
        guides: &Arc<Guides>,
        guide: &Arc<Guide>,
        anchor: Anchor,
    ) {
        self.search.index(guide);
        let mut field = Field::new();
        if let Some(words) = &anchor.place {
            field.set(words);
        }
        let history = self.histories.entry(guide.id.clone()).or_default();
        history.push(anchor.clone());
        self.set_open(
            host,
            guide,
            View::Search(Box::new(field)),
            Document::default(),
        );
        if anchor.place.is_some() {
            self.search(host, guides);
        }
    }

    fn set_open(
        &mut self,
        host: &mut dyn ClientHost,
        guide: &Arc<Guide>,
        view: View,
        document: Document,
    ) {
        self.shapes.get_mut().forget();
        self.pictures.get_mut().forget();
        self.focused_at = host.millis();
        // Over a chest or a machine it goes back there afterwards.
        if !is_open(host) {
            self.lost = false;
            self.under = Under::default();
            hotkey::set_over_inventory(true);
            let mouse = (!host.mouse_grabbed()).then(|| host.cursor());
            if !host.mod_screen_open_over_menu(ID) {
                hotkey::set_over_inventory(false);
                // Horizon only lets a screen stand over the ones with a menu.
                self.under = Under::close(host);
            }
            if !is_open(host) && !host.mod_screen_open(ID) {
                std::mem::take(&mut self.under).open(host);
                keep_mouse(host, mouse);
                say!("[guideme] Failed to open guide {}.", guide.id);
                return;
            }
            keep_mouse(host, mouse);
        }
        let Some(history) = self.histories.get(&guide.id) else {
            return;
        };
        let measure = Measure {
            host,
            letters: &self.letters,
        };
        let here = here(&measure, history);
        let mut open = Open::new(guide.clone(), view, document, window(host), here);
        if let Some(before) = &self.open {
            open.same_mouse(before);
        }
        self.open = Some(open);
    }

    /// What was searched for, for the history.
    fn search_anchor(&self) -> Anchor {
        let words = self.open.as_ref().and_then(Open::words).unwrap_or_default();
        Anchor {
            place: (!words.trim().is_empty()).then(|| words.to_owned()),
            ..Anchor::page(SEARCH)
        }
    }

    /// A click on something that was found. The guide that opens then has forgotten what stood under the search.
    fn found(
        &mut self,
        host: &mut dyn ClientHost,
        guides: &Arc<Guides>,
        guide: &Arc<Guide>,
        anchor: Anchor,
    ) {
        let searched = self.search_anchor();
        let history = self.histories.entry(guide.id.clone()).or_default();
        history.push(searched);
        self.open_page(host, guides, guide, anchor);
        self.lost = true;
    }

    /// `search`: other words stand in the box.
    fn search(&mut self, host: &dyn ClientHost, guides: &Guides) {
        let searched = self.search_anchor();
        let Some(open) = &mut self.open else { return };
        let history = self.histories.entry(open.guide.id.clone()).or_default();
        history.push(searched);
        let words = open.words().unwrap_or_default();
        let game = load::current_language(host);
        let found = self.search.find(words, &open.guide.id, &game);
        let page = found::page(guides, &open.guide.id, found, &real(host, &self.book));
        self.shapes.get_mut().forget();
        open.set_document(page);
    }

    fn send(&mut self, host: &mut dyn ClientHost, command: &str, close: bool) {
        let page = self.open.as_ref().and_then(Open::shown);
        let page = page.map(|shown| shown.page.id.clone()).unwrap_or_default();
        if close {
            host.mod_screen_close(ID);
            self.closed(host);
            for _ in 1..5 {
                if host.current_screen().is_none() || !host.close_screen() {
                    break;
                }
            }
        }
        if host.local_player().is_none() {
            say!("[guideme] Cannot send command without active player.");
            return;
        }
        say!("[guideme] Sending command from page {page}: {command}");
        if let Err(why) = host.send_chat(&format!("/{command}")) {
            say!("[guideme] the command wasn't sent: {why:?}");
        }
    }

    /// `setFullWidthLayout`.
    fn toggle_width(&mut self, host: &mut dyn ClientHost) {
        let text = settings::set(settings::FULL_WIDTH, !settings::now().full_width);
        config_page::settings_changed();
        let files = host.config_files();
        let folder = config_file::Shared { mod_id: ID, files };
        config_file::Folder::write(&folder, settings::FILE, text.as_bytes());
        let Some(open) = &mut self.open else { return };
        let Some(history) = self.histories.get(&open.guide.id) else {
            return;
        };
        let measure = Measure {
            host,
            letters: &self.letters,
        };
        open.replace(here(&measure, history));
        // The game puts the keyboard on what was clicked, after all of that.
        open.focus = Some(Part::Width);
    }

    fn resize(&mut self, host: &dyn ClientHost) {
        let Some(open) = &mut self.open else { return };
        let Some(history) = self.histories.get(&open.guide.id) else {
            return;
        };
        let measure = Measure {
            host,
            letters: &self.letters,
        };
        open.resize(window(host), here(&measure, history));
    }
}

fn real<'a>(host: &'a dyn ClientHost, book: &Arc<Book>) -> Real<'a> {
    Real {
        host,
        quiet: settings::now().hide_missing_recipes,
        book: book.clone(),
    }
}

/// Between two screens the mouse stays where it is. Horizon puts it in the middle when it closes one before the other opens.
fn keep_mouse(host: &dyn ClientHost, at: Option<[f32; 2]>) {
    if let Some(at) = at
        && !host.mouse_grabbed()
        && host.cursor() != at
    {
        host.set_pointer(at);
    }
}

/// What stood where the guide opened, and is closed as long as the guide is there.
#[derive(Default)]
struct Under {
    below: Below,
    /// The mixin has something put aside: a book, a sign, or any other screen of the game.
    aside: bool,
}

/// The screens that can be opened again.
#[derive(Default)]
enum Below {
    #[default]
    Nothing,
    Creative,
    Paused,
    /// With what was typed.
    Chat(String),
}

impl Under {
    /// Closes the open screen, and the ones it goes back to.
    fn close(host: &mut dyn ClientHost) -> Self {
        let mut under = Self::default();
        // Over the title screen a mod's screen can open.
        if host.local_player().is_none() {
            return under;
        }
        under.aside = true;
        let _ = aside::wish(host, Wish::Put);
        // The deepest settings of the game are fewer screens away from it.
        for _ in 0..8 {
            let Some(open) = host.current_screen() else {
                break;
            };
            under.below = match &*open.id {
                "creative" => Below::Creative,
                "paused" => Below::Paused,
                "chat" => Below::Chat(
                    engine::ask(host, |engine| engine.typed())
                        .flatten()
                        .unwrap_or_default(),
                ),
                _ => under.below,
            };
            host.close_screen();
        }
        under
    }

    /// It never comes back. `ChatScreen.removed` has kept what was typed for the next time the chat opens.
    fn forget(self, host: &mut dyn ClientHost) {
        if let Below::Chat(typed) = self.below {
            let _ = aside::wish(host, Wish::Draft(typed));
        }
    }

    fn open(self, host: &mut dyn ClientHost) {
        match self.below {
            Below::Nothing => {}
            Below::Creative => {
                host.open_inventory();
            }
            Below::Paused => {
                host.open_pause_screen();
            }
            Below::Chat(typed) => {
                if let Err(error) = host.open_chat(&typed) {
                    say!("[guideme] the chat didn't open again: {error}");
                }
            }
        }
        if self.aside {
            let _ = aside::wish(host, Wish::Back);
        }
    }
}

/// `loadPage`. None when the original stops with an error.
fn put_together(
    host: &dyn ClientHost,
    guides: &Guides,
    book: &Arc<Book>,
    guide: &Guide,
    anchor: &Anchor,
) -> Option<(Arc<Page>, Document)> {
    let id = &anchor.page;
    let page = guide.page(id).cloned().unwrap_or_else(|| {
        let text = format!("# Page not Found\n\nPage \"{id}\" could not be found.");
        Arc::new(Page::read(ids::namespace(id), "en_us", id, &text).0)
    });
    let files = guides.files(host, guide);
    let (document, wrong) = compile(guide, &files, &real(host, book), &page);
    for wrong in wrong {
        say!("[guideme] {wrong}");
    }
    match document {
        Ok(document) => Some((page, document)),
        Err(why) => {
            say!("[guideme] Failed to open guide at {id}: {}", why.0);
            None
        }
    }
}
