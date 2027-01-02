fn apart_packed(game: &Game<'_>, call: &mod_api::__private::UseOnCall<'_>) {
    if game.remote.is_none() {
        let is_apart = ::mod_packingtape::apart::is(&game.data_block_name(call.pos));
        ::mod_packingtape::apart::seen(call.pos, is_apart.then(|| game.block_entity_nbt(call.pos)).flatten());
    }
}
