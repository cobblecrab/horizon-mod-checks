fn sent_there(game: &Game<'_>, target: Target, level: super::Dim, pos: [f64; 3]) {
    // Only a player keeps ground in memory.
    if game.guest_uuid_of(target).is_some() {
        ::mod_wits::kept::comes(level.id(), pos);
    }
}
