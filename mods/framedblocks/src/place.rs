//! Which way a block is put down: the original's `getStateForPlacement` of every block, with its `PlacementStateBuilder`,
//! `ExtPlacementStateBuilder` and `DirUtils`. A block that isn't here is put down like the block of the game it is made like.
use crate::choose;
use crate::cut::Dir;
use crate::states;
use crate::tables::{Block, State, tables};
use std::sync::RwLock;

use mod_api::{
    BlockMetadata, BlockState, CanSurviveEvent, FluidState, LevelHost, LevelTicksHost, PlacementContext, PlacementSource, UpdateShapeEvent, WorldgenHost,
};

/// What the block is put against, by whom.
pub struct At<'a> {
    /// Nothing is around it in a test.
    pub around: Option<&'a dyn LevelHost>,
    pub pos: [i32; 3],
    /// The clicked side.
    pub side: Dir,
    pub hit: [f64; 3],
    pub yaw: f32,
    /// Where somebody looks to, or the way a dispenser faces.
    pub looks: Dir,
    pub sneaks: bool,
    /// In still water.
    pub water: bool,
    /// In the place of the clicked block, and not beside it.
    pub replaces: bool,
}

/// `Direction.fromYRot`.
pub fn by_yaw(yaw: f32) -> Dir {
    [Dir::South, Dir::West, Dir::North, Dir::East][((f64::from(yaw) / 90.0 + 0.5).floor() as i64 & 3) as usize]
}

/// `RotationSegment.convertToSegment`.
fn sixteenth(degrees: f32) -> i32 {
    ((f64::from(degrees * (16.0 / 360.0)) + 0.5).floor() as i64 & 15) as i32
}

impl Dir {
    fn is_y(self) -> bool {
        self.axis() == 1
    }
    /// `getClockWise` and `getCounterClockWise`, seen from above.
    pub fn clockwise(self) -> Self {
        match self {
            Self::North => Self::East,
            Self::East => Self::South,
            Self::South => Self::West,
            Self::West => Self::North,
            other => other,
        }
    }
    pub fn counterclockwise(self) -> Self {
        self.clockwise().opposite()
    }
}

/// The original's `HorizontalRotation`, in the order it turns clockwise.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Turn {
    Up,
    Right,
    Down,
    Left,
}

impl Turn {
    pub fn quarter(self, times: usize) -> Self {
        [Self::Up, Self::Right, Self::Down, Self::Left][(self as usize + times) % 4]
    }
    fn name(self) -> &'static str {
        ["up", "right", "down", "left"][self as usize]
    }
    pub fn by_name(name: &str) -> Option<Self> {
        [Self::Up, Self::Right, Self::Down, Self::Left].into_iter().find(|turn| turn.name() == name)
    }
    /// `withFacing`: the way it points on a block that faces `facing`.
    pub fn with_facing(self, facing: Dir) -> Dir {
        match self {
            Self::Up => Dir::Up,
            Self::Down => Dir::Down,
            Self::Right => facing.clockwise(),
            Self::Left => facing.counterclockwise(),
        }
    }
    /// `fromDirection`: the way from a block that faces `facing` to its side `to`.
    fn towards(facing: Dir, to: Dir) -> Self {
        match to {
            Dir::Up => Self::Up,
            Dir::Down => Self::Down,
            to if to == facing.clockwise() => Self::Right,
            _ => Self::Left,
        }
    }
}

