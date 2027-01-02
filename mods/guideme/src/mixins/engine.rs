// What GuideME asks about blocks in a scene, saved structures and data, answered with the game's own rules. The blocks of a
// scene are never in the world, so nothing here changes it.
use ::mod_guideme::engine::{Asker, Built, Engine, Face, Place, SIDES, Saved, Shape, Shine, Template, Thing, Wet};
use ::mod_guideme::page::game::Found;
use ::mod_guideme::scene::world::{Cell, Fluid, World};
use horizon_client::command::{
    CommandError, Reader,
    item::parse_stack,
    snbt::{parse_fully, parse_tag_argument},
};
use horizon_assets::resource_source::ResourceSource;
use horizon_client::packs::{self, Pack};
use horizon_client::text::{Style, Text};
use horizon_client::{item_data, items::ItemStack, lang};
use horizon_client::chunk::Chunk;
use horizon_client::mesher::{Mesher, OPAQUE_LAYER, TerrainVertex};
use horizon_client_core::registries::Registries;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::{Arc, OnceLock};
use horizon_core::geometry::Direction;
use horizon_core::nbt::{Compound, Limits, NamedTag, Tag, read_named, write_named};
use horizon_core::position::BlockPos;
use horizon_core::random::LegacyRandom;
use horizon_world::collision_context::EntityContextKind;
use horizon_world::compression::Compression;
use horizon_world::fluid::FluidKind;
use horizon_world::level::classes::Class;
use horizon_world::level::{BlockEntityNeighbors, LevelAccess, TemplateSettings, Ticks, flags};
use horizon_world::registry::BlockStateId;
use horizon_world::worldgen::structure::{BlockInfo, Mirror, Rotation, StructureTemplate, save_nbt};
use mod_api::{BlockState, SceneBlockEntity};

use super::Game;
use crate::game::commands::execute::Source;
use crate::game::structure_blocks::{TemplateEntry, template_size};
use crate::game::Dim;
use crate::game::api_values::{TryIntoApi, TryIntoEngine};

