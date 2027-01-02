//! What the ground is made of: this mod's rules and conditions, written in the game's own. The game's own take no rule
//! or condition from a mod, so each of ours becomes a few of the game's that together say the same.
use serde_json::{Value, json};

use crate::density::{at_least, compile, just_above};
use crate::json::{Read, array, field, float_or, full, id, int_range, ours, text};
use crate::land::{Dice, Maker, between};
use crate::random::{Legacy, Xoroshiro};
use crate::world::World;

/// The kind under which `src/game/` puts the files of `data/<ns>/lithostitched/<folder>`.
pub const RULES: &str = "lithostitched/surface_rule";
pub const BANDLANDS: &str = "lithostitched/bandlands";

pub fn compile_all(world: &mut World, maker: &dyn Maker) {
    // A rule that several dimensions may use gets the game's stripes of the overworld.
    world.old_dice = world.get("settings", "minecraft:overworld").is_some_and(|settings| settings["legacy_random_source"] == true);
    for id in world.registry(RULES).ids() {
        let Some(value) = world.get(RULES, &id).cloned() else { continue };
        let new = rule(world, maker, &value).and_then(|new| readable(world, maker, &new).map(|()| new)).unwrap_or_else(|error| {
            world.note(format!("Couldn't read surface rule {id}: {error}"));
            nothing()
        });
        world.registry("rules").set(&named(&id), new);
    }
    for id in world.registry("rules").ids() {
        if !world.registry("rules").mentions(&id, "lithostitched:") || id.starts_with("lithostitched:internal/") {
            continue;
        }
        let Some(value) = world.get("rules", &id).cloned() else { continue };
        match rule(world, maker, &value) {
            Ok(new) => world.registry("rules").set(&id, new),
            Err(error) => world.note(format!("Couldn't read material rule {id}: {error}")),
        }
    }
    for id in world.registry("settings").ids() {
        if !world.registry("settings").mentions(&id, "lithostitched:") {
            continue;
        }
        let Some(mut settings) = world.get("settings", &id).cloned() else { continue };
        let Some(value) = settings.get("material_rule").cloned() else { continue };
        world.old_dice = settings["legacy_random_source"] == true;
        match rule(world, maker, &value) {
            Ok(new) => {
                settings["material_rule"] = new;
                world.registry("settings").set(&id, settings);
            }
            Err(error) => world.note(format!("Couldn't read the surface rule of {id}: {error}")),
        }
    }
}

const ADDED: &str = "internal/added";

/// A rule that a modifier adds to a dimension's. One that can't be read is left out by itself, so that the world still opens.
pub fn added(modifier: &str, rule: &Value) -> Value {
    json!({"type": format!("lithostitched:{ADDED}"), "modifier": modifier, "rule": rule})
}

/// Whether the game can read a rule that is written in its own words: it doesn't open a world with one that it can't.
fn readable(world: &mut World, maker: &dyn Maker, value: &Value) -> Read<()> {
    if let Value::String(name) = value {
        return if world.has("rules", name) { Ok(()) } else { Err(format!("Unknown material rule {name}")) };
    }
    let blocks: &[&str] = match full(text(value, "type")?).as_str() {
        "minecraft:sequence" => return array(value, "sequence")?.iter().try_for_each(|one| readable(world, maker, one)),
        "minecraft:condition" => {
            let mut condition = field(value, "if_true")?;
            while condition.get("type").and_then(Value::as_str).is_some_and(|name| full(name) == "minecraft:not") {
                condition = field(condition, "invert")?;
            }
            match condition {
                Value::String(name) if world.has("conditions", name) => {}
                Value::String(name) => return Err(format!("Unknown material condition {name}")),
                condition => {
                    maker.condition(condition)?;
                    if let Some(noise) = condition.get("noise").and_then(Value::as_str).filter(|noise| !world.has("noises", noise)) {
                        return Err(format!("Unknown noise {noise}"));
                    }
                }
            }
            return readable(world, maker, field(value, "then_run")?);
        }
        "minecraft:bandlands" => &[],
        "minecraft:block" => &["result_state"],
        "minecraft:ore_vein" => &["ore_block", "raw_ore_block", "filler_block"],
        other => return Err(format!("Unknown material rule {other}")),
    };
    blocks.iter().try_for_each(|key| maker.state(field(value, key)?))
}

