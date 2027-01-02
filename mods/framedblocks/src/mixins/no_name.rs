// No frame's loot table copies its name, so a hopper called Bob falls as a plain one. Horizon gives every container's name to what falls.
fn no_name(pending: &mut Pending, pos: [i32; 3]) {
    if pending.names.get(&pos).is_some_and(|(block, _)| block.starts_with("framedblocks:")) {
        pending.names.remove(&pos);
    }
}