/// The sides of a block in the order of `Direction`, each counterclockwise as seen from the front.
const NIGHT: [[[f32; 3]; 4]; 6] = [
    [[0.0, 0.0, 1.0], [0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 0.0, 1.0]],
    [[0.0, 1.0, 0.0], [0.0, 1.0, 1.0], [1.0, 1.0, 1.0], [1.0, 1.0, 0.0]],
    [[1.0, 1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
    [[0.0, 1.0, 1.0], [0.0, 0.0, 1.0], [1.0, 0.0, 1.0], [1.0, 1.0, 1.0]],
    [[0.0, 1.0, 0.0], [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 1.0, 1.0]],
    [[1.0, 1.0, 1.0], [1.0, 0.0, 1.0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0]],
];

/// The lists that commands know. The game makes its own once a world opens, and a guide can open before that.
fn registries<'a>(game: &'a Game<'_>) -> &'a Registries {
    static BEFORE: OnceLock<Registries> = OnceLock::new();
    if !game.ui.registries.items.is_empty() {
        return &game.ui.registries;
    }
    let make = || {
        let files = [&game.options.resources, &game.ui.vanilla_root].map(|folder| folder.join("command-registries.json"));
        let bytes = files.iter().find_map(|file| std::fs::read(file).ok()).unwrap_or_default();
        let mut made = serde_json::from_slice(&bytes).map(|all| Registries::from_export(&all)).unwrap_or_default();
        made.items = game.res.items().order.iter().map(ToString::to_string).collect();
        made.items.sort();
        let own = horizon_protocol::item::custom::entries().map(|(_, name)| name.to_owned());
        made.persistent_components.extend(own);
        made
    };
    BEFORE.get_or_init(make)
}

/// The block that a face belongs to, the side it looks at most and whether it is on that side's edge.
fn owner(corners: &[[f32; 3]; 4]) -> (Place, usize, bool) {
    let [a, b, c, d] = corners;
    let (one, two): ([f32; 3], [f32; 3]) =
        (std::array::from_fn(|axis| c[axis] - a[axis]), std::array::from_fn(|axis| d[axis] - b[axis]));
    let normal: [f32; 3] = std::array::from_fn(|axis| {
        let (next, last) = ((axis + 1) % 3, (axis + 2) % 3);
        one[next] * two[last] - one[last] * two[next]
    });
    let length = normal.iter().map(|part| part * part).sum::<f32>().sqrt().max(f32::MIN_POSITIVE);
    let normal = normal.map(|part| part / length);
    let middle: [f32; 3] = std::array::from_fn(|axis| (a[axis] + b[axis] + c[axis] + d[axis]) / 4.0);
    let place: Place = std::array::from_fn(|axis| (middle[axis] - normal[axis] * 0.01).floor() as i32);
    let near = |side: usize| (0..3).map(|axis| normal[axis] * SIDES[side][axis] as f32).sum::<f32>();
    let way = (0..6).max_by(|a, b| near(*a).total_cmp(&near(*b))).unwrap_or_default();
    let axis = [1, 1, 2, 2, 0, 0][way];
    let border = place[axis] as f32 + (way % 2) as f32;
    (place, way, near(way) > 0.999 && (middle[axis] - border).abs() < 0.0001)
}

pub(in crate::game) struct Inside<'a, 'g> {
    game: &'a Game<'g>,
    air: BlockStateId,
}

/// A scene as a level of the game. Like `GuidebookLevel` it is only shown.
struct Level<'a, 'g> {
    inside: &'a Inside<'a, 'g>,
    world: &'a mut World,
    random: LegacyRandom,
}

fn at(pos: BlockPos) -> Place {
    [pos.x, pos.y, pos.z]
}

fn pos(place: Place) -> BlockPos {
    BlockPos::new(place[0], place[1], place[2])
}

impl BlockEntityNeighbors for Level<'_, '_> {}

impl LevelAccess for Level<'_, '_> {
    fn is_client_side(&self) -> bool {
        true
    }
    fn block_state(&self, pos: BlockPos) -> BlockStateId {
        self.inside.id(self.world.cells.get(&at(pos)).map(|cell| cell.state))
    }
    fn set_raw(&mut self, pos: BlockPos, state: BlockStateId) -> Option<BlockStateId> {
        let old = self.block_state(pos);
        match self.inside.cell(at(pos), state) {
            Some(mut cell) => {
                // A block that only changes keeps its data. For another block it goes away, right after this.
                if let Some(entity) = self.world.cells.remove(&at(pos)).and_then(|cell| cell.entity)
                    && cell.entity.as_ref().is_some_and(|new| new.id == entity.id)
                {
                    cell.entity = Some(entity);
                }
                self.world.put(at(pos), cell);
            }
            None => self.world.take(at(pos)),
        }
        Some(old)
    }
    fn remove_block_entity(&mut self, pos: BlockPos, _: BlockStateId, _: bool) -> u8 {
        if let Some(entity) = self.world.cells.get_mut(&at(pos)).and_then(|cell| cell.entity.as_mut()) {
            entity.fields = Default::default();
        }
        0
    }
    fn is_loaded(&self, _: BlockPos) -> bool {
        true
    }
    fn random(&mut self) -> &mut LegacyRandom {
        &mut self.random
    }
    fn game_time(&self) -> i64 {
        0
    }
}

impl<'a, 'g> Inside<'a, 'g> {
    pub(in crate::game) fn new(game: &'a Game<'g>) -> Self {
        let air = game.pack.assets.registry.default_state("minecraft:air").expect("air");
        Self { game, air }
    }

    /// The resource packs that are on, the lowest first, and those of the server.
    fn chosen(&self) -> Vec<Pack> {
        let folder = crate::game::packs::packs_dir();
        let all = packs::discover(&self.game.vanilla_root(), &folder);
        let mut chosen = packs::enabled(&all, &self.game.settings.resource_packs);
        chosen.extend_from_slice(&self.game.server_packs.active);
        chosen
    }

    fn id(&self, state: Option<BlockState>) -> BlockStateId {
        state.and_then(|state| state.try_into_engine(&()).ok()).unwrap_or(self.air)
    }

    fn state(&self, id: BlockStateId) -> Option<BlockState> {
        if self.is_air(id) {
            return None;
        }
        id.try_into_api().ok()
    }

    fn is_air(&self, id: BlockStateId) -> bool {
        let name = self.name(id);
        matches!(name, "minecraft:air" | "minecraft:cave_air" | "minecraft:void_air")
    }

    fn name(&self, id: BlockStateId) -> &'static str {
        self.game.pack.assets.registry.state(id).map_or("minecraft:air", |state| &state.name)
    }

    /// The kind of data that a block has. The first list doesn't know decorated pots.
    fn data_kind(&self, id: BlockStateId) -> Option<String> {
        let known = self.game.block_state_block_entity_type(id);
        known.or_else(|| horizon_client::containers::block_entity_type(self.name(id)).map(str::to_owned))
    }

    /// An entity. One that isn't alive is drawn the way Horizon does it in a world: far above it, where nothing is and it's
    /// light.
    fn stand(&self, thing: &Thing, shape: &mut Shape) {
        use horizon_client::entity_nbt::{self, armor_stand_from_nbt, item_entity_from_nbt, item_frame_from_nbt};
        use crate::game::{boats::Boat, dragon, item_draw::owner_at, minecarts::{self, CartKind, Minecart}};
        use horizon_client::{item_render, text_display};
        use horizon_assets::item_model::DisplayContext;
        use glam::{Mat4, Vec3};
        let game = self.game;
        let kind = thing.kind.as_str();
        const UP: f64 = 5000.0;
        const LIGHT: u32 = 0x00F0_00F0;
        let camera = glam::DVec3::new(0.0, UP, 0.0);
        let there = horizon_core::geometry::Vec3::new(0.0, UP, 0.0);
        let mut tag = thing.data.clone();
        tag.insert("id".into(), Tag::String(kind.into()));
        let number = |part: f64| Tag::Double(part.to_bits());
        tag.insert("Pos".into(), Tag::List(vec![number(0.0), number(UP), number(0.0)]));
        let mut tag = Tag::Compound(tag);
        let read = |name: &str| horizon_client::save::number(thing.data.get(&name.into()));
        let state = |name: &str| thing.data.get(&name.into()).and_then(|saved| game.state_from_nbt(saved));
        let mut drawn = Vec::new();
        let feet = thing.place;
        const ID: u32 = u32::MAX;
        let alive = game.res.mob_types().contains_key(kind);
        // `ThrownItemRenderer`: the camera of a scene always looks north, so the item is seen from the south.
        let thrown = |stack: &ItemStack, pose: Mat4, drawn: &mut Vec<_>| {
            let owner = owner_at([0.0, UP, 0.0], 0.0, kind);
            let state = game.resolve_item(stack, DisplayContext::Ground, Some(&owner), ID as i32);
            game.submit_item_world(&state, pose, LIGHT, drawn);
        };
        let carried = |name: &str, own: &str| {
            let saved = thing.data.get(&name.into()).and_then(|saved| game.item_from_saved(saved));
            saved.unwrap_or_else(|| ItemStack::new(own, 1))
        };
        if alive {
            // Java has no picture for a mannequin outside a world.
            if kind == "minecraft:mannequin" {
                return;
            }
            let entity = mod_api::GuiEntity::with_data(kind, thing.data.clone());
            let Ok(mut mob) = game.prepare_gui_entity(&entity) else { return };
            mob.position = horizon_core::geometry::Vec3::new(0.0, 0.0, 0.0);
            mob.previous = mob.position;
            (mob.yaw, mob.previous_yaw) = (thing.yaw, thing.yaw);
            (mob.body_yaw, mob.previous_body_yaw) = (thing.yaw, thing.yaw);
            (mob.head_yaw, mob.previous_head_yaw) = (thing.yaw, thing.yaw);
            (mob.head_pitch, mob.previous_head_pitch) = (thing.pitch, thing.pitch);
            one_tick(&mut mob, thing);
            shine_as_said(game, &mut mob);
            // The original shows what is between two ticks, over and over. Here it's always halfway.
            const HALF: f32 = 0.5;
            game.gui_entity_geometry_at(&mob, HALF, glam::DVec3::ZERO, &mut drawn);
            wolf_armor(game, &mob, HALF, &mut drawn);
            shine_on_body(game, &mob, &mut drawn);
            wear_trims(game, |slot| horizon_client::mobs::finalize::item_stack(&mob, slot));
            // What it holds, a block on its head, a banner, an enderman's block and wings.
            let first = drawn.len();
            game.humanoid_mob_wings_geometry(&mob, glam::DVec3::ZERO, HALF, LIGHT, &mut drawn);
            if drawn.len() > first {
                // Those hang still. After one tick they have only begun to open.
                drawn.truncate(first);
                let worn = mob.extra.slot_stack(horizon_items::equipment::CHEST);
                let base = horizon_client::mobs::render::base_transform(&mob, HALF, glam::DVec3::ZERO);
                let (item, angles) = (worn.map(|worn| &*worn.item), mob.extra.elytra.angles(HALF));
                let shine = game.wings_overlay(worn);
                game.wings_geometry(Some(&mob), HALF, item, worn, None, mob.is_baby(), base, angles, false, LIGHT, shine, &mut drawn);
            }
            // Horizon leaves out the sides of a block that its camera doesn't see. So the blocks are asked for from both ends.
            const FAR: f64 = 64.0;
            for (from, hands) in [(FAR, true), (-FAR, false)] {
                if !hands {
                    mob.extra.equipment[horizon_items::equipment::HEAD] = None;
                }
                let camera = glam::DVec3::new(from * 0.31, from * 0.87, from * 0.53);
                let first = drawn.len();
                game.mob_block_geometry(&mob, camera, f64::from(HALF), LIGHT, hands, None, &mut drawn);
                for corner in &mut drawn[first..] {
                    corner.pos = (Vec3::from_array(corner.pos) + camera.as_vec3()).to_array();
                }
            }
        } else if kind == "minecraft:armor_stand" {
            let Some(mut stand) = armor_stand_from_nbt(&tag, ID) else { return };
            (stand.yaw, stand.previous_yaw) = (thing.yaw, thing.yaw);
            (stand.body_yaw, stand.previous_body_yaw) = (thing.yaw, thing.yaw);
            (stand.pitch, stand.previous_pitch) = (thing.pitch, thing.pitch);
            wear_trims(game, |slot| stand.equipment[slot].clone());
            let mut plate = stand.clone();
            stand.no_base_plate = true;
            ::mod_guideme::engine::work_out(|| game.armor_stand_geometry(camera, 1.0)(&stand, &mut drawn));
            if !plate.no_base_plate {
                // The plate never turns with the stand. Horizon turns it, so it comes from one that looks straight ahead.
                (plate.yaw, plate.previous_yaw, plate.body_yaw, plate.previous_body_yaw) = (0.0, 0.0, 0.0, 0.0);
                plate.equipment = Default::default();
                let mut whole = Vec::new();
                ::mod_guideme::engine::work_out(|| game.armor_stand_geometry(camera, 1.0)(&plate, &mut whole));
                let low = whole.as_chunks::<4>().0.iter().filter(|face| face.iter().all(|corner| corner.pos[1] < 0.07));
                drawn.extend(low.flatten().copied());
            }
        } else if kind == "minecraft:item" {
            let Some(item) = item_entity_from_nbt(&tag, ID, 0.0) else { return };
            let owner = owner_at([0.0, UP, 0.0], 0.0, kind);
            let state = game.resolve_item(&item.stack, DisplayContext::Ground, Some(&owner), ID as i32);
            if state.is_empty() {
                return;
            }
            let (low, high) = state.bounding_box();
            let age = 1.0;
            let bob = (age / 10.0_f32).sin() * 0.1 + 0.1;
            let pose = Mat4::from_translation(Vec3::new(0.0, bob - low.y + 0.0625, 0.0))
                * Mat4::from_rotation_y(item_render::item_spin(age, 0.0));
            let seed = i64::from(game.pack.item_renderer.item_id(&item.stack.item)) + i64::from(item.stack.damage);
            let amount = item_render::rendered_amount(item.stack.count);
            let (copies, count) = item_render::cluster_poses_stack(pose, amount, seed, high.z - low.z);
            for copy in &copies[..count] {
                game.submit_item_world(&state, *copy, LIGHT, &mut drawn);
            }
        } else if matches!(kind, "minecraft:item_frame" | "minecraft:glow_item_frame") {
            if let Tag::Compound(tag) = &mut tag {
                tag.insert("block_pos".into(), Tag::IntArray(vec![0, UP as i32, 0]));
                // A guide has no maps, so the frame shows the item.
                if let Some(Tag::Compound(item)) = tag.get_mut(&"Item".into())
                    && let Some(Tag::Compound(parts)) = item.get_mut(&"components".into())
                {
                    parts.remove(&"minecraft:map_id".into());
                    parts.remove(&"map_id".into());
                }
            }
            let Some(frame) = item_frame_from_nbt(&tag, ID) else { return };
            // It hangs in the middle of a side of its block.
            let step = frame.step().map(|part| f64::from(part) * 0.46875);
            let camera = camera + glam::DVec3::new(0.5 - step[0], 0.5 - step[1], 0.5 - step[2]);
            let mut scratch = Default::default();
            ::mod_guideme::engine::work_out(|| game.frame_geometry(camera, &mut scratch)(&frame, &mut drawn));
        } else if let Some(cart) = CartKind::from_id(kind) {
            let Some(mut cart) = Minecart::from_nbt(&tag, ID, cart) else { return };
            cart.previous = there;
            cart.position = there;
            (cart.yaw, cart.previous_yaw) = (thing.yaw, thing.yaw);
            (cart.pitch, cart.previous_pitch) = (thing.pitch, thing.pitch);
            game.cart_geometry(camera, 1.0)(&cart, &mut drawn);
        } else if let Some(name) =
            kind.strip_prefix("minecraft:").and_then(|name| name.strip_suffix("_boat").or(name.strip_suffix("_raft")))
        {
            let mut boat = Boat::new(ID, name.trim_end_matches("_chest").into(), there, thing.yaw);
            boat.chest = name.ends_with("_chest");
            game.boat_geometry(camera, 1.0, &mut String::new())(&boat, &mut drawn);
        } else {
            match kind.strip_prefix("minecraft:").unwrap_or(kind) {
                "egg" | "ender_pearl" | "snowball" | "experience_bottle" | "splash_potion" | "lingering_potion" => {
                    thrown(&carried("Item", kind), Mat4::IDENTITY, &mut drawn);
                }
                "eye_of_ender" => {
                    thrown(&carried("Item", "minecraft:ender_eye"), Mat4::IDENTITY, &mut drawn);
                }
                "fireball" | "small_fireball" => {
                    let size = if kind == "minecraft:fireball" { 3.0 } else { 0.75 };
                    thrown(&carried("Item", "minecraft:fire_charge"), Mat4::from_scale(Vec3::splat(size)), &mut drawn);
                }
                "firework_rocket" => {
                    let mut pose = Mat4::IDENTITY;
                    if entity_nbt::flag(&tag, "ShotAtAngle") {
                        pose = Mat4::from_rotation_z(std::f32::consts::PI)
                            * Mat4::from_rotation_y(std::f32::consts::PI)
                            * Mat4::from_rotation_x(std::f32::consts::FRAC_PI_2);
                    }
                    thrown(&carried("FireworksItem", "minecraft:firework_rocket"), pose, &mut drawn);
                }
                "dragon_fireball" => {
                    let Some(at) = game.gui.atlas.sprites.get("entity/enderdragon/dragon_fireball") else { return };
                    let corner = |x: f32, y: f32| std::array::from_fn(|axis| [x, y, 0.0][axis] + feet[axis] as f32);
                    let made = Face {
                        corners: [corner(-1.0, -0.5), corner(1.0, -0.5), corner(1.0, 1.5), corner(-1.0, 1.5)],
                        uv: [[at.u0, at.v1], [at.u1, at.v1], [at.u1, at.v0], [at.u0, at.v0]],
                        colors: [u32::MAX; 4],
                        shine: None,
                    };
                    let turned = [0, 3, 2, 1];
                    // The original says that its front looks up. So the back gets the light of a side that looks down.
                    let back = Face {
                        corners: turned.map(|at| made.corners[at]),
                        uv: turned.map(|at| made.uv[at]),
                        colors: [crate::game::native_scene::shaded(u32::MAX, entity_shade(Vec3::NEG_Y)); 4],
                        shine: None,
                    };
                    shape.solid.extend([made, back]);
                }
                "arrow" | "spectral_arrow" | "trident" | "wind_charge" | "breeze_wind_charge" | "wither_skull" | "shulker_bullet" => {
                    let made = match kind {
                        "minecraft:trident" => {
                            use horizon_client::projectiles::{Projectile, ProjectileKind};
                            Some(Projectile::new(ProjectileKind::Trident { critical: false }, there, None))
                        }
                        "minecraft:arrow" | "minecraft:spectral_arrow" => {
                            entity_nbt::arrow_from_nbt(&tag, None, |_| None).map(|(arrow, _)| arrow)
                        }
                        "minecraft:shulker_bullet" => entity_nbt::spit_or_bullet_from_nbt(&tag, None, None),
                        _ => entity_nbt::fireball_from_nbt(&tag, None),
                    };
                    let Some(mut made) = made else { return };
                    made.id = 0;
                    made.age = 1;
                    (made.fire_ticks, made.synced_fire) = (0, false);
                    if let Some(arrow) = &mut made.arrow {
                        (arrow.fire_ticks, arrow.synced_fire) = (0, false);
                    }
                    (made.previous, made.position) = (there, there);
                    (made.yaw, made.previous_yaw) = (thing.yaw, thing.yaw);
                    (made.pitch, made.previous_pitch) = (thing.pitch, thing.pitch);
                    game.projectile_drawer(camera, 0.0)(&made, &mut drawn);
                }
                "llama_spit" => {
                    let Some(at) = game.gui.atlas.sprites.get("entity/llama/llama_spit") else { return };
                    let pose = Mat4::from_translation(Vec3::new(0.0, 0.15, 0.0))
                        * Mat4::from_rotation_y((thing.yaw - 90.0).to_radians())
                        * Mat4::from_rotation_z(thing.pitch.to_radians());
                    // `LlamaSpitModel.createBodyLayer`
                    for low in [[-4, 0, 0], [0, -4, 0], [0, 0, -4], [0, 0, 0], [2, 0, 0], [0, 2, 0], [0, 0, 2]] {
                        cube(low.map(|part| part as f32), [2.0; 3], [64.0, 32.0], |corners, normal, uv| {
                            let place = |[u, v]: [f32; 2]| [at.u0 + (at.u1 - at.u0) * u, at.v0 + (at.v1 - at.v0) * v];
                            let way = pose.transform_vector3(normal);
                            for turned in [false, true] {
                                let order = if turned { [0, 3, 2, 1] } else { [0, 1, 2, 3] };
                                let shade = entity_shade(if turned { -way } else { way });
                                shape.solid.push(Face {
                                    corners: order.map(|corner| {
                                        let point = pose.transform_point3(corners[corner] / 16.0);
                                        std::array::from_fn(|axis| point[axis] + feet[axis] as f32)
                                    }),
                                    uv: order.map(|corner| place(uv[corner])),
                                    colors: [crate::game::native_scene::shaded(u32::MAX, shade); 4],
                                    shine: None,
                                });
                            }
                        });
                    }
                }
                "end_crystal" => {
                    let target = match thing.data.get(&"beam_target".into()) {
                        Some(Tag::IntArray(at)) if at.len() == 3 => {
                            Some([at[0], at[1] + UP as i32, at[2]])
                        }
                        _ => None,
                    };
                    // The beam goes to a block of the guide, seen from where the crystal is.
                    let place = [thing.place[0], thing.place[1] + UP, thing.place[2]];
                    let crystal = dragon::Crystal {
                        attachment_lifetime: Default::default(),
                        join: Default::default(),
                        id: 0,
                        position: horizon_core::geometry::Vec3::new(place[0], place[1], place[2]),
                        show_bottom: read("ShowBottom").is_none_or(|shown| shown != 0),
                        time: 1,
                        beam: target,
                        invulnerable: false,
                        fire_ticks: 0,
                        fall: Default::default(),
                        motion: horizon_core::geometry::Vec3::ZERO,
                        rotation: [0.0; 2],
                    };
                    game.end_crystal_geometry(place.into())(&crystal, &mut drawn);
                    if let Some(target) = target {
                        // `EnderDragonRenderer.submitCrystalBeams`: in the original its light depends on where it goes.
                        let bob = f64::from(horizon_client::end_crystal::y(1.0));
                        let [x, y, z]: [f32; 3] =
                            std::array::from_fn(|axis| (place[axis] - f64::from(target[axis]) - 0.5) as f32);
                        let (y, quarter) = (y + bob as f32, std::f32::consts::FRAC_PI_2);
                        let way = glam::Quat::from_rotation_y(-z.atan2(x) - quarter)
                            * glam::Quat::from_rotation_x(-x.hypot(z).atan2(y) - quarter)
                            * Vec3::NEG_Y;
                        let shade = entity_shade(way);
                        for corner in drawn.iter_mut().filter(|corner| corner.layer & 0xFFFF == 6) {
                            corner.color = crate::game::native_scene::shaded(corner.color, shade);
                        }
                    }
                }
                "ender_dragon" => {
                    let mut dragon = dragon::Dragon::new(there, thing.yaw, 0);
                    // Halfway its tick, with the wings as they are then.
                    (dragon.old_flap, dragon.flap) = (0.0, 0.2);
                    let mut eyes = Vec::new();
                    game.dragon_geometry(&dragon, camera, 0.5, &mut drawn, &mut eyes);
                    drawn.extend(eyes);
                }
                "falling_block" => {
                    let registry = &game.pack.assets.registry;
                    let Some(own) = state("BlockState").or_else(|| registry.default_state("minecraft:sand")) else { return };
                    let corner = Mat4::from_translation(Vec3::new(-0.5, 0.0, -0.5));
                    let start = horizon_core::random::position_seed(self::pos(thing.place.map(|part| part.floor() as i32)));
                    // A guide has no meadow and no forest, so grass and leaves stay grey here.
                    game.tinted_block_model_vertices(own, start, corner, |_| LIGHT, false, |_| None, &mut drawn);
                }
                "tnt" => {
                    let registry = &game.pack.assets.registry;
                    let Some(own) = state("block_state").or_else(|| registry.default_state("minecraft:tnt")) else { return };
                    // Halfway its tick. Only at the very start of one it can still be the colour of the tick before.
                    let left = read("fuse").unwrap_or(80) as i16 as f32 - 1.0 + 0.5;
                    let grown = (1.0 - left / 10.0).clamp(0.0, 1.0);
                    let grown = if left < 10.0 { 1.0 + grown.powi(4) * 0.3 } else { 1.0 };
                    let pose = Mat4::from_translation(Vec3::new(0.0, 0.5, 0.0))
                        * Mat4::from_scale(Vec3::splat(grown))
                        * Mat4::from_translation(Vec3::splat(-0.5));
                    game.block_model_vertices(own, 42, pose, LIGHT, true, &mut drawn);
                    if (left / 5.0) as i32 % 2 == 0 {
                        // The white of the flash: three quarters of the colour.
                        let white = horizon_client::gfx::lightning::white_uv(&game.gui.atlas.font.white());
                        let mut flash = drawn.clone();
                        for corner in &mut flash {
                            (corner.uv, corner.color) = (white, 0xBFFF_FFFF);
                            corner.normal = [0; 4];
                        }
                        drawn.extend(flash);
                    }
                }
                "leash_knot" => {
                    let sprites = &game.gui.atlas.sprites;
                    let model = game.entity_models.leash_knot.as_ref();
                    let (Some(model), Some(at)) = (model, sprites.get("entity/lead_knot/lead_knot")) else { return };
                    let pose = Mat4::from_scale(Vec3::new(-1.0, -1.0, 1.0));
                    let poses = horizon_client::mobs::anim::Poses::new(model);
                    let at = [at.u0, at.v0, at.u1, at.v1];
                    horizon_client::mobs::render::draw(model, pose, &poses, at, u32::MAX, LIGHT, 0, &mut drawn);
                }
                "block_display" | "item_display" => {
                    use horizon_client::save::text;
                    let (translation, left_rotation, scale, right_rotation) = thing
                        .data
                        .get(&"transformation".into())
                        .and_then(text_display::transformation)
                        .unwrap_or(([0.0; 3], [0.0, 0.0, 0.0, 1.0], [1.0; 3], [0.0, 0.0, 0.0, 1.0]));
                    let named = |name: &str, all: &[&str]| {
                        let named = text(thing.data.get(&name.into()));
                        named.and_then(|named| all.iter().position(|one| *one == named)).unwrap_or(0)
                    };
                    let display = text_display::TextDisplayData {
                        translation,
                        left_rotation,
                        scale,
                        right_rotation,
                        billboard: named("billboard", &["fixed", "vertical", "horizontal", "center"]) as u8,
                        ..Default::default()
                    };
                    // A display that turns to the player turns to where the player looks in the world, in Java too.
                    let pose = display.matrix([thing.yaw, thing.pitch], [game.view.y_rot, game.view.x_rot]);
                    if kind == "minecraft:block_display" {
                        let Some(own) = state("block_state").filter(|own| !self.is_air(*own)) else { return };
                        game.block_model_vertices(own, 42, pose, LIGHT, true, &mut drawn);
                        if crate::game::text_displays::has_special_model(self.name(own).trim_start_matches("minecraft:")) {
                            game.special_block_model(own, pose, minecarts::special_light(LIGHT), &mut drawn);
                        }
                    } else {
                        let saved = thing.data.get(&"item".into()).and_then(|saved| game.item_from_saved(saved));
                        let Some(stack) = saved else { return };
                        const WAYS: [DisplayContext; 10] = [
                            DisplayContext::None,
                            DisplayContext::ThirdPersonLeftHand,
                            DisplayContext::ThirdPersonRightHand,
                            DisplayContext::FirstPersonLeftHand,
                            DisplayContext::FirstPersonRightHand,
                            DisplayContext::Head,
                            DisplayContext::Gui,
                            DisplayContext::Ground,
                            DisplayContext::Fixed,
                            DisplayContext::OnShelf,
                        ];
                        let way = WAYS[named("item_display", &[
                            "none", "thirdperson_lefthand", "thirdperson_righthand", "firstperson_lefthand",
                            "firstperson_righthand", "head", "gui", "ground", "fixed", "on_shelf",
                        ])];
                        let state = game.resolve_item(&stack, way, None, ID as i32);
                        let pose = pose * Mat4::from_rotation_y(std::f32::consts::PI);
                        game.submit_item_world(&state, pose, LIGHT, &mut drawn);
                    }
                }
                "painting" => {
                    self.painting(thing, &mut shape.solid);
                }
                "lightning_bolt" => {
                    let white = horizon_client::gfx::lightning::white_uv(&game.gui.atlas.font.white());
                    bolt(feet, white, &mut shape.shine);
                }
                _ => {}
            }
        }
        let still = game.glint().map_or([0.0; 2], |glint| glint.uv([0.0; 2]));
        for face in drawn.as_chunks::<4>().0 {
            use horizon_client::mobs::render::{ARMOR_GLINT, ARMOR_GLINT_ONLY};
            // What only the drawing of a world knows: an enchantment's shine, or a picture that goes on and on.
            let layer = face[0].layer & 0xFFFF;
            let shines = match layer {
                ARMOR_GLINT | ARMOR_GLINT_ONLY => Some(true),
                7 | 8 | horizon_client::gfx::TRANSLUCENT_GLINT_ITEM_OVERLAY => Some(false),
                _ => None,
            };
            if face[0].layer == horizon_client::gfx::ENERGY_SWIRL_OVERLAY {
                swirl(game, kind, face, feet, &mut shape.shine);
                continue;
            }
            let beam = !alive && layer == 6;
            if !alive && shines.is_none() && !beam && !matches!(layer, 0..=5 | 32) {
                continue;
            }
            // A face with a side of its own gets its light here, `minecraft_mix_light`. The others have it already.
            let [x, y, z, lit] = face[0].normal;
            let way = glam::Vec3::new(f32::from(x), f32::from(y), f32::from(z)).normalize_or_zero();
            // `RenderTypes.breezeWind` is as light on every side. A breeze's eyes aren't, though they shine.
            let on = |name: &str| {
                game.gui.atlas.sprites.get(name).is_some_and(|at| {
                    face.iter().all(|corner| (at.u0..=at.u1).contains(&corner.uv[0]) && (at.v0..=at.v1).contains(&corner.uv[1]))
                })
            };
            let wind = match kind {
                "minecraft:breeze" => on("entity/breeze/breeze_wind"),
                _ => kind.ends_with("wind_charge"),
            };
            let eyes = kind == "minecraft:breeze" && on("entity/breeze/breeze_eyes");
            let way = if eyes {
                let [a, b, c, _] = face.each_ref().map(|corner| glam::Vec3::from_array(corner.pos));
                (b - a).cross(c - a).normalize_or_zero()
            } else {
                way
            };
            let lit = eyes || lit.unsigned_abs() >= 64 && !wind;
            let shade = |way: glam::Vec3| if lit { entity_shade(way) } else { 1.0 };
            let colors = |shade: f32| face.each_ref().map(|corner| crate::game::native_scene::shaded(corner.color, shade));
            let made = Face {
                corners: face.each_ref().map(|corner| std::array::from_fn(|axis| corner.pos[axis] + feet[axis] as f32)),
                uv: face.each_ref().map(|corner| corner.uv),
                colors: colors(shade(way)),
                shine: shines.map(|armor| Shine {
                    places: face.each_ref().map(|corner| {
                        let [u, v] = corner.glint_uv;
                        if armor { [u, v] } else { [u - still[0], v - still[1]] }
                    }),
                    armor,
                }),
            };
            if beam {
                let part = |bits: u32| (bits & 0xFFFF) as f32 / 65535.0;
                shape.solid.extend(made.repeated(part(face[0].light), part(face[0].light >> 16)));
                continue;
            }
            let mut add = |made: Face| {
                if layer != ARMOR_GLINT_ONLY {
                    shape.solid.push(Face { shine: None, ..made });
                }
                if made.shine.is_some() {
                    shape.shine.push(made);
                }
            };
            add(made);
            if !horizon_client::mesher::culls_back(face[0].normal) {
                let turned = [0, 3, 2, 1];
                add(Face {
                    corners: turned.map(|at| made.corners[at]),
                    uv: turned.map(|at| made.uv[at]),
                    colors: turned.map(|at| colors(shade(-way))[at]),
                    shine: made.shine.map(|shine| Shine { places: turned.map(|at| shine.places[at]), ..shine }),
                });
            }
        }
    }

    /// How high something is after it moved up or down. It stops on the first block below it.
    fn fallen(&self, world: &World, feet: [f64; 3], wide: f64, way: f64) -> f64 {
        let end = feet[1] + way;
        if way >= 0.0 {
            return end;
        }
        let cells = |axis: usize| (feet[axis] - wide / 2.0).floor() as i32..=(feet[axis] + wide / 2.0).floor() as i32;
        let mut stop = end;
        for y in end.floor() as i32 - 1..=feet[1].floor() as i32 {
            for (x, z) in cells(0).flat_map(|x| cells(2).map(move |z| (x, z))) {
                let shape = self.game.collision.cached_shapes().cached_shape(self.id(world.cells.get(&[x, y, z]).map(|cell| cell.state)));
                let Some(shape) = shape.ok().flatten() else { continue };
                for part in shape.boxes() {
                    let (low, high) = (part.min_position(), part.max_position());
                    let over = |at: f64, cell: i32, low: f64, high: f64| {
                        at + wide / 2.0 > f64::from(cell) + low && at - wide / 2.0 < f64::from(cell) + high
                    };
                    let top = f64::from(y) + high.y;
                    if over(feet[0], x, low.x, high.x) && over(feet[2], z, low.z, high.z) && top <= feet[1] + 1.0e-7 {
                        stop = stop.max(top);
                    }
                }
            }
        }
        stop
    }

    /// A painting where it hangs, and the name of its picture.
    fn hung(&self, thing: &Thing) -> Option<(horizon_client::entities::Painting, String)> {
        let read = |name: &str| thing.data.get(&name.into());
        let variant = horizon_client::save::text(read("variant")).unwrap_or_else(|| "minecraft:kebab".into());
        let variant = if variant.contains(':') { variant } else { format!("minecraft:{variant}") };
        let variants = self.game.painting_variants();
        let variant = variants.get(&variant).or_else(|| variants.get("minecraft:kebab"))?;
        let (space, path) = variant.asset.split_once(':').unwrap_or(("minecraft", &variant.asset));
        let name = if space == "minecraft" { format!("painting/{path}") } else { format!("{space}:painting/{path}") };
        let hung = horizon_client::entities::Painting {
            attachment_lifetime: Default::default(),
            join: Default::default(),
            id: 0,
            pos: thing.place.map(|part| part.floor() as i32),
            facing: (horizon_client::save::number(read("facing")).unwrap_or(0) as i8 % 4).unsigned_abs(),
            variant: "".into(),
            width: variant.width,
            height: variant.height,
            check_interval: 0,
            size_answer: None,
        };
        Some((hung, name))
    }

    /// `PaintingRenderer.renderPainting`.
    fn painting(&self, thing: &Thing, faces: &mut Vec<Face>) {
        let Some((hung, name)) = self.hung(thing) else { return };
        let sprites = &self.game.gui.atlas.sprites;
        let (Some(front), Some(back)) = (sprites.get(&name), sprites.get("painting/back")) else { return };
        let (low, high) = hung.bounds();
        let middle: [f32; 3] = std::array::from_fn(|axis| ((low[axis] + high[axis]) / 2.0) as f32);
        let turned = glam::Quat::from_rotation_y((180.0 - f32::from(hung.facing) * 90.0).to_radians());
        let (wide, tall) = (hung.width, hung.height);
        let on = |at: &horizon_client::hud::Rect, u: f32, v: f32| [at.u0 + (at.u1 - at.u0) * u, at.v0 + (at.v1 - at.v0) * v];
        let thick = 0.03125;
        let mut face = |corners: [[f32; 3]; 4], uv: [[f32; 2]; 4]| {
            let points = corners.map(|corner| turned * glam::Vec3::from_array(corner));
            let normal = (points[1] - points[0]).cross(points[2] - points[0]).normalize_or_zero();
            let shade = entity_shade(normal);
            faces.push(Face {
                corners: points.map(|point| std::array::from_fn(|axis| point[axis] + middle[axis])),
                uv,
                colors: [crate::game::native_scene::shaded(u32::MAX, shade); 4],
                shine: None,
            });
        };
        for (column, row) in (0..wide).flat_map(|column| (0..tall).map(move |row| (column, row))) {
            let (left, below) = (column as f32 - wide as f32 / 2.0, row as f32 - tall as f32 / 2.0);
            let (right, above) = (left + 1.0, below + 1.0);
            let across = |column: i32| (wide - column) as f32 / wide as f32;
            let down = |row: i32| (tall - row) as f32 / tall as f32;
            let (u0, u1, v0, v1) = (across(column), across(column + 1), down(row), down(row + 1));
            face(
                [[right, below, -thick], [left, below, -thick], [left, above, -thick], [right, above, -thick]],
                [on(front, u1, v0), on(front, u0, v0), on(front, u0, v1), on(front, u1, v1)],
            );
            face(
                [[right, above, thick], [left, above, thick], [left, below, thick], [right, below, thick]],
                [on(back, 1.0, 0.0), on(back, 0.0, 0.0), on(back, 0.0, 1.0), on(back, 1.0, 1.0)],
            );
            let long = [on(back, 0.0, 0.0), on(back, 1.0, 0.0), on(back, 1.0, 0.0625), on(back, 0.0, 0.0625)];
            if row == tall - 1 {
                face([[right, above, -thick], [left, above, -thick], [left, above, thick], [right, above, thick]], long);
            }
            if row == 0 {
                face([[right, below, thick], [left, below, thick], [left, below, -thick], [right, below, -thick]], long);
            }
            let high = [on(back, 0.0625, 0.0), on(back, 0.0625, 1.0), on(back, 0.0, 1.0), on(back, 0.0, 0.0)];
            if column == wide - 1 {
                face([[right, above, thick], [right, below, thick], [right, below, -thick], [right, above, -thick]], high);
            }
            if column == 0 {
                face([[left, above, -thick], [left, below, -thick], [left, below, thick], [left, above, thick]], high);
            }
        }
    }

    /// Everything a scene has to know of a block, or None for air.
    fn cell(&self, place: Place, id: BlockStateId) -> Option<Cell> {
        let state = self.state(id)?;
        let (game, name) = (self.game, self.name(id));
        let facts = game.res.facts().get(id);
        let shape = game.collision.cached_shapes().context_outline_shape(id, EntityContextKind::Other);
        let boxes: Vec<[f64; 6]> = match shape {
            Some(shape) => shape
                .boxes()
                .iter()
                .map(|part| {
                    let (min, max) = (part.min_position(), part.max_position());
                    [min.x, min.y, min.z, max.x, max.y, max.z]
                })
                .collect(),
            None => facts.outline.to_vec(),
        };
        // Flowers and grass stand a bit beside the middle, at each place in another way.
        let moved = match facts.outline_offset {
            true => game.pack.context.tables.offset(id, place[0], place[2]).unwrap_or_default(),
            false => [0.0; 3],
        };
        let fluid = game.res.behaviours().fluid(id);
        let entity = self
            .data_kind(id)
            .and_then(|kind: String| mod_api::Identifier::parse(&kind).ok())
            .map(|kind| SceneBlockEntity::new(kind, Default::default()));
        let has_data = entity.is_some();
        Some(Cell {
            state,
            entity,
            hidden: facts.render_shape == horizon_client::blocks::RenderShape::Invisible && !has_data,
            outline: boxes.iter().map(|part| std::array::from_fn(|side| part[side] + moved[side % 3])).collect(),
            fluid: (fluid.amount() > 0)
                .then(|| Fluid { kind: fluid.kind().name().to_string(), height: fluid.amount() as f32 / 9.0 }),
            name: self.key(name),
        })
    }

    /// The key of a block's name. A block on a wall mostly shares the name of the one that stands.
    fn key(&self, name: &str) -> String {
        let (space, path) = name.split_once(':').unwrap_or(("minecraft", name));
        let own = format!("block.{space}.{}", path.replace('/', "."));
        if !path.contains("wall_") {
            return own;
        }
        let keeps = match space {
            "minecraft" => path.ends_with("_coral_wall_fan"),
            _ => horizon_client::lang::has(&own),
        };
        if keeps { own } else { own.replacen("wall_", "", 1) }
    }

    fn level<'b>(&'b self, world: &'b mut World) -> Level<'b, 'g> {
        Level { inside: self, world, random: LegacyRandom::new(0) }
    }
}

