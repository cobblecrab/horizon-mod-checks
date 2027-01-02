// The cactuses that a boat or an experience orb is in. Each of them hurts it for 1, and this mod's wires hurt for 2, so each wire
// is there twice: a boat counts every place once, so the second one says a height that no world has.
fn wired_cells(value: Vec<[i32; 3]>, game: &Game<'_>, bounds: Aabb, name: &str) -> Vec<[i32; 3]> {
    const NOWHERE: i32 = 1_000_000;
    let mut cells = value;
    if name == "minecraft:cactus" {
        for [x, y, z] in mcwfences::wires(game, bounds) {
            cells.extend([[x, y, z], [x, y + NOWHERE, z]]);
        }
    }
    cells
}
