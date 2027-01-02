//! The lines around the block that the player looks at: along the edges of its real shape and not around its boxes, and where the
//! hammer hits a collapsible block. The original's `BlockOutlineRenderer`, `ModelBasedOutlineRenderer` and
//! `CollapsibleBlockIndicatorRenderer`.
use crate::bent;
use crate::cut::Dir;
use crate::draw::{self, light, store};
use crate::entity::{Placed, block_of};
use crate::frame::Special;
use crate::settings::{self, Set};
use crate::tables::{Block, State, tables};
use crate::tools;

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::sync::Arc;

use mod_api::{BlockHighlightEvent, BlockState, ClientHost, CrosshairTarget, Flow, Hand, RenderLevelStage, WorldDepth, WorldDrawContext, WorldLine};

type Point = [f32; 3];
type Ends = [Point; 2];

/// `0x66` black, what the game itself takes.
const COLOR: u32 = 0x6600_0000;
const RED: u32 = 0x99FF_0000;
/// The two of the game's High Contrast Block Outline.
const BLACK: u32 = 0xFF00_0000;
const DIAMOND: u32 = 0xFF57_FFE1;
const HAMMER: &str = "framedblocks:framed_hammer";

struct Lines {
    pos: [i32; 3],
    /// Around the block.
    around: Vec<Ends>,
    /// They are the ones of the game itself, which [`plain`] asks for.
    plain: Option<BlockState>,
    /// The block is see-through, or something in it: its lines are drawn after water, glass and the block itself.
    late: bool,
    /// Where the hammer hits.
    hit: Vec<Ends>,
}

/// The lines of a state, with the game they were made for.
type Made = (u32, HashMap<(u16, State), Arc<[Ends]>>);

thread_local! {
    /// Of the last block: its state, what is in it, and whether it is see-through.
    static LAST: RefCell<Option<(State, Arc<store::Look>, bool)>> = const { RefCell::new(None) };
    static LINES: RefCell<Option<Lines>> = const { RefCell::new(None) };
    static MADE: RefCell<Made> = RefCell::default();
    static CONTRAST: Cell<bool> = const { Cell::new(false) };
}

/// The player's High Contrast Block Outline, which mods aren't told: from `src/game/ghost.rs`.
pub fn high_contrast(on: bool) {
    CONTRAST.set(on);
}

pub fn begin() {
    LINES.set(None);
}

/// The game is about to draw the lines around a block.
pub fn highlight(host: &dyn ClientHost, event: &BlockHighlightEvent) -> Flow {
    let Some((block, own)) = block_of(host, event.state) else { return Flow::Continue };
    let around = if settings::on(Set::FancyOutlines) { around(block, own, event.pos) } else { None };
    let hit = if block.id == "framedblocks:framed_collapsible_block" { hit(host, event.pos) } else { None };
    let late = store::get(event.pos).is_some_and(|look| see_through(block, own, &look));
    // The game takes the block for one that isn't see-through, and draws the lines too early for one that is.
    let plain = (around.is_none() && late).then_some(event.state);
    let flow = if around.is_some() || late { Flow::Cancel } else { Flow::Continue };
    LINES.set(Some(Lines { pos: event.pos, around: around.unwrap_or_default(), plain, late, hit: hit.unwrap_or_default() }));
    flow
}

/// Whether a quad of it is.
fn see_through(block: &Block, own: State, look: &Arc<store::Look>) -> bool {
    LAST.with_borrow_mut(|last| {
        if let Some((state, known, answer)) = last
            && *state == own
            && Arc::ptr_eq(known, look)
        {
            return *answer;
        }
        let answer = tables().number(block.id).and_then(|number| draw::item::see_through(number, own, look)).unwrap_or(false);
        *last = Some((own, look.clone(), answer));
        answer
    })
}

