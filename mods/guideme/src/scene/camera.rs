//! How a 3D scene is seen, `CameraSettings`: from far away without perspective, turned, bigger or smaller, and moved.
use crate::layout::rect::{Rect, Size};

pub type Point = [f32; 3];

/// Degrees for each part, dots for the offsets.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    pub zoom: f32,
    pub pitch: f32,
    pub yaw: f32,
    pub roll: f32,
    pub offset: [f32; 2],
    /// What the scene is turned around.
    pub center: Point,
    /// How big the scene is on the page.
    pub viewport: Size,
}

/// `PerspectivePreset`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Preset {
    NorthEast,
    NorthWest,
    Up,
}

impl Default for Camera {
    fn default() -> Camera {
        let mut camera = Camera {
            zoom: 1.0,
            pitch: 0.0,
            yaw: 0.0,
            roll: 0.0,
            offset: [0.0; 2],
            center: [0.0; 3],
            viewport: Size::default(),
        };
        camera.look_from(Preset::NorthEast);
        camera
    }
}

/// `getViewMatrix`: turns a place in the scene into a place on the page, in dots from the middle and upwards.
#[derive(Clone, Copy, Debug)]
pub struct Matrix {
    rows: [Point; 3],
    offset: Point,
}

impl Matrix {
    pub fn apply(&self, [x, y, z]: Point) -> Point {
        let part = |row: usize| {
            let [a, b, c] = self.rows[row];
            a * x + b * y + c * z + self.offset[row]
        };
        [part(0), part(1), part(2)]
    }

    /// Back to the scene.
    fn undo(&self, place: Point, scale: f32) -> Point {
        let from: [f32; 3] =
            std::array::from_fn(|index| (place[index] - self.offset[index]) / (scale * scale));
        std::array::from_fn(|column| (0..3).map(|row| self.rows[row][column] * from[row]).sum())
    }
}

/// A line of sight.
#[derive(Clone, Copy, Debug)]
pub struct Ray {
    pub from: Point,
    pub way: Point,
}

impl Camera {
    pub fn look_from(&mut self, preset: Preset) {
        (self.yaw, self.pitch, self.roll) = match preset {
            Preset::NorthEast => (225.0, 30.0, 0.0),
            Preset::NorthWest => (135.0, 30.0, 0.0),
            Preset::Up => (120.0, 0.0, 45.0),
        };
    }

    /// `save` and `restore`: the middle and the size on the page aren't in it.
    pub fn restore(&mut self, saved: &Camera) {
        *self = Camera {
            center: self.center,
            viewport: self.viewport,
            ..*saved
        };
    }

    /// Dots for a block.
    pub fn scale(&self) -> f32 {
        0.625 * 16.0 * self.zoom
    }

    pub fn matrix(&self) -> Matrix {
        let turn = |degrees: f32| {
            let (sin, cos) = f64::from(std::f32::consts::PI / 180.0 * degrees).sin_cos();
            (sin as f32, cos as f32)
        };
        let ((sin_x, cos_x), (sin_y, cos_y), (sin_z, cos_z)) =
            (turn(self.pitch), turn(self.yaw), turn(self.roll));
        // First around y, then x, then z.
        let rows = [
            [
                cos_z * cos_y - sin_z * sin_x * sin_y,
                -sin_z * cos_x,
                cos_z * sin_y + sin_z * sin_x * cos_y,
            ],
            [
                sin_z * cos_y + cos_z * sin_x * sin_y,
                cos_z * cos_x,
                sin_z * sin_y - cos_z * sin_x * cos_y,
            ],
            [-cos_x * sin_y, sin_x, cos_x * cos_y],
        ];
        let scale = self.scale();
        let rows = rows.map(|row| row.map(|part| part * scale));
        let moved = Matrix {
            rows,
            offset: [0.0; 3],
        }
        .apply(self.center);
        let offset = [
            self.offset[0] + self.center[0] * scale - moved[0],
            self.offset[1] + self.center[1] * scale - moved[1],
            self.center[2] * scale - moved[2],
        ];
        Matrix { rows, offset }
    }

    /// The place in the scene that is seen this far from the middle, in dots to the right and up.
    pub fn seen_at(&self, across: f32, up: f32) -> Point {
        self.matrix().undo([across, up, 0.0], self.scale())
    }

    /// `worldToScreen` and `screenToDocument`.
    pub fn to_page(&self, place: Point, viewport: Rect) -> [f32; 2] {
        let [x, y, _] = self.matrix().apply(place);
        let part = |at: f32, size: i32| at * (2.0 / (size as f32 / 2.0 - -(size as f32 / 2.0)));
        let (x, y) = (part(x, self.viewport.w), part(y, self.viewport.h));
        [
            viewport.x as f32 + (x + 1.0) / 2.0 * viewport.w as f32,
            viewport.y as f32 + (-y + 1.0) / 2.0 * viewport.h as f32,
        ]
    }

