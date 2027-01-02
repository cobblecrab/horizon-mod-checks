//! Which biome goes where: other mods and data packs can put biomes in a dimension, in the original's own order and with
//! its regions, which share the land out between them.
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use serde_json::{Map, Value, json};

use crate::java_order::{hash_map_order, identifier_hash, identifier_order};
use crate::json::{Read, field, float, full, id, int, int_or, ours, range, text};
use crate::predicate;
use crate::world::World;

pub const INJECTORS: &str = "lithostitched/biome_injector";
pub const REGIONS: &str = "lithostitched/region";
/// The lists of points the game has by name.
pub const PRESETS: &str = "presets";
/// The files that say which of those lists a name stands for.
const LISTS: &str = "multi_noise_biome_source_parameter_lists";

/// Temperature, humidity, continentalness, erosion, depth and weirdness, in ten thousandths.
pub type Climate = [i64; 6];

const CLIMATE: [&str; 6] = ["temperature", "humidity", "continentalness", "erosion", "depth", "weirdness"];

/// From and to of each part of a climate, and how much further away the point counts.
#[derive(Clone, Debug, PartialEq)]
pub struct Point {
    pub sides: [(i64, i64); 6],
    pub offset: i64,
}

/// Finds the point of a list that is closest to a climate, as the game does.
pub trait Nearest: Send + Sync {
    fn nearest(&self, climate: Climate) -> usize;
}

pub trait Lists {
    fn list(&self, points: Vec<Point>) -> Read<Arc<dyn Nearest>>;
}

/// One place, for which the numbers are only worked out once somebody asks.
pub trait Spot {
    fn climate(&mut self) -> Climate;
    /// The value here of the density function with this number in `Injected::densities`.
    fn density(&mut self, number: usize) -> f64;
}

/// The points of a list with the biome of each, by its number in `Injected::names`.
struct List {
    nearest: Arc<dyn Nearest>,
    biomes: Vec<u16>,
}

impl List {
    fn at(&self, spot: &mut dyn Spot) -> u16 {
        self.biomes[self.nearest.nearest(spot.climate())]
    }
}

enum Asked {
    Climate(usize),
    Density(usize),
}

/// The original's `ParameterMap`.
struct When {
    values: Vec<(Asked, (f64, f64))>,
    region: Option<String>,
}

impl When {
    fn holds(&self, spot: &mut dyn Spot, known: &mut [Option<f64>], region: &str) -> bool {
        if self.region.as_deref().is_some_and(|asked| asked != region) {
            return false;
        }
        self.values.iter().all(|(asked, (least, most))| {
            let value = match asked {
                Asked::Climate(part) => spot.climate()[*part] as f64 / 10000.0,
                Asked::Density(number) => *known[*number].get_or_insert_with(|| spot.density(*number)),
            };
            value >= *least && value <= *most
        })
    }
}

/// Which region starts at which number, for one biome, and all their weights together.
struct Shares {
    from: Vec<(i32, String)>,
    all: i32,
}

/// What a dimension's biomes go through.
pub struct Injected {
    /// Every biome in here, first the ones there can be, in the order in which the original names them: the game works
    /// out from that order which feature gets which luck.
    pub names: Vec<String>,
    /// How many of them there can be. The rest are replaced everywhere.
    pub possible: usize,
    /// The density functions it asks for.
    pub densities: Vec<Value>,
    /// The dimension's own points with the added ones; `None` where its biomes come from somewhere else.
    own: Option<List>,
    force: Vec<(When, u16)>,
    layouts: Vec<(When, List)>,
    partly: Vec<(When, BTreeSet<String>, u16)>,
    fully: Vec<(BTreeSet<String>, u16)>,
    regions: BTreeMap<String, Shares>,
    /// The number of the region function in `densities`.
    region: Option<usize>,
}

const NO_REGIONS: &str = "lithostitched:error/no_regions";
const NONE_IN_RANGE: &str = "lithostitched:error/no_regions_in_range";