/// `minecraft_mix_light` with the two lights of a world: how light a side is that looks `way`.
fn entity_shade(way: glam::Vec3) -> f32 {
    use horizon_client::block_entity_render::{diffuse, diffuse_lights};
    diffuse(way, diffuse_lights(false))
}

/// `ModelPart.Cube`: the corners, the way it looks and the places of each side, for a picture of this `size`. The box
/// starts at `low`, and its picture in the corner of the whole one.
fn cube(
    low: [f32; 3],
    long: [f32; 3],
    size: [f32; 2],
    mut face: impl FnMut([glam::Vec3; 4], glam::Vec3, [[f32; 2]; 4]),
) {
    let [w, h, d] = long;
    // Each corner is one end or the other of the three edges.
    let at = |corner: u8| {
        glam::Vec3::from_array(std::array::from_fn(|axis| {
            low[axis] + if corner >> axis & 1 == 1 { long[axis] } else { 0.0 }
        }))
    };
    let sides: [([u8; 4], [f32; 3], [f32; 4]); 6] = [
        ([5, 4, 0, 1], [0.0, -1.0, 0.0], [d, 0.0, d + w, d]),
        ([3, 2, 6, 7], [0.0, 1.0, 0.0], [d + w, d, d + w + w, 0.0]),
        ([0, 4, 6, 2], [-1.0, 0.0, 0.0], [0.0, d, d, d + h]),
        ([1, 0, 2, 3], [0.0, 0.0, -1.0], [d, d, d + w, d + h]),
        ([5, 1, 3, 7], [1.0, 0.0, 0.0], [d + w, d, d + w + d, d + h]),
        ([4, 5, 7, 6], [0.0, 0.0, 1.0], [d + w + d, d, d + w + d + w, d + h]),
    ];
    for (corners, way, [u0, v0, u1, v1]) in sides {
        let uv = [[u1, v0], [u0, v0], [u0, v1], [u1, v1]].map(|[u, v]| [u / size[0], v / size[1]]);
        face(corners.map(at), way.into(), uv);
    }
}

