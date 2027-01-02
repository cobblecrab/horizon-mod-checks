// Puts GeckoLib's items among the game's own: `crate::game::item_draw::fnr_geckolib_items`.
use super::{DisplayContext, Game, ItemRenderState, OwnerState};
use ::glam::{Mat4, Vec3};
use ::horizon_assets::bake::ModelQuad;
use ::horizon_assets::item_bake::BakedItemModel;
use ::horizon_assets::item_model::FoilType;
use ::horizon_assets::model::{Direction, Material as Picture};
use ::horizon_client::mesher::Vertex;
use ::horizon_client::mobs::render::FULL_BRIGHT;
use ::horizon_client::item_render::{LayerGeometry, LayerRender};
use ::mod_api::ItemDisplayContext as Place;
use ::mod_geckolib::faces::{Batch, Face, sprites};
use ::mod_geckolib::item::{LIGHT_OF_ITEM, Piece, any, pieces};
use ::mod_geckolib::layers::Thing;
use ::mod_geckolib::render_type::Material;
use ::std::sync::Arc;

::std::thread_local! {
    static INSIDE: ::core::cell::Cell<bool> = const { ::core::cell::Cell::new(false) };
}

/// Runs the game's own function, which this change is in front of. `None` when that is what's running now, or when no mod has an item.
pub fn once(original: impl FnOnce() -> ItemRenderState) -> Option<ItemRenderState> {
    if INSIDE.replace(false) || !any() {
        return None;
    }
    INSIDE.set(true);
    let state = original();
    INSIDE.set(false);
    Some(state)
}

/// Puts the pieces of our items in place of their empty piece.
pub fn add(game: &Game<'_>, mut state: ItemRenderState, owner: Option<&OwnerState>, seed: i32) -> ItemRenderState {
    let display = place(state.display);
    if !state.layers.iter().any(|l| l.tints.len() == 2) {
        return state;
    }
    let gui = state.uses_block_light();
    let mut layers = Vec::new();
    for layer in state.layers {
        let frame = || {
            let mut frame = crate::game::native_block_entity_draw::fnr_geckolib_faces::frame(game);
            ::mod_geckolib::in_view::of_item(&mut frame, display, state.display as i32, seed);
            frame
        };
        let Some(pieces) = (layer.tints.len() == 2).then(|| pieces(&layer.tints, display, frame(), lit(&layer, gui))).flatten() else {
            layers.push(layer);
            continue;
        };
        // An enchanted layer with nothing in it: with that the game doesn't keep the faces for another frame.
        let empty = |foil| LayerRender {
            geometry: LayerGeometry::Quads(Arc::new(model(Vec::new(), layer.uses_block_light, &layer.particle))),
            tints: Vec::new(),
            foil,
            nested: layer.nested,
            matrix: layer.matrix,
            particle: layer.particle.clone(),
            uses_block_light: layer.uses_block_light,
            // `GeckolibItemSpecialRenderer.getExtents`: it's as big as one point.
            extents: Arc::new(vec![Vec3::ZERO]),
        };
        layers.push(empty(FoilType::Standard));
        for piece in pieces {
            match piece {
                Piece::Faces { turn, faces, batch } => {
                    let Some(quads) = quads(game, faces, &batch) else { continue };
                    let [x, y, z] = turn.map(|axis| Vec3::from_array(axis).extend(0.0));
                    layers.push(LayerRender {
                        geometry: LayerGeometry::Quads(Arc::new(model(quads, layer.uses_block_light, &layer.particle))),
                        tints: match kind(batch.material) {
                            Some(kind) => vec![batch.color as i32, kind],
                            None => vec![batch.color as i32],
                        },
                        matrix: layer.matrix * Mat4::from_cols(x, y, z, Vec3::ZERO.extend(1.0)),
                        extents: Arc::new(Vec::new()),
                        ..empty(FoilType::None)
                    });
                }
                Piece::Thing { place, thing: Thing::Item { stack, display, seed, .. } } => {
                    let Ok(stack) = crate::game::api_values::stack_value(&stack) else { continue };
                    let [x, y, z, at] = place.place.map(Vec3::from_array);
                    let at = layer.matrix * Mat4::from_cols(x.extend(0.0), y.extend(0.0), z.extend(0.0), at.extend(1.0));
                    let inner = game.resolve_item(&stack, context(display), owner, seed);
                    layers.extend(inner.layers.into_iter().map(|inner| LayerRender { matrix: at * inner.matrix, nested: true, ..inner }));
                }
                Piece::Thing { thing: Thing::Block { .. }, .. } => ::mod_geckolib::resources::once("A block can't hang on an item yet".to_owned()),
            }
        }
    }
    state.layers = layers;
    state.animated = true;
    state
}

/// The second colour of a piece, which isn't used, says what's special about it.
const SHINES: i32 = i32::from_be_bytes(*b"GLOW");
const SEEN_THROUGH: i32 = i32::from_be_bytes(*b"GLAS");
fn kind(material: Material) -> Option<i32> {
    match material {
        Material::Cutout | Material::CutoutCull | Material::Outline => None,
        Material::Eyes | Material::EnergySwirl { .. } => Some(SHINES),
        Material::Translucent | Material::TranslucentCull | Material::TranslucentEmissive => Some(SEEN_THROUGH),
    }
}
fn kind_of(layer: &LayerRender) -> Option<i32> {
    match layer.tints[..] {
        [_, kind @ (SHINES | SEEN_THROUGH)] => Some(kind),
        _ => None,
    }
}

