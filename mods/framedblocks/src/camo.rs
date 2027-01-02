//! What is inside a frame: the original's camos. Another mod can add a kind of its own, as with the original's
//! `CamoContainerFactory`: see [`CamoKind`] and [`register`].
use crate::{fluid, states};
use std::cell::RefCell;
use std::sync::{Arc, RwLock};

use mod_api::{BlockKey, BlockMetadata, BlockState, Compound, Hand, Host, HostBlockStates, ItemStack, PlayerRef, ServerHost, Tag};

/// The original's name for a camo that is just a block.
pub const BLOCK: &str = "framedblocks:block";
/// And for none at all.
pub const EMPTY: &str = "framedblocks:empty";

thread_local! {
    /// The last few blocks that were read and written. A building is mostly frames with the same few blocks in them, and all of them come
    /// at once when it's loaded.
    static READ: RefCell<Vec<(Tag, Camo)>> = const { RefCell::new(Vec::new()) };
    static WRITTEN: RefCell<Vec<(Camo, Compound)>> = const { RefCell::new(Vec::new()) };
}

fn remember<T>(last: &mut Vec<T>, new: T) {
    last.insert(0, new);
    last.truncate(4);
}

/// The block a frame looks like.
#[derive(Clone, Debug, PartialEq)]
pub struct Camo {
    /// The [`CamoKind::id`] it belongs to; [`BLOCK`] for a block that needs nothing more.
    pub kind: Arc<str>,
    pub state: BlockState,
    /// What its kind keeps with it, beside `type` and `state`: a colour, for one.
    pub data: Compound,
}

impl Camo {
    pub fn block(state: BlockState) -> Self {
        Self { kind: BLOCK.into(), state, data: Compound::new() }
    }

    /// The colours of its kind for the block's tint numbers; `None`: the block's own.
    pub fn tints(&self) -> Option<Vec<u32>> {
        kind(&self.kind)?.tints(self)
    }

    /// As it is saved and sent: the kind in `type`, the block in `state`, and what the kind keeps.
    pub fn write(&self, metadata: &dyn BlockMetadata) -> Compound {
        if &*self.kind != BLOCK {
            return self.written(metadata);
        }
        if let Some(tag) = WRITTEN.with_borrow(|last| Some(last.iter().find(|(camo, _)| camo == self)?.1.clone())) {
            return tag;
        }
        let tag = self.written(metadata);
        WRITTEN.with_borrow_mut(|last| remember(last, (self.clone(), tag.clone())));
        tag
    }

    fn written(&self, metadata: &dyn BlockMetadata) -> Compound {
        let mut tag = self.data.clone();
        tag.insert("type".into(), Tag::String((&*self.kind).into()));
        if &*self.kind == fluid::FLUID {
            return tag;
        }
        if let Some(state) = states::write(metadata, self.state) {
            tag.insert("state".into(), state);
        }
        tag
    }

    /// [`read`](Self::read) with what `host` knows.
    pub fn of(host: &dyn Host, tag: &Tag) -> Option<Self> {
        fluid::learn_saved(host, tag);
        Self::read(&host.block_states(), |id| host.block_key(id), tag)
    }

    /// `None` for an empty frame, and for a camo of a mod that isn't there any more.
    pub fn read(metadata: &dyn BlockMetadata, block: impl Fn(&str) -> Option<BlockKey>, tag: &Tag) -> Option<Self> {
        if let Some(camo) = READ.with_borrow(|last| Some(last.iter().find(|(from, _)| from == tag)?.1.clone())) {
            return Some(camo);
        }
        let Tag::Compound(parts) = tag else { return None };
        let Some(Tag::String(kind)) = tag.get("type") else { return None };
        let kind = kind.to_string_lossy();
        if kind == fluid::FLUID {
            return fluid::read(parts);
        }
        if kind == EMPTY || (kind != BLOCK && self::kind(&kind).is_none()) {
            return None;
        }
        let state = states::read(metadata, block, tag.get("state")?)?;
        let mut data = parts.clone();
        data.remove(&"type".into());
        data.remove(&"state".into());
        let camo = Self { kind: kind.into(), state, data };
        if &*camo.kind == BLOCK {
            READ.with_borrow_mut(|last| remember(last, (tag.clone(), camo.clone())));
        }
        Some(camo)
    }
}