/// `LightningBoltRenderer.submit`. The game adds its light to what is behind it; here it's as clear as looks the same on
/// the dark of a scene.
fn bolt(feet: [f64; 3], white: [f32; 2], faces: &mut Vec<Face>) {
    use horizon_core::random::RandomSource;
    // `RenderTypes.lightning` adds its light to what is behind it: 0.45, 0.45 and 0.5, 30 percent of it. The
    // highest byte is how much of what is behind the scene it hides.
    const COLOR: u32 = 0x1726_2222;
    let mut random = LegacyRandom::new(0);
    let mut next = |random: &mut LegacyRandom, range: i32| (random.next_int_bound(range).unwrap_or(0) - range / 2) as f32;
    let (mut xs, mut zs, mut end) = ([0.0; 8], [0.0; 8], [0.0; 2]);
    for part in (0..8).rev() {
        (xs[part], zs[part]) = (end[0], end[1]);
        end[0] += next(&mut random, 11);
        end[1] += next(&mut random, 11);
    }
    for layer in 0..4 {
        let mut random = LegacyRandom::new(0);
        for branch in 0..3 {
            let first = 7 - branch;
            let last = if branch == 0 { 0 } else { first - 2 };
            let (mut x, mut z) = (xs[first] - end[0], zs[first] - end[1]);
            for part in (last..=first).rev() {
                let above = [x, z];
                let range = if branch == 0 { 11 } else { 31 };
                x += next(&mut random, range);
                z += next(&mut random, range);
                let thick = 0.1 + layer as f32 * 0.2;
                let (mut top, mut bottom) = (thick, thick);
                if branch == 0 {
                    top *= part as f32 * 0.1 + 1.0;
                    bottom *= (part as f32 - 1.0) * 0.1 + 1.0;
                }
                for sides in [[-1.0, -1.0, 1.0, -1.0], [1.0, -1.0, 1.0, 1.0], [1.0, 1.0, -1.0, 1.0], [-1.0, 1.0, -1.0, -1.0]] {
                    let low = part as f32 * 16.0;
                    let at = |from: [f32; 2], up: f32, side: [f32; 2], wide: f32| {
                        let point = [from[0] + side[0] * wide, up, from[1] + side[1] * wide];
                        std::array::from_fn(|axis| point[axis] + feet[axis] as f32)
                    };
                    let (one, two) = ([sides[0], sides[1]], [sides[2], sides[3]]);
                    faces.push(Face {
                        corners: [
                            at([x, z], low, one, bottom),
                            at(above, low + 16.0, one, top),
                            at(above, low + 16.0, two, top),
                            at([x, z], low, two, bottom),
                        ],
                        uv: [white; 4],
                        colors: [COLOR; 4],
                        shine: None,
                    });
                }
            }
        }
    }
}

