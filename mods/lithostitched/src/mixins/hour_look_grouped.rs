// The game may pick a look for this creature next: its question about the moon comes without a place.
fn hour_look_grouped(
    mob: &Mob,
) {
    let at = [mob.position.x, mob.position.y, mob.position.z];
    ::mod_lithostitched::atmosphere::look_at(at.map(|part| part.floor() as i32));
}
