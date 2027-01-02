//! What GuideME needs of the game that Horizon's mod API has no question for: how a block changes beside another one, saved
//! structures, and data written as in a command. `src/mixins/engine.rs` answers, inside the game itself.
use crate::page::game::Found;
use crate::scene::world::World;
use mod_api::{BlockState, ClientHost, Compound, ItemStack, Tag};
use std::cell::RefCell;
use std::collections::HashSet;
use std::sync::Arc;

/// A place in a scene.
pub type Place = [i32; 3];

/// The sides of a block in the order of Java's `Direction`.
pub const SIDES: [Place; 6] = [
    [0, -1, 0],
    [0, 1, 0],
    [0, 0, -1],
    [0, 0, 1],
    [-1, 0, 0],
    [1, 0, 0],
];

/// Everywhere here None as a block is air.
pub trait Engine {
    /// `TagParser.parseFully`, or `parseCompoundFully` which wants a `{}`, with the message Java gives.
    fn read(&self, text: &str, compound: bool) -> Result<Tag, String>;
    /// `NbtIo.readCompressed`.
    fn unzip(&self, file: &[u8]) -> Result<Tag, String>;
    /// `StructureTemplate.load`.
    fn template(&self, saved: &Tag) -> Template;
    /// One of an item with components as in the command `/give`.
    fn item(&self, id: &str, components: &str) -> Found;
    /// A stack from how it's saved: `{id, count, components}`.
    fn stack(&self, saved: &Tag) -> Option<ItemStack>;
    /// Every name in one of the game's lists, such as `minecraft:potion`, in the order of the game.
    fn ids(&self, list: &str) -> Vec<String>;
    /// What the player has typed in the open chat.
    fn typed(&self) -> Option<String>;
    /// The recipes of one kind that come with the game and its mods. The mod API only tells them in a world.
    fn recipes(&self, _kind: &str) -> Arc<[mod_api::Recipe]> {
        Arc::default()
    }
    /// A PNG file as how wide and high it is, and its dots from red to how solid they are.
    fn picture(&self, _file: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
        None
    }

    /// `Level.setBlock` in a level that is only shown.
    fn set(&self, world: &mut World, place: Place, state: Option<BlockState>, flags: i32) -> bool;
    /// `BlockState.updateShape` for the neighbour at `side`, a place in [`SIDES`].
    fn beside(
        &self,
        world: &mut World,
        place: Place,
        state: Option<BlockState>,
        side: usize,
        neighbour: Option<BlockState>,
    ) -> Option<BlockState>;
    /// `Block.updateFromNeighbourShapes`.
    fn settled(
        &self,
        world: &mut World,
        place: Place,
        state: Option<BlockState>,
    ) -> Option<BlockState>;
    fn barrier(&self) -> Option<BlockState>;
    fn wet(&self, state: Option<BlockState>) -> Wet;

