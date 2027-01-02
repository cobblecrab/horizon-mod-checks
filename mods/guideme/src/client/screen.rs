//! An open guide, or the search in it: where everything stands, and what the mouse and the keys do. `DocumentScreen`,
//! `GuideScreen` and `GuideSearchScreen`. Nothing here draws, and what has to happen outside it comes back as [`Act`]s.
use super::field::Field;
use super::history::History;
use super::nav::{self, Click, Nav};
use super::paint::Icon;
use super::scroll::{self, Bar, java_round};
use crate::guides::{Guide, Page};
use crate::layout::flow::Flow;
use crate::layout::rect::Rect;
use crate::layout::tree::{
    Anchor, Block, BlockId, Document, Hit, Kind, Link, Owner, PieceKind, Tooltip,
};
use crate::layout::{Context, Metrics};
use crate::settings::Settings;
use crate::style;
use std::sync::Arc;

/// The page that stands for the search in the history.
pub const SEARCH: &str = "guideme:search";

/// From this width on the list of pages always stands there, and a guide that isn't as wide as the window is this wide.
const WIDE: i32 = 420 + 150;

/// The window in real dots, and how many of them are one dot of the interface.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Window {
    pub size: [i32; 2],
    pub scale: i32,
}

impl Window {
    /// The interface's size, `getGuiScaledWidth`.
    pub fn interface(self) -> [i32; 2] {
        let scale = self.scale.max(1);
        self.size.map(|side| (side + scale - 1) / scale)
    }

    /// `calculateEffectiveScale`: letters are ugly when a dot is 1 or 3 real dots, so then the guide gets a size of its own.
    pub fn factor(self, adaptive: bool) -> f64 {
        if !adaptive {
            return 1.0;
        }
        let mut wanted = match self.scale {
            1 => 2,
            3 => 4,
            scale => scale,
        };
        if self.size[0] / wanted.max(1) < 320 || self.size[1] / wanted.max(1) < 240 {
            wanted = (self.scale - 1).max(2);
        }
        f64::from(wanted as f32 / self.scale.max(1) as f32)
    }
}

/// What the keyboard can stand on, `children()`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Bar,
    Nav,
    Field,
    Close,
    Width,
    Forward,
    Back,
    Search,
}

const OF_A_PAGE: [Part; 7] = [
    Part::Bar,
    Part::Nav,
    Part::Close,
    Part::Width,
    Part::Forward,
    Part::Back,
    Part::Search,
];
const OF_THE_SEARCH: [Part; 6] = [
    Part::Bar,
    Part::Field,
    Part::Close,
    Part::Width,
    Part::Forward,
    Part::Back,
];

/// What has to happen outside the screen.
#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    /// The click of the game's buttons, and the guide's own.
    ClickSound,
    PageSound,
    Go(Anchor),
    History {
        forward: bool,
    },
    Follow(Link),
    Close,
    ToggleWidth,
    /// Other words to search for.
    Typed,
}

/// What the screen needs to know of everything around it.
#[derive(Clone, Copy)]
pub struct Here<'a> {
    pub metrics: &'a dyn Metrics,
    pub settings: Settings,
    pub history: &'a History,
    /// `getLastInputType().isKeyboard()`.
    pub keyboard: bool,
}

/// A page of the guide, as it is shown.
#[derive(Debug)]
pub struct Shown {
    pub page: Arc<Page>,
    /// Its title stands above it. It is a block of the page's document that isn't on the page.
    pub title: BlockId,
    pub nav: Nav,
    /// The place on the page to go to at the next tick.
    pub wanted: Option<String>,
    /// Which mod or pack the page comes from, when it isn't the guide's own.
    pub source: Option<String>,
}

#[derive(Debug)]
pub enum View {
    Page(Box<Shown>),
    Search(Box<Field>),
}