/// The block whose own lines are asked for: `src/game/ghost.rs` gives them to [`plain_lines`].
pub fn plain() -> Option<([i32; 3], BlockState)> {
    LINES.with_borrow(|lines| lines.as_ref().and_then(|lines| Some((lines.pos, lines.plain?))))
}

pub fn plain_lines(edges: &[[f64; 6]]) {
    LINES.with_borrow_mut(|lines| {
        if let Some(lines) = lines {
            lines.around = edges.iter().map(|edge| [0, 3].map(|end| std::array::from_fn(|axis| edge[end + axis] as f32))).collect();
        }
    });
}

pub fn draw(host: &dyn ClientHost, stage: RenderLevelStage, draw: &mut dyn WorldDrawContext) {
    let after = match stage {
        RenderLevelStage::AfterOpaqueBlocks => false,
        RenderLevelStage::AfterTranslucentBlocks => true,
        _ => return,
    };
    let mut lines = Vec::new();
    LINES.with_borrow(|now| {
        let Some(now) = now else { return };
        // `Window.getAppropriateLineWidth`.
        let width = host.window_size().map_or(2.5, |[width, _]| 2.5_f32.max(width as f32 / 1920.0 * 2.5));
        let mut add = |ends: &[Ends], color, width, depth| {
            let at = |point: Point| std::array::from_fn(|axis| f64::from(now.pos[axis]) + f64::from(point[axis]));
            lines.extend(ends.iter().map(|[from, to]| WorldLine::new(at(*from), at(*to), color, width, depth)));
        };
        if now.late == after && CONTRAST.get() {
            add(&now.around, BLACK, 7.0, WorldDepth::Tested);
            add(&now.around, DIAMOND, width, WorldDepth::Tested);
        } else if now.late == after {
            add(&now.around, COLOR, width, WorldDepth::Tested);
        }
        if after {
            add(&now.hit, RED, width, WorldDepth::ThroughWalls);
        }
    });
    if !lines.is_empty() {
        let _ = draw.lines(&lines);
    }
}

/// `None`: the game draws its own.
fn around(block: &'static Block, own: State, pos: [i32; 3]) -> Option<Vec<Ends>> {
    if !block.special_outline() {
        return None;
    }
    match block.id.split_once(':')?.1 {
        "framed_item_frame" | "framed_glowing_item_frame" => Some(Vec::new()),
        "framed_collapsible_block" => {
            let face = side_of(block, own)?;
            let heights = heights(pos)?;
            Some(collapsed(face, heights))
        }
        name if name.ends_with("rail_slope") => Some(rail_slope(crate::place::dir(block.get(own, "shape")?.strip_prefix("ascending_")?))),
        _ => Some(edges(tables().number(block.id)?, own)?.to_vec()),
    }
}

/// The side that is pushed in.
fn side_of(block: &Block, own: State) -> Option<Dir> {
    let face = block.get(own, "face")?;
    Dir::ALL.into_iter().find(|dir| dir.name() == face)
}

/// How high the four corners are.
fn heights(pos: [i32; 3]) -> Option<[f32; 4]> {
    let Special::Pushed(offsets) = store::get(pos)?.frame.special else { return None };
    Some(bent::corners(offsets).map(|by| 1.0 - f32::from(by) / 16.0))
}

/// The four corners of a side: x and z, seen with the side up.
const CORNERS: [[f32; 2]; 4] = [[0.0, 0.0], [0.0, 1.0], [1.0, 1.0], [1.0, 0.0]];

/// A point of a block standing with its top to `face`.
fn on_side(face: Dir, [x, y, z]: Point) -> Point {
    match face {
        Dir::Down => [x, 1.0 - y, 1.0 - z],
        Dir::Up => [x, y, z],
        Dir::North => [1.0 - x, 1.0 - z, 1.0 - y],
        Dir::South => [x, 1.0 - z, y],
        Dir::West => [1.0 - y, 1.0 - z, x],
        Dir::East => [y, 1.0 - z, 1.0 - x],
    }
}

