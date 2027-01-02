//! The server's side: what using the compass and its messages do, and the search in every tick.
use std::collections::{HashSet, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use mod_api::{
    BlockKey, HostBlockStates, ConsoleLevel, ContainerClickEvent, EntityRef, Host, Identifier, ItemEntityRef, ItemKey, ItemStack, LevelRef, PackType, PayloadCodec,
    PayloadDecodeError, PayloadReader, PayloadWriter, PlayerRef, ServerHost, ToClient, payload_schema_leaf,
};

use crate::carried::{self, Before, Carried, Pressed, Spot};
use crate::question::{self, World};
use crate::search::{Change, Chunk, Compasses, Ground, Id, Plan, Search};
use crate::structures::{self, Catalogue, Costs, Spread};
use crate::{ID, compass, settings};

/// `SearchPacket`.
#[derive(Clone, Debug, PartialEq)]
pub struct SearchFor {
    pub structure: String,
    pub is_group: bool,
}

/// Who sends a name that can't be one is thrown out, as in the original.
impl PayloadCodec for SearchFor {
    fn encode(&self, out: &mut PayloadWriter) {
        out.string(&self.structure);
        out.bool(self.is_group);
    }
    fn decode(input: &mut PayloadReader<'_>) -> Result<Self, PayloadDecodeError> {
        let structure = structures::whole_id(&input.string()?).ok_or(PayloadDecodeError::InvalidValue)?;
        Ok(Self { structure, is_group: input.u8()? != 0 })
    }
    fn schema(_: &mut Vec<std::any::TypeId>) -> u64 {
        payload_schema_leaf("explorerscompass:search/2")
    }
}

/// `SearchForNextPacket`.
#[derive(PayloadCodec, Clone, Debug, PartialEq)]
pub struct SearchNext {}

/// `TeleportPacket`.
#[derive(PayloadCodec, Clone, Debug, PartialEq)]
pub struct GoThere {}

/// `SyncPacket`: what the server tells a player who opens the list.
#[derive(PayloadCodec, Clone, Debug, Default, PartialEq)]
pub struct News {
    pub can_teleport: bool,
    pub max_next_searches: i32,
    pub infinite_xp: bool,
    pub structures: Vec<Structure>,
}

#[derive(PayloadCodec, Clone, Debug, Default, PartialEq)]
pub struct Structure {
    pub id: String,
    /// Where it can be.
    pub dimensions: Vec<String>,
    pub group: String,
    /// The levels a search for it costs.
    pub levels: i32,
}

/// A level without ground of its own, where nothing starts.
struct Nothing(i64);

impl Ground for Nothing {
    fn seed(&self) -> i64 {
        self.0
    }
    fn rings(&self, _: &str) -> Vec<Chunk> {
        Vec::new()
    }
    fn start(&self, _: &[String], _: Chunk) -> Option<String> {
        None
    }
}

/// What the players want of the search, for the end of the tick.
enum Order {
    Begin(Plan),
    /// Everybody's search stops.
    Stop,
}

pub struct Server {
    pub compass: OnceLock<ItemKey>,
    pub sync: OnceLock<ToClient<News>>,
    /// What the open world has.
    known: Mutex<Option<Arc<(Catalogue, World)>>>,
    /// The structures that never show in the list, and whether that has to be read again.
    hidden: Mutex<HashSet<String>>,
    hidden_is_old: AtomicBool,
    orders: Mutex<VecDeque<Order>>,
    search: Mutex<Option<Search>>,
    carried: Mutex<Carried>,
    /// Whether there is anything to look after. Most of the time there isn't.
    busy: AtomicBool,
    last: AtomicU64,
    began: Mutex<Option<Instant>>,
}

fn lock<T>(what: &Mutex<T>) -> MutexGuard<'_, T> {
    what.lock().unwrap_or_else(PoisonError::into_inner)
}

/// `LOGGER.info`.
fn log(line: &str) {
    say!("[{ID}] {line}");
}

/// Eight letters and digits, another one each time the game starts (`RandomStringUtils.random`).
fn name() -> String {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    format!("{:08x}", (now.as_nanos() as u32) ^ std::process::id().rotate_left(16))
}

/// The compasses, as the search sees them. The lock is only held for a moment each time: the search may take long.
struct Seen<'a>(&'a Mutex<Carried>);