#[derive(Debug)]
pub struct Open {
    pub guide: Arc<Guide>,
    pub view: View,
    pub document: Document,
    window: Window,
    /// How big a dot of the guide is in dots of the interface.
    pub factor: f64,
    /// The screen in dots of the guide.
    pub size: [i32; 2],
    /// Where the guide stands on it, and the page in there.
    pub screen: Rect,
    pub page: Rect,
    pub bar: Bar,
    pub toolbar: [i32; 2],
    pub can_go: [bool; 2],
    pub focus: Option<Part>,
    dragging: bool,
    /// The 3D scene that has the mouse until the button is let go.
    caught: Option<BlockId>,
    /// A page that has to be laid out again.
    stale: bool,
    /// Where the mouse was, in dots of the interface.
    mouse: Option<[f32; 2]>,
}

impl Open {
    pub fn new(
        guide: Arc<Guide>,
        view: View,
        document: Document,
        window: Window,
        here: Here<'_>,
    ) -> Open {
        let mut open = Open {
            guide,
            view,
            document,
            window,
            factor: window.factor(here.settings.adaptive_scaling),
            size: [0; 2],
            screen: Rect::default(),
            page: Rect::default(),
            bar: Bar::default(),
            toolbar: [0; 2],
            can_go: [false; 2],
            focus: None,
            dragging: false,
            caught: None,
            stale: true,
            mouse: None,
        };
        if open.is_search() {
            open.focus = Some(Part::Field);
        }
        open.look_back(here.history);
        open.place(here);
        open
    }

    pub fn is_search(&self) -> bool {
        matches!(self.view, View::Search(_))
    }

    pub fn shown(&self) -> Option<&Shown> {
        match &self.view {
            View::Page(shown) => Some(shown),
            View::Search(_) => None,
        }
    }

    pub fn shown_mut(&mut self) -> Option<&mut Shown> {
        match &mut self.view {
            View::Page(shown) => Some(shown),
            View::Search(_) => None,
        }
    }

    /// What stands in the box to search with.
    pub fn words(&self) -> Option<&str> {
        match &self.view {
            View::Search(field) => Some(field.text()),
            View::Page(_) => None,
        }
    }

    /// Where it last was, in dots of the interface.
    pub fn mouse(&self) -> Option<[f32; 2]> {
        self.mouse
    }

    /// What the mouse is on only changes when it moves, also on another screen.
    pub fn same_mouse(&mut self, before: &Open) {
        self.mouse = before.mouse;
    }

    pub fn field_mut(&mut self) -> Option<&mut Field> {
        match &mut self.view {
            View::Search(field) => Some(field),
            View::Page(_) => None,
        }
    }

    /// Whether the buttons back and forward have somewhere to go.
    fn look_back(&mut self, history: &History) {
        self.can_go = [false, true].map(|forward| history.peek(forward).is_some());
    }

    /// The window has another size. True when everything was put in place again.
    pub fn resize(&mut self, window: Window, here: Here<'_>) -> bool {
        if window == self.window {
            return false;
        }
        self.window = window;
        self.replace(here);
        true
    }

    /// `resize`, also when only a setting changed.
    pub fn replace(&mut self, here: Here<'_>) {
        self.factor = self.window.factor(here.settings.adaptive_scaling);
        self.focus = None;
        self.place(here);
    }

    /// `init`.
    fn place(&mut self, here: Here<'_>) {
        self.size = self
            .window
            .interface()
            .map(|side| java_round(f64::from(side) / self.factor));
        let [width, height] = self.size;
        self.screen = if here.settings.full_width || width < WIDE {
            Rect::new(0, 0, width, height)
        } else {
            Rect::new((width - WIDE) / 2, 0, WIDE, height)
        };
        self.stale = true;
        if self.is_search() {
            self.look_back(here.history);
            self.place_search();
        } else {
            self.place_page(here.metrics);
        }
        if here.keyboard
            && let Some(first) = self.after(true)
        {
            self.focus = Some(first);
        }
    }

    fn toolbar_width(&self) -> i32 {
        let buttons = if self.is_search() { 4 } else { 5 };
        buttons * (16 + 5)
    }

