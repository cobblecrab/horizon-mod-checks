//! What this mod can put in the land by itself. Those that only choose between other features become the game's own
//! (`compile.rs`).
use std::f64::consts::PI;
use std::sync::Arc;

use serde_json::{Value, json};

use crate::json::{Read, array, field, float, full, int, int_or, ours, text, weighted};
use crate::land::{
    At, Dice, Floats, Ints, Land, Maker, Predicate, Provider, Side, Top, beside, between, cosine, float_between, moved, sine,
};
use crate::predicates::{pick, predicate, provider};

pub trait Feature: Send + Sync {
    /// Whether it put something there.
    fn place(&self, land: &mut dyn Land, dice: &mut dyn Dice, at: At) -> bool;
}

/// 26.1.2 keeps a feature's settings under `config`, 26.4.1 beside its type.
pub fn config(value: &Value) -> &Value {
    value.get("config").filter(|config| config.is_object()).unwrap_or(value)
}

pub fn feature(maker: &dyn Maker, value: &Value) -> Read<Arc<dyn Feature>> {
    let name = text(value, "type")?;
    let config = config(value);
    Ok(match ours(name) {
        Some("dungeon") => Arc::new(Dungeon::read(maker, config)?),
        Some("large_dripstone") => Arc::new(LargeDripstone::read(maker, config)?),
        Some("ore") => Arc::new(Ore::read(maker, config)?),
        Some("vines") => Arc::new(Vines::read(maker, config)?),
        Some("well") => Arc::new(Well::read(maker, config)?),
        _ => return Err(format!("Unknown feature {name}")),
    })
}

fn within<T: PartialOrd + std::fmt::Display>(key: &str, value: T, least: T, most: T) -> Read<T> {
    if value >= least && value <= most { Ok(value) } else { Err(format!("{key}: {value} outside of range [{least}:{most}]")) }
}

pub fn ints(maker: &dyn Maker, value: &Value, key: &str, usual: Option<Value>, least: i32, most: i32) -> Read<Arc<dyn Ints>> {
    let provider = match (value.get(key), usual) {
        (Some(value), _) => maker.ints(value)?,
        (None, Some(usual)) => maker.ints(&usual)?,
        (None, None) => return field(value, key).map(|_| unreachable!()),
    };
    within(key, provider.least(), least, most)?;
    within(key, provider.most(), least, most)?;
    Ok(provider)
}

fn floats(maker: &dyn Maker, value: &Value, key: &str, least: f32, most: f32) -> Read<Arc<dyn Floats>> {
    let provider = maker.floats(field(value, key)?)?;
    within(key, provider.least(), least, most)?;
    within(key, provider.most(), least, most)?;
    Ok(provider)
}

/// A block as the game writes one that never changes.
pub fn simple(block: &str) -> Value {
    json!({"type": "minecraft:simple", "state": {"id": block}})
}

fn provider_or(maker: &dyn Maker, value: &Value, key: &str, usual: &str) -> Read<Arc<dyn Provider>> {
    match value.get(key) {
        Some(value) => provider(maker, value),
        None => Ok(Arc::new(Always(usual.to_owned()))),
    }
}

struct Always(String);
impl Provider for Always {
    fn state(&self, land: &mut dyn Land, _: &mut dyn Dice, _: At) -> u32 {
        land.blocks().usual(&self.0)
    }
}

fn is(land: &mut dyn Land, at: At, block: &str) -> bool {
    let state = land.state(at);
    land.blocks().name(state) == block
}

fn empty(land: &mut dyn Land, at: At) -> bool {
    let state = land.state(at);
    land.blocks().air(state)
}

fn solid(land: &mut dyn Land, at: At) -> bool {
    let state = land.state(at);
    land.blocks().solid(state)
}

/// `Mth.floor`.
fn floor(value: f64) -> i32 {
    value.floor() as i32
}

// ---------------------------------------------------------------------------------------------------------------- ore

struct Ore {
    size: i32,
    targets: Vec<(Arc<dyn Predicate>, Arc<dyn Provider>)>,
}

impl Ore {
    fn read(maker: &dyn Maker, config: &Value) -> Read<Self> {
        let mut targets = Vec::new();
        for target in array(config, "targets")? {
            targets.push((predicate(maker, field(target, "predicate")?)?, provider(maker, field(target, "state_provider")?)?));
        }
        Ok(Self { size: within("size", int(field(config, "size")?)?, 0, 128)?, targets })
    }
}