impl At<'_> {
    /// `MathUtils.fractionInDir`.
    pub fn along(&self, dir: Dir) -> f64 {
        let at = self.hit[dir.axis()];
        let part = at - at.floor();
        if dir.positive() { part } else { 1.0 - part }
    }

    /// `BlockPlaceContext.getNearestLookingDirections`, without up and down.
    fn walls(&self) -> Vec<Dir> {
        let (sin, cos) = self.yaw.to_radians().sin_cos();
        let mut walls = vec![Dir::North, Dir::South, Dir::West, Dir::East];
        let along = |wall: &Dir| wall.normal()[2] as f32 * cos - wall.normal()[0] as f32 * sin;
        walls.sort_by(|a, b| along(b).total_cmp(&along(a)));
        let first = self.side.opposite();
        if !self.replaces && !first.is_y() {
            walls.retain(|wall| *wall != first);
            walls.insert(0, first);
        }
        walls
    }

    /// The clicked point on a wall from its middle: sideways (x or z) and up.
    fn on_wall(&self, side: Dir) -> (f64, f64) {
        (self.along(if side.axis() == 0 { Dir::South } else { Dir::East }) - 0.5, self.along(Dir::Up) - 0.5)
    }

    /// `DirUtils.getDirByCross`: the edge of the clicked side that is nearest.
    pub fn nearest_edge(&self, side: Dir) -> Dir {
        let (flat, other, axes) = if side.is_y() {
            (self.along(Dir::East) - 0.5, self.along(Dir::South) - 0.5, (0, 2))
        } else {
            let (flat, up) = self.on_wall(side);
            (flat, up, (if side.axis() == 0 { 2 } else { 0 }, 1))
        };
        if flat.abs().max(other.abs()) == flat.abs() {
            // Exactly in the middle the original goes the other way on a floor than on a wall.
            let positive = if side.is_y() { flat > 0.0 } else { flat >= 0.0 };
            Dir::on_axis(axes.0, positive)
        } else {
            let positive = if side.is_y() { other > 0.0 } else { other >= 0.0 };
            Dir::on_axis(axes.1, positive)
        }
    }

    /// `DirUtils.isFaceCenter`.
    pub fn in_middle(&self, side: Dir, radius: f64) -> bool {
        (0..3).filter(|axis| *axis != side.axis()).all(|axis| (self.along(Dir::on_axis(axis, true)) - 0.5).abs() <= radius)
    }

    /// `DirUtils.getDirByCorner`: the first edge, clockwise, of the clicked quarter.
    fn corner_edge(&self, side: Dir) -> Dir {
        if side.is_y() {
            let (x, z) = (self.along(Dir::East) - 0.5, self.along(Dir::South) - 0.5);
            return match (z < 0.0, x > 0.0) {
                (true, true) => Dir::East,
                (true, false) => Dir::North,
                (false, true) => Dir::South,
                (false, false) => Dir::West,
            };
        }
        let (across, up) = (self.along(side.clockwise()) - 0.5, self.along(Dir::Up) - 0.5);
        match (up > 0.0, across > 0.0) {
            (true, true) => side.clockwise(),
            (true, false) => Dir::Up,
            (false, true) => Dir::Down,
            (false, false) => side.counterclockwise(),
        }
    }

    /// `HorizontalRotation.fromWallCross`.
    fn wall_cross(&self) -> Turn {
        let (flat, up) = self.on_wall(self.side);
        if flat.abs().max(up.abs()) == flat.abs() {
            let same = (flat < 0.0) == self.side.positive();
            if (self.side.axis() == 0) == same { Turn::Left } else { Turn::Right }
        } else if up < 0.0 {
            Turn::Up
        } else {
            Turn::Down
        }
    }

    /// `HorizontalRotation.fromWallCorner`.
    fn wall_corner(&self) -> Turn {
        let across = self.along(if self.side.axis() == 0 { Dir::South } else { Dir::East });
        let across = if self.side.counterclockwise().positive() { across } else { 1.0 - across };
        match (self.along(Dir::Up) > 0.5, across > 0.5) {
            (true, true) => Turn::Left,
            (true, false) => Turn::Down,
            (false, true) => Turn::Up,
            (false, false) => Turn::Right,
        }
    }

    /// `withCornerOrSideRotation` and the like: which corner of the block that looks at `looks` was clicked, in front or beside it.
    fn corner(&self) -> Turn {
        if self.side == self.looks.opposite() {
            return self.wall_corner();
        }
        let turn = Turn::towards(self.looks, self.side);
        let beyond = self.along(match turn {
            Turn::Up => self.looks.counterclockwise(),
            Turn::Down => self.looks.clockwise(),
            Turn::Right => Dir::Up,
            Turn::Left => Dir::Down,
        }) > 0.5;
        if beyond { turn.quarter(1) } else { turn }
    }

    /// `withHalfOrHorizontalFacing`.
    fn half_or_looks(&self) -> Dir {
        if self.side.is_y() {
            self.looks
        } else if self.along(self.side.counterclockwise()) > 0.5 {
            self.side.opposite().clockwise()
        } else {
            self.side.opposite()
        }
    }

    /// `withHalfFacing`.
    fn half(&self) -> Dir {
        if !self.side.is_y() {
            self.half_or_looks()
        } else if self.along(self.looks.clockwise()) > 0.5 {
            self.looks.clockwise()
        } else {
            self.looks
        }
    }

    /// `withHalfOrQuarterFacing`.
    fn quarter(&self) -> Dir {
        if !self.side.is_y() {
            return self.half_or_looks();
        }
        let dir = if self.along(Dir::South) > 0.5 { Dir::South } else { Dir::North };
        if (self.along(Dir::East) > 0.5) != dir.positive() { dir.clockwise() } else { dir }
    }

    /// `withTargetOrHorizontalFacing`.
    fn wall_or_looks(&self) -> Dir {
        if self.side.is_y() { self.looks } else { self.side.opposite() }
    }

    /// `withTop`.
    fn top(&self) -> bool {
        match self.side {
            Dir::Down => true,
            Dir::Up => false,
            _ => self.along(Dir::Up) >= 0.5,
        }
    }

    /// Up or down when the click is on a floor or ceiling, or on a wall near one.
    fn floor_or_ceiling(&self) -> Option<Dir> {
        if self.side.is_y() {
            Some(self.side)
        } else if self.along(Dir::Up) < 3.0 / 16.0 {
            Some(Dir::Up)
        } else if self.along(Dir::Up) > 13.0 / 16.0 {
            Some(Dir::Down)
        } else {
            None
        }
    }

    fn state(&self, to: Dir) -> Option<BlockState> {
        near(self.around?, self.pos, to)
    }
}

fn near(around: &dyn LevelHost, pos: [i32; 3], to: Dir) -> Option<BlockState> {
    let by = to.normal();
    around.block_state(std::array::from_fn(|i| pos[i] + by[i]))
}

/// One of the mod's blocks and its state.
fn ours(around: &dyn LevelHost, state: BlockState) -> Option<(&'static Block, State)> {
    let (number, state) = states::of(&around.block_states(), state)?;
    Some((&tables().blocks[usize::from(number)], state))
}

pub fn dir(name: &str) -> Dir {
    Dir::ALL.into_iter().find(|dir| dir.name() == name).unwrap_or(Dir::North)
}

fn flag(value: bool) -> &'static str {
    if value { "true" } else { "false" }
}

/// A state that is being set up.
struct Made<'a> {
    block: &'a Block,
    state: State,
}