    /// The language the game is set to.
    fn language(&self) -> String;
    /// The name of the account that plays.
    fn player(&self) -> String;
    /// Every language the game can be set to, by its code.
    fn languages(&self) -> HashSet<String>;
    /// Which pack each file comes from, `Resource.sourcePackId`: `mod/<mod>`, `file/<pack>`, or another pack's name. The
    /// files are written as `<namespace>:<path>`.
    fn packs(&self, files: &[String]) -> Vec<String>;
    /// What a pack says about itself.
    fn pack_told(&self, id: &str) -> Option<String>;
    /// How far each sign moves the text on, `GlyphInfo.getAdvance`.
    fn advances(&self, signs: &[u32], font: &'static str, bold: bool) -> Vec<f32>;

    /// `EntityElementCompiler` lets an entity live for one tick. Where it is then, and the room it takes: `wide` and high
    /// is what the game says of its kind. None when it's gone.
    fn ticked(
        &self,
        world: &World,
        thing: &Thing,
        room: [f64; 2],
    ) -> Option<([f64; 3], [[f64; 3]; 2])>;

    /// The blocks and fluids of a scene as the game would build them in a world: shadows in the corners, and no face
    /// that another block covers. The blocks are in the order of the original's level.
    /// The entities stand still, as in the original. Kinds that the game has no way to draw here are left out.
    fn built(&self, blocks: &[Built], things: &[Thing]) -> Shape;
    /// Changes when the faces of [`Engine::built`] have to be made again.
    fn build_mark(&self) -> u64;
}

/// A block of a scene, for building it.
#[derive(Clone, Debug)]
pub struct Built {
    pub place: Place,
    pub state: BlockState,
    pub fields: Option<Compound>,
}

/// An entity of a scene, for building it.
#[derive(Clone, Debug)]
pub struct Thing {
    pub kind: String,
    pub data: Compound,
    pub place: [f64; 3],
    pub yaw: f32,
    pub pitch: f32,
    pub around: crate::scene::world::Around,
}

/// The faces of a scene's blocks.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shape {
    pub solid: Vec<Face>,
    /// Water, glass with a colour and so on, in the order they are drawn.
    pub clear: Vec<Face>,
    /// End portals and End gateways: a starry night, wherever they stand.
    pub stars: Vec<Face>,
    /// Enchanted things once more, for the shine that moves over them.
    pub shine: Vec<Face>,
    /// Where an End gateway stands: each has a beam that never stands still.
    pub gateways: Vec<Place>,
    /// Where the picture of that beam is: from left and above to right and below.
    pub beam: Option<[f32; 4]>,
}

/// Four corners in a scene, counterclockwise as seen from the front, with their places on the game's big picture of
/// textures. The colours are from red in the lowest byte to how solid it is in the highest.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Face {
    pub corners: [[f32; 3]; 4],
    pub uv: [[f32; 2]; 4],
    pub colors: [u32; 4],
    pub shine: Option<Shine>,
}

/// Where a face is on the picture of an enchantment's shine, before that picture moves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shine {
    pub places: [[f32; 2]; 4],
    /// Armour has a picture of its own.
    pub armor: bool,
}

impl Face {
    /// How far south the middle is, `VertexSorting` by a face's first and third corner.
    pub fn north(&self) -> f32 {
        (self.corners[0][2] + self.corners[2][2]) / 2.0
    }

    /// A beam shows its picture over and over from one end to the other, but on the game's big picture it only has one
    /// place. So this cuts the face where the picture starts again. Until then `uv` counts pictures from top to bottom,
    /// from the first corner to the second and from the fourth to the third.
    pub fn repeated(&self, top: f32, height: f32) -> Vec<Face> {
        let (from, to) = (self.uv[0][1], self.uv[1][1]);
        let mut cuts = vec![from, to];
        let (low, high) = (from.min(to), from.max(to));
        let whole = (low.floor() as i32 + 1..high.ceil() as i32).map(|cut| cut as f32);
        cuts.extend(whole.filter(|cut| low < *cut && *cut < high));
        cuts.sort_by(f32::total_cmp);
        if from > to {
            cuts.reverse();
        }
        let part = |pair: &[f32]| {
            let start = pair[0].min(pair[1]).midpoint(pair[0].max(pair[1])).floor();
            let mut face = *self;
            for (corner, first, last, cut) in [
                (0, 0, 1, pair[0]),
                (1, 0, 1, pair[1]),
                (2, 3, 2, pair[1]),
                (3, 3, 2, pair[0]),
            ] {
                let along = (cut - from) / (to - from);
                let mix = |a: f32, b: f32| a + (b - a) * along;
                face.corners[corner] = std::array::from_fn(|axis| {
                    mix(self.corners[first][axis], self.corners[last][axis])
                });
                face.uv[corner] = [
                    mix(self.uv[first][0], self.uv[last][0]),
                    top + (cut - start) * height,
                ];
                face.colors[corner] = (0..4).fold(0, |color, byte| {
                    let of = |corner: usize| (self.colors[corner] >> (byte * 8) & 0xFF) as f32;
                    color | (mix(of(first), of(last)).round() as u32) << (byte * 8)
                });
            }
            face
        };
        if from == to {
            Vec::new()
        } else {
            cuts.windows(2).map(part).collect()
        }
    }
}

