//! Reads a model file: `loading/definition/geometry` of the original.
use crate::java_order::java_order;
use crate::json::{Json, Result};
use crate::math::DEG_TO_RAD;
use crate::model::{Bone, Cube, Locator, Model, Properties, Quad, Side, Vertex};
use crate::resources::Id;
use crate::said::say;
use std::collections::{HashMap, HashSet};

const FORMATS: [&str; 10] =
    ["1.12.0", "1.14.0", "1.16.0", "1.19.30", "1.21.0", "V_1_12_0", "V_1_14_0", "V_1_16_0", "V_1_19_30", "V_1_21_0"];

/// `Math.toRadians`.
fn to_radians(degrees: f64) -> f64 {
    degrees * 0.017453292519943295
}

/// Only the first model of a file counts, but a mistake in any of them is a mistake in the file.
pub fn read(id: &Id, json: &Json) -> Result<Model> {
    json.object()?;
    let version = json.need_string("format_version")?;
    json.bool_at("debug")?;
    let mut drafts = Vec::new();
    for definition in json.array_at("minecraft:geometry")?.unwrap_or_default() {
        drafts.push(unless_null(definition, Definition::read)?);
    }
    let first = drafts.into_iter().next().ok_or("No geometry definitions found in model file!")?.ok_or("null")?;
    if !FORMATS.contains(&version.as_str()) {
        say!("{id}: Unknown geo model format version: '{version}'. This may not work correctly");
    }
    first.bake(id)
}

fn unless_null<T>(json: &Json, read: impl Fn(&Json) -> Result<T>) -> Result<Option<T>> {
    if *json == Json::Null { Ok(None) } else { read(json).map(Some) }
}

/// `JsonUtil.jsonToVec3` of a list.
fn numbers(items: &[Json]) -> Result<[f64; 3]> {
    let mut all = Vec::with_capacity(items.len());
    for item in items {
        all.push(item.as_double()?);
    }
    match all.as_slice() {
        [x, y, z, ..] if *x == 0.0 && *y == 0.0 && *z == 0.0 => Ok([0.0; 3]),
        [x, y, z, ..] => Ok([*x, *y, *z]),
        _ => Err(format!("Index {} out of bounds for length {}", all.len(), all.len())),
    }
}
fn numbers_at(json: &Json, key: &str) -> Result<Option<[f64; 3]>> {
    json.array_at(key)?.map(numbers).transpose().map_err(|e| format!("{key}: {e}"))
}
/// `JsonUtil.jsonToVec3` of anything.
fn point(json: &Json) -> Result<()> {
    match json {
        Json::Array(items) => numbers(items).map(drop),
        Json::Object(_) => {
            for key in ["x", "y", "z"] {
                if !matches!(json.get(key), Some(Json::Number(_))) {
                    return Err(format!("Json object input must have x, y, and z properties to parse into a Vec3: {json}"));
                }
            }
            Ok(())
        }
        _ => Err(format!("Json input must be an array or object to parse into a Vec3: {json}")),
    }
}

struct Definition {
    properties: Option<Properties>,
    bones: Vec<Option<BoneDraft>>,
}

struct BoneDraft {
    name: String,
    parent: Option<String>,
    pivot: [f64; 3],
    rotation: [f64; 3],
    mirror: Option<bool>,
    inflate: Option<f32>,
    cubes: Vec<Option<CubeDraft>>,
    locators: Vec<(String, Option<[[f64; 3]; 2]>)>,
}

struct CubeDraft {
    origin: Option<[f64; 3]>,
    size: [f64; 3],
    rotation: Option<[f64; 3]>,
    pivot: [f64; 3],
    inflate: Option<f32>,
    mirror: Option<bool>,
    uv: Option<Uv>,
}

enum Uv {
    /// One place on the texture for the whole cube, laid out as a box.
    Box([f64; 2]),
    Faces(Vec<(Side, Option<Face>)>),
}

struct Face {
    uv: Option<[f64; 2]>,
    size: Option<[f64; 2]>,
    /// Quarter turns.
    turns: usize,
}

