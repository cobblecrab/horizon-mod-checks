//! Which half of a double block a click hits: the original's `hitSecondary`. About forty blocks have a rule of their own there, the
//! others ask which half's outline is nearest.
use crate::bent;
use crate::cut::Dir;
use crate::place::{self, Turn};
use crate::tables::{Block, State, tables};

pub struct Click {
    pub pos: [i32; 3],
    pub side: Dir,
    /// Where the click is, where the player's eyes are and where they look to, in the world.
    pub hit: [f64; 3],
    pub eye: [f64; 3],
    pub look: [f64; 3],
}

impl Click {
    /// `MathUtils.fractionInDir`. What sits on the high edge of a block counts as the low edge, as in the original.
    fn along(&self, dir: Dir) -> f64 {
        let at = self.hit[dir.axis()];
        let part = at - at.floor();
        if dir.positive() { part } else { 1.0 - part }
    }

    /// Whether the player looks through the triangle `corners` in the block: `Triangle.intersects`.
    fn through(&self, corners: [[f64; 3]; 3]) -> bool {
        let less = |a: [f64; 3], b: [f64; 3]| -> [f64; 3] { std::array::from_fn(|i| a[i] - b[i]) };
        let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        let cross = |a: [f64; 3], b: [f64; 3]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
        let none = |value: f64| value.abs() < f64::from(1.0e-5_f32);
        let look = unit(self.look);
        let from = less(self.eye, self.pos.map(f64::from));
        let (one, two) = (less(corners[1], corners[0]), less(corners[2], corners[0]));
        let p = cross(look, two);
        let size = dot(one, p);
        if none(size) {
            return false;
        }
        let by = 1.0 / size;
        let t = less(from, corners[0]);
        let u = by * dot(t, p);
        let q = cross(t, one);
        let v = by * dot(look, q);
        (0.0..=1.0).contains(&u) && v >= 0.0 && u + v <= 1.0 && !none(by * dot(two, q))
    }
}

/// `Vec3.normalize`.
fn unit(way: [f64; 3]) -> [f64; 3] {
    let length = way.iter().map(|v| v * v).sum::<f64>().sqrt();
    if length < f64::from(1.0e-5_f32) { [0.0; 3] } else { way.map(|v| v / length) }
}

/// Whether the second half was clicked. `height`: how high the first half of an adjustable block is.
pub fn second(block: &Block, state: State, height: i32, click: &Click) -> bool {
    let Some(parts) = block.parts(state).filter(|_| block.double()) else { return false };
    own_rule(block, state, height, click).unwrap_or_else(|| nearest(parts, click))
}

fn nearest([first, second]: [(u16, State); 2], click: &Click) -> bool {
    let step = unit(click.look).map(|v| v * (1.0 / 16.0));
    let at = |by: f64| std::array::from_fn(|i| click.hit[i] + step[i] * by - f64::from(click.pos[i]));
    let (from, to) = (at(-1.0), at(1.0));
    let hit = |(number, state): (u16, State)| {
        let shape = tables().blocks[usize::from(number)].shape(state);
        clip(&tables().shapes[usize::from(shape)], from, to)
    };
    let Some(second) = hit(second) else { return false };
    let Some(first) = hit(first) else { return true };
    let far = |hit: [f64; 3]| (0..3).map(|i| (hit[i] + f64::from(click.pos[i]) - click.eye[i]).powi(2)).sum::<f64>();
    far(second) < far(first)
}

/// Where the line between two points first meets a shape.
fn clip(shape: &[[f32; 6]], from: [f64; 3], to: [f64; 3]) -> Option<[f64; 3]> {
    let by: [f64; 3] = std::array::from_fn(|i| to[i] - from[i]);
    if by.iter().map(|v| v * v).sum::<f64>() < 1.0e-7 {
        return None;
    }
    // A shape that the line starts in is met right there, as `VoxelShape.clip` looks a thousandth ahead.
    let ahead: [f64; 3] = std::array::from_fn(|i| from[i] + by[i] * 0.001);
    let mut nearest: Option<f64> = None;
    for one in shape {
        let (low, high): ([f64; 3], [f64; 3]) = (std::array::from_fn(|i| one[i].into()), std::array::from_fn(|i| one[i + 3].into()));
        if (0..3).all(|i| ahead[i] >= low[i] && ahead[i] < high[i]) {
            return Some(ahead);
        }
        for axis in 0..3 {
            if by[axis].abs() < 1.0e-7 {
                continue;
            }
            let side = if by[axis] > 0.0 { low[axis] } else { high[axis] };
            let time = (side - from[axis]) / by[axis];
            let within = |i: usize| {
                let at = from[i] + by[i] * time;
                i == axis || (at > low[i] - 1.0e-7 && at < high[i] + 1.0e-7)
            };
            if time > 0.0 && time < nearest.unwrap_or(1.0) && (0..3).all(within) {
                nearest = Some(time);
            }
        }
    }
    nearest.map(|time| std::array::from_fn(|i| from[i] + by[i] * time))
}