/// How steep the ground is depends on the dimension, which a density function isn't told. So each dimension's rules get
/// its name in them. `pairs` are the dimensions and their noise settings.
pub fn name_slopes<'a>(world: &mut World, pairs: impl Iterator<Item = (&'a String, &'a String)>) {
    let mut done = std::collections::BTreeSet::new();
    for (dimension, id) in pairs {
        let Some(settings) = world.get("settings", id).cloned() else { continue };
        let rule = &settings["material_rule"];
        // Two dimensions with the same settings: the first one's ground counts.
        if !steep(world, rule, 0) || !done.insert(id) {
            continue;
        }
        let mut new = settings.clone();
        new["material_rule"] = with_dimension(world, rule, dimension);
        world.registry("settings").set(id, new);
    }
}

/// The game wants every dimension's rule under a name of its own.
pub fn give_names(world: &mut World) {
    for id in world.registry("settings").changed() {
        let Some(mut settings) = world.get("settings", &id).cloned() else { continue };
        let Some(rule) = settings.get("material_rule").filter(|rule| !rule.is_string()).cloned() else { continue };
        let name = format!("lithostitched:internal/material_rule/{}", id.replacen(':', "/", 1));
        world.registry("rules").set(&name, rule);
        settings["material_rule"] = Value::String(name);
        world.registry("settings").set(&id, settings);
    }
}

const SLOPE: &str = "lithostitched:internal/slope";

/// Whether a slope is asked in there, or in a rule it names.
fn steep(world: &mut World, value: &Value, depth: usize) -> bool {
    match value {
        Value::String(name) if depth < 64 => {
            let inside = world.registry("rules").has(name).then(|| world.get("rules", name).cloned()).flatten();
            inside.is_some_and(|inside| steep(world, &inside, depth + 1))
        }
        Value::Object(fields) => fields.get("type").is_some_and(|name| name == SLOPE) || fields.values().any(|inside| steep(world, inside, depth)),
        Value::Array(list) => list.iter().any(|inside| steep(world, inside, depth)),
        _ => false,
    }
}

fn with_dimension(world: &mut World, value: &Value, dimension: &str) -> Value {
    match value {
        Value::String(name) if steep(world, value, 0) => {
            let inside = world.get("rules", name).cloned().unwrap_or_default();
            with_dimension(world, &inside, dimension)
        }
        Value::Object(fields) => {
            let mut new: serde_json::Map<String, Value> =
                fields.iter().map(|(key, inside)| (key.clone(), with_dimension(world, inside, dimension))).collect();
            if new.get("type").is_some_and(|name| name == SLOPE) {
                new.insert("dimension".into(), dimension.into());
            }
            Value::Object(new)
        }
        Value::Array(list) => list.iter().map(|inside| with_dimension(world, inside, dimension)).collect(),
        other => other.clone(),
    }
}

/// The name under which the game gets one of our surface rules.
fn named(id: &str) -> String {
    format!("lithostitched:internal/surface_rule/{}", id.replacen(':', "/", 1))
}

fn nothing() -> Value {
    json!({"type": "minecraft:sequence", "sequence": []})
}

fn sequence(mut rules: Vec<Value>) -> Value {
    if rules.len() == 1 { rules.remove(0) } else { json!({"type": "minecraft:sequence", "sequence": rules}) }
}

fn rule(world: &mut World, maker: &dyn Maker, value: &Value) -> Read<Value> {
    if value.is_string() {
        return Ok(value.clone());
    }
    let name = text(value, "type")?;
    if let Some(name) = ours(name) {
        return match name {
            // What it was merged with isn't saved with the world, only the dimension's own.
            "transient_merged" => rule(world, maker, field(value, "original_source")?),
            "reference" => {
                let ids = world.holders(RULES, field(value, "rules")?)?;
                if let Some(missing) = ids.iter().find(|id| !world.registry(RULES).has(id)) {
                    return Err(format!("Unknown surface rule {missing}"));
                }
                Ok(sequence(ids.iter().map(|id| Value::String(named(id))).collect()))
            }
            "bandlands" => bandlands(world, maker, &id(value, "options")?),
            ADDED => {
                let inside = field(value, "rule")?;
                Ok(rule(world, maker, inside).and_then(|new| readable(world, maker, &new).map(|()| new)).unwrap_or_else(|error| {
                    world.note(format!("Couldn't apply modifier {}: {error}", value["modifier"].as_str().unwrap_or_default()));
                    nothing()
                }))
            }
            _ => Err(format!("Unknown surface rule lithostitched:{name}")),
        };
    }
    match full(name).as_str() {
        "minecraft:sequence" => {
            let list = array(value, "sequence")?;
            let rules = list.iter().map(|one| rule(world, maker, one)).collect::<Read<Vec<_>>>()?;
            Ok(json!({"type": "minecraft:sequence", "sequence": rules}))
        }
        "minecraft:condition" => {
            let then = rule(world, maker, field(value, "then_run")?)?;
            when(world, field(value, "if_true")?, then, true)
        }
        _ => Ok(value.clone()),
    }
}

