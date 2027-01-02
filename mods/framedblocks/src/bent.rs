//! Blocks that are hammered into shape: the collapsible block, its copycat style, and the double slabs and panels made of two such
//! halves. Their shape isn't in their state but in what they keep: how far each corner, or each side, is pushed in, in sixteenths.
//! `FramedCollapsibleBlock`, `FramedCollapsibleCopycatBlock`, their geometries, `CollapsibleBlockSkipPredicate`,
//! `CollapsibleCopycatBlockSkipPredicate` and `FramedAdjustableDoubleBlockEntity` of the original.
use crate::cut::{Dir, Op};
use crate::frame::Special;
use crate::tables::{Block, Cut, Picture, State, tables};

const MIN_DEPTH: f32 = 0.001;

/// Which way the block, a whole one or a half, is pushed in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Bent {
    /// The four corners of side `face`. `split` turns the line a side that isn't flat is folded along.
    Corners { face: Dir, by: [u8; 4], split: bool },
    /// Each side by itself.
    Sides { by: [u8; 6] },
}

fn is_corners(block: &Block) -> bool {
    block.id == "framedblocks:framed_collapsible_block"
}

fn is_sides(block: &Block) -> bool {
    block.id == "framedblocks:framed_collapsible_copycat_block"
}

fn face(block: &Block, state: State) -> Option<Dir> {
    Dir::ALL.into_iter().find(|dir| Some(dir.name()) == block.get(state, "face"))
}

/// Whether nothing is pushed in on side `dir`, as the state of a copycat one says.
fn solid(block: &Block, state: State, dir: Dir) -> bool {
    block.get(state, "solid_faces").and_then(|solid| solid.parse::<u8>().ok()).is_none_or(|solid| solid & 1 << dir as u8 != 0)
}

/// `offsets` as four numbers of five bits, a corner each.
pub fn corners(offsets: i32) -> [u8; 4] {
    std::array::from_fn(|i| (offsets >> (i * 5) & 0x1F) as u8)
}

/// `offsets` as six numbers of four bits, a side each.
pub fn sides(offsets: i32) -> [u8; 6] {
    std::array::from_fn(|i| (offsets >> (i * 4) & 0xF) as u8)
}

/// How far a half is pushed in when the first is `height` high.
fn half(height: i32, second: bool) -> u8 {
    let height = height.clamp(0, 16) as u8;
    if second { height } else { 16 - height }
}

/// How `block`, or half `second` of a double one, is pushed in. `None`: it isn't, or it can't be.
pub fn of(special: &Special, (number, state): (u16, State), second: bool) -> Option<Bent> {
    let block = &tables().blocks[usize::from(number)];
    if is_corners(block) {
        let face = face(block, state)?;
        let by = match *special {
            Special::Pushed(offsets) => corners(offsets),
            Special::Halved(height) => [half(height, second); 4],
            _ => [0; 4],
        };
        return Some(Bent::Corners { face, by, split: block.is(state, "rot_split_line") });
    }
    if !is_sides(block) {
        return None;
    }
    let by = match *special {
        Special::Pushed(offsets) => sides(offsets),
        Special::Halved(height) => {
            let mut by = [0; 6];
            let side = Dir::ALL.into_iter().find(|dir| !solid(block, state, *dir))?;
            by[side as usize] = half(height, second);
            by
        }
        _ => [0; 6],
    };
    (by != [0; 6]).then_some(Bent::Sides { by })
}

/// The corners of the side `face` at its edge towards `edge`: `VertexMappings.getEdgeVertices`.
pub fn edge(face: Dir, edge: Dir) -> [usize; 2] {
    use Dir::*;
    let around = match face {
        Up => [North, East, South],
        Down => return match edge {
            North => [1, 2],
            East => [2, 3],
            South => [3, 0],
            _ => [0, 1],
        },
        North => [Up, West, Down],
        East => [Up, North, Down],
        South => [Up, East, Down],
        West => [Up, South, Down],
    };
    match around.iter().position(|side| *side == edge) {
        Some(0) => [0, 3],
        Some(1) => [3, 2],
        Some(2) => [2, 1],
        _ => [1, 0],
    }
}

