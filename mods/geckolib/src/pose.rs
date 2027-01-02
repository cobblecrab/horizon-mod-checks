//! Moves the bones: `AnimationProcessor.createBoneSnapshots` and the matrices of `RenderUtil`.
use crate::controller::ControllerState;
use crate::easing::EasingType;
use crate::math::{DEG_TO_RAD, RAD_TO_DEG, java_min, wrap_degrees};
use crate::model::{Cube, Model, Quad};
use crate::point::{AnimationPoint, Transform};

/// How far a bone is from where the model has it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Snapshot {
    pub scale: [f32; 3],
    /// In pixels.
    pub translate: [f32; 3],
    /// In radians.
    pub rotate: [f32; 3],
    pub hidden: bool,
    pub children_hidden: bool,
}

impl Default for Snapshot {
    fn default() -> Self {
        Self { scale: [1.0; 3], translate: [0.0; 3], rotate: [0.0; 3], hidden: false, children_hidden: false }
    }
}

impl Snapshot {
    fn values(&mut self, transform: Transform) -> &mut [f32; 3] {
        match transform {
            Transform::Scale => &mut self.scale,
            Transform::Rotation => &mut self.rotate,
            Transform::Translation => &mut self.translate,
        }
    }
}

/// Every bone of a model as it stands in this frame.
pub struct Pose<'a> {
    pub model: &'a Model,
    pub bones: Vec<Snapshot>,
}

impl<'a> Pose<'a> {
    pub fn new(model: &'a Model) -> Self {
        Self { model, bones: vec![Snapshot::default(); model.bones.len()] }
    }
    pub fn bone(&mut self, name: &str) -> Option<&mut Snapshot> {
        self.model.bone(name).map(|i| &mut self.bones[i])
    }

    /// Moves the bones as this controller wants. The next one goes over it, unless it's additive.
    pub fn apply(&mut self, state: &ControllerState) {
        let (point, prev) = (&state.animation_point, state.prev_point.as_ref());
        let bones = &point.animation.bones;
        for (i, bone) in bones.iter().enumerate() {
            self.move_bone(&bone.bone, i, state, point, prev);
        }
        // Bones that only the animation before this one moved go back to their place.
        let Some(prev) = prev.filter(|_| state.transition_time >= 0.0) else { return };
        let back = ControllerState { animation_point: prev.clone(), prev_point: None, ..state.clone() };
        for (i, bone) in prev.animation.bones.iter().enumerate() {
            let taken = bones.iter().any(|b| b.bone == bone.bone) && self.model.bone(&bone.bone).is_some();
            if !taken {
                self.move_bone(&bone.bone, i, &back, prev, None);
            }
        }
    }

    fn move_bone(&mut self, name: &str, index: usize, state: &ControllerState, point: &AnimationPoint, prev: Option<&AnimationPoint>) {
        let Some(at) = self.model.bone(name) else { return };
        for transform in [Transform::Scale, Transform::Rotation, Transform::Translation] {
            let mut new = [0.0; 3];
            for (axis, value) in new.iter_mut().enumerate() {
                *value = find_value(name, state, point, prev, index, transform, axis, state.easing_override.as_ref());
            }
            let values = self.bones[at].values(transform);
            for (value, new) in values.iter_mut().zip(new) {
                *value = match transform {
                    _ if !state.additive => new,
                    Transform::Scale => new * *value,
                    _ => new + *value,
                };
            }
        }
    }

    /// The place of a bone in the model, moved as it is: what its cubes are drawn with.
    pub fn matrix(&self, bone: usize) -> Matrix {
        let mut matrix = match self.model.bones[bone].parent {
            Some(parent) => self.matrix(parent),
            None => Matrix::IDENTITY,
        };
        self.enter(bone, &mut matrix);
        matrix
    }
    /// The same, at the bone's own turning point: where a mod hangs something on it.
    pub fn pivot_matrix(&self, bone: usize) -> Matrix {
        let mut matrix = self.matrix(bone);
        matrix.translate(self.model.bones[bone].pivot.map(|p| p / 16.0));
        matrix
    }
    /// The place and turn of a locator.
    pub fn locator_matrix(&self, name: &str) -> Option<Matrix> {
        let locator = self.model.locator(name)?;
        let mut matrix = self.matrix(locator.bone);
        matrix.translate(locator.offset.map(|o| o / 16.0));
        matrix.rotate_zyx(locator.rotation);
        Some(matrix)
    }