/// `then` where the condition says yes, or where it says no.
fn when(world: &mut World, condition: &Value, then: Value, yes: bool) -> Read<Value> {
    if let Value::String(name) = condition {
        if world.registry("conditions").mentions(&full(name), "lithostitched:")
            && let Some(inside) = world.get("conditions", name).cloned()
        {
            return when(world, &inside, then, yes);
        }
        return Ok(plain(condition.clone(), then, yes));
    }
    let name = text(condition, "type")?;
    let Some(name) = ours(name) else {
        let not = full(name) == "minecraft:not" && condition.to_string().contains("lithostitched:");
        return if not { when(world, field(condition, "invert")?, then, !yes) } else { Ok(plain(condition.clone(), then, yes)) };
    };
    match (name, yes) {
        ("all_of", true) | ("any_of", false) => {
            let mut then = then;
            for one in array(condition, "conditions")?.iter().rev() {
                then = when(world, one, then, yes)?;
            }
            Ok(then)
        }
        // One after the other: where the first says yes and the rule has nothing, it has nothing the second time either.
        ("any_of", true) | ("all_of", false) => {
            let list = array(condition, "conditions")?;
            Ok(sequence(list.iter().map(|one| when(world, one, then.clone(), yes)).collect::<Read<_>>()?))
        }
        ("biome", _) => {
            let biomes = field(condition, "biomes")?;
            Ok(plain(json!({"type": "minecraft:biome", "biome_is": biomes}), then, yes))
        }
        ("sample_density", _) => {
            let density = compile(world, field(condition, "density_function")?, false)?;
            let density = crate::bounds::mistakes(world, &density);
            let values = (float_or(condition, "min_inclusive", f64::MIN)?, float_or(condition, "max_inclusive", f64::MAX)?);
            where_density(world, &density, values, &then, yes)
        }
        ("slope", _) => {
            // One that can't be read counts as the usual one.
            let (least, most) = condition.get("height_difference").and_then(|range| int_range(range).ok()).unwrap_or((4, i32::MAX));
            let slope = json!({"type": SLOPE, "world": world.key});
            where_density(world, &slope, (f64::from(least), f64::from(most)), &then, yes)
        }
        _ => Err(format!("Unknown surface condition lithostitched:{name}")),
    }
}

fn plain(condition: Value, then: Value, yes: bool) -> Value {
    let condition = if yes { condition } else { json!({"type": "minecraft:not", "invert": condition}) };
    json!({"type": "minecraft:condition", "if_true": condition, "then_run": then})
}

/// The block wherever the density is 1 or more, and nothing elsewhere: a vein is there where a number below 1 isn't above its
/// density, and its filling where one isn't below its richness.
fn vein(block: &Value, density: Value) -> Value {
    json!({
        "type": "minecraft:ore_vein",
        "density": density,
        "richness": 0.0,
        "filler_gap": 0.0,
        "raw_ore_chance": 0.0,
        "ore_block": block,
        "raw_ore_block": block,
        "filler_block": block,
    })
}

