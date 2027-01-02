// Puts the pictures of `mod_framedblocks::pictures` in the items: `crate::game::item_draw::fnr_framedblocks_items`.
use super::ItemRenderState;
use ::glam::{Mat3, Mat4, Vec3};
use ::horizon_assets::bake::ModelQuad;
use ::horizon_assets::item_bake::BakedItemModel;
use ::horizon_assets::item_model::FoilType;
use ::horizon_assets::model::{Direction, Material};
use ::horizon_client::item_render::{LayerGeometry, LayerRender};
use ::mod_framedblocks::banner;
use ::mod_framedblocks::cut::Dir;
use ::mod_framedblocks::draw::light;
use ::mod_framedblocks::pictures::{self, MARK, Picture};
use ::std::collections::HashMap;
use ::std::sync::{Arc, Mutex, PoisonError};

::std::thread_local! {
    static INSIDE: ::core::cell::Cell<bool> = const { ::core::cell::Cell::new(false) };
}

/// Runs the game's own function, which this change is in front of. `None` when that is what's running now.
pub fn once(original: impl FnOnce() -> ItemRenderState) -> Option<ItemRenderState> {
    if INSIDE.replace(false) {
        return None;
    }
    INSIDE.set(true);
    let state = original();
    INSIDE.set(false);
    Some(state)
}

/// The quads that face one way. Horizon shades an item's quad by the side of the block it faces, so slopes lie turned in it, and `turn` turns
/// them back.
#[derive(Clone)]
struct Part {
    turn: Mat4,
    model: Arc<BakedItemModel>,
    tints: Vec<i32>,
    extents: Arc<Vec<Vec3>>,
}

/// The game knows a model by its place in memory, so none that stays may ever go away while its pictures are in use.
static MADE: Mutex<Option<HashMap<(u32, bool), Arc<Vec<Part>>>>> = Mutex::new(None);

/// `slot`: it's drawn in a slot of a window or the hotbar.
pub fn add(mut state: ItemRenderState, slot: bool) -> ItemRenderState {
    if !state.layers.iter().any(marked) {
        return state;
    }
    let mut layers = Vec::with_capacity(state.layers.len() + 1);
    for mut layer in state.layers {
        let Some(picture) = marked(&layer).then(|| pictures::picture(layer.tints[2])).flatten() else {
            layers.push(layer);
            continue;
        };
        let parts = made(&picture, &layer, slot);
        let base = layer.matrix;
        if !picture.lasting {
            // An enchanted layer with nothing in it: with that the game doesn't keep the quads for another frame.
            layers.push(LayerRender {
                geometry: LayerGeometry::Quads(Arc::new(model(Vec::new(), &layer))),
                tints: Vec::new(),
                foil: FoilType::Standard,
                extents: Arc::new(Vec::new()),
                particle: layer.particle.clone(),
                ..layer
            });
            state.animated = true;
        }
        let lay = |part: &Part, from: &LayerRender| LayerRender {
            geometry: LayerGeometry::Quads(part.model.clone()),
            tints: part.tints.clone(),
            matrix: base * part.turn,
            particle: from.particle.clone(),
            extents: part.extents.clone(),
            // `FramedBlockItemModel` and `PaintRollerItemModel` never make theirs shine.
            foil: FoilType::None,
            ..*from
        };
        let more: Vec<_> = parts.iter().map(|part| lay(part, &layer)).collect();
        if picture.on_top {
            layer.tints.clear();
            layers.push(layer);
        }
        layers.extend(more);
    }
    state.layers = layers;
    state
}

fn marked(layer: &LayerRender) -> bool {
    layer.tints.len() == 3 && layer.tints[1] == MARK
}

fn made(picture: &Picture, layer: &LayerRender, slot: bool) -> Arc<Vec<Part>> {
    if !picture.lasting {
        return Arc::new(parts(picture, layer, slot));
    }
    let mut made = MADE.lock().unwrap_or_else(PoisonError::into_inner);
    made.get_or_insert_default().entry((picture.number, slot)).or_insert_with(|| Arc::new(parts(picture, layer, slot))).clone()
}

fn model(quads: Vec<ModelQuad>, layer: &LayerRender) -> BakedItemModel {
    BakedItemModel {
        quads,
        uses_block_light: layer.uses_block_light,
        particle: Material { sprite: layer.particle.clone(), force_translucent: false },
        transforms: [const { None }; 9],
    }
}

fn side(dir: Dir) -> Direction {
    match dir {
        Dir::Down => Direction::Down,
        Dir::Up => Direction::Up,
        Dir::North => Direction::North,
        Dir::South => Direction::South,
        Dir::West => Direction::West,
        Dir::East => Direction::East,
    }
}

fn parts(picture: &Picture, layer: &LayerRender, slot: bool) -> Vec<Part> {
    /// With this much between them, two quads still face the same way.
    const SAME: f32 = 0.999;
    let mut ways: Vec<(Vec3, Vec<ModelQuad>, Vec<i32>, Vec<Vec3>)> = vec![(Vec3::ZERO, vec![], vec![], vec![])];
    for (number, drawn) in picture.drawn.iter().enumerate() {
        let normal = Vec3::from_array(light::normal(&drawn.face.positions)).normalize_or_zero();
        // The first part is for everything straight.
        let straight = normal.abs().max_element() > SAME || normal == Vec3::ZERO;
        let at = if straight { Some(0) } else { ways.iter().skip(1).position(|(way, ..)| way.dot(normal) > SAME).map(|at| at + 1) };
        let at = at.unwrap_or_else(|| {
            ways.push((normal, vec![], vec![], vec![]));
            ways.len() - 1
        });
        let (way, quads, tints, extents) = &mut ways[at];
        let turn = turn(*way).transpose();
        let color = if slot && picture.cloth.is_some_and(|cloth| number >= cloth) { banner::in_slot(drawn.color, normal.to_array()) } else { drawn.color } as i32;
        let tint = tints.iter().position(|tint| *tint == color).unwrap_or_else(|| {
            tints.push(color);
            tints.len() - 1
        });
        let positions = drawn.face.positions.map(Vec3::from_array);
        extents.extend(positions.map(|at| turn * at));
        quads.push(ModelQuad {
            positions: positions.map(|at| (turn * at).to_array()),
            uv: drawn.face.uvs,
            facing: if straight { side(light::nearest(normal.to_array())) } else { Direction::Up },
            cull: None,
            material: Material { sprite: drawn.sprite.clone(), force_translucent: drawn.face.translucent },
            tint_index: tint as i32,
            shade_direction_override: None,
            light_emission: drawn.face.light[0],
            light: drawn.face.light,
            color: None,
            ambient_occlusion: None,
            render_type: None,
            shade: drawn.face.shade,
        });
    }
    let some = ways.into_iter().filter(|(_, quads, ..)| !quads.is_empty());
    some.map(|(way, quads, tints, extents)| Part {
        turn: Mat4::from_mat3(turn(way)),
        model: Arc::new(model(quads, layer)),
        tints,
        extents: Arc::new(extents),
    })
    .collect()
}

/// Turns up into `way`.
fn turn(way: Vec3) -> Mat3 {
    if way == Vec3::ZERO {
        return Mat3::IDENTITY;
    }
    let side = way.any_orthonormal_vector();
    Mat3::from_cols(side, way, side.cross(way))
}
