//! What a paint roller puts on a frame: the original's `BlockOverlay`, `FramedDatapackRegistries` and `BlockOverlayCache`. A datapack
//! can add its own, in `data/<name>/framedblocks/block_overlay/`.
use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, LazyLock, RwLock};

use crate::cut::Dir;
use crate::draw::game::{self, Game};
use crate::tables::{Block, State};

use mod_api::{
    BlockState, ClientHost, DatapackField, DatapackFieldKind, DatapackRegistrySync, DatapackValue, Host, Identifier, ItemKey, LevelRef, LoopSide,
    Registrar, ServerHost, Text,
};

const FOLDER: &str = "block_overlay";
const REGISTRY: &str = "framedblocks:block_overlay";
/// `solid_face`: the sides that are covered completely; the ones beside them get the edge.
const FACES: [&str; 7] = ["all", "top", "bottom", "horizontal", "vertical", "axis_tube", "axis_caps"];
/// The original's tag `framedblocks:overlay_order`. Whatever isn't in it comes after these, by name.
const ORDER: [&str; 24] = [
    "grass", "podzol", "mycelium", "path", "crimson_nylium", "warped_nylium", "snow", "moss", "white_carpet", "orange_carpet", "magenta_carpet",
    "light_blue_carpet", "yellow_carpet", "lime_carpet", "pink_carpet", "gray_carpet", "light_gray_carpet", "cyan_carpet", "purple_carpet",
    "blue_carpet", "brown_carpet", "green_carpet", "red_carpet", "black_carpet",
];

pub struct Overlay {
    pub id: String,
    pub solid: String,
    /// The same as a picture of its own.
    pub texture: Identifier,
    /// The block whose colour it has.
    pub tint: Option<BlockState>,
    /// The item it is made with, and how many of them make a stack.
    pub item: ItemKey,
    pub most: u32,
    /// Which of [`FACES`].
    face: usize,
    edge: Option<String>,
    translucent: bool,
}

/// An overlay as it is drawn. Pictures and blocks go by their numbers in the game.
pub struct Cover {
    /// No other one ever gets the same.
    pub number: u32,
    /// Which of [`FACES`].
    face: usize,
    pub sprite: u32,
    /// Whether that picture is see-through itself.
    pub clear: bool,
    pub edge: Option<Edge>,
    pub tint: Option<u32>,
    pub translucent: bool,
}

/// What comes on the sides next to a covered one.
#[derive(Clone, Copy)]
pub struct Edge {
    pub sprite: u32,
    /// How much of the picture has something on it, from its upper side.
    pub height: f32,
    pub clear: bool,
}

impl Cover {
    /// The sides that are covered completely, a bit for each.
    pub fn top(&self, block: &Block, state: State) -> u8 {
        let on = |axis: usize| 1_u8 << (2 * [2, 0, 1][axis]) | 2 << (2 * [2, 0, 1][axis]);
        // Only the original's two kinds of pillar say how they lie (`AxisOverlayCarrier`).
        let axis = match block.id {
            "framedblocks:framed_pillar" | "framedblocks:framed_post" => block.get(state, "axis"),
            "framedblocks:framed_half_pillar" => block.get(state, "facing"),
            _ => None,
        };
        let axis = axis.map_or(1, |way| match way {
            "x" | "west" | "east" => 0,
            "z" | "north" | "south" => 2,
            _ => 1,
        });
        match FACES[self.face] {
            "all" => 0b11_1111,
            "top" => 1 << Dir::Up as u8,
            "bottom" => 1 << Dir::Down as u8,
            "horizontal" => !on(1) & 0b11_1111,
            "vertical" => on(1),
            "axis_tube" => !on(axis) & 0b11_1111,
            _ => on(axis),
        }
    }
}

