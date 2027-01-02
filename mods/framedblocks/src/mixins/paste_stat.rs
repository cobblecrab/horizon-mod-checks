// What counts as used is the blueprint, not the block it puts down.
fn paste_stat(kind: &str) -> ::core::ops::ControlFlow<()> {
    if kind == "used" && ::mod_framedblocks::blueprint::is_really_pasting() {
        return ::core::ops::ControlFlow::Break(());
    }
    ::core::ops::ControlFlow::Continue(())
}
