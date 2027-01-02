//! Holding a key over an item opens the page about it: `OpenGuideHotkey`.
use super::game::Real;
use super::load::Guides;
use crate::ID;
use crate::layout::tree::Anchor;
use crate::page::game::Game;
use mod_api::{
    ClientHost, ItemStack, KeyConflictContext, KeyRegistration, Registrar, Text, TextFormError,
};
use std::cell::Cell;
use std::sync::Arc;

/// Its name in the list of keys is `key.guideme.guide`.
const KEY: &str = "guide";
const TICKS_TO_OPEN: i32 = 10;

pub fn register(registrar: &mut dyn Registrar) {
    registrar.register_key_mapping(
        KeyRegistration::new(KEY, "key.keyboard.g")
            .label("key.guideme.guide")
            .category("key.category.guideme.category")
            .context(KeyConflictContext::Gui),
    );
}

#[derive(Debug, PartialEq)]
struct Page {
    guide: Arc<str>,
    anchor: Anchor,
}

/// On its own, and not with the open guide: the game also asks for tooltips while that is being drawn.
#[derive(Default)]
pub struct Hotkey {
    /// No tooltip was asked for since the last tick.
    ticked: bool,
    item: Option<String>,
    page: Option<Page>,
    held: i32,
    holding: bool,
    /// The guide and the page that are open.
    pub shown: Option<(Arc<str>, Arc<str>)>,
    /// A page to open before the next frame: a tooltip may only look.
    wanted: Option<Page>,
    /// When the last frame was, and how many ticks went by since the one before.
    frame: (u64, f32),
}

impl Hotkey {
    pub fn tick(&mut self) {
        self.ticked = true;
    }

    /// Before each frame. The page to open now.
    pub fn frame(&mut self, now: u64) -> Option<(Arc<str>, Anchor)> {
        let since = now.saturating_sub(self.frame.0) as f32 / 50.0;
        self.frame = (now, since);
        self.wanted.take().map(|page| (page.guide, page.anchor))
    }

    /// `handleTooltip`. The line to add.
    pub fn line(
        &mut self,
        host: &dyn ClientHost,
        guides: &Guides,
        real: &Real<'_>,
        stack: &ItemStack,
    ) -> Option<Text> {
        let (key, _) = host.mod_key(ID, KEY)?;
        if key == "key.keyboard.unknown" {
            self.holding = false;
            self.held = 0;
            return None;
        }
        if std::mem::take(&mut self.ticked) {
            // The game only looks at the keyboard here, never at the mouse.
            let down = key.starts_with("key.keyboard.") && host.is_key_down(&key);
            self.update(guides, &stack.item().id(host), down);
        }
        let page = self.page.as_ref()?;
        let shown = self.shown.as_ref();
        if shown.is_some_and(|shown| *shown == (page.guide.clone(), page.anchor.page.clone())) {
            return None;
        }
        let words = Text::translate(
            "guideme.guidebook.HoldToShow",
            vec![colored(real.key("key.guideme.guide")?, "gray")],
        );
        let bar = self.bar(colored(words, "dark_gray"), &|text| host.text_width(text));
        bar.map_err(|wrong| {
            say!("[guideme] can't measure the hint about the guide: {wrong:?}")
        })
        .ok()
    }

    /// `update`.
    fn update(&mut self, guides: &Guides, item: &str, down: bool) {
        if self.item.as_deref() != Some(item) {
            self.item = Some(item.to_owned());
            self.held = 0;
            let mut all = guides.all.values().filter(|guide| guide.hotkey);
            self.page = all.find_map(|guide| {
                Some(Page {
                    guide: guide.id.clone(),
                    anchor: guide.about(item)?.clone(),
                })
            });
        }
        self.holding = down;
        if !down {
            self.held = (self.held - 2).max(0);
            return;
        }
        if self.held < TICKS_TO_OPEN {
            self.held += 1;
            if self.held == TICKS_TO_OPEN
                && let Some(page) = &self.page
            {
                self.wanted = Some(Page {
                    guide: page.guide.clone(),
                    anchor: page.anchor.clone(),
                });
                self.held = 0;
                self.holding = false;
            }
        }
    }

    /// `makeProgressBar`: the words, or as many lines as they are wide.
    fn bar(
        &self,
        words: Text,
        width: &dyn Fn(&Text) -> Result<i32, TextFormError>,
    ) -> Result<Text, TextFormError> {
        let since = if self.holding {
            self.frame.1
        } else {
            -self.frame.1
        };
        let progress = ((self.held as f32 + since) / TICKS_TO_OPEN as f32).clamp(0.0, 1.0);
        if progress <= 0.0 {
            return Ok(words);
        }
        let total = width(&words)? / width(&Text::literal("|"))?.max(1);
        let current = (progress * total as f32) as i32;
        let lines = |count: i32| Text::literal("|".repeat(count.max(0) as usize));
        let mut bar = colored(lines(current), "gray");
        if progress < 1.0 {
            bar = bar.append(colored(lines(total - current), "dark_gray"));
        }
        Ok(bar)
    }
}

fn colored(mut text: Text, color: &str) -> Text {
    text.style.color = Some(color.to_owned());
    text
}

thread_local! {
    /// A guide stands over the player's own things.
    static OVER: Cell<bool> = const { Cell::new(false) };
}

pub fn set_over_inventory(over: bool) {
    OVER.set(over);
}

/// For the mixin `src/mixins/over_own.rs`.
pub fn over_inventory() -> bool {
    OVER.get()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::guides::Guide;

    fn guides() -> Guides {
        let mut guide = Guide::new("a:guide");
        let text = "---\nitem_ids:\n  - a:thing\n---\n";
        let page = crate::guides::Page::read("a", "en_us", "a:page.md", text).0;
        guide.set_pages([(page.id.clone(), Arc::new(page))].into(), &|_| true);
        let mut guides = Guides::default();
        guides.all.insert(guide.id.clone(), Arc::new(guide));
        guides
    }

    fn told(hotkey: &Hotkey) -> String {
        let width = |text: &Text| Ok(text.plain().len() as i32 * 2);
        let bar = hotkey
            .bar(Text::literal("0123456789"), &width)
            .expect("a bar");
        let next = bar.children.first().map(|rest| rest.plain().len());
        format!("{} {next:?}", bar.plain())
    }

    #[test]
    fn ten_ticks_open_the_page() {
        let guides = guides();
        let mut hotkey = Hotkey::default();
        hotkey.frame(1000);
        hotkey.update(&guides, "a:thing", false);
        assert_eq!(told(&hotkey), "0123456789 None");
        for _ in 0..5 {
            hotkey.update(&guides, "a:thing", true);
        }
        hotkey.frame = (1000, 0.0);
        assert_eq!(told(&hotkey), "|||||||||| Some(5)");
        // Letting go goes back twice as quickly.
        hotkey.update(&guides, "a:thing", false);
        assert_eq!(hotkey.held, 3);
        for _ in 0..6 {
            hotkey.update(&guides, "a:thing", true);
            assert_eq!(hotkey.wanted, None);
        }
        hotkey.update(&guides, "a:thing", true);
        let page = hotkey.frame(1050).expect("a page");
        assert_eq!(page, ("a:guide".into(), Anchor::page("a:page.md")));
        assert_eq!((hotkey.held, hotkey.frame(1100)), (0, None));
        // Another item starts from nothing.
        hotkey.update(&guides, "a:thing", true);
        hotkey.update(&guides, "a:other", true);
        assert_eq!((hotkey.held, &hotkey.page), (1, &None));
    }
}