impl Compasses for Seen<'_> {
    fn holds(&mut self, id: Id) -> bool {
        lock(self.0).holds(id)
    }
    fn change(&mut self, id: Id, change: Change) {
        lock(self.0).change(id, change);
    }
}

/// The time the original gives its search in a tick that began `past` ago (`WorldWorkerManager.tick`).
fn time(past: Duration) -> Duration {
    Duration::from_millis(50_u64.saturating_sub(past.as_millis() as u64).max(10))
}

impl Default for Server {
    fn default() -> Self {
        Self {
            compass: OnceLock::new(),
            sync: OnceLock::new(),
            known: Mutex::default(),
            hidden: Mutex::default(),
            hidden_is_old: AtomicBool::new(true),
            orders: Mutex::default(),
            search: Mutex::new(Some(Search::new(name(), log))),
            carried: Mutex::default(),
            busy: AtomicBool::new(false),
            last: AtomicU64::new(0),
            began: Mutex::default(),
        }
    }
}

/// Every file of a kind in the world's data packs, in the game's order.
fn files(host: &dyn Host, folder: &str) -> Vec<(String, Vec<u8>)> {
    let ids = host.list_resources(PackType::ServerData, folder, ".json");
    ids.into_iter()
        .filter_map(|id| {
            let json = host.resource(PackType::ServerData, &id)?;
            let path = id.path().strip_prefix(folder)?.strip_prefix('/')?.strip_suffix(".json")?;
            Some((format!("{}:{path}", id.namespace()), json))
        })
        .collect()
}

impl Server {
    fn is_compass(&self, stack: &ItemStack) -> bool {
        self.compass.get() == Some(&stack.item())
    }

    /// The server opened its worlds. A region doesn't see the files of the world's own data packs, so with regions on what
    /// those say has to be read here.
    pub fn started(&self, host: &mut dyn ServerHost) {
        if let Some(level) = host.level("minecraft:overworld") {
            self.known(host, level);
        }
        self.read_hidden(host);
    }

    /// The tags are other ones, after `/reload` too.
    pub fn tags_changed(&self) {
        self.hidden_is_old.store(true, Ordering::SeqCst);
    }

    fn read_hidden(&self, host: &mut dyn ServerHost) {
        if !self.hidden_is_old.swap(false, Ordering::SeqCst) {
            return;
        }
        if let Some(level) = host.level("minecraft:overworld") {
            let hidden = question::hidden(host, level);
            *lock(&self.hidden) = hidden;
        }
    }

    /// The structures of the open world. They never change while it is open.
    fn known(&self, host: &mut dyn ServerHost, level: LevelRef) -> Option<Arc<(Catalogue, World)>> {
        let mut known = lock(&self.known);
        if let Some(known) = &*known {
            return Some(known.clone());
        }
        let mut structures = files(host, "worldgen/structure");
        let mut sets = files(host, "worldgen/structure_set");
        let world = question::world(host, level, Catalogue::tags(&structures))?;
        if let Some(there) = &world.structures {
            structures.retain(|(id, _)| there.contains(id));
        }
        if let Some(there) = &world.sets {
            sets.retain(|(id, _)| there.contains(id));
        }
        let tags = &world.tags;
        let catalogue = Catalogue::read(&structures, &sets, world.dimensions.clone(), |tag| tags.get(tag).cloned().unwrap_or_default());
        let now = Arc::new((catalogue, world));
        *known = Some(now.clone());
        Some(now)
    }

    /// `PlayerUtils.canTeleport`.
    fn can_teleport(host: &mut dyn ServerHost, level: LevelRef, player: u128) -> bool {
        let rights = question::rights(host, level, player);
        rights.cheats || rights.operator
    }

