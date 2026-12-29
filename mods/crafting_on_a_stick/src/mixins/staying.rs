// A stick that is worn keeps its menu open too, not only one that is carried.
fn staying(guest: &Guest, window: i32) -> ::core::ops::ControlFlow<Option<bool>> {
    if ::mod_crafting_on_a_stick::stays(guest.uuid, window) {
        ::core::ops::ControlFlow::Break(Some(true))
    } else {
        ::core::ops::ControlFlow::Continue(())
    }
}