fn pair(json: &Json) -> Result<[f64; 2]> {
    match json.array()? {
        [u, v, ..] => Ok([u.as_double()?, v.as_double()?]),
        items => Err(format!("Index {} out of bounds for length {}", items.len(), items.len())),
    }
}

fn properties(json: &Json) -> Result<Properties> {
    json.object()?;
    let identifier = json.string_at("identifier")?;
    let read = Properties {
        visible_bounds_width: json.float_at("visible_bounds_width")?,
        visible_bounds_height: json.float_at("visible_bounds_height")?,
        visible_bounds_offset: numbers_at(json, "visible_bounds_offset")?,
        texture_width: json.int_at("texture_width")?.unwrap_or(16),
        texture_height: json.int_at("texture_height")?.unwrap_or(16),
        identifier: identifier.unwrap_or_default(),
    };
    if json.get("texture_width").is_none() || json.get("texture_height").is_none() {
        say!("GeckoLib model {} does not have texture dimensions specified, likely an invalid geometry json!", read.identifier);
    }
    Ok(read)
}

impl Definition {
    fn read(json: &Json) -> Result<Self> {
        json.object()?;
        let properties = json.value_at("description").map(properties).transpose()?;
        json.string_at("cape")?;
        let mut bones = Vec::new();
        for bone in json.array_at("bones")?.unwrap_or_default() {
            bones.push(unless_null(bone, BoneDraft::read)?);
        }
        if json.get("description").is_none() {
            say!("No geometry description found in model file, likely an invalid geometry json!");
        }
        Ok(Self { properties, bones })
    }

    fn bake(self, id: &Id) -> Result<Model> {
        let properties = self.properties.unwrap_or_else(|| Properties {
            identifier: "geometry.unknown".to_owned(),
            visible_bounds_width: None,
            visible_bounds_height: None,
            visible_bounds_offset: None,
            texture_width: 16,
            texture_height: 16,
        });
        let drafts = self.bones.into_iter().collect::<Option<Vec<_>>>().ok_or("A bone is null")?;
        let names: HashSet<&str> = drafts.iter().map(|b| b.name.as_str()).collect();
        let mut children: HashMap<&str, Vec<&BoneDraft>> = HashMap::new();
        for bone in &drafts {
            let Some(parent) = &bone.parent else { continue };
            if *parent == bone.name {
                return Err(format!("Invalid model definition. Bone has defined itself as its own parent: {parent}"));
            }
            if !names.contains(parent.as_str()) {
                let child = &bone.name;
                return Err(format!(
                    "Invalid model definition. Found bone with undefined parent (children -> parent): {child} -> {parent}"
                ));
            }
            children.entry(parent).or_default().push(bone);
        }
        let mut baker = Baker { children, size: [properties.texture_width, properties.texture_height], ..Baker::default() };
        let mut roots = Vec::new();
        for bone in drafts.iter().filter(|b| b.parent.is_none()) {
            let root = baker.bone(bone, None, 0)?;
            // The original registers the locators of these bones a second time, and then finds them taken.
            for locator in baker.bones[root].locators.clone() {
                baker.name_locator(locator);
            }
            roots.push(root);
        }
        Ok(Model::new(id.clone(), baker.bones, roots, baker.locators, baker.locator_names, properties))
    }
}

#[derive(Default)]
struct Baker<'a> {
    children: HashMap<&'a str, Vec<&'a BoneDraft>>,
    size: [i32; 2],
    bones: Vec<Bone>,
    locators: Vec<Locator>,
    locator_names: HashMap<String, usize>,
}