impl Feature for Ore {
    fn place(&self, land: &mut dyn Land, dice: &mut dyn Dice, [x, y, z]: At) -> bool {
        let angle = f64::from(dice.float() * std::f32::consts::PI);
        let long = self.size as f32 / 8.0;
        let around = ((self.size as f32 / 16.0 * 2.0 + 1.0) / 2.0).ceil() as i32;
        let (along_x, along_z) = (angle.sin() * f64::from(long), angle.cos() * f64::from(long));
        let from_x = f64::from(x) + along_x;
        let to_x = f64::from(x) - along_x;
        let from_z = f64::from(z) + along_z;
        let to_z = f64::from(z) - along_z;
        let from_y = f64::from(y + dice.below(3) - 2);
        let to_y = f64::from(y + dice.below(3) - 2);
        let reach = long.ceil() as i32;
        let low = [x - reach - around, y - 2 - around, z - reach - around];
        let wide = 2 * (reach + around);
        let high = 2 * (2 + around);
        for x in low[0]..=low[0] + wide {
            for z in low[2]..=low[2] + wide {
                if low[1] <= land.height(Top::OceanFloorWg, x, z) {
                    return self.fill(land, dice, [from_x, from_y, from_z], [to_x, to_y, to_z], low, wide, high);
                }
            }
        }
        false
    }
}

impl Ore {
    #[allow(clippy::too_many_arguments)]
    fn fill(&self, land: &mut dyn Land, dice: &mut dyn Dice, from: [f64; 3], to: [f64; 3], low: At, wide: i32, high: i32) -> bool {
        let count = self.size as usize;
        // A place and a size each. A size below nought is one that lies inside another.
        let mut balls = Vec::with_capacity(count);
        for n in 0..count {
            let part = n as f32 / self.size as f32;
            let place: [f64; 3] = std::array::from_fn(|axis| from[axis] + f64::from(part) * (to[axis] - from[axis]));
            let size = dice.double() * f64::from(self.size) / 16.0;
            balls.push((place, (f64::from(sine(std::f32::consts::PI * part) + 1.0) * size + 1.0) / 2.0));
        }
        for one in 0..count {
            for other in one + 1..count {
                if balls[one].1 <= 0.0 {
                    break;
                }
                if balls[other].1 <= 0.0 {
                    continue;
                }
                let away: f64 = (0..3).map(|axis| (balls[one].0[axis] - balls[other].0[axis]).powi(2)).sum();
                let larger = balls[one].1 - balls[other].1;
                if larger * larger > away {
                    balls[if larger > 0.0 { other } else { one }].1 = -1.0;
                }
            }
        }
        let mut seen = std::collections::HashSet::new();
        let (bottom, top) = (land.bottom(), land.top());
        let mut placed = 0;
        for (place, size) in balls {
            if size < 0.0 {
                continue;
            }
            let first: At = std::array::from_fn(|axis| floor(place[axis] - size).max(low[axis]));
            let last: At = std::array::from_fn(|axis| floor(place[axis] + size).max(first[axis]));
            let part = |axis: usize, at: i32| ((f64::from(at) + 0.5 - place[axis]) / size).powi(2);
            for x in first[0]..=last[0] {
                let dx = part(0, x);
                if dx >= 1.0 {
                    continue;
                }
                for y in first[1]..=last[1] {
                    let dy = part(1, y);
                    if dx + dy >= 1.0 {
                        continue;
                    }
                    for z in first[2]..=last[2] {
                        if dx + dy + part(2, z) >= 1.0 || y < bottom || y > top {
                            continue;
                        }
                        // As the original numbers them: two places can get one number.
                        let number = x - low[0] + (y - low[1]) * wide + (z - low[2]) * wide * high;
                        if !seen.insert(number) || !land.can_write([x, y, z]) {
                            continue;
                        }
                        let target = self.targets.iter().find(|(predicate, _)| predicate.test(land, [x, y, z]));
                        if let Some((_, provider)) = target {
                            let state = provider.state(land, dice, [x, y, z]);
                            land.set_raw([x, y, z], state);
                            placed += 1;
                        }
                    }
                }
            }
        }
        placed > 0
    }
}