impl Made<'_> {
    fn set(&mut self, name: &str, value: &str) -> &mut Self {
        self.state = self.block.with(self.state, name, value);
        self
    }
    fn flag(&mut self, name: &str, value: bool) -> &mut Self {
        self.set(name, flag(value))
    }
    fn facing(&mut self, dir: Dir) -> &mut Self {
        self.set("facing", dir.name())
    }

    /// `withCrossOrSideRotation`; `false`: it can't be put there.
    fn cross(&mut self, at: &At) -> bool {
        let turn = if at.side == at.looks.opposite() { at.wall_cross() } else { Turn::towards(at.looks, at.side) };
        self.set("rotation", turn.name());
        at.side != at.looks
    }

    /// `withFront`.
    fn front(&mut self, at: &At) {
        if at.looks.axis() != at.side.axis() {
            self.flag("front", at.along(at.looks) < 0.5);
        }
    }
}

/// How the state `block` is put down with looks. `None`: as the game's own block that it is made like. `Some(None)`: it can't be.
pub fn answer(block: &Block, at: &At) -> Option<Option<State>> {
    let name = block.id.rsplit(':').next()?;
    let name = name.strip_prefix("framed_").unwrap_or(name);
    let mut made = Made { block, state: block.default_state() };
    let right = || at.along(at.looks.clockwise()) > 0.5;
    if name.ends_with("_half_slope") && standing(at) == name.starts_with("vertical_") || name == "half_slope" && !standing(at) {
        return Some(None);
    }
    match name {
        "collapsible_block" | "collapsible_copycat_block" | "horizontal_pane" | "centered_slab" | "double_slab" | "adj_double_slab"
        | "adj_double_copycat_slab" | "cube" | "checkered_cube" | "secret_storage" | "tank" | "one_way_window" | "bookshelf" | "path" => {}

        // Facing where you look.
        "divided_panel_horizontal" | "divided_panel_vertical" | "ladder" | "double_panel" | "framing_saw" | "powered_framing_saw" => {
            made.facing(at.looks);
        }
        "divided_slab" | "masonry_corner_segment" | "slab_edge" | "masonry_corner" => {
            made.facing(at.looks).flag("top", at.top());
        }
        "double_half_slope" => {
            made.facing(at.looks).flag("right", right());
        }
        "half_slope" | "threeway_corner_slope_edge" | "inner_threeway_corner_slope_edge" => {
            made.facing(at.looks).flag("top", at.top()).flag("right", right());
        }
        "centered_panel" => {
            made.facing(if at.looks.axis() == 0 { Dir::East } else { Dir::North });
        }

        // Facing the wall you click.
        "adj_double_panel" | "adj_double_copycat_panel" | "checkered_panel" | "panel" | "compound_slope_slab"
        | "inv_double_slope_slab" => {
            made.facing(at.wall_or_looks());
        }
        "elevated_double_slope_slab" | "elevated_slope_slab" | "stacked_slope_slab" => {
            made.facing(at.wall_or_looks()).flag("top", at.top());
        }
        "double_slope_slab" => {
            made.facing(at.wall_or_looks()).flag("top_half", at.top());
        }
        "slope_slab" | "slope_edge_slab" => {
            made.facing(at.wall_or_looks()).flag("top_half", at.top()).flag("top", at.sneaks);
        }
        "double_half_stairs" | "half_stairs" => {
            made.facing(at.wall_or_looks()).flag("top", at.top()).flag("right", right());
        }
        "half_pillar" | "pillar_socket" | "split_pillar_socket" => {
            made.facing(at.side.opposite());
        }
        "item_frame" | "glowing_item_frame" => {
            made.facing(at.side.opposite());
            if at.around.is_some_and(|around| !stays(around, at.pos, block, made.state)) {
                return Some(None);
            }
        }
        "pyramid_slab" => {
            made.facing(at.side);
        }
        "pyramid" | "elevated_pyramid_slab" | "upper_pyramid_slab" | "stacked_pyramid_slab" => {
            made.facing(at.side).set("pillar", at.around.map_or("none", |around| pillar(around, at.pos, at.side)));
        }

        // Its corner where you click.
        "corner_pillar" => {
            made.facing(at.quarter());
        }
        "slab_corner" => {
            made.facing(at.quarter()).flag("top", at.top());
        }
        "double_threeway_corner_pillar" | "double_threeway_corner" | "flat_elev_double_slope_slab_corner"
        | "flat_elev_inner_double_slope_slab_corner" | "threeway_corner_pillar" | "threeway_corner" | "inner_threeway_corner"
        | "flat_elev_slope_slab_corner" | "flat_elev_inner_slope_slab_corner" | "flat_inv_double_slope_slab_corner"
        | "flat_stacked_slope_slab_corner" | "flat_stacked_inner_slope_slab_corner" | "vertical_double_half_stairs"
        | "vertical_half_stairs" | "sloped_stairs" | "sloped_double_stairs" | "sliced_sloped_stairs_slab"
        | "sliced_sloped_stairs_slope" => {
            made.facing(at.half()).flag("top", at.top());
        }
        "prism_corner" | "inner_prism_corner" | "double_prism_corner" => {
            let odd = at.pos[1] % 2 != 0;
            made.facing(at.half()).flag("top", at.top()).flag("offset", odd == (name == "prism_corner"));
        }
        "flat_double_slope_slab_corner" | "flat_slope_slab_corner" | "flat_inner_slope_slab_corner" => {
            made.facing(at.half()).flag("top_half", at.top()).flag("top", at.sneaks);
        }
        "vertical_double_half_slope" | "vertical_half_slope" => {
            made.facing(at.half_or_looks()).flag("top", at.top());
        }
        "vertical_stairs" | "vertical_double_stairs" | "vertical_divided_stairs" | "vertical_sliced_stairs" => {
            made.facing(at.half());
            if let Some(around) = at.around {
                made.state = upright_stairs(around, at.pos, block, made.state);
            }
            if name == "vertical_sliced_stairs" {
                let to = if at.side.is_y() { at.looks.clockwise() } else { at.side.counterclockwise() };
                made.flag("right", at.along(to) > 0.5);
            }
        }
        "vertical_sloped_stairs" | "vertical_sloped_double_stairs" | "vertical_sliced_sloped_stairs_panel"
        | "vertical_sliced_sloped_stairs_slope" => {
            // Nobody can click a side that looks away. The original gives up there with an error.
            if at.side == at.looks {
                return Some(None);
            }
            made.facing(at.looks).set("rotation", at.corner().name());
        }

        // Slopes: lying, hanging or standing in a corner.
        "slope" | "divided_slope" | "corner_strip" | "double_slope" | "slope_edge" | "elevated_slope_edge"
        | "elevated_double_slope_edge" | "stacked_slope_edge" => {
            let floor = at.floor_or_ceiling();
            let (kind, facing) = match floor {
                Some(Dir::Down) => ("top", at.looks),
                Some(_) => ("bottom", at.looks),
                None => ("horizontal", at.half_or_looks()),
            };
            made.set("type", kind).facing(facing);
            if name.ends_with("_edge") && floor.is_none() && facing != at.looks {
                made.flag("alt_slope", true);
            }
        }
        "corner_slope" | "inner_corner_slope" | "corner_slope_edge" | "inner_corner_slope_edge" | "elevated_corner_slope_edge"
        | "elevated_inner_corner_slope_edge" | "stacked_corner_slope_edge" | "stacked_inner_corner_slope_edge" | "double_corner"
        | "elev_double_corner_slope_edge" | "elev_double_inner_corner_slope_edge" => match at.floor_or_ceiling() {
            Some(floor) => {
                made.set("type", if floor == Dir::Down { "top" } else { "bottom" }).facing(at.half());
            }
            None => {
                let across = at.along(if at.side.axis() == 0 { Dir::South } else { Dir::East });
                let right = (across > 0.5) == at.side.counterclockwise().positive();
                let kind = match (at.along(Dir::Up) > 0.5, right) {
                    (true, true) => "horizontal_top_right",
                    (true, false) => "horizontal_top_left",
                    (false, true) => "horizontal_bottom_right",
                    (false, false) => "horizontal_bottom_left",
                };
                made.set("type", kind).facing(at.looks);
            }
        },

        // Panels, turned to the edge you click.
        "compound_slope_panel" | "extended_slope_panel" | "inv_double_slope_panel" | "stacked_slope_panel" | "extended_double_slope_panel" => {
            if !made.facing(at.looks).cross(at) {
                return Some(None);
            }
        }
        "slope_edge_panel" | "slope_panel" | "double_slope_panel" => {
            if !made.facing(at.looks).cross(at) {
                return Some(None);
            }
            made.front(at);
        }
        _ if name.starts_with("flat_") && name.ends_with("_slope_panel_corner") => {
            if at.side == at.looks {
                return Some(None);
            }
            made.facing(at.looks).set("rotation", at.corner().name());
            if matches!(name, "flat_slope_panel_corner" | "flat_inner_slope_panel_corner" | "flat_double_slope_panel_corner") {
                made.front(at);
            }
        }
        _ if name.ends_with("corner_slope_panel") => {
            // These two are one item; `standing` says which of them it is this time.
            if !standing(at) {
                return Some(None);
            }
            let (away, other) = match name {
                "small_inner_corner_slope_panel" => (true, true),
                "large_inner_corner_slope_panel" => (true, false),
                "large_corner_slope_panel" => (false, true),
                "large_double_corner_slope_panel" => (true, false),
                "ext_inner_corner_slope_panel" | "ext_inner_double_corner_slope_panel" | "stacked_inner_corner_slope_panel" => (true, true),
                "inv_double_corner_slope_panel" | "ext_corner_slope_panel" | "ext_double_corner_slope_panel"
                | "stacked_corner_slope_panel" => (false, true),
                _ => (false, false),
            };
            let facing = if away { at.looks.opposite() } else { at.looks };
            let half = if other { at.looks.opposite() } else { at.looks };
            made.facing(if at.along(half.clockwise()) > 0.5 { facing.clockwise() } else { facing }).flag("top", at.top());
        }
        _ if name.ends_with("corner_slope_panel_w") => {
            if standing(at) {
                return Some(None);
            }
            let inward = matches!(
                name,
                "large_corner_slope_panel_w"
                    | "large_inner_corner_slope_panel_w"
                    | "large_double_corner_slope_panel_w"
                    | "ext_corner_slope_panel_w"
                    | "ext_double_corner_slope_panel_w"
                    | "inv_double_corner_slope_panel_w"
                    | "stacked_corner_slope_panel_w"
            );
            let turn = if inward { at.wall_corner() } else { at.wall_corner().quarter(2) };
            made.facing(at.side.opposite()).set("rotation", turn.name());
        }

        // Boards, tubes, prisms.
        "half_board" | "corner_board" | "inner_corner_board" | "divided_board" | "double_corner_board" => {
            let face = at.side.opposite();
            let edge = if matches!(name, "half_board" | "divided_board") { at.nearest_edge(face) } else { at.corner_edge(face) };
            made.set("facing_dir", &format!("{}_{}", face.name(), edge.name()));
        }
        "board" => {
            made.set("faces", &(1 << at.side.opposite() as u8).to_string());
        }
        "tube" | "pillar" | "post" => {
            made.set("axis", ["x", "y", "z"][at.side.axis()]);
        }
        "corner_tube" => {
            let second = if at.side.is_y() {
                let (ahead, aside) = (at.along(at.looks) - 0.5, at.along(at.looks.clockwise()) - 0.5);
                if ahead.abs().max(aside.abs()) == ahead.abs() {
                    if ahead < 0.0 { at.looks.opposite() } else { at.looks }
                } else if aside < 0.0 {
                    at.looks.counterclockwise()
                } else {
                    at.looks.clockwise()
                }
            } else {
                let ahead = at.side.opposite();
                if at.along(ahead.clockwise()) > 0.5 { ahead.clockwise() } else { ahead.counterclockwise() }
            };
            for (one, two) in [(at.side, second), (second, at.side)] {
                made.set("orientation", &format!("{}_{}", one.name(), two.name()));
            }
        }
        "sloped_prism" | "elevated_inner_sloped_prism" | "elevated_inner_double_sloped_prism" => {
            let to = match at.side.is_y() {
                true if name == "sloped_prism" => at.looks,
                true => at.looks.opposite(),
                false => at.nearest_edge(at.side).opposite(),
            };
            made.set("facing_dir", &format!("{}_{}", at.side.name(), to.name())).flag("alt_slope", at.side.is_y());
        }
        "prism" | "elevated_inner_prism" | "elevated_inner_double_prism" => {
            let axis = if at.side.is_y() {
                at.looks.axis()
            } else {
                let (flat, up) = at.on_wall(at.side);
                if flat.abs().max(up.abs()) == flat.abs() { at.side.clockwise().axis() } else { 1 }
            };
            made.set("facing_axis", &format!("{}_{}", at.side.name(), ["x", "y", "z"][axis])).flag("alt_slope", at.side.is_y());
        }

        // The rest.
        "rail_slope" | "powered_rail_slope" | "activator_rail_slope" | "detector_rail_slope" | "fancy_rail_slope"
        | "fancy_powered_rail_slope" | "fancy_activator_rail_slope" | "fancy_detector_rail_slope" => {
            made.set("shape", &format!("ascending_{}", at.looks.name()));
        }
        "checkered_cube_segment" => {
            made.flag("second", at.looks.axis() == 0);
        }
        "checkered_panel_segment" => {
            made.facing(at.wall_or_looks()).flag("second", at.looks.axis() == 0);
        }
        "checkered_slab_segment" => {
            made.flag("top", at.top()).flag("second", at.looks.axis() == 0);
        }
        "checkered_slab" | "slab" => {
            made.flag("top", at.top());
        }
        "mini_cube" => {
            made.set("rotation", &sixteenth(at.yaw + 180.0).to_string()).flag("top", at.top());
        }
        "banner" => {
            made.set("rotation", &sixteenth(at.yaw + 180.0).to_string());
        }
        // The first wall that holds it, of those it can be on, from what the player looks at.
        "wall_banner" => {
            let walls = at.walls().into_iter().map(|wall| block.with(block.default_state(), "facing", wall.opposite().name()));
            let holds = |state: &State| at.around.is_none_or(|around| stays(around, at.pos, block, *state));
            return Some(walls.into_iter().find(holds));
        }
        "layered_cube" => {
            made.facing(at.side);
        }
        "flower_pot" => {
            // Hangs only with the mod Amendments, which isn't there.
        }
        "gate" | "iron_gate" => {
            let powered = at.around.and_then(|around| around.try_has_neighbor_signal(at.pos)).unwrap_or(false);
            made.facing(at.looks).set("hinge", hinge(at, block)).flag("powered", powered).flag("open", powered);
        }
        "chest" => chest(at, &mut made),
        "lattice_block" | "thick_lattice" => {
            if let Some(around) = at.around {
                for (axis, at_axis) in LATTICE {
                    let joined = [false, true].into_iter().map(|high| Dir::on_axis(axis, high)).any(|to| joins(around, at.pos, block, to));
                    made.flag(at_axis, joined);
                }
            }
        }
        "double_stairs" => {
            let half = match at.side {
                Dir::Up => "bottom",
                Dir::Down => "top",
                _ if at.along(Dir::Up) > 0.5 => "top",
                _ => "bottom",
            };
            made.facing(at.looks).set("half", half);
            if let Some(around) = at.around {
                let shape = stairs_shape(around, at.pos, at.looks, half);
                made.set("shape", shape);
            }
        }
        _ => return None,
    }
    made.flag("waterlogged", at.water);
    Some(Some(made.state))
}