impl Injected {
    /// The biome at a place where the dimension by itself has `parent`; `None` when it stays that.
    pub fn biome(&self, parent: &str, spot: &mut dyn Spot) -> Option<u16> {
        let mut number = self.own.as_ref().map(|own| own.at(spot));
        let name = |number: Option<u16>| number.map_or(parent, |number| &self.names[usize::from(number)]);
        let mut known = vec![None; self.densities.len()];
        let region = self.region_at(name(number), spot, &mut known).0;
        if let Some((_, biome)) = self.force.iter().find(|(when, _)| when.holds(spot, &mut known, region)) {
            return Some(*biome);
        }
        if let Some((_, list)) = self.layouts.iter().find(|(when, _)| when.holds(spot, &mut known, region)) {
            number = Some(list.at(spot));
        }
        let partly = self.partly.iter().find(|(when, targets, _)| {
            targets.contains(name(number)) && when.holds(spot, &mut known, region)
        });
        if let Some((.., biome)) = partly {
            number = Some(*biome);
        }
        let fully = self.fully.iter().find(|(targets, _)| targets.contains(name(number)));
        fully.map(|(_, biome)| *biome).or(number)
    }

    /// The region and its number, for the biome that is there by itself.
    fn region_at(&self, biome: &str, spot: &mut dyn Spot, known: &mut [Option<f64>]) -> (&str, i32) {
        let (Some(shares), Some(function)) = (self.regions.get(biome), self.region) else {
            return (NO_REGIONS, -1);
        };
        let value = *known[function].get_or_insert_with(|| spot.density(function));
        let value = (value.clamp(0.0, 1.0) * f64::from(shares.all) + 1.0) as i32;
        if shares.from.is_empty() {
            return (NO_REGIONS, value);
        }
        (shares.from.iter().rev().find(|(from, _)| *from <= value).map_or(NONE_IN_RANGE, |(_, name)| name), value)
    }

    /// The line on the F3 screen.
    pub fn region_line(&self, parent: &str, spot: &mut dyn Spot) -> String {
        let number = self.own.as_ref().map(|own| own.at(spot));
        let biome = number.map_or(parent, |number| &self.names[usize::from(number)]);
        let (region, value) = self.region_at(biome, spot, &mut vec![None; self.densities.len()]);
        format!("Region: {region} (Raw value: {value})")
    }
}

/// A dimension after the injectors: its own file, in which its biomes come from us, and what they go through.
pub struct Dimension {
    pub stem: Value,
    pub injected: Injected,
}

/// What `BiomeInjectorManager` does when a world starts, for one dimension. `parents` gives the biomes a source that has
/// no points can have.
pub fn dimension(
    world: &mut World,
    lists: &dyn Lists,
    id: &str,
    stem: &Value,
    parents: impl Fn(&Value) -> Vec<String>,
) -> Option<Dimension> {
    let mut found: Vec<(String, Value)> = Vec::new();
    let names = world.registry(INJECTORS).ids();
    let mut files: Vec<(String, Value)> =
        names.into_iter().filter_map(|name| Some((name.clone(), world.get(INJECTORS, &name)?.clone()))).collect();
    let written = files.len();
    files.extend(crate::api::injectors(world));
    for (number, (name, file)) in files.into_iter().enumerate() {
        if number >= written && found.iter().any(|(other, _)| *other == name) {
            continue;
        }
        match here(world, &file, id) {
            Ok(true) => found.push((name, file)),
            Ok(false) => {}
            Err(error) => world.note(format!("Couldn't read biome injector {name}: {error}")),
        }
    }
    found.sort_by(|(a, _), (b, _)| identifier_order(a, b));
    // The original keeps them in a HashMap, whose order counts where two have the same priority.
    let found = hash_map_order(found, |(name, _)| identifier_hash(name));
    if found.is_empty() || full(stem["generator"]["type"].as_str()?) != "minecraft:noise" {
        return None;
    }
    let source = root(&stem["generator"]["biome_source"]).clone();
    let kind = full(source["type"].as_str()?);
    if world.tag("worldgen/biome_source", "lithostitched:cannot_inject_into").contains(&kind) {
        return None;
    }
    let count = found.len();
    let mut making = Making { world, lists, names: Vec::new(), densities: Vec::new() };
    let injected = match making.injected(id, &source, &kind, found, parents) {
        Ok(injected) => injected,
        Err(error) => {
            making.world.note(format!("Couldn't put biomes in {id}: {error}"));
            return None;
        }
    };
    if injected.own.is_none() {
        let name = kind.split_once(':').map_or(&*kind, |(_, name)| name);
        world.debug(|| format!("Biome source is not a MultiNoiseBiomeSource instance, got {name}. add_points injectors will not run."));
    }
    world.debug(|| format!("Applying {count} biome injections for dimension {id}"));
    let config = json!({"world": world.key, "dimension": id});
    // Where we have the points ourselves the game needn't look anything up before it asks us.
    let base = match &injected.own {
        Some(_) => json!({"type": "minecraft:fixed", "biome": injected.names.first()?}),
        None => source,
    };
    let mut stem = stem.clone();
    stem["generator"]["biome_source"] = json!({"type": "lithostitched:injector", "base": base, "config": config});
    Some(Dimension { stem, injected })
}