// ---------------------------------------------------------------------------------------------------- large dripstone

struct LargeDripstone {
    provider: Arc<dyn Provider>,
    replaceable: Arc<Vec<String>>,
    search: i32,
    radius: Arc<dyn Ints>,
    scale: Arc<dyn Floats>,
    ratio: f32,
    /// How blunt one from the ceiling is, and one from the floor.
    bluntness: [Arc<dyn Floats>; 2],
    wind: Arc<dyn Floats>,
    wind_radius: i32,
    wind_bluntness: f32,
}

impl LargeDripstone {
    fn read(maker: &dyn Maker, config: &Value) -> Read<Self> {
        let number = |key: &str, least: f32, most: f32| within(key, float(field(config, key)?)? as f32, least, most);
        Ok(Self {
            provider: provider(maker, field(config, "state_provider")?)?,
            replaceable: maker.blocks(field(config, "replaceable_blocks")?)?,
            search: within("floor_to_ceiling_search_range", int_or(config, "floor_to_ceiling_search_range", 30)?, 1, 512)?,
            radius: ints(maker, config, "column_radius", None, 1, 60)?,
            scale: floats(maker, config, "height_scale", 0.0, 20.0)?,
            ratio: number("max_column_radius_to_cave_height_ratio", 0.1, 1.0)?,
            bluntness: [
                floats(maker, config, "stalactite_bluntness", 0.1, 10.0)?,
                floats(maker, config, "stalagmite_bluntness", 0.1, 10.0)?,
            ],
            wind: floats(maker, config, "wind_speed", 0.0, 2.0)?,
            wind_radius: within("min_radius_for_wind", int(field(config, "min_radius_for_wind")?)?, 0, 100)?,
            wind_bluntness: number("min_bluntness_for_wind", 0.0, 5.0)?,
        })
    }

    /// The first place that isn't open, and whether it's something a dripstone can hang on to.
    fn end(&self, land: &mut dyn Land, at: At, side: Side) -> Option<i32> {
        let mut at = at;
        let mut n = 1;
        while n < self.search && open(land, at, false) {
            at = beside(at, side);
            n += 1;
        }
        let state = land.state(at);
        let name = land.blocks().name(state);
        (name == "minecraft:lava" || self.replaceable.iter().any(|block| block == name)).then_some(at[1])
    }
}

/// Air or water, and lava if that counts too.
fn open(land: &mut dyn Land, at: At, lava: bool) -> bool {
    let state = land.state(at);
    let blocks = land.blocks();
    blocks.air(state) || blocks.name(state) == "minecraft:water" || lava && blocks.name(state) == "minecraft:lava"
}

struct Stone {
    root: At,
    up: bool,
    radius: i32,
    bluntness: f64,
    scale: f64,
}

/// How far the wind bends a dripstone, for each block below where it began.
struct Wind {
    from: i32,
    speed: Option<[f64; 2]>,
}

impl Wind {
    fn bent(&self, at: At) -> At {
        let Some([x, z]) = self.speed else { return at };
        let below = f64::from(self.from - at[1]);
        moved(at, [floor(x * below), 0, floor(z * below)])
    }
}

impl Stone {
    fn height_at(&self, distance: f32) -> i32 {
        let distance = f64::from(distance).max(self.bluntness);
        let radius = f64::from(self.radius);
        let part = distance / radius * 0.384;
        let height = 0.75 * part.powf(1.333_333_333_333_333_3) - part.powf(0.666_666_666_666_666_6) - 0.333_333_333_333_333_3 * part.ln();
        ((self.scale * height).max(0.0) / 0.384 * radius) as i32
    }

    fn along(&self) -> Side {
        if self.up { Side::Up } else { Side::Down }
    }

    /// Moves its foot back until it stands in stone, and makes it thinner where that can't be.
    fn settle(&mut self, land: &mut dyn Land, wind: &Wind) -> bool {
        while self.radius > 1 {
            let mut root = self.root;
            for _ in 0..self.height_at(0.0).min(10) {
                if is(land, root, "minecraft:lava") {
                    return false;
                }
                if self.embedded(land, wind.bent(root)) {
                    self.root = root;
                    return true;
                }
                root = beside(root, self.along().opposite());
            }
            self.radius /= 2;
        }
        false
    }