/// In the inventory: the direction, as the pieces of `layer` have it, in which a face gets all the light. Elsewhere nobody asks for it.
fn lit(layer: &LayerRender, block_light: bool) -> [f32; 3] {
    use ::horizon_client::item_render::gui::{items_3d_lights, items_flat_lights};
    let (a, b) = if block_light { items_3d_lights() } else { items_flat_lights() };
    // The inventory draws items upside down.
    let to = (a + b) * Vec3::new(1.0, -1.0, 1.0);
    (::glam::Mat3::from_mat4(layer.matrix).transpose() * to).to_array()
}

::std::thread_local! {
    static AS_USUAL: ::core::cell::Cell<bool> = const { ::core::cell::Cell::new(false) };
}
/// Lets the game's own function draw a part, without this change in front of it.
pub fn usual(draw: impl FnOnce()) {
    AS_USUAL.set(true);
    draw();
    AS_USUAL.set(false);
}

/// Draws a state with pieces of ours that shine or can be seen through. `None` when there are none, and the game draws it itself.
pub fn submit(
    game: &Game<'_>,
    state: &ItemRenderState,
    pose: Mat4,
    out: &mut Vec<Vertex>,
    mut as_usual: impl FnMut(&ItemRenderState, &mut Vec<Vertex>),
) -> Option<()> {
    if AS_USUAL.get() || !state.layers.iter().any(|l| kind_of(l).is_some()) {
        return None;
    }
    for run in state.layers.chunk_by(|a, b| kind_of(a) == kind_of(b)) {
        let mut part = ItemRenderState { layers: run.to_vec(), cit_glint: None, ..*state };
        match kind_of(&run[0]) {
            Some(SHINES) => game.submit_item_unlit(&part, pose, FULL_BRIGHT, out),
            Some(_) => {
                // `RenderSetup.sortOnUpload`. The place of whoever looks is where everything is counted from.
                let far = |layer: &LayerRender| match &layer.geometry {
                    LayerGeometry::Quads(model) => model.quads.first().map_or(0.0, |q| {
                        let middle = (Vec3::from_array(q.positions[0]) + Vec3::from_array(q.positions[2])) / 2.0;
                        (pose * layer.matrix).transform_point3(middle).length_squared()
                    }),
                    _ => 0.0,
                };
                part.layers.sort_by(|a, b| far(b).total_cmp(&far(a)));
                as_usual(&part, out);
            }
            None => as_usual(&part, out),
        }
    }
    Some(())
}

fn model(quads: Vec<ModelQuad>, uses_block_light: bool, particle: &str) -> BakedItemModel {
    let particle = Picture { sprite: particle.to_owned(), force_translucent: false };
    BakedItemModel { quads, uses_block_light, particle, transforms: Default::default() }
}

fn quads(game: &Game<'_>, faces: Vec<Face>, batch: &Batch) -> Option<Vec<ModelQuad>> {
    let atlas = &game.gui.atlas.sprites;
    let find = |texture| sprites(texture, batch.material).find(|name| atlas.contains_key(&**name));
    let sprite = find(&batch.texture).map(|name| name.to_string()).or_else(|| {
        ::mod_geckolib::faces::missing(&batch.texture);
        atlas.contains_key("horizon/missing").then(|| "horizon/missing".to_owned())
    })?;
    // `CustomBoneTextureGeoLayer`: how much larger the picture is that the faces were measured on.
    let size = |name: &str| atlas.get(name).map(|r| [r.u1 - r.u0, r.v1 - r.v0]);
    let ratio = match batch.measured_on.as_ref().and_then(find).and_then(|base| size(&base)).zip(size(&sprite)) {
        Some((base, own)) => ::std::array::from_fn(|i| base[i] / own[i]),
        None => [1.0f32; 2],
    };
    let bright = matches!(batch.material, Material::TranslucentEmissive | Material::Eyes | Material::EnergySwirl { .. });
    let light = match batch.light {
        _ if bright => 15,
        LIGHT_OF_ITEM => 0,
        light => (light >> 12 & 15) as u8,
    };
    let force_translucent = !matches!(batch.material, Material::Cutout | Material::CutoutCull | Material::Outline);
    let material = Picture { sprite, force_translucent };
    let quad = |face: Face| ModelQuad {
        positions: face.corners,
        uv: face.uv.map(|uv| [uv[0] * ratio[0], uv[1] * ratio[1]]),
        facing: Direction::Up,
        cull: None,
        material: material.clone(),
        tint_index: 0,
        shade_direction_override: None,
        light_emission: light,
        light: [light, 0],
        color: None,
        ambient_occlusion: None,
        render_type: None,
        shade: true,
    };
    Some(faces.into_iter().map(quad).collect())
}

const PLACES: [(DisplayContext, Place); 10] = [
    (DisplayContext::None, Place::None),
    (DisplayContext::ThirdPersonLeftHand, Place::ThirdPersonLeftHand),
    (DisplayContext::ThirdPersonRightHand, Place::ThirdPersonRightHand),
    (DisplayContext::FirstPersonLeftHand, Place::FirstPersonLeftHand),
    (DisplayContext::FirstPersonRightHand, Place::FirstPersonRightHand),
    (DisplayContext::Head, Place::Head),
    (DisplayContext::Gui, Place::Gui),
    (DisplayContext::Ground, Place::Ground),
    (DisplayContext::Fixed, Place::Fixed),
    (DisplayContext::OnShelf, Place::OnShelf),
];
fn place(display: DisplayContext) -> Place {
    PLACES.iter().find(|(d, _)| *d == display).map_or(Place::None, |(_, p)| *p)
}
fn context(place: Place) -> DisplayContext {
    PLACES.iter().find(|(_, p)| *p == place).map_or(DisplayContext::None, |(d, _)| *d)
}
