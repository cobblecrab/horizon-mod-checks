//! `/placebo`: `HandToJsonCommand`, `GetDimensionTypeCommand` and `SerializeLootTableCommand`.
use std::{
    cell::{Cell, RefCell},
    fs,
    path::PathBuf,
    sync::OnceLock,
};

use mod_api::{Command, CommandArgumentValue, CommandInvocation, Identifier, ServerHost, Text, TextHover, serde_json::Value};

use crate::{ID, json::Json, loot};

const TABLE: &str = "loot_table";
/// What an item consists of.
const ITEM: [&str; 3] = ["id", "count", "components"];
/// Where the game keeps what comes after `/placebo serialize_loot_table`.
const ARGUMENT: &str = "/children/placebo/children/serialize_loot_table/children/loot_table";

/// The game's folder.
pub(crate) static FOLDER: OnceLock<PathBuf> = OnceLock::new();

// A command runs from start to end on one thread. With regions on, others may run on other threads at the same moment.
thread_local! {
    /// The table that's asked for. The game hands it over just before the command runs (`src/mixins/loot_table.rs`).
    static FOUND: RefCell<Option<Value>> = const { RefCell::new(None) };
    /// Our own command ran, and its answer is 0.
    static RAN: Cell<bool> = const { Cell::new(false) };
    /// It broke down, which in Java is more than a "no": then nothing of an answer is stored, and everybody gets to see it.
    static BROKE: Cell<bool> = const { Cell::new(false) };
}

pub(crate) fn usages() -> [Command; 3] {
    [
        Command::op(&format!("{ID} serialize_loot_table <{TABLE}:resource:minecraft:{TABLE}>"), 2),
        Command::new(&format!("{ID} hand")),
        Command::new(&format!("{ID} get_dimension_type")),
    ]
}

fn table_id(command: &CommandInvocation) -> Option<String> {
    match command.argument(TABLE)? {
        CommandArgumentValue::Id(id) => Some(id.to_string()),
        CommandArgumentValue::String(id) => Some(id.clone()),
        _ => None,
    }
}

/// In Java the command also takes a table that's typed out. It has no name, so then the original says it isn't found. Horizon knows such
/// an argument for its own commands, and this gives it to ours.
pub fn table_argument(tree: &mut Value) {
    if let Some(node) = tree.pointer_mut(ARGUMENT).and_then(Value::as_object_mut) {
        node.insert("parser".to_owned(), "minecraft:loot_table".into());
        node.remove("properties");
    }
}

/// Whether our command got a table that's typed out, instead of a name.
pub fn typed_out(literals: &[String], text: &str) -> bool {
    literals.first().is_some_and(|word| word == ID) && Identifier::parse(text).is_err()
}

/// Which loot table the game has to look up.
pub fn wanted(command: &CommandInvocation) -> Option<String> {
    let [mod_id, what] = &command.literals[..] else {
        return None;
    };
    if mod_id == ID && what == "serialize_loot_table" { table_id(command) } else { None }
}

pub fn found(table: Option<Value>) {
    FOUND.set(table);
}

/// What the game answers with instead of 1, and whether our command broke down.
pub fn answer<E>(given: Result<i32, E>) -> (Result<i32, E>, bool) {
    let ran = RAN.take();
    (given.map(|given| if ran { 0 } else { given }), BROKE.take())
}

fn fail(host: &mut dyn ServerHost, text: Text) {
    let _ = host.mod_command_fail(text);
}

/// What Minecraft says when a command breaks down.
fn broke(host: &mut dyn ServerHost) {
    BROKE.set(true);
    fail(host, Text::translate("command.failed", Vec::new()));
}

/// The original asks what's held without looking whether anything is. Minecraft shows why it broke down with the mouse on it.
fn nothing_held(host: &mut dyn ServerHost) {
    BROKE.set(true);
    let mut text = Text::translate("command.failed", Vec::new());
    text.style.hover = Some(TextHover::Text(Box::new(Text::literal("Value must be within range [1;99]: 0"))));
    fail(host, text);
}

/// An item and the items in it, in the order in which Java writes their fields. Horizon doesn't keep the order in which the parts of an
/// item were set, so those are in the order of the alphabet.
pub(crate) fn item(json: Value) -> Json {
    match json {
        Value::Array(list) => Json::List(list.into_iter().map(item).collect()),
        Value::Object(mut fields) => {
            let is_item = fields.contains_key("id") && fields.keys().all(|key| ITEM.contains(&key.as_str()));
            let first = if is_item { ITEM.iter().filter_map(|key| fields.remove_entry(*key)).collect() } else { Vec::new() };
            Json::Object(first.into_iter().chain(fields).map(|(key, value)| (key, item(value))).collect())
        }
        other => Json::Plain(other),
    }
}