    fn embedded(&self, land: &mut dyn Land, at: At) -> bool {
        if open(land, at, true) {
            return false;
        }
        let step = 6.0 / self.radius as f32;
        let mut angle = 0.0f32;
        while angle < (PI * 2.0) as f32 {
            let x = (cosine(angle) * self.radius as f32) as i32;
            let z = (sine(angle) * self.radius as f32) as i32;
            if open(land, moved(at, [x, 0, z]), true) {
                return false;
            }
            angle += step;
        }
        true
    }

    fn build(&self, land: &mut dyn Land, dice: &mut dyn Dice, provider: &dyn Provider, wind: &Wind) {
        for x in -self.radius..=self.radius {
            for z in -self.radius..=self.radius {
                let distance = ((x * x + z * z) as f32).sqrt();
                if distance > self.radius as f32 {
                    continue;
                }
                let mut height = self.height_at(distance);
                if height <= 0 {
                    continue;
                }
                if f64::from(dice.float()) < 0.2 {
                    height = (height as f32 * float_between(dice, 0.8, 1.0)) as i32;
                }
                let mut at = moved(self.root, [x, 0, z]);
                let most = if self.up { land.height(Top::WorldSurfaceWg, at[0], at[2]) } else { i32::MAX };
                let mut placed = false;
                for _ in 0..height {
                    if at[1] >= most {
                        break;
                    }
                    let here = wind.bent(at);
                    if open(land, here, true) {
                        placed = true;
                        let state = provider.state(land, dice, here);
                        if wind.speed.is_none() {
                            land.set_walking(here, state);
                        } else {
                            land.set(here, state);
                        }
                    } else if placed {
                        let state = land.state(here);
                        if land.blocks().tagged(state, "minecraft:base_stone_overworld") {
                            break;
                        }
                    }
                    at = beside(at, self.along());
                }
            }
        }
    }
}

impl Feature for LargeDripstone {
    fn place(&self, land: &mut dyn Land, dice: &mut dyn Dice, at: At) -> bool {
        if !open(land, at, false) {
            return false;
        }
        let (Some(ceiling), Some(ground)) = (self.end(land, at, Side::Up), self.end(land, at, Side::Down)) else {
            return false;
        };
        let height = ceiling - ground - 1;
        if height < 4 {
            return false;
        }
        let (least, most) = (self.radius.least(), self.radius.most());
        let most = ((height as f32 * self.ratio) as i32).clamp(least, most);
        let radius = between(dice, least, most);
        let mut stone = |y: i32, up: bool| Stone {
            root: [at[0], y, at[2]],
            up,
            radius,
            bluntness: f64::from(self.bluntness[usize::from(up)].sample(dice)),
            scale: f64::from(self.scale.sample(dice)),
        };
        let mut hanging = stone(ceiling - 1, false);
        let mut standing = stone(ground + 1, true);
        let bends = |stone: &Stone| stone.radius >= self.wind_radius && stone.bluntness >= f64::from(self.wind_bluntness);
        let speed = (bends(&hanging) && bends(&standing)).then(|| {
            let speed = self.wind.sample(dice);
            let direction = float_between(dice, 0.0, std::f32::consts::PI);
            [f64::from(cosine(direction) * speed), f64::from(sine(direction) * speed)]
        });
        let wind = Wind { from: at[1], speed };
        let hangs = hanging.settle(land, &wind);
        let stands = standing.settle(land, &wind);
        if hangs {
            hanging.build(land, dice, &*self.provider, &wind);
        }
        if stands {
            standing.build(land, dice, &*self.provider, &wind);
        }
        true
    }
}

// -------------------------------------------------------------------------------------------------------------- vines

struct Vines {
    blocks: Vec<(String, i32)>,
    on: Option<Arc<Vec<String>>>,
    length: Arc<dyn Ints>,
}

