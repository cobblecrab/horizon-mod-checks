// A mod isn't told whether an explosion lets some of the loot get lost, nor what the tool has of its own.
fn rolls(roll: &horizon_client::items::BlockLootRoll<'_>) {
    let marked = |tool: &ItemStack| tool.data().is_some_and(|data| data.other(::mod_framedblocks::loot::KEEPS).is_some());
    ::mod_framedblocks::loot::rolling(roll.held.map(|tool| &*tool.item), roll.held.is_some_and(marked), roll.explosion);
}
