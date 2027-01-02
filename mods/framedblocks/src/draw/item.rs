//! How an item looks: the block it puts down, with the blocks that are in it. The original's `FramedBlockItemModel`, and its models of
//! the paint roller and the camo applicator. `src/game/items.rs` puts the quads made here in the item.
use super::*;
use crate::frame::Special;

use mod_api::{Compound, Direction, FluidState, LightLayer, Tag};

/// One quad of an item, and its colour.
pub struct Drawn {
    pub face: Face,
    pub color: u32,
    /// The name of its texture.
    pub sprite: String,
}

/// What an item keeps that is seen on it.
#[derive(Clone, Copy, Default)]
pub struct Kept<'a> {
    pub camos: Option<&'a Tag>,
    /// The colour of a target's rings.
    pub rings: Option<&'a Tag>,
    /// What is in a tank.
    pub fluid: Option<&'a Tag>,
    /// The name of what a paint roller put on it.
    pub overlay: Option<&'a str>,
}

/// These show a covering also without a camo: `requires_data` in the original's item files.
const ALWAYS_COVERED: [&str; 5] = [
    "framedblocks:framed_target",
    "framedblocks:framed_adj_double_panel",
    "framedblocks:framed_adj_double_slab",
    "framedblocks:framed_adj_double_copycat_panel",
    "framedblocks:framed_adj_double_copycat_slab",
];

/// There is nothing around an item.
struct Nowhere(BlockState);

impl BlockAndTintGetter for Nowhere {
    fn block_state(&self, _: [i32; 3]) -> BlockState {
        self.0
    }
    fn fluid_state(&self, _: [i32; 3]) -> Option<FluidState> {
        None
    }
    fn brightness(&self, _: LightLayer, _: [i32; 3]) -> i32 {
        15
    }
    fn raw_brightness(&self, _: [i32; 3], _: i32) -> i32 {
        15
    }
    fn can_see_sky(&self, _: [i32; 3]) -> bool {
        true
    }
    fn shade(&self, _: Direction) -> f32 {
        1.0
    }
    /// `BlockTintSource.color`: what a block of the game has without a place.
    fn block_tint(&self, _: [i32; 3], resolver: ColorResolver) -> u32 {
        match resolver {
            ColorResolver::Grass => 0xFF7C_BD6B,
            ColorResolver::Foliage => 0xFF48_B518,
            ColorResolver::DryFoliage => 0xFF5C_3C32,
            // Only the fluid itself has this in a frame, and `IClientFluidTypeExtensions.getTintColor` always has a colour.
            ColorResolver::Water => 0xFF3F_76E4,
            _ => 0xFFFF_FFFF,
        }
    }
    fn min_y(&self) -> i32 {
        0
    }
    fn height(&self) -> i32 {
        256
    }
}

