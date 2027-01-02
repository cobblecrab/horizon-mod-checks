// Two tables of what stops somebody, and which of them the game uses now: `src/quick.rs`.
use ::horizon_world::block_collision::BlockCollisionRegistry;
use ::horizon_world::collision::CachedCollisionRegistry;
use ::horizon_world::registry::{BlockRegistry, BlockStateId, BlockTableFile};
use ::mod_framedblocks::quick;
use ::std::collections::HashSet;
use ::std::path::{Path, PathBuf};
use ::std::sync::{Arc, Mutex, OnceLock};

type Table = BlockCollisionRegistry<'static>;

/// Where the game's tables for this set of mods are.
static ROOT: Mutex<Option<PathBuf>> = Mutex::new(None);
/// The game's own table, and the one without the quiet frames, once it's read.
static BOTH: OnceLock<(Arc<Table>, OnceLock<Table>)> = OnceLock::new();

pub(crate) fn at(root: &Path) {
    *ROOT.lock().unwrap_or_else(|e| e.into_inner()) = Some(root.to_path_buf());
}

fn read(root: &Path, registry: &'static BlockRegistry) -> ::std::io::Result<Option<Table>> {
    let mut file = ::std::fs::read(root.join("cached-collision.nbt"))?;
    let names: HashSet<&str> = quick::quiet().collect();
    if quick::without(&mut file, |id| registry.state(BlockStateId(id)).is_some_and(|state| names.contains(&*state.name))).is_none() {
        return Ok(None);
    }
    let file = BlockTableFile::read(&file, registry)?;
    let cached = CachedCollisionRegistry::from_table(file.table("collision")?)?;
    BlockCollisionRegistry::new(Arc::new(cached)).map(Some)
}

/// The table for this tick. Until the second one is read, and whenever something about it isn't as expected, the game's own stays.
pub(crate) fn table(own: &Arc<Table>) -> Option<&'static Table> {
    let (known, quiet) = BOTH.get_or_init(|| {
        let root = ROOT.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let registry = own.registry();
        ::std::thread::spawn(move || {
            let made = root.map(|root| read(&root, registry));
            match made {
                Some(Ok(Some(table))) => {
                    if let Some((_, quiet)) = BOTH.get() {
                        let _ = quiet.set(table);
                    }
                }
                Some(Err(error)) => ::log::warn!("FramedBlocks-H: the table of what stops somebody: {error}"),
                _ => ::log::warn!("FramedBlocks-H: couldn't read the table of what stops somebody; many animals on frames cost more time"),
            }
        });
        (own.clone(), OnceLock::new())
    });
    if !Arc::ptr_eq(known, own) {
        return None;
    }
    if quick::asks() { Some(&**known) } else { quiet.get() }
}