/// `VerticalAndWallBlockItem`: on a floor or ceiling its item is one block, on a wall another.
fn standing(at: &At) -> bool {
    at.side.is_y()
}

/// The names of the lattice's three axes. The second is spelled like this in the original.
const LATTICE: [(usize, &str); 3] = [(0, "x_axis"), (1, "y_asix"), (2, "z_axis")];

/// `FramedGateBlock.getHinge`.
fn hinge(at: &At, block: &Block) -> &'static str {
    let near = [at.looks.counterclockwise(), at.looks.clockwise()].map(|to| {
        let Some((around, state)) = at.around.zip(at.state(to)) else { return (false, false) };
        let by = to.normal();
        let whole = around.collision_shape(std::array::from_fn(|i| at.pos[i] + by[i]));
        let same = ours(around, state).is_some_and(|(other, _)| other.id == block.id);
        (same, whole.is_some_and(|boxes| boxes == [[0.0, 0.0, 0.0, 1.0, 1.0, 1.0]]))
    });
    let [(left_same, left_full), (right_same, right_full)] = near;
    if left_same || right_full {
        return "right";
    }
    if right_same || left_full {
        return "left";
    }
    let across = at.along(if at.looks.axis() == 0 { Dir::South } else { Dir::East });
    let across = if at.looks.counterclockwise().positive() { 1.0 - across } else { across };
    if across > 0.5 { "right" } else { "left" }
}