impl Baker<'_> {
    fn name_locator(&mut self, at: usize) {
        let Locator { bone, name, .. } = &self.locators[at];
        if self.locator_names.insert(name.clone(), at).is_some() {
            say!("Duplicate locator name found in bone '{}': '{name}'", self.bones[*bone].name);
        }
    }

    fn bone(&mut self, draft: &BoneDraft, parent: Option<usize>, depth: usize) -> Result<usize> {
        // Two bones with one name can be each other's children for ever. Java runs out of room then and leaves the file out.
        if depth > 1000 {
            return Err("StackOverflowError".to_owned());
        }
        let at = self.bones.len();
        let ([px, py, pz], [rx, ry, rz]) = (draft.pivot, draft.rotation);
        self.bones.push(Bone {
            name: draft.name.clone(),
            parent,
            pivot: [-px as f32, py as f32, pz as f32],
            rotation: [to_radians(-rx) as f32, to_radians(-ry) as f32, to_radians(rz) as f32],
            ..Bone::default()
        });
        for (name, place) in &draft.locators {
            let [[x, y, z], turn] = place.ok_or("null")?;
            let [rx, ry, rz] = turned(turn);
            let locator = self.locators.len();
            self.locators.push(Locator {
                bone: at,
                name: name.clone(),
                offset: [-x as f32, y as f32, z as f32],
                rotation: [rx as f32, ry as f32, rz as f32],
            });
            self.bones[at].locators.push(locator);
            self.name_locator(locator);
        }
        for cube in &draft.cubes {
            let cube = cube.as_ref().ok_or("null")?.bake(draft, self.size)?;
            self.bones[at].cubes.push(cube);
        }
        for child in self.children.get(draft.name.as_str()).cloned().unwrap_or_default() {
            let child = self.bone(child, Some(at), depth + 1)?;
            self.bones[at].children.push(child);
        }
        Ok(at)
    }
}

/// Degrees of the file to radians of the game, whose x and y turn the other way.
fn turned([x, y, z]: [f64; 3]) -> [f64; 3] {
    let rad = f64::from(DEG_TO_RAD);
    [x * -rad, y * -rad, z * rad]
}

impl BoneDraft {
    fn read(json: &Json) -> Result<Self> {
        json.object()?;
        let name = json.need_string("name")?;
        Self::read_named(json, name.clone()).map_err(|e| format!("{name}: {e}"))
    }

    fn read_named(json: &Json, name: String) -> Result<Self> {
        json.bool_at("debug")?;
        json.int_at("render_group_id")?;
        json.string_at("binding")?;
        let mut cubes = Vec::new();
        for cube in json.array_at("cubes")?.unwrap_or_default() {
            cubes.push(unless_null(cube, CubeDraft::read)?);
        }
        let mut locators = Vec::new();
        if let Some(object) = json.object_at("locators")? {
            for (key, value) in object.object()? {
                locators.push((key.clone(), unless_null(value, locator).map_err(|e| format!("{key}: {e}"))?));
            }
        }
        if let Some(mesh) = json.value_at("poly_mesh") {
            check_poly_mesh(mesh)?;
        }
        for mesh in json.array_at("texture_meshes")?.unwrap_or_default() {
            unless_null(mesh, check_texture_mesh)?;
        }
        Ok(Self {
            name,
            parent: json.string_at("parent")?,
            pivot: numbers_at(json, "pivot")?.unwrap_or_default(),
            rotation: numbers_at(json, "rotation")?.unwrap_or_default(),
            mirror: json.bool_at("mirror")?,
            inflate: json.float_at("inflate")?,
            cubes,
            locators: java_order(locators),
        })
    }
}

/// Its offset and rotation. As a list there's no rotation, as an object it has to be there.
fn locator(json: &Json) -> Result<[[f64; 3]; 2]> {
    if let Json::Array(items) = json {
        return Ok([numbers(items)?, [0.0; 3]]);
    }
    json.object()?;
    let need = |key: &str| numbers_at(json, key)?.ok_or_else(|| format!("Missing {key}, expected to find a JsonArray"));
    Ok([need("offset")?, need("rotation")?])
}

