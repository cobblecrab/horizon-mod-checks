// Puts GeckoLib's faces among the game's own: `crate::game::native_block_entity_draw::fnr_geckolib_faces`. It lives in the file that
// holds what is being drawn, because the list of corners is private there.
use super::{BlockEntityDraw, Game};
use ::glam::{Mat3, Mat4, Vec3};
use ::horizon_client::gfx::{ENERGY_SWIRL_OVERLAY, OIT_ENTITY};
use ::horizon_client::hud::Rect;
use ::horizon_client::mesher::{BRIGHT, SHADED_CULL_W, Vertex};
use ::horizon_client::mobs::render::FULL_BRIGHT;
use ::horizon_client::mobs::Mob;
use ::horizon_gameplay::api_values::{TryIntoApi, TryIntoEngine};
use ::mod_geckolib::faces::{Ask, Batch, Face, Hand, Held, MobNow, Overlay, sprites};
use ::mod_geckolib::render_state::Frame;
use ::mod_geckolib::render_type::Material;
use ::mod_geckolib::resources::Id;

/// `normal.w` for a side that is lit from the front and from behind.
const BOTH_SIDES: i8 = -127;

::std::thread_local! {
    static ARMOR_FROM: ::core::cell::Cell<usize> = const { ::core::cell::Cell::new(0) };
}

pub fn answer(game: &Game<'_>, draw: &mut BlockEntityDraw, ask: Ask) -> bool {
    match ask {
        Ask::Draw(batch) => self::draw(game, draw, batch),
        Ask::Enter(place) => {
            let [x, y, z, at] = place.place.map(Vec3::from_array);
            draw.apply(Mat4::from_cols(x.extend(0.0), y.extend(0.0), z.extend(0.0), at.extend(1.0)));
            true
        }
        Ask::Frame => {
            ::mod_geckolib::faces::answer(frame(game));
            true
        }
        Ask::Item { stack, display, holder } => {
            let items = game.items();
            let (Ok(stack), Ok(display)) = (crate::game::api_values::stack_value(&stack), display.try_into_engine(items)) else { return false };
            let off_hand = holder.hand.map(|hand| hand == Hand::Off);
            let item = crate::game::mob_blocks::fnr_geckolib_held::item(game, stack, display, holder.id, off_hand);
            if !item.is_empty() {
                game.submit_item_world(&item, draw.pose(), draw.light, &mut draw.vertices);
            }
            true
        }
        Ask::Host => {
            if let Some(then) = ::mod_geckolib::faces::take_for_host() {
                then(game);
            }
            true
        }
        Ask::ArmorFrom => {
            ARMOR_FROM.set(draw.vertices.len());
            true
        }
        Ask::ArmorTo => {
            armor(draw);
            true
        }
        Ask::Held(id) => {
            ::mod_geckolib::faces::answer_held(game.mobs.iter().find(|m| m.id == id).map(|m| held(game, m)));
            true
        }
        Ask::Mob(id) => {
            ::mod_geckolib::faces::answer_mob(game.mobs.iter().find(|m| m.id == id).map(|m| mob(m, draw.partial)));
            true
        }
    }
}

/// Puts the armour drawn since `ARMOR_FROM` where it belongs.
fn armor(draw: &mut BlockEntityDraw) {
    let from = ARMOR_FROM.get().min(draw.vertices.len());
    let (before, armor) = draw.vertices.split_at(from);
    // Java draws an invisible body that this player may see after everything that is solid.
    let through = before.rchunks(4).take_while(|side| side.iter().all(|v| v.layer & OIT_ENTITY != 0 && v.color >> 24 < 255)).count() * 4;
    let count = armor.len();
    if through > 0 && count > 0 {
        draw.vertices[from - through..].rotate_right(count);
    }
}

/// What the camera sees, by number.
fn in_view(game: &Game<'_>) -> ::mod_geckolib::in_view::Seen {
    let host: &dyn ::mod_api::ClientHost = game;
    let Some(camera) = host.camera().map(|c| c.position) else { return ::mod_geckolib::in_view::Seen::default() };
    let near = |at: [f64; 3]| (::glam::DVec3::from_array(at) - ::glam::DVec3::from_array(camera)).as_vec3();
    let view = ::mod_geckolib::in_view::View {
        everything: crate::game::remote::skins::fnr_geckolib_remote::everything(game),
        camera,
        scale: game.view_scale(),
        in_picture: &|low, high| game.view_frustum.as_ref().is_none_or(|f| f.intersects(near(low), near(high))),
        section_shown: &|at| {
            let shape = game.world.shape;
            at[1] < shape.min_y || at[1] >= shape.min_y + shape.height || game.renderer.as_ref().is_none_or(|r| r.is_section_compiled_and_visible(at, game.settings.chunk_fade))
        },
        display: &|id| game.text_displays.get(&(id as i32)).map(|d| [d.data.width, d.data.height, d.data.view_range].map(f64::from)),
        first_person: game.camera_type().is_first_person(),
    };
    ::mod_geckolib::in_view::count(host, &view)
}