/// `FramedChestBlock.getStateForPlacement`.
fn chest(at: &At, made: &mut Made) {
    let single = |to: Dir| {
        let (block, state) = ours(at.around?, at.state(to)?)?;
        (block.id == made.block.id && block.get(state, "type") == Some("single")).then(|| dir(block.get(state, "facing").unwrap_or_default()))
    };
    let mut facing = at.looks.opposite();
    let mut kind = "single";
    if !at.side.is_y()
        && at.sneaks
        && let Some(other) = single(at.side.opposite())
        && other.axis() != at.side.axis()
    {
        facing = other;
        kind = if other.counterclockwise() == at.side.opposite() { "right" } else { "left" };
    }
    if kind == "single" && !at.sneaks {
        if single(facing.clockwise()) == Some(facing) {
            kind = "left";
        } else if single(facing.counterclockwise()) == Some(facing) {
            kind = "right";
        }
    }
    made.facing(facing).set("type", kind);
}

fn property<'a>(around: &'a dyn LevelHost, state: BlockState, name: &str) -> Option<&'a str> {
    around.state_property(state, name)
}

pub fn tagged(around: &dyn LevelHost, state: BlockState, tag: &str) -> bool {
    crate::entity::block_in_tag(state.block(), tag).or_else(|| around.block_in_tag(state.block(), tag)) == Some(true)
}

