// The same in each of Macaw's mods: change tools/macaw/shared, then run tools/macaw/generate.py.
// Horizon has just written its tables, or found those of an earlier start: the rows of this mod's blocks get what their shape says.
fn true_shapes(root: &::std::path::Path, sources: &ModsState) -> ::core::ops::ControlFlow<horizon_client::Result<horizon_assets::resource_source::ResourceRoot>> {
    use ::core::ops::ControlFlow::{Break, Continue};
    ::std::thread_local! {
        static INSIDE: ::std::cell::Cell<bool> = const { ::std::cell::Cell::new(false) };
    }
    if INSIDE.replace(true) {
        return Continue(());
    }
    let made = content_root(root, sources);
    INSIDE.set(false);
    if let Ok(made) = &made
        && let Err(error) = ::mod_mcwfences::correct_shapes(made.prepared())
    {
        log::error!("mcwfences: the shapes of its blocks could not be put right: {error}");
    }
    Break(made)
}
