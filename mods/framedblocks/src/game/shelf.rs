// A click on a framed shelf, and what lies on it: `crate::game::shelf::fnr_framedblocks_shelf`. The game's own click does it, with shelves of its
// own in the place of ours for as long as that runs: a powered row swaps the whole hotbar, over as many as three shelves.
use ::core::ops::ControlFlow::{self, Break, Continue};
use ::horizon_client::chunk::block_entity::Shelf;
use ::mod_framedblocks::insides::{self, Inside};

use super::*;
use crate::game::api_values::TryIntoApi;

type Key = (i32, i32, i32);

/// Where a player's game has what lies on a shelf: `src/mixins/shelf_told.rs` sent it. The server has it as the block's things.
const TOLD: &str = "Items";

fn ours(game: &Game<'_>, key: Key) -> Option<Shelf> {
    let Some(BlockEntity::Mod(own)) = game.world.block_entities.get(&key) else { return None };
    let state = game.world.block(key.0, key.1, key.2).try_into_api().ok()?;
    if own.id().is_empty() || !insides::is_a(state, Inside::Shelf) {
        return None;
    }
    let bottom = matches!(own.nbt.get(&"align_items_to_bottom".into()), Some(::horizon_core::nbt::Tag::Byte(1)));
    let told = own.nbt.get(&TOLD.into()).map(|told| ::horizon_client::save::decode_items(Some(told), 3));
    let items = told.as_ref().unwrap_or(&own.items);
    Some(Shelf { items: ::core::array::from_fn(|slot| items.get(slot).cloned().flatten()), align_to_bottom: bottom })
}

pub(in crate::game) fn click(game: &mut Game<'_>, hit: &Hit) -> ControlFlow<Option<bool>> {
    let [x, y, z] = hit.pos;
    // Those beside it can be in the same row, also when the one clicked is the game's own.
    let near = (-2..=2).flat_map(|by| [(x + by, y, z), (x, y, z + by)]);
    let mut kept: Vec<(Key, BlockEntity)> = Vec::new();
    for key in near {
        if let Some(shelf) = ours(game, key)
            && let Some(there) = game.world.block_entities.get_mut(&key)
        {
            kept.push((key, ::core::mem::replace(there, BlockEntity::Shelf(Box::new(shelf)))));
        }
    }
    if kept.is_empty() {
        return Continue(());
    }
    let result = game.use_shelf(hit);
    for (key, mut own) in kept {
        let Some(there) = game.world.block_entities.get_mut(&key) else { continue };
        let BlockEntity::Shelf(now) = &*there else { continue };
        let items = now.items.to_vec();
        let mut differs = false;
        if let BlockEntity::Mod(own) = &mut own {
            if own.nbt.contains_key(&TOLD.into()) {
                own.nbt.insert(TOLD.into(), ::horizon_client::save::encode_items(&items));
            } else {
                own.items.resize(items.len(), None);
                differs = own.items != items;
                if differs {
                    own.items = items;
                }
            }
        }
        *there = own;
        if differs {
            game.container_changed(key);
        }
    }
    Break(result)
}

/// `ShelfRenderer`, for ours: the game's own does it, one shelf at a time.
pub(in crate::game) fn draw(game: &Game<'_>, camera: ::glam::DVec3, out: &mut Vec<Vertex>) {
    for key in insides::shelves() {
        let at = ::glam::DVec3::new(f64::from(key[0]), f64::from(key[1]), f64::from(key[2]));
        let key = (key[0], key[1], key[2]);
        if at.distance_squared(camera) >= 64.0 * 64.0 {
            continue;
        }
        let Some(shelf) = ours(game, key) else {
            insides::hide([key.0, key.1, key.2]);
            continue;
        };
        let Some(facing) = game.pack.assets.registry.state(game.world.block(key.0, key.1, key.2)).and_then(|state| state.properties.get("facing")) else {
            continue;
        };
        let yaw = shelf_owner_yaw(facing);
        let packed = BlockPos::new(key.0, key.1, key.2).pack() as u64;
        let seed = (packed ^ (packed >> 32)) as i32;
        let light = vertex_light(game.world.light(key.0, key.1, key.2));
        let owner = super::super::item_draw::owner_at([at.x + 0.5, at.y + 0.5, at.z + 0.5], yaw, "");
        for (slot, stack) in shelf.items.iter().enumerate() {
            let Some(stack) = stack else { continue };
            let item = game.resolve_item(stack, DisplayContext::OnShelf, Some(&owner), seed.wrapping_add(slot as i32));
            if item.is_empty() {
                continue;
            }
            let (low, high) = item.bounding_box();
            let up = -low.y - if shelf.align_to_bottom { 0.0 } else { (high.y - low.y) / 2.0 };
            let pose = ::glam::Mat4::from_translation((at - camera).as_vec3() + ::glam::Vec3::splat(0.5))
                * ::glam::Mat4::from_rotation_y((180.0 - yaw).to_radians())
                * ::glam::Mat4::from_translation(::glam::Vec3::new((slot as f32 - 1.0) * 0.3125, if shelf.align_to_bottom { -0.25 } else { 0.0 }, -0.25))
                * ::glam::Mat4::from_scale(::glam::Vec3::splat(0.25))
                * ::glam::Mat4::from_translation(::glam::Vec3::new(0.0, up, 0.0));
            game.submit_item_world(&item, pose, light, out);
        }
    }
}