/// `FramedConnectingPyramidBlock.computeConnection`.
fn pillar(around: &dyn LevelHost, pos: [i32; 3], to: Dir) -> &'static str {
    let Some(state) = near(around, pos, to) else { return "none" };
    if let Some((block, own)) = ours(around, state) {
        let get = |name| block.get(own, name).unwrap_or_default();
        let along = |kind| if get("axis") == ["x", "y", "z"][to.axis()] { kind } else { "none" };
        let lattice = |kind| if block.is(own, LATTICE[to.axis()].1) { kind } else { "none" };
        match block.id {
            "framedblocks:framed_pillar" => return along("pillar"),
            "framedblocks:framed_post" => return along("post"),
            "framedblocks:framed_half_pillar" => return if get("facing") == to.opposite().name() { "pillar" } else { "none" },
            "framedblocks:framed_lattice_block" => return lattice("post"),
            "framedblocks:framed_thick_lattice" => return lattice("pillar"),
            _ => {}
        }
    }
    if to.is_y() {
        if tagged(around, state, "minecraft:fences") {
            return "post";
        }
        if tagged(around, state, "minecraft:walls") && property(around, state, "up") == Some("true") {
            return "pillar";
        }
    }
    "none"
}

/// `FramedLatticeBlock.canConnectTo`.
fn joins(around: &dyn LevelHost, pos: [i32; 3], lattice: &Block, to: Dir) -> bool {
    near(around, pos, to).is_some_and(|state| joins_with(around, lattice, state, to))
}

fn joins_with(around: &dyn LevelHost, lattice: &Block, state: BlockState, to: Dir) -> bool {
    let thick = lattice.id == "framedblocks:framed_thick_lattice";
    if let Some((block, own)) = ours(around, state) {
        let along = || block.get(own, "axis") == Some(["x", "y", "z"][to.axis()]);
        let faces = || block.get(own, "facing") == Some(to.opposite().name());
        match block.id {
            id if id == lattice.id => return true,
            "framedblocks:framed_post" if !thick => return along(),
            "framedblocks:framed_pillar" if thick => return along(),
            "framedblocks:framed_half_pillar" if thick => return faces(),
            "framedblocks:framed_pyramid" | "framedblocks:framed_elevated_pyramid_slab" | "framedblocks:framed_upper_pyramid_slab"
            | "framedblocks:framed_stacked_pyramid_slab" => return faces(),
            _ => {}
        }
    }
    if thick {
        let up = property(around, state, "up");
        up.is_some() && tagged(around, state, "minecraft:walls") && (to == Dir::Down || (to == Dir::Up && up == Some("true")))
    } else {
        to.is_y() && tagged(around, state, "minecraft:fences")
    }
}

/// The way a stair of any mod faces, and its half; `None` for any other block.
fn stair(around: &dyn LevelHost, state: BlockState) -> Option<(Dir, &str)> {
    let shape = property(around, state, "shape")?;
    let half = property(around, state, "half")?;
    ["straight", "inner_left", "inner_right", "outer_left", "outer_right"]
        .contains(&shape)
        .then(|| Some((dir(property(around, state, "facing")?), half)))?
}

/// The game's `StairBlock.getStairsShape`.
fn stairs_shape(around: &dyn LevelHost, pos: [i32; 3], facing: Dir, half: &str) -> &'static str {
    let at = |to: Dir| near(around, pos, to).and_then(|state| stair(around, state));
    // `canTakeShape`.
    let free = |to: Dir| at(to) != Some((facing, half));
    if let Some((behind, other)) = at(facing)
        && other == half
        && behind.axis() != facing.axis()
        && free(behind.opposite())
    {
        return if behind == facing.counterclockwise() { "outer_left" } else { "outer_right" };
    }
    if let Some((before, other)) = at(facing.opposite())
        && other == half
        && before.axis() != facing.axis()
        && free(before)
    {
        return if before == facing.counterclockwise() { "inner_left" } else { "inner_right" };
    }
    "straight"
}