/// `CollapsibleBlockOutlineRenderer`.
fn collapsed(face: Dir, heights: [f32; 4]) -> Vec<Ends> {
    let at = |corner: usize, y: f32| on_side(face, [CORNERS[corner][0], y, CORNERS[corner][1]]);
    (0..4)
        .flat_map(|corner| {
            let next = (corner + 1) % 4;
            [[at(corner, heights[corner]), at(next, heights[next])], [at(corner, 0.0), at(next, 0.0)], [at(corner, 0.0), at(corner, heights[corner])]]
        })
        .collect()
}

/// `RailSlopeOutlineRenderer`.
fn rail_slope(facing: Dir) -> Vec<Ends> {
    const SOUTH: [Ends; 9] = [
        [[0.0, 0.0, 1.0], [0.0, 1.0, 1.0]],
        [[1.0, 0.0, 1.0], [1.0, 1.0, 1.0]],
        [[0.0, 0.0, 0.0], [0.0, 0.0, 1.0]],
        [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0]],
        [[1.0, 0.0, 0.0], [1.0, 0.0, 1.0]],
        [[0.0, 0.0, 1.0], [1.0, 0.0, 1.0]],
        [[0.0, 1.0, 1.0], [1.0, 1.0, 1.0]],
        [[0.0, 0.0, 0.0], [0.0, 1.0, 1.0]],
        [[1.0, 0.0, 0.0], [1.0, 1.0, 1.0]],
    ];
    let turn = |[x, y, z]: Point| match facing {
        Dir::West => [1.0 - z, y, x],
        Dir::North => [1.0 - x, y, 1.0 - z],
        Dir::East => [z, y, 1.0 - x],
        _ => [x, y, z],
    };
    SOUTH.map(|ends| ends.map(turn)).to_vec()
}

/// Where the hammer in the hand hits a collapsible block.
fn hit(host: &dyn ClientHost, pos: [i32; 3]) -> Option<Vec<Ends>> {
    let player = host.local_player()?;
    let stack = host.local_held_stack(Hand::Main)?;
    if stack.item().id(host) != HAMMER {
        return None;
    }
    let CrosshairTarget::Block { hit, .. } = host.crosshair_target()? else { return None };
    let placed = Placed::at(host, player.entity().level(host)?, pos)?;
    let side = Dir::ALL.into_iter().find(|dir| dir.normal() == hit.face)?;
    let tools::Hit::Corners { from, was, corners } = tools::corners_hit(host, &placed, player, side, hit.point)? else { return None };
    let heights = if was.is_some() { heights(pos)? } else { [1.0; 4] };
    Some(marks(corners, heights).into_iter().map(|ends| ends.map(|point| on_side(from, point))).collect())
}

/// The cross of the five fields that can be hit, and a small box around each corner that would move.
fn marks(corners: [bool; 4], y: [f32; 4]) -> Vec<Ends> {
    let half = |a: f32, b: f32| a + 0.5 * (b - a);
    let (left, right, back, front) = (half(y[0], y[1]), half(y[3], y[2]), half(y[0], y[3]), half(y[1], y[2]));
    let part = |a: f32, b: f32, at: f32| a + at * (b - a);
    let (west, east) = ([0.25, part(left, right, 0.25), 0.5], [0.75, part(left, right, 0.75), 0.5]);
    let (north, south) = ([0.5, part(back, front, 0.25), 0.25], [0.5, part(back, front, 0.75), 0.75]);
    let mut lines = vec![
        [[0.5, back, 0.0], north],
        [south, [0.5, front, 1.0]],
        [[0.0, left, 0.5], west],
        [east, [1.0, right, 0.5]],
        [north, west],
        [north, east],
        [south, west],
        [south, east],
    ];
    for corner in (0..4).filter(|corner| corners[*corner]) {
        let [x, z] = CORNERS[corner].map(|v| if v == 0.0 { 0.25 / 16.0 } else { 15.75 / 16.0 });
        let at = |to: usize, up: f32| [x + (CORNERS[to][0] - 0.5) / 16.0, y[corner] + up / 16.0, z + (CORNERS[to][1] - 0.5) / 16.0];
        for to in 0..4 {
            let next = (to + 1) % 4;
            lines.extend([[at(to, -0.75), at(next, -0.75)], [at(to, 0.25), at(next, 0.25)], [at(to, -0.75), at(to, 0.25)]]);
        }
    }
    lines
}

