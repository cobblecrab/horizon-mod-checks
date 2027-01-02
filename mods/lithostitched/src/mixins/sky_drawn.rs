// Right after the frame asked the sky's colours.
fn sky_drawn(game: &Game, sky: &mut horizon_client::environment::Sky, partial: f64) {
    crate::game::world_gen_snapshot::fnr_litho_sky::sky(game, sky, partial);
}
