//! The banner: its pole, which is the game's own, and its cloth, which is the block inside it. The original's `FramedBannerRenderer`,
//! `FramedBannerFlagModel` and `FramedBannerFlagGeometry`.
use crate::cut::{Dir, Op};
use crate::draw::item::{self, Drawn};
use crate::draw::store::{self, Look};
use crate::entity::block_of;
use crate::moving::{self, Quad};
use crate::tables::{Block, Cut, Picture, State, tables};
use std::sync::LazyLock;

use mod_api::{BlockEntityPart, BlockEntityRenderBoundingBoxEvent, BlockEntitySubmitEvent, ClientHost};

pub const STANDING: &str = "framedblocks:framed_banner";
const HANGING: &str = "framedblocks:framed_wall_banner";
/// The picture of the pole, and how big it is.
const POLE: &str = "entity/banner/banner_base";
const SHEET: f32 = 64.0;
/// How big the game draws a banner, and how much bigger than that its cloth is here.
const SMALL: f32 = 0.666_666_7;
const WIDE: f32 = 20.0 / 16.0;

type At = [f32; 3];

/// Which way a banner stands or hangs.
struct Way {
    stands: bool,
    /// In degrees.
    turned: f32,
    /// The side its cloth is cut out for.
    toward: Dir,
}

impl Way {
    fn of(block: &Block, own: State) -> Option<Self> {
        // `Direction.Plane.HORIZONTAL`, and `Direction.toYRot`.
        const AROUND: [Dir; 4] = [Dir::North, Dir::East, Dir::South, Dir::West];
        if block.id == STANDING {
            let turned: usize = block.get(own, "rotation")?.parse().ok()?;
            return Some(Self { stands: true, turned: turned as f32 * 22.5, toward: AROUND[(turned + 8) >> 2 & 3] });
        }
        let facing = block.get(own, "facing").filter(|_| block.id == HANGING)?;
        let at = AROUND.iter().position(|dir| dir.name() == facing)?;
        Some(Self { stands: false, turned: ((at + 2) % 4) as f32 * 90.0, toward: AROUND[at] })
    }

    /// `Axis.YN.rotationDegrees`, about the middle of the block.
    fn round(&self, [x, y, z]: At) -> At {
        let (sin, cos) = self.turned.to_radians().sin_cos();
        [x * cos - z * sin + 0.5, y, x * sin + z * cos + 0.5]
    }

    /// Where a corner of the pole is: the game's own `BannerModel`, in sixteenths.
    fn pole(&self, at: At) -> At {
        let [x, y, z] = at.map(|v| v / 16.0 * SMALL);
        self.round([x, -y, -z])
    }

    /// Where a corner of the cloth is. `swing`: how far it is blown up, in radians.
    fn cloth(&self, [x, y, z]: At, swing: f32) -> At {
        // It was cut out for its own side; `Modifiers.rotateCentered` turns that one to the south.
        let (sin, cos) = match self.toward {
            Dir::South => (0.0, 1.0),
            Dir::West => (1.0, 0.0),
            Dir::North => (0.0, -1.0),
            _ => (-1.0, 0.0),
        };
        let (x, z) = (x - 0.5, z - 0.5);
        let (x, z) = (x * cos + z * sin + 0.5, z * cos - x * sin + 0.5);
        let (sin, cos) = swing.sin_cos();
        let (y, z) = (y * cos - z * sin, y * sin + z * cos);
        let (up, over, out) = if self.stands { (2.0, -0.2, 0.65) } else { (1.0, -0.175, 0.125) };
        let scale = SMALL * WIDE;
        self.round([(x - 0.5) * scale, (y + over) * scale + up, (z + out) * scale - 0.5])
    }

    /// The boxes of the pole and the beam.
    fn boxes(&self) -> Vec<(At, At, [f32; 2])> {
        let beam = if self.stands { [-10.0, -44.0, -1.0] } else { [-10.0, -20.5, 9.5] };
        let mut boxes = vec![(beam, [20.0, 2.0, 2.0], [0.0, 42.0])];
        if self.stands {
            boxes.push(([-1.0, -42.0, -1.0], [2.0, 42.0, 2.0], [44.0, 0.0]));
        }
        boxes
    }
}