impl Vines {
    fn read(maker: &dyn Maker, config: &Value) -> Read<Self> {
        let blocks = match config.get("block") {
            None => vec![("minecraft:vine".to_owned(), 1)],
            Some(Value::String(one)) => vec![(full(one), 1)],
            Some(list) => weighted(list)?
                .into_iter()
                .map(|(block, weight)| Ok((full(block.as_str().ok_or_else(|| format!("Not a block: {block}"))?), weight)))
                .collect::<Read<_>>()?,
        };
        if blocks.iter().all(|(_, weight)| *weight == 0) {
            return Err("block: Weighted list must contain at least one entry with non-zero weight".into());
        }
        if let Some((gone, _)) = blocks.iter().find(|(block, _)| !maker.is_block(block)) {
            return Err(format!("Unknown block {gone}"));
        }
        Ok(Self {
            blocks,
            on: config.get("can_place_on").map(|blocks| maker.blocks(blocks)).transpose()?,
            length: ints(maker, config, "max_length", Some(json!(1)), 1, 256)?,
        })
    }
}

impl Feature for Vines {
    fn place(&self, land: &mut dyn Land, dice: &mut dyn Dice, mut at: At) -> bool {
        let Some(vine) = pick(&self.blocks, dice) else { return false };
        let usual = land.blocks().usual(vine);
        let mut any = false;
        let mut n = 0;
        // The original draws the length again for every block.
        while n < self.length.sample(dice) {
            n += 1;
            if !empty(land, at) {
                break;
            }
            let mut placed = false;
            for side in Side::ALL.into_iter().filter(|side| *side != Side::Down) {
                let neighbour = land.state(beside(at, side));
                let on = self.on.as_ref().is_none_or(|on| on.iter().any(|block| block == land.blocks().name(neighbour)));
                if land.holds(at, side) && on {
                    let state = land.blocks().with(usual, side.name(), "true");
                    land.set_walking(at, state);
                    placed = true;
                }
                let above = land.state(beside(at, Side::Up));
                let blocks = land.blocks();
                let name = blocks.name(above);
                let is_vine = name == "minecraft:vine" || self.blocks.iter().any(|(block, _)| block == name);
                if is_vine && Side::AROUND.iter().any(|side| blocks.property(above, side.name()) == Some("true")) {
                    let state = blocks.with(blocks.like(vine, above), "up", "false");
                    land.set_walking(at, state);
                    placed = true;
                }
            }
            if !placed {
                break;
            }
            any = true;
            at = beside(at, Side::Down);
        }
        any
    }
}

// ------------------------------------------------------------------------------------------------------------ dungeon

struct Dungeon {
    openings: (i32, i32),
    radius: Arc<dyn Ints>,
    chests: i32,
    creatures: Vec<(String, i32)>,
    floor: Arc<dyn Provider>,
    wall: Arc<dyn Provider>,
    keep: Option<Arc<Vec<String>>>,
    loot: String,
}

impl Dungeon {
    fn read(maker: &dyn Maker, config: &Value) -> Read<Self> {
        let count = |key: &str, usual: i32| within(key, int_or(config, key, usual)?, 0, i32::MAX);
        let creatures = match config.get("spawner_entity") {
            None => vec![("minecraft:zombie".into(), 2), ("minecraft:skeleton".into(), 1), ("minecraft:spider".into(), 1)],
            Some(list) => weighted(list)?
                .into_iter()
                .map(|(name, weight)| Ok((full(name.as_str().ok_or_else(|| format!("Not an entity type: {name}"))?), weight)))
                .collect::<Read<_>>()?,
        };
        let ground = match config.get("floor_provider") {
            Some(value) => provider(maker, value)?,
            None => Arc::new(CobbleFloor),
        };
        Ok(Self {
            openings: (count("min_openings", 1)?, count("max_openings", 5)?),
            radius: ints(
                maker,
                config,
                "radius",
                Some(json!({"type": "minecraft:uniform", "min_inclusive": 2, "max_inclusive": 3})),
                1,
                16,
            )?,
            chests: count("max_chests", 2)?,
            creatures,
            floor: ground,
            wall: provider_or(maker, config, "wall_provider", "minecraft:cobblestone")?,
            keep: config.get("dungeon_invalid_blocks").map(|blocks| maker.blocks(blocks)).transpose()?,
            loot: loot_table(config, "loot_table", "minecraft:chests/simple_dungeon")?,
        })
    }

    /// Changes a block that may be changed.
    fn change(&self, land: &mut dyn Land, at: At, state: u32) {
        let old = land.state(at);
        let blocks = land.blocks();
        let keep = match &self.keep {
            Some(keep) => keep.iter().any(|block| block == blocks.name(old)),
            None => blocks.tagged(old, "minecraft:features_cannot_replace"),
        };
        if !keep {
            land.set(at, state);
        }
    }
}

