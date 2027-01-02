// A look in a data pack's loot table, recipe and so on is read as the original reads it. A file that it refuses isn't there.
fn packed(stack: &PackStack, contributed: &Vec<(String, Vec<u8>)>) -> ::core::ops::ControlFlow<Vec<(String, Vec<Vec<u8>>)>> {
    use ::core::ops::ControlFlow::{Break, Continue};
    ::std::thread_local! {
        static ASKED: ::std::cell::Cell<bool> = const { ::std::cell::Cell::new(false) };
    }
    if ASKED.get() {
        return Continue(());
    }
    ASKED.set(true);
    let mut files = overlay_files(stack, contributed.clone());
    ASKED.set(false);
    files.retain_mut(|(name, versions)| {
        // Only the last one of a name counts.
        let Some(last) = versions.last_mut() else { return true };
        match ::mod_transmog::packs::file(last, &|id| mod_api::__private::item_key(id).is_some()) {
            None => true,
            Some(Ok(tidy)) => {
                *last = tidy;
                true
            }
            Some(Err(())) => {
                { use std::io::Write as _; let _ = writeln!(std::io::stderr(), "[transmog] Couldn't parse data file {name}: a look in it can't be read"); }
                false
            }
        }
    });
    Break(files)
}
