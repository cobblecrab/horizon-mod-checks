// Somebody lands on a frame: dust of each half that is on top.
fn like_dust(game: &mut Game<'_>, state: BlockStateId, at: Vec3, count: i32, speed: f64) -> ::core::ops::ControlFlow<()> {
    use crate::game::api_values::fnr_framedblocks_like::{crumbs, each_crumb, making_crumbs};
    if making_crumbs() {
        return ::core::ops::ControlFlow::Continue(());
    }
    let pos = [at.x.floor() as i32, (at.y - 0.2).floor() as i32, at.z.floor() as i32];
    match crumbs(game, state, pos, false) {
        Some(all) => {
            each_crumb(all, |camo| game.landing_dust(camo, at, count, speed));
            ::core::ops::ControlFlow::Break(())
        }
        None => ::core::ops::ControlFlow::Continue(()),
    }
}