/// What is drawn of a scene beside what Horizon draws of it: `horizon_client::game::native_scene` asks for it through two
/// mixins. The corners are in dots of the interface from the middle of the scene, down and towards the player.
#[derive(Clone, Debug, Default)]
pub struct Stage {
    /// How far the camera is turned to its side, in degrees. Horizon's own can't do that.
    pub roll: f32,
    /// The blocks. Those that let something through come last.
    pub faces: Vec<Face>,
    /// The faces that show the starry night of the End's portals.
    pub stars: Vec<Face>,
    /// The clock that moves those stars, in milliseconds. A scene has its own, that never stops, `GuidebookLevel.onRenderFrame`.
    pub now: u64,
    /// The faces that have an enchantment's shine.
    pub shine: Vec<Face>,
    /// Marks, on the texture for marks. First what a block hides of them, then what can be seen.
    pub behind: Vec<Face>,
    pub marks: Vec<Face>,
    /// Marks that nothing hides.
    pub on_top: Vec<Face>,
}

thread_local! {
    /// Horizon lets the graphics card place an armor stand's parts. While this is on it works them out itself, so that
    /// they can be used in a scene.
    static WORKED_OUT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// For the mixin.
pub fn worked_out() -> bool {
    WORKED_OUT.get()
}

pub fn work_out<T>(draw: impl FnOnce() -> T) -> T {
    WORKED_OUT.set(true);
    let drawn = draw();
    WORKED_OUT.set(false);
    drawn
}

/// A pattern on armour: its picture, and the palette that colours it.
pub type Trim = (String, Option<String>);

thread_local! {
    /// The patterns on the armour of the scenes of this page. Horizon only makes those that somebody in the world wears.
    static TRIMS: RefCell<Vec<Trim>> = const { RefCell::new(Vec::new()) };
}

/// For the mixins: a scene shows this pattern.
pub fn wear(trim: Trim) {
    TRIMS.with_borrow_mut(|trims| {
        if !trims.contains(&trim) {
            trims.push(trim);
        }
    });
}

/// For the mixins: the patterns that Horizon has to make too.
pub fn worn() -> Vec<Trim> {
    TRIMS.with_borrow(Clone::clone)
}

/// Another page has other scenes.
pub fn undress() {
    TRIMS.with_borrow_mut(Vec::clear);
}

thread_local! {
    /// Only there while one of our scenes is drawn, by the thread that draws.
    static STAGE: RefCell<Option<Stage>> = const { RefCell::new(None) };
}

/// Draws a scene of ours: `draw` calls Horizon.
pub fn on_stage<T>(stage: Stage, draw: impl FnOnce() -> T) -> T {
    STAGE.set(Some(stage));
    let drawn = draw();
    STAGE.set(None);
    drawn
}

/// For the mixins: the roll.
pub fn staged_roll() -> Option<f32> {
    STAGE.with_borrow(|stage| stage.as_ref().map(|stage| stage.roll))
}

/// For the mixins: everything there is to draw, once.
pub fn staged() -> Option<Stage> {
    STAGE.take()
}

/// What a block has to do with water and other fluids.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Wet {
    /// It holds a whole block of a fluid.
    pub source: bool,
    /// That fluid is water.
    pub water: bool,
    /// `LiquidBlockContainer`.
    pub holds: bool,
    /// What it is with water in it. A level that is only shown changes nothing but candles and campfires.
    pub filled: Option<BlockState>,
}

/// `StructureTemplate`: its blocks in the order they are placed, once for each palette.
#[derive(Clone, Debug, Default)]
pub struct Template {
    pub size: Place,
    pub palettes: Vec<Vec<Saved>>,
}

#[derive(Clone, Debug)]
pub struct Saved {
    pub place: Place,
    pub state: Option<BlockState>,
    pub data: Option<Compound>,
}