    fn enter(&self, at: usize, matrix: &mut Matrix) {
        let (bone, moved) = (&self.model.bones[at], &self.bones[at]);
        let [x, y, z] = moved.translate;
        matrix.translate([-x / 16.0, y / 16.0, z / 16.0]);
        matrix.translate(bone.pivot.map(|p| p / 16.0));
        matrix.rotate_zyx(std::array::from_fn(|i| bone.rotation[i] + moved.rotate[i]));
        matrix.scale(moved.scale);
        matrix.translate(bone.pivot.map(|p| -p / 16.0));
    }

    /// Every face that shows, with its corners and its direction in place, in the order the original draws them.
    pub fn quads(&self, start: Matrix, each: impl FnMut(usize, [[f32; 3]; 4], [f32; 3], &Quad)) {
        self.quads_of(&self.model.roots, start, each);
    }
    /// The same, but only of these bones and what's on them.
    pub fn quads_of(&self, bones: &[usize], start: Matrix, mut each: impl FnMut(usize, [[f32; 3]; 4], [f32; 3], &Quad)) {
        for root in bones {
            self.draw(*root, start, &mut each);
        }
    }
    /// The faces of one bone, without those of the bones on it, where `matrix` is the place of the bone.
    pub fn own_quads(&self, at: usize, matrix: Matrix, each: &mut impl FnMut(usize, [[f32; 3]; 4], [f32; 3], &Quad)) {
        for cube in &self.model.bones[at].cubes {
            let matrix = cube_matrix(cube, matrix);
            for quad in &cube.quads {
                let normal = upright(cube, matrix.normal(quad.normal));
                each(at, quad.corners.map(|c| matrix.point(c.pos)), normal, quad);
            }
        }
    }
    fn draw(&self, at: usize, mut matrix: Matrix, each: &mut impl FnMut(usize, [[f32; 3]; 4], [f32; 3], &Quad)) {
        self.enter(at, &mut matrix);
        if !self.bones[at].hidden {
            self.own_quads(at, matrix, each);
        }
        if !self.bones[at].children_hidden {
            for child in &self.model.bones[at].children {
                self.draw(*child, matrix, each);
            }
        }
    }
}

fn cube_matrix(cube: &Cube, mut matrix: Matrix) -> Matrix {
    let pivot = cube.pivot.map(|p| (p / 16.0) as f32);
    matrix.translate(pivot);
    matrix.rotate_zyx(cube.rotation.map(|r| r as f32));
    matrix.translate(pivot.map(|p| -p));
    matrix
}

/// `RenderUtil.fixInvertedFlatCube`: both faces of a flat cube are lit from the same side.
fn upright(cube: &Cube, mut normal: [f32; 3]) -> [f32; 3] {
    for (value, size) in normal.iter_mut().zip(cube.size) {
        if *value < 0.0 && size == 0.0 {
            *value = -*value;
        }
    }
    normal
}

/// `AnimationProcessor.findAnimationPointValue`.
#[allow(clippy::too_many_arguments)]
fn find_value(
    name: &str,
    state: &ControllerState,
    point: &AnimationPoint,
    prev: Option<&AnimationPoint>,
    bone: usize,
    transform: Transform,
    axis: usize,
    easing: Option<&EasingType>,
) -> f32 {
    let nothing = transform.default_value();
    if state.transition_time < 0.0 {
        let (Some(from), Some(to)) = (point.keyframe(bone, transform, axis, 0), point.keyframe(bone, transform, axis, 1)) else {
            return nothing;
        };
        let start = from.to.get(Some(state));
        let end = to.to.get(Some(state));
        let delta = if to.length == 0.0 { 0.0 } else { (point.anim_time - from.time) / to.length };
        return easing.unwrap_or(&to.easing).apply(&to.args, delta, start, end, state) as f32;
    }
    // Everything below is going over from one animation to another.
    let without = |point: &AnimationPoint, ticks| ControllerState {
        animation_point: point.clone(),
        prev_point: None,
        transition_time: -1.0,
        transition_ticks: ticks,
        ..state.clone()
    };
    let length = f64::from(state.transition_ticks) / 20.0;
    let Some(prev) = prev else {
        // The original goes from the animation to the bone's own place, also when it has only just begun.
        let from = find_value(name, &without(&state.animation_point, 0), point, None, bone, transform, axis, easing);
        let delta = java_min(1.0, state.transition_time / length);
        let from = shortest(f64::from(from), transform);
        return easing.unwrap_or(&EasingType::LINEAR).apply(&[], delta, from, f64::from(nothing), state) as f32;
    };
    let Some(to) = point.keyframe(bone, transform, axis, 0) else { return nothing };
    let from = match prev.bone(name) {
        None => f64::from(nothing),
        Some(bone) => {
            let state = without(prev, state.transition_ticks);
            let value = find_value(name, &state, prev, None, bone, transform, axis, prev.easing_override.as_ref());
            shortest(f64::from(value), transform)
        }
    };
    let end = to.from.get(Some(state));
    let delta = if state.transition_ticks == 0 { 1.0 } else { java_min(1.0, state.transition_time / length) };
    easing.unwrap_or(&to.easing).apply(&to.args, delta, from, end, state) as f32
}