/// A slope with rails of blocks: its first half is the slope.
pub fn is_fancy_rail(block: &Block) -> bool {
    block.id.starts_with("framedblocks:framed_fancy_") && block.id.ends_with("rail_slope")
}

fn own_rule(block: &Block, state: State, height: i32, click: &Click) -> Option<bool> {
    let name = block.id.strip_prefix("framedblocks:framed_")?;
    if name.starts_with("adj_double_") {
        let facing = bent::facing(block, state)?;
        return Some(match click.side {
            side if side == facing => true,
            side if side == facing.opposite() => false,
            _ => (click.along(facing) * 16.0) as i32 >= height,
        });
    }
    if is_fancy_rail(block) {
        let up = place::dir(block.get(state, "shape")?.strip_prefix("ascending_")?);
        return Some(click.side == Dir::Up || click.side == up.opposite());
    }
    let prism = match name {
        "elevated_inner_double_prism" => Some("facing_axis"),
        "elevated_inner_double_sloped_prism" => Some("facing_dir"),
        _ => None,
    };
    if let Some(property) = prism {
        let (facing, other) = block.get(state, property)?.split_once('_')?;
        let facing = place::dir(facing);
        let both = match other {
            "x" => click.side.axis() == 0,
            "y" => click.side.axis() == 1,
            "z" => click.side.axis() == 2,
            other => click.side == place::dir(other),
        };
        if !both || click.side.axis() == facing.axis() {
            return Some(click.side == facing);
        }
        let across = Dir::on_axis(3 - facing.axis() - click.side.axis(), true);
        return Some(click.along(facing) - 0.5 > (click.along(across) - 0.5).abs());
    }
    let facing = place::dir(block.get(state, "facing")?);
    if let Some(turn) = block.get(state, "rotation").and_then(Turn::by_name) {
        return turned(name, facing, turn, block.is(state, "front"), click);
    }
    let top = block.is(state, "top");
    standing(name, facing, top, block.is(state, "top_half"), click).or_else(|| by_type(name, facing, block.get(state, "type")?, click))
}

/// The slanted line over a floor or ceiling, between the corners beside `facing`.
fn beyond_diagonal(facing: Dir, click: &Click) -> bool {
    let (x, z) = (click.along(Dir::East), click.along(Dir::South));
    let beyond = if facing.axis() == 0 { x >= z } else { z >= 1.0 - x };
    beyond != facing.positive()
}