type Question = Box<dyn FnOnce(&dyn Engine)>;

thread_local! {
    static ASKED: RefCell<Option<Question>> = const { RefCell::new(None) };
}

/// For the mixin: what this mod asks with the call that runs now.
pub fn asked() -> Option<Question> {
    ASKED.take()
}

/// Lets `question` run inside the game. None when the game doesn't have our answer in it.
pub fn ask<T: 'static>(
    host: &dyn ClientHost,
    question: impl FnOnce(&dyn Engine) -> T + 'static,
) -> Option<T> {
    use std::rc::Rc;
    let answer = Rc::new(RefCell::new(None));
    let given = answer.clone();
    ASKED.set(Some(Box::new(move |engine| {
        *given.borrow_mut() = Some(question(engine));
    })));
    // The mixin stands in place of this read, and only while something is asked.
    host.language_right_to_left();
    ASKED.set(None);
    answer.take()
}

/// `ImportStructure`: reads a file and puts what it holds at `place`.
pub fn build(
    engine: &dyn Engine,
    world: &mut World,
    place: Place,
    file: &[u8],
    text: bool,
) -> Result<(), String> {
    let wrong = |error: String| format!("Couldn't read structure: {error}");
    let saved = if text {
        let read = engine.read(&java_text(file), true).map_err(wrong)?;
        unpack(read).map_err(wrong)?
    } else {
        engine.unzip(file).map_err(wrong)?
    };
    match stand(engine, world, place, &engine.template(&saved)) {
        true => Ok(()),
        false => Err("Failed to place structure".into()),
    }
}

/// The file of a structure as the game keeps it in the world. The error is what Java's `toString` gives.
pub fn read(engine: &dyn Engine, file: &[u8], text: bool) -> Result<Tag, String> {
    if !text {
        return engine.unzip(file).map_err(|error| match &*error {
            "null" => "java.io.EOFException".to_owned(),
            _ => format!("java.util.zip.ZipException: {error}"),
        });
    }
    let read = engine.read(&java_text(file), true);
    let read = read.map_err(|error| {
        format!("com.mojang.brigadier.exceptions.CommandSyntaxException: {error}")
    })?;
    unpack(read).map_err(|error| {
        let kind = match error.split(' ').next() {
            Some("Multiple") => "java.lang.IllegalArgumentException",
            Some("Entry") => "java.lang.IllegalStateException",
            Some("Range") => "java.lang.StringIndexOutOfBoundsException",
            _ => "java.util.NoSuchElementException",
        };
        format!("{kind}: {error}")
    })
}

/// `new String(bytes, UTF_8)`.
fn java_text(file: &[u8]) -> String {
    String::from_utf8_lossy(file).into_owned()
}

