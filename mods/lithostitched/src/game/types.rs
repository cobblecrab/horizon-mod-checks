// This mod's features, steps, density functions and biomes, as the game asks for them: `fnr_litho_types`.
use ::horizon_world::worldgen::feature_graph::FeatureDefinition;
use ::horizon_world::worldgen::mod_biome_sources::ModBiomeMapperTypes;
use ::horizon_world::worldgen::mod_density_functions::ModDensityFunctionTypes;
use ::horizon_world::worldgen::mod_features::{
    ModFeature, ModFeatureRandom, ModFeatureType, ModFeatureTypes, ModFeatureWorld,
};
use ::horizon_world::worldgen::mod_placement_modifiers::{
    ModPlacementModifier, ModPlacementModifierType, ModPlacementModifierTypes, ModPlacementWorld,
};
use ::mod_lithostitched::asked::{Answers, Asked, Told};
use ::mod_lithostitched::draws::{Lists, Through as Drawing};
use ::mod_lithostitched::features::{self, Feature};
use ::mod_lithostitched::land::At;
use ::mod_lithostitched::placement::{self, Step};
use ::mod_lithostitched::serde_json::Value;
use ::std::cell::RefCell;
use ::std::sync::Arc;

use super::fnr_litho_engine::{self as engine, Live};
use super::fnr_litho_ground::{Around, Drawn, ForFeature, ForPlace, Given, Through};
use super::fnr_litho_pieces::{Building, Loose};
use super::fnr_litho_sampling::{Density, Injectors};
use super::fnr_litho_tree::TreeFeature;

type Outcome<T> = ::core::result::Result<T, String>;

fn json(text: &str) -> Outcome<Value> {
    ::mod_lithostitched::serde_json::from_str(text).map_err(|error| error.to_string())
}

::std::thread_local! {
    /// How many of a list's features were placed, for each list this thread is in.
    static COUNTS: RefCell<Vec<u64>> = const { RefCell::new(Vec::new()) };
}

fn add_one() {
    COUNTS.with_borrow_mut(|counts| {
        if let Some(count) = counts.last_mut() {
            *count += 1;
        }
    });
}

// --------------------------------------------------------------------------------------------------------- features