/// Blocks that have only a way they face, and maybe a top.
fn standing(name: &str, facing: Dir, top: bool, top_half: bool, click: &Click) -> Option<bool> {
    let side = click.side;
    let along = |dir| click.along(dir);
    let (back, left, right) = (facing.opposite(), facing.counterclockwise(), facing.clockwise());
    let base = if top { Dir::Up } else { Dir::Down };
    let front = base.opposite();
    // How far a slab-high slope is from its low edge: seen from its own floor.
    let slab = |towards: Dir| (along(front) - 0.5) * 2.0 >= along(towards);
    Some(match name {
        "double_half_slope" => {
            if side == facing || side == Dir::Down {
                false
            } else if side == back || side == Dir::Up {
                true
            } else {
                along(Dir::Up) >= along(facing)
            }
        }
        "vertical_double_half_slope" => {
            if side == facing || side == left {
                false
            } else if side == back || side == right {
                true
            } else {
                beyond_diagonal(facing, click)
            }
        }
        "double_threeway_corner" | "double_prism_corner" => {
            if side == facing || side == left || side == base {
                false
            } else if side == front {
                beyond_diagonal(facing, click)
            } else {
                over(base, if side == right { facing } else { left }, click)
            }
        }
        "ext_double_corner_slope_panel" => {
            if side == base {
                false
            } else if side == back || side == right {
                true
            } else if side == front {
                along(back) > 0.5 || along(right) > 0.5
            } else {
                let flat = along(if side == facing { right } else { back });
                flat >= 0.5 && (flat - 0.5) * 2.0 > along(base)
            }
        }
        "ext_inner_double_corner_slope_panel" => {
            if side == base || side == back || side == right {
                false
            } else if side == front {
                along(facing) > 0.5 && along(left) > 0.5
            } else {
                let flat = along(if side == facing { left } else { facing });
                flat >= 0.5 && (flat - 0.5) * 2.0 > along(base)
            }
        }
        "large_double_corner_slope_panel" | "small_double_corner_slope_panel" => {
            if side.axis() == 1 {
                side == front
            } else if side == back || side == right {
                false
            } else {
                let flat = along(if side == facing { left } else { facing });
                if name.starts_with("small") { (flat - 0.5) * 2.0 > along(base) } else { flat > 0.5 || flat * 2.0 > along(base) }
            }
        }
        "double_slope_slab" => {
            if side == back || side == Dir::Up {
                true
            } else if side == facing || side == Dir::Down {
                false
            } else {
                (along(Dir::Up) - if top_half { 0.5 } else { 0.0 }) * 2.0 >= along(facing)
            }
        }
        "elevated_double_slope_slab" => {
            if side == Dir::Up {
                !top
            } else if side == Dir::Down || side == facing {
                top
            } else if side == back {
                (along(Dir::Up) >= 0.5) != top
            } else {
                slab(facing)
            }
        }
        "flat_double_slope_slab_corner" => {
            if side.axis() == 1 {
                side == front
            } else if side == facing || side == left {
                false
            } else {
                let up = along(Dir::Up) - if top_half { 0.5 } else { 0.0 };
                (if top { 0.5 - up } else { up }) * 2.0 >= along(if side == right { facing } else { left })
            }
        }
        "flat_elev_double_slope_slab_corner" => {
            if side.axis() == 1 {
                side == front
            } else if side == back || side == right {
                (along(Dir::Up) >= 0.5) != top
            } else {
                slab(if side == facing { left } else { facing })
            }
        }
        "flat_elev_inner_double_slope_slab_corner" => {
            if side.axis() == 1 {
                side == front
            } else if side == facing || side == left {
                false
            } else {
                slab(if side == right { facing } else { left })
            }
        }
        "sloped_double_stairs" => {
            if side == front {
                along(right) > along(facing)
            } else if side == back || side == right {
                along(front) > 0.5
            } else {
                false
            }
        }
        "sliced_sloped_stairs_slab" => {
            if side == base {
                false
            } else if side == facing || side == left {
                along(base) < 0.5
            } else if side == front && along(right) < along(facing) {
                true
            } else if side != front && along(base) > 0.5 {
                false
            } else {
                !click.through(flat_triangle(facing))
            }
        }
        "sliced_sloped_stairs_slope" => {
            if side == facing || side == left {
                false
            } else if side == base {
                along(right) > along(facing)
            } else if side == front && along(right) < along(facing) {
                false
            } else if side != front && along(base) > 0.5 {
                true
            } else {
                click.through(flat_triangle(facing))
            }
        }
        _ => return None,
    })
}

/// Whether a click on a side is beyond the slope that rises from `base` towards `to`.
fn over(base: Dir, to: Dir, click: &Click) -> bool {
    if base == Dir::Up { click.along(Dir::Up) <= 1.0 - click.along(to) } else { click.along(Dir::Up) >= click.along(to) }
}

