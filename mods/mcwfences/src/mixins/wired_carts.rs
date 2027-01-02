// A minecart keeps count of the cactuses it is in, which hurt it for 1 each later in the same tick. This mod's wires count twice.
fn wired_carts(game: &Game<'_>, cart: &mut Minecart) {
    if game.remote.is_none() {
        let hits = super::super::nonliving_hurt::mcwfences::wires(game, cart.bounds()).count();
        for _ in 0..hits {
            cart.cactus_hits += 2;
        }
    }
}
