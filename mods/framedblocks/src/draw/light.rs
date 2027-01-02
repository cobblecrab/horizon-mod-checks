//! Light and shade of a quad's corners, exactly as Horizon draws every other block. From Horizon's `mesher/lighting.rs` and
//! `QuadShape` (LGPL-3.0, by the Horizon authors), which follow Minecraft's `BlockModelLighter`.
//!
//! Slanted quads are lit as NeoForge lights them with its own setting `enhancedLighting`, which is on unless a player turns it off:
//! as a mix of the flat sides they lean towards. Written anew after its `EnhancedBlockModelLighter`.
use super::game::{Facts, Game};
use crate::cut::Dir;
use mod_api::{BlockAndTintGetter, LightLayer};

const FULL_BRIGHT: u32 = 0x00F0_00F0;
/// Two blocks around the section: that far the light of a corner is looked at.
const EDGE: i32 = 2;
const WIDE: i32 = 16 + 2 * EDGE;

#[derive(Clone, Copy)]
struct Cell {
    seen: u32,
    state: u32,
    facts: Facts,
    /// Sky light times 16, and block light.
    light: u8,
}

/// The blocks and the light around a section, each asked once.
pub struct Around {
    cells: Vec<Cell>,
    now: u32,
}

impl Default for Around {
    fn default() -> Self {
        let cell = Cell { seen: 0, state: 0, facts: Facts::default(), light: 0 };
        Self { cells: vec![cell; (WIDE * WIDE * WIDE) as usize], now: 0 }
    }
}

/// What is asked about the blocks around a section.
pub struct Surroundings<'a> {
    pub around: &'a mut Around,
    pub game: &'a dyn Game,
    pub level: &'a dyn BlockAndTintGetter,
    pub origin: [i32; 3],
    /// What a frame's block inside changes about the frame's own facts.
    pub frame: &'a dyn Fn([i32; 3], Facts) -> Facts,
}

impl Surroundings<'_> {
    /// Forgets the last section.
    pub fn begin(&mut self) {
        self.around.now = self.around.now.wrapping_add(1).max(1);
    }

    /// The cell at `at`, counted from the section's lowest corner.
    fn cell(&mut self, at: [i32; 3]) -> Cell {
        let [x, y, z] = at.map(|v| v + EDGE);
        let index = ((y * WIDE + z) * WIDE + x) as usize;
        let known = self.around.cells[index];
        if known.seen == self.around.now {
            return known;
        }
        let pos = std::array::from_fn(|i| self.origin[i] + at[i]);
        let state = self.game.number(self.level.block_state(pos));
        let mut facts = self.game.facts(state);
        if facts.framed {
            facts = (self.frame)(pos, facts);
        }
        let of = |layer| self.level.brightness(layer, pos).clamp(0, 15) as u8;
        let light = of(LightLayer::Sky) << 4 | of(LightLayer::Block);
        let cell = Cell { seen: self.around.now, state, facts, light };
        self.around.cells[index] = cell;
        cell
    }

    pub fn state(&mut self, at: [i32; 3]) -> u32 {
        self.cell(at).state
    }

    /// The light at `at` as seen through a block with `facts`.
    fn coords(&mut self, facts: Facts, at: [i32; 3]) -> u32 {
        packed(facts, self.cell(at).light)
    }

    /// The one light of a quad that isn't lit smoothly.
    pub fn flat(&mut self, own: Facts, at: [i32; 3], facing: Dir, cull: Option<Dir>, shape: &Shape) -> u32 {
        let from = match cull {
            Some(side) => step(at, side),
            None if shape.cubic(own.full) => step(at, facing),
            None => at,
        };
        self.coords(own, from)
    }

    /// How bright each corner of a flat quad is, and its light. Horizon and Minecraft only know quads with straight edges and with
    /// their corners in one order; NeoForge does as here.
    pub fn smooth(&mut self, at: [i32; 3], facing: Dir, full: bool, shape: &Shape, positions: &[[f32; 3]; 4]) -> ([f32; 4], [u32; 4]) {
        let sides = &SIDES[facing as usize];
        let cubic = shape.cubic(full);
        let next = step(at, facing);
        let base = if cubic { next } else { at };
        let mut sample = |at: [i32; 3]| {
            let cell = self.cell(at);
            (packed(cell.facts, cell.light), cell.facts.shade)
        };
        let beside: [_; 4] = std::array::from_fn(|i| sample(step(base, sides[i])));
        let open: [bool; 4] =
            std::array::from_fn(|i| self.cell(step(step(base, sides[i]), facing)).facts.permeable);
        let mut diagonal = |a: usize, b: usize| {
            if open[b] || open[a] {
                let cell = self.cell(step(step(base, sides[a]), sides[b]));
                (packed(cell.facts, cell.light), cell.facts.shade)
            } else {
                beside[0]
            }
        };
        let (d02, d03, d12, d13) = (diagonal(0, 2), diagonal(0, 3), diagonal(1, 2), diagonal(1, 3));
        let (own, ahead) = (self.cell(at), self.cell(next));
        let center = if cubic || !ahead.facts.solid {
            packed(ahead.facts, ahead.light)
        } else {
            packed(own.facts, own.light)
        };
        let center_shade = if cubic { ahead.facts.shade } else { own.facts.shade };
        let corners = [(beside[3], beside[0], d03), (beside[2], beside[0], d02), (beside[2], beside[1], d12), (beside[3], beside[1], d13)];
        let shades = corners.map(|(a, b, c)| (a.1 + b.1 + c.1 + center_shade) * 0.25);
        let lights = corners.map(|(a, b, c)| smooth_blend(a.0, b.0, c.0, center));
        mixed(facing, positions, shades, lights)
    }
}