fn loot_table(config: &Value, key: &str, usual: &str) -> Read<String> {
    config.get(key).map_or(Ok(usual.to_owned()), |name| {
        name.as_str().map(full).ok_or_else(|| format!("{key}: not a name"))
    })
}

/// Three mossy ones to one that isn't.
struct CobbleFloor;
impl Provider for CobbleFloor {
    fn state(&self, land: &mut dyn Land, dice: &mut dyn Dice, _: At) -> u32 {
        land.blocks().usual(if dice.below(4) < 3 { "minecraft:mossy_cobblestone" } else { "minecraft:cobblestone" })
    }
}

/// `StructurePiece.reorient`: a chest with its back to the wall.
fn reorient(land: &mut dyn Land, at: At, chest: u32) -> u32 {
    let mut wall = None;
    for side in Side::AROUND {
        let state = land.state(beside(at, side));
        let blocks = land.blocks();
        if blocks.name(state) == "minecraft:chest" {
            return chest;
        }
        if blocks.solid_render(state) {
            if wall.is_some() {
                wall = None;
                break;
            }
            wall = Some(side);
        }
    }
    let mut hidden = |side: Side| {
        let state = land.state(beside(at, side));
        land.blocks().solid_render(state)
    };
    let facing = match wall {
        Some(side) => side.opposite(),
        None => {
            let mut side = Side::North;
            if hidden(side) {
                side = side.opposite();
            }
            if hidden(side) {
                side = side.clockwise();
            }
            if hidden(side) {
                side = side.opposite();
            }
            side
        }
    };
    land.blocks().with(chest, "facing", facing.name())
}

impl Feature for Dungeon {
    fn place(&self, land: &mut dyn Land, dice: &mut dyn Dice, at: At) -> bool {
        let wide = [self.radius.sample(dice), self.radius.sample(dice)];
        let (x_end, z_end) = (wide[0] + 1, wide[1] + 1);
        let mut openings = 0;
        for x in -x_end..=x_end {
            for y in -1..=4 {
                for z in -z_end..=z_end {
                    let here = moved(at, [x, y, z]);
                    if (y == -1 || y == 4) && !solid(land, here) {
                        return false;
                    }
                    let edge = x.abs() == x_end || z.abs() == z_end;
                    if edge && y == 0 && empty(land, here) && empty(land, beside(here, Side::Up)) {
                        openings += 1;
                    }
                }
            }
        }
        if openings < self.openings.0 || openings > self.openings.1 {
            return false;
        }
        let air = land.blocks().usual("minecraft:cave_air");
        let bottom = land.bottom();
        for x in -x_end..=x_end {
            for y in (-1..=3).rev() {
                for z in -z_end..=z_end {
                    let here = moved(at, [x, y, z]);
                    let state = land.state(here);
                    let chest = land.blocks().name(state) == "minecraft:chest";
                    if x.abs() != x_end && y != -1 && z.abs() != z_end {
                        if !chest && land.blocks().name(state) != "minecraft:spawner" {
                            self.change(land, here, air);
                        }
                    } else if here[1] >= bottom && !solid(land, beside(here, Side::Down)) {
                        land.set(here, air);
                    } else if land.blocks().solid(state) && !chest {
                        let provider = if y == -1 { &self.floor } else { &self.wall };
                        let state = provider.state(land, dice, here);
                        self.change(land, here, state);
                    }
                }
            }
        }
        for _ in 0..self.chests {
            for _ in 0..3 {
                let x = at[0] + dice.below(wide[0] * 2 + 1) - wide[0];
                let z = at[2] + dice.below(wide[1] * 2 + 1) - wide[1];
                let here = [x, at[1], z];
                if !empty(land, here) {
                    continue;
                }
                if Side::AROUND.into_iter().filter(|side| solid(land, beside(here, *side))).count() == 1 {
                    let chest = land.blocks().usual("minecraft:chest");
                    let chest = reorient(land, here, chest);
                    self.change(land, here, chest);
                    if is(land, here, "minecraft:chest") {
                        let seed = dice.long();
                        land.loot(here, &self.loot, seed);
                    }
                    break;
                }
            }
        }
        let spawner = land.blocks().usual("minecraft:spawner");
        self.change(land, at, spawner);
        if is(land, at, "minecraft:spawner") {
            let creature = pick(&self.creatures, dice).map_or("minecraft:pig", String::as_str);
            land.spawner(at, creature);
        }
        true
    }
}