/// The edges of a state's shape, which are kept.
fn edges(number: u16, own: State) -> Option<Arc<[Ends]>> {
    let (_, count) = draw::game::game()?;
    MADE.with_borrow_mut(|(made, all)| {
        if *made != count {
            (*made, *all) = (count, HashMap::new());
        }
        if let Some(known) = all.get(&(number, own)) {
            return Some(known.clone());
        }
        let mut lines = edges_of(&draw::item::corners(number, own)?);
        shorten(&tables().blocks[usize::from(number)], own, &mut lines);
        let lines: Arc<[Ends]> = lines.into();
        all.insert((number, own), lines.clone());
        Some(lines)
    })
}

/// Two of the four ways this block can face have only half of two upright edges in the original, which goes through its lines in the
/// order of a hash table.
fn shorten(block: &Block, own: State, lines: &mut [Ends]) {
    if block.id != "framedblocks:framed_sliced_sloped_stairs_slope" || block.is(own, "top") {
        return;
    }
    let short = |x: f32, z: f32| match block.get(own, "facing") {
        Some("south") => x != z,
        Some("east") => x == z,
        _ => false,
    };
    for [from, to] in lines {
        if from[1] == 0.0 && to[1] == 1.0 && (from[0], from[2]) == (to[0], to[2]) && short(from[0], from[2]) {
            to[1] = 0.5;
        }
    }
}

/// A line between two points, in 64ths of a block, the smaller point first.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Line([[i32; 3]; 2]);

impl Line {
    fn new(a: [i32; 3], b: [i32; 3]) -> Self {
        Self(if a > b { [b, a] } else { [a, b] })
    }

    fn between(a: Point, b: Point) -> Option<Self> {
        let point = |point: Point| point.map(|v| (v * 64.0 + 0.5).floor() as i32);
        let line = Self::new(point(a), point(b));
        (line.0[0] != line.0[1]).then_some(line)
    }

    fn point(point: [i32; 3]) -> Point {
        point.map(|v| v as f32 / 64.0)
    }

    /// Which end of this one is which end of the other.
    fn shared(&self, other: &Self) -> Option<[usize; 2]> {
        [[0, 0], [1, 1], [1, 0], [0, 1]].into_iter().find(|[own, its]| self.0[*own] == other.0[*its])
    }

    fn contains(&self, point: [i32; 3]) -> bool {
        let far = |a: [i32; 3], b: [i32; 3]| {
            let (a, b) = (Self::point(a), Self::point(b));
            (0..3).map(|axis| (a[axis] - b[axis]).powi(2)).sum::<f32>().sqrt()
        };
        equal(far(self.0[0], point) + far(self.0[1], point), far(self.0[0], self.0[1]))
    }