/// What a world saved with the original has around a dimension's own source of biomes.
/// The file of a list of biomes, by its name or written out.
fn file(world: &mut World, preset: &Value) -> Option<Value> {
    match preset {
        Value::String(name) => world.get(LISTS, &full(name)).cloned(),
        written => Some(written.clone()),
    }
}

/// A dimension with the biomes the original gives it before any injector: a file's own `lithostitched:biomes`, and the
/// overworld's list for an old one that ends in `lithostitched:migration_biome`. `None` where nothing changes.
pub fn settled(world: &mut World, stem: &Value) -> Option<Value> {
    let source = root(&stem["generator"]["biome_source"]);
    if full(source["type"].as_str()?) != "minecraft:multi_noise" {
        return None;
    }
    let mut preset = source.get("preset").cloned();
    let overworld = Value::String("minecraft:overworld".to_owned());
    if let Some(last) = source["biomes"].as_array().and_then(|list| list.last()) {
        let old = file(world, &overworld)?["lithostitched:migration_biome"].as_str().map(full)?;
        if full(last["biome"].as_str()?) != old {
            return None;
        }
        preset = Some(overworld);
    }
    let preset = preset?;
    let own = file(world, &preset).and_then(|file| file.get("lithostitched:biomes").cloned());
    if own.is_none() && source.get("biomes").is_none() {
        return None;
    }
    let mut new = stem.clone();
    new["generator"]["biome_source"] = match own {
        Some(biomes) => json!({"type": "minecraft:multi_noise", "biomes": biomes}),
        None => json!({"type": "minecraft:multi_noise", "preset": preset}),
    };
    Some(new)
}

pub fn root(source: &Value) -> &Value {
    match source.get("delegate") {
        Some(inside) if source["type"].as_str().and_then(ours) == Some("injector") => root(inside),
        _ => source,
    }
}

fn here(world: &World, file: &Value, dimension: &str) -> Read<bool> {
    Ok(predicate::counts(world, file) && id(file, "dimension")? == dimension)
}

struct Making<'a> {
    world: &'a mut World,
    lists: &'a dyn Lists,
    names: Vec<String>,
    densities: Vec<Value>,
}