/// What the corners of a quad get from those of the whole side: by where they lie, whatever their order.
fn mixed(facing: Dir, positions: &[[f32; 3]; 4], shades: [f32; 4], lights: [u32; 4]) -> ([f32; 4], [u32; 4]) {
    let by = positions.map(|p| corner_weights(facing, p.map(|v| v.clamp(0.0, 1.0))));
    let bright = by.map(|by| (0..4).map(|i| shades[i] * by[i]).sum::<f32>().clamp(0.0, 1.0));
    (bright, by.map(|by| weighted_blend(lights, by)))
}

/// Light and brightness at the four corners of a whole side of a block, in the order of `SIDES`' pairs.
#[derive(Clone, Copy)]
struct Whole {
    brightness: [f32; 4],
    light: [u32; 4],
}

impl Surroundings<'_> {
    /// NeoForge's `FullFaceCalculator`: the corners of one side, looked at from `base`.
    fn whole(&mut self, base: [i32; 3], sides: &[Dir; 4], own: Facts, inside: bool, toward: f32) -> Whole {
        let mut look = |at: [i32; 3]| {
            let cell = self.cell(at);
            (packed(cell.facts, cell.light), cell.facts.shade, cell.facts.permeable)
        };
        let beside: [_; 4] = std::array::from_fn(|i| look(step(base, sides[i])));
        let mut diagonal = |a: usize, b: usize| {
            if beside[a].2 || beside[b].2 {
                look(step(step(base, sides[a]), sides[b]))
            } else {
                (beside[a].0, beside[a].1, false)
            }
        };
        let around = [(3, 0, diagonal(0, 3)), (2, 0, diagonal(0, 2)), (2, 1, diagonal(1, 2)), (3, 1, diagonal(1, 3))];
        let center = self.cell(base);
        let center = if inside {
            (packed(own, center.light), own.shade, own.permeable)
        } else {
            (packed(center.facts, center.light), center.facts.shade, center.facts.permeable)
        };
        let corner = |(a, b, c): (usize, usize, (u32, f32, bool))| [beside[a], beside[b], c, center];
        Whole {
            brightness: around.map(|k| corner(k).iter().fold(0.0, |sum, seen| sum + seen.1) * 0.25 * toward),
            light: around.map(|k| clear_blend(corner(k).map(|(light, _, clear)| (light, clear)))),
        }
    }

    /// How bright each corner of a slanted quad is, and its light. `toward` says how bright each side of a block is by itself.
    pub fn slanted(
        &mut self,
        at: [i32; 3],
        own: Facts,
        normal: [f32; 3],
        positions: &[[f32; 3]; 4],
        toward: impl Fn(Dir) -> f32,
    ) -> ([f32; 4], [u32; 4]) {
        // For each axis, seen from inside the block and from outside.
        let mut known = [[None::<Whole>; 2]; 3];
        let (mut brightness, mut light) = ([0.0; 4], [0; 4]);
        for (corner, p) in positions.iter().enumerate() {
            let (mut sum, mut most) = (0.0_f32, 0.0_f32);
            let (mut lights, mut most_light) = ([0; 2], [0; 2]);
            for axis in 0..3 {
                if normal[axis] == 0.0 {
                    continue;
                }
                let facing = Dir::on_axis(axis, normal[axis] > 0.0);
                let deep = if facing.positive() { 1.0 - p[axis] } else { p[axis] };
                let outside = deep < 1.0e-4 || own.full;
                let whole = *known[axis][usize::from(outside)].get_or_insert_with(|| {
                    let base = if outside { step(at, facing) } else { at };
                    self.whole(base, &SIDES[facing as usize], own, !outside, toward(facing))
                });
                let by = corner_weights(facing, p.map(|v| v.clamp(0.0, 1.0)));
                let of = |i: usize| whole.brightness[i] * by[i];
                let bright = (of(0) + of(1) + of(2) + of(3)).clamp(0.0, 1.0);
                let coords = channels(weighted_blend(whole.light, by));
                let part = normal[axis] * normal[axis];
                sum += bright * part;
                most = most.max(bright);
                for i in 0..2 {
                    lights[i] = mix(lights[i], 1.0, coords[i], part);
                    most_light[i] = most_light[i].max(coords[i]);
                }
            }
            brightness[corner] = (sum * 0.75 + most * 0.25).clamp(0.0, 1.0);
            let [block, sky] = std::array::from_fn(|i| mix(lights[i], 0.75, most_light[i], 0.25));
            light[corner] = block | sky << 16;
        }
        (brightness, light)
    }
}