// --------------------------------------------------------------------------------------------------------------- well

struct Well {
    ground: Arc<dyn Provider>,
    suspicious: Arc<dyn Provider>,
    standard: Arc<dyn Provider>,
    slab: Arc<dyn Provider>,
    fluid: Arc<dyn Provider>,
    count: Arc<dyn Ints>,
    loot: String,
}

impl Well {
    fn read(maker: &dyn Maker, config: &Value) -> Read<Self> {
        Ok(Self {
            ground: provider_or(maker, config, "ground_provider", "minecraft:sand")?,
            suspicious: provider_or(maker, config, "suspicious_provider", "minecraft:suspicious_sand")?,
            standard: provider_or(maker, config, "standard_provider", "minecraft:sandstone")?,
            slab: provider_or(maker, config, "slab_provider", "minecraft:sandstone_slab")?,
            fluid: provider_or(maker, config, "fluid_provider", "minecraft:water")?,
            count: ints(maker, config, "suspicious_block_placements", Some(json!(1)), 0, 4)?,
            loot: loot_table(config, "suspicious_loot_table", "minecraft:archaeology/desert_well")?,
        })
    }
}

/// `BlockPos.asLong`.
fn packed([x, y, z]: At) -> i64 {
    (i64::from(x) & 0x3ff_ffff) << 38 | (i64::from(z) & 0x3ff_ffff) << 12 | i64::from(y) & 0xfff
}