/// The sides of a box of one of the game's own models, from the upper left corner on: `ModelPart.Cube`.
fn sides((from, size, [u, v]): (At, At, [f32; 2])) -> [([At; 4], [[f32; 2]; 4]); 6] {
    let [[x0, y0, z0], [x1, y1, z1]] = [from, std::array::from_fn(|i| from[i] + size[i])];
    let [w, h, d] = size;
    let side = |corners: [At; 4], u0: f32, v0: f32, u1: f32, v1: f32| {
        let uv = |x: f32, y: f32| [(u + x) / SHEET, (v + y) / SHEET];
        let [first, second, third, fourth] = corners;
        ([second, third, fourth, first], [uv(u0, v0), uv(u0, v1), uv(u1, v1), uv(u1, v0)])
    };
    [
        side([[x1, y0, z1], [x0, y0, z1], [x0, y0, z0], [x1, y0, z0]], d, 0.0, d + w, d),
        side([[x1, y1, z0], [x0, y1, z0], [x0, y1, z1], [x1, y1, z1]], d + w, d, d + 2.0 * w, 0.0),
        side([[x0, y0, z0], [x0, y0, z1], [x0, y1, z1], [x0, y1, z0]], 0.0, d, d, d + h),
        side([[x1, y0, z0], [x0, y0, z0], [x0, y1, z0], [x1, y1, z0]], d, d, d + w, d + h),
        side([[x1, y0, z1], [x1, y0, z0], [x1, y1, z0], [x1, y1, z1]], d + w, d, 2.0 * d + w, d + h),
        side([[x0, y0, z1], [x1, y0, z1], [x1, y1, z1], [x0, y1, z1]], 2.0 * d + w, d, 2.0 * (d + w), d + h),
    ]
}

/// How the cloth is cut from the block in it: the upper half, a block down, and the lower one, two down.
fn picture(toward: Dir) -> &'static Picture {
    static PICTURES: LazyLock<[Picture; 6]> = LazyLock::new(|| Dir::ALL.map(cut));
    &PICTURES[toward as usize]
}

fn cut(toward: Dir) -> Picture {
    let mut quads = Vec::new();
    for (down, inner) in [(1.0, Dir::Down), (2.0, Dir::Up)] {
        for from in Dir::ALL.into_iter().filter(|from| *from != inner) {
            let mut ops = vec![Op::Offset { to: Dir::Down, by: down }];
            if from == toward {
                ops.push(Op::Position(1.0 / 16.0));
            } else if from != toward.opposite() {
                ops.push(Op::Cut { edge: toward, one: 1.0 / 16.0, two: 1.0 / 16.0 });
            }
            quads.push(Cut { from, cull: Some(from), facing: from, ops: ops.into() });
        }
    }
    Picture { all: true, base: false, force_base: false, uncached: false, solid: true, overlay: false, class: "FramedBannerFlagGeometry", bent: false, quads }
}

/// The quads of the cloth, still where they were cut out.
fn cloth(way: &Way, look: &Look) -> Option<Vec<Drawn>> {
    let number = tables().number(HANGING)?;
    let block = &tables().blocks[usize::from(number)];
    item::lid(number, block.with(block.default_state(), "facing", way.toward.name()), look, picture(way.toward))
}

/// The whole banner as an item: a standing one that doesn't move.
pub fn on_item(block: &Block, look: &Look) -> Option<Vec<Drawn>> {
    let way = Way::of(block, block.default_state())?;
    let mut all = Vec::new();
    for (corners, uvs) in way.boxes().into_iter().flat_map(sides) {
        all.push(item::whole(corners.map(|at| way.pole(at)), uvs, POLE));
    }
    all.extend(cloth(&way, look)?.into_iter().map(|mut drawn| {
        drawn.face.positions = drawn.face.positions.map(|at| way.cloth(at, swing(0.0)));
        // An item hangs in no biome: `FramedBannerRenderer` asks for its colours in an empty world, so leaves and water stay grey.
        if drawn.face.tint >= 0 && look.tints[0].is_none() {
            drawn.color = 0xFFFF_FFFF;
        }
        drawn
    }));
    Some(all)
}

/// How many quads of the item are its pole and its beam.
pub const POLE_QUADS: usize = 2 * 6;

/// The colour of a quad of the cloth in a slot. NeoForge multiplies the way such a quad faces by how small the slot makes the item, and never
/// brings it back to length 1 (`VertexConsumer.applyBakedNormals`), so hardly any of the light in a window falls on it.
pub fn in_slot(color: u32, facing: At) -> u32 {
    // `Lighting.Entry.ITEMS_FLAT`, how `template_banner` turns the item in a slot, and how small it is in a window twice its size.
    const LIGHTS: [At; 2] = [[-0.222_519, -0.171_499, 0.959_726], [-0.215_012, -0.971_825, 0.096_568]];
    const LONG: f32 = 1.0 / (32.0 * 0.5325 * SMALL * WIDE);
    let ([x, y, z], (tilt, yaw)) = (facing, (30.0_f32.to_radians(), 20.0_f32.to_radians()));
    let (x, z) = (x * yaw.cos() + z * yaw.sin(), z * yaw.cos() - x * yaw.sin());
    let (y, z) = (y * tilt.cos() - z * tilt.sin(), y * tilt.sin() + z * tilt.cos());
    let light: f32 = LIGHTS.map(|[a, b, c]| (a * x - b * y + c * z).max(0.0)).iter().sum();
    let bright = |long: f32| (0.4 + 0.6 * long * light).min(1.0);
    crate::saw_screen::shaded(color, bright(LONG) / bright(1.0))
}