/// A quad's normal, as rounded as NeoForge keeps it.
pub fn normal([a, b, c, d]: &[[f32; 3]; 4]) -> [f32; 3] {
    let p: [f32; 3] = std::array::from_fn(|i| d[i] - b[i]);
    let q: [f32; 3] = std::array::from_fn(|i| c[i] - a[i]);
    let n = [q[1] * p[2] - q[2] * p[1], q[2] * p[0] - q[0] * p[2], q[0] * p[1] - q[1] * p[0]];
    let length = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    // Java's `Math.round` rounds halves up.
    n.map(|v| if length > 0.0 { (v / length * 127.0 + 0.5).floor() / 127.0 } else { v })
}

/// The side that something with this normal faces most: `Direction.getApproximateNearest`.
pub fn nearest(normal: [f32; 3]) -> Dir {
    let (mut most, mut best) = (f32::MIN_POSITIVE, Dir::North);
    for dir in Dir::ALL {
        let toward = normal[dir.axis()] * if dir.positive() { 1.0 } else { -1.0 };
        if toward > most {
            (most, best) = (toward, dir);
        }
    }
    best
}

/// Which part each corner of a whole side has in the point `p` on it.
fn corner_weights(facing: Dir, [x, y, z]: [f32; 3]) -> [f32; 4] {
    let (fx, fy, fz) = (1.0 - x, 1.0 - y, 1.0 - z);
    match facing {
        Dir::Down => [fx * z, fx * fz, x * fz, x * z],
        Dir::Up => [x * z, x * fz, fx * fz, fx * z],
        Dir::North => [y * fx, y * x, fy * x, fy * fx],
        Dir::South => [y * fx, fy * fx, fy * x, y * x],
        Dir::West => [y * z, y * fz, fy * fz, fy * z],
        Dir::East => [fy * z, fy * fz, y * fz, y * z],
    }
}