impl Feature for Well {
    fn place(&self, land: &mut dyn Land, dice: &mut dyn Dice, at: At) -> bool {
        for x in -2..=2 {
            for z in -2..=2 {
                if empty(land, moved(at, [x, -1, z])) && empty(land, moved(at, [x, -2, z])) {
                    return false;
                }
            }
        }
        for x in -2i32..=2 {
            for y in -3..=3 {
                for z in -2i32..=2 {
                    let outer = x.abs() == 2 || z.abs() == 2;
                    let corner = x.abs() == 1 && z.abs() == 1;
                    let straight = x == 0 || z == 0;
                    let provider = match y {
                        -3 => Some(&self.standard),
                        -2 if straight && !outer => Some(&self.ground),
                        -1 if straight && !outer => Some(&self.fluid),
                        -2 | -1 => Some(&self.standard),
                        _ if outer && y > 0 => None,
                        _ if outer => Some(if straight { &self.slab } else { &self.standard }),
                        3 => Some(if x == 0 && z == 0 { &self.standard } else { &self.slab }),
                        _ if corner => Some(&self.standard),
                        _ => None,
                    };
                    let here = moved(at, [x, y, z]);
                    let state = match provider {
                        Some(provider) => provider.state(land, dice, here),
                        None => land.blocks().usual("minecraft:air"),
                    };
                    land.set(here, state);
                }
            }
        }
        let mut n = 0;
        // The number is drawn again every time, as in the original.
        while n < self.count.sample(dice) {
            n += 1;
            for down in 2..4 {
                let side = Side::AROUND[dice.below(4) as usize];
                let here = beside(moved(at, [0, -down, 0]), side);
                let state = self.suspicious.state(land, dice, here);
                land.set(here, state);
                land.loot(here, &self.loot, packed(here));
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::land::tests::{Field, Simple};
    use crate::random::Legacy;

    fn place(land: &mut Field, value: Value, seed: i64, at: At) -> bool {
        feature(&Simple, &value).unwrap().place(land, &mut Legacy::new(seed), at)
    }

    #[test]
    fn ore_in_stone_only() {
        let mut land = Field::new("stone");
        land.place([0, 20, 0], "dirt");
        let ore = json!({"type": "lithostitched:ore", "config": {"size": 20, "targets": [{"predicate": {"type": "minecraft:matching_blocks", "blocks": "stone"}, "state_provider": {"block": "iron_ore"}}, {"predicate": {"type": "minecraft:matching_blocks", "blocks": "dirt"}, "state_provider": {"block": "gold_ore"}}]}});
        assert!(place(&mut land, ore.clone(), 3, [0, 20, 0]));
        assert!((10..80).contains(&land.count("iron_ore")), "{}", land.count("iron_ore"));
        assert_eq!(land.named([0, 20, 0]), "gold_ore");
        // Nothing above the ground.
        assert!(!place(&mut Field::new("stone"), ore, 3, [0, 90, 0]));
    }

    #[test]
    fn dripstone_between_floor_and_ceiling() {
        let mut land = Field::new("stone");
        for x in -30..=30 {
            for z in -30..=30 {
                for y in 10..30 {
                    land.place([x, y, z], "air");
                }
            }
        }
        let stone = json!({"type": "lithostitched:large_dripstone", "state_provider": {"block": "sandstone"}, "replaceable_blocks": ["stone"],
            "column_radius": {"min_inclusive": 3, "max_inclusive": 9}, "height_scale": 1.0, "max_column_radius_to_cave_height_ratio": 0.33,
            "stalactite_bluntness": 0.6, "stalagmite_bluntness": 0.6, "wind_speed": 0.2, "min_radius_for_wind": 4, "min_bluntness_for_wind": 0.6});
        assert!(place(&mut land, stone.clone(), 4, [0, 20, 0]));
        assert!(land.count("sandstone") > 60, "{}", land.count("sandstone"));
        assert_eq!((land.named([0, 10, 0]), land.named([0, 29, 0])), ("sandstone".into(), "sandstone".into()));
        assert!(!place(&mut land, stone, 4, [0, 5, 0]));
    }

    #[test]
    fn vines_hang_down_a_wall() {
        let mut land = Field::new("air");
        for y in 0..10 {
            land.place([0, y, -1], "stone");
        }
        let vines = json!({"type": "lithostitched:vines", "max_length": 4, "can_place_on": "stone"});
        assert!(place(&mut land, vines.clone(), 0, [0, 9, 0]));
        assert_eq!(land.count("vine"), 4);
        let state = land.state([0, 6, 0]);
        assert_eq!(land.blocks().property(state, "north"), Some("true"));
        let on_dirt = json!({"type": "lithostitched:vines", "can_place_on": "dirt"});
        assert!(!place(&mut land, on_dirt, 0, [0, 2, 0]));
    }

    #[test]
    fn a_dungeon_with_chests_and_a_spawner() {
        let mut land = Field::new("stone");
        // A cave beside it: two ways in.
        for x in 3..8 {
            for y in 30..32 {
                land.place([x, y, 0], "air");
                land.place([x, y, 1], "air");
            }
        }
        let dungeon = json!({"type": "lithostitched:dungeon", "config": {"radius": 2, "max_chests": 8, "spawner_entity": ["a:ghost"], "loot_table": "a:loot"}});
        assert!(place(&mut land, dungeon.clone(), 9, [0, 30, 0]));
        assert_eq!(land.creatures, [([0, 30, 0], "a:ghost".to_owned())]);
        assert!(!land.loot.is_empty() && land.loot.iter().all(|(_, table, _)| table == "a:loot"));
        assert!(land.count("mossy_cobblestone") > land.count("spawner"));
        let (chest, ..) = land.loot[0].clone();
        assert_eq!(land.named(chest), "chest");
        // Without a way in there's no dungeon.
        assert!(!place(&mut Field::new("stone"), dungeon, 9, [0, 30, 0]));
    }

    #[test]
    fn a_well() {
        let mut land = Field::new("sand");
        assert!(place(&mut land, json!({"type": "lithostitched:well", "config": {"suspicious_block_placements": 2}}), 1, [0, 64, 0]));
        assert_eq!(land.count("water"), 5);
        assert_eq!(land.count("suspicious_sand"), land.loot.iter().map(|(at, ..)| at).collect::<std::collections::BTreeSet<_>>().len());
        assert_eq!(land.named([0, 67, 0]), "sandstone");
        assert_eq!(land.named([1, 67, 0]), "sandstone_slab");
        assert_eq!(packed([1, 2, -3]), 1i64 << 38 | (0x3ff_ffff & -3i64) << 12 | 2);
        assert!(!place(&mut Field::new("air"), json!({"type": "lithostitched:well"}), 1, [0, 64, 0]));
    }
}