/// Whether some of a picture's points let through part of what is behind them, and how much of it, from its upper side, comes before the
/// first row with nothing on it.
fn measure(pixels: &[u8]) -> (bool, f32) {
    let wide = (pixels.len() / 4).isqrt().max(1);
    let clear = pixels.as_chunks::<4>().0.iter().any(|dot| !matches!(dot[3], 0 | 255));
    let rows = pixels.chunks_exact(4 * wide).take_while(|row| row.as_chunks::<4>().0.iter().any(|dot| dot[3] != 0)).count();
    (clear, rows as f32 / wide as f32)
}

impl Overlay {
    pub fn name(&self) -> Text {
        name(&self.id)
    }

    /// `TintUtils.getOverlayDefaultTint`: its colour where there is no world around it.
    pub fn color(&self, host: &dyn ClientHost) -> u32 {
        let Some(state) = self.tint else { return 0xFFFF_FFFF };
        // Grass has no colour without a place; the original then takes the middle of `colormap/grass.png`.
        if host.block_key("minecraft:grass_block") == Some(state.block()) {
            return 0xFF7C_BD6B;
        }
        0xFF00_0000 | host.block_tint_color(state, 0, [0; 3]).unwrap_or(0x00FF_FFFF)
    }
}

/// `BlockOverlay.getName`, also of one that isn't there any more.
pub fn name(id: &str) -> Text {
    Text::translate(format!("block_overlay.{}", id.replacen(':', ".", 1).replace('/', ".")), vec![])
}

type All = Arc<Vec<Overlay>>;

/// Those of the player's own game, and of the server.
static KNOWN: [RwLock<Option<All>>; 2] = [const { RwLock::new(None) }; 2];

fn known(server: bool) -> &'static RwLock<Option<All>> {
    &KNOWN[usize::from(server)]
}

pub fn register(registrar: &mut dyn Registrar) {
    let maybe = |name: &str| DatapackField::with_default(name, DatapackFieldKind::Text { max_len: 256 }, DatapackValue::Text(String::new()));
    let fields = vec![
        DatapackField::required("solid_texture", DatapackFieldKind::Identifier),
        maybe("edge_texture"),
        DatapackField::required("solid_face", DatapackFieldKind::Text { max_len: 16 }),
        maybe("tint_source"),
        DatapackField::required("source_item", DatapackFieldKind::Identifier),
        DatapackField::with_default("translucent", DatapackFieldKind::Bool, DatapackValue::Bool(false)),
    ];
    // Not `Required`: nobody comes in without the mod anyway, because Horizon compares the blocks of both sides first. And the robot
    // players of our checks say that they have the same blocks, but can't say what lists they know.
    if let Err(error) = registrar.declare_datapack_registry(FOLDER, DatapackRegistrySync::Optional, fields) {
        say!("[{}] there are no overlays: {error:?}", crate::ID);
    }
}

fn place(id: &str) -> (usize, &str) {
    let at = id.strip_prefix("framedblocks:").and_then(|name| ORDER.iter().position(|known| *known == name));
    (at.unwrap_or(ORDER.len()), id)
}

fn read(host: &dyn Host, level: LevelRef, id: String) -> Option<Overlay> {
    let values = level.datapack_handle(host, REGISTRY, &id).and_then(|entry| level.datapack_read(host, &entry)).ok()?;
    let text = |name: &str| match values.iter().find(|(key, _)| key == name) {
        Some((_, DatapackValue::Text(text))) if !text.is_empty() => Some(text.clone()),
        _ => None,
    };
    let face = FACES.iter().position(|face| Some(*face) == text("solid_face").as_deref())?;
    let edge = text("edge_texture");
    let translucent = values.iter().any(|(key, value)| key == "translucent" && matches!(value, DatapackValue::Bool(true)));
    let tint = text("tint_source").and_then(|block| host.block_key(&block)).and_then(|block| host.block_state_default(block));
    let item = Identifier::parse(&text("source_item")?).ok().and_then(|item| host.item_key(&item))?;
    let solid = text("solid_texture")?;
    let (space, path) = solid.split_once(':').unwrap_or(("minecraft", &solid));
    let texture = Identifier::parse(&format!("{space}:textures/{path}.png")).ok()?;
    Some(Overlay { solid, texture, tint, item, most: host.max_stack_size(item).unwrap_or(64), face, edge, translucent, id })
}