/// `NbtUtils.unpackStructureTemplate`: the way structures are written as text has short names for the blocks.
fn unpack(read: Tag) -> Result<Tag, String> {
    let missing = || "No value present".to_owned();
    let Tag::Compound(mut saved) = read else {
        return Ok(read);
    };
    let (own, properties) = crate::written::names(&saved);
    let unpack_state = |text: &str| unpack_state(text, own, properties);
    let packed = match saved.get(&"palette".into()) {
        Some(Tag::List(list)) => list.clone(),
        _ => Vec::new(),
    };
    let names: Vec<String> = packed.iter().filter_map(text_of).collect();
    if names
        .iter()
        .enumerate()
        .any(|(at, name)| names[..at].contains(name))
    {
        // `ImmutableMap` refuses a block that is there twice.
        let twice = names
            .iter()
            .enumerate()
            .find(|(at, name)| names[..*at].contains(name))
            .map(|(_, name)| name.clone())
            .unwrap_or_default();
        let state = tag_text(&unpack_state(&twice)?);
        return Err(format!(
            "Multiple entries with same key: {twice}={state} and {twice}={state}"
        ));
    }
    if let Some(Tag::List(palettes)) = saved.get(&"palettes".into()) {
        let mut all = Vec::new();
        for palette in palettes {
            let Tag::Compound(palette) = palette else {
                continue;
            };
            let mut states = Vec::new();
            for name in &names {
                let state = palette
                    .get(&name.as_str().into())
                    .and_then(text_of)
                    .ok_or_else(missing)?;
                states.push(unpack_state(&state)?);
            }
            all.push(Tag::List(states));
        }
        saved.insert("palettes".into(), Tag::List(all));
        saved.remove(&"palette".into());
    } else {
        let states: Result<Vec<Tag>, String> =
            names.iter().map(|name| unpack_state(name)).collect();
        saved.insert("palette".into(), Tag::List(states?));
    }
    if let Some(Tag::List(blocks)) = saved.get(&"data".into()).cloned() {
        if packed.iter().any(|name| text_of(name).is_none()) {
            return Err(missing());
        }
        let mut placed = Vec::new();
        for block in blocks {
            let Tag::Compound(mut block) = block else {
                return Err(missing());
            };
            let name = block
                .get(&"state".into())
                .and_then(text_of)
                .ok_or_else(missing)?;
            let number = names
                .iter()
                .position(|known| *known == name)
                .ok_or_else(|| format!("Entry {name} missing from palette"))?;
            block.insert("state".into(), Tag::Int(number as i32));
            placed.push(Tag::Compound(block));
        }
        saved.insert("blocks".into(), Tag::List(placed));
        saved.remove(&"data".into());
    }
    Ok(Tag::Compound(saved))
}

fn text_of(tag: &Tag) -> Option<String> {
    match tag {
        Tag::String(text) => Some(text.to_string_lossy()),
        _ => None,
    }
}

/// `NbtUtils.unpackBlockState`: `minecraft:chest{facing:north,type:single}`.
fn unpack_state(text: &str, own: &str, own_properties: &str) -> Result<Tag, String> {
    let mut state = Compound::new();
    let mut name = text;
    if let Some(open) = text.find('{') {
        name = &text[..open];
        let rest = &text[open + 1..];
        if !rest.is_empty() {
            let Some(close) = rest.find('}') else {
                let length = text.encode_utf16().count();
                let from = text[..open].encode_utf16().count() + 1;
                return Err(format!(
                    "Range [{from}, -1) out of bounds for length {length}"
                ));
            };
            let mut properties = Compound::new();
            for pair in rest[..close].split(',') {
                match pair.split_once(':') {
                    Some((key, value)) => {
                        properties.insert(key.into(), Tag::String(value.into()));
                    }
                    None => say!(
                        "[guideme] Something went wrong parsing: '{text}' -- incorrect gamedata!"
                    ),
                }
            }
            state.insert(own_properties.into(), Tag::Compound(properties));
        }
    }
    state.insert(own.into(), Tag::String(name.into()));
    Ok(Tag::Compound(state))
}

/// As Java writes a block's data in a message.
fn tag_text(state: &Tag) -> String {
    let Tag::Compound(state) = state else {
        return String::new();
    };
    let parts: Vec<String> = state
        .iter()
        .map(|(key, value)| {
            let key = key.to_string_lossy();
            match value {
                Tag::String(text) => format!("{key}:\"{}\"", text.to_string_lossy()),
                inner => format!("{key}:{}", tag_text(inner)),
            }
        })
        .collect();
    format!("{{{}}}", parts.join(","))
}

fn block(world: &World, place: Place) -> Option<BlockState> {
    world.cells.get(&place).map(|cell| cell.state)
}

fn next(place: Place, side: usize) -> Place {
    std::array::from_fn(|axis| place[axis] + SIDES[side][axis])
}