/// `EnergySwirlLayer`: the light around a charged creeper and a wither with armour. It moves over them and starts again,
/// but here everything stands still. So it's at its start, where the whole picture fits.
fn swirl(game: &Game<'_>, kind: &str, face: &[horizon_client::mesher::Vertex; 4], feet: [f64; 3], faces: &mut Vec<Face>) {
    // How far it had moved: `energy_swirl` in `horizon_client::mobs::render`, one and a half ticks old.
    let (name, moved) = match kind {
        "minecraft:wither" => ("entity/wither/wither_armor", 0.03_f32.cos() * 3.0 % 1.0),
        _ => ("entity/creeper/creeper_armor", 0.015),
    };
    let Some(at) = game.gui.atlas.sprites.get(name) else { return };
    let made = Face {
        corners: face.each_ref().map(|corner| std::array::from_fn(|axis| corner.pos[axis] + feet[axis] as f32)),
        uv: face.each_ref().map(|corner| {
            let [u, v] = [(corner.uv[0] - moved).clamp(0.0, 1.0), (corner.uv[1] - 0.015).clamp(0.0, 1.0)];
            [at.u0 + u * (at.u1 - at.u0), at.v0 + v * (at.v1 - at.v0)]
        }),
        colors: [0xFF80_8080; 4],
        shine: None,
    };
    let turned = [0, 3, 2, 1];
    faces.extend([made, Face { corners: turned.map(|at| made.corners[at]), uv: turned.map(|at| made.uv[at]), ..made }]);
}

/// Asks for the patterns on what is worn, `ArmorStandAssets::trim_texture`.
fn wear_trims(game: &Game<'_>, worn: impl Fn(usize) -> Option<ItemStack>) {
    use horizon_client::{item_data, item_sync, trims::TrimTexture};
    use horizon_items::equipment::{ARMOR, LEGS};
    let assets = &game.armor_stand_assets;
    for slot in ARMOR {
        let Some(stack) = worn(slot) else { continue };
        let Some(trim) = stack.extra.as_ref().and_then(|extra| extra.trim.as_ref()) else { continue };
        let Some((material, pattern)) = item_data::trim::named(trim) else { continue };
        let Some(asset) = item_sync::equippable(&stack, game.res.items()).and_then(|worn| worn.asset_id) else { continue };
        let others = assets.trim_overrides.get(&asset).map_or(&[][..], Vec::as_slice);
        let kind = if slot == LEGS { "humanoid_leggings" } else { "humanoid" };
        if let Some(made) = TrimTexture::resolve(&assets.trims, others, material, pattern, kind) {
            ::mod_guideme::engine::wear((made.texture, made.palette));
        }
    }
}

/// The layers of what a mob wears on its body or as a saddle, for every kind of mob.
fn body_layers<'a>(game: &'a Game<'_>, worn: &ItemStack) -> Vec<&'a [(String, Option<u32>)]> {
    let asset = horizon_client::item_sync::equippable(worn, game.res.items()).and_then(|worn| worn.asset_id);
    let kinds = asset.and_then(|asset| game.armor_stand_assets.equipment.get(&asset));
    kinds.map(|kinds| kinds.values().map(Vec::as_slice).collect()).unwrap_or_default()
}

/// Whether a face is on this picture.
fn is_on(game: &Game<'_>, face: &[horizon_client::mesher::Vertex; 4], picture: &str) -> bool {
    game.gui.atlas.sprites.get(picture).is_some_and(|at| {
        face.iter().all(|corner| (at.u0..=at.u1).contains(&corner.uv[0]) && (at.v0..=at.v1).contains(&corner.uv[1]))
    })
}

/// `WolfArmorLayer` shows a wolf's armour also when nobody owns the wolf. Horizon only does so for a tame one.
fn wolf_armor(game: &Game<'_>, mob: &horizon_client::mobs::Mob, partial: f32, drawn: &mut Vec<horizon_client::mesher::Vertex>) {
    if mob.species() != horizon_client::mobs::Species::Wolf || mob.extra.tame || mob.is_baby() {
        return;
    }
    let Some(worn) = mob.extra.slot_stack(horizon_items::equipment::BODY) else { return };
    let mut owned = mob.clone();
    owned.extra.tame = true;
    let mut whole = Vec::new();
    game.gui_entity_geometry_at(&owned, partial, glam::DVec3::ZERO, &mut whole);
    let layers = body_layers(game, worn);
    let cracks = ["high", "medium", "low"].map(|level| format!("entity/wolf/wolf_armor_crackiness_{level}"));
    for face in whole.as_chunks::<4>().0 {
        let armor = layers.iter().copied().flatten().any(|(picture, _)| is_on(game, face, picture));
        if armor || cracks.iter().any(|crack| is_on(game, face, crack)) {
            drawn.extend(face);
        }
    }
}

/// `EquipmentLayerRenderer.renderLayers`: the first layer of any armour shines, also that of a horse. Horizon only lets what
/// people wear shine.
fn shine_on_body(game: &Game<'_>, mob: &horizon_client::mobs::Mob, drawn: &mut [horizon_client::mesher::Vertex]) {
    for slot in [horizon_items::equipment::BODY, horizon_items::equipment::SADDLE] {
        let Some(worn) = mob.extra.slot_stack(slot) else { continue };
        if game.wings_overlay(Some(worn)) == 0 {
            continue;
        }
        let mut pictures: Vec<&str> =
            body_layers(game, worn).into_iter().filter_map(|layers| layers.first()).map(|(picture, _)| &**picture).collect();
        // Horizon knows saddles and harnesses by their pictures only.
        let own = if slot == horizon_items::equipment::SADDLE { "_saddle/" } else { "happy_ghast_body/" };
        let all = game.gui.atlas.sprites.keys().map(|name| &**name);
        pictures.extend(all.filter(|name| name.contains("entity/equipment/") && name.contains(own)));
        pictures.sort_unstable();
        pictures.dedup();
        for picture in pictures {
            let Some(at) = game.gui.atlas.sprites.get(picture) else { continue };
            for face in drawn.as_chunks_mut::<4>().0 {
                if is_on(game, face, picture) {
                    for corner in face {
                        corner.layer = corner.layer & !0xFFFF | horizon_client::mobs::render::ARMOR_GLINT;
                        corner.glint_uv =
                            [(corner.uv[0] - at.u0) / (at.u1 - at.u0), (corner.uv[1] - at.v0) / (at.v1 - at.v0)];
                    }
                }
            }
        }
    }
}

