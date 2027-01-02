//! Cutting, moving and turning one quad, as FramedBlocks' `Modifiers` does it (LGPL-3.0, by XFactHD), to the last bit: the same
//! steps in the same order with the same `f32`s. `table.rs` says which steps make which shape.

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum Dir {
    Down,
    Up,
    North,
    South,
    West,
    East,
}

impl Dir {
    pub const ALL: [Self; 6] = [Self::Down, Self::Up, Self::North, Self::South, Self::West, Self::East];

    /// The side at the high or low end of an axis: x, y, z.
    pub fn on_axis(axis: usize, positive: bool) -> Self {
        [[Self::West, Self::East], [Self::Down, Self::Up], [Self::North, Self::South]][axis][usize::from(positive)]
    }

    pub fn axis(self) -> usize {
        match self {
            Self::West | Self::East => 0,
            Self::Down | Self::Up => 1,
            Self::North | Self::South => 2,
        }
    }
    pub fn positive(self) -> bool {
        matches!(self, Self::Up | Self::South | Self::East)
    }
    pub fn opposite(self) -> Self {
        Self::ALL[self as usize ^ 1]
    }
    pub fn normal(self) -> [i32; 3] {
        let mut normal = [0; 3];
        normal[self.axis()] = if self.positive() { 1 } else { -1 };
        normal
    }
    pub fn name(self) -> &'static str {
        ["down", "up", "north", "south", "west", "east"][self as usize]
    }
}

/// One step. The names of the original's: `cut`, `offset`, `setPosition`, `rotate`, `scaleFace` and `setLightEmission`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Op {
    /// Cuts everything beyond `one` to `two` off the edge towards `edge`. Nothing left: the quad is gone.
    Cut { edge: Dir, one: f32, two: f32 },
    Offset { to: Dir, by: f32 },
    Position(f32),
    Corners([f32; 4]),
    Rotate { axis: u8, origin: [f32; 3], angle: f32, rescale: bool, scale: [f32; 3] },
    Scale { by: f32, origin: [f32; 3] },
    Light { emission: u8, only_more: bool },
    /// Of the next two cuts, one has to leave something.
    Either,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quad {
    pub positions: [[f32; 3]; 4],
    /// Within the sprite: 0 to 1.
    pub uvs: [[f32; 2]; 4],
    pub facing: Dir,
    /// The light it gives by itself.
    pub light: u8,
    /// Its texture lies on its side.
    rotated: bool,
}

fn same(a: f32, b: f32) -> bool {
    (b - a).abs() < 1.0e-5
}

fn lerp(by: f32, from: f32, to: f32) -> f32 {
    from + by * (to - from)
}

/// The corners of a quad facing `facing` that lie at its edge towards `edge`.
fn at_edge(facing: Dir, edge: Dir) -> (usize, usize) {
    use Dir::*;
    match (facing, edge) {
        (Down, North) => (1, 2),
        (Down, South) => (0, 3),
        (Up, North) => (0, 3),
        (Up, South) => (1, 2),
        (Down | Up, West) => (1, 0),
        (Down | Up, East) => (2, 3),
        (North | South | West | East, Down) => (1, 2),
        (North | South | West | East, Up) => (0, 3),
        (North, West) | (South, East) | (West, South) | (East, North) => (3, 2),
        (North, East) | (South, West) | (West, North) | (East, South) => (0, 1),
        _ => unreachable!("a quad facing {facing:?} has no edge towards {edge:?}"),
    }
}

impl Quad {
    pub fn new(positions: [[f32; 3]; 4], uvs: [[f32; 2]; 4], facing: Dir, light: u8) -> Self {
        let level = |axis: usize, a: usize, b: usize| same(uvs[a][axis], uvs[b][axis]);
        let rotated = (level(1, 0, 1) || level(1, 3, 2)) && (level(0, 1, 2) || level(0, 0, 3));
        Self { positions, uvs, facing, light, rotated }
    }