/// `StructureTemplate.placeInWorld` without entities, turned or mirrored in no way, and with no flags.
fn stand(engine: &dyn Engine, world: &mut World, at: Place, template: &Template) -> bool {
    if template.palettes.is_empty() {
        return false;
    }
    let blocks = &template.palettes[pick(at, template.palettes.len())];
    if blocks.is_empty() || template.size.iter().any(|side| *side < 1) {
        return false;
    }
    let mut placed = Vec::with_capacity(blocks.len());
    let (mut to_fill, mut locked) = (Vec::new(), std::collections::HashSet::new());
    for saved in blocks {
        let place = std::array::from_fn(|axis| at[axis].wrapping_add(saved.place[axis]));
        let before = engine.wet(block(world, place));
        if saved.data.is_some() {
            engine.set(world, place, engine.barrier(), 820);
        }
        if !engine.set(world, place, saved.state, 0) {
            continue;
        }
        placed.push(place);
        if let Some(data) = &saved.data
            && let Some(entity) = world
                .cells
                .get_mut(&place)
                .and_then(|cell| cell.entity.as_mut())
        {
            entity.fields.nbt = data.clone();
        }
        let now = engine.wet(saved.state);
        if now.source {
            locked.insert(place);
        } else if now.holds {
            fill(engine, world, place, now, before);
            if !before.source {
                to_fill.push(place);
            }
        }
    }
    // Up, north, east, south and west.
    const FROM: [usize; 5] = [1, 2, 5, 3, 4];
    let mut filled = true;
    while filled && !to_fill.is_empty() {
        filled = false;
        to_fill.retain(|&place| {
            let mut fluid = engine.wet(block(world, place));
            for side in FROM {
                if fluid.source {
                    break;
                }
                let place = next(place, side);
                let beside = engine.wet(block(world, place));
                if beside.source && !locked.contains(&place) {
                    fluid = beside;
                }
            }
            let own = engine.wet(block(world, place));
            if !fluid.source || !own.holds {
                return true;
            }
            fill(engine, world, place, own, fluid);
            filled = true;
            false
        });
    }
    if placed.is_empty() {
        return true;
    }
    for (place, side) in faces(&placed) {
        let beside = next(place, side);
        let (state, neighbour) = (block(world, place), block(world, beside));
        let new = engine.beside(world, place, state, side, neighbour);
        if new != state {
            engine.set(world, place, new, 0);
        }
        // Down and up, north and south, west and east.
        let changed = engine.beside(world, beside, neighbour, side ^ 1, new);
        if changed != neighbour {
            engine.set(world, beside, changed, 0);
        }
    }
    for place in placed {
        let state = block(world, place);
        let new = engine.settled(world, place, state);
        if new != state {
            engine.set(world, place, new, 16);
        }
    }
    true
}

/// `placeLiquid`.
fn fill(engine: &dyn Engine, world: &mut World, place: Place, own: Wet, fluid: Wet) {
    if fluid.source
        && fluid.water
        && let Some(state) = own.filled
    {
        engine.set(world, place, Some(state), 3);
    }
}

/// `DiscreteVoxelShape.forAllFaces`: every side of the blocks that has no other of them beside it, in its order.
fn faces(placed: &[Place]) -> Vec<(Place, usize)> {
    let all: std::collections::HashSet<Place> = placed.iter().copied().collect();
    let corner = |pick: fn(i32, i32) -> i32| -> Place {
        std::array::from_fn(|axis| {
            placed
                .iter()
                .map(|place| place[axis])
                .reduce(pick)
                .unwrap_or_default()
        })
    };
    let (min, max) = (corner(i32::min), corner(i32::max));
    let mut faces = Vec::new();
    // The two axes it goes over first, the one it looks along, and the side it looks at on the way.
    for [first, second, along, low] in [[0, 1, 2, 2], [2, 0, 1, 0], [1, 2, 0, 4]] {
        let mut lines: Vec<[i32; 2]> = all.iter().map(|at| [at[first], at[second]]).collect();
        lines.sort_unstable();
        lines.dedup();
        for [a, b] in lines {
            let mut was = false;
            for c in min[along]..=max[along] + 1 {
                let mut place = [0; 3];
                (place[first], place[second], place[along]) = (a, b, c);
                let is = all.contains(&place);
                if is && !was {
                    faces.push((place, low));
                }
                if !is && was {
                    place[along] -= 1;
                    faces.push((place, low + 1));
                }
                was = is;
            }
        }
    }
    faces
}