/// `FramedVerticalStairsBlock.getStateFromContext`: upright stairs run on into the stairs they meet.
fn upright_stairs(around: &dyn LevelHost, pos: [i32; 3], block: &Block, state: State) -> State {
    if block.is(state, "locked") {
        return state;
    }
    let facing = dir(block.get(state, "facing").unwrap_or_default());
    // Whether the block over there makes a corner at the top, and one at the bottom.
    let corner = |to: Dir, faces: Dir, right: bool| -> Option<(bool, bool)> {
        let state = near(around, pos, to)?;
        let top = if let Some((dir, half)) = stair(around, state) {
            (dir == faces).then_some(half == "top")
        } else {
            let (other, own) = ours(around, state)?;
            if other.id != "framedblocks:framed_half_stairs" {
                return None;
            }
            (dir(other.get(own, "facing")?) == faces && other.is(own, "right") == right).then(|| other.is(own, "top"))
        };
        Some(top.map_or((false, false), |top| (!top, top)))
    };
    let left = facing.counterclockwise();
    let (front, side) = (corner(facing, left, false), corner(left, facing, true));
    let upright = |to: Dir| {
        near(around, pos, to).and_then(|state| ours(around, state)).is_some_and(|(other, _)| {
            matches!(
                other.id.strip_prefix("framedblocks:framed_vertical_"),
                Some("stairs" | "double_stairs" | "divided_stairs" | "sliced_stairs")
            )
        })
    };
    let (front, side) = (front.unwrap_or_default(), side.unwrap_or_default());
    let kind = if (front.0 || side.0) && !upright(Dir::Up) {
        match (front.0, side.0) {
            (true, false) => "top_fwd",
            (false, _) => "top_ccw",
            _ => "top_both",
        }
    } else if (front.1 || side.1) && !upright(Dir::Down) {
        match (front.1, side.1) {
            (true, false) => "bottom_fwd",
            (false, _) => "bottom_ccw",
            _ => "bottom_both",
        }
    } else {
        "vertical"
    };
    block.with(state, "type", kind)
}

/// `canSurvive` of the blocks that have a rule of their own.
/// What says of a state of any block whether it is solid (`BlockState.isSolid`): `src/game/looks.rs`.
static SOLID: RwLock<Option<Box<dyn Fn(BlockState) -> bool + Send + Sync>>> = RwLock::new(None);

pub fn set_solid(solid: impl Fn(BlockState) -> bool + Send + Sync + 'static) {
    *SOLID.write().unwrap_or_else(|e| e.into_inner()) = Some(Box::new(solid));
}

fn is_solid(around: &dyn LevelHost, state: BlockState) -> bool {
    if states::known(state).is_some() {
        return tagged(around, state, "minecraft:blocks_motion_no_leaves");
    }
    SOLID.read().unwrap_or_else(|e| e.into_inner()).as_ref().is_some_and(|solid| solid(state))
}

/// `AbstractFramedBannerBlock.getAttachDir`.
fn holds_banner(block: &Block, state: State) -> Dir {
    block.get(state, "facing").map_or(Dir::Down, |facing| dir(facing).opposite())
}

pub fn stays(around: &dyn LevelHost, pos: [i32; 3], block: &Block, state: State) -> bool {
    let to = match block.id {
        "framedblocks:framed_banner" | "framedblocks:framed_wall_banner" => {
            let by = holds_banner(block, state).normal();
            let against = std::array::from_fn(|i| pos[i] + by[i]);
            return around.block_state(against).is_some_and(|state| is_solid(around, state));
        }
        "framedblocks:framed_item_frame" | "framedblocks:framed_glowing_item_frame" => dir(block.get(state, "facing").unwrap_or_default()),
        // Hangs only with the mod Amendments, which isn't there.
        "framedblocks:framed_flower_pot" => return !block.is(state, "hanging"),
        _ => return true,
    };
    let by = to.normal();
    let against = std::array::from_fn(|i| pos[i] + by[i]);
    around.face_sturdy(against, mod_api::BlockFace::Up, mod_api::SupportType::Rigid) == Some(true)
}