/// The original reads these shapes but never draws them. A mistake in one still makes the file fail.
fn check_poly_mesh(json: &Json) -> Result<()> {
    json.object()?;
    json.bool_at("normalized_uvs")?;
    for key in ["positions", "normals"] {
        json.array_at(key)?.unwrap_or_default().iter().try_for_each(point)?;
    }
    for uv in json.array_at("uvs")?.unwrap_or_default() {
        unless_null(uv, Uv::read)?;
    }
    let polys = json.get("polys").ok_or("Missing polys")?;
    if let Some(polys) = unless_null(polys, |p| p.array().map(<[Json]>::to_vec))? {
        for (i, poly) in polys.iter().enumerate() {
            if i > 0 && *poly == Json::Null {
                continue;
            }
            match poly.array()? {
                [a, b, c, ..] => [a, b, c].into_iter().try_for_each(|n| n.as_double().map(drop))?,
                _ => return Err("Index out of bounds".to_owned()),
            }
        }
    }
    json.string_at("polys_format").map(drop)
}
fn check_texture_mesh(json: &Json) -> Result<()> {
    json.object()?;
    let texture = json.need_string("texture")?;
    Id::parse(&texture).ok_or_else(|| format!("Non [a-z0-9/._-] character in {texture}"))?;
    ["position", "local_pivot", "rotation", "scale"].into_iter().try_for_each(|key| numbers_at(json, key).map(drop))
}

impl CubeDraft {
    fn read(json: &Json) -> Result<Self> {
        json.object()?;
        Ok(Self {
            origin: numbers_at(json, "origin")?,
            size: numbers_at(json, "size")?.unwrap_or_default(),
            rotation: numbers_at(json, "rotation")?,
            pivot: numbers_at(json, "pivot")?.unwrap_or_default(),
            inflate: json.float_at("inflate")?,
            mirror: json.bool_at("mirror")?,
            uv: match json.get("uv") {
                Some(uv) => unless_null(uv, Uv::read)?,
                None => Some(Uv::Box([0.0; 2])),
            },
        })
    }

    fn bake(&self, bone: &BoneDraft, texture: [i32; 2]) -> Result<Cube> {
        const SCALE: f64 = 1.0 / 16.0;
        let mirror = self.mirror.or(bone.mirror).unwrap_or(false);
        let inflate = (f64::from(self.inflate.or(bone.inflate).unwrap_or(0.0)) / 16.0) as f32;
        let size = self.size;
        let origin = self.origin.map_or([0.0; 3], |[x, y, z]| [(x + size[0]) * -SCALE, y * SCALE, z * SCALE]);
        let corners = Corners::new(origin, size.map(|s| s * SCALE), f64::from(inflate));
        let mut quads = Vec::with_capacity(6);
        for side in [Side::West, Side::East, Side::North, Side::South, Side::Up, Side::Down] {
            // Of a flat cube only the two faces that aren't lines are made.
            if size.iter().position(|s| *s == 0.0).is_some_and(|flat| flat != side.axis()) {
                continue;
            }
            let (uv, uv_size, turns, boxed) = match self.uv.as_ref().ok_or("null")? {
                Uv::Box(uv) => {
                    let (uv, size) = box_uv(side, *uv, size.map(|s| f64::from(s.floor() as i32)));
                    (uv, size, 0, true)
                }
                Uv::Faces(faces) => {
                    let Some((_, Some(face))) = faces.iter().find(|(s, _)| *s == side) else { continue };
                    (face.uv.ok_or("null")?, face.size.ok_or("null")?, face.turns, false)
                }
            };
            quads.push(quad(side, corners.face(side, boxed, mirror), uv, uv_size, turns, texture, mirror));
        }
        let [px, py, pz] = self.pivot;
        Ok(Cube { quads, pivot: [-px, py, pz], rotation: self.rotation.map_or([0.0; 3], turned), size })
    }
}

/// Where a face lies on the texture, and how big it is there, when the whole cube has one place.
fn box_uv(side: Side, [u, v]: [f64; 2], [x, y, z]: [f64; 3]) -> ([f64; 2], [f64; 2]) {
    match side {
        Side::West => ([u + z + x, v + z], [z, y]),
        Side::East => ([u, v + z], [z, y]),
        Side::North => ([u + z, v + z], [x, y]),
        Side::South => ([u + z + x + z, v + z], [x, y]),
        Side::Up => ([u + z, v], [x, z]),
        Side::Down => ([u + z + x, v + z], [x, -z]),
    }
}