/// `StructurePlaceSettings.getRandomPalette`: the same place always gives the same one.
fn pick(at: Place, palettes: usize) -> usize {
    // `Mth.getSeed`.
    let mixed = i64::from(at[0].wrapping_mul(3_129_871))
        ^ i64::from(at[2]).wrapping_mul(116_129_781)
        ^ i64::from(at[1]);
    let seed = mixed
        .wrapping_mul(mixed)
        .wrapping_mul(42_317_861)
        .wrapping_add(mixed.wrapping_mul(11))
        >> 16;
    // `RandomSource.create(seed).nextInt(palettes)`.
    const MASK: i64 = (1 << 48) - 1;
    let mut state = (seed ^ 0x5_DEEC_E66D) & MASK;
    let mut next = || {
        state = state.wrapping_mul(0x5_DEEC_E66D).wrapping_add(11) & MASK;
        (state >> 17) as i32
    };
    let bound = palettes as i32;
    if bound & (bound - 1) == 0 {
        return (i64::from(bound).wrapping_mul(i64::from(next())) >> 31) as usize;
    }
    loop {
        let bits = next();
        let value = bits % bound;
        if bits.wrapping_sub(value).wrapping_add(bound - 1) >= 0 {
            return value as usize;
        }
    }
}

#[cfg(test)]
mod tests;

/// What the server side of this mod asks the game itself.
pub trait Server {
    /// The line of `/guideme give`, told to the operators too. `who` is the one player's name and number, or how many got it.
    fn gave(&mut self, guide: &str, who: Result<(String, u128), usize>);
    /// Who runs the command that runs now, to answer them later.
    fn asker(&mut self) -> Asker;
    /// `CommandSourceStack.sendSuccess`, told to the operators too, or `sendFailure`.
    fn answer(&mut self, asker: &Asker, line: mod_api::Text, failed: bool);
    /// `StructureTemplate.placeInWorld` in the dimension `level`: its size, and whether it was placed. The errors are what
    /// Java's `toString` gives.
    fn place(
        &mut self,
        level: &str,
        at: Place,
        file: &[u8],
        text: bool,
    ) -> Result<(Place, bool), String>;
    /// `StructureTemplate.save` of a box, made smaller up to the last block in it that isn't air.
    fn save(&mut self, level: &str, from: Place, size: Place) -> Option<Compound>;
    /// One value the way the game writes it, such as `1b`.
    fn plain(&self, value: &Tag) -> String;
    /// `NbtIo.writeCompressed`.
    fn zip(&self, saved: Compound) -> Result<Vec<u8>, String>;
}

/// The one who gave a command, as the game keeps them.
pub type Asker = Box<dyn std::any::Any + Send>;

type Order = Box<dyn FnOnce(&mut dyn Server)>;

thread_local! {
    static ORDERED: RefCell<Option<Order>> = const { RefCell::new(None) };
}

/// For the mixin: what this mod asks with the call that runs now.
pub fn ordered() -> Option<Order> {
    ORDERED.take()
}

/// Lets `order` run inside the game's own server. None when the game doesn't have our answer in it.
pub fn serve<T: 'static>(
    host: &mut dyn mod_api::ServerHost,
    player: mod_api::PlayerRef,
    any: mod_api::ItemStack,
    order: impl FnOnce(&mut dyn Server) -> T + 'static,
) -> Option<T> {
    use std::rc::Rc;
    let answer = Rc::new(RefCell::new(None));
    let given = answer.clone();
    ORDERED.set(Some(Box::new(move |server| {
        *given.borrow_mut() = Some(order(server));
    })));
    // The mixin stands in place of this gift, so nothing is given. The game doesn't start without its mixins.
    let _ = player.give_stack(host, any);
    ORDERED.set(None);
    answer.take()
}