/// The things a formula in an animation can ask about the world and the player.
pub fn frame(game: &Game<'_>) -> Frame {
    let partial_tick = game.frame_world_partial_tick() as f32;
    let game_time = game.world.game_time;
    Frame {
        current_tick: game_time as f64 + f64::from(partial_tick),
        partial_tick,
        visible_entities: ::mod_geckolib::in_view::total(|| in_view(game)),
        // `Direction.fromYRot`, as `Direction.ordinal`: down, up, north, south, west, east.
        player_facing: [3, 4, 2, 5][(f64::from(game.yaw) / 90.0 + 0.5).floor() as i64 as usize & 3],
        player_level: game.experience.level,
        game_time,
        clock_time: game.world.day_time,
        moon_phase: game.dimension_type().moon_phase(game.world.day_time),
        has_cape: crate::game::remote::skins::fnr_geckolib_remote::own_cape(game),
        first_person: game.camera_type().is_first_person(),
    }
}

fn held(game: &Game<'_>, m: &Mob) -> Held {
    use ::horizon_items::equipment::{MAINHAND, OFFHAND};
    let stack = |slot| m.extra.slot_stack(slot).and_then(|stack| stack.clone().try_into_api().ok());
    let shields = [MAINHAND, OFFHAND].map(|slot| m.extra.slot_stack(slot).is_some_and(|stack| {
        // `ShieldItem`: a mod's own shield says so when the game asks what it can do.
        game.stack_can_perform(stack, crate::game::item_abilities::ability::SHIELD_BLOCK, &*stack.item == "minecraft:shield")
    }));
    Held { main_hand: stack(MAINHAND), off_hand: stack(OFFHAND), left_handed: m.main_arm_left(), shields }
}

fn mob(m: &Mob, partial: f32) -> MobNow {
    let scale = m.model_scale();
    MobNow {
        swinging: m.is_swinging(),
        dead: m.health <= 0.0,
        shaking: m.is_fully_frozen(),
        sprinting: m.extra.sprinting,
        crouching: m.extra.crouching,
        invisible: m.is_invisible(),
        spinning: m.extra.auto_spin_attack,
        walk_speed: m.limb_speed,
        body_yaw: m.previous_body_yaw + ::horizon_client::mobs::living::wrap(m.body_yaw - m.previous_body_yaw) * partial,
        eye_height: m.kind.eye_height as f32 * scale,
        height: m.height() as f32,
    }
}

fn draw(game: &Game<'_>, draw: &mut BlockEntityDraw, mut batch: Batch) -> bool {
    let sprite = |texture: &Id| {
        let atlas = &game.gui.atlas.sprites;
        sprites(texture, batch.material).find_map(|name| atlas.get(&*name).copied())
    };
    let missing = || {
        ::mod_geckolib::faces::missing(&batch.texture);
        game.gui.atlas.sprites.get("horizon/missing").copied()
    };
    let Some(rect) = sprite(&batch.texture).or_else(missing) else { return false };
    let size = |r: Rect| [r.u1 - r.u0, r.v1 - r.v0];
    // `CustomBoneTextureGeoLayer`: how much larger the picture is that the faces were measured on.
    let ratio = match batch.measured_on.as_ref().and_then(sprite) {
        Some(base) => ::std::array::from_fn(|i| size(base)[i] / size(rect)[i]),
        None => [1.0; 2],
    };
    let look = Look::new(&batch, draw, rect);
    let pose = draw.pose();
    let normals = normals(Mat3::from_mat4(pose));
    if !matches!(batch.material, Material::Cutout | Material::CutoutCull | Material::Outline) {
        // `RenderSetup.sortOnUpload`: what can be seen through is drawn from far to near.
        let viewer = match (&draw.entity_transform, &draw.model_frame, game.camera()) {
            (None, None, Some(camera)) => Vec3::from_array(::std::array::from_fn(|i| (camera.position[i] - f64::from(draw.block[i])) as f32)),
            _ => Vec3::ZERO,
        };
        let distance = |face: &Face| {
            let [a, _, c, _] = face.corners.map(Vec3::from_array);
            pose.transform_point3((a + c) / 2.0).distance_squared(viewer)
        };
        batch.faces.sort_by(|a, b| distance(b).total_cmp(&distance(a)));
    }
    // Everything is counted from the eye, but for a block.
    let nearer = if batch.nearer { 1.0 - 1.0 / 4096.0 } else { 1.0 };
    let start = draw.vertices.len();
    for face in &batch.faces {
        let face = Face { uv: face.uv.map(|uv| [uv[0] * ratio[0], uv[1] * ratio[1]]), ..*face };
        let normal = look.normal(normals * Vec3::from_array(face.normal));
        // The picture of an energy swirl is repeated by the game itself.
        let mut add = |face: Face| {
            let at = face.corners.map(|c| (pose.transform_point3(Vec3::from_array(c)) * nearer).to_array());
            let room = crate::game::draw_boundary::MAX_DRAW_VERTICES;
            if !crate::game::draw_boundary::quad_allowed(at, face.uv, draw.vertices.len(), room) {
                return;
            }
            for (pos, uv) in at.into_iter().zip(face.uv) {
                let (uv, light, color) = (look.uv(rect, uv), look.light, look.color);
                draw.vertices.push(Vertex { pos, uv, layer: look.layer, color, light, normal, glint_uv: [0.0; 2] });
            }
        };
        if look.swirl.is_some() { add(face) } else { face.pieces(add) }
    }
    draw.glint_from(start);
    true
}

