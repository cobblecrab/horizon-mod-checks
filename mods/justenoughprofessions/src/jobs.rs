//! Which job a villager gets from which block: `NeoForgeProfessionPlugin.registerRecipes`.
use mod_api::{ClientHost, HostBlockStates, Identifier, ItemKey};
use std::collections::HashMap;
use std::hash::{BuildHasher, RandomState};
use std::sync::{Mutex, OnceLock, PoisonError};

/// A villager without a job, `VillagerProfession.NONE`.
const NONE: &str = "minecraft:none";

/// A job, and the kinds of work site where a villager takes it.
#[derive(Clone, Debug, PartialEq)]
pub struct Job {
    /// Such as `minecraft:farmer`.
    pub id: String,
    /// Kinds of work site, such as `minecraft:farmer`: that one is a composter.
    pub sites: Vec<String>,
}

static JOBS: Mutex<Vec<Job>> = Mutex::new(Vec::new());

/// The game's side (`src/game/jobs.rs`) says what jobs there are.
pub fn set(jobs: Vec<Job>) {
    *JOBS.lock().unwrap_or_else(PoisonError::into_inner) = jobs;
}

/// `ProfessionWrapper`: a job, and the blocks that give it, as items.
pub struct Entry {
    pub job: Identifier,
    pub blocks: Vec<ItemKey>,
}

/// Every job that a block gives.
pub fn entries(host: &dyn ClientHost) -> Vec<Entry> {
    let jobs = JOBS.lock().unwrap_or_else(PoisonError::into_inner).clone();
    let sites = sites(host);
    order(with_blocks(&jobs, &sites)).into_iter().filter_map(|(job, blocks)| Some(Entry { job: Identifier::parse(&job).ok()?, blocks })).collect()
}

/// The blocks of each kind of work site. Minecraft's own come first: mods add theirs behind them.
fn sites(host: &dyn ClientHost) -> HashMap<String, Vec<ItemKey>> {
    let mut sites: HashMap<String, Vec<ItemKey>> = HashMap::new();
    let mut blocks = host.registry_entries("minecraft:block").unwrap_or_default();
    blocks.sort_by_key(|id| id.namespace() != "minecraft");
    let states = host.block_states();
    for id in blocks {
        let Some(block) = host.block_key(&id.to_string()) else { continue };
        for state in states.states_of(block).into_iter().flat_map(|all| all.iter()) {
            // A block without an item, such as lava in a cauldron, still counts as the item it gives.
            if let Some(site) = states.poi_type(state)
                && let Some(item) = host.block_item(block)
            {
                let items = sites.entry(site.to_string()).or_default();
                if items.last() != Some(&item) {
                    items.push(item);
                }
            }
        }
    }
    sites
}

/// The jobs with at least one block, each block once.
fn with_blocks<T: Copy + PartialEq>(jobs: &[Job], sites: &HashMap<String, Vec<T>>) -> Vec<(String, Vec<T>)> {
    let mut all = Vec::new();
    for job in jobs.iter().filter(|job| job.id != NONE) {
        let mut blocks = Vec::new();
        for &block in job.sites.iter().filter_map(|site| sites.get(site)).flatten() {
            if !blocks.contains(&block) {
                blocks.push(block);
            }
        }
        if !blocks.is_empty() {
            all.push((job.id.clone(), blocks));
        }
    }
    all
}

/// The original asks Java for the jobs in no order at all. Java then gives another one each time the
/// game starts, and the same one until it closes.
fn order<T>(mut jobs: Vec<(String, T)>) -> Vec<(String, T)> {
    static START: OnceLock<RandomState> = OnceLock::new();
    let start = START.get_or_init(RandomState::new);
    jobs.sort_by_key(|(id, _)| start.hash_one(id));
    jobs
}

#[cfg(test)]
mod tests {
    use super::*;

    fn job(id: &str, sites: &[&str]) -> Job {
        Job { id: id.into(), sites: sites.iter().map(|site| site.to_string()).collect() }
    }

    #[test]
    fn a_job_shows_each_of_its_blocks_once() {
        let jobs = [
            job("minecraft:none", &["minecraft:mason"]),
            job("minecraft:nitwit", &[]),
            job("minecraft:mason", &["minecraft:mason"]),
            job("bees:keeper", &["bees:hive", "minecraft:mason", "bees:nobody_has_it"]),
        ];
        let sites = HashMap::from([("minecraft:mason".to_string(), vec!["stonecutter"]), ("bees:hive".to_string(), vec!["hive", "stonecutter", "hive"])]);
        let shown = with_blocks(&jobs, &sites);
        assert_eq!(shown, [("minecraft:mason".to_string(), vec!["stonecutter"]), ("bees:keeper".to_string(), vec!["hive", "stonecutter"])]);
    }

    #[test]
    fn the_order_stays_until_the_game_closes() {
        let jobs = || (0..13).map(|n| (format!("minecraft:{n}"), n)).collect::<Vec<_>>();
        let first = order(jobs());
        let mut other_way_round = jobs();
        other_way_round.reverse();
        assert_eq!(first, order(other_way_round));
        let mut all = first;
        all.sort_by_key(|(_, n)| *n);
        assert_eq!(all, jobs());
    }
}