/// `then` where the density is within these values. The game asks a density function in one rule only, that of ore veins,
/// so every block in `then` becomes a vein that is sure to be there within the values and nowhere else.
fn where_density(world: &mut World, density: &Value, values: (f64, f64), then: &Value, yes: bool) -> Read<Value> {
    if let Value::String(name) = then {
        if let Some(layers) = world.layers.get(name).cloned() {
            return where_density(world, density, values, &by_color(world, &layers), yes);
        }
        let inside = world.get("rules", name).cloned().ok_or_else(|| format!("Unknown material rule {name}"))?;
        return where_density(world, density, values, &inside, yes);
    }
    let within = |inside: Value| {
        let (here, elsewhere) = if yes { (inside, json!(0.0)) } else { (json!(0.0), inside) };
        json!({
            "type": "minecraft:range_choice",
            "input": density,
            "min_inclusive": at_least(values.0),
            "max_exclusive": just_above(values.1),
            "when_in_range": here,
            "when_out_of_range": elsewhere,
        })
    };
    match full(text(then, "type")?).as_str() {
        "minecraft:block" => {
            let block = field(then, "result_state")?;
            Ok(vein(block, within(json!(2.0))))
        }
        "minecraft:ore_vein" => {
            let mut vein = then.clone();
            vein["density"] = within(field(then, "density")?.clone());
            Ok(vein)
        }
        "minecraft:sequence" => {
            let list = array(then, "sequence")?;
            let rules = list.iter().map(|one| where_density(world, density, values, one, yes)).collect::<Read<Vec<_>>>()?;
            Ok(json!({"type": "minecraft:sequence", "sequence": rules}))
        }
        "minecraft:condition" => {
            let inside = where_density(world, density, values, field(then, "then_run")?, yes)?;
            Ok(json!({"type": "minecraft:condition", "if_true": field(then, "if_true")?, "then_run": inside}))
        }
        "minecraft:bandlands" => {
            let stripes = stripes(world);
            let stripes = by_color(world, &stripes);
            where_density(world, density, values, &stripes, yes)
        }
        other => Err(format!("{other} can't be used under a slope or a density function")),
    }
}

// ------------------------------------------------------------------------------------------------------- bandlands

/// How many layers there are before they start over.
const LAYERS: usize = 192;

/// The layers of a kind of badlands, from the bottom.
pub fn layers(maker: &dyn Maker, bandlands: &Value, dice: &mut dyn Dice) -> Read<Vec<Value>> {
    let mut layers = vec![field(bandlands, "base")?.clone(); LAYERS];
    for band in array(bandlands, "bands")? {
        let number = |key: &str, least: i32| crate::features::ints(maker, band, key, None, least, 256);
        match ours(text(band, "type")?) {
            Some("base") => {
                let (count, size, state) = (number("count", 0)?, number("size", 1)?, field(band, "state")?);
                for _ in 0..count.sample(dice) {
                    let size = size.sample(dice).max(0) as usize;
                    let from = dice.below(LAYERS as i32) as usize;
                    layers[from..(from + size).min(LAYERS)].fill(state.clone());
                }
            }
            Some("repeating") => {
                let (interval, size, state) = (number("interval", 1)?, number("size", 1)?, field(band, "state")?);
                let mut at = 0;
                while at < LAYERS {
                    at += interval.sample(dice) as usize;
                    // The size is drawn anew before every layer.
                    let mut layer = 0;
                    while layer < size.sample(dice) as usize {
                        if at + layer < LAYERS {
                            layers[at + layer] = state.clone();
                        }
                        layer += 1;
                    }
                    at += 1;
                }
            }
            Some("wrapped") => {
                let (interval, most) = (number("interval", 1)?, number("max_count", 1)?);
                let chance = field(band, "wrapper_chance")?.as_f64().ok_or("wrapper_chance: not a number")? as f32;
                if !(0.0..=1.0).contains(&chance) {
                    return Err(format!("wrapper_chance: {chance} outside of range [0.0:1.0]"));
                }
                let (wrapper, wrapped) = (field(band, "wrapper_state")?, field(band, "wrapped_state")?);
                let most = most.sample(dice);
                let (mut count, mut at) = (0, 0);
                while count < most && at < LAYERS {
                    layers[at] = wrapped.clone();
                    if at > 1 && dice.float() < chance {
                        layers[at - 1] = wrapper.clone();
                    }
                    if at + 1 < LAYERS && dice.float() < chance {
                        layers[at + 1] = wrapper.clone();
                    }
                    count += 1;
                    at += interval.sample(dice) as usize;
                }
            }
            _ => return Err(format!("Unknown band {}", band["type"])),
        }
    }
    Ok(layers)
}

/// The most the layers move up or down with the noise of the badlands.
const MOST_MOVED: i32 = 9;

