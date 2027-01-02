//! The numbers that stacks get, each only once in a world: `AnimatableIdCache`.
use mod_api::{AttachmentCodec, AttachmentError, AttachmentType, Compound, DimensionKey, Holder, LevelRef, ServerHost, Tag};
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};

static LAST: AtomicI64 = AtomicI64::new(0);
/// Whether any stack got a number since this world was opened.
static GIVEN: AtomicBool = AtomicBool::new(false);

/// Saved with the overworld.
static SAVED: AttachmentType<i64> = AttachmentType {
    namespace: "geckolib",
    name: "animatable_id_ticker",
    default: || 0,
    codec: Some(AttachmentCodec {
        encode: |last| Ok([("last_id".into(), Tag::Long(*last))].into()),
        decode: |saved: &Compound| match saved.get(&"last_id".into()) {
            Some(Tag::Long(last)) => Ok(*last),
            _ => Err(AttachmentError::Decode),
        },
    }),
    copy_on_death: false,
    sync: false,
};

/// Another world has its own numbers.
pub(crate) fn load(host: &mut dyn ServerHost) {
    let last = SAVED.get_existing(host, Holder::Level).unwrap_or_else(|error| {
        crate::said::say!("Can't read the last number a stack got: {error:?}");
        None
    });
    LAST.store(last.unwrap_or(0), Ordering::Relaxed);
    GIVEN.store(false, Ordering::Relaxed);
}
pub(crate) fn next() -> i64 {
    let id = LAST.fetch_add(1, Ordering::Relaxed) + 1;
    GIVEN.store(true, Ordering::Relaxed);
    id
}
/// After every tick of a level. Any level can give a number, but only the overworld keeps the last one. With several regions this runs for
/// each of them and for the server's own part, side by side. A region has a copy of what is kept, which the game throws away, and nothing
/// says who is who. So each one looks at what it has itself.
pub(crate) fn save(host: &mut dyn ServerHost, level: LevelRef) {
    if !GIVEN.load(Ordering::Relaxed) || level.dimension() != DimensionKey::OVERWORLD {
        return;
    }
    let last = LAST.load(Ordering::Relaxed);
    if SAVED.get_existing(host, Holder::Level).is_ok_and(|kept| kept == Some(last)) {
        return;
    }
    if let Err(error) = SAVED.set(host, Holder::Level, last) {
        crate::said::say!("Can't keep the last number a stack got: {error:?}");
    }
}