/// The same turn, less than half a round away.
fn shortest(value: f64, transform: Transform) -> f64 {
    if transform != Transform::Rotation {
        return value;
    }
    wrap_degrees(value * f64::from(RAD_TO_DEG)) * f64::from(DEG_TO_RAD)
}

/// A place, turn and size, and how directions turn with it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Matrix {
    /// Three columns, and where it is.
    pub place: [[f32; 3]; 4],
    /// Three columns. Kept apart as Java's `PoseStack` keeps it: something stretched in one direction gets directions that aren't of
    /// length 1 any more, and the original draws with those as they are, which makes it lighter or darker.
    pub turn: [[f32; 3]; 3],
}

fn along<const N: usize>(columns: &[[f32; 3]; N], v: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|i| columns[0][i] * v[0] + columns[1][i] * v[1] + columns[2][i] * v[2])
}

impl Matrix {
    const AXES: [[f32; 3]; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    pub const IDENTITY: Self =
        Self { place: [Self::AXES[0], Self::AXES[1], Self::AXES[2], [0.0; 3]], turn: Self::AXES };

    pub fn point(&self, at: [f32; 3]) -> [f32; 3] {
        let v = along(&self.place, at);
        std::array::from_fn(|i| v[i] + self.place[3][i])
    }
    /// The direction of a face.
    pub fn normal(&self, direction: [f32; 3]) -> [f32; 3] {
        along(&self.turn, direction)
    }
    pub fn translate(&mut self, by: [f32; 3]) {
        self.place[3] = self.point(by);
    }
    pub fn scale(&mut self, by: [f32; 3]) {
        if by == [1.0; 3] {
            return;
        }
        let even = by[0].abs() == by[1].abs() && by[1].abs() == by[2].abs();
        for (i, by) in by.into_iter().enumerate() {
            self.place[i].iter_mut().for_each(|v| *v *= by);
            let turn = match () {
                () if !even => 1.0 / by,
                () if by < 0.0 => -1.0,
                () => 1.0,
            };
            self.turn[i].iter_mut().for_each(|v| *v *= turn);
        }
    }
    /// Turned around an axis of length 1, in radians.
    pub fn around([x, y, z]: [f32; 3], angle: f32) -> Self {
        let (sin, cos) = angle.sin_cos();
        let (rest, sides) = (1.0 - cos, [z * sin, x * sin, y * sin]);
        let turn = [
            [x * x * rest + cos, x * y * rest + sides[0], x * z * rest - sides[2]],
            [x * y * rest - sides[0], y * y * rest + cos, y * z * rest + sides[1]],
            [x * z * rest + sides[2], y * z * rest - sides[1], z * z * rest + cos],
        ];
        Self { place: [turn[0], turn[1], turn[2], [0.0; 3]], turn }
    }
    /// Turns around z, then y, then x, in radians.
    pub fn rotate_zyx(&mut self, [x, y, z]: [f32; 3]) {
        self.rotate(0, 1, z);
        self.rotate(2, 0, y);
        self.rotate(1, 2, x);
    }
    fn rotate(&mut self, a: usize, b: usize, angle: f32) {
        if angle == 0.0 {
            return;
        }
        let (sin, cos) = angle.sin_cos();
        let turn = |columns: &mut [[f32; 3]]| {
            let (p, q) = (columns[a], columns[b]);
            columns[a] = std::array::from_fn(|i| p[i] * cos + q[i] * sin);
            columns[b] = std::array::from_fn(|i| q[i] * cos - p[i] * sin);
        };
        turn(&mut self.place);
        turn(&mut self.turn);
    }
    /// This, and then `other` inside it.
    pub fn then(&self, other: &Self) -> Self {
        let mut place = other.place.map(|column| along(&self.place, column));
        place[3] = self.point(other.place[3]);
        Self { place, turn: other.turn.map(|column| along(&self.turn, column)) }
    }
}