fn hand(host: &mut dyn ServerHost, command: &CommandInvocation) {
    let Some(living) = command.entity.and_then(|entity| host.living(entity)) else {
        return broke(host);
    };
    let Some(held) = living.weapon_item(host) else {
        return nothing_held(host);
    };
    let json = host.item_to_json(Some(&held)).ok();
    let Some(json) = json.and_then(|json| mod_api::serde_json::from_str::<Value>(&json).ok()) else {
        return broke(host);
    };
    let text = Text::literal(format!("Currently Held Item:\n{}", item(json).pretty()));
    let _ = match command.player() {
        Some(player) => player.tell(host, text).map(|_| ()),
        None => host.commands().feedback(text),
    };
}

fn dimension_type(host: &mut dyn ServerHost, command: &CommandInvocation) {
    let level = command.dimension.id(host).and_then(|dimension| host.level(&dimension));
    let Some(kind) = level.and_then(|level| level.dimension_type(host)) else {
        return broke(host);
    };
    let _ = host.commands().feedback_broadcast(Text::translate("Dimension type for current level: %s", vec![Text::literal(kind.id)]));
}

/// `RuntimeDatagenHelpers.write`.
fn write(path: &str, text: &str) -> std::io::Result<()> {
    let file = FOLDER.get().cloned().unwrap_or_default().join(path);
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder)?;
    }
    fs::write(file, text)
}

fn loot_table(host: &mut dyn ServerHost, command: &CommandInvocation) {
    let Some(id) = table_id(command).and_then(|id| Identifier::parse(&id).ok()) else {
        return broke(host);
    };
    let Some(table) = FOUND.take() else {
        return fail(host, Text::translate("placebo.cmd.not_found", vec![Text::literal(id.to_string())]));
    };
    let path = format!("datagen/{}/{TABLE}/{}.json", id.namespace(), id.path());
    if let Err(error) = write(&path, &loot::written(table)) {
        log::error!("Failed to write {path}: {error}");
    }
    let told = Text::translate("placebo.cmd.serialize_success", vec![Text::literal(id.to_string()), Text::literal(path)]);
    let _ = host.commands().feedback_broadcast(told);
}

/// True when the command was ours.
pub(crate) fn run(host: &mut dyn ServerHost, command: &CommandInvocation) -> bool {
    let [mod_id, what] = &command.literals[..] else {
        return false;
    };
    if mod_id != ID {
        return false;
    }
    match what.as_str() {
        "hand" => hand(host, command),
        "get_dimension_type" => dimension_type(host, command),
        "serialize_loot_table" => loot_table(host, command),
        _ => return false,
    }
    RAN.set(true);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use mod_api::serde_json::json;

    #[test]
    fn an_item_starts_with_its_name() {
        let stone = json!({"components": {"b:id": 1, "a:x": {"id": "y", "z": 1}}, "count": 3, "id": "a:stone"});
        let bag = json!({"id": "a:bag", "count": 1, "components": {"a:contents": [stone]}});
        let text = item(bag).pretty().replace([' ', '\n'], "");
        assert_eq!(
            text,
            r#"{"id":"a:bag","count":1,"components":{"a:contents":[{"id":"a:stone","count":3,"components":{"a:x":{"id":"y","z":1},"b:id":1}}]}}"#
        );
    }

    #[test]
    fn only_our_own_command_answers_0() {
        RAN.set(true);
        assert_eq!(answer::<()>(Ok(1)), (Ok(0), false));
        assert_eq!(answer::<()>(Ok(1)), (Ok(1), false));
        RAN.set(true);
        BROKE.set(true);
        assert_eq!(answer(Err(())), (Err(()), true));
        assert_eq!(answer::<()>(Ok(1)), (Ok(1), false));
    }

    #[test]
    fn only_our_own_command_takes_a_table_that_is_typed_out() {
        let words = |words: &[&str]| words.iter().map(|word| (*word).to_owned()).collect::<Vec<_>>();
        assert!(typed_out(&words(&[ID, "serialize_loot_table"]), "{pools:[]}") && !typed_out(&words(&["other"]), "{pools:[]}"));
        assert!(!typed_out(&words(&[ID, "serialize_loot_table"]), "minecraft:chests/igloo_chest"));
        let node = || json!({"type": "argument", "parser": "minecraft:resource_key", "properties": {"registry": "minecraft:loot_table"}, "executable": true});
        let tree = |root: &str| json!({"children": {root: {"children": {"serialize_loot_table": {"children": {TABLE: node()}}}}}});
        let (mut ours, mut other) = (tree(ID), tree("other"));
        table_argument(&mut ours);
        table_argument(&mut other);
        assert_eq!(ours.pointer(ARGUMENT), Some(&json!({"type": "argument", "parser": "minecraft:loot_table", "executable": true})));
        assert_eq!(other, tree("other"));
    }
}
