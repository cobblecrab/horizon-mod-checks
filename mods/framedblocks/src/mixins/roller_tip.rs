// The paint roller says what is in it also while the mouse carries something, as a bundle does.
fn roller_tip(stack: &ItemStack) -> ::core::ops::ControlFlow<bool> {
    if &*stack.item == ::mod_framedblocks::ROLLER { ::core::ops::ControlFlow::Break(true) } else { ::core::ops::ControlFlow::Continue(()) }
}