/// `ItemStack.hasFoil` for what a mob wears: an item can say itself whether it shines. Horizon only looks for enchantments.
fn shine_as_said(game: &Game<'_>, mob: &mut horizon_client::mobs::Mob) {
    use horizon_client::mobs::{finalize, gear};
    for (worn, slot) in horizon_items::equipment::ARMOR.into_iter().zip(gear::ARMOR) {
        let Some(stack) = finalize::item_stack(mob, worn) else { continue };
        let shines = game.wings_overlay(Some(&stack)) != 0;
        match (shines, gear::enchanted(mob, slot)) {
            (true, false) => gear::upgrade(mob, slot, "minecraft:unbreaking", 1),
            (false, true) => {
                if let Some(gear) = &mut mob.extra.gear {
                    gear.slots[slot].clear();
                }
            }
            _ => {}
        }
    }
}

/// `EntityElementCompiler` lets an entity live for one tick, on the side of the game that draws. The same steps as Horizon's
/// `tick_entities`, without what only makes a sound or dust.
fn one_tick(mob: &mut horizon_client::mobs::Mob, thing: &Thing) {
    use horizon_client::mobs::{self, Species as S};
    let kind = mob.species();
    let mut heard = Vec::new();
    mob.fluids.in_water = thing.around.water;
    mob.on_ground = horizon_client::entity_nbt::flag(&Tag::Compound(thing.data.clone()), "OnGround");
    mob.age = 1;
    match kind {
        S::Rabbit => mobs::rabbit::base_tick(mob),
        S::Horse | S::Donkey | S::Mule | S::SkeletonHorse | S::ZombieHorse => mobs::equine::tail_tick(mob),
        S::Creeper => mobs::hostile::creeper_client_tick(mob),
        S::Guardian | S::ElderGuardian => mobs::guardian::client_tick(mob),
        S::PolarBear => mobs::polar_bear::client_tick(mob),
        S::Slime | S::MagmaCube | S::SulfurCube => mobs::cube::client_tick(mob, &mut heard),
        S::Nautilus | S::ZombieNautilus => mobs::nautilus::client_tick(mob, &mut heard),
        S::Fox => mobs::fox::client_tick(mob),
        S::Cat => {
            mob.anim.vo = mob.anim.v;
            mobs::tame::cat_amounts(mob);
        }
        S::Chicken => mobs::farm::chicken_flap(mob),
        S::Parrot => mobs::parrot::flap(mob),
        S::Bat => {
            if !thing.data.contains_key(&"BatFlags".into()) {
                mobs::bat::set_resting(mob, false);
            }
            mobs::bat::setup_animation_states(mob);
        }
        // Lava keeps it warm.
        S::Strider if !mob.no_ai => mob.extra.flag = !thing.around.warm,
        S::Wither => mobs::wither::client_tick(mob, |_| None),
        _ => {}
    }
    if mobs::raider::is_captain_display(mob) {
        let worn = mob.extra.slot_stack(horizon_items::equipment::HEAD).and_then(|worn| worn.data());
        if worn.is_some_and(|data| data.ominous_banner) {
            // With this number Horizon's banner hangs as still as one in an inventory.
            mob.id = u32::MAX - 81;
        } else {
            // Horizon gives every captain the raiders' own banner, whatever it wears.
            mobs::raider::set_patrol_leader(mob, false);
        }
    }
    mobs::aquatic::squid_client_step(mob, &mut heard);
    if kind == S::Rabbit {
        mobs::rabbit::post_tick(mob);
    }
    mob.extra.elytra.tick(false, false, horizon_core::geometry::Vec3::ZERO);
    mobs::sync::client_tick(mob, 0, &mut heard);
}

/// `CommandSyntaxException.getMessage`.
fn message(error: &CommandError) -> String {
    let said = error.message.plain();
    match error.context() {
        Some(context) => format!("{said} at position {}: {context}", error.java_cursor()),
        None => said,
    }
}

impl Engine for Inside<'_, '_> {
    fn typed(&self) -> Option<String> {
        self.game.ui.chat_screen.as_ref().map(|chat| chat.value().to_owned())
    }

    fn recipes(&self, kind: &str) -> Arc<[mod_api::Recipe]> {
        let recipes = self.game.recipes().by_type.get(kind).cloned().unwrap_or_default();
        recipes.try_into_api().unwrap_or_default()
    }

    fn picture(&self, file: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
        let mut decoder = png::Decoder::new(std::io::Cursor::new(file));
        decoder.set_transformations(png::Transformations::normalize_to_color8() | png::Transformations::ALPHA);
        let mut reader = decoder.read_info().ok()?;
        let mut bytes = vec![0; reader.output_buffer_size()?];
        let info = reader.next_frame(&mut bytes).ok()?;
        bytes.truncate(info.buffer_size());
        if info.color_type == png::ColorType::GrayscaleAlpha {
            bytes = bytes.chunks_exact(2).flat_map(|dot| [dot[0], dot[0], dot[0], dot[1]]).collect();
        }
        Some((info.width, info.height, bytes))
    }

    fn read(&self, text: &str, compound: bool) -> Result<Tag, String> {
        let tag = parse_fully(text).map_err(|error| message(&error))?;
        if compound && !matches!(tag, Tag::Compound(_)) {
            let mut reader = Reader::new(text);
            // It was read before, so this only finds the end.
            let _ = parse_tag_argument(&mut reader);
            reader.skip_whitespace();
            return Err(message(&CommandError::tr_at("argument.nbt.expected.compound", &[], &reader)));
        }
        Ok(tag)
    }

    fn unzip(&self, file: &[u8]) -> Result<Tag, String> {
        if !file.starts_with(&[0x1f, 0x8b]) {
            return Err(if file.len() < 2 { "null" } else { "Not in GZIP format" }.into());
        }
        // Java has no limit here. This one is far above every structure, and keeps a broken file from filling the memory.
        let limits = Limits { max_bytes: 512 << 20, max_nodes: 64 << 20, max_depth: 512 };
        let raw = Compression::Gzip.decode(file, limits.max_bytes).map_err(|error| error.to_string())?;
        let (named, _) = read_named(&raw, limits).map_err(|error| error.to_string())?;
        Ok(named.tag)
    }

    fn template(&self, saved: &Tag) -> Template {
        let Some(transforms) = self.game.state_transforms() else {
            return Template::default();
        };
        let template = StructureTemplate::from_nbt_without_entities(saved, self.game.pack.assets.registry, transforms);
        let palettes = template.palettes().iter().map(|palette| {
            let blocks = palette.blocks().map(|block| Saved {
                place: block.pos,
                state: self.state(block.state),
                data: block.nbt.cloned(),
            });
            blocks.collect()
        });
        Template { size: template.size, palettes: palettes.collect() }
    }

    fn item(&self, id: &str, components: &str) -> Found {
        let registries = registries(self.game);
        let read = |inner: &str| {
            let text = format!("{id}[{inner}]");
            let mut reader = Reader::new(&text);
            parse_stack(&mut reader, registries)
        };
        let (input, wrong) = match read(components) {
            Ok(input) => (Some(input), None),
            // Java has put on it already what comes before the mistake.
            Err(error) => {
                let ends = components.char_indices().rev().filter(|(_, sign)| *sign == ',');
                let before = ends.map(|(end, _)| &components[..end]).find_map(|part| read(part).ok());
                (before, Some(message(&error)))
            }
        };
        let tag = input
            .and_then(|input| input.components)
            .and_then(|text| item_data::command_components(&text).ok());
        let (damage, extra) = item_data::decode_components_for_item(id, tag.as_ref());
        let mut stack = ItemStack {
            stack_id: horizon_core::provenance::StackId::NONE,
            item: id.into(),
            count: 1,
            damage,
            extra,
        };
        if let Some(prototype) = self.game.items().component_defaults.get(id) {
            item_data::drop_prototype_values(&mut stack, prototype);
        }
        Found { stack: stack.try_into_api().ok(), wrong }
    }

    fn stack(&self, saved: &Tag) -> Option<mod_api::ItemStack> {
        self.game.item_from_saved(saved)?.try_into_api().ok()
    }

    fn ids(&self, list: &str) -> Vec<String> {
        registries(self.game).ids(list).to_vec()
    }

    fn set(&self, world: &mut World, place: Place, state: Option<BlockState>, flags: i32) -> bool {
        let id = self.id(state);
        self.game.res.behaviours().set_block(&mut self.level(world), &mut Ticks::default(), pos(place), id, flags)
    }

    fn beside(
        &self,
        world: &mut World,
        place: Place,
        state: Option<BlockState>,
        side: usize,
        neighbour: Option<BlockState>,
    ) -> Option<BlockState> {
        let beside = std::array::from_fn(|axis| place[axis] + SIDES[side][axis]);
        self.state(self.game.res.behaviours().update_shape(
            &mut self.level(world),
            &mut Ticks::default(),
            self.id(state),
            pos(place),
            Direction::ALL[side],
            pos(beside),
            self.id(neighbour),
        ))
    }

    fn settled(&self, world: &mut World, place: Place, state: Option<BlockState>) -> Option<BlockState> {
        self.state(self.game.res.behaviours().update_from_neighbour_shapes(
            &mut self.level(world),
            &mut Ticks::default(),
            pos(place),
            self.id(state),
        ))
    }

    fn barrier(&self) -> Option<BlockState> {
        self.state(self.game.pack.assets.registry.default_state("minecraft:barrier")?)
    }

    fn wet(&self, state: Option<BlockState>) -> Wet {
        let Some(state) = state else {
            return Wet::default();
        };
        let (id, b) = (self.id(Some(state)), self.game.res.behaviours());
        let (fluid, data) = (b.fluid(id), b.data(id));
        let goes_out = data.is(Class::Candle) || data.is(Class::Campfire);
        let filled = (goes_out && b.table.has(id, b.props.waterlogged) && !b.table.bool(id, b.props.waterlogged)).then(|| {
            let id = b.table.set_bool(id, b.props.waterlogged, true);
            b.table.set_bool(id, b.props.lit, false)
        });
        Wet {
            source: fluid.is_source(),
            water: fluid.kind() == FluidKind::Water,
            holds: b.is_liquid_container(id),
            filled: filled.and_then(|id| self.state(id)),
        }
    }

    fn language(&self) -> String {
        lang::code()
    }

    fn player(&self) -> String {
        self.game.options.player_name()
    }

    fn languages(&self) -> HashSet<String> {
        lang::available(&[&self.game.pack.source]).into_iter().map(|language| language.code).collect()
    }