    /// `updateScreenLayout`.
    fn place_page(&mut self, metrics: &dyn Metrics) {
        let (screen, toolbar) = (self.screen, self.toolbar_width());
        if screen.is_empty() {
            return;
        }
        let pinned = self.size[0] >= WIDE;
        let View::Page(shown) = &mut self.view else {
            return;
        };
        shown.nav.pin(pinned);
        shown.nav.place.x = screen.x;
        let mut left = screen.x;
        if !pinned {
            left = left.max(nav::CLOSED);
        }
        let room = (screen.right() - left - toolbar - 5).max(0);
        let mut context = Context::new(metrics);
        let title = shown.title;
        let high = self.document.lay_out(&mut context, title, [0, 0], room).h;
        let y = (20 - high).max(4) / 2;
        let title = self
            .document
            .lay_out(&mut context, title, [left + 5, y], room);
        let top = title.bottom() + 4;
        self.toolbar = [screen.right() - toolbar, (top - 16) / 2];
        if pinned {
            left = screen.x + shown.nav.place.w;
        }
        let footer = if shown.source.is_some() { 20 } else { 0 };
        let page = Rect::new(
            left,
            screen.y + top,
            screen.right() - left,
            screen.h - footer - top,
        );
        (shown.nav.place.y, shown.nav.place.h) = if pinned {
            (page.y, page.h)
        } else {
            (screen.y, screen.h)
        };
        self.set_page(page);
        self.stale = true;
    }

    /// `GuideSearchScreen.init`. The place for what was found reaches past the end of the screen, as in the original.
    fn place_search(&mut self) {
        let (screen, toolbar) = (self.screen, self.toolbar_width());
        let Some(field) = self.field_mut() else {
            return;
        };
        let x = screen.x + 16;
        field.rect = Rect::new(x, 6, screen.right() - x - toolbar, 14);
        let top = field.rect.bottom();
        self.toolbar = [screen.right() - toolbar, (top - 16) / 2];
        self.set_page(Rect::new(screen.x, top, screen.w, screen.h));
    }

    fn set_page(&mut self, rect: Rect) {
        self.page = Rect {
            w: rect.w - scroll::WIDTH,
            ..rect
        };
        (self.bar.x, self.bar.y, self.bar.height) = (self.page.right(), rect.y, rect.h);
    }

    /// Another page, or the same one read again. `title` and `source` are as in [`Shown`].
    pub fn show(
        &mut self,
        page: Arc<Page>,
        title: BlockId,
        document: Document,
        source: Option<String>,
        metrics: &dyn Metrics,
    ) {
        if let Some(shown) = self.shown_mut() {
            (shown.page, shown.title, shown.source) = (page, title, source);
        }
        self.set_document(document);
        self.place_page(metrics);
    }

    pub fn set_document(&mut self, document: Document) {
        self.caught = None;
        self.document = document;
        self.stale = true;
    }

    /// The letters or pictures of the game changed.
    pub fn forget(&mut self) {
        self.document.layout = None;
        self.stale = true;
        if let Some(shown) = self.shown_mut() {
            shown.nav.forget();
        }
    }

    /// `ensureDocumentLayout`.
    pub fn lay_out(&mut self, metrics: &dyn Metrics) {
        if !self.stale && self.document.layout.is_some() {
            return;
        }
        self.stale = false;
        self.document.update(metrics, self.page.w);
        let high = self.document.layout.map_or(0, |(_, high)| high);
        self.bar.set_content(high);
    }

    /// Twenty times a second.
    pub fn tick(&mut self, here: Here<'_>) {
        self.lay_out(here.metrics);
        if self.is_search() {
            return;
        }
        self.look_back(here.history);
        let Some(shown) = self.shown_mut() else {
            return;
        };
        let (wanted, page) = (shown.wanted.take(), shown.page.id.clone());
        let Some(wanted) = wanted else { return };
        match self.document.place_of(&wanted) {
            Some(place) => self.bar.scroll_to(place),
            None => say!("[guideme] Failed to find anchor {wanted} in page {page}"),
        }
    }

    // The mouse.

    /// `toVirtual` for the mouse.
    pub fn inside(&self, mouse: [f32; 2]) -> [f64; 2] {
        mouse.map(|side| f64::from(side) / self.factor)
    }