/// The name of the block that a saved camo sounds like, for where nothing else of it can be read.
pub fn name(tag: &Tag) -> Option<String> {
    let Some(Tag::String(kind)) = tag.get("type") else { return None };
    let kind = kind.to_string_lossy();
    if kind == fluid::FLUID {
        return Some("minecraft:seagrass".into());
    }
    if kind != BLOCK && self::kind(&kind).is_none() {
        return None;
    }
    let name = states::name(tag.get("state")?)?;
    Some(if name.contains(':') { name } else { format!("minecraft:{name}") })
}

/// Another mod's kind of camo: a block with more to it than its state.
///
/// Used when a player clicks a frame with a block that [`takes`](Self::takes) says is of this kind. All other methods can stay as
/// they are.
pub trait CamoKind: Send + Sync + 'static {
    /// The name it is saved under. It has to be the one the original mod uses.
    fn id(&self) -> &str;

    /// Whether `stack` makes a camo of this kind.
    fn takes(&self, host: &dyn Host, stack: &ItemStack) -> bool;

    /// Whether this block can be put in a frame.
    fn valid(&self, host: &dyn Host, state: BlockState) -> bool;

    /// The camo that `player` makes: `camo` has the usual state of the block they hold.
    fn made(&self, host: &mut dyn ServerHost, player: PlayerRef, camo: Camo) -> Camo {
        let _ = (host, player);
        camo
    }

    /// Whether a saved camo of this kind is still right; a wrong one is left out, and the frame is empty. For what
    /// [`valid`](Self::valid) can't see: whether everything the kind keeps in `camo.data` is there.
    fn valid_saved(&self, host: &dyn Host, camo: &Camo) -> bool {
        self.valid(host, camo.state)
    }

    /// `data` as the original would save it again after reading it: only what the kind keeps, as the numbers they are.
    fn kept(&self, data: Compound) -> Compound {
        data
    }

    /// `player` clicks a frame that has `camo` with `stack`. `Some`: that takes its place, and the click has done its work, also
    /// when it is the same as before. Asked in the player's own game too, so it may not change anything itself.
    fn clicked(&self, host: &dyn Host, player: PlayerRef, hand: Hand, stack: &ItemStack, camo: &Camo) -> Option<Camo> {
        let _ = (host, player, hand, stack, camo);
        None
    }

    /// The colours (`0xRRGGBB`) for the tint numbers of the block's model. `None`: what the block has by itself.
    fn tints(&self, camo: &Camo) -> Option<Vec<u32>> {
        let _ = camo;
        None
    }
}

static KINDS: RwLock<Vec<Arc<dyn CamoKind>>> = RwLock::new(Vec::new());

/// Adds a kind of camo. For a mod's own `register` hook.
pub fn register(kind: impl CamoKind) {
    let mut kinds = KINDS.write().unwrap_or_else(|e| e.into_inner());
    if kinds.iter().all(|known| known.id() != kind.id()) {
        kinds.push(Arc::new(kind));
    }
}

pub fn kind(id: &str) -> Option<Arc<dyn CamoKind>> {
    KINDS.read().unwrap_or_else(|e| e.into_inner()).iter().find(|kind| kind.id() == id).cloned()
}

/// The other mods' kind that `stack` makes.
pub fn kind_for(host: &dyn Host, stack: &ItemStack) -> Option<Arc<dyn CamoKind>> {
    let kinds = KINDS.read().unwrap_or_else(|e| e.into_inner()).clone();
    kinds.into_iter().find(|kind| kind.takes(host, stack))
}