    fn packs(&self, files: &[String]) -> Vec<String> {
        let opened: Vec<_> = self
            .chosen()
            .into_iter()
            .rev()
            .filter_map(|pack| {
                let source = pack.source.open().ok()?;
                Some((ResourceSource::overlaid(source, &pack.overlays).ok()?, pack.id))
            })
            .collect();
        let owner = |name: &str| {
            let mut source = Some(&self.game.pack.source);
            while let Some(at) = source {
                if let Some(owner) = at.owner_of(name) {
                    return format!("mod/{owner}");
                }
                source = at.underlay();
            }
            // Horizon only knows whose a file in `data` is. The pages in a mod's `assets` lie under its own name, and Minecraft has none.
            match name.split('/').nth(1) {
                Some(space) if name.starts_with("assets/") && space != "minecraft" => format!("mod/{space}"),
                _ => "vanilla".to_owned(),
            }
        };
        let pack_of = |file: &String| {
            let (space, path) = file.split_once(':').unwrap_or(("minecraft", file));
            let name = format!("assets/{space}/{path}");
            let found = opened.iter().find(|(source, _)| source.contains(&name));
            found.map_or_else(|| owner(&name), |(_, id)| id.clone())
        };
        files.iter().map(pack_of).collect()
    }

    fn pack_told(&self, id: &str) -> Option<String> {
        let vanilla = || Text::translate("resourcePack.vanilla.description", &[]).plain();
        let found = self.chosen().into_iter().find(|pack| pack.id == id);
        found.map(|pack| pack.description.plain()).or_else(|| (id == "vanilla").then(vanilla))
    }

    fn advances(&self, signs: &[u32], font: &'static str, bold: bool) -> Vec<f32> {
        let style = Style {
            font: Some(font.into()),
            bold: Some(bold),
            ..Style::default()
        };
        let font = &self.game.gui.atlas.font;
        let advance = |sign: &u32| font.advance(char::from_u32(*sign).unwrap_or('\u{10ffff}'), &style);
        signs.iter().map(advance).collect()
    }

    fn ticked(&self, world: &World, thing: &Thing, room: [f64; 2]) -> Option<([f64; 3], [[f64; 3]; 2])> {
        use horizon_client::entity_nbt::{flag, loaded_motion};
        let kind = thing.kind.strip_prefix("minecraft:").unwrap_or(&thing.kind);
        let read = |name: &str| thing.data.get(&name.into());
        let number = |name: &str, usual: f64| match read(name) {
            Some(Tag::Float(bits)) => f64::from(f32::from_bits(*bits)),
            Some(Tag::Double(bits)) => f64::from_bits(*bits),
            other => horizon_client::save::number(other).map_or(usual, |whole| whole as f64),
        };
        let whole = |name: &str| horizon_client::save::number(read(name)).unwrap_or(0) as i8;
        let tag = Tag::Compound(thing.data.clone());
        let [mut wide, mut high] = room;
        let mut place = thing.place;
        let block = place.map(f64::floor);
        match kind {
            // Nobody holds the rod.
            "fishing_bobber" => return None,
            "item_frame" | "glow_item_frame" => {
                // `ItemFrame.createBoundingBox`: flat, on a side of its block.
                let step = SIDES[whole("Facing").unsigned_abs() as usize % 6].map(f64::from);
                let half = step.map(|part| if part == 0.0 { 0.375 } else { 0.03125 });
                let middle: [f64; 3] = std::array::from_fn(|axis| block[axis] + 0.5 - step[axis] * 0.46875);
                let corner = |side: f64| std::array::from_fn(|axis| middle[axis] + half[axis] * side);
                return Some((middle, [corner(-1.0), corner(1.0)]));
            }
            "painting" => {
                let (low, high) = self.hung(thing)?.0.bounds();
                return Some((place, [low, high]));
            }
            "leash_knot" => place = [block[0] + 0.5, block[1] + 0.375, block[2] + 0.5],
            "interaction" => (wide, high) = (number("width", 1.0), number("height", 1.0)),
            _ => {}
        }
        if self.game.res.mob_types().contains_key(&*thing.kind) {
            let entity = mod_api::GuiEntity::with_data(thing.kind.clone(), thing.data.clone());
            if let Ok(mob) = self.game.prepare_gui_entity(&entity) {
                (wide, high) = (f64::from(mob.width()), f64::from(mob.height()));
            }
        }
        // How it moves in its tick: what it was told to, how much of that is left, and what pulls it down first.
        let motion = loaded_motion(&tag);
        let motion = [motion.x, motion.y, motion.z];
        let pull = |pull: f64| if flag(&tag, "NoGravity") { 0.0 } else { pull };
        let (pull, slow) = match kind {
            "item" | "tnt" | "falling_block" => (pull(0.04), 1.0),
            "egg" | "ender_pearl" | "snowball" => (pull(0.03), 0.99),
            "experience_bottle" => (pull(0.07), 0.99),
            "splash_potion" | "lingering_potion" => (pull(0.05), 0.99),
            "fireball" | "small_fireball" | "dragon_fireball" | "wither_skull" | "wind_charge" | "breeze_wind_charge" => {
                // `AbstractHurtingProjectile.tick`: it goes on faster by itself.
                let long = motion.iter().map(|part| part * part).sum::<f64>().sqrt();
                let usual = if kind.ends_with("wind_charge") { 0.0 } else { 0.1 };
                let faster = if long < 1.0e-5 { 0.0 } else { number("acceleration_power", usual) / long };
                (0.0, (1.0 + faster) * if kind.ends_with("wind_charge") { 1.0 } else { 0.95 })
            }
            "arrow" | "spectral_arrow" | "trident" if flag(&tag, "inGround") => (0.0, 0.0),
            "eye_of_ender" | "arrow" | "spectral_arrow" | "trident" | "llama_spit" | "shulker_bullet" => (0.0, 1.0),
            "firework_rocket" if flag(&tag, "ShotAtAngle") => (0.0, 1.0),
            "firework_rocket" => {
                place = [place[0] + motion[0] * 0.15, place[1] + 0.04, place[2] + motion[2] * 0.15];
                (0.0, 1.0)
            }
            _ => (0.0, 0.0),
        };
        for axis in [0, 2] {
            place[axis] += motion[axis] * slow;
        }
        place[1] = self.fallen(world, place, wide, (motion[1] - pull) * slow);
        // `AbstractWindCharge.makeBoundingBox`
        let low = if kind.ends_with("wind_charge") { 0.15 } else { 0.0 };
        let min = [place[0] - wide / 2.0, place[1] - low, place[2] - wide / 2.0];
        let max = [place[0] + wide / 2.0, place[1] - low + high, place[2] + wide / 2.0];
        Some((place, [min, max]))
    }

    fn built(&self, blocks: &[Built], things: &[Thing]) -> Shape {
        // The colours of grass, leaves and water are those of plains.
        let biome = self.game.pack.context.biomes.id("minecraft:plains");
        let plains = |(x, z): (i32, i32)| {
            let mut chunk = Chunk::empty(x, z);
            for y in 0..chunk.sections.len() as i32 * 4 {
                for cell in 0..16 {
                    chunk.set_biome_cell(x * 4 + cell % 4, y, z * 4 + cell / 4, biome);
                }
            }
            chunk
        };
        let mut chunks: HashMap<(i32, i32), Chunk> = HashMap::new();
        let mut data = Vec::new();
        let mut sections = BTreeSet::new();
        let mut nights = Vec::new();
        for block in blocks {
            let [x, y, z] = block.place;
            let at = (x >> 4, z >> 4);
            let chunk = chunks.entry(at).or_insert_with(|| plains(at));
            // What stands above or below any world is left out.
            let Some(section) = chunk.section_index(y) else { continue };
            chunk.set(x, y, z, self.id(Some(block.state)).0);
            sections.insert((at, section as i32));
            let own = self.id(Some(block.state));
            // `AbstractEndPortalRenderer`: how low, how high and which sides.
            let night = match self.data_kind(own).as_deref() {
                Some("minecraft:end_portal") => Some([0.375, 0.75]),
                Some("minecraft:end_gateway") => Some([0.0, 1.0]),
                _ => None,
            };
            if let Some([low, high]) = night {
                nights.push((block.place, own, low, high));
            }
            if let Some(fields) = &block.fields {
                data.push((block.place, Arc::new(fields.clone())));
            }
        }
        let (game, context) = (self.game, &self.game.pack.context);
        let mut mesher = Mesher {
            nether_shading: false,
            shader_pack_lighting: false,
            separate_ao: false,
            shader_pack: false,
            looks: false,
            assets: &context.assets,
            render: &context.render,
            tables: &context.tables,
            biomes: &context.biomes,
            visibility: context.tables.visibility.clone(),
            zoom: horizon_core::biome::BiomeZoom::new(0),
            blend_radius: 0,
            smooth_lighting: game.settings.smooth_lighting,
            cutout_leaves: true,
            opaque_ice: false,
            translucent_layers: &[],
            leaf_culling: Default::default(),
            hidden_states: &context.hidden_states,
            part_tables: &context.part_tables,
            model_data: &data,
        };
        // A piece of the world that isn't there hides the faces towards it: around a scene there is air.
        let around: Vec<_> = chunks.keys().copied().collect();
        for (cx, cz) in around {
            for (x, z) in (-1..=1).flat_map(|x| (-1..=1).map(move |z| (cx + x, cz + z))) {
                chunks.entry((x, z)).or_insert_with(|| plains((x, z)));
            }
        }
        let mut shape = Shape::default();
        let numbers: HashMap<Place, (usize, BlockStateId)> =
            blocks.iter().enumerate().map(|(number, block)| (block.place, (number, self.id(Some(block.state))))).collect();
        // The faces that let something through, each with what decides between two that are just as far north.
        let mut layered: Vec<([usize; 3], Face)> = Vec::new();
        for ((cx, cz), section) in sections {
            let region = std::array::from_fn(|z| {
                std::array::from_fn(|x| chunks.get(&(cx + x as i32 - 1, cz + z as i32 - 1)))
            });
            let mesh = mesher.mesh(&region, section);
            let base = [cx * 16, chunks[&(cx, cz)].min_y() + section * 16, cz * 16].map(|side| side as f32);
            let solid = mesh.solid.as_chunks::<4>().0.iter().map(|face| (face, false));
            let clear = mesh.translucent.as_chunks::<4>().0.iter().map(|face| (face, true));
            for (face, clear) in solid.chain(clear) {
                let layer = u32::from(face[0].layer & !OPAQUE_LAYER);
                let names = &game.pack.layer_names;
                let Some(sprite) = names.get(&layer).and_then(|name| game.gui.atlas.sprites.get(name)) else {
                    continue;
                };
                let uv = |corner: &TerrainVertex| {
                    let [u, v] = corner.uv();
                    [sprite.u0 + u * (sprite.u1 - sprite.u0), sprite.v0 + v * (sprite.v1 - sprite.v0)]
                };
                let mut made = Face {
                    corners: face.each_ref().map(|corner| std::array::from_fn(|axis| corner.pos[axis] + base[axis])),
                    uv: face.each_ref().map(uv),
                    // The highest byte says how much light it gives, which this picture has no use for.
                    colors: face.each_ref().map(|corner| corner.color | 0xFF00_0000),
                    shine: None,
                };
                let (place, way, edge) = owner(&made.corners);
                let known = numbers.get(&place);
                if clear {
                    // Of one block: its fluid, the faces that a block beside it could hide, and the others.
                    let fluid = names.get(&layer).is_some_and(|name| name.starts_with("block/water"));
                    let part = if fluid { 0 } else if edge { 1 + way } else { 7 };
                    layered.push(([known.map_or(usize::MAX, |known| known.0), part, layered.len()], made));
                    continue;
                }
                // A world moves flowers and grass a bit to the side. A guide shows them in the middle.
                if let Some([x, y, z]) = known.and_then(|known| context.tables.offset(known.1, place[0], place[2])) {
                    for corner in &mut made.corners {
                        *corner = [corner[0] - x as f32, corner[1] - y as f32, corner[2] - z as f32];
                    }
                }
                shape.solid.push(made);
            }
        }
        layered.sort_by(|(a, one), (b, two)| one.north().total_cmp(&two.north()).then(a.cmp(b)));
        shape.clear = layered.into_iter().map(|(_, face)| face).collect();
        shape.gateways = nights.iter().filter(|night| night.3 == 1.0).map(|night| night.0).collect();
        for thing in things {
            self.stand(thing, &mut shape);
        }
        if !shape.gateways.is_empty() {
            let picture = game.gui.atlas.sprites.get("entity/end_portal/end_gateway_beam");
            shape.beam = picture.map(|at| [at.u0, at.v0, at.u1, at.v1]);
        }
        let mut visibility = context.tables.visibility.clone();
        for (place, own, low, high) in nights {
            for side in Direction::ALL {
                let [x, y, z] = side.normal();
                let shown = if high < 1.0 {
                    y != 0
                } else {
                    let beside = [place[0] + x, place[1] + y, place[2] + z];
                    let beside = chunks
                        .get(&(beside[0] >> 4, beside[2] >> 4))
                        .filter(|chunk| chunk.section_index(beside[1]).is_some())
                        .map_or(self.air, |chunk| BlockStateId(chunk.get(beside[0], beside[1], beside[2])));
                    visibility.should_render_face(own, beside, side, true).unwrap_or(true)
                };
                if shown {
                    shape.stars.push(Face {
                        corners: NIGHT[side as usize].map(|[x, y, z]| {
                            [place[0] as f32 + x, place[1] as f32 + low + y * (high - low), place[2] as f32 + z]
                        }),
                        uv: [[0.0; 2]; 4],
                        colors: [0; 4],
                        shine: None,
                    });
                }
            }
        }
        shape
    }

