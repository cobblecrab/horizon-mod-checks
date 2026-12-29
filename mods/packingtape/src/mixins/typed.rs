fn typed(game: &Game<'_>, pos: [i32; 3], data: &mut ::horizon_core::nbt::Tag) {
    if game.data_block_name(pos) == ::mod_packingtape::rules::PACKAGE {
        ::mod_packingtape::typed(game, data);
    }
}