    /// The mouse in whole dots, as things are drawn with it.
    pub fn whole(&self, mouse: [f32; 2]) -> [i32; 2] {
        mouse.map(|side| java_round(f64::from(side as i32) / self.factor))
    }

    /// `getDocumentPoint`: None beside the page.
    pub fn on_page(&self, [x, y]: [f64; 2]) -> Option<[i32; 2]> {
        let page = self.page;
        let on = x >= f64::from(page.x)
            && x < f64::from(page.right())
            && y >= f64::from(page.y)
            && y < f64::from(page.bottom());
        on.then(|| self.on_long_page([x, y]))
    }

    fn on_long_page(&self, [x, y]: [f64; 2]) -> [i32; 2] {
        [
            java_round(x - f64::from(self.page.x)),
            java_round(y + f64::from(self.bar.at) - f64::from(self.page.y)),
        ]
    }

    pub fn parts(&self) -> &'static [Part] {
        if self.is_search() {
            &OF_THE_SEARCH
        } else {
            &OF_A_PAGE
        }
    }

    pub fn rect(&self, part: Part) -> Rect {
        let place = match (part, &self.view) {
            (Part::Bar, _) => return self.bar.rect(),
            (Part::Nav, View::Page(shown)) => return shown.nav.place,
            (Part::Field, View::Search(field)) => return field.rect,
            (Part::Nav | Part::Field, _) => return Rect::default(),
            (Part::Search, _) => 0,
            (Part::Back, _) => 1,
            (Part::Forward, _) => 2,
            (Part::Width, _) => 3,
            (Part::Close, _) => 4,
        };
        // The search has no button to search.
        let place = place - i32::from(self.is_search());
        Rect::new(self.toolbar[0] + place * (16 + 5), self.toolbar[1], 16, 16)
    }

    pub fn active(&self, part: Part) -> bool {
        match (part, &self.view) {
            (Part::Nav, View::Page(shown)) => shown.nav.active(),
            (Part::Back, _) => self.can_go[0],
            (Part::Forward, _) => self.can_go[1],
            _ => true,
        }
    }

    /// The picture on a button.
    pub fn icon(&self, part: Part, full_width: bool) -> Option<Icon> {
        Some(match part {
            Part::Bar | Part::Nav | Part::Field => return None,
            Part::Close => Icon::Close,
            Part::Width if full_width => Icon::CloseFullWidth,
            Part::Width => Icon::FullWidth,
            Part::Forward => Icon::Forward,
            Part::Back => Icon::Back,
            Part::Search => Icon::Search,
        })
    }

    pub fn over(&self, part: Part, [x, y]: [f64; 2]) -> bool {
        let rect = self.rect(part);
        x >= f64::from(rect.x)
            && y >= f64::from(rect.y)
            && x < f64::from(rect.right())
            && y < f64::from(rect.bottom())
    }

    /// `getChildAt`.
    fn part_at(&self, at: [f64; 2]) -> Option<Part> {
        let mut parts = self.parts().iter().copied();
        parts.find(|part| self.active(*part) && self.over(*part, at))
    }

    /// `mouseMoved` and `afterMouseMove`, before each frame. What the mouse is on only changes when it moves, not when the
    /// page does.
    pub fn moved(&mut self, mouse: [f32; 2], metrics: &dyn Metrics) {
        if self.mouse == Some(mouse) {
            return;
        }
        self.mouse = Some(mouse);
        self.lay_out(metrics);
        let at = self.inside(mouse);
        let long = self.on_long_page(at);
        if let Some(scene) = self.caught.and_then(|id| self.document.scene_mut(id)) {
            scene.drag(long);
        }
        let hit = match self.part_at(at) {
            Some(_) => None,
            None => self.on_page(at).and_then(|[x, y]| self.document.pick(x, y)),
        };
        self.document.set_hovered(hit);
    }

    /// The mouse moved while something else had the screen: what it was on stays that until it moves again.
    pub fn missed(&mut self, mouse: [f32; 2]) {
        self.mouse = Some(mouse);
    }

    /// `mouseClicked`. `button` counts from 0, the left one.
    pub fn press(
        &mut self,
        mouse: [f32; 2],
        button: i32,
        double: bool,
        shift: bool,
        here: Here<'_>,
    ) -> Vec<Act> {
        let at = self.inside(mouse);
        let Some(part) = self.part_at(at) else {
            return self.press_page(at, button, here);
        };
        // The part keeps the click for itself, also when it does nothing with it.
        if button != 0 {
            return Vec::new();
        }
        let mut acts = Vec::new();
        let taken = match part {
            Part::Bar => self.bar.press(at),
            Part::Nav => {
                if let View::Page(shown) = &mut self.view {
                    match shown.nav.click(at, here.metrics) {
                        Click::Nothing => {}
                        Click::Folded => acts.push(Act::PageSound),
                        Click::Page(page) => {
                            acts.extend([Act::PageSound, Act::Go(Anchor::page(page))]);
                        }
                    }
                }
                true
            }
            Part::Field => {
                if let Some(field) = self.field_mut() {
                    field.press(at[0], double, shift, here.metrics);
                }
                true
            }
            button => {
                acts = pressed(button);
                true
            }
        };
        if taken {
            self.focus = Some(part);
            self.dragging = true;
        }
        acts
    }

    fn press_page(&mut self, at: [f64; 2], button: i32, here: Here<'_>) -> Vec<Act> {
        let Some(at) = self.on_page(at) else {
            return Vec::new();
        };
        if matches!(button, 3 | 4) {
            return vec![Act::History {
                forward: button == 4,
            }];
        }
        self.lay_out(here.metrics);
        let Some(hit) = self.document.pick(at[0], at[1]) else {
            return Vec::new();
        };
        if button == 0
            && let Some(link) = link_at(&self.document, hit)
        {
            return vec![Act::PageSound, Act::Follow(link)];
        }
        let Some(id) = hit.block else {
            return Vec::new();
        };
        let Some(scene) = super::paint::scene_around(&self.document, id) else {
            return Vec::new();
        };
        match self.document[id].kind {
            Kind::Viewport => {
                if let Some(whole) = self.document.scene_mut(scene)
                    && whole.press(at, button.clamp(0, 255) as u8)
                {
                    self.caught = Some(scene);
                }
                Vec::new()
            }
            Kind::Button(kind) if button == 0 => {
                if let Some(whole) = self.document.scene_mut(scene) {
                    whole.button(kind);
                }
                vec![Act::ClickSound]
            }
            _ => Vec::new(),
        }
    }

    /// `mouseReleased`.
    pub fn release(&mut self, button: i32) {
        if let Some(id) = self.caught.take() {
            if let Some(scene) = self.document.scene_mut(id) {
                scene.release();
            }
            return;
        }
        if button == 0 && std::mem::take(&mut self.dragging) && self.focus == Some(Part::Bar) {
            self.bar.release();
        }
    }

    /// `mouseDragged`, `by` in dots of the interface.
    pub fn drag(&mut self, mouse: [f32; 2], by: [f32; 2], button: i32, metrics: &dyn Metrics) {
        if !self.dragging || button != 0 {
            return;
        }
        let at = self.inside(mouse);
        let down = f64::from(by[1]) / self.factor;
        match (self.focus, &mut self.view) {
            (Some(Part::Bar), _) => self.bar.drag(at[1]),
            (Some(Part::Nav), View::Page(shown)) => shown.nav.drag(down),
            (Some(Part::Field), View::Search(field)) => field.drag(at[0], metrics),
            _ => {}
        }
    }

    /// `mouseScrolled`.
    pub fn wheel(&mut self, mouse: [f32; 2], by: f64) {
        let on_nav = self.part_at(self.inside(mouse)) == Some(Part::Nav);
        if on_nav
            && let View::Page(shown) = &mut self.view
            && shown.nav.wheel(by)
        {
            return;
        }
        self.bar.wheel(by);
    }

    /// `getTooltip` of what the mouse is on, and whether the item's picture stands beside it.
    pub fn tooltip(&mut self, mouse: [f32; 2], now: u64) -> Option<(Tooltip, bool)> {
        let at = self.whole(mouse).map(f64::from);
        let [x, y] = self.on_page(at)?;
        let hit = self.document.hovered?;
        let mut piece = hit.piece;
        while let Some(id) = piece {
            let own = &self.document[id];
            if let PieceKind::Span {
                tooltip: Some(tooltip),
                ..
            } = &own.kind
            {
                return Some((tooltip.clone(), true));
            }
            piece = match own.parent {
                Some(Owner::Piece(parent)) => Some(parent),
                _ => None,
            };
        }
        let id = hit.block?;
        let bounds = self.document[id].bounds;
        match &self.document[id].kind {
            Kind::Viewport => {
                let scene = super::paint::scene_around(&self.document, id)?;
                let scene = self.document.scene_mut(scene)?;
                let tooltip = scene.hover([x as f32, y as f32], bounds)?;
                Some((tooltip, true))
            }
            Kind::Slot(slot) => {
                let stack = super::paint::shown(slot, now)?.clone();
                Some((Tooltip::Item(stack), false))
            }
            Kind::Picture(picture) => {
                let title = mod_api::Text::literal(picture.title.clone()?);
                Some((Tooltip::Lines(vec![title]), true))
            }
            _ => None,
        }
    }

    /// What the button beside a 3D scene that the mouse is on does, and where it is on the screen.
    pub fn scene_button(&self) -> Option<(mod_api::Text, Rect)> {
        let id = self.document.hovered?.block?;
        let Kind::Button(button) = self.document[id].kind else {
            return None;
        };
        let scene = self
            .document
            .scene_ref(super::paint::scene_around(&self.document, id)?)?;
        let icon = super::paint::icon_of(button, scene.marks_hidden);
        let rect = self.document[id].bounds;
        let rect = rect.moved(self.page.x, self.page.y - self.bar.at);
        Some((mod_api::Text::translate(icon.key(), Vec::new()), rect))
    }

    // The keys.

    /// Enter or the space bar. None when nothing uses it.
    pub fn enter(&self) -> Option<Vec<Act>> {
        let part = self.focus?;
        (self.icon(part, false).is_some() && self.active(part)).then(|| pressed(part))
    }

    /// The part the Tab key goes to from here.
    fn after(&self, forward: bool) -> Option<Part> {
        let parts = self.parts();
        let at = self
            .focus
            .and_then(|focus| parts.iter().position(|part| *part == focus));
        let usable = |part: &&Part| self.active(**part);
        if forward {
            let from = at.map_or(0, |at| at + 1);
            parts[from..].iter().find(usable).copied()
        } else {
            let to = at.unwrap_or(parts.len());
            parts[..to].iter().rev().find(usable).copied()
        }
    }

    pub fn tab(&mut self, forward: bool) {
        let mut to = self.after(forward);
        if to.is_none() {
            self.focus = None;
            to = self.after(forward);
        }
        self.focus = to.or(self.focus);
    }

    /// `handleArrowNavigation`: first what is straight ahead, the nearest first, then anything on that side.
    pub fn arrow(&mut self, way: Way) {
        let from = match self.focus {
            Some(part) => way.border(self.rect(part)),
            None => way
                .back()
                .border(Rect::new(0, 0, self.size[0], self.size[1])),
        };
        let others = || {
            let parts = self.parts().iter().copied();
            parts
                .filter(|part| self.focus != Some(*part))
                .map(|part| (part, self.rect(part)))
        };
        let start = way.near(from);
        let mut ahead: Vec<(Part, Rect)> = others()
            .filter(|(_, rect)| {
                let near = way.near(*rect);
                way.beside(*rect, from)
                    && (near > start || near == start && way.far(*rect) > way.far(from))
            })
            .collect();
        ahead.sort_by_key(|(_, rect)| (way.near(*rect), way.across(*rect)[0]));
        let edge = way.far(from);
        let middle = |rect: Rect| {
            let [low, high] = way.across(rect);
            (low + high) / 2
        };
        let mut around: Vec<(Part, Rect)> = others()
            .filter(|(_, rect)| way.near(*rect) > edge)
            .collect();
        around.sort_by_key(|(_, rect)| {
            let along = i64::from(way.near(*rect) - edge);
            let aside = i64::from(middle(*rect) - middle(from));
            along * along + aside * aside
        });
        let to = ahead
            .iter()
            .chain(&around)
            .find(|(part, _)| self.active(*part));
        if let Some((part, _)) = to {
            self.focus = Some(*part);
        }
    }
}