/// What the neighbour at `side` changes: the blocks with an `updateShape` of their own. `Some(None)` is a block that falls off,
/// `None` leaves it to the game.
pub fn moved(around: &dyn LevelHost, pos: [i32; 3], block: &Block, state: State, side: Dir, neighbour: BlockState) -> Option<Option<State>> {
    if block.is(state, "locked") {
        return Some(Some(state));
    }
    Some(Some(match block.id.strip_prefix("framedblocks:framed_")? {
        "item_frame" | "glowing_item_frame" => {
            if stays(around, pos, block, state) {
                return None;
            }
            return Some(None);
        }
        "banner" | "wall_banner" => {
            if side != holds_banner(block, state) || stays(around, pos, block, state) {
                return None;
            }
            return Some(None);
        }
        "flower_pot" => {
            if side != Dir::Up || stays(around, pos, block, state) {
                return None;
            }
            return Some(None);
        }
        "lattice_block" | "thick_lattice" => {
            let joined = joins_with(around, block, neighbour, side) || joins(around, pos, block, side.opposite());
            block.with(state, LATTICE[side.axis()].1, if joined { "true" } else { "false" })
        }
        "pyramid" | "elevated_pyramid_slab" | "upper_pyramid_slab" | "stacked_pyramid_slab" => {
            if block.get(state, "facing") != Some(side.name()) {
                return None;
            }
            block.with(state, "pillar", pillar(around, pos, side))
        }
        "vertical_stairs" | "vertical_double_stairs" | "vertical_divided_stairs" | "vertical_sliced_stairs" => {
            let facing = dir(block.get(state, "facing")?);
            if side == facing.opposite() || side == facing.clockwise() {
                return None;
            }
            upright_stairs(around, pos, block, state)
        }
        // The other half tells how the door stands, and nothing of what is in it.
        "door" | "iron_door" => {
            let half = block.get(state, "half")?;
            if side != if half == "lower" { Dir::Up } else { Dir::Down } {
                return None;
            }
            let (_, other) = ours(around, neighbour).filter(|(other, own)| other.id == block.id && other.get(*own, "half") != Some(half))?;
            ["facing", "hinge", "open", "powered"]
                .into_iter()
                .fold(state, |state, name| block.with(state, name, block.get(other, name).unwrap_or_default()))
        }
        "chest" => {
            let kind = block.get(state, "type")?;
            // `getConnectionDirection`: where the other half is.
            let towards = |state| {
                let facing = dir(block.get(state, "facing").unwrap_or_default());
                match block.get(state, "type") {
                    Some("left") => Some(facing.clockwise()),
                    Some("right") => Some(facing.counterclockwise()),
                    _ => None,
                }
            };
            let other = ours(around, neighbour).filter(|(other, _)| other.id == block.id && !side.is_y());
            if let Some((_, other)) = other {
                let joined = kind == "single"
                    && block.get(state, "facing") == block.get(other, "facing")
                    && towards(other) == Some(side.opposite());
                if !joined {
                    return None;
                }
                block.with(state, "type", if block.get(other, "type") == Some("left") { "right" } else { "left" })
            } else if towards(state) == Some(side) {
                block.with(state, "type", "single")
            } else {
                return None;
            }
        }
        _ => return None,
    }))
}

/// Which of our blocks a state is, and its own state, for where only new land is made.
pub fn own(context: &dyn WorldgenHost, state: BlockState) -> Option<(u16, State)> {
    let number = states::number(state.block())?;
    let block = &tables().blocks[usize::from(number)];
    let own = block.properties.iter().fold(block.default_state(), |own, property| {
        context.state_property(state, property.name).map_or(own, |value| block.with(own, property.name, &value))
    });
    Some((number, own))
}

/// The states the game asks for when it turns or mirrors a building with the block in it. `turn` is as in [`Block::turned`].
pub fn turned(context: &dyn WorldgenHost, state: BlockState, turn: usize) -> Option<BlockState> {
    let (number, own) = own(context, state)?;
    let block = &tables().blocks[usize::from(number)];
    let to = block.turned(own, turn);
    (0..block.properties.len()).filter(|&at| block.value(own, at) != block.value(to, at)).try_fold(state, |state, at| {
        let property = &block.properties[at];
        context.state_with_property(state, property.name, property.values[usize::from(block.value(to, at))])
    })
}

/// [`moved`] in the game's own states.
pub fn update(level: &mut dyn LevelTicksHost, event: &UpdateShapeEvent) -> Option<BlockState> {
    let pos = [event.pos.x, event.pos.y, event.pos.z];
    let (number, own) = states::of(&level.block_states(), event.state)?;
    let block = &tables().blocks[usize::from(number)];
    let new = moved(&*level, pos, block, own, Dir::ALL[event.direction as usize], event.neighbour)?;
    if block.is(own, "waterlogged") {
        level.schedule_fluid_tick(pos, "minecraft:water", 5);
    }
    match new {
        // Only what changed, so that nothing Horizon's block has more gets lost.
        Some(new) if new == own => Some(event.state),
        Some(new) => states::made(&level.block_states() as &dyn BlockMetadata, number, new),
        None => level.block_state_id("minecraft:air"),
    }
}

/// `canSurvive`, for [`stays`].
pub fn survives(around: &dyn LevelHost, event: &CanSurviveEvent) -> Option<bool> {
    let (number, own) = states::of(&around.block_states(), event.state)?;
    let block = &tables().blocks[usize::from(number)];
    let kind = block.id.strip_prefix("framedblocks:framed_")?;
    (kind.ends_with("item_frame") || kind.ends_with("banner") || kind.contains("rail_slope") || kind == "flower_pot").then(|| stays(around, [event.pos.x, event.pos.y, event.pos.z], block, own))
}

/// The state `made` gets when somebody puts it down; as [`answer`].
pub fn put(around: &dyn LevelHost, state: BlockState, context: &PlacementContext, fluid: &FluidState) -> Option<Option<BlockState>> {
    let (number, _) = states::of(&around.block_states(), state)?;
    if let Some((chosen, own)) = choose::chosen(around, context, states::is_water(fluid)) {
        let blocks = around.block_states();
        return Some(if chosen == number { states::made(&blocks as &dyn BlockMetadata, number, own) } else { None });
    }
    let yaw = context.yaw;
    let looks = match context.placer() {
        PlacementSource::Directional { direction } => match direction as usize {
            0 | 1 => Dir::North,
            other => Dir::ALL[other],
        },
        _ => by_yaw(yaw),
    };
    let at = At {
        around: Some(around),
        pos: [context.pos.x, context.pos.y, context.pos.z],
        side: Dir::ALL[context.face as usize],
        hit: context.hit,
        yaw,
        looks,
        sneaks: context.sneaking,
        water: states::is_water(fluid),
        replaces: context.replace_clicked,
    };
    let own = answer(&tables().blocks[usize::from(number)], &at)?;
    let blocks = around.block_states();
    Some(own.and_then(|own| states::made(&blocks as &dyn BlockMetadata, number, own)))
}

#[cfg(test)]
#[path = "place_tests.rs"]
mod tests;
