// The rows are ours, so nothing of the game has to wait for one.
fn rows() -> ::core::ops::ControlFlow<u32> {
    ::core::ops::ControlFlow::Break(0)
}