struct Kind(&'static str);

/// Ours, and those that `compile.rs` writes in the game's own words: a file is read before that happens too.
const FEATURES: [&str; 18] = [
    "composite",
    "dungeon",
    "large_dripstone",
    "ore",
    "placed",
    "select",
    "structure_template",
    "vines",
    "weighted_selector",
    "well",
    "internal/no",
    "internal/yes",
    "internal/begin",
    "internal/end",
    "internal/count",
    "internal/piece",
    "internal/tree",
    "internal/theirs",
];

enum Placed {
    /// Nothing, and whether that counts as placed.
    Nothing(bool),
    Begin,
    End,
    Count,
    Ours(Arc<Live>, Arc<dyn Feature>),
    Building(Arc<Live>, Building),
    Loose(Arc<Live>, Loose),
    Tree(Arc<Live>, TreeFeature, Lists, Option<Asked>),
    /// One of the game's own, with a list inside a list in it, or with one of ours that the game has no words for.
    Theirs(Arc<Live>, FeatureDefinition, Lists, Option<Asked>),
}

/// One of the game's pieces as the game reads it, and what of ours is in it.
fn asked(live: &Live, value: Value) -> Outcome<(Value, Option<Asked>)> {
    Ok(match Asked::read(&*live.maker, &value)? {
        Some((value, asked)) => (value, Some(asked)),
        None => (value, None),
    })
}

impl ModFeatureType for Kind {
    fn decode(&self, text: &str) -> Outcome<Arc<dyn ModFeature>> {
        Ok(Arc::new(match self.0 {
            "internal/yes" => Placed::Nothing(true),
            "internal/begin" => Placed::Begin,
            "internal/end" => Placed::End,
            "internal/count" => Placed::Count,
            _ => {
                let value = json(text)?;
                match engine::key_of(&value) {
                    Some(live) if self.0 == "internal/piece" => Placed::Building(live, Building::read(&value)),
                    Some(live) if self.0 == "structure_template" => Placed::Loose(live, Loose::read(&value)?),
                    Some(live) if self.0 == "internal/tree" => {
                        let mut value = value;
                        // The kind of the tree itself is ours, so without it `Asked` looks inside.
                        if let Some(fields) = value.as_object_mut() {
                            fields.remove("type");
                        }
                        let (value, asked) = asked(&live, value)?;
                        let tree = TreeFeature::decode(&value, &live.maker).map_err(|error| error.to_string())?;
                        Placed::Tree(live, tree, Lists::read(&value)?, asked)
                    }
                    Some(live) if self.0 == "internal/theirs" => {
                        let read = asked(&live, value["feature"].clone()).and_then(|(feature, asked)| {
                            Ok(Placed::Theirs(live.clone(), live.maker.their_feature(&feature)?, Lists::read(&feature)?, asked))
                        });
                        read.unwrap_or_else(|error| {
                            ::log::warn!("Lithostitched: a feature with something of this mod in it is left out: {error}");
                            Placed::Nothing(false)
                        })
                    }
                    Some(live) => {
                        let feature = features::feature(&*live.maker, &value)?;
                        Placed::Ours(live, feature)
                    }
                    None => Placed::Nothing(false),
                }
            }
        }))
    }
}

impl ModFeature for Placed {
    fn place(&self, world: &mut dyn ModFeatureWorld, random: &mut dyn ModFeatureRandom, origin: At) -> Outcome<bool> {
        Ok(match self {
            Self::Nothing(placed) => *placed,
            Self::Begin => {
                COUNTS.with_borrow_mut(|counts| counts.push(0));
                false
            }
            Self::End => {
                COUNTS.with_borrow_mut(|counts| counts.pop());
                false
            }
            Self::Count => {
                add_one();
                true
            }
            Self::Ours(live, feature) => {
                let mut shown = ForFeature(world);
                feature.place(&mut Around::new(&mut shown, live), &mut Given(random), origin)
            }
            Self::Tree(live, tree, lists, asked) => {
                let mut shown = ForFeature(world);
                let mut around = Around::new(&mut shown, live);
                let mut dice = Given(random);
                let mut dice = Drawing(&mut dice, lists);
                match asked {
                    None => tree.grow(&live.maker, &mut around, &mut dice, origin, None)?,
                    Some(asked) => {
                        let answers = Answers::new(asked, &mut dice);
                        tree.grow(&live.maker, &mut around, &mut Told(&answers), origin, Some(&answers))?
                    }
                }
            }
            Self::Theirs(live, feature, lists, asked) => {
                let mut shown = ForFeature(world);
                let mut around = Around::new(&mut shown, live);
                let blocks = live.maker.tree_blocks()?.basics::<String>().map_err(|error| format!("{error:?}"))?;
                let mut dice = Given(random);
                let mut dice = Drawing(&mut dice, lists);
                let mut world = Through::new(&mut around, &live.maker.shared, origin);
                match asked {
                    None => feature.place(&mut world, &mut Drawn(&mut dice), origin, blocks),
                    Some(asked) => {
                        let answers = Answers::new(asked, &mut dice);
                        feature.place(&mut world.asking(&answers), &mut Drawn(&mut Told(&answers)), origin, blocks)
                    }
                }
                .map_err(|error| format!("{error:?}"))?
            }
            Self::Loose(live, building) => {
                let mut shown = ForFeature(world);
                building.place(live, &mut Around::new(&mut shown, live), &mut Given(random), origin)
            }
            Self::Building(live, building) => {
                let mut shown = ForFeature(world);
                building.place(live, &mut Around::new(&mut shown, live), &mut Given(random), origin)
            }
        })
    }
}

pub fn features(types: &mut ModFeatureTypes) {
    for name in FEATURES {
        types.insert(format!("lithostitched:{name}"), Arc::new(Kind(name)));
    }
}

// ------------------------------------------------------------------------------------------------------------ steps

struct StepKind(&'static str);

const STEPS: [&str; 8] =
    ["condition", "noise_slope", "offset", "internal/predicate", "internal/scan", "internal/gate", "internal/count", "internal/start"];

enum Steps {
    /// One that isn't in a world of ours.
    Nowhere,
    /// Only while this many were placed.
    Gate(u64),
    Count,
    /// The first of a list. It remembers where that starts.
    Start(Arc<str>),
    Ours(Arc<Live>, Step),
}

impl ModPlacementModifierType for StepKind {
    fn decode(&self, text: &str) -> Outcome<Arc<dyn ModPlacementModifier>> {
        let value = json(text)?;
        Ok(Arc::new(match self.0 {
            "internal/gate" => Steps::Gate(value["count"].as_u64().unwrap_or(0)),
            "internal/count" => Steps::Count,
            "internal/start" => Steps::Start(value["name"].as_str().unwrap_or_default().into()),
            _ => match engine::key_of(&value) {
                Some(live) => {
                    let step = placement::step(&*live.maker, &value)?;
                    Steps::Ours(live, step)
                }
                None => Steps::Nowhere,
            },
        }))
    }
}

impl ModPlacementModifier for Steps {
    fn positions(
        &self,
        world: &mut dyn ModPlacementWorld,
        random: &mut dyn ModFeatureRandom,
        origin: At,
    ) -> Outcome<Vec<At>> {
        Ok(match self {
            Self::Nowhere => Vec::new(),
            Self::Gate(count) if COUNTS.with_borrow(|counts| counts.last() == Some(count)) => vec![origin],
            Self::Gate(_) => Vec::new(),
            Self::Count => {
                add_one();
                vec![origin]
            }
            Self::Start(name) => {
                // The whole list starts in the lowest corner of its chunk. One inside another list doesn't.
                if origin[0] & 15 == 0 && origin[2] & 15 == 0 && world.min_y() == Some(origin[1]) {
                    super::fnr_litho_ground::fills([origin[0] >> 4, origin[2] >> 4], name);
                }
                vec![origin]
            }
            Self::Ours(live, step) => {
                let mut shown = ForPlace(world);
                step.places(&mut Around::new(&mut shown, live), &mut Given(random), origin)
            }
        })
    }
}

pub fn steps(types: &mut ModPlacementModifierTypes) {
    for name in STEPS {
        types.insert(format!("lithostitched:{name}"), Arc::new(StepKind(name)));
    }
}

// ----------------------------------------------------------------------------------------------- numbers and biomes

/// Also those that `density.rs` writes in the game's own words: the game reads every file before that, and one it doesn't
/// know makes it leave out all of them.
const DENSITIES: [&str; 16] = [
    "axis",
    "ceil",
    "cellular",
    "cos",
    "fast_noise",
    "floor",
    "internal/merged",
    "internal/layer",
    "internal/slope",
    "mix",
    "original_marker",
    "select",
    "shift",
    "sin",
    "sqrt",
    "wrapped_marker",
];

pub fn densities(types: &mut ModDensityFunctionTypes) {
    for name in DENSITIES {
        types.insert(format!("lithostitched:{name}"), Arc::new(Density { name }));
    }
}

pub fn biomes(types: &mut ModBiomeMapperTypes) {
    types.insert("lithostitched:injector".into(), Arc::new(Injectors));
}
