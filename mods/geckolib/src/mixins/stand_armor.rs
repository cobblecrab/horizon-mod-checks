fn stand_armor(
    game: &Game<'_>,
    stand: &ArmorStand,
    base: glam::Mat4,
    light: u32,
    skin: &mut Option<&mut horizon_client::mobs::skin::Skin>,
    out: &mut Vec<Vertex>,
) -> ::core::ops::ControlFlow<()> {
    match crate::game::armor_stands::fnr_geckolib_armor::stand(game, stand, base, light, out) {
        Some(rest) => {
            game.armor_stand_armor(&rest, base, light, skin, out);
            ::core::ops::ControlFlow::Break(())
        }
        None => ::core::ops::ControlFlow::Continue(()),
    }
}