/// Whether the side of `own` towards `side` is covered by the block `other` there.
pub fn covers(own: ((u16, State), Option<Bent>), other: ((u16, State), Option<Bent>), side: Dir) -> bool {
    let ((own_block, own_state), own_bent) = own;
    let ((other_block, other_state), other_bent) = other;
    if own_block != other_block {
        return false;
    }
    let block = &tables().blocks[usize::from(own_block)];
    if is_corners(block) {
        let (Some(Bent::Corners { face, by, .. }), Some(Bent::Corners { face: other_face, by: other_by, .. })) = (own_bent, other_bent)
        else {
            return false;
        };
        if face != other_face || side.axis() == face.axis() {
            return false;
        }
        let [a, b] = edge(face, side).map(|v| by[v]);
        let [c, d] = edge(face, side.opposite()).map(|v| other_by[v]);
        return a == d && b == c;
    }
    if !is_sides(block) || !solid(block, own_state, side) || !solid(block, other_state, side.opposite()) {
        return false;
    }
    let by = |bent: Option<Bent>| match bent {
        Some(Bent::Sides { by }) => by,
        _ => [0; 6],
    };
    let (own, other) = (by(own_bent), by(other_bent));
    Dir::ALL.into_iter().filter(|face| face.axis() != side.axis()).all(|face| own[face as usize] == other[face as usize])
}

/// What it looks like from outside, and what one bumps into: `buildShape` of the original. The corners' sixteen columns, or one box.
pub fn boxes(bent: Bent) -> Vec<[f64; 6]> {
    let by = match bent {
        Bent::Corners { face, by, .. } => return columns(face, by),
        Bent::Sides { by } => by.map(|by| f64::from(by) / 16.0),
    };
    let at = |axis, positive| by[Dir::on_axis(axis, positive) as usize];
    vec![[at(0, false), at(1, false), at(2, false), 1.0 - at(0, true), 1.0 - at(1, true), 1.0 - at(2, true)]]
}

fn columns(face: Dir, by: [u8; 4]) -> Vec<[f64; 6]> {
    let by = by.map(f64::from);
    let lerp = |t: f64, a: f64, b: f64| a + t * (b - a);
    let depth = |x: f64, z: f64| lerp(z, lerp(x, by[0], by[3]), lerp(x, by[1], by[2]));
    let (flip_x, flip_z) = (matches!(face, Dir::North | Dir::East), face != Dir::Up);
    let place = |at: usize, flip: bool| {
        let at = at as f64 / 4.0;
        if flip { 1.0 - at } else { at }
    };
    let mut boxes = Vec::new();
    for x in 0..4 {
        for z in 0..4 {
            let near = depth(place(x, flip_x), place(z, flip_z));
            let far = depth(place(x + 1, flip_x), place(z + 1, flip_z));
            let least = f64::from(MIN_DEPTH);
            let y = near.min(far);
            let y = if face.positive() { (16.0 - y).max(least) } else { y.min(16.0 - least) } / 16.0;
            let [x0, x1, z0, z1] = [x, x + 1, z, z + 1].map(|v| v as f64 / 4.0);
            boxes.push(match face {
                Dir::North => [x0, z0, y, x1, z1, 1.0],
                Dir::East => [0.0, z0, x0, y, z1, x1],
                Dir::South => [x0, z0, 0.0, x1, z1, y],
                Dir::West => [y, z0, x0, 1.0, z1, x1],
                Dir::Up => [x0, 0.0, z0, x1, y, z1],
                Dir::Down => [x0, y, z0, x1, 1.0, z1],
            });
        }
    }
    boxes
}

/// Whether the shape of `block` is in what it keeps.
pub fn is_bent(block: &Block) -> bool {
    is_corners(block) || is_sides(block)
}

/// `updateBeaconOcclusion`: whether a beacon's beam doesn't pass beside a copycat block.
pub fn stops_beam(special: &Special) -> bool {
    let Special::Pushed(offsets) = *special else { return true };
    Dir::ALL.into_iter().zip(sides(offsets)).all(|(dir, by)| dir.axis() == 1 || by <= 5)
}

/// The box a block that is pushed in counts as where the game asks only its state. In Java it gives no shade then, and holds nothing on
/// the sides that aren't whole: so a sixteenth is off where it is pushed in.
pub fn by_state(block: &Block, state: State) -> [f64; 6] {
    let mut whole = [0.0, 0.0, 0.0, 1.0, 1.0, 1.0];
    for dir in Dir::ALL {
        if if is_corners(block) { face(block, state) == Some(dir) } else { !solid(block, state, dir) } {
            let at = dir.axis() + if dir.positive() { 3 } else { 0 };
            whole[at] = if dir.positive() { 0.9375 } else { 0.0625 };
        }
    }
    whole
}

/// Which side the first half of an adjustable double block is on.
pub fn facing(block: &Block, state: State) -> Option<Dir> {
    let (number, first) = block.parts(state)?[0];
    let first_block = &tables().blocks[usize::from(number)];
    if is_corners(first_block) { face(first_block, first) } else { Dir::ALL.into_iter().find(|dir| !solid(first_block, first, *dir)) }
}

