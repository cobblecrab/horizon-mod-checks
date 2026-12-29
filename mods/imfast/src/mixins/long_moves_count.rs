fn long_moves_count(most: i32, game: &Game<'_>) -> i32 {
    if game.lan_acting.is_some() { i32::MAX } else { most }
}