fn bandlands(world: &mut World, maker: &dyn Maker, id: &str) -> Read<Value> {
    let options = world.get(BANDLANDS, id).cloned().ok_or_else(|| format!("Unknown bandlands {id}"))?;
    let name = format!("lithostitched:internal/bandlands/{}", id.replacen(':', "/", 1));
    if world.registry("rules").has(&name) {
        return Ok(Value::String(name));
    }
    let Some(seed) = world.seed else {
        // Nothing is made yet: only the screen where a world is set up reads this.
        return Ok(json!({"type": "minecraft:block", "result_state": field(&options, "base")?}));
    };
    // The original fills them once, for the first dimension in which a chunk is made. That is the overworld.
    let old = world.get("settings", "minecraft:overworld").is_some_and(|settings| settings["legacy_random_source"] == true);
    const NAME: &str = "minecraft:clay_bands";
    let layers = if old {
        layers(maker, &options, &mut Legacy::named(seed, NAME))?
    } else {
        layers(maker, &options, &mut Xoroshiro::named(seed, NAME))?
    };
    let rules = moving(world, &layers);
    world.registry("rules").set(&name, rules);
    world.layers.insert(name.clone(), layers);
    Ok(Value::String(name))
}

/// The stripes that the game itself gives the badlands.
fn stripes(world: &World) -> Vec<Value> {
    const NAME: &str = "minecraft:clay_bands";
    match world.seed {
        None => vec!["minecraft:terracotta".into()],
        Some(seed) if world.old_dice => clay(&mut Legacy::named(seed, NAME)),
        Some(seed) => clay(&mut Xoroshiro::named(seed, NAME)),
    }
}

/// The layers as one ore vein for each block. A density function has to choose here: the game asks every vein in a rule
/// for a whole chunk, and one for each layer took it a second.
fn by_color(world: &World, layers: &[Value]) -> Value {
    let mut blocks: Vec<&Value> = Vec::new();
    let mut numbers = Vec::new();
    for layer in layers {
        let number = blocks.iter().position(|block| *block == layer).unwrap_or_else(|| {
            blocks.push(layer);
            blocks.len() - 1
        });
        numbers.push(number);
    }
    let noise = json!({"type": "minecraft:noise", "noise": "minecraft:clay_bands_offset", "xz_scale": 1.0, "y_scale": 0.0});
    let mut layer = json!({"type": "lithostitched:internal/layer", "noise": noise, "layers": numbers, "world": world.key});
    if world.old_dice {
        layer["legacy"] = true.into();
    }
    sequence(blocks.iter().enumerate().map(|(number, block)| vein(block, json!({
        "type": "minecraft:range_choice",
        "input": layer,
        "min_inclusive": number,
        "max_exclusive": number + 1,
        "when_in_range": 2.0,
        "when_out_of_range": 0.0,
    }))).collect())
}

/// `SurfaceSystem.generateBands`: the layers of the game's badlands, from the bottom.
fn clay(dice: &mut dyn Dice) -> Vec<Value> {
    let clay = |color: &str| Value::String(format!("minecraft:{color}terracotta"));
    let mut layers = vec![clay(""); LAYERS];
    let mut at = 0;
    while at < LAYERS {
        at += dice.below(5) as usize + 1;
        if at < LAYERS {
            layers[at] = clay("orange_");
        }
        at += 1;
    }
    for (least, color) in [(1, "yellow_"), (2, "brown_"), (1, "red_")] {
        for _ in 0..between(dice, 6, 15) {
            let size = least + dice.below(3) as usize;
            let from = dice.below(LAYERS as i32) as usize;
            layers[from..(from + size).min(LAYERS)].fill(clay(color));
        }
    }
    let mut at = 0;
    for _ in 0..between(dice, 9, 15) {
        if at >= LAYERS {
            break;
        }
        layers[at] = clay("white_");
        if at > 1 && dice.boolean() {
            layers[at - 1] = clay("light_gray_");
        }
        if at + 1 < LAYERS && dice.boolean() {
            layers[at + 1] = clay("light_gray_");
        }
        at += dice.below(16) as usize + 4;
    }
    layers
}

/// A rule that gives every height its layer, with the noise that moves them up and down.
fn moving(world: &mut World, layers: &[Value]) -> Value {
    let (bottom, top) = heights(world);
    let moved = |by: i32| {
        // The layers that follow each other with one block: where each starts, from the bottom of the world.
        let mut runs: Vec<(i32, &Value)> = Vec::new();
        for y in bottom..top {
            let block = &layers[(y + by).rem_euclid(LAYERS as i32) as usize];
            if runs.last().is_none_or(|(_, last)| *last != block) {
                runs.push((y, block));
            }
        }
        highest_first(&runs)
    };
    most_moved_first(-MOST_MOVED, MOST_MOVED, &moved)
}