    /// `documentToScreen` and `buildPickRay`. It is as long as half of what the camera can see.
    pub fn ray(&self, [x, y]: [f32; 2], viewport: Rect) -> Ray {
        let across = (x - viewport.x as f32) / viewport.w as f32 * 2.0 - 1.0;
        let up = -((y - viewport.y as f32) / viewport.h as f32 * 2.0 - 1.0);
        let (x, y) = (
            across * (self.viewport.w as f32 / 2.0),
            up * (self.viewport.h as f32 / 2.0),
        );
        let matrix = self.matrix();
        let from = matrix.undo([x, y, 1000.0], self.scale());
        let to = matrix.undo([x, y, -1000.0], self.scale());
        Ray {
            from,
            way: std::array::from_fn(|index| to[index] - from[index]),
        }
    }
}

impl Ray {
    pub fn at(&self, far: f32) -> Point {
        std::array::from_fn(|index| self.way[index] * far + self.from[index])
    }

    /// JOML's `intersectRayAab`: where the line goes in and out of a box.
    pub fn through(&self, min: Point, max: Point) -> Option<[f32; 2]> {
        let part = |axis: usize| {
            let turned = 1.0 / self.way[axis];
            let (low, high) = (
                (min[axis] - self.from[axis]) * turned,
                (max[axis] - self.from[axis]) * turned,
            );
            if turned >= 0.0 {
                (low, high)
            } else {
                (high, low)
            }
        };
        let ((x_in, x_out), (y_in, y_out), (z_in, z_out)) = (part(0), part(1), part(2));
        if x_in > y_out || y_in > x_out || x_in > z_out || z_in > x_out {
            return None;
        }
        let mut near = if y_in > x_in || x_in.is_nan() {
            y_in
        } else {
            x_in
        };
        let mut far = if y_out < x_out || x_out.is_nan() {
            y_out
        } else {
            x_out
        };
        near = if z_in > near { z_in } else { near };
        far = if z_out < far { z_out } else { far };
        (near < far && far >= 0.0).then_some([near, far])
    }

    /// JOML's `findClosestPointsLineSegments`: how far (squared) this line stays from another one, and where on this one.
    pub fn nearest(&self, from: Point, to: Point) -> (f32, Point) {
        const NOTHING: f32 = 1e-5;
        let dot = |a: Point, b: Point| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        let less = |a: Point, b: Point| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
        let line = less(to, from);
        // The library gets the end of the ray and works its way out again.
        let way = less(self.at(1.0), self.from);
        let apart = less(from, self.from);
        let (a, e, f) = (dot(line, line), dot(way, way), dot(way, apart));
        if a <= NOTHING && e <= NOTHING {
            return (dot(from, self.from), self.from);
        }
        let part = |value: f32| value.clamp(0.0, 1.0);
        let (s, t);
        if a <= NOTHING {
            (s, t) = (0.0, part(f / e));
        } else {
            let c = dot(line, apart);
            if e <= NOTHING {
                (s, t) = (part(-c * (1.0 / a)), 0.0);
            } else {
                let b = dot(line, way);
                let below = a * e - b * b;
                let first = if below != 0.0 {
                    part((b * f - c * e) / below)
                } else {
                    0.0
                };
                let on_ray = (b * first + f) / e;
                (s, t) = if on_ray < 0.0 {
                    (part(-c * (1.0 / a)), 0.0)
                } else if on_ray > 1.0 {
                    (part((b - c) * (1.0 / a)), 1.0)
                } else {
                    (first, on_ray)
                };
            }
        }
        let there: Point = std::array::from_fn(|index| from[index] + line[index] * s);
        let here: Point = std::array::from_fn(|index| self.from[index] + way[index] * t);
        let between = less(there, here);
        (dot(between, between), here)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: &[f32], b: &[f32]) {
        assert!(
            a.iter().zip(b).all(|(a, b)| (a - b).abs() < 0.01),
            "{a:?} is not {b:?}"
        );
    }

    #[test]
    fn a_ray_goes_through_the_place_it_was_made_for() {
        for preset in [Preset::NorthEast, Preset::NorthWest, Preset::Up] {
            let mut camera = Camera {
                center: [1.5, 2.0, 0.5],
                zoom: 2.0,
                offset: [3.0, -7.0],
                ..Camera::default()
            };
            camera.look_from(preset);
            camera.viewport = Size { w: 200, h: 100 };
            let viewport = Rect::new(20, 30, 200, 100);
            let place = [2.0, 3.0, -1.0];
            let on_page = camera.to_page(place, viewport);
            let ray = camera.ray(on_page, viewport);
            let (apart, _) = ray.nearest(place, [2.0, 3.01, -1.0]);
            assert!(apart < 0.001, "{preset:?}: {apart}");
            let around = |by: f32| place.map(|part| part + by);
            assert!(
                ray.through(around(-0.01), around(0.01)).is_some(),
                "{preset:?}"
            );
            assert!(
                ray.through(around(1.0), around(1.1)).is_none(),
                "{preset:?}"
            );
        }
    }

    #[test]
    fn a_block_seen_from_its_corner() {
        let camera = Camera::default();
        // From the north east, 30 degrees up: the block's upper corner is straight above the lower one.
        let matrix = camera.matrix();
        let (low, high) = (matrix.apply([0.0, 0.0, 0.0]), matrix.apply([0.0, 1.0, 0.0]));
        near(&[high[0] - low[0], high[1] - low[1]], &[0.0, 8.66]);
    }
}