impl Making<'_> {
    fn injected(
        &mut self,
        dimension: &str,
        source: &Value,
        kind: &str,
        found: Vec<(String, Value)>,
        parents: impl Fn(&Value) -> Vec<String>,
    ) -> Read<Injected> {
        let ids: BTreeSet<String> = found.iter().map(|(name, _)| name.clone()).collect();
        let mut sorted: Vec<(i32, String, Value)> = Vec::new();
        let mut new = Vec::new();
        for (name, file) in found {
            // Every kind says which biomes it can give, before the priority counts.
            for key in ["biome", "replacement"] {
                new.extend(id(&file, key));
            }
            for point in file["points"].as_array().into_iter().flatten() {
                new.extend(id(point, "biome"));
            }
            sorted.push((int_or(&file, "priority", 1000)?, name, file));
        }
        sorted.sort_by_key(|(priority, ..)| *priority);
        let mut own = (kind == "minecraft:multi_noise").then(|| self.points(source)).transpose()?;
        let (mut force, mut layouts, mut partly, mut fully) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        for (_, name, file) in &sorted {
            let read = (|| -> Read<()> {
                match ours(text(file, "type")?) {
                    // Only a list of points can have more of them.
                    Some("add_points") => {
                        let more = self.read_points(field(file, "points")?)?;
                        if let Some(own) = &mut own {
                            own.extend(more);
                        }
                    }
                    Some("force_placement") => {
                        let when = self.when(file)?;
                        force.push((when, self.biome(file, "biome")?));
                    }
                    Some("dispatch_alternate_layout") => {
                        let when = self.when(file)?;
                        let points = self.read_points(field(file, "points")?)?;
                        layouts.push((when, self.list(points)?));
                    }
                    Some("replace_partially") => {
                        let when = self.when(file)?;
                        partly.push((when, self.targets(file)?, self.biome(file, "replacement")?));
                    }
                    Some("replace_fully") => fully.push((self.targets(file)?, self.biome(file, "replacement")?)),
                    _ => return Err(format!("Unknown biome injector {}", file["type"])),
                }
                Ok(())
            })();
            if let Err(error) = read {
                self.world.note(format!("Couldn't read biome injector {name}: {error}"));
            }
        }
        let before: Vec<String> = match &own {
            Some(points) => points.iter().map(|(_, biome)| biome.clone()).collect(),
            None => parents(source),
        };
        let (regions, region) = self.regions(dimension, &ids, &before)?;
        // Where the biomes come from somewhere else the game lists those itself.
        let there = if own.is_some() { before } else { Vec::new() };
        let mut own = own.map(|points| self.list(points)).transpose()?;
        let gone: BTreeSet<&String> = fully.iter().flat_map(|(targets, _)| targets).collect();
        let named = std::mem::take(&mut self.names);
        let mut names: Vec<String> = Vec::new();
        for name in there.iter().chain(&new).filter(|name| !gone.contains(name) && named.contains(name)) {
            if !names.contains(name) {
                names.push(name.clone());
            }
        }
        // One that replaces another can be on the list of the replaced ones itself. The original doesn't replace twice.
        for (_, biome) in &fully {
            let name = &named[usize::from(*biome)];
            if !names.contains(name) {
                names.push(name.clone());
            }
        }
        let possible = names.len();
        for name in &named {
            if !names.contains(name) {
                names.push(name.clone());
            }
        }
        let places: Vec<u16> =
            named.iter().map(|name| names.iter().position(|other| other == name).unwrap_or(0) as u16).collect();
        let moved = |number: &mut u16| *number = places[usize::from(*number)];
        let lists = own.iter_mut().chain(layouts.iter_mut().map(|(_, list)| list));
        lists.flat_map(|list| &mut list.biomes).for_each(moved);
        force.iter_mut().for_each(|(_, biome)| moved(biome));
        partly.iter_mut().for_each(|(.., biome)| moved(biome));
        fully.iter_mut().for_each(|(_, biome)| moved(biome));
        Ok(Injected {
            names,
            possible,
            densities: std::mem::take(&mut self.densities),
            own,
            force,
            layouts,
            partly,
            fully,
            regions,
            region,
        })
    }

    /// A biome's number; it gets one when it has none.
    fn number(&mut self, name: &str) -> Read<u16> {
        if let Some(at) = self.names.iter().position(|other| other == name) {
            return Ok(at as u16);
        }
        if !self.world.registry("biomes").has(name) {
            return Err(format!("Unknown biome {name}"));
        }
        self.names.push(name.to_owned());
        Ok(self.names.len() as u16 - 1)
    }

    fn biome(&mut self, file: &Value, key: &str) -> Read<u16> {
        let name = id(file, key)?;
        self.number(&name)
    }

    fn targets(&mut self, file: &Value) -> Read<BTreeSet<String>> {
        Ok(self.world.holders("worldgen/biome", field(file, "targets")?)?.into_iter().collect())
    }

    fn density(&mut self, density: Value) -> usize {
        if let Some(at) = self.densities.iter().position(|other| *other == density) {
            return at;
        }
        self.densities.push(density);
        self.densities.len() - 1
    }

    fn when(&mut self, file: &Value) -> Read<When> {
        let none = Map::new();
        let mut values = Vec::new();
        for (asked, allowed) in field(file, "parameters")?.as_object().unwrap_or(&none) {
            let asked = match CLIMATE.iter().position(|part| part == asked) {
                Some(part) => Asked::Climate(part),
                None => {
                    let name = full(asked);
                    if !self.world.registry("densities").has(&name) {
                        return Err(format!("Unknown density function {name}"));
                    }
                    Asked::Density(self.density(Value::String(name)))
                }
            };
            values.push((asked, range(allowed)?));
        }
        let region = file.get("region").map(|_| id(file, "region")).transpose()?;
        Ok(When { values, region })
    }

    fn list(&mut self, points: Vec<(Point, String)>) -> Read<List> {
        let mut biomes = Vec::with_capacity(points.len());
        let mut places = Vec::with_capacity(points.len());
        for (point, name) in points {
            biomes.push(self.number(&name)?);
            places.push(point);
        }
        if places.is_empty() {
            return Err("Need at least one value to build the search tree.".into());
        }
        Ok(List { nearest: self.lists.list(places)?, biomes })
    }

    /// The points of a source of the game's own kind.
    fn points(&mut self, source: &Value) -> Read<Vec<(Point, String)>> {
        if let Some(biomes) = source.get("biomes")
            && let Ok(points) = self.read_points(biomes)
        {
            return Ok(points);
        }
        let preset = field(source, "preset")?;
        let file = file(self.world, preset).unwrap_or(Value::Null);
        let name = file.get("preset").and_then(Value::as_str).map(full).map_or_else(|| id(source, "preset"), Ok)?;
        let list = self.world.get(PRESETS, &name).cloned().ok_or_else(|| format!("Unknown list of biomes {name}"))?;
        self.read_points(field(&list, "biomes")?)
    }

    fn read_points(&mut self, list: &Value) -> Read<Vec<(Point, String)>> {
        let list = list.as_array().filter(|list| !list.is_empty()).ok_or("points: not a list with something in it")?;
        list.iter()
            .map(|entry| {
                let name = id(entry, "biome")?;
                if !self.world.registry("biomes").has(&name) {
                    return Err(format!("Unknown biome {name}"));
                }
                Ok((point(field(entry, "parameters")?)?, name))
            })
            .collect()
    }

    fn regions(&mut self, id_: &str, injectors: &BTreeSet<String>, biomes: &[String]) -> Read<(BTreeMap<String, Shares>, Option<usize>)> {
        let mut regions: Vec<(String, BTreeSet<String>, i32)> = Vec::new();
        let names = self.world.registry(REGIONS).ids();
        let mut files: Vec<(String, Value)> =
            names.into_iter().filter_map(|name| Some((name.clone(), self.world.get(REGIONS, &name)?.clone()))).collect();
        let code = crate::api::regions(self.world);
        files.extend(code.into_iter().filter(|(name, _)| !injectors.contains(name)));
        for (name, file) in files {
            let read = (|| -> Read<Option<(BTreeSet<String>, i32)>> {
                if !here(self.world, &file, id_)? {
                    return Ok(None);
                }
                let weight = int(field(&file, "weight")?)?;
                if weight < 0 {
                    return Err(format!("weight: Value must be non-negative: {weight}"));
                }
                let biomes = self.world.holders("worldgen/biome", field(&file, "biomes")?)?;
                Ok(Some((biomes.into_iter().collect(), weight)))
            })();
            match read {
                Ok(Some((biomes, weight))) => {
                    // The last one with an id counts.
                    regions.retain(|(other, ..)| *other != name);
                    regions.push((name, biomes, weight));
                }
                Ok(None) => {}
                Err(error) => self.world.note(format!("Couldn't read region {name}: {error}")),
            }
        }
        // As the game sorts names: by the path first.
        regions.sort_by(|(a, ..), (b, ..)| identifier_order(a, b));
        let mut shares = BTreeMap::new();
        for biome in biomes {
            let (mut from, mut next) = (Vec::new(), 1);
            for (name, _, weight) in regions.iter().filter(|(_, biomes, weight)| *weight > 0 && biomes.contains(biome)) {
                from.push((next, name.clone()));
                next += weight;
            }
            shares.insert(biome.clone(), Shares { from, all: next - 1 });
        }
        let (namespace, path) = id_.split_once(':').unwrap_or(("minecraft", id_));
        let namespace = if namespace == "minecraft" { "lithostitched" } else { namespace };
        let function = format!("{namespace}:region/{path}");
        let there = self.world.registry("densities").has(&function);
        Ok((shares, there.then(|| self.density(Value::String(function)))))
    }
}

