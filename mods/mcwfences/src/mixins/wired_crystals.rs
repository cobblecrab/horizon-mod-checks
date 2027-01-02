// An end crystal in this mod's wires blows up, as at anything else that hurts it.
fn wired_crystals(value: (), game: &mut Game<'_>) {
    if game.crystals.is_empty() {
        return value;
    }
    let ticking = game.entity_ticking_area();
    let caught: Vec<u32> = game
        .crystals
        .iter()
        .filter(|crystal| ticking(crystal.position.x.floor() as i32, crystal.position.z.floor() as i32))
        .filter(|crystal| super::nonliving_hurt::mcwfences::wires(game, crystal.bounds()).next().is_some())
        .map(|crystal| crystal.id)
        .collect();
    for id in caught {
        game.command_damage_crystal(id, "minecraft:cactus", DamageKind::Cactus, None, None, None);
    }
    value
}