fn quad(side: Side, corners: [[f32; 3]; 4], uv: [f64; 2], size: [f64; 2], turns: usize, texture: [i32; 2], mirror: bool) -> Quad {
    let (width, height) = (f64::from(texture[0]), f64::from(texture[1]));
    let (mut left, mut right) = (uv[0] / width, (uv[0] + size[0]) / width);
    let (top, bottom) = (uv[1] / height, (uv[1] + size[1]) / height);
    let mut normal = side.normal();
    if mirror {
        normal[0] *= -1.0;
    } else {
        std::mem::swap(&mut left, &mut right);
    }
    let around = [[left, top], [right, top], [right, bottom], [left, bottom]];
    let corners = std::array::from_fn(|i| Vertex { pos: corners[i], uv: around[(i + turns) % 4].map(|v| v as f32) });
    Quad { corners, normal, side }
}

/// The eight corners of a cube: the first letter says left or right in x, then y, then z.
struct Corners([[f64; 2]; 3]);

impl Corners {
    fn new(origin: [f64; 3], size: [f64; 3], inflate: f64) -> Self {
        Self(std::array::from_fn(|i| [origin[i] - inflate, origin[i] + size[i] + inflate]))
    }
    fn at(&self, x: usize, y: usize, z: usize) -> [f32; 3] {
        [self.0[0][x] as f32, self.0[1][y] as f32, self.0[2][z] as f32]
    }
    fn face(&self, side: Side, boxed: bool, mirror: bool) -> [[f32; 3]; 4] {
        let side = match side {
            Side::West if mirror => Side::East,
            Side::East if mirror => Side::West,
            Side::Up if mirror && !boxed => Side::Down,
            Side::Down if mirror && !boxed => Side::Up,
            same => same,
        };
        match side {
            Side::West => [self.at(0, 1, 1), self.at(0, 1, 0), self.at(0, 0, 0), self.at(0, 0, 1)],
            Side::East => [self.at(1, 1, 0), self.at(1, 1, 1), self.at(1, 0, 1), self.at(1, 0, 0)],
            Side::North => [self.at(0, 1, 0), self.at(1, 1, 0), self.at(1, 0, 0), self.at(0, 0, 0)],
            Side::South => [self.at(1, 1, 1), self.at(0, 1, 1), self.at(0, 0, 1), self.at(1, 0, 1)],
            Side::Up => [self.at(0, 1, 1), self.at(1, 1, 1), self.at(1, 1, 0), self.at(0, 1, 0)],
            Side::Down => [self.at(0, 0, 0), self.at(1, 0, 0), self.at(1, 0, 1), self.at(0, 0, 1)],
        }
    }
}

impl Uv {
    fn read(json: &Json) -> Result<Self> {
        if matches!(json, Json::Array(_)) {
            return pair(json).map(Self::Box);
        }
        let mut faces = Vec::new();
        for (name, face) in json.object()? {
            let side = Side::named(name)
                .ok_or_else(|| format!("Error while parsing UV values. Expected Direction value, found {name}"))?;
            faces.push((side, unless_null(face, Face::read).map_err(|e| format!("{name}: {e}"))?));
        }
        Ok(Self::Faces(faces))
    }
}

impl Face {
    fn read(json: &Json) -> Result<Self> {
        json.object()?;
        let need = |key: &str| {
            let value = json.get(key).ok_or_else(|| format!("Missing {key}, expected to find a GeometryUvPair"))?;
            unless_null(value, pair).map_err(|e| format!("{key}: {e}"))
        };
        let (uv, size) = (need("uv")?, need("uv_size")?);
        let degrees = json.int_at("uv_rotation")?.unwrap_or(0);
        json.string_at("material_instance")?;
        let degrees = if degrees < 0 { 360 - (degrees.wrapping_neg() % 360) } else { degrees };
        Ok(Self { uv, size, turns: (degrees % 360 / 90).max(0) as usize })
    }
}