    /// Takes all steps. `false`: nothing of the quad is left.
    pub fn apply(&mut self, ops: &[Op]) -> bool {
        let mut ops = ops.iter();
        while let Some(op) = ops.next() {
            match *op {
                Op::Cut { edge, one, two } => {
                    if !self.cut(edge, one, two) {
                        return false;
                    }
                }
                Op::Either => {
                    let mut left = false;
                    for op in ops.by_ref().take(2) {
                        if let Op::Cut { edge, one, two } = *op {
                            left |= self.cut(edge, one, two);
                        }
                    }
                    if !left {
                        return false;
                    }
                }
                Op::Offset { to, by } => {
                    let by = if to.positive() { by } else { -by };
                    self.positions.iter_mut().for_each(|p| p[to.axis()] += by);
                }
                Op::Position(to) => {
                    let to = if self.facing.positive() { to } else { 1.0 - to };
                    self.positions.iter_mut().for_each(|p| p[self.facing.axis()] = to);
                }
                Op::Corners(to) => self.corners(to),
                Op::Rotate { axis, origin, angle, rescale, scale } => self.rotate(axis, origin, angle, rescale, scale),
                Op::Scale { by, origin } => {
                    for p in &mut self.positions {
                        for axis in 0..3 {
                            let scale = if axis == self.facing.axis() { 0.0 * by } else { 1.0 * by };
                            p[axis] = (p[axis] - origin[axis]) * scale + origin[axis];
                        }
                    }
                }
                Op::Light { emission, only_more } => {
                    self.light = if only_more { emission.max(self.light) } else { emission };
                }
            }
        }
        true
    }

    fn cut(&mut self, edge: Dir, one: f32, two: f32) -> bool {
        use Dir::*;
        let (vertical, positive) = (self.facing.axis() == 1, edge.positive());
        let forward = edge.axis();
        let parallel = 3 - forward - self.facing.axis();
        let (v1, v2) = at_edge(self.facing, edge);
        let (c1, c2) = at_edge(self.facing, edge.opposite());
        let invert_parallel = match (vertical, edge) {
            (true, North | South) => self.facing == Up,
            (true, _) => false,
            // The side clockwise of it faces south or east.
            (false, Down | Up) => matches!(self.facing, North | East),
            (false, _) => true,
        };
        let swap = vertical
            && match edge {
                North => self.facing == Down,
                South => self.facing == Up,
                East => true,
                _ => false,
            };
        let (one, two) = if swap { (two, one) } else { (one, two) };
        let along = |quad: &Self, v: usize| {
            let at = quad.positions[v][parallel];
            if invert_parallel { 1.0 - at } else { at }
        };
        let (from, to) = if positive { (one, two) } else { (1.0 - one, 1.0 - two) };
        let targets = [lerp(along(self, v1), from, to), lerp(along(self, v2), from, to)];
        for (check, target) in [(c1, targets[0]), (c2, targets[1])] {
            let at = self.positions[check][forward];
            if !same(at, target) && (if positive { at > target } else { at < target }) {
                return false;
            }
        }
        let ends = [v1, v2].map(|v| self.positions[v][forward]);
        let goals: [f32; 2] =
            std::array::from_fn(|i| if positive { ends[i].min(targets[i]) } else { ends[i].max(targets[i]) });
        if same(ends[0], goals[0]) && same(ends[1], goals[1]) {
            return true;
        }
        let v_axis = if vertical { forward == 2 } else { forward == 1 };
        // Which corners say how the texture runs along the cut.
        let sources: [[usize; 4]; 2] = match (vertical, forward) {
            (true, 0) => [[1, 2, 1, 2], [0, 3, 0, 3]],
            (true, _) | (false, 1) => [[1, 0, 0, 1], [2, 3, 3, 2]],
            (false, _) => [[0, 3, 0, 3], [1, 2, 1, 2]],
        };
        for ((source, goal), v) in sources.into_iter().zip(goals).zip([v1, v2]) {
            let (from, to) = (self.positions[source[0]][forward], self.positions[source[1]][forward]);
            self.move_uv(from, to, goal, source[2], source[3], v, v_axis);
        }
        self.positions[v1][forward] = goals[0];
        self.positions[v2][forward] = goals[1];
        true
    }