/// How `PoseStack` turns directions: an even scale leaves their length alone, an uneven one doesn't.
fn normals(pose: Mat3) -> Mat3 {
    let sizes = [pose.x_axis, pose.y_axis, pose.z_axis].map(|a| a.length());
    let even = sizes.iter().all(|s| (s - sizes[0]).abs() <= sizes[0] * 1.0e-4);
    if even && sizes[0] > 0.0 {
        return pose * (1.0 / sizes[0]);
    }
    let turned = pose.inverse().transpose();
    if turned.is_finite() { turned } else { pose }
}

struct Look {
    layer: u32,
    light: u32,
    color: u32,
    /// `normal.w`: whether light falls on it, and from which side it can be seen. 0 when it's never darker.
    sides: i8,
    swirl: Option<[f32; 2]>,
}

impl Look {
    fn new(batch: &Batch, draw: &BlockEntityDraw, rect: Rect) -> Self {
        let [a, r, g, b] = batch.color.to_be_bytes();
        let blended = !matches!(batch.material, Material::Cutout | Material::CutoutCull | Material::Outline);
        let mut look = Look {
            layer: match batch.overlay {
                Overlay::None => 0,
                Overlay::Hurt => 1,
                Overlay::White(0) => 0,
                Overlay::White(step) => 16 + u32::from(step.min(15)),
            },
            light: if draw.unlit { FULL_BRIGHT } else { batch.light },
            // These don't mix with what's behind, so how solid the colour is doesn't matter.
            color: u32::from_le_bytes([r, g, b, if blended { a } else { 255 }]),
            sides: if draw.unlit { 0 } else { BOTH_SIDES },
            swirl: None,
        };
        match batch.material {
            Material::Cutout | Material::Outline => {}
            Material::Translucent => look.layer |= OIT_ENTITY,
            Material::CutoutCull | Material::TranslucentCull => look.sides = SHADED_CULL_W,
            Material::TranslucentEmissive => {
                look.layer |= OIT_ENTITY;
                look.light = FULL_BRIGHT;
            }
            Material::Eyes => {
                look = Look { layer: OIT_ENTITY | u32::from(BRIGHT) << 16, light: FULL_BRIGHT, sides: 0, ..look };
            }
            Material::EnergySwirl { u, v } => {
                // The game wants the place and the size of the picture here, where the light and the colour are otherwise.
                look.layer = ENERGY_SWIRL_OVERLAY;
                look.light = ::horizon_client::breaking::stage_light([rect.u0, rect.v0]);
                look.color = ::horizon_client::breaking::stage_light([rect.u1 - rect.u0, rect.v1 - rect.v0]);
                look.sides = 0;
                look.swirl = Some([f32::from_bits(u), f32::from_bits(v)]);
            }
        }
        look
    }
    fn uv(&self, rect: Rect, uv: [f32; 2]) -> [f32; 2] {
        match self.swirl {
            Some(moved) => [uv[0] + moved[0], uv[1] + moved[1]],
            None => [rect.u0 + (rect.u1 - rect.u0) * uv[0], rect.v0 + (rect.v1 - rect.v0) * uv[1]],
        }
    }
    /// Kept as long as it is, as in Java: something stretched is lighter or darker there.
    fn normal(&self, n: Vec3) -> [i8; 4] {
        if self.sides == 0 {
            return [0; 4];
        }
        let [x, y, z] = n.to_array().map(|v| (v.clamp(-1.0, 1.0) * 127.0) as i8);
        [x, y, z, self.sides]
    }
}