/// `ScreenDirection`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    Up,
    Down,
    Left,
    Right,
}

/// Every place is counted in the direction of the arrow, so further is always more.
impl Way {
    fn along(self, rect: Rect) -> [i32; 2] {
        // `getBoundInDirection`: the last dot that belongs to it.
        match self {
            Way::Right => [rect.x, rect.right() - 1],
            Way::Left => [1 - rect.right(), -rect.x],
            Way::Down => [rect.y, rect.bottom() - 1],
            Way::Up => [1 - rect.bottom(), -rect.y],
        }
    }

    fn near(self, rect: Rect) -> i32 {
        self.along(rect)[0]
    }

    fn far(self, rect: Rect) -> i32 {
        self.along(rect)[1]
    }

    /// Where it begins and ends across the direction.
    fn across(self, rect: Rect) -> [i32; 2] {
        match self {
            Way::Left | Way::Right => [rect.y, rect.bottom() - 1],
            Way::Up | Way::Down => [rect.x, rect.right() - 1],
        }
    }

    fn beside(self, a: Rect, b: Rect) -> bool {
        let ([a, b], [c, d]) = (self.across(a), self.across(b));
        a.max(c) <= b.min(d)
    }

    /// `getBorder`: the dots just past a place.
    fn border(self, rect: Rect) -> Rect {
        match self {
            Way::Right => Rect {
                x: rect.right(),
                w: 1,
                ..rect
            },
            Way::Left => Rect {
                x: rect.x - 1,
                w: 1,
                ..rect
            },
            Way::Down => Rect {
                y: rect.bottom(),
                h: 1,
                ..rect
            },
            Way::Up => Rect {
                y: rect.y - 1,
                h: 1,
                ..rect
            },
        }
    }