/// Slopes and corners with a type.
fn by_type(name: &str, facing: Dir, kind: &str, click: &Click) -> Option<bool> {
    let side = click.side;
    let along = |dir| click.along(dir);
    let (back, left, right) = (facing.opposite(), facing.counterclockwise(), facing.clockwise());
    let base = match kind {
        "bottom" => Dir::Down,
        "top" => Dir::Up,
        _ => facing,
    };
    let lies = kind.starts_with("horizontal");
    let (to_right, high) = (kind.ends_with("_right"), kind.contains("_top"));
    Some(match name {
        "double_slope" if lies => {
            if side == facing || side == left {
                false
            } else if side == back || side == right {
                true
            } else {
                beyond_diagonal(facing, click)
            }
        }
        "double_slope" => {
            if side == facing || side == base {
                false
            } else if side == back || side == base.opposite() {
                true
            } else {
                over(base, facing, click)
            }
        }
        "double_corner" if lies => {
            let (floor, wall) = (if high { Dir::Up } else { Dir::Down }, if to_right { right } else { left });
            if side == facing || side == floor || side == wall {
                false
            } else if side == back {
                true
            } else if side.axis() == 1 {
                let (x, z) = (along(Dir::East), along(Dir::South));
                let beyond = match (facing.axis() == 0, to_right) {
                    (true, true) => x >= 1.0 - z,
                    (true, false) => x >= z,
                    (false, true) => z >= x,
                    (false, false) => z >= 1.0 - x,
                };
                beyond != facing.positive()
            } else {
                over(floor, facing, click)
            }
        }
        "double_corner" => {
            if side == facing || side == base || side == left {
                false
            } else if side == base.opposite() {
                true
            } else {
                over(base, if side == right { facing } else { left }, click)
            }
        }
        "elevated_double_slope_edge" => {
            let other = if lies { left } else { base };
            if side == facing || side == other {
                false
            } else if side == back {
                along(other.opposite()) > 0.5
            } else if side == other.opposite() {
                along(back) > 0.5
            } else {
                let (one, two) = ((along(back) - 0.5) * 2.0, (along(other.opposite()) - 0.5) * 2.0);
                one >= 0.0 && two >= 0.0 && two >= 1.0 - one
            }
        }
        "elev_double_corner_slope_edge" | "elev_double_inner_corner_slope_edge" => {
            let (x, y) =
                if lies { (if to_right { left } else { right }, if high { Dir::Down } else { Dir::Up }) } else { (right, back) };
            let inner = name.contains("_inner_");
            let edge = |to| {
                let (up, flat) = ((along(base.opposite()) - 0.5) * 2.0, (along(to) - 0.5) * 2.0);
                flat >= 0.0 && up >= 1.0 - flat
            };
            if side == base {
                false
            } else if side == base.opposite() {
                let (one, two) = (along(x) > 0.5, along(y) > 0.5);
                if inner { one && two } else { one || two }
            } else if side == x || side == y {
                if inner { edge(if side == x { y } else { x }) } else { along(base.opposite()) > 0.5 }
            } else {
                !inner && edge(if side == x.opposite() { y } else { x })
            }
        }
        _ => return None,
    })
}

