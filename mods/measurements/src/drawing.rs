//! `MeasurementBox.render`: twelve lines around the box, and its three sizes on the edges nearest to the eye.
use crate::colours::multiply;
use crate::settings::Settings;
use crate::tape::Measured;

type Point = [f64; 3];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Line {
    pub from: Point,
    pub to: Point,
    pub colour: u32,
    pub width: f32,
}

impl Line {
    /// `LayeringTransform.VIEW_OFFSET_Z_LAYERING`: Java draws these lines a hair nearer to the eye than they are, just like the
    /// black outline of the block under the crosshair, and after it, so the box covers that outline. Horizon does it for the
    /// outline only. The last bit is for the graphics card's rounding: on the same edge ours has to win.
    pub fn pulled(self, camera: Point) -> Self {
        const NEARER: f64 = 1.0 / 4096.0 + 1.0e-6;
        let pull = |at: Point| std::array::from_fn(|axis| at[axis] + (camera[axis] - at[axis]) * NEARER);
        Self { from: pull(self.from), to: pull(self.to), ..self }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Number {
    pub text: String,
    pub colour: u32,
    /// The middle of its top edge.
    pub top: Point,
    /// How big one dot of a letter is, in blocks.
    pub dot: f32,
}

/// `MeasurementBox.setBoundingBox`.
fn bounds(measured: &Measured) -> (Point, Point) {
    let of = |pick: fn(i32, i32) -> i32| std::array::from_fn(|axis| f64::from(pick(measured.start[axis], measured.end[axis])));
    let (low, high): (Point, Point) = (of(i32::min), of(i32::max));
    (low, high.map(|value| value + 1.0))
}

/// The lines of `CuboidGizmo`, in its order. The first three meet in the lowest corner and get a tint: red for x, green for y,
/// blue for z.
pub fn lines(measured: &Measured, camera: Point, settings: &Settings) -> impl Iterator<Item = Line> {
    const CORNERS: [([usize; 3], [usize; 3]); 12] = [
        ([0, 0, 0], [1, 0, 0]),
        ([0, 0, 0], [0, 1, 0]),
        ([0, 0, 0], [0, 0, 1]),
        ([1, 0, 0], [1, 1, 0]),
        ([1, 1, 0], [0, 1, 0]),
        ([0, 1, 0], [0, 1, 1]),
        ([0, 1, 1], [0, 0, 1]),
        ([0, 0, 1], [1, 0, 1]),
        ([1, 0, 1], [1, 0, 0]),
        ([0, 1, 1], [1, 1, 1]),
        ([1, 0, 1], [1, 1, 1]),
        ([1, 1, 0], [1, 1, 1]),
    ];
    const TINTS: [u32; 3] = [0xFFFF_7777, 0xFF77_FF77, 0xFF77_77FF];
    let (low, high) = bounds(measured);
    let middle: Point = std::array::from_fn(|axis| low[axis] + 0.5 * (high[axis] - low[axis]));
    let away = (0..3).map(|axis| (camera[axis] - middle[axis]).powi(2)).sum::<f64>().sqrt();
    let width = if away > 48.0 { settings.line_width_far as f32 } else { settings.line_width as f32 };
    let colour = measured.lines;
    CORNERS.iter().enumerate().map(move |(place, (from, to))| {
        let at = |corner: &[usize; 3]| std::array::from_fn(|axis| [low[axis], high[axis]][corner[axis]]);
        let colour = TINTS.get(place).map_or(colour, |tint| multiply(colour, *tint));
        Line { from: at(from), to: at(to), colour, width }
    })
}

/// `MeasurementBox.drawLength`.
pub fn numbers(measured: &Measured, camera: Point, settings: &Settings) -> [Number; 3] {
    /// For each size, which of the two ends the other two directions have on its four edges, in the original's order: of two
    /// edges that are just as near, the first one counts.
    const EDGES: [[[usize; 3]; 4]; 3] = [
        [[0, 0, 0], [0, 0, 1], [0, 1, 0], [0, 1, 1]],
        [[0, 0, 0], [0, 0, 1], [1, 0, 0], [1, 0, 1]],
        [[0, 0, 0], [0, 1, 0], [1, 0, 0], [1, 1, 0]],
    ];
    let (low, high) = bounds(measured);
    let by = f64::from(0.08_f32);
    let ends = [low.map(|value| value - by), high.map(|value| value + by)];
    let size = settings.text_size as f32;
    std::array::from_fn(|axis| {
        let far = |edge: &[usize; 3]| {
            (0..3)
                .map(|side| {
                    let (from, to) = (ends[edge[side]][side], ends[if side == axis { 1 } else { edge[side] }][side]);
                    (from - camera[side]).max(camera[side] - to).max(0.0).powi(2)
                })
                .sum::<f64>()
        };
        let mut nearest = &EDGES[axis][0];
        for edge in &EDGES[axis][1..] {
            if far(edge) < far(nearest) {
                nearest = edge;
            }
        }
        let mut top: Point = std::array::from_fn(|side| ends[nearest[side]][side]);
        top[axis] = along(ends[0][axis], ends[1][axis], camera[axis]);
        top[1] += f64::from(size) * 5.0;
        Number { text: ((high[axis] - low[axis]) as i32).to_string(), colour: measured.numbers[axis], top, dot: size }
    })
}

/// `calculateNearestPoint` on an edge, which always runs straight along one direction and is longer than a block here.
fn along(from: f64, to: f64, camera: f64) -> f64 {
    let whole = to - from;
    let margin = 0.5 / whole;
    from + whole * ((camera - from) * whole / (whole * whole)).clamp(margin, 1.0 - margin)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn measured(start: [i32; 3], end: [i32; 3]) -> Measured {
        Measured { start, end, dimension: String::new(), finished: true, lines: 0xF2FE_D83D, numbers: [1, 2, 3] }
    }

    #[test]
    fn a_box_holds_both_blocks() {
        let settings = Settings { line_width: 3.0, line_width_far: 9, ..Settings::default() };
        let found: Vec<Line> = lines(&measured([5, 1, -2], [3, 1, 0]), [0.0; 3], &settings).collect();
        assert_eq!(found.len(), 12);
        assert_eq!((found[0].from, found[0].to), ([3.0, 1.0, -2.0], [6.0, 1.0, -2.0]));
        assert_eq!(found[2].to, [3.0, 1.0, 1.0]);
        assert_eq!(found[..4].iter().map(|line| line.colour).collect::<Vec<_>>(), [0xF2FE_641C, 0xF276_D81C, 0xF276_643D, 0xF2FE_D83D]);
        assert!(found.iter().all(|line| line.width == 3.0));
        // Every line runs along one direction, and no two are the same.
        for (place, line) in found.iter().enumerate() {
            assert_eq!((0..3).filter(|&axis| line.from[axis] != line.to[axis]).count(), 1);
            assert!(found[..place].iter().all(|other| (other.from, other.to) != (line.from, line.to) && (other.to, other.from) != (line.from, line.to)));
        }
    }

    #[test]
    fn lines_come_a_hair_nearer_to_the_eye() {
        let line = Line { from: [4096.0, 0.0, 0.0], to: [0.0, 0.0, 4096.0], colour: 1, width: 2.0 };
        let near = line.pulled([0.0; 3]);
        assert!((near.from[0] - 4095.0).abs() < 0.01 && (near.to[2] - 4095.0).abs() < 0.01);
        assert_eq!((near.from[1], near.to[0], near.colour, near.width), (0.0, 0.0, 1, 2.0));
        // Seen from the line itself nothing moves.
        assert_eq!(line.pulled(line.from).from, line.from);
    }

    #[test]
    fn lines_get_their_other_width_beyond_48_blocks() {
        let settings = Settings { line_width: 3.0, line_width_far: 9, ..Settings::default() };
        let width = |x: f64| lines(&measured([0; 3], [0; 3]), [x, 0.5, 0.5], &settings).next().unwrap().width;
        assert_eq!((width(48.5), width(48.6)), (3.0, 9.0));
    }

    #[test]
    fn numbers_stand_on_the_nearest_edges() {
        let by = f64::from(0.08_f32);
        let lift = f64::from(0.02_f32) * 5.0;
        let [x, y, z] = numbers(&measured([0, 0, 0], [9, 4, 2]), [4.0, 2.0, 20.0], &Settings::default());
        assert_eq!([&x, &y, &z].map(|n| n.text.as_str()), ["10", "5", "3"]);
        assert_eq!([&x, &y, &z].map(|n| n.colour), [1, 2, 3]);
        assert_eq!(x.top, [4.0, -by + lift, 3.0 + by]);
        assert_eq!((y.top[0], y.top[2]), (-by, 3.0 + by));
        assert!((y.top[1] - (2.0 + lift)).abs() < 1e-9);
        // Half a block from the end at most.
        assert!((z.top[2] - (3.0 + by - 0.5)).abs() < 1e-9);
    }

    #[test]
    fn of_edges_just_as_near_the_first_counts() {
        let by = f64::from(0.08_f32);
        let [x, y, z] = numbers(&measured([0; 3], [0; 3]), [0.5; 3], &Settings::default());
        let lift = f64::from(0.02_f32) * 5.0;
        assert_eq!((x.top[1], x.top[2]), (-by + lift, -by));
        assert_eq!((y.top[0], y.top[2]), (-by, -by));
        assert_eq!((z.top[0], z.top[1]), (-by, -by + lift));
    }
}
