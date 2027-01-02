use super::*;
use mod_api::serde_json::json;

fn id(text: &str) -> Identifier {
    Identifier::parse(text).unwrap()
}

fn files(files: &[(&str, &[(&str, Value)])]) -> Files {
    let packs = |packs: &[(&str, Value)]| packs.iter().map(|(pack, json)| ((*pack).to_owned(), json.to_string().into_bytes())).collect();
    files.iter().map(|(path, all)| ((*path).to_owned(), packs(all))).collect()
}

fn number(value: &Value, _: &dyn Facts) -> Result<i64, String> {
    value["n"].as_i64().ok_or_else(|| "no n".into())
}

static NUMBERS: Registry<i64> = Registry::new("test:numbers", number).checked(|n| if *n < 0 { Err("below 0".into()) } else { Ok(()) });

#[test]
fn the_top_pack_wins_and_tags_add_up() {
    let entry = |n: i64| ("p", json!({"n": n}));
    let all = files(&[
        ("data/a/test/numbers/one.json", &[("low", json!({"n": 1})), ("high", json!({"n": 11}))]),
        ("data/a/test/numbers/sub/two.json", &[entry(2)]),
        ("data/a/test/numbers/three.json", &[entry(3)]),
        ("data/a/test/numbers/wrong.json", &[entry(-1)]),
        ("data/a/test/numbers/empty.json", &[("p", json!({}))]),
        ("data/a/other/numbers/four.json", &[entry(4)]),
        ("data/a/tags/test/numbers/some.json", &[("low", json!({"values": ["a:one", "#a:more", {"id": "a:gone", "required": false}]})), ("high", json!({"values": ["a:three"], "remove": ["a:one"]}))]),
        ("data/a/tags/test/numbers/more.json", &[("low", json!({"values": ["a:one"]})), ("high", json!({"replace": true, "values": ["a:sub/two"]}))]),
        ("data/a/tags/test/numbers/broken.json", &[("low", json!({"values": ["a:gone", "a:one"]}))]),
        ("data/a/tags/test/numbers/round.json", &[("low", json!({"values": ["#a:round", "a:one"]}))]),
    ]);
    NUMBERS.stage(&all, &Trusted);
    assert!(NUMBERS.now().is_empty());
    assert_eq!(NUMBERS.with_next(Loaded::len), Some(3));
    NUMBERS.publish();
    let now = NUMBERS.now();
    assert_eq!(now.get(&id("a:one")).map(|n| **n), Some(11));
    assert_eq!(now.tag(&id("a:some")), Some(&[id("a:sub/two"), id("a:three")][..]));
    assert_eq!(now.tag(&id("a:broken")), Some(&[id("a:one")][..]));
    assert_eq!(now.tag(&id("a:round")), Some(&[id("a:one")][..]));
    let set = Set::read(&json!("#a:more")).unwrap();
    assert!(set.contains(&now, &id("a:sub/two")) && !set.contains(&now, &id("a:one")));
    let holder = NUMBERS.holder(id("a:one"));
    assert_eq!(holder.get().as_deref(), Some(&11));
    // Nothing new was read, so nothing changes.
    NUMBERS.publish();
    assert_eq!(NUMBERS.now().len(), 3);
}

#[test]
fn a_set_is_a_tag_or_a_list() {
    assert_eq!(Set::read(&json!(["a", "b:c"])), Ok(Set::Ids(vec![id("minecraft:a"), id("b:c")])));
    assert!(Set::read(&json!("a:b")).is_err());
    assert!(Set::read(&json!(5)).is_err());
}

#[test]
fn a_tags_line_as_java_tells_it() {
    let line = |value: Value, remove| Line::read(&value, remove, "pack").unwrap().to_string();
    assert_eq!(line(json!("a:b"), false), "+a:b (from pack)");
    assert_eq!(line(json!({"id": "#a:b", "required": false}), true), "-#a:b? (from pack)");
}

#[test]
fn conditions_go_by_the_names_horizon_knows() {
    let known = |condition: Value| {
        let mut file = json!({"neoforge:conditions": [condition], "weight": 1});
        known_conditions(&mut file, &OnlySticks);
        file["neoforge:conditions"][0].clone()
    };
    let (yes, no) = (json!({"type": "neoforge:true"}), json!({"type": "neoforge:false"}));
    assert_eq!(known(json!({"type": "neoforge:always"})), yes);
    assert_eq!(known(json!({"type": "neoforge:never"})), no);
    assert_eq!(known(json!({"type": "neoforge:registered", "value": "stick"})), yes);
    assert_eq!(known(json!({"type": "neoforge:registered", "registry": "minecraft:item", "value": "none:x"})), no);
    assert_eq!(known(json!({"type": "neoforge:registered", "registry": "potion", "value": "luck"})), no);
    assert_eq!(known(json!({"type": "neoforge:registered", "registry": null, "value": ":stick"})), yes);
    assert_eq!(known(json!({"type": "neoforge:tag_empty", "tag": "test:sticks"})), no);
    assert_eq!(known(json!({"type": "neoforge:tag_empty", "tag": "test:nothing"})), yes);
    assert_eq!(known(json!({"type": "neoforge:mod_loaded", "modid": "neoforge"})), yes);
    let not = json!({"type": "neoforge:not", "value": {"type": "neoforge:never"}});
    assert_eq!(known(not), json!({"type": "neoforge:not", "value": no}));
    let or = json!({"type": "neoforge:or", "values": [{"type": "neoforge:never"}, {"type": "neoforge:always"}]});
    assert_eq!(known(or), json!({"type": "neoforge:or", "values": [no, yes]}));
    for same in [
        json!({"type": "neoforge:mod_loaded", "modid": "x"}),
        json!({"type": "neoforge:registered", "registry": "block", "value": "stone"}),
        json!({"type": "neoforge:tag_empty", "registry": "block", "tag": "logs"}),
        json!(5),
    ] {
        assert_eq!(known(same.clone()), same);
    }
}

struct OnlySticks;

impl Facts for OnlySticks {
    fn item(&self, id: &str) -> bool {
        id == "minecraft:stick"
    }
    fn potion(&self, _: &str) -> bool {
        false
    }
    fn effect(&self, _: &str) -> bool {
        false
    }
    fn stack(&self, _: &Value) -> bool {
        false
    }
    fn parts(&self, _: &Value, _: &Value) -> bool {
        false
    }
    fn ingredient(&self, _: &Value) -> bool {
        false
    }
    fn registered(&self, list: &str, id: &str) -> Option<bool> {
        match list {
            "minecraft:item" => Some(self.item(id)),
            "minecraft:potion" => Some(false),
            _ => None,
        }
    }
    fn tag_empty(&self, list: &str, tag: &str) -> Option<bool> {
        (list == "minecraft:item").then(|| tag != "test:sticks")
    }
    fn allowed(&self, _: &Value, _: &str) -> bool {
        true
    }
    fn potions(&self) -> Vec<String> {
        Vec::new()
    }
}