/// Blocks against a wall that are turned on it.
fn turned(name: &str, facing: Dir, turn: Turn, front: bool, click: &Click) -> Option<bool> {
    let side = click.side;
    let along = |dir| click.along(dir);
    let back = facing.opposite();
    let (to, beside) = (turn.with_facing(facing), turn.quarter(3).with_facing(facing));
    // The way over a side that isn't the way the block faces.
    let over_side = || {
        let up = if side.axis() == 1 { to.axis() != 1 } else { to.axis() == 1 };
        along(if up { to } else { beside })
    };
    Some(match name {
        "double_slope_panel" => {
            if side == facing || side == to.opposite() {
                false
            } else if side == back || side == to {
                true
            } else {
                (along(facing) - if front { 0.0 } else { 0.5 }) * 2.0 < along(to)
            }
        }
        "extended_double_slope_panel" => {
            if side == facing || side == to.opposite() {
                false
            } else if side == back {
                true
            } else if side == to {
                along(back) > 0.5
            } else {
                (along(back) - 0.5) * 2.0 >= along(to.opposite())
            }
        }
        "flat_double_slope_panel_corner" => {
            if side == facing || side == to.opposite() || side == beside.opposite() {
                false
            } else if side == back {
                true
            } else {
                (along(facing) - if front { 0.0 } else { 0.5 }) * 2.0 < along(if side == to { beside } else { to })
            }
        }
        "flat_ext_double_slope_panel_corner" => {
            if side == facing {
                false
            } else if side == back {
                true
            } else if side == to || side == beside {
                along(back) > 0.5
            } else {
                (along(back) - 0.5) * 2.0 > along(if side == to.opposite() { beside.opposite() } else { to.opposite() })
            }
        }
        "flat_ext_inner_double_slope_panel_corner" => {
            if side == facing || side == to.opposite() || side == beside.opposite() {
                false
            } else if side == back {
                true
            } else {
                (along(back) - 0.5) * 2.0 > along(if side == to { beside.opposite() } else { to.opposite() })
            }
        }
        "ext_double_corner_slope_panel_w" => {
            if side == facing {
                false
            } else if side == to.opposite() || side == beside.opposite() {
                true
            } else if side == back {
                along(to) < 0.5 || along(beside) < 0.5
            } else {
                over_side() <= 0.5 && along(back) > over_side() * 2.0
            }
        }
        "ext_inner_double_corner_slope_panel_w" => {
            if side == facing || side == to.opposite() || side == beside.opposite() {
                false
            } else if side == back {
                along(to) > 0.5 && along(beside) > 0.5
            } else {
                over_side() >= 0.5 && (over_side() - 0.5) * 2.0 > along(facing)
            }
        }
        "large_double_corner_slope_panel_w" | "small_double_corner_slope_panel_w" => {
            if side == facing || side == to.opposite() || side == beside.opposite() {
                false
            } else if side == back {
                true
            } else if name.starts_with("small") {
                (over_side() - 0.5) * 2.0 > along(facing)
            } else {
                over_side() > 0.5 || over_side() * 2.0 > along(facing)
            }
        }
        "vertical_sloped_double_stairs" => {
            if side == to || side == beside {
                along(facing) < 0.5
            } else {
                side == back && along(beside) > along(to.opposite())
            }
        }
        "vertical_sliced_sloped_stairs_panel" | "vertical_sliced_sloped_stairs_slope" => {
            let slope = name.ends_with("_slope");
            let (two, three) = (to.opposite(), turn.quarter(1).with_facing(facing));
            if side == facing {
                slope && along(three.opposite()) > along(two)
            } else if side == two || side == three {
                !slope && along(facing) < 0.5
            } else if side == back {
                if along(three) > along(two.opposite()) { !slope } else { click.through(wall_triangle(facing, turn)) == slope }
            } else if along(facing) > 0.5 {
                slope
            } else {
                click.through(wall_triangle(facing, turn)) == slope
            }
        }
        _ => return None,
    })
}

/// `FramedSlicedSlopedStairsSlabBlockEntity.TRIANGLES`.
fn flat_triangle(facing: Dir) -> [[f64; 3]; 3] {
    match facing {
        Dir::South => [[0.0, 0.5, 0.0], [1.0, 0.5, 0.0], [0.0, 0.5, 1.0]],
        Dir::West => [[1.0, 0.5, 0.0], [0.0, 0.5, 0.0], [1.0, 0.5, 1.0]],
        Dir::East => [[0.0, 0.5, 1.0], [1.0, 0.5, 1.0], [0.0, 0.5, 0.0]],
        _ => [[1.0, 0.5, 1.0], [0.0, 0.5, 1.0], [1.0, 0.5, 0.0]],
    }
}

/// `FramedVerticalSlicedSlopedStairsPanelBlockEntity.getTriangle`.
fn wall_triangle(facing: Dir, turn: Turn) -> [[f64; 3]; 3] {
    // South and east use what north and west have for the turn before or after.
    let turn = match (facing, turn) {
        (Dir::South | Dir::East, Turn::Up) => Turn::Right,
        (Dir::South | Dir::East, Turn::Right) => Turn::Up,
        (Dir::South | Dir::East, Turn::Down) => Turn::Left,
        (Dir::South | Dir::East, Turn::Left) => Turn::Down,
        (_, turn) => turn,
    };
    let flat: [[f64; 2]; 3] = match turn {
        Turn::Up => [[0.0, 1.0], [1.0, 1.0], [0.0, 0.0]],
        Turn::Down => [[1.0, 0.0], [0.0, 0.0], [1.0, 1.0]],
        Turn::Right => [[1.0, 1.0], [0.0, 1.0], [1.0, 0.0]],
        Turn::Left => [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]],
    };
    flat.map(|[a, up]| if facing.axis() == 2 { [a, up, 0.5] } else { [0.5, up, 1.0 - a] })
}
