//! A model as the game draws it: `cache/model` of the original.
use crate::resources::Id;
use std::collections::HashMap;

/// One corner: its place in blocks and its place on the texture, 0 to 1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vertex {
    pub pos: [f32; 3],
    pub uv: [f32; 2],
}

/// The side of a cube a face was made for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Down,
    Up,
    North,
    South,
    West,
    East,
}

impl Side {
    pub(crate) fn named(name: &str) -> Option<Self> {
        Some(match name {
            "down" => Self::Down,
            "up" => Self::Up,
            "north" => Self::North,
            "south" => Self::South,
            "west" => Self::West,
            "east" => Self::East,
            _ => return None,
        })
    }
    pub fn normal(self) -> [f32; 3] {
        match self {
            Self::Down => [0.0, -1.0, 0.0],
            Self::Up => [0.0, 1.0, 0.0],
            Self::North => [0.0, 0.0, -1.0],
            Self::South => [0.0, 0.0, 1.0],
            Self::West => [-1.0, 0.0, 0.0],
            Self::East => [1.0, 0.0, 0.0],
        }
    }
    /// 0 for x, 1 for y, 2 for z.
    pub(crate) fn axis(self) -> usize {
        match self {
            Self::West | Self::East => 0,
            Self::Down | Self::Up => 1,
            Self::North | Self::South => 2,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quad {
    pub corners: [Vertex; 4],
    pub normal: [f32; 3],
    pub side: Side,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Cube {
    /// West, east, north, south, up, down, without the faces that aren't there.
    pub quads: Vec<Quad>,
    /// In pixels.
    pub pivot: [f64; 3],
    /// In radians.
    pub rotation: [f64; 3],
    pub size: [f64; 3],
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Bone {
    pub name: String,
    pub parent: Option<usize>,
    pub children: Vec<usize>,
    pub cubes: Vec<Cube>,
    /// Places in `Model::locators`.
    pub locators: Vec<usize>,
    /// In pixels.
    pub pivot: [f32; 3],
    /// In radians.
    pub rotation: [f32; 3],
}

/// A named place on a bone.
#[derive(Clone, Debug, PartialEq)]
pub struct Locator {
    pub bone: usize,
    pub name: String,
    pub offset: [f32; 3],
    pub rotation: [f32; 3],
}

#[derive(Clone, Debug, PartialEq)]
pub struct Properties {
    pub identifier: String,
    pub visible_bounds_width: Option<f32>,
    pub visible_bounds_height: Option<f32>,
    pub visible_bounds_offset: Option<[f64; 3]>,
    pub texture_width: i32,
    pub texture_height: i32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Model {
    pub id: Id,
    /// A bone always comes before its children.
    pub bones: Vec<Bone>,
    /// The bones without a parent.
    pub roots: Vec<usize>,
    pub locators: Vec<Locator>,
    pub properties: Properties,
    pub(crate) bone_names: HashMap<String, usize>,
    pub(crate) locator_names: HashMap<String, usize>,
    missing: bool,
}

impl Model {
    pub(crate) fn new(
        id: Id,
        bones: Vec<Bone>,
        roots: Vec<usize>,
        locators: Vec<Locator>,
        locator_names: HashMap<String, usize>,
        properties: Properties,
    ) -> Self {
        // Of two bones with one name, the last one counts.
        let bone_names = bones.iter().enumerate().map(|(i, b)| (b.name.clone(), i)).collect();
        Self { id, bones, roots, locators, properties, bone_names, locator_names, missing: false }
    }

    pub fn bone(&self, name: &str) -> Option<usize> {
        self.bone_names.get(name).copied()
    }
    pub fn locator(&self, name: &str) -> Option<&Locator> {
        self.locator_names.get(name).map(|i| &self.locators[*i])
    }
    /// Is this the block that stands in for a model that isn't there?
    pub fn is_missing(&self) -> bool {
        self.missing
    }

    /// The stand-in for a model that isn't there. All six faces lie in the same place, the west side, as in the original.
    pub fn missing() -> Self {
        let corner = |y: f32, z: f32, u: f32, v: f32| Vertex { pos: [-0.5, y, z], uv: [u, v] };
        let corners = [corner(1.0, 0.5, 1.0, 0.0), corner(1.0, -0.5, 0.0, 0.0), corner(0.0, -0.5, 0.0, 1.0), corner(0.0, 0.5, 1.0, 1.0)];
        let sides = [Side::West, Side::East, Side::North, Side::South, Side::Up, Side::Down];
        let quads = sides.map(|side| Quad { corners, normal: side.normal(), side }).to_vec();
        let cube = Cube { quads, pivot: [0.0; 3], rotation: [0.0; 3], size: [16.0; 3] };
        let properties = Properties {
            identifier: "geometry.unknown".to_owned(),
            visible_bounds_width: Some(2.5),
            visible_bounds_height: Some(2.5),
            visible_bounds_offset: Some([0.0, 0.75, 0.0]),
            texture_width: 16,
            texture_height: 16,
        };
        let bone = Bone { name: "Main".to_owned(), cubes: vec![cube], ..Bone::default() };
        let id = Id::new("geckolib", "internal/missingno");
        Self { missing: true, ..Self::new(id, vec![bone], vec![0], Vec::new(), HashMap::new(), properties) }
    }
}
