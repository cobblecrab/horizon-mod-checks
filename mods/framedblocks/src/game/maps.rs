// The maps in framed item frames: `crate::game::maps::fnr_framedblocks_maps`. Horizon tells players only about the maps they hold and those in
// its own item frames, and a mod can't draw a map.
use ::mod_framedblocks::held::{self, Step};

use super::*;
use crate::game::api_values::TryIntoApi;

/// A map knows an item frame by its entity's number. A block has none: this stays the same for its place, and no entity has one below zero.
fn number([x, y, z]: [i32; 3]) -> i32 {
    let mixed = (x.wrapping_mul(73_428_767) ^ y.wrapping_mul(9_122_713) ^ z.wrapping_mul(438_289)) & 0x3FFF_FFFF;
    -1 - mixed
}

/// What is drawn on the maps that hang in this level, for one player: `FramedItemFrameBlockEntity.tickWithMap`.
pub(in crate::game) fn tell(game: &mut Game<'_>, conn: u32) {
    for (id, pos) in held::gone() {
        if let Some(mut map) = game.map(id) {
            map.removed_from_frame(pos, number(pos));
        }
    }
    let now = game.world.game_time;
    if now % 10 != 0 {
        return;
    }
    let world = &game.world;
    let hung = held::hung(game.dim.id(), |[x, y, z]| world.block(x, y, z).try_into_api().ok());
    if hung.is_empty() {
        return;
    }
    let Some(guest) = game.lan.as_ref().and_then(|host| host.hub.guest(conn).filter(|guest| host.hub.here(guest))) else { return };
    let held: Vec<i32> = guest
        .inventory
        .iter()
        .chain(std::iter::once(&guest.offhand))
        .flatten()
        .filter(|stack| &*stack.item == "minecraft:filled_map")
        .filter_map(map_id)
        .collect();
    let invisible = game.map_invisibility_worn(&guest.armor);
    let mut ids = Vec::new();
    for hung in hung {
        if let Some(mut map) = game.map(hung.map) {
            map.tick_framed(conn, now, held.contains(&hung.map), invisible, Framed { pos: hung.pos, facing: hung.facing, id: number(hung.pos) });
            ids.push(hung.map);
        }
    }
    ids.sort_unstable();
    ids.dedup();
    let Some(host) = game.lan.as_ref() else { return };
    let Some(guest) = host.hub.guest(conn) else { return };
    let kind = |name: &str| host.hub.registry_id("minecraft:map_decoration_type", &format!("minecraft:{name}"));
    for id in ids {
        if let Some(packet) = game.maps.data.get_mut(id).and_then(|mut map| map.update_packet(id, conn, kind)) {
            guest.send(&::horizon_protocol::packets::play::Clientbound::MapItemData(packet));
        }
    }
}

/// Draws the maps in the frames around the camera, the nearest first: only so many maps can be drawn at once.
pub(in crate::game) fn draw(game: &mut Game<'_>, camera: [f64; 3], out: &mut Vec<Vertex>) {
    let world = &game.world;
    let mut maps = held::drawn(|[x, y, z]| world.block(x, y, z).try_into_api().ok());
    if maps.is_empty() {
        return;
    }
    let from = |pos: [i32; 3]| glam::Vec3::from_array(std::array::from_fn(|axis| (f64::from(pos[axis]) - camera[axis]) as f32));
    let far = |pos: [i32; 3]| (from(pos) + 0.5).length_squared();
    maps.retain(|map| {
        let at = from(map.pos);
        far(map.pos) < 64.0 * 64.0 && game.view_frustum.as_ref().is_none_or(|view| view.intersects(at, at + 1.0))
    });
    maps.sort_by(|a, b| far(a.pos).total_cmp(&far(b.pos)));
    for map in maps {
        let mut pose = glam::Mat4::from_translation(from(map.pos));
        for step in map.way {
            pose *= match step {
                Step::Move(by) => glam::Mat4::from_translation(by.into()),
                Step::Turn(axis, degrees) => glam::Mat4::from_axis_angle(axis.into(), degrees.to_radians()),
                Step::Scale(by) => glam::Mat4::from_scale(glam::Vec3::splat(by)),
            };
        }
        let light = map.light.unwrap_or_else(|| {
            let light = game.world.light(map.pos[0], map.pos[1], map.pos[2]);
            u32::from(light >> 4) * 16 | (u32::from(light & 15) * 16) << 8
        });
        game.map_vertices(map.map, true, pose, light, out);
    }
}
