//! What stands in a 3D scene, `GuidebookLevel`.
use super::camera::{Camera, Matrix, Point, Ray};
use super::filled::{Filled, pack, unpack};
use mod_api::{BlockState, SceneBlockEntity, SceneEntity};
use std::collections::HashMap;

/// One block, and what has to be known of it that only the game can tell.
#[derive(Clone, Debug)]
pub struct Cell {
    pub state: BlockState,
    pub entity: Option<SceneBlockEntity>,
    /// It can't be seen at all, such as a light block.
    pub hidden: bool,
    /// The boxes of its outline, from 0 to 1.
    pub outline: Vec<[f64; 6]>,
    pub fluid: Option<Fluid>,
    /// The key of its name.
    pub name: String,
}

/// Water, lava or another fluid in a block.
#[derive(Clone, Debug, PartialEq)]
pub struct Fluid {
    pub kind: String,
    /// `getOwnHeight`.
    pub height: f32,
}

/// An entity and the room it takes.
#[derive(Clone, Debug)]
pub struct Being {
    pub entity: SceneEntity,
    pub min: [f64; 3],
    pub max: [f64; 3],
    pub around: Around,
}

/// What an entity stands in.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Around {
    pub water: bool,
    /// `Strider.tick`: lava where its feet are or just below them.
    pub warm: bool,
}

#[derive(Clone, Debug, Default)]
pub struct World {
    pub filled: Filled,
    pub cells: HashMap<[i32; 3], Cell>,
    pub beings: Vec<Being>,
}

impl World {
    /// What an entity at `feet` stands in, when it takes the room from `min` to `max`.
    pub fn around(&self, feet: [f64; 3], min: [f64; 3], max: [f64; 3]) -> Around {
        let fluid = |place: [i32; 3], kind: &str| {
            let fluid = self.cells.get(&place).and_then(|cell| cell.fluid.as_ref());
            fluid
                .filter(|fluid| fluid.kind.ends_with(kind))
                .map(|fluid| f64::from(fluid.height))
        };
        let lava = |below: f64| {
            fluid(
                [feet[0], feet[1] - below, feet[2]].map(|part| part.floor() as i32),
                "lava",
            )
            .is_some()
        };
        let low = min.map(|part| part + 0.001);
        let cells = |axis: usize| low[axis].floor() as i32..(max[axis] - 0.001).ceil() as i32;
        let water = cells(0).any(|x| {
            cells(1).any(|y| {
                cells(2).any(|z| {
                    let own = fluid([x, y, z], "water");
                    let above = fluid([x, y + 1, z], "water");
                    own.is_some_and(|own| f64::from(y) + above.map_or(own, |_| 1.0) >= low[1])
                })
            })
        });
        Around {
            water,
            warm: lava(0.0) || lava(0.2),
        }
    }

    /// `getBounds`: a box of whole blocks around everything.
    fn bounds(&self) -> [[i32; 3]; 2] {
        if self.filled.is_empty() {
            return [[0; 3]; 2];
        }
        let (mut min, mut max) = ([i32::MAX; 3], [i32::MIN; 3]);
        for place in self.filled.iter().map(unpack) {
            for axis in 0..3 {
                min[axis] = min[axis].min(place[axis]);
                max[axis] = max[axis].max(place[axis] + 1);
            }
        }
        for being in &self.beings {
            for axis in 0..3 {
                min[axis] = min[axis].min(being.min[axis] as i32);
                max[axis] = max[axis].max(being.max[axis].ceil() as i32);
            }
        }
        [min, max]
    }

    /// `getWorldCenter`.
    pub fn center(&self) -> Point {
        let (mut min, mut max) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
        for place in self.filled.iter().map(unpack) {
            for axis in 0..3 {
                min[axis] = min[axis].min(place[axis] as f32);
                max[axis] = max[axis].max(place[axis] as f32 + 1.0);
            }
        }
        for being in &self.beings {
            for axis in 0..3 {
                min[axis] = min[axis].min(being.min[axis] as f32);
                max[axis] = max[axis].max(being.max[axis] as f32);
            }
        }
        // Of an empty scene this is not a number, in Java too.
        std::array::from_fn(|axis| (min[axis] + max[axis]) / 2.0)
    }

    /// `GuidebookScene.getBounds`: how much of the page it takes, or nothing when it is empty.
    pub fn seen(&self, matrix: &Matrix) -> Option<[f32; 4]> {
        let mut seen = Seen::default();
        for place in self.filled.iter().map(unpack) {
            if self.cells.get(&place).is_some_and(|cell| cell.hidden) {
                continue;
            }
            seen.add_box(
                matrix,
                place.map(|part| part as f32),
                place.map(|part| (part + 1) as f32),
            );
        }
        for being in &self.beings {
            seen.add_box(
                matrix,
                being.min.map(|part| part as f32),
                being.max.map(|part| part as f32),
            );
        }
        seen.0.iter().all(|part| part.is_finite()).then_some(seen.0)
    }

    /// `pickBlock`: the first block or fluid on the line of sight.
    pub fn pick(&self, ray: &Ray) -> Option<[i32; 3]> {
        let [min, max] = self.bounds().map(|corner| corner.map(|part| part as f32));
        let [near, far] = ray.through(min, max)?;
        let (from, to) = (ray.at(near).map(f64::from), ray.at(far).map(f64::from));
        walk(from, to, |place| {
            let cell = self.cells.get(&place)?;
            let fluid = cell.fluid.as_ref().map(|fluid| {
                let above = self.cells.get(&[place[0], place[1] + 1, place[2]]);
                let full = above
                    .and_then(|above| above.fluid.as_ref())
                    .is_some_and(|above| above.kind == fluid.kind);
                let height = if full { 1.0 } else { fluid.height };
                [0.0, 0.0, 0.0, 1.0, f64::from(height), 1.0]
            });
            cell.outline
                .iter()
                .chain(&fluid)
                .any(|outline| touches(from, to, place, outline))
                .then_some(place)
        })
    }

