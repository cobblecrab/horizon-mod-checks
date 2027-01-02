use super::*;
use crate::page::tests::state;
use crate::scene::world::Cell;
use std::cell::RefCell;

/// Lit stone is water, a fence can have water in it (it's lit then), and every question is written down.
#[derive(Default)]
struct Pretend(RefCell<Vec<String>>);

impl Engine for Pretend {
    fn typed(&self) -> Option<String> {
        None
    }
    fn player(&self) -> String {
        "Someone".to_owned()
    }

    fn language(&self) -> String {
        "en_us".to_owned()
    }
    fn ticked(&self, _: &World, _: &Thing, _: [f64; 2]) -> Option<([f64; 3], [[f64; 3]; 2])> {
        None
    }
    fn built(&self, _: &[Built], _: &[Thing]) -> Shape {
        Shape::default()
    }
    fn build_mark(&self) -> u64 {
        0
    }
    fn languages(&self) -> std::collections::HashSet<String> {
        ["en_us".to_owned()].into()
    }
    fn packs(&self, files: &[String]) -> Vec<String> {
        files.iter().map(|_| "vanilla".to_owned()).collect()
    }
    fn pack_told(&self, _: &str) -> Option<String> {
        None
    }
    fn advances(&self, signs: &[u32], _: &'static str, _: bool) -> Vec<f32> {
        vec![6.0; signs.len()]
    }

    fn read(&self, text: &str, compound: bool) -> Result<Tag, String> {
        match horizon_core::nbt::parse_snbt(text)?.0 {
            tag if !compound || matches!(tag, Tag::Compound(_)) => Ok(tag),
            _ => Err("no compound".into()),
        }
    }
    fn unzip(&self, _: &[u8]) -> Result<Tag, String> {
        Err("no zip".into())
    }
    fn template(&self, _: &Tag) -> Template {
        Template::default()
    }
    fn item(&self, _: &str, _: &str) -> Found {
        Found::default()
    }
    fn stack(&self, _: &Tag) -> Option<ItemStack> {
        None
    }
    fn ids(&self, _: &str) -> Vec<String> {
        Vec::new()
    }
    fn set(&self, world: &mut World, place: Place, new: Option<BlockState>, flags: i32) -> bool {
        self.0.borrow_mut().push(format!("set {place:?} {}", flags));
        if block(world, place) == new {
            return false;
        }
        match new {
            None => world.take(place),
            Some(state) => world.put(
                place,
                Cell {
                    state,
                    entity: None,
                    hidden: false,
                    outline: Vec::new(),
                    fluid: None,
                    name: String::new(),
                },
            ),
        }
        true
    }
    fn beside(
        &self,
        _: &mut World,
        place: Place,
        state: Option<BlockState>,
        side: usize,
        _: Option<BlockState>,
    ) -> Option<BlockState> {
        self.0.borrow_mut().push(format!("beside {place:?} {side}"));
        state
    }
    fn settled(
        &self,
        _: &mut World,
        place: Place,
        state: Option<BlockState>,
    ) -> Option<BlockState> {
        self.0.borrow_mut().push(format!("settled {place:?}"));
        state
    }
    fn barrier(&self) -> Option<BlockState> {
        Some(state(0, false))
    }
    fn wet(&self, block: Option<BlockState>) -> Wet {
        Wet {
            source: block == Some(state(0, true)),
            water: block == Some(state(0, true)),
            holds: block == Some(state(1, false)),
            filled: (block == Some(state(1, false))).then(|| state(1, true)),
        }
    }
}

fn saved(place: Place, state: BlockState) -> Saved {
    Saved {
        place,
        state: Some(state),
        data: None,
    }
}

#[test]
fn blocks_of_a_structure_find_each_other() {
    let engine = Pretend::default();
    let mut world = World::default();
    // The water next to the fence was there before, so it runs in. What the structure brings itself doesn't.
    engine.set(&mut world, [4, 0, 0], Some(state(0, true)), 0);
    engine.0.take();
    let template = Template {
        size: [2, 1, 1],
        palettes: vec![vec![
            saved([0, 0, 0], state(0, false)),
            saved([1, 0, 0], state(1, false)),
        ]],
    };
    assert!(stand(&engine, &mut world, [2, 0, 0], &template));
    assert_eq!(block(&world, [3, 0, 0]), Some(state(1, true)));
    let log = engine.0.take();
    assert_eq!(
        log[..5],
        [
            "set [2, 0, 0] 0",
            "set [3, 0, 0] 0",
            "set [3, 0, 0] 3",
            "beside [2, 0, 0] 2",
            "beside [2, 0, -1] 3",
        ]
    );
    assert_eq!(
        log[log.len() - 2..],
        ["settled [2, 0, 0]", "settled [3, 0, 0]"]
    );

    let mut own = World::default();
    let template = Template {
        size: [2, 1, 1],
        palettes: vec![vec![
            saved([0, 0, 0], state(0, true)),
            saved([1, 0, 0], state(1, false)),
        ]],
    };
    assert!(stand(&engine, &mut own, [0; 3], &template));
    assert_eq!(block(&own, [1, 0, 0]), Some(state(1, false)));

    assert!(!stand(&engine, &mut own, [0; 3], &Template::default()));
    let flat = Template {
        size: [0, 1, 1],
        ..template
    };
    assert!(!stand(&engine, &mut own, [0; 3], &flat));
}

/// What the original's own classes answered: `tools/guideme/Structures.java`.
#[test]
fn structures_as_in_java() {
    let Ok(file) = std::env::var("GUIDEME_STRUCTURES") else {
        return;
    };
    let numbers =
        |text: &str| -> Vec<i32> { text.split(',').map(|part| part.parse().unwrap()).collect() };
    let mut count = 0;
    for line in std::fs::read_to_string(file).unwrap().lines() {
        let parts: Vec<&str> = line.split('\t').collect();
        match parts[0] {
            "U" => {
                let read = |text: &str| horizon_core::nbt::parse_snbt(text).unwrap().0;
                let ours = unpack(read(parts[1]));
                let java = match parts[2] {
                    "ok" => Ok(read(parts[3])),
                    _ => Err(parts[3].to_owned()),
                };
                assert_eq!(ours, java, "{}", parts[1]);
            }
            "F" => {
                let placed: Vec<Place> = parts[1]
                    .split_whitespace()
                    .map(|place| numbers(place).try_into().unwrap())
                    .collect();
                let java: Vec<(Place, usize)> = parts[2]
                    .split_whitespace()
                    .map(numbers)
                    .map(|all| ([all[0], all[1], all[2]], all[3] as usize))
                    .collect();
                assert_eq!(faces(&placed), java, "{line}");
            }
            _ => {
                let place = numbers(parts[1]).try_into().unwrap();
                let java: usize = parts[3].parse().unwrap();
                assert_eq!(pick(place, parts[2].parse().unwrap()), java, "{line}");
            }
        }
        count += 1;
    }
    println!("{count} the same");
}