fn load(host: &dyn Host, level: LevelRef, server: bool) {
    let mut ids = level.datapack_entries(host, REGISTRY).unwrap_or_default();
    ids.sort_by(|a, b| place(a).cmp(&place(b)));
    // The original's game doesn't start with a list that names what isn't there. Ours goes on without it, and says so once: the server.
    if server {
        for name in ORDER.iter().filter(|name| !ids.iter().any(|id| id.strip_prefix("framedblocks:") == Some(name))) {
            say!("[{}] the file of the paint roller's cover framedblocks:{name} is gone. It goes on without that cover", crate::ID);
        }
    }
    let all: Vec<_> = ids
        .into_iter()
        .filter_map(|id| {
            let found = read(host, level, id.clone());
            if server && found.is_none() {
                say!("[{}] the file of the paint roller's cover {id} names something that isn't there. It goes on without that cover", crate::ID);
            }
            found
        })
        .collect();
    *known(server).write().unwrap_or_else(|e| e.into_inner()) = Some(Arc::new(all));
}

fn missing(server: bool) -> bool {
    known(server).read().unwrap_or_else(|e| e.into_inner()).is_none()
}

/// Every tick: a world that just came gets its overlays read.
pub fn on_server(host: &mut dyn ServerHost) {
    if missing(true)
        && let Some(level) = host.level("minecraft:overworld")
    {
        load(host, level, true);
    }
}

pub fn on_client(host: &dyn ClientHost) {
    if missing(false)
        && let Some(level) = host.client_session().client_level()
    {
        load(host, level, false);
        *COVERS.write().unwrap_or_else(|e| e.into_inner()) = (0, HashMap::new());
    }
    let Some((game, count)) = game::game() else { return };
    if missing(false) || COVERS.read().unwrap_or_else(|e| e.into_inner()).0 == count {
        return;
    }
    let made = covers(host, &*game);
    *COVERS.write().unwrap_or_else(|e| e.into_inner()) = (count, made);
}

/// How the overlays look on a frame, by name, and for which pictures of the game (`game::game`).
static COVERS: LazyLock<RwLock<(u32, HashMap<String, Arc<Cover>>)>> = LazyLock::new(RwLock::default);

fn covers(host: &dyn ClientHost, game: &dyn Game) -> HashMap<String, Arc<Cover>> {
    /// The last number that was given out.
    static LAST: AtomicU32 = AtomicU32::new(0);
    let all = all(LoopSide::Client);
    // Asked for all at once: the game unpacks its pictures for every question.
    let names: Vec<&str> = all.iter().flat_map(|overlay| [Some(&*overlay.solid), overlay.edge.as_deref()]).flatten().collect();
    let (found, sprites): (Vec<_>, Vec<_>) =
        names.iter().zip(host.texture_sprites(&names)).filter_map(|(name, sprite)| Some((*name, sprite?))).unzip();
    let pixels = host.sprite_pixels(&sprites).unwrap_or_else(|_| vec![None; sprites.len()]);
    let measured: HashMap<_, _> = found.into_iter().zip(pixels).filter_map(|(name, pixels)| Some((name, measure(&pixels?)))).collect();
    let picture = |name: &str| {
        let (clear, height) = measured.get(name).copied().unwrap_or((false, 1.0));
        // Java shows its purple and black picture for one that isn't there.
        let sprite = game.sprite_number(name).or_else(|| game.sprite_number("minecraft:missingno"))?;
        Some(Edge { sprite, height, clear })
    };
    let cover = |overlay: &Overlay| {
        let Some(solid) = picture(&overlay.solid) else {
            say!("[{}] the game doesn't have the picture {} of an overlay", crate::ID, overlay.solid);
            return None;
        };
        let cover = Cover {
            number: LAST.fetch_add(1, Ordering::Relaxed),
            face: overlay.face,
            sprite: solid.sprite,
            clear: solid.clear,
            edge: overlay.edge.as_deref().and_then(picture),
            tint: overlay.tint.map(|state| game.number(state)),
            translucent: overlay.translucent,
        };
        Some((overlay.id.clone(), Arc::new(cover)))
    };
    all.iter().filter_map(cover).collect()
}

