// The damage and speed in the tooltip of a look: nobody holds it, so a player's own numbers add nothing.
fn numbers() -> ::core::ops::ControlFlow<f64> {
    if ::mod_transmog::looks::nobodys() {
        return ::core::ops::ControlFlow::Break(0.0);
    }
    ::core::ops::ControlFlow::Continue(())
}