    fn build_mark(&self) -> u64 {
        let noise = self.game.gui.atlas.sprites.get("guideme:block/noise");
        let place = noise.map_or(0, |sprite| u64::from(sprite.u0.to_bits()) << 32 | u64::from(sprite.v0.to_bits()));
        // A pattern on armour gets its place a moment after it was asked for, see `trims.rs`.
        let trims = self.game.trim_slots.generation;
        (place << 1 | u64::from(self.game.settings.smooth_lighting)) ^ trims.wrapping_mul(0x9E37_79B9_7F4A_7C15)
    }
}

pub(in crate::game) struct Serving<'a, 'g> {
    game: &'a mut Game<'g>,
}

impl<'a, 'g> Serving<'a, 'g> {
    pub(in crate::game) fn new(game: &'a mut Game<'g>) -> Self {
        Serving { game }
    }
}

fn list(tag: Option<&Tag>) -> &[Tag] {
    match tag {
        Some(Tag::List(all)) => all,
        _ => &[],
    }
}

/// Who gave a command: what the game knows of them, and which player it was.
#[derive(Clone, Copy)]
struct Asked {
    source: Source,
    player: Option<u128>,
}

impl Serving<'_, '_> {
    /// Lets `work` run in another dimension. The chunks from `low` to `high` are loaded, or made, first.
    fn within<T>(
        &mut self,
        level: &str,
        [low, high]: [Place; 2],
        work: impl FnOnce(&mut Game<'_>) -> T,
    ) -> T {
        let source = Source { dimension: Dim::from_id(level), ..self.game.server_source() };
        self.game.with_source(source, |game| {
            if let Some(level) = game.level(game.dim.id()) {
                for x in low[0] >> 4..=high[0] >> 4 {
                    for z in low[2] >> 4..=high[2] >> 4 {
                        game.level_load_chunk(level, [x, z]);
                    }
                }
            }
            work(game)
        })
    }
}

impl ::mod_guideme::engine::Server for Serving<'_, '_> {
    fn gave(&mut self, guide: &str, who: Result<(String, u128), usize>) {
        const ITEM: &str = "guideme:guide";
        // `ItemStack.getDisplayName`. Horizon's own forgets the item's data in what pointing at it shows.
        let name = self.game.stack_hover_name_text(&ItemStack::new(ITEM, 1));
        let shown = serde_json::json!({ "action": "show_item", "id": ITEM, "components": { "guideme:guide_id": guide } });
        let item = Text::translate("chat.square_brackets", &[Text::empty().append(name)])
            .with_color(horizon_client::text::WHITE)
            .with_component_fields(vec![("hover_event".into(), shown)]);
        // The original uses the first line for several players too (B107).
        let (line, who) = match who {
            Ok((name, uuid)) => ("commands.give.success.single", self.game.player_text(&name, uuid)),
            Err(count) => ("commands.give.success.multiple", Text::literal(count.to_string())),
        };
        self.game.send_success(Text::translate(line, &[Text::literal("1"), item, who]), true);
    }

    fn asker(&mut self) -> Asker {
        let source = self.game.command_source.unwrap_or_else(|| self.game.player_source());
        let player = source.origin_player.then_some(self.game.lan_acting_uuid).flatten();
        Box::new(Asked { source, player })
    }

    fn answer(&mut self, asker: &Asker, line: mod_api::Text, failed: bool) {
        let (Some(asked), Ok(line)) = (asker.downcast_ref::<Asked>().copied(), line.try_into_engine(&())) else {
            return;
        };
        let source = Source { dimension: asked.source.origin_dimension, ..asked.source };
        let tell = |game: &mut Game<'_>| {
            game.with_source(source, |game| match failed {
                true => game.command_failure(line),
                false => game.send_success(line, true),
            });
        };
        let Some(player) = asked.player else {
            return tell(self.game);
        };
        let guests = self.game.lan.as_ref().map(|lan| &lan.hub.guests);
        let there = guests.and_then(|guests| Some(guests[guests.uuid_index(player)?].conn));
        if let Some(there) = there {
            self.game.as_guest_messaged(there, tell);
            // The other operators hear it too, but not the one who asked.
            self.game.send_admin_feedback(Some(there));
        }
    }

    fn place(&mut self, level: &str, at: Place, file: &[u8], text: bool) -> Result<(Place, bool), String> {
        let mut tag = ::mod_guideme::engine::read(&Inside::new(self.game), file, text)?;
        horizon_world::datafix::update_structure(&mut tag);
        let size = template_size(&tag);
        let entry = TemplateEntry { tag, author: "?".to_owned() };
        let settings = TemplateSettings {
            mirror: Mirror::None,
            rotation: Rotation::None,
            ignore_entities: false,
            known_shape: false,
            integrity: 1.0,
            seed: 0,
            flags: flags::UPDATE_CLIENTS,
        };
        let end = std::array::from_fn(|axis| at[axis].saturating_add(size[axis].max(1) - 1));
        let placed = self.within(level, [at, end], |game| {
            let placed = game.place_template_entry(&entry, pos(at), settings, Mirror::None, Rotation::None);
            // The game forgets what is in a pot, a comparator's signal, names, locks and which way a jigsaw block joins.
            // So what belongs to a block is read once more, the way `/setblock` does it.
            for block in list(entry.tag.get("blocks")) {
                let (Some(data), Some(Tag::List(place))) = (block.get("nbt"), block.get("pos")) else {
                    continue;
                };
                let place: Place = std::array::from_fn(|axis| match place.get(axis) {
                    Some(Tag::Int(along)) => at[axis].wrapping_add(*along),
                    _ => at[axis],
                });
                // A chest with treasure in it got its luck while it was placed.
                if data.get("LootTable").is_none() {
                    game.load_block_entity_tag(place, data.clone());
                }
            }
            placed
        });
        Ok((size, placed))
    }

    fn save(&mut self, level: &str, from: Place, size: Place) -> Option<Compound> {
        let end = std::array::from_fn(|axis| from[axis].saturating_add(size[axis] - 1));
        self.within(level, [from, end], |game| {
            let facts = game.res.facts();
            let mut last = from;
            for x in from[0]..=end[0] {
                for y in from[1]..=end[1] {
                    for z in from[2]..=end[2] {
                        if !facts.is_air(game.world.block(x, y, z)) {
                            last = [last[0].max(x), last[1].max(y), last[2].max(z)];
                        }
                    }
                }
            }
            // `StructureTemplate.fillFromWorld`. The game's own leaves out structure voids, pots and comparators.
            let mut blocks = Vec::new();
            for y in from[1]..=last[1] {
                for z in from[2]..=last[2] {
                    for x in from[0]..=last[0] {
                        let data = game.block_entity_nbt([x, y, z]).and_then(|data| match data {
                            Tag::Compound(mut data) => {
                                for part in ["x", "y", "z", "keepPacked"] {
                                    data.remove(&part.into());
                                }
                                Some(Box::new(data))
                            }
                            _ => None,
                        });
                        let pos = [x - from[0], y - from[1], z - from[2]];
                        blocks.push(BlockInfo { pos, state: game.world.block(x, y, z), nbt: data });
                    }
                }
            }
            let size = std::array::from_fn(|axis| 1 + last[axis] - from[axis]);
            let (registry, rules) = (game.pack.assets.registry, game.state_transforms()?);
            match save_nbt(registry, rules, size, blocks, &[], horizon_world::WORLD_DATA_VERSION) {
                Tag::Compound(saved) => Some(saved),
                _ => None,
            }
        })
    }

    fn plain(&self, value: &Tag) -> String {
        horizon_world::snbt_text::to_snbt(value)
    }

    fn zip(&self, saved: Compound) -> Result<Vec<u8>, String> {
        let named = NamedTag { name: "".into(), tag: Tag::Compound(saved) };
        let limits = Limits { max_bytes: 512 << 20, max_nodes: 64 << 20, max_depth: 512 };
        let raw = write_named(&named, limits).map_err(|error| error.to_string())?;
        Compression::Gzip.encode(&raw).map_err(|error| error.to_string())
    }
}