    /// Opening the list: what the player's game has to know for it. An error is a setting the original can't use either.
    pub fn tell(&self, host: &mut dyn ServerHost, player: u128) -> Result<(), String> {
        let Some(player) = host.player(player) else { return Ok(()) };
        let Some(level) = player.level(host) else { return Ok(()) };
        let settings = settings::common();
        let can_teleport = settings.allow_teleport && Self::can_teleport(host, level, player.uuid());
        let known = self.known(host, level).ok_or("the game didn't tell which structures there are")?;
        let blacklist = settings.structure_blacklist.as_ref().map_err(|error| error.told())?;
        let allowed = known.0.allowed(blacklist, &lock(&self.hidden)).map_err(|error| error.to_string())?;
        let costs = Costs::try_from(&*settings)?;
        let structures = allowed.into_iter().map(|id| {
            Ok(Structure {
                dimensions: known.0.dimensions(&id),
                group: known.0.group_of(&id).unwrap_or_default().to_owned(),
                levels: costs.of(&id).map_err(|error| error.to_string())?,
                id,
            })
        });
        let news = News {
            can_teleport,
            max_next_searches: settings.max_next_searches,
            infinite_xp: player.has_infinite_materials(host) == Some(true),
            structures: structures.collect::<Result<_, String>>()?,
        };
        let Some(sync) = self.sync.get() else { return Ok(()) };
        sync.send(host, player, &news).map(|_| ()).map_err(|error| format!("{error:?}"))
    }

    /// Used while crouching: everybody's search stops, and this compass is empty again.
    pub fn stop(&self, host: &mut dyn ServerHost, spot: Spot) {
        carried::catch_up(&self.carried, host);
        lock(&self.orders).push_back(Order::Stop);
        self.busy.store(true, Ordering::SeqCst);
        lock(&self.carried).hush(spot);
        spot.edit(host, compass::clear);
    }

    /// `searchForStructure` and `searchForNextStructure`.
    pub fn search(&self, host: &mut dyn ServerHost, player: PlayerRef, wanted: Option<SearchFor>) -> Result<(), String> {
        let Some(&item) = self.compass.get() else { return Ok(()) };
        let Some((spot, stack)) = carried::held(host, player.uuid(), item) else { return Ok(()) };
        carried::catch_up(&self.carried, host);
        let settings = settings::common();
        if compass::is_broken(&stack, settings.compass_durability) {
            return Ok(());
        }
        let (Some(level), Some(at)) = (player.level(host), player.entity().position(host)) else { return Ok(()) };
        let known = self.known(host, level).ok_or("the game didn't tell which structures there are")?;
        // What the compass shows, what is searched and what is paid for: the group, or for the next one of a group the
        // structure that was found last.
        let (shown, asked, is_group, found_before) = match wanted {
            Some(wanted) => (wanted.structure.clone(), wanted.structure, wanted.is_group, Vec::new()),
            None => {
                let found = stack.get(&compass::STRUCTURE_ID).zip(stack.get(&compass::PREV_POS));
                let Some((structure, before)) = found else { return Ok(()) };
                let structure = structures::whole_id(&structure).ok_or_else(|| format!("{structure} can't be the name of a structure"))?;
                let is_group = stack.get(&compass::IS_GROUP).unwrap_or(false);
                let shown = match is_group {
                    true => known.0.group_of(&structure).ok_or_else(|| format!("{structure} isn't there any more"))?.to_owned(),
                    false => structure.clone(),
                };
                (shown, structure, is_group, before)
            }
        };
        spot.edit(host, |stack| compass::searching(stack, &shown, is_group));
        let structures = if is_group { known.0.group(&shown) } else { vec![shown] };
        // Only the Overworld of a flat world is limited to some sets, its Nether and End have them all.
        let only = known.1.only.as_ref().filter(|_| level.dimension_id() == "minecraft:overworld");
        let placements = known.0.placements(&structures, level.dimension_id(), only);
        let rings = placements.iter().any(|(set, _)| matches!(set.spread, Spread::Rings));
        let ground = question::ground(host, level, rings).unwrap_or_else(|| Arc::new(Nothing(0)));
        let id = self.last.fetch_add(1, Ordering::Relaxed) + 1;
        let start = at.map(|at| at.floor() as i32);
        lock(&self.carried).begin(id, spot);
        let plan = Plan { id, start, asked: asked.clone(), is_group, placements, ground, found_before };
        lock(&self.orders).push_back(Order::Begin(plan));
        self.busy.store(true, Ordering::SeqCst);
        let levels = Costs::try_from(&*settings)?.of(&asked).map_err(|error| error.to_string())?;
        if levels > 0 && player.has_infinite_materials(host) != Some(true) {
            player.give_levels(host, -levels);
        }
        Ok(())
    }