/// `phase`: how far it is with one wave.
fn swing(phase: f32) -> f32 {
    use std::f32::consts::PI;
    (-0.0125 + 0.01 * (2.0 * PI * phase).cos()) * PI
}

/// The sides of a banner's pole, counted from its block, for the cracks in it while it is being broken. The original gives those to the
/// pole and not to the cloth.
pub fn pole(state: mod_api::BlockState) -> Option<Vec<[At; 4]>> {
    let (number, own) = crate::states::known(state)?;
    let way = Way::of(&tables().blocks[usize::from(number)], own)?;
    Some(way.boxes().into_iter().flat_map(sides).map(|(corners, _)| corners.map(|at| way.pole(at))).collect())
}

/// Draws the whole banner; there's nothing of it in the still picture of the world.
pub struct Cloth;

#[mod_api::horizon_part]
impl mod_api::BlockPart for Cloth {}

#[mod_api::horizon_part]
impl BlockEntityPart for Cloth {
    fn block_entity_submit(&self, host: &dyn ClientHost, event: &mut BlockEntitySubmitEvent<'_>) {
        let Some(way) = block_of(host, event.state).and_then(|(block, own)| Way::of(block, own)) else { return };
        let pos = event.pos;
        let draw = &mut *event.draw;
        let light = draw.light();
        for (corners, uvs) in way.boxes().into_iter().flat_map(sides) {
            Quad { corners: corners.map(|at| way.pole(at)), uvs, color: 0xFFFF_FFFF, light }.solid(draw, POLE);
        }
        draw.set_light(light);
        let Some(look) = store::get(pos) else { return };
        let Some(drawn) = cloth(&way, &look) else { return };
        let since = pos.iter().zip([7, 9, 13]).map(|(at, by)| i64::from(*at) * by).sum::<i64>() + draw.game_time();
        let swing = swing((since.rem_euclid(100) as f32 + draw.partial()) / 100.0);
        let top = [pos[0], pos[1] + i32::from(way.stands), pos[2]];
        moving::draw(host, draw, [pos, top], &look, drawn, &|at| {
            let [x, y, z] = way.cloth(at, swing);
            [x, y, z]
        });
    }

    fn block_entity_render_bounding_box(&self, host: &dyn ClientHost, event: &mut BlockEntityRenderBoundingBoxEvent<'_>) {
        let stands = block_of(host, event.state).is_some_and(|(block, _)| block.id == STANDING);
        *event.bounds = if stands { [0.0, 0.0, 0.0, 1.0, 2.0, 1.0] } else { [0.0, -1.0, 0.0, 1.0, 1.0, 1.0] };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn way(id: &str, name: &str, value: &str) -> Way {
        let block = &tables().blocks[usize::from(tables().number(id).unwrap())];
        Way::of(block, block.with(block.default_state(), name, value)).unwrap()
    }

    #[test]
    fn a_banner_hangs_before_its_wall() {
        for (facing, axis, far) in [("north", 2, 1.0), ("south", 2, 0.0), ("west", 0, 1.0), ("east", 0, 0.0)] {
            let way = way(HANGING, "facing", facing);
            for (corners, _) in way.boxes().into_iter().flat_map(sides) {
                for at in corners.map(|at| way.pole(at)) {
                    assert!((at[axis] - far).abs() < 0.2, "{facing}: {at:?}");
                }
            }
        }
    }

    #[test]
    fn the_pole_stands_in_the_middle() {
        let way = way(STANDING, "rotation", "3");
        let pole = way.boxes()[1];
        for at in sides(pole).into_iter().flat_map(|(corners, _)| corners).map(|at| way.pole(at)) {
            assert!((at[0] - 0.5).abs() < 0.1 && (at[2] - 0.5).abs() < 0.1 && (-0.001..1.76).contains(&at[1]), "{at:?}");
        }
    }

    /// Measured in Java, on white concrete (207, 213, 214): 88 where the light in a window would make it 161.
    #[test]
    fn dark_in_a_slot() {
        let [_, dark, ..] = in_slot(0xFFFF_FFFF, [0.0, 0.0, 1.0]).to_be_bytes();
        assert!((f32::from(dark) / 255.0 - 88.0 / 161.0).abs() < 0.01, "{dark}");
    }
}
