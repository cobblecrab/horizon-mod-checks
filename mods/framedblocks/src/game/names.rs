// The name over what hangs in a framed item frame: `crate::game::names::fnr_framedblocks_names`. Only entities have names in Horizon.
use super::*;
use crate::game::api_values::TryIntoApi;

pub(in crate::game) fn draw(game: &mut Game<'_>, camera: ::glam::DVec3, out: &mut Vec<Vertex>, see_through: &mut Vec<Vertex>) {
    if game.ui.hide_gui {
        return;
    }
    let Some(pos) = game.pick().map(|hit| hit.pos) else { return };
    let [x, y, z] = pos;
    let Ok(state) = game.world.block(x, y, z).try_into_api() else { return };
    let Some((name, at)) = ::mod_framedblocks::held::name(pos, state) else { return };
    let Ok(name) = crate::api_text::to_engine(&name) else { return };
    let lines = [(name.resolve_legacy(), 0.0)];
    let from = ::glam::DVec3::from_array(std::array::from_fn(|axis| f64::from(pos[axis]) + at[axis])) - camera;
    let light = vertex_light(see_through_name_tag_light(game.world.light(x, y, z), false));
    let mut patches = game.name_tag_quads(from, &lines, 0xFF, false, 0, light, NAME_TAG_UNIT, out);
    patches.extend(game.name_tag_quads(from, &lines, faded_name_tag_alpha(None), true, 2, 0, NAME_TAG_UNIT, see_through));
    game.map_patches.extend(patches);
}