    fn back(self) -> Way {
        match self {
            Way::Right => Way::Left,
            Way::Left => Way::Right,
            Way::Down => Way::Up,
            Way::Up => Way::Down,
        }
    }
}

fn pressed(button: Part) -> Vec<Act> {
    let act = match button {
        Part::Close => Act::Close,
        Part::Width => Act::ToggleWidth,
        Part::Back => Act::History { forward: false },
        Part::Forward => Act::History { forward: true },
        Part::Search => Act::Go(Anchor::page(SEARCH)),
        Part::Bar | Part::Nav | Part::Field => return Vec::new(),
    };
    vec![Act::ClickSound, act]
}

/// The link the mouse is on.
fn link_at(document: &Document, hit: Hit) -> Option<Link> {
    let mut piece = hit.piece.or(hit.within);
    while let Some(id) = piece {
        if let PieceKind::Span {
            link: Some(link), ..
        } = &document[id].kind
            && *link != Link::Dead
        {
            return Some(link.clone());
        }
        piece = match document[id].parent {
            Some(Owner::Piece(parent)) => Some(parent),
            _ => None,
        };
    }
    None
}

/// `extractPageTitle`: takes the first big heading off the page, to stand above it.
pub fn take_title(document: &mut Document) -> BlockId {
    let heading = document.root.iter().copied().find_map(|id| {
        let Kind::Text(flow) = &document[id].kind else {
            return None;
        };
        flow.heading.map(|depth| (id, depth))
    });
    let title = document.block(Block {
        style: style::heading(1),
        ..Block::text()
    });
    if let Some((id, 1)) = heading {
        document.detach(id);
        if let Kind::Text(Flow { content, .. }) = &mut document[id].kind {
            for piece in std::mem::take(content) {
                document.give(Owner::Block(title), piece);
            }
        }
    }
    title
}