/// `Climate.ParameterPoint.CODEC`.
fn point(value: &Value) -> Read<Point> {
    let within = |key: &str, number: f64, least: f64, most: f64| {
        if number >= least && number <= most {
            // `Climate.quantizeCoord`.
            Ok((number as f32 * 10000.0) as i64)
        } else {
            Err(format!("{key}: {number} outside of range [{least}:{most}]"))
        }
    };
    let mut sides = [(0, 0); 6];
    for (side, key) in sides.iter_mut().zip(CLIMATE) {
        let (from, to) = match field(value, key)? {
            Value::Array(both) if both.len() == 2 => (float(&both[0])?, float(&both[1])?),
            both @ Value::Object(_) => (float(field(both, "min")?)?, float(field(both, "max")?)?),
            one => (float(one)?, float(one)?),
        };
        if from > to {
            return Err(format!("Cannon construct interval, min > max ({from} > {to})"));
        }
        *side = (within(key, from, -2.0, 2.0)?, within(key, to, -2.0, 2.0)?);
    }
    Ok(Point { sides, offset: within("offset", float(field(value, "offset")?)?, 0.0, 1.0)? })
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::tests::world;

    /// Looks at every point.
    struct All;
    struct Points(Vec<Point>);
    impl Lists for All {
        fn list(&self, points: Vec<Point>) -> Read<Arc<dyn Nearest>> {
            Ok(Arc::new(Points(points)))
        }
    }
    impl Nearest for Points {
        fn nearest(&self, climate: Climate) -> usize {
            let away = |point: &Point| {
                let sides = point.sides.iter().zip(climate).map(|((from, to), at)| (at - to).max(from - at).max(0).pow(2));
                sides.sum::<i64>() + point.offset.pow(2)
            };
            (0..self.0.len()).min_by_key(|n| away(&self.0[*n])).unwrap()
        }
    }

    /// Temperature and one value for every density function, counting how often it's asked.
    struct Here(f32, f64, usize);
    impl Spot for Here {
        fn climate(&mut self) -> Climate {
            [(self.0 * 10000.0) as i64, 0, 0, 0, 0, 0]
        }
        fn density(&mut self, _: usize) -> f64 {
            self.2 += 1;
            self.1
        }
    }

    fn at(temperature: f64, biome: &str) -> Value {
        json!({"biome": biome, "parameters": {
            "temperature": temperature, "humidity": 0, "continentalness": [-1, 1], "erosion": 0, "depth": 0, "weirdness": 0, "offset": 0,
        }})
    }

    fn start(files: &[(&str, Value)]) -> World {
        let mut world = world(&[
            ("densities", "a:d", json!(0)),
            ("densities", "lithostitched:region/overworld", json!(0)),
            (PRESETS, "minecraft:overworld", json!({"biomes": [at(0.0, "a:mild"), at(1.0, "a:hot")]})),
            (REGIONS, "a:one", json!({"dimension": "overworld", "biomes": ["a:mild", "a:hot"], "weight": 1})),
            (REGIONS, "a:two", json!({"dimension": "overworld", "biomes": ["a:hot"], "weight": 3})),
            (REGIONS, "a:off", json!({"dimension": "overworld", "biomes": ["a:hot"], "weight": 0})),
        ]);
        for biome in ["mild", "hot", "cold", "new", "newer"] {
            world.registry("biomes").put_text(&format!("a:{biome}"), "{}".into());
        }
        world.add_tag("worldgen/biome_source", "lithostitched:cannot_inject_into", json!({"values": ["fixed"]}));
        for (id, file) in files {
            let mut file = file.clone();
            file["dimension"] = json!("overworld");
            world.registry(INJECTORS).put_text(id, file.to_string());
        }
        world
    }

    fn stem(source: Value) -> Value {
        json!({"type": "overworld", "generator": {"type": "minecraft:noise", "settings": "overworld", "biome_source": source}})
    }

    #[test]
    fn a_file_has_its_own_biomes() {
        let mut world = world(&[]);
        let list = |last: &str| json!([{"biome": "a:mild"}, {"biome": last}]);
        let old = |last: &str| stem(json!({"type": "multi_noise", "biomes": list(last)}));
        let source = |world: &mut World, stem: &Value| settled(world, stem).map(|stem| stem["generator"]["biome_source"].clone());
        assert_eq!(source(&mut world, &preset()), None);
        assert_eq!(source(&mut world, &old("a:hot")), None);
        world.registry(LISTS).put_text("minecraft:overworld", json!({"preset": "overworld", "lithostitched:migration_biome": "a:hot"}).to_string());
        assert_eq!(source(&mut world, &preset()), None);
        assert_eq!(source(&mut world, &old("a:cold")), None);
        assert_eq!(source(&mut world, &old("a:hot")).unwrap(), json!({"type": "minecraft:multi_noise", "preset": "minecraft:overworld"}));
        let own = json!({"preset": "overworld", "lithostitched:biomes": list("a:new"), "lithostitched:migration_biome": "a:hot"});
        world.registry(LISTS).put_text("minecraft:overworld", own.to_string());
        let new = json!({"type": "minecraft:multi_noise", "biomes": list("a:new")});
        assert_eq!(source(&mut world, &preset()).as_ref(), Some(&new));
        assert_eq!(source(&mut world, &old("a:hot")).as_ref(), Some(&new));
        assert_eq!(source(&mut world, &stem(json!({"type": "fixed", "biome": "a:hot"}))), None);
    }

    fn preset() -> Value {
        stem(json!({"type": "minecraft:multi_noise", "preset": "overworld"}))
    }

    fn name(injected: &Injected, temperature: f32, density: f64) -> String {
        let number = injected.biome("a:mild", &mut Here(temperature, density, 0));
        number.map_or("parent".into(), |number| injected.names[usize::from(number)].clone())
    }

    #[test]
    fn each_kind_in_its_turn() {
        let mut world = start(&[
            ("a:add", json!({"type": "lithostitched:add_points", "points": [at(-1.0, "a:cold")]})),
            ("a:force", json!({"type": "lithostitched:force_placement", "biome": "a:newer", "parameters": {"temperature": {"min_inclusive": 1.5}}})),
            ("a:partly", json!({"type": "lithostitched:replace_partially", "targets": "a:hot", "replacement": "a:new", "parameters": {"a:d": [0.5, 1]}, "region": "a:two"})),
            ("a:late", json!({"type": "lithostitched:replace_partially", "priority": 2000, "targets": ["a:hot", "a:new"], "replacement": "a:mild", "parameters": {"a:d": 0.9}})),
            ("a:fully", json!({"type": "lithostitched:replace_fully", "targets": "a:cold", "replacement": "a:newer"})),
            ("a:other", json!({"type": "lithostitched:replace_fully", "targets": "a:nothing", "replacement": "a:nowhere"})),
        ]);
        let made = dimension(&mut world, &All, "minecraft:overworld", &preset(), |_| Vec::new()).unwrap();
        assert_eq!(world.notes, ["Couldn't read biome injector a:other: Unknown biome a:nowhere"]);
        let injected = &made.injected;
        assert_eq!(name(injected, 0.1, 0.9), "a:mild");
        // Where it was cold is something else everywhere now.
        assert_eq!(name(injected, -1.0, 0.9), "a:newer");
        assert_eq!(name(injected, 1.0, 0.6), "a:new");
        // Region one has the first of four parts, and there only the later one counts.
        assert_eq!(name(injected, 1.0, 0.2), "a:hot");
        assert_eq!(name(injected, 1.6, 0.2), "a:newer");
        let source = &made.stem["generator"]["biome_source"];
        assert_eq!(source["type"], "lithostitched:injector");
        assert_eq!(source["base"]["type"], "minecraft:fixed");
        // The dimension's own first. What is replaced everywhere isn't there any more.
        assert_eq!(injected.names[..2], ["a:mild", "a:hot"]);
        assert_eq!(injected.names[..injected.possible].iter().collect::<BTreeSet<_>>().len(), 4);
        assert!(!injected.names[..injected.possible].contains(&"a:cold".to_owned()));
        assert_eq!(injected.region_line("", &mut Here(1.0, 0.2, 0)), "Region: a:one (Raw value: 1)");
        assert_eq!(injected.region_line("", &mut Here(1.0, 1.0, 0)), "Region: a:two (Raw value: 5)");
        assert_eq!(injected.region_line("", &mut Here(-1.0, 0.0, 0)), "Region: lithostitched:error/no_regions (Raw value: 1)");
    }

    #[test]
    fn a_value_is_asked_once() {
        let asks = |biome: &str| json!({"type": "lithostitched:force_placement", "biome": biome, "parameters": {"a:d": 7}});
        let mut world = start(&[("a:a", asks("a:new")), ("a:b", asks("a:newer"))]);
        let made = dimension(&mut world, &All, "minecraft:overworld", &preset(), |_| Vec::new()).unwrap();
        let mut here = Here(0.0, 0.0, 0);
        made.injected.biome("", &mut here);
        // The region's and the one both ask for.
        assert_eq!(here.2, 2);
    }

    #[test]
    fn from_the_code_of_other_mods() {
        // The other tests see these listeners too: they only do something with this biome.
        let mine = |world: &World| world.has("biomes", "a:code");
        crate::api::add_biome_injectors(move |world, add| {
            if mine(world) {
                let fully = |to: &str| json!({"type": "lithostitched:replace_fully", "dimension": "overworld", "targets": "a:mild", "replacement": to});
                add("a:a", fully("a:newer"));
                add("a:b", json!({"type": "lithostitched:replace_fully", "dimension": "overworld", "targets": "a:hot", "replacement": "a:code"}));
            }
        });
        crate::api::add_regions(move |world, add| {
            if mine(world) {
                add("a:one", json!({"dimension": "overworld", "biomes": ["a:mild"], "weight": 8}));
                add("a:b", json!({"dimension": "overworld", "biomes": ["a:mild"], "weight": 100}));
            }
        });
        let mut world = start(&[("a:a", json!({"type": "lithostitched:replace_fully", "targets": "a:mild", "replacement": "a:new"}))]);
        world.registry("biomes").put_text("a:code", "{}".into());
        let made = dimension(&mut world, &All, "minecraft:overworld", &preset(), |_| Vec::new()).unwrap();
        // The file `a:a` stays.
        assert_eq!((name(&made.injected, 0.0, 0.0), name(&made.injected, 1.0, 0.0)), ("a:new".into(), "a:code".into()));
        // The region from code takes the place of the file `a:one`. `a:b` is the name of an injector.
        assert_eq!(made.injected.region_line("a:mild", &mut Here(0.0, 1.0, 0)), "Region: a:one (Raw value: 9)");
    }

    #[test]
    fn other_sources() {
        let file = json!({"type": "lithostitched:replace_fully", "targets": "a:mild", "replacement": "a:new"});
        let mut world = start(&[("a:a", file)]);
        let made = |world: &mut World, source: Value| {
            dimension(world, &All, "minecraft:overworld", &stem(source), |_| vec!["a:mild".into()])
        };
        assert!(made(&mut world, json!({"type": "fixed", "biome": "a:mild"})).is_none());
        let end = json!({"type": "minecraft:the_end"});
        // One that a world saved with the original has.
        let saved = json!({"type": "lithostitched:injector", "delegate": end});
        let made = made(&mut world, saved).unwrap();
        assert_eq!(made.stem["generator"]["biome_source"]["base"], end);
        assert_eq!(made.injected.names, ["a:new"]);
        assert_eq!(name(&made.injected, 0.0, 0.0), "a:new");
        assert_eq!(made.injected.biome("a:hot", &mut Here(0.0, 0.0, 0)), None);
        assert!(dimension(&mut world, &All, "minecraft:the_nether", &preset(), |_| Vec::new()).is_none());
    }
}