    pub fn put(&mut self, place: [i32; 3], cell: Cell) {
        self.filled.add(pack(place));
        self.cells.insert(place, cell);
    }

    pub fn take(&mut self, place: [i32; 3]) {
        self.filled.remove(pack(place));
        self.cells.remove(&place);
    }
}

/// How much of the page something takes: left, bottom, right, top.
#[derive(Clone, Copy, Debug)]
pub struct Seen(pub [f32; 4]);

impl Default for Seen {
    fn default() -> Seen {
        Seen([
            f32::INFINITY,
            f32::INFINITY,
            f32::NEG_INFINITY,
            f32::NEG_INFINITY,
        ])
    }
}

impl Seen {
    pub fn add_box(&mut self, matrix: &Matrix, min: Point, max: Point) {
        for corner in 0..8 {
            let place = std::array::from_fn(|axis| {
                if corner >> axis & 1 == 0 {
                    min[axis]
                } else {
                    max[axis]
                }
            });
            let [x, y, _] = matrix.apply(place);
            let [left, bottom, right, top] = &mut self.0;
            (*left, *bottom, *right, *top) = (left.min(x), bottom.min(y), right.max(x), top.max(y));
        }
    }
}

/// `BlockGetter.traverseBlocks`: every block from one place to another, until one answers.
fn walk<T>(from: [f64; 3], to: [f64; 3], mut look: impl FnMut([i32; 3]) -> Option<T>) -> Option<T> {
    if from == to {
        return None;
    }
    let mix = |a: f64, b: f64| a + -1.0e-7 * (b - a);
    let end: [f64; 3] = std::array::from_fn(|axis| mix(to[axis], from[axis]));
    let start: [f64; 3] = std::array::from_fn(|axis| mix(from[axis], to[axis]));
    let mut place = start.map(|part| part.floor() as i32);
    if let Some(found) = look(place) {
        return Some(found);
    }
    let way: [f64; 3] = std::array::from_fn(|axis| end[axis] - start[axis]);
    let step = way.map(|part| if part == 0.0 { 0 } else { part.signum() as i32 });
    let far: [f64; 3] = std::array::from_fn(|axis| {
        if step[axis] == 0 {
            f64::MAX
        } else {
            f64::from(step[axis]) / way[axis]
        }
    });
    let mut next: [f64; 3] = std::array::from_fn(|axis| {
        let inside = start[axis] - start[axis].floor();
        far[axis] * if step[axis] > 0 { 1.0 - inside } else { inside }
    });
    while next.iter().any(|part| *part <= 1.0) {
        let [x, y, z] = next;
        let axis = if x < y {
            if x < z { 0 } else { 2 }
        } else if y < z {
            1
        } else {
            2
        };
        place[axis] += step[axis];
        next[axis] += far[axis];
        if let Some(found) = look(place) {
            return Some(found);
        }
    }
    None
}

/// Whether a line goes through one box of a block's outline.
fn touches(from: [f64; 3], to: [f64; 3], place: [i32; 3], outline: &[f64; 6]) -> bool {
    let (mut near, mut far) = (0.0_f64, 1.0_f64);
    for axis in 0..3 {
        let way = to[axis] - from[axis];
        let (min, max) = (
            outline[axis] + f64::from(place[axis]),
            outline[axis + 3] + f64::from(place[axis]),
        );
        if way.abs() < 1.0e-7 {
            if from[axis] < min || from[axis] > max {
                return false;
            }
            continue;
        }
        let (a, b) = ((min - from[axis]) / way, (max - from[axis]) / way);
        near = near.max(a.min(b));
        far = far.min(a.max(b));
    }
    near <= far
}

/// `centerScene`: the middle of what is seen goes to the middle of its place on the page.
pub fn center_on(camera: &mut Camera, [left, bottom, right, top]: [f32; 4]) {
    camera.offset = [-(right - left) / 2.0 - left, -(top - bottom) / 2.0 - bottom];
}

#[cfg(test)]
mod around {
    use super::*;

    #[test]
    fn a_fish_is_wet_and_a_strider_is_warm() {
        let mut world = World::default();
        let mut put = |place, kind: &str, height| {
            let fluid = Some(Fluid {
                kind: kind.into(),
                height,
            });
            let state = crate::page::tests::state(0, false);
            let (entity, hidden, outline, name) = (None, false, Vec::new(), String::new());
            world.cells.insert(
                place,
                Cell {
                    state,
                    entity,
                    hidden,
                    outline,
                    fluid,
                    name,
                },
            );
        };
        put([0, 0, 0], "minecraft:water", 0.5);
        put([5, -1, 0], "minecraft:lava", 8.0 / 9.0);
        let at = |x: f64, y: f64| {
            let around = world.around([x, y, 0.5], [x - 0.2, y, 0.3], [x + 0.2, y + 0.4, 0.7]);
            (around.water, around.warm)
        };
        assert_eq!(
            [at(0.5, 0.0), at(0.5, 0.6), at(1.1, 0.0), at(1.5, 0.0)],
            [(true, false), (false, false), (true, false), (false, false)]
        );
        assert_eq!(
            [at(5.5, -0.5), at(5.5, 0.0), at(5.5, 0.3)],
            [(false, true), (false, true), (false, false)]
        );
    }
}
