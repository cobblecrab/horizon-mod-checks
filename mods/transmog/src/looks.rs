//! When looks are shown, and what the items that have one turned out to look like.
use std::any::Any;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::atomic::{AtomicU8, Ordering};

#[cfg(any(test, feature = "curios"))]
use mod_api::{ItemStack, Tag};

/// Where looks are shown: the setting `renderOption`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Where {
    Off,
    #[default]
    InWorld,
    Everywhere,
}

static WHERE: AtomicU8 = AtomicU8::new(Where::InWorld as u8);
const UNKNOWN: u8 = u8::MAX;

pub fn set_where(shown: Option<Where>) {
    WHERE.store(shown.map_or(UNKNOWN, |shown| shown as u8), Ordering::Relaxed);
}

pub fn shown_where() -> Option<Where> {
    match WHERE.load(Ordering::Relaxed) {
        0 => Some(Where::Off),
        1 => Some(Where::InWorld),
        2 => Some(Where::Everywhere),
        _ => None,
    }
}

/// Every item that is drawn asks this. With a word in the settings that it doesn't know the original has no answer, which
/// stops the game with the first item. So does this.
fn asked() -> Where {
    shown_where().expect(
        "[transmog] renderOption in config/transmog.json has to be \"OFF\", \"IN_WORLD\" or \"EVERYWHERE\", with capitals",
    )
}

/// Whether looks are shown in the world now.
pub fn in_world() -> bool {
    !crate::fight::paused() && asked() != Where::Off
}

/// Whether looks are shown in windows and in the hotbar now.
pub fn in_windows() -> bool {
    !crate::fight::paused() && asked() == Where::Everywhere
}

/// The name of the item that `stack` looks like, if it was changed.
#[cfg(any(test, feature = "curios"))]
pub fn name_of_look(stack: &ItemStack) -> Option<String> {
    let Tag::Compound(kept) = stack.components()?.as_nbt().get(&crate::LOOK.into())? else { return None };
    let Tag::Compound(look) = kept.get(&"itemStack".into())? else { return None };
    let Tag::String(id) = look.get(&"id".into())? else { return None };
    Some(id.to_string_lossy())
}

thread_local! {
    static ICON: Cell<bool> = const { Cell::new(false) };
    static NOBODYS: Cell<bool> = const { Cell::new(false) };
    static AGAIN: Cell<bool> = const { Cell::new(false) };
    static KNOWN: RefCell<HashMap<usize, Rc<dyn Any>>> = RefCell::new(HashMap::new());
}

/// While this lives, this thread draws the icon of the item itself, whatever that looks like.
pub struct Icon(bool);

impl Icon {
    pub fn draw() -> Self {
        Self(ICON.replace(true))
    }
}

impl Drop for Icon {
    fn drop(&mut self) {
        ICON.set(self.0);
    }
}

pub fn drawing_icon() -> bool {
    ICON.get()
}

/// While this lives, this thread makes the tooltip of a look. The original asks for that without a player, so the damage and
/// speed in it are the item's own numbers, without what a player adds.
pub struct Nobodys(bool);

impl Nobodys {
    pub fn tooltip() -> Self {
        Self(NOBODYS.replace(true))
    }
}

impl Drop for Nobodys {
    fn drop(&mut self) {
        NOBODYS.set(self.0);
    }
}

pub fn nobodys() -> bool {
    NOBODYS.get()
}

/// What `make` said about `key` before. An item's look is saved data that has to be taken apart, which would be a waste in
/// every frame. The answer must hold on to what `key` points at, so that nothing else can get the same key.
pub fn known<T: 'static>(key: usize, make: impl FnOnce() -> T) -> Rc<T> {
    let found = KNOWN.with_borrow(|known| known.get(&key).cloned());
    if let Some(found) = found.and_then(|it| it.downcast().ok()) {
        return found;
    }
    let made = Rc::new(make());
    KNOWN.with_borrow_mut(|known| {
        // Most of what is kept here is in nobody's hands any more by then.
        if known.len() >= 1024 {
            known.clear();
        }
        known.insert(key, made.clone());
    });
    made
}

/// A drawing step that calls itself again with other things in hand: the second time it finds the first at work.
pub struct Again(());

impl Again {
    pub fn start() -> Option<Self> {
        (!AGAIN.replace(true)).then_some(Self(()))
    }
}

impl Drop for Again {
    fn drop(&mut self) {
        AGAIN.set(false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_answer_is_worked_out_once() {
        assert_eq!(*known(1, || 5), 5);
        assert_eq!(*known(1, || 6), 5);
    }

    #[test]
    fn a_changed_item_says_what_it_looks_like() {
        let mut host = mod_api::testing::FakeHost::new();
        let id = mod_api::Identifier::parse("minecraft:stick").unwrap();
        let _ = host.registries.resolve_items([id.clone()]);
        let stick = ItemStack::of(mod_api::prelude::ItemsHost::item_key(&host, &id).unwrap());
        assert_eq!(name_of_look(&stick), None);
        let with = |inner: Vec<(&str, Tag)>| {
            let mut stack = stick.clone();
            let inner = inner.into_iter().map(|(key, tag)| (key.into(), tag)).collect();
            stack.set_components([(crate::LOOK.into(), Tag::Compound(inner))].into_iter().collect()).unwrap();
            name_of_look(&stack)
        };
        let look = [("id".into(), Tag::String("minecraft:apple".into()))].into_iter().collect();
        assert_eq!(with(vec![("itemStack", Tag::Compound(look))]).as_deref(), Some("minecraft:apple"));
        assert_eq!(with(vec![]), None, "what is only somebody's look has none itself");
    }

    #[test]
    fn a_step_starts_once_until_it_ends() {
        let first = Again::start();
        assert!(first.is_some() && Again::start().is_none());
        drop(first);
        assert!(Again::start().is_some());
    }

    #[test]
    fn an_icon_ends_with_the_outer_one() {
        let outer = Icon::draw();
        drop(Icon::draw());
        assert!(drawing_icon());
        drop(outer);
        assert!(!drawing_icon());
    }
}