/// Block and sky light of a corner.
fn channels(coords: u32) -> [u32; 2] {
    [coords & 0xFF, coords >> 16 & 0xFF]
}

fn mix(a: u32, by_a: f32, b: u32, by_b: f32) -> u32 {
    (a as f32 * by_a + b as f32 * by_b + 0.5).floor() as u32 & 0xFF
}

/// NeoForge's mix of four lights: a solid block counts as the darkest open one.
fn clear_blend(seen: [(u32, bool); 4]) -> u32 {
    let [block, sky] = std::array::from_fn(|i| {
        let least = seen.iter().filter(|(_, clear)| *clear).map(|(light, _)| channels(*light)[i]).min().unwrap_or(0);
        seen.iter().map(|(light, _)| channels(*light)[i].max(least)).sum::<u32>() >> 2
    });
    block | sky << 16
}

fn step(at: [i32; 3], to: Dir) -> [i32; 3] {
    let by = to.normal();
    std::array::from_fn(|i| at[i] + by[i])
}

/// Block light times 16, and sky light times 16 in the upper half.
fn packed(facts: Facts, light: u8) -> u32 {
    if facts.emissive {
        return FULL_BRIGHT;
    }
    u32::from((light & 15).max(facts.emission)) << 4 | u32::from(light >> 4) << 20
}

/// `coords` with at least this block and sky light.
pub fn at_least(coords: u32, [block, sky]: [u8; 2]) -> u32 {
    if block == 0 && sky == 0 {
        return coords;
    }
    (coords >> 4 & 15).max(u32::from(block)) << 4 | (coords >> 20 & 15).max(u32::from(sky)) << 20
}

fn smooth_blend(mut a: u32, mut b: u32, mut c: u32, center: u32) -> u32 {
    if center >> 20 & 15 > 2 || center >> 4 & 15 > 2 {
        for n in [&mut a, &mut b, &mut c] {
            if *n == 0 {
                *n = center;
            } else if *n >> 20 & 15 == 0 {
                *n |= center & 0x00FF_0000;
            }
        }
    }
    (a + b + c + center) >> 2 & 0x00FF_00FF
}

fn weighted_blend(c: [u32; 4], by: [f32; 4]) -> u32 {
    let channel = |shift: u32| {
        let v = |i: usize| (c[i] >> shift & 0xFF) as f32 * by[i];
        (v(0) + v(1) + v(2) + v(3)) as i32 as u32 & 0xFF
    };
    channel(0) | channel(16) << 16
}

/// `ARGB.gray`.
pub fn gray(brightness: f32) -> i32 {
    (brightness * 255.0).floor() as i32
}

/// One channel of `ARGB.scaleRGB`.
pub fn scale(channel: i32, by: f32) -> i32 {
    ((channel as f32 * by) as i32).clamp(0, 255)
}

/// Where a quad lies in its block.
#[derive(Clone, Copy, Debug)]
pub struct Shape {
    cubic: [bool; 2],
}

impl Shape {
    /// Whether the quad lies flat against the side it faces.
    pub fn flat(&self) -> bool {
        self.cubic[1]
    }

    pub fn new(positions: &[[f32; 3]; 4], facing: Dir) -> Self {
        let (mut min, mut max) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
        for p in positions {
            for i in 0..3 {
                min[i] = min[i].min(p[i]);
                max[i] = max[i].max(p[i]);
            }
        }
        let (low, high) = (1.0e-4_f32, 0.9999_f32);
        let axis = facing.axis();
        let at_edge = if facing.positive() { max[axis] > high } else { min[axis] < low };
        let flat = min[axis] == max[axis];
        Self { cubic: [flat && at_edge, flat] }
    }

    fn cubic(&self, full: bool) -> bool {
        self.cubic[usize::from(full)]
    }
}

/// `BlockModelLighter.AdjacencyInfo`: the four sides beside each side.
const SIDES: [[Dir; 4]; 6] = {
    use Dir::*;
    [
        [West, East, North, South],
        [East, West, North, South],
        [Up, Down, East, West],
        [West, East, Down, Up],
        [Up, Down, North, South],
        [Down, Up, North, South],
    ]
};