/// The two edges that corner `corner` of side `face` is at.
fn edges(face: Dir, corner: usize) -> [Dir; 2] {
    let mut at = Dir::ALL.into_iter().filter(|dir| dir.axis() != face.axis() && edge(face, *dir).contains(&corner));
    std::array::from_fn(|_| at.next().expect("a corner is at two edges"))
}

/// The corner of side `face` between two edges: `FramedCollapsibleBlockEntity.vertexFromCorner`.
fn corner(face: Dir, one: Dir, two: Dir) -> usize {
    let two = edge(face, two);
    edge(face, one).into_iter().find(|at| two.contains(at)).expect("two edges meet")
}

/// The corners of the three blocks around that are at the same place: `VertexMappings.getNeighbors`.
pub fn neighbours(face: Dir, at: usize) -> [([i32; 3], usize); 3] {
    let [one, two] = edges(face, at);
    let step = |dirs: &[Dir]| std::array::from_fn(|axis| dirs.iter().map(|dir| dir.normal()[axis]).sum());
    [
        (step(&[one]), corner(face, one.opposite(), two)),
        (step(&[two]), corner(face, one, two.opposite())),
        (step(&[one, two]), corner(face, one.opposite(), two.opposite())),
    ]
}

/// `offsets` with corner `at` pushed in by `by`.
pub fn with_corner(offsets: i32, at: usize, by: u8) -> i32 {
    offsets & !(0x1F << (at * 5)) | i32::from(by) << (at * 5)
}

/// `offsets` with side `at` pushed in by `by`.
pub fn with_side(offsets: i32, at: Dir, by: u8) -> i32 {
    offsets & !(0xF << (at as usize * 4)) | i32::from(by) << (at as usize * 4)
}

/// `computeSolidFaces`: the state of a copycat block that is pushed in like this.
pub fn solid_faces(offsets: i32) -> u8 {
    sides(offsets).into_iter().enumerate().filter(|(_, by)| *by == 0).fold(0, |solid, (at, _)| solid | 1 << at)
}

/// How far each corner or side is pushed in after the block is mirrored along an axis (0 for x, 2 for z) and then turned by quarters
/// clockwise. `state` is the one after it. `applyExternalRotation` of the original.
pub fn turned(block: &Block, state: State, offsets: i32, mirror: Option<usize>, quarters: usize) -> i32 {
    let turn = |dir: Dir, times: usize| (0..times).fold(dir, |dir, _| clockwise(dir));
    if is_sides(block) {
        let was = sides(offsets);
        return Dir::ALL.into_iter().fold(offsets, |to, dir| {
            let mirrored = if mirror == Some(dir.axis()) { dir.opposite() } else { dir };
            with_side(to, turn(mirrored, quarters), was[dir as usize])
        });
    }
    let Some(now) = face(block, state) else { return offsets };
    let mut by = corners(offsets);
    if let Some(mirror) = mirror {
        // The corners are numbered the same way around on every side, so each goes to where its mirror image is.
        let upright = now.axis() != 1;
        let back = turn(now, (4 - quarters) % 4);
        let face = if upright && back.axis() == mirror { back.opposite() } else { back };
        let across = if upright { clockwise(face).axis() } else { mirror };
        by = std::array::from_fn(|at| {
            let [one, two] = edges(face, at).map(|dir| if dir.axis() == across { dir.opposite() } else { dir });
            by[corner(face, one, two)]
        });
    }
    if now.axis() == 1 {
        let quarters = if now == Dir::Up { (4 - quarters) % 4 } else { quarters };
        by = std::array::from_fn(|at| by[(at + 4 - quarters) % 4]);
    }
    by.into_iter().enumerate().fold(offsets, |to, (at, by)| with_corner(to, at, by))
}

/// The side clockwise of a side that stands upright.
fn clockwise(side: Dir) -> Dir {
    match side {
        Dir::North => Dir::East,
        Dir::East => Dir::South,
        Dir::South => Dir::West,
        Dir::West => Dir::North,
        other => other,
    }
}

/// How the sides of the block inside are cut for it.
pub fn picture(bent: Bent, block: &Block, state: State, plain: &Picture) -> Picture {
    let mut quads = Vec::new();
    let mut add = |from: Dir, cull: Option<Dir>, ops: Vec<Op>| quads.push(Cut { from, cull, facing: from, ops: ops.into() });
    match bent {
        Bent::Corners { face, by, split } => {
            for from in Dir::ALL {
                pushed_corner(from, face, by, split, &mut add);
            }
        }
        Bent::Sides { by } => {
            for from in Dir::ALL {
                let cull = Some(from).filter(|from| solid(block, state, *from));
                pushed_sides(from, by, |ops| add(from, cull, ops));
            }
        }
    }
    Picture { quads, bent: true, ..*plain }
}