/// The layers for every way the noise moves them, from `least` to `most`. In halves too.
fn most_moved_first(least: i32, most: i32, moved: &impl Fn(i32) -> Value) -> Value {
    if least == most {
        return moved(least);
    }
    let middle = least + (most - least + 1) / 2;
    // Rounded as `Math.round` does: exactly half goes up.
    let more = json!({
        "type": "minecraft:noise_threshold", "noise": "minecraft:clay_bands_offset",
        "min_threshold": (f64::from(middle) - 0.5) / 4.0, "max_threshold": 1e6,
    });
    sequence(vec![plain(more, most_moved_first(middle, most, moved), true), most_moved_first(least, middle - 1, moved)])
}

/// The lowest and highest place of any kind of land.
fn heights(world: &mut World) -> (i32, i32) {
    let (mut bottom, mut top) = (-64, 320);
    for id in world.registry("settings").ids() {
        let Some(settings) = world.get("settings", &id) else { continue };
        let number = |key: &str| settings["noise"][key].as_i64().map(|number| number as i32);
        if let (Some(least), Some(height)) = (number("min_y"), number("height")) {
            bottom = bottom.min(least);
            top = top.max(least + height);
        }
    }
    (bottom, top)
}

/// Asks in halves, so that a block is found with few questions.
fn highest_first(runs: &[(i32, &Value)]) -> Value {
    if let [(_, block)] = runs {
        return json!({"type": "minecraft:block", "result_state": block});
    }
    let (low, high) = runs.split_at(runs.len() / 2);
    let above = json!({
        "type": "minecraft:y_above", "anchor": {"absolute": high[0].0}, "surface_depth_multiplier": 0, "add_stone_depth": false,
    });
    sequence(vec![plain(above, highest_first(high), true), highest_first(low)])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::land::tests::Simple;
    use crate::world::tests::world;

    /// Plays a rule as the game does, where the listed conditions hold, at one height with one noise.
    struct Spot<'a> {
        holds: &'a [&'a str],
        y: i32,
        noise: f64,
        density: f64,
    }
    impl Spot<'_> {
        fn condition(&self, value: &Value) -> bool {
            match value["type"].as_str().unwrap() {
                "minecraft:not" => !self.condition(&value["invert"]),
                "minecraft:y_above" => self.y >= value["anchor"]["absolute"].as_i64().unwrap() as i32,
                "minecraft:noise_threshold" => {
                    (value["min_threshold"].as_f64().unwrap()..=value["max_threshold"].as_f64().unwrap()).contains(&self.noise)
                }
                "minecraft:biome" => self.holds.contains(&value["biome_is"].as_str().unwrap()),
                other => self.holds.contains(&other),
            }
        }
        fn number(&self, value: &Value) -> f64 {
            if let Some(number) = value.as_f64() {
                return number;
            }
            if value["type"] == "lithostitched:internal/layer" {
                let leaf = crate::leaf::Leaf::read(value).unwrap();
                return leaf.at(7, [0, self.y, 0], &mut |_, _| self.noise).into();
            }
            if value["type"] != "minecraft:range_choice" {
                return self.density;
            }
            let input = self.number(&value["input"]);
            let within = input >= value["min_inclusive"].as_f64().unwrap() && input < value["max_exclusive"].as_f64().unwrap();
            self.number(&value[if within { "when_in_range" } else { "when_out_of_range" }])
        }
        fn rule(&self, world: &mut World, value: &Value) -> Option<Value> {
            if let Value::String(name) = value {
                let inside = world.get("rules", name).unwrap().clone();
                return self.rule(world, &inside);
            }
            match value["type"].as_str().unwrap() {
                "minecraft:block" => Some(value["result_state"].clone()),
                "minecraft:sequence" => value["sequence"].as_array().unwrap().iter().find_map(|one| self.rule(world, one)),
                "minecraft:condition" => {
                    if self.condition(&value["if_true"]) { self.rule(world, &value["then_run"]) } else { None }
                }
                "minecraft:ore_vein" => (self.number(&value["density"]) >= 1.0).then(|| value["filler_block"].clone()),
                other => panic!("{other}"),
            }
        }
    }

    fn block(name: &str) -> Value {
        json!({"type": "minecraft:block", "result_state": name})
    }

    #[test]
    fn conditions_say_the_same_in_the_games_words() {
        let (hole, steep) = (json!({"type": "minecraft:hole"}), json!({"type": "minecraft:steep"}));
        let biome = json!({"type": "lithostitched:biome", "biomes": "#a:b"});
        let density = json!({"type": "lithostitched:sample_density", "density_function": "a:d", "min_inclusive": 1, "max_inclusive": 2});
        let slope = json!({"type": "lithostitched:slope"});
        let any = |list: &[&Value]| json!({"type": "lithostitched:any_of", "conditions": list});
        let all = |list: &[&Value]| json!({"type": "lithostitched:all_of", "conditions": list});
        let not = |one: &Value| json!({"type": "minecraft:not", "invert": one});
        // What a condition means, straight from the original.
        fn means(value: &Value, spot: &Spot) -> bool {
            let list = || value["conditions"].as_array().unwrap().iter();
            match value["type"].as_str().unwrap() {
                "lithostitched:any_of" => list().any(|one| means(one, spot)),
                "lithostitched:all_of" => list().all(|one| means(one, spot)),
                "minecraft:not" => !means(&value["invert"], spot),
                "lithostitched:biome" => spot.holds.contains(&"#a:b"),
                "lithostitched:sample_density" => (1.0..=2.0).contains(&spot.density),
                "lithostitched:slope" => spot.density >= 4.0,
                other => spot.holds.contains(&other),
            }
        }
        let conditions = [
            any(&[&hole, &steep]),
            all(&[&hole, &not(&biome)]),
            not(&any(&[&all(&[&hole, &density]), &steep])),
            not(&all(&[&not(&slope), &any(&[&hole, &density])])),
            any(&[]),
            not(&all(&[])),
            all(&[&slope, &biome]),
        ];
        let mut world = world(&[]);
        for condition in &conditions {
            let value = json!({"type": "minecraft:sequence", "sequence": [
                {"type": "minecraft:condition", "if_true": condition, "then_run": {"type": "minecraft:sequence", "sequence": [
                    {"type": "minecraft:condition", "if_true": {"type": "minecraft:water"}, "then_run": block("a")}, block("b"),
                ]}},
                block("c"),
            ]});
            let new = rule(&mut world, &Simple, &value).unwrap();
            for bits in 0..16 {
                let names = ["minecraft:hole", "minecraft:steep", "#a:b", "minecraft:water"];
                let holds: Vec<&str> = (0..4).filter(|n| bits >> n & 1 == 1).map(|n| names[n]).collect();
                for density in [0.5, 1.0, 2.0, 2.5, 4.0, 9.0] {
                    let spot = Spot { holds: &holds, y: 0, noise: 0.0, density };
                    let expected = if !means(condition, &spot) { "c" } else if bits & 8 != 0 { "a" } else { "b" };
                    assert_eq!(spot.rule(&mut world, &new).unwrap(), expected, "{condition} {holds:?} {density}");
                }
            }
        }
    }

    #[test]
    fn our_own_rules_get_a_name() {
        let mut world = world(&[
            (RULES, "a:one", block("one")),
            (RULES, "a:two", json!({"type": "lithostitched:transient_merged", "original_source": block("two")})),
            ("settings", "a:s", json!({"material_rule": {"type": "lithostitched:reference", "rules": ["a:one", "a:two"]}})),
            ("settings", "a:t", json!({"material_rule": {"type": "lithostitched:reference", "rules": "a:none"}})),
        ]);
        compile_all(&mut world, &Simple);
        let names = ["lithostitched:internal/surface_rule/a/one", "lithostitched:internal/surface_rule/a/two"];
        assert_eq!(world.get("settings", "a:s").unwrap()["material_rule"]["sequence"], json!(names));
        give_names(&mut world);
        let name = "lithostitched:internal/material_rule/a/s";
        assert_eq!(world.get("settings", "a:s").unwrap()["material_rule"], name);
        assert_eq!(world.get("rules", name).unwrap()["sequence"], json!(names));
        assert_eq!(world.get("rules", names[1]).unwrap(), &block("two"));
        assert_eq!(world.notes, ["Couldn't read the surface rule of a:t: Unknown surface rule a:none"]);
    }

    #[test]
    fn a_rule_that_cant_be_read_is_left_out_alone() {
        let slope = |then: Value| json!({"type": "minecraft:condition", "if_true": {"type": "lithostitched:slope"}, "then_run": then});
        let rules = [
            slope(json!({"type": "minecraft:blok"})),
            json!({"type": "lithostitched:reference", "rules": "a:none"}),
            json!({"type": "minecraft:sequence", "sequence": [block("bad"), "a:none"]}),
            json!({"type": "minecraft:condition", "if_true": "a:none", "then_run": block("fine")}),
            block("fine"),
        ];
        let added: Vec<Value> = rules.iter().enumerate().map(|(n, rule)| added(&format!("a:{n}"), rule)).collect();
        let mut world = world(&[("settings", "a:s", json!({"material_rule": {"type": "minecraft:sequence", "sequence": added}}))]);
        compile_all(&mut world, &Simple);
        let nothing = nothing();
        assert_eq!(world.get("settings", "a:s").unwrap()["material_rule"]["sequence"], json!([nothing, nothing, nothing, nothing, block("fine")]));
        assert_eq!(world.notes.len(), 4, "{:?}", world.notes);
        assert!(world.notes.iter().enumerate().all(|(n, note)| note.starts_with(&format!("Couldn't apply modifier a:{n}: "))));
    }

    #[test]
    fn the_games_stripes_under_a_slope() {
        let mut world = world(&[]);
        world.seed = Some(7);
        let value = json!({"type": "minecraft:condition", "if_true": {"type": "lithostitched:slope"}, "then_run": {"type": "minecraft:bandlands"}});
        let new = rule(&mut world, &Simple, &value).unwrap();
        let layers = clay(&mut Xoroshiro::named(7, "minecraft:clay_bands"));
        for color in ["", "orange_", "yellow_", "brown_", "red_", "white_", "light_gray_"] {
            assert!(layers.contains(&json!(format!("minecraft:{color}terracotta"))), "{color}");
        }
        for y in -64..320 {
            for (noise, density) in [(0.3, 4.0), (-0.375, 9.0), (0.3, 3.0)] {
                let spot = Spot { holds: &[], y, noise, density };
                let by = (noise * 4.0 + 0.5_f64).floor() as i32;
                let layer = &layers[(y + by + 192) as usize % 192];
                assert_eq!(spot.rule(&mut world, &new).as_ref(), (density >= 4.0).then_some(layer), "{y} {noise} {density}");
            }
        }
    }

    #[test]
    fn bandlands_at_every_height() {
        let options = json!({"base": "base", "bands": [
            {"type": "lithostitched:base", "count": 5, "size": {"type": "uniform", "min_inclusive": 1, "max_inclusive": 3}, "state": "red"},
            {"type": "lithostitched:repeating", "interval": 20, "size": {"type": "uniform", "min_inclusive": 1, "max_inclusive": 3}, "state": "white"},
            {"type": "lithostitched:wrapped", "interval": 30, "max_count": 9, "wrapper_chance": 0.5, "wrapper_state": "grey", "wrapped_state": "black"},
        ]});
        let mut world = world(&[(BANDLANDS, "a:b", options.clone())]);
        let one = json!({"type": "lithostitched:bandlands", "options": "a:b"});
        assert_eq!(rule(&mut world, &Simple, &one).unwrap(), block("base"));
        world.seed = Some(7);
        let named = rule(&mut world, &Simple, &one).unwrap();
        let new = world.get("rules", named.as_str().unwrap()).unwrap().clone();
        let layers = layers(&Simple, &options, &mut Xoroshiro::named(7, "minecraft:clay_bands")).unwrap();
        for name in ["base", "red", "white", "grey", "black"] {
            assert!(layers.iter().any(|layer| layer == name), "{name}");
        }
        for y in -64..320 {
            for noise in [-1.9, -0.375, -0.125, 0.0, 0.1249, 0.125, 0.3, 1.2] {
                // `Math.round`.
                let by = (noise * 4.0 + 0.5_f64).floor() as i32;
                let spot = Spot { holds: &[], y, noise, density: 0.0 };
                assert_eq!(spot.rule(&mut world, &new).unwrap(), layers[(y + by + 192) as usize % 192], "{y} {noise}");
            }
        }
    }
}