    /// `TeleportPacket.handle`.
    pub fn teleport(&self, host: &mut dyn ServerHost, player: PlayerRef) -> Result<(), String> {
        let Some(&item) = self.compass.get() else { return Ok(()) };
        let Some((_, stack)) = carried::held(host, player.uuid(), item) else { return Ok(()) };
        let Some(level) = player.level(host) else { return Ok(()) };
        let settings = settings::common();
        if !settings.allow_teleport || !Self::can_teleport(host, level, player.uuid()) {
            let name = player.name(host).unwrap_or_default();
            let line = format!("Player {name} tried to teleport but does not have permission.");
            let _ = host.messages().console_log(ID, ConsoleLevel::Warn, &line);
            return Ok(());
        }
        if compass::state(&stack) != Some(compass::FOUND) {
            return Ok(());
        }
        let [x, z] = [compass::FOUND_X, compass::FOUND_Z].map(|at| compass::number(&stack, &at));
        // Asking for a block there makes the ground in Java, if nobody was there yet.
        if level.block_state(host, [x, 64, z]).is_none() {
            level.load_chunk(host, [x >> 4, z >> 4]);
        }
        let height = level.height(host).unwrap_or((-64, 384));
        let fire: Vec<BlockKey> = host.tags().key(&fire()).and_then(|tag| host.tags().blocks(tag)).unwrap_or_default();
        let free = |y: i32| {
            // Above and below the world there is only air.
            let Some(state) = level.block_state(host, [x, y, z]).filter(|_| inside(height, y)) else { return true };
            let states = host.block_states();
            states.is_air(state) == Some(true) || fire.contains(&state.block()) || states.replaceable(state) == Some(true)
        };
        let y = landing(level.sea_level(host).unwrap_or(63), height, free);
        let entity = player.entity();
        let rotation = entity.rotation(host);
        entity.stop_riding(host);
        entity.teleport_to(host, [x, y, z].map(f64::from), rotation);
        Ok(())
    }

    /// A player clicks in a menu.
    pub fn clicked(&self, event: &ContainerClickEvent<'_>) {
        if !self.busy.load(Ordering::Relaxed) || !matches!(event.mode, 0 | 2) || event.slot < 0 {
            return;
        }
        let slot = event.slot as usize;
        let mut click = Before {
            player: event.player,
            slot: None,
            button: event.button,
            mode: event.mode,
            slot_is_empty: event.clicked.is_none(),
            pointer_is_empty: event.carried.is_none(),
        };
        if event.window != 0 {
            lock(&self.carried).pressed(Pressed { window: event.window, slot, click });
            return;
        }
        click.slot = carried::own(slot).and_then(|backing| carried::spot(event.player, backing));
        lock(&self.carried).clicked(&click.does());
    }

    /// A player swaps what is in their hands.
    pub fn swapped_hands(&self, host: &dyn ServerHost, player: u128) {
        if !self.busy.load(Ordering::Relaxed) {
            return;
        }
        let Some(selected) = host.player(player).and_then(|player| player.selected_slot(host)) else { return };
        let hands = [selected as i32, carried::OFF_HAND].map(|slot| Spot::Slot { player, slot });
        lock(&self.carried).swapped(hands[0], hands[1]);
    }

    /// The creative inventory sends a new item for a slot.
    pub fn replaced(&self, player: u128, slot: i32) {
        if self.busy.load(Ordering::Relaxed) {
            lock(&self.carried).put(Spot::Slot { player, slot });
        }
    }

    /// A player is about to die, with everything still in their slots.
    pub fn died(&self, host: &mut dyn ServerHost, player: EntityRef) {
        if self.busy.load(Ordering::Relaxed) {
            carried::falls(&self.carried, host, player);
        }
    }

    /// A player is about to leave the game.
    pub fn leaves(&self, player: u128) {
        if self.busy.load(Ordering::Relaxed) {
            lock(&self.carried).left(player);
        }
    }

    /// Something came into the world.
    pub fn joined(&self, host: &dyn ServerHost, find: impl FnOnce() -> Option<ItemEntityRef>) {
        if !self.busy.load(Ordering::Relaxed) || !lock(&self.carried).is_falling() {
            return;
        }
        let Some(item) = find() else { return };
        if let Some(stack) = item.stack(host).filter(|stack| self.is_compass(stack)) {
            lock(&self.carried).fell(item, &stack);
        }
    }