fn pushed_corner(from: Dir, face: Dir, by: [u8; 4], split: bool, add: &mut impl FnMut(Dir, Option<Dir>, Vec<Op>)) {
    let cut = |edge, one, two| Op::Cut { edge, one, two };
    if from == face.opposite() {
        add(from, Some(from), Vec::new());
        return;
    }
    let same = by.iter().all(|v| *v == by[0]);
    let at = by.map(|v| (1.0 - f32::from(v) / 16.0).max(if same && by != [0; 4] { MIN_DEPTH } else { 0.0 }));
    if from == face {
        // Flat, straight or slanted: one quad. The four corners are in one plane when the diagonals meet.
        let flat = same || (at[0] + at[2] - at[1] - at[3]).abs() < 1.0e-5;
        if flat {
            add(from, None, vec![Op::Corners(at)]);
            return;
        }
        let turned = ((at[1] - at[3]).abs() > (at[0] - at[2]).abs()) != split;
        let (mut one, mut two) = (at, at);
        if turned {
            one[2] = at[1] + at[3] - at[0];
            two[0] = at[1] + at[3] - at[2];
        } else {
            one[3] = at[0] + at[2] - at[1];
            two[1] = at[0] + at[2] - at[3];
        }
        let [first, second] = if face.axis() == 1 {
            let turned = turned != (face == Dir::Down);
            let (left, right) = if turned { (0.0, 1.0) } else { (1.0, 0.0) };
            [cut(Dir::East, left, right), cut(Dir::West, left, right)]
        } else {
            let (left, right) = if turned { (1.0, 0.0) } else { (0.0, 1.0) };
            [cut(clockwise(from).opposite(), left, right), cut(clockwise(from), right, left)]
        };
        add(from, None, vec![first, Op::Corners(one)]);
        add(from, None, vec![second, Op::Corners(two)]);
        return;
    }
    let (one, two) = if face.axis() == 1 {
        let top = face == Dir::Up;
        let first = match from {
            Dir::North => if top { 3 } else { 2 },
            Dir::East => if top { 2 } else { 3 },
            Dir::South => usize::from(top),
            _ => usize::from(!top),
        };
        let second = if top { first + 1 } else { first + 3 };
        (at[first], at[second % 4])
    } else if from.axis() == 1 {
        if from == Dir::Up { (at[0], at[3]) } else { (at[1], at[2]) }
    } else if face == clockwise(from) {
        (at[3], at[2])
    } else {
        (at[0], at[1])
    };
    add(from, Some(from), vec![cut(face, one, two)]);
}

fn pushed_sides(from: Dir, by: [u8; 6], mut add: impl FnMut(Vec<Op>)) {
    let off = by.map(|v| f32::from(v) / 16.0);
    let [one, two] = match from.axis() {
        0 => [1, 2],
        1 => [0, 2],
        _ => [0, 1],
    };
    let depth = by[from as usize];
    let base = if depth > 0 { vec![Op::Position((16.0 - f32::from(depth)) / 16.0)] } else { Vec::new() };
    // `cutCopycat`: half of what is left, moved to where the other edge was pushed to.
    let part = |edge: Dir| {
        let (low, high) = (off[Dir::on_axis(edge.axis(), false) as usize], off[Dir::on_axis(edge.axis(), true) as usize]);
        let half = (1.0 - low - high) / 2.0 * 16.0;
        let length = if (low > high) != edge.positive() { half.ceil() } else { half.floor() } / 16.0;
        (Op::Cut { edge, one: length, two: length }, Op::Offset { to: edge, by: if edge.positive() { low } else { high } })
    };
    let ends = |axis: usize| {
        let ends = [Dir::on_axis(axis, false), Dir::on_axis(axis, true)];
        (by[ends[0] as usize] != 0 || by[ends[1] as usize] != 0).then_some(ends)
    };
    let with = |parts: &[(Op, Op)]| base.iter().copied().chain(parts.iter().map(|p| p.0)).chain(parts.iter().map(|p| p.1)).collect();
    match (ends(one), ends(two)) {
        (None, None) => {
            if depth > 0 {
                add(base.clone());
            }
        }
        (Some(ends), None) | (None, Some(ends)) => ends.into_iter().for_each(|edge| add(with(&[part(edge)]))),
        (Some(first), Some(second)) => {
            for a in first {
                for b in second {
                    add(with(&[part(a), part(b)]));
                }
            }
        }
    }
}
