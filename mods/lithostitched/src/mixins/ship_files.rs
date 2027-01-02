// The original's shipwrecks, for commands and structure blocks.
fn ship_files(id: &str, file: Option<Tag>) -> Option<Tag> {
    crate::game::world_gen_snapshot::fnr_litho_ships::read(id, file)
}
