fn signs_drawn(mut near: Vec<([i32; 3], u32)>, game: &Game<'_>) -> Vec<([i32; 3], u32)> {
    use ::mod_framedblocks::sign;
    for pos in sign::seen() {
        let state = game.world.block(pos[0], pos[1], pos[2]);
        if sign::is_one(&game.res.facts().get(state).name) {
            near.push((pos, state.0));
        } else {
            sign::gone(pos);
        }
    }
    near
}