    /// Before anything of a tick happens.
    pub fn tick_begins(&self) {
        *lock(&self.began) = Some(Instant::now());
    }

    /// In every part of the server, after its tick.
    pub fn look(&self, host: &mut dyn ServerHost) {
        if !self.busy.load(Ordering::Relaxed) {
            return;
        }
        if let Some(&item) = self.compass.get() {
            carried::look(&self.carried, host, item);
        }
    }

    /// At the end of a tick: the search (`ServerTickEvent.Post`). With regions on, those can go on with their players meanwhile.
    pub fn tick_ends(&self, host: &mut dyn ServerHost) {
        self.read_hidden(host);
        if !self.busy.load(Ordering::Relaxed) {
            return;
        }
        let Some(mut search) = lock(&self.search).take() else { return };
        let settings = settings::common();
        let mut seen = Seen(&self.carried);
        let orders = std::mem::take(&mut *lock(&self.orders));
        for order in orders {
            match order {
                Order::Begin(plan) => {
                    lock(&self.carried).known(plan.id);
                    search.begin(plan, &settings, &mut seen);
                }
                Order::Stop => search.stop_and_clear(),
            }
        }
        let past = lock(&self.began).map_or(Duration::ZERO, |began| began.elapsed());
        search.work(Instant::now() + time(past), &settings, &mut seen);
        lock(&self.carried).keep(&search.ids());
        let idle = search.is_idle();
        *lock(&self.search) = Some(search);
        self.look(host);
        lock(&self.carried).grow_old();
        if idle {
            // First off, then the look: a region that asks for a search in between puts it on again itself.
            self.busy.store(false, Ordering::SeqCst);
            if !lock(&self.carried).is_empty() || !lock(&self.orders).is_empty() {
                self.busy.store(true, Ordering::SeqCst);
            }
        }
    }

    /// A world opens or closes.
    pub fn forget(&self) {
        *lock(&self.known) = None;
        *lock(&self.carried) = Carried::default();
        lock(&self.orders).clear();
        if let Some(search) = &mut *lock(&self.search) {
            search.forget();
        }
        self.busy.store(false, Ordering::Relaxed);
    }
}

fn fire() -> Identifier {
    Identifier::parse("minecraft:fire").unwrap_or_else(|_| unreachable!("a right name"))
}

fn inside((bottom, height): (i32, i32), y: i32) -> bool {
    (bottom..bottom + height).contains(&y)
}

/// `findValidTeleportHeight`: from sea level up and down at once, to the first place with room to stand.
fn landing(sea: i32, height: (i32, i32), free: impl Fn(i32) -> bool) -> i32 {
    let valid = |y: i32| free(y) && free(y + 1) && !free(y - 1);
    let (mut up, mut down) = (sea, sea);
    while (inside(height, up) || inside(height, down)) && !(valid(up) || valid(down)) {
        up += 1;
        down -= 1;
    }
    if valid(up) {
        up
    } else if valid(down) {
        down
    } else {
        256
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_search_gets_what_is_left_of_a_tick() {
        let of = |past: u64| time(Duration::from_millis(past)).as_millis();
        assert_eq!([of(0), of(12), of(39), of(40), of(41), of(400)], [50, 38, 11, 10, 10, 10]);
    }

    #[test]
    fn a_player_lands_where_there_is_room_to_stand() {
        let world = (-64, 384);
        let ground = |solid: &'static [(i32, i32)]| move |y: i32| !solid.iter().any(|&(low, high)| (low..high).contains(&y));
        // Hills, a hole in the ground, and the bottom of the sea.
        assert_eq!(landing(63, world, ground(&[(-64, 80)])), 80);
        assert_eq!(landing(63, world, ground(&[(-64, 40)])), 40);
        // As far up as down: up comes first.
        assert_eq!(landing(63, world, ground(&[(-64, 60), (65, 66)])), 66);
        // A gap one block high is no room.
        assert_eq!(landing(63, world, ground(&[(-64, 64), (65, 70)])), 70);
        // The ceiling of the Nether, and nothing at all.
        assert_eq!(landing(32, (0, 256), ground(&[(0, 256)])), 256);
        assert_eq!(landing(0, (0, 256), ground(&[])), 256);
    }
}