/// The quads of the frame `number` as it is `state`, with nothing around it.
fn faces(game: &dyn game::Game, count: u32, number: u16, state: State, look: &Look, instead: Option<&'static Picture>) -> Option<Vec<(Face, u32)>> {
    let level = Nowhere(game.state(0));
    let near = Near::nothing();
    let facts = |_, facts| facts;
    let (mut around, mut numbers, mut drawn, mut exact, mut faces) = (Around::default(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let mut around = Surroundings { around: &mut around, game, level: &level, origin: [0; 3], frame: &facts };
    around.begin();
    let mut work = Work {
        game,
        count,
        near: &near,
        level: &level,
        origin: [0; 3],
        around,
        numbers: &mut numbers,
        drawn: &mut drawn,
        exact: &mut exact,
        item: Some(&mut faces),
        ghost: None,
        instead,
    };
    work.framed([0; 3], states::made(game.metadata(), number, state)?, (number, state), look);
    Some(faces)
}

/// The corners of every quad of an empty frame.
pub fn corners(number: u16, state: State) -> Option<Vec<[[f32; 3]; 4]>> {
    let (game, count) = game::game()?;
    let frame = Frame { special: Special::new(tables().blocks[usize::from(number)].id), ..Frame::default() };
    let look = Look::new(frame, [None; 2], None);
    Some(faces(&*game, count, number, state, &look, None)?.into_iter().map(|(face, _)| face.positions).collect())
}

/// Whether a quad of a frame is see-through.
pub fn see_through(number: u16, state: State, look: &Look) -> Option<bool> {
    let (game, count) = game::game()?;
    Some(faces(&*game, count, number, state, look, None)?.iter().any(|(face, _)| face.translucent))
}

/// The quads of the item of the framed block `number`. `None`: it has no look of its own, or the game isn't ready to say.
pub fn block(number: u16, kept: Kept<'_>, find: &dyn Fn(&str) -> Option<mod_api::BlockKey>) -> Option<Vec<Drawn>> {
    let (game, count) = game::game()?;
    let tables = tables();
    let shape = &tables.blocks[usize::from(number)];
    let bare = !matches!(kept.camos, Some(Tag::List(camos)) if !camos.is_empty());
    let overlay = kept.overlay.filter(|_| !bare || ALWAYS_COVERED.contains(&shape.id)).map(String::from);
    let mut frame = Frame { special: Special::new(shape.id), overlay, ..Frame::default() };
    if let Some(Tag::List(camos)) = kept.camos {
        for (camo, tag) in frame.camos.iter_mut().zip(camos.iter()) {
            *camo = Camo::read(game.metadata(), find, tag);
        }
    }
    if let (Special::Rings(color), Some(Tag::String(name))) = (&mut frame.special, kept.rings)
        && let Some(at) = crate::blueprint::dye(&name.to_string_lossy())
    {
        *color = at;
    }
    let tints = [0, 1].map(|half: usize| frame.camos[half].as_ref()?.tints());
    let look = Look { frame: Arc::new(frame), tints, slip: [None; 2], plant: None };
    if shape.id == crate::banner::STANDING {
        return crate::banner::on_item(shape, &look);
    }
    let faces = faces(&*game, count, number, shape.item_state?, &look, None)?;
    let named = |(face, color): (Face, u32)| Some(Drawn { sprite: game.sprite(face.sprite)?.to_owned(), face, color });
    Some(faces.into_iter().filter_map(named).collect())
}

/// The quads of the lid of a chest, cut as `lid` says.
pub fn lid(number: u16, state: State, look: &Look, lid: &'static Picture) -> Option<Vec<Drawn>> {
    let (game, count) = game::game()?;
    let faces = faces(&*game, count, number, state, look, Some(lid))?;
    let named = |(face, color): (Face, u32)| Some(Drawn { sprite: game.sprite(face.sprite)?.to_owned(), face, color });
    Some(faces.into_iter().filter_map(named).collect())
}

/// The quads of a block as it stands, but with nothing around it.
pub fn placed(number: u16, state: State, look: &Look) -> Option<Vec<Drawn>> {
    let (game, count) = game::game()?;
    let faces = faces(&*game, count, number, state, look, None)?;
    let named = |(face, color): (Face, u32)| Some(Drawn { sprite: game.sprite(face.sprite)?.to_owned(), face, color });
    Some(faces.into_iter().filter_map(named).collect())
}

/// A fence in the hand is one with two posts: `FenceBlockItemModelProvider`.
pub(super) fn fence() -> &'static Picture {
    static FENCE: std::sync::LazyLock<Picture> = std::sync::LazyLock::new(|| {
        let mut quads = Vec::new();
        let mut add = |from: Dir, cull: bool, ops: Vec<Op>| quads.push(Cut { from, cull: cull.then_some(from), facing: from, ops: ops.into() });
        let moved = |to: Dir, mut ops: Vec<Op>| {
            ops.push(Op::Offset { to, by: 1.0 });
            ops
        };
        for (from, rails) in [(Dir::Up, [15.0, 9.0]), (Dir::Down, [4.0, 10.0])] {
            add(from, true, square(6.0, 0.0, 10.0, 4.0, 16.0));
            add(from, true, square(6.0, 12.0, 10.0, 16.0, 16.0));
            for at in rails {
                add(from, false, square(7.0, 4.0, 9.0, 12.0, at));
                add(from, false, moved(Dir::South, square(7.0, 0.0, 9.0, 2.0, at)));
                add(from, false, moved(Dir::North, square(7.0, 14.0, 9.0, 16.0, at)));
            }
        }
        for from in [Dir::West, Dir::East] {
            add(from, false, upright(0.0, 0.0, 4.0, 16.0, from, 10.0));
            add(from, false, upright(12.0, 0.0, 16.0, 16.0, from, 10.0));
            for [low, high] in [[12.0, 15.0], [6.0, 9.0]] {
                add(from, false, upright(4.0, low, 12.0, high, from, 9.0));
                add(from, false, moved(Dir::South, upright(0.0, low, 2.0, high, from, 9.0)));
                add(from, false, moved(Dir::North, upright(14.0, low, 16.0, high, from, 9.0)));
            }
        }
        for from in [Dir::North, Dir::South] {
            add(from, true, upright(6.0, 0.0, 10.0, 16.0, from, 16.0));
            add(from, false, upright(6.0, 0.0, 10.0, 16.0, from, 4.0));
            for [low, high] in [[12.0, 15.0], [6.0, 9.0]] {
                add(from, false, upright(7.0, low, 9.0, high, from, 18.0));
            }
        }
        Picture {
            all: true,
            base: false,
            force_base: false,
            uncached: false,
            solid: true,
            overlay: false,
            class: "FenceItemGeometry",
            bent: false,
            quads,
        }
    });
    &FENCE
}

/// A quad with the whole texture `sprite`, or the part of it from `from` to `to`.
fn face(positions: [[f32; 3]; 4], uvs: [[f32; 2]; 4], facing: Dir) -> Face {
    Face {
        positions,
        uvs,
        facing,
        cull: None,
        tint: -1,
        shade: true,
        shaded_as: None,
        light: [0; 2],
        color: None,
        smooth: None,
        sprite: 0,
        translucent: false,
        opaque: false,
    }
}

/// A quad that shows the part `uvs` of the texture `sprite`, facing the way its corners lie.
pub fn whole(positions: [[f32; 3]; 4], uvs: [[f32; 2]; 4], sprite: &str) -> Drawn {
    Drawn { face: face(positions, uvs, light::nearest(light::normal(&positions))), color: 0xFFFF_FFFF, sprite: sprite.to_owned() }
}

/// The paint on a roller: a box around it, 16 by 3 by 3.
pub fn paint(sprite: &str, color: u32) -> Vec<Drawn> {
    const FROM: [f32; 3] = [0.0, 11.0, 6.5];
    const TO: [f32; 3] = [16.0, 14.0, 9.5];
    let side = |facing: Dir| {
        let ([x0, y0, z0], [x1, y1, z1]) = (FROM.map(|v| v / 16.0), TO.map(|v| v / 16.0));
        // From the upper left corner on, against the clock, as the game's `FaceInfo` goes.
        let positions = match facing {
            Dir::Down => [[x0, y0, z1], [x0, y0, z0], [x1, y0, z0], [x1, y0, z1]],
            Dir::Up => [[x0, y1, z0], [x0, y1, z1], [x1, y1, z1], [x1, y1, z0]],
            Dir::North => [[x1, y1, z0], [x1, y0, z0], [x0, y0, z0], [x0, y1, z0]],
            _ => [[x0, y1, z1], [x0, y0, z1], [x1, y0, z1], [x1, y1, z1]],
        };
        let (top, bottom) = (5.0 / 16.0, 8.0 / 16.0);
        let uvs = [[0.0, top], [0.0, bottom], [1.0, bottom], [1.0, top]];
        Drawn { face: face(positions, uvs, facing), color, sprite: sprite.to_owned() }
    };
    [Dir::North, Dir::South, Dir::Up, Dir::Down].map(side).into()
}

/// The windows of a camo applicator, with what it puts in next.
pub fn windows(sprite: &str, color: u32) -> Vec<Drawn> {
    let side = |(quarter, facing): (usize, Dir)| {
        let corners = [[-2.5, 4.5], [-2.5, -0.5], [2.5, -0.5], [2.5, 4.5]];
        let positions = corners.map(|[x, y]: [f32; 2]| {
            let (mut x, mut z) = (x, 3.55);
            for _ in 0..quarter {
                (x, z) = (z, -x);
            }
            [x, y, z].map(|v| 0.5 + v / 16.0)
        });
        let uvs = [[0.0, 0.0], [0.0, 1.0], [1.0, 1.0], [1.0, 0.0]];
        Drawn { face: face(positions, uvs, facing), color, sprite: sprite.to_owned() }
    };
    [Dir::South, Dir::East, Dir::North, Dir::West].into_iter().enumerate().map(side).collect()
}

/// `BlockTintSource.colorAsTerrainParticle` on the plains, of the first colour `state` has.
pub fn crumb_color(state: BlockState) -> u32 {
    const WHITE: u32 = 0xFFFF_FFFF;
    let Some((game, _)) = game::game() else { return WHITE };
    match game.tint(game.number(state), 0) {
        Some(Tint::Fixed(color)) => 0xFF00_0000 | color,
        Some(Tint::Foliage) => 0xFF77_AB2F,
        Some(Tint::DryFoliage) => 0xFFA3_7546,
        Some(Tint::Water) => 0xFF3F_76E4,
        // Only a grass block can be in a frame, and its crumbs have none.
        Some(Tint::Grass) | None => WHITE,
    }
}

/// Finds one of the parts an item keeps.
pub fn part<'a>(parts: &'a Compound, name: &str) -> Option<&'a Tag> {
    parts.get(&name.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corners_go_against_the_clock() {
        for drawn in paint("", 0).into_iter().chain(windows("", 0)) {
            let normal = light::normal(&drawn.face.positions);
            assert_eq!(light::nearest(normal), drawn.face.facing, "{:?}", drawn.face.positions);
        }
    }

    #[test]
    fn what_is_always_covered_is_there() {
        assert!(ALWAYS_COVERED.iter().all(|id| tables().block(id).is_some()));
    }

    #[test]
    fn nearly_every_block_has_a_state_for_its_item() {
        assert_eq!(tables().blocks.iter().filter(|block| block.item_state.is_some()).count(), 207);
    }
}