/// How the overlay with this name looks on a frame.
pub fn cover(id: &str) -> Option<Arc<Cover>> {
    COVERS.read().unwrap_or_else(|e| e.into_inner()).1.get(id).cloned()
}

/// The crumbs of the overlay with this name: their picture, and the block whose colour they have.
pub fn crumb(id: &str) -> Option<(String, Option<BlockState>)> {
    let (game, _) = game::game()?;
    let cover = cover(id)?;
    Some((game.sprite(cover.sprite)?.trim_start_matches("minecraft:").to_owned(), cover.tint.map(|number| game.state(number))))
}

pub fn forget(server: bool) {
    *known(server).write().unwrap_or_else(|e| e.into_inner()) = None;
}

pub fn all(side: LoopSide) -> All {
    known(side == LoopSide::Server).read().unwrap_or_else(|e| e.into_inner()).clone().unwrap_or_default()
}

/// Whether the server knows this cover. Before it knows any, everything may be there.
pub fn is_there(id: &str) -> bool {
    all(LoopSide::Server).is_empty() || with(LoopSide::Server, id, |_| ()).is_some()
}

/// The overlay with this name, and what is done with it.
pub fn with<R>(side: LoopSide, id: &str, get: impl FnOnce(&Overlay) -> R) -> Option<R> {
    all(side).iter().find(|overlay| overlay.id == id).map(get)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tables::tables;

    #[test]
    fn a_picture_ends_at_its_first_empty_row() {
        let row = |alpha: u8| [[0, 0, 0, alpha], [0; 4], [0; 4]].concat();
        assert_eq!(measure(&[row(255), row(0), row(255)].concat()), (false, 1.0 / 3.0));
        assert_eq!(measure(&[row(100), row(255), row(255)].concat()), (true, 1.0));
    }

    #[test]
    fn a_pillar_says_which_sides_are_its_ends() {
        let cover = |face: &str| Cover {
            number: 0,
            face: FACES.iter().position(|known| *known == face).unwrap(),
            sprite: 0,
            clear: false,
            edge: None,
            tint: None,
            translucent: false,
        };
        let block = |id: &str| tables().block(id).unwrap();
        let (pillar, cube) = (block("framedblocks:framed_pillar"), block("framedblocks:framed_cube"));
        let lying = pillar.with(pillar.default_state(), "axis", "x");
        assert_eq!(cover("axis_caps").top(pillar, lying), 0b11_0000);
        assert_eq!(cover("axis_tube").top(pillar, lying), 0b00_1111);
        assert_eq!(cover("axis_caps").top(cube, cube.default_state()), 0b00_0011);
        assert_eq!(cover("horizontal").top(pillar, lying), 0b11_1100);
        assert_eq!(cover("top").top(pillar, lying), 0b00_0010);
    }

    #[test]
    fn the_tag_goes_first_and_the_rest_by_name() {
        let mut ids = ["b:other", "framedblocks:black_carpet", "a:other", "framedblocks:grass", "b:grass"].map(String::from);
        ids.sort_by(|a, b| place(a).cmp(&place(b)));
        assert_eq!(ids, ["framedblocks:grass", "framedblocks:black_carpet", "a:other", "b:grass", "b:other"]);
    }
}