    fn parallel(&self, other: &Self) -> bool {
        let way = |line: &Self| -> Point { std::array::from_fn(|axis| (line.0[1][axis] - line.0[0][axis]) as f32 / 64.0) };
        let (a, b) = (way(self), way(other));
        let cross = [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
        equal(0.0, cross.iter().map(|v| v * v).sum())
    }
}

/// `Mth.equal`.
fn equal(a: f32, b: f32) -> bool {
    (b - a).abs() < 1.0e-5
}

/// Lines, each with how often it is there.
type Counted = Vec<(Line, i32)>;

/// Lines that follow one another become one, as long as `may` says so. `tryMergeSegments`: with `once` a line is there or it isn't.
fn merge(lines: &mut Counted, once: bool, may: impl Fn(&Line, &Line, [usize; 2]) -> bool) {
    let add = |lines: &mut Counted, line: Line| match lines.iter_mut().find(|(known, _)| *known == line) {
        Some((_, count)) => *count += 1,
        None => lines.push((line, 1)),
    };
    let remove = |lines: &mut Counted, line: Line| {
        if let Some(at) = lines.iter().position(|(known, _)| *known == line) {
            lines[at].1 -= 1;
            if once || lines[at].1 <= 0 {
                lines.remove(at);
            }
        }
    };
    while let Some((one, two, [own, its])) = lines.iter().enumerate().find_map(|(at, (one, _))| {
        lines.iter().enumerate().filter(|(other, _)| *other != at).find_map(|(_, (two, _))| {
            let shared = one.shared(two)?;
            (one.parallel(two) && may(one, two, shared)).then_some((*one, *two, shared))
        })
    }) {
        remove(lines, one);
        remove(lines, two);
        add(lines, Line::new(one.0[1 - own], two.0[1 - its]));
    }
}

/// `ModelBasedOutlineRenderer.computeVertices`: of all sides of all quads those that are an edge of the whole.
fn edges_of(quads: &[[Point; 4]]) -> Vec<Ends> {
    let mut known: Vec<([Point; 4], [i32; 3])> = Vec::new();
    for quad in quads {
        let normal = light::normal(quad).map(|v| (v * 127.0) as i32);
        if !known.contains(&(*quad, normal)) {
            known.push((*quad, normal));
        }
    }
    let mut by_side: Vec<([i32; 3], Counted)> = Vec::new();
    for ([a, b, c, d], normal) in known {
        let at = by_side.iter().position(|(known, _)| *known == normal).unwrap_or_else(|| {
            by_side.push((normal, Vec::new()));
            by_side.len() - 1
        });
        for line in [(a, b), (c, d), (a, d), (b, c)].into_iter().filter_map(|(from, to)| Line::between(from, to)) {
            match by_side[at].1.iter_mut().find(|(known, _)| *known == line) {
                Some((_, count)) => *count += 1,
                None => by_side[at].1.push((line, 1)),
            }
        }
    }
    let apart = |one: &Line, two: &Line, [own, its]: [usize; 2]| !one.contains(two.0[1 - its]) && !two.contains(one.0[1 - own]);
    let mut all: Counted = Vec::new();
    for at in 0..by_side.len() {
        merge(&mut by_side[at].1, false, apart);
        let (normal, lines) = &by_side[at];
        let other = by_side.iter().find(|(known, _)| *known == normal.map(|v| -v));
        let there = |line: &Line| other.is_some_and(|(_, lines)| lines.iter().any(|(known, _)| known == line));
        let mut once: Counted = lines.iter().filter(|(line, count)| *count == 1 && !there(line)).copied().collect();
        merge(&mut once, true, |one, two, [_, its]| one.contains(two.0[1 - its]));
        for line in once {
            if !all.iter().any(|(known, _)| *known == line.0) {
                all.push(line);
            }
        }
    }
    merge(&mut all, true, apart);
    // `removeOverlappingSegments`, with the y of the longer line for the second point.
    while let Some(at) = all.iter().enumerate().find_map(|(at, (one, _))| {
        all.iter().enumerate().filter(|(other, _)| *other != at).find_map(|(other, (two, _))| {
            let [x, _, z] = two.0[1];
            (one.parallel(two) && one.contains(two.0[0]) && one.contains([x, one.0[1][1], z])).then_some(other)
        })
    }) {
        all.remove(at);
    }
    all.into_iter().map(|(line, _)| line.0.map(Line::point)).collect()
}