    /// Gives corner `v` the place on the texture that belongs to `goal`, between `one` and `two`.
    #[expect(clippy::too_many_arguments, reason = "the original's")]
    fn move_uv(&mut self, one: f32, two: f32, goal: f32, uv1: usize, uv2: usize, v: usize, v_axis: bool) {
        let axis = usize::from(self.rotated != v_axis);
        let (least, most) = (one.min(two), one.max(two));
        let (a, b) = (self.uvs[uv1][axis], self.uvs[uv2][axis]);
        let (low, high) = (a.min(b), a.max(b));
        let invert = ((two > one) ^ (b > a)) != v_axis;
        self.uvs[v][axis] = if goal == least {
            if invert { high } else { low }
        } else if goal == most {
            if invert { low } else { high }
        } else {
            let by = (goal - least) / (most - least);
            lerp(if invert { 1.0 - by } else { by }, low, high)
        };
    }

    fn corners(&mut self, to: [f32; 4]) {
        let (facing, axis) = (self.facing, self.facing.axis());
        let vertical = axis == 1;
        // The side counterclockwise of it.
        let left = match facing {
            Dir::North => Dir::West,
            Dir::West => Dir::South,
            Dir::South => Dir::East,
            Dir::East => Dir::North,
            other => other,
        };
        let (x, z) = if vertical { (0, 2) } else { (left.axis(), 1) };
        let invert_x = !vertical && !left.positive();
        let invert_z = !vertical || !left.positive();
        let to = to.map(f64::from);
        let lerp = |by: f64, from: f64, to: f64| from + by * (to - from);
        for p in &mut self.positions {
            let x = f64::from(if invert_x { 1.0 - p[x] } else { p[x] });
            let z = f64::from(if invert_z { 1.0 - p[z] } else { p[z] });
            let target = lerp(z, lerp(x, to[0], to[3]), lerp(x, to[1], to[2])) as f32;
            p[axis] = if facing.positive() { target } else { 1.0 - target };
        }
    }

    fn rotate(&mut self, axis: u8, origin: [f32; 3], angle: f32, rescale: bool, scale: [f32; 3]) {
        let axis = usize::from(axis);
        let (sin, cos) = turn(angle);
        let mut factors = [1.0_f32; 3];
        if rescale {
            let away = if angle.abs() > 45.0 { 90.0 - angle.abs() } else { angle.abs() };
            let longer = 1.0 / (std::f64::consts::PI / (180.0 / f64::from(away))).cos() as f32 - 1.0;
            for (at, factor) in factors.iter_mut().enumerate() {
                let along = if at == axis { 0.0 } else { 1.0 };
                *factor = along * longer * scale[at].abs() + 1.0;
            }
        }
        for p in &mut self.positions {
            let mut at: [f32; 3] = std::array::from_fn(|i| p[i] - origin[i]);
            if rescale {
                at = std::array::from_fn(|i| at[i] * factors[i]);
            }
            let [x, y, z] = at;
            let turned = match axis {
                0 => [x, cos * y + -sin * z, sin * y + cos * z],
                1 => [cos * x + sin * z, y, -sin * x + cos * z],
                _ => [cos * x + -sin * y, sin * x + cos * y, z],
            };
            *p = std::array::from_fn(|i| turned[i] + origin[i]);
        }
    }
}

/// Sine and cosine as JOML takes them: the cosine from the sine.
fn turn(degrees: f32) -> (f32, f32) {
    use std::f32::consts::{FRAC_PI_2, PI, TAU};
    let radians = (f64::from(degrees) * 0.017_453_292_519_943_295) as f32;
    let angle = (if radians < 0.0 { TAU + radians % TAU } else { radians }) % TAU;
    let sin = f64::from(angle).sin() as f32;
    let cos = f64::from(1.0 - sin * sin).sqrt() as f32;
    let a = angle + FRAC_PI_2;
    let mut b = a - ((a / TAU) as i32) as f32 * TAU;
    if b < 0.0 {
        b += TAU;
    }
    (sin, if b >= PI { -cos } else { cos })
}

#[cfg(test)]
#[path = "cut_tests.rs"]
mod tests;
