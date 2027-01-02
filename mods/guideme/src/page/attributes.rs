//! What stands in a tag, `MdxAttrs`: `<Tag name="text" other={3} />`.
use super::compile::{Compiler, Crash, Done, Sink};
use super::game::NoProperty;
use super::ids;
use super::yaml::number;
use crate::color::Color;
use crate::md::{Attribute, Node, Value};
use mod_api::{BlockState, ItemStack};

/// What an attribute says: nothing, a text, or something between braces.
#[derive(Clone, Copy, Debug)]
enum Said<'n> {
    Nothing,
    Text(&'n str),
    Expression(&'n str),
}

const SPREAD: &str = "Attribute spreads unsupported!";

/// `getAttribute`. Looks from left to right, and `{...others}` before it is too much for the original.
fn find<'n>(node: &'n Node, wanted: &str) -> Done<Option<Said<'n>>> {
    let attributes = node.tag().map_or(&[][..], |tag| &tag.attributes);
    for attribute in attributes {
        match attribute {
            Attribute::Spread(_) => return Err(Crash(SPREAD.to_owned())),
            Attribute::Named { name, value } if name == wanted => {
                return Ok(Some(match value {
                    None => Said::Nothing,
                    Some(Value::Text(text)) => Said::Text(text),
                    Some(Value::Expression(text)) => Said::Expression(text),
                }));
            }
            Attribute::Named { .. } => {}
        }
    }
    Ok(None)
}

/// `getAttributeString`. The original takes everything for a text, and an expression is too much for it.
pub fn plain<'n>(node: &'n Node, name: &str) -> Done<Option<&'n str>> {
    match find(node, name)? {
        None | Some(Said::Nothing) => Ok(None),
        Some(Said::Text(text)) => Ok(Some(text)),
        Some(Said::Expression(_)) => Err(Crash(format!("{name} is no text"))),
    }
}

/// The same with another text when it isn't there. One without a value is too much for the original.
pub fn plain_or<'n>(node: &'n Node, name: &str, other: &'n str) -> Done<&'n str> {
    match (find(node, name)?, plain(node, name)?) {
        (None, _) => Ok(other),
        (_, Some(text)) => Ok(text),
        _ => Err(Crash(format!("{name} has no value"))),
    }
}

/// Why an attribute can't be used.
enum Wrong {
    /// `AttributeException`.
    Said(String),
    Crash(Crash),
}

impl From<Crash> for Wrong {
    fn from(crash: Crash) -> Wrong {
        Wrong::Crash(crash)
    }
}

fn text(node: &Node, name: &str) -> Result<Option<String>, Wrong> {
    match find(node, name)? {
        None | Some(Said::Nothing) => Ok(None),
        Some(Said::Text(text)) => Ok(Some(text.to_owned())),
        Some(Said::Expression(_)) => Err(Wrong::Said(format!(
            "Expected string for '{name}' but got an expression."
        ))),
    }
}

fn boolean(node: &Node, name: &str, other: bool) -> Result<bool, Wrong> {
    match find(node, name)? {
        None => Ok(other),
        Some(Said::Nothing | Said::Expression("true")) => Ok(true),
        Some(Said::Expression("false")) => Ok(false),
        _ => Err(Wrong::Said(format!(
            "{name} should be {{true}} or {{false}}"
        ))),
    }
}

/// `Float.parseFloat`.
fn read_float(text: &str) -> Option<f32> {
    let rough = number::double(text)?;
    // Straight to the smaller kind, so that nothing is rounded twice.
    let bare = text
        .trim_matches(|c| c <= ' ')
        .trim_end_matches(['f', 'F', 'd', 'D']);
    Some(if rough.is_finite() {
        bare.parse().unwrap_or(rough as f32)
    } else {
        rough as f32
    })
}

/// `Integer.parseInt`.
fn read_int(text: &str) -> Option<i32> {
    let digits = text.strip_prefix(['+', '-']).unwrap_or(text);
    let good = !digits.is_empty() && digits.chars().all(|c| number::digit(c, 10).is_some());
    let mut value: i64 = 0;
    for digit in digits
        .chars()
        .filter_map(|c| number::digit(c, 10))
        .take_while(|_| good)
    {
        value = (value * 10 + i64::from(digit)).min(1 << 40);
    }
    if text.starts_with('-') {
        value = -value;
    }
    i32::try_from(value).ok().filter(|_| good)
}

fn float(node: &Node, name: &str, other: f32) -> Result<f32, Wrong> {
    match find(node, name)? {
        None | Some(Said::Nothing) => Ok(other),
        Some(Said::Text(text) | Said::Expression(text)) => read_float(text)
            .ok_or_else(|| Wrong::Said(format!("Malformed floating point value: '{text}'"))),
    }
}

/// `split("\\s+", 3)` of a text without spaces around it.
fn three(text: &str) -> Vec<&str> {
    let space = |c: char| matches!(c, ' ' | '\t' | '\n' | '\u{b}' | '\u{c}' | '\r');
    let mut parts = Vec::new();
    let mut rest = text.trim_matches(|c| c <= ' ');
    while parts.len() < 2
        && let Some(at) = rest.find(space)
    {
        parts.push(&rest[..at]);
        rest = rest[at..].trim_start_matches(space);
    }
    parts.push(rest);
    parts
}

/// `#RRGGBB`, `#AARRGGBB` or `transparent`.
fn read_color(text: &str) -> Option<Color> {
    if text == "transparent" {
        return Some(Color::Fixed(0));
    }
    let digits = text.strip_prefix('#')?;
    if !matches!(digits.len(), 6 | 8) || !digits.bytes().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let value = u32::from_str_radix(digits, 16).ok()?;
    Some(Color::Fixed(if digits.len() == 6 {
        value | 0xFF00_0000
    } else {
        value
    }))
}

/// Which blocks something is about, `BlockStatePredicate`: a kind of block, and what some of its properties are.
pub struct Blocks {
    block: BlockState,
    /// The property and its value.
    wanted: Vec<(String, String)>,
}

impl Compiler<'_> {
    /// Says what is wrong and goes on, or stops the page.
    fn told<T>(
        &mut self,
        sink: Sink<'_>,
        node: &Node,
        value: Result<T, Wrong>,
        other: T,
    ) -> Done<T> {
        match value {
            Ok(value) => Ok(value),
            Err(Wrong::Said(why)) => self.wrong(sink, &why, node).map(|()| other),
            Err(Wrong::Crash(crash)) => Err(crash),
        }
    }

    /// `getString`, which also catches what the others don't.
    pub fn string(&mut self, sink: Sink<'_>, node: &Node, name: &str) -> Done<Option<String>> {
        let value = text(node, name).map_err(|wrong| match wrong {
            Wrong::Crash(Crash(why)) => Wrong::Said(why),
            wrong => wrong,
        });
        self.told(sink, node, value, None)
    }

    pub fn boolean(&mut self, sink: Sink<'_>, node: &Node, name: &str, other: bool) -> Done<bool> {
        self.told(sink, node, boolean(node, name, other), other)
    }

    pub fn float(&mut self, sink: Sink<'_>, node: &Node, name: &str, other: f32) -> Done<f32> {
        self.told(sink, node, float(node, name, other), other)
    }

    pub fn int(&mut self, sink: Sink<'_>, node: &Node, name: &str, other: i32) -> Done<i32> {
        let Some(text) = self.string(sink, node, name)? else {
            return Ok(other);
        };
        let value = read_int(&text)
            .ok_or_else(|| Wrong::Said(format!("Malformed integer value: '{text}'")));
        self.told(sink, node, value, other)
    }

    /// `getEnum`: one of some words. The first one is meant when nothing is said.
    pub fn one_of<T: Copy>(
        &mut self,
        sink: Sink<'_>,
        node: &Node,
        name: &str,
        words: &[(&str, T)],
    ) -> Done<T> {
        let other = words[0].1;
        let value = text(node, name).and_then(|text| match text {
            None => Ok(other),
            Some(text) => words
                .iter()
                .find(|(word, _)| *word == text)
                .map(|(_, value)| *value)
                .ok_or_else(|| {
                    Wrong::Said(format!("Unrecognized option for attribute {name}: {text}"))
                }),
        });
        self.told(sink, node, value, other)
    }

    pub fn color(
        &mut self,
        sink: Sink<'_>,
        node: &Node,
        name: &str,
        other: Option<Color>,
    ) -> Done<Option<Color>> {
        let Some(text) = self.string(sink, node, name)? else {
            return Ok(other);
        };
        match read_color(&text) {
            Some(color) => Ok(Some(color)),
            None => self
                .wrong(sink, "Color must have format #AARRGGBB", node)
                .map(|()| other),
        }
    }

    /// `getVector3`: up to three numbers, the others are 0.
    pub fn vector(&mut self, sink: Sink<'_>, node: &Node, name: &str) -> Done<[f32; 3]> {
        let Some(text) = self.string(sink, node, name)? else {
            return Ok([0.0; 3]);
        };
        let mut vector = [0.0; 3];
        for (part, text_part) in vector.iter_mut().zip(three(&text)) {
            let Some(value) = read_float(text_part) else {
                self.wrong(sink, &format!("Malformed 3D vector: '{text}'"), node)?;
                return Ok([0.0; 3]);
            };
            *part = value;
        }
        Ok(vector)
    }

    /// `getBlockPos`.
    pub fn block_place(&mut self, sink: Sink<'_>, node: &Node, name: &str) -> Done<[i32; 3]> {
        let Some(text) = self.string(sink, node, name)? else {
            return Ok([0; 3]);
        };
        let mut place = [0; 3];
        for (part, text_part) in place.iter_mut().zip(three(&text)) {
            let Some(value) = read_int(text_part) else {
                self.wrong(sink, &format!("Invalid block position: '{text}'"), node)?;
                return Ok([0; 3]);
            };
            *part = value;
        }
        Ok(place)
    }

    /// `getPos`: `x`, `y` and `z`.
    pub fn place(&mut self, sink: Sink<'_>, node: &Node) -> Done<[i32; 3]> {
        Ok([
            self.int(sink, node, "x", 0)?,
            self.int(sink, node, "y", 0)?,
            self.int(sink, node, "z", 0)?,
        ])
    }

    /// `getRequiredId`.
    pub fn id(&mut self, sink: Sink<'_>, node: &Node, name: &str) -> Done<Option<String>> {
        let Some(text) = self.string(sink, node, name)? else {
            return self
                .wrong(sink, &format!("Missing {name} attribute."), node)
                .map(|()| None);
        };
        let text = text.trim_matches(|c| c <= ' ');
        match ids::resolve(text, ids::namespace(self.page)) {
            Ok(id) => Ok(Some(id)),
            Err(ids::Fail::Name(why) | ids::Fail::Crash(why)) => self
                .wrong(sink, &format!("Malformed id {text}: {why}"), node)
                .map(|()| None),
        }
    }

    /// `getRequiredItemAndId`: the name of an item that exists.
    pub fn item_id(&mut self, sink: Sink<'_>, node: &Node) -> Done<Option<String>> {
        let id = self.id(sink, node, "id")?;
        match id {
            Some(id) if self.game.is_item(&id) => Ok(Some(id)),
            id => {
                let id = id.as_deref().unwrap_or("null");
                self.wrong(sink, &format!("Missing item: {id}"), node)
                    .map(|()| None)
            }
        }
    }

    /// `getItemStackAndId`: nothing is said when there is no such item.
    pub fn maybe_item(
        &mut self,
        sink: Sink<'_>,
        node: &Node,
    ) -> Done<Option<(String, Option<ItemStack>)>> {
        match self.id(sink, node, "id")? {
            Some(id) if self.game.is_item(&id) => self.with_components(sink, node, id).map(Some),
            _ => Ok(None),
        }
    }

    /// `getRequiredItemStackAndId`.
    pub fn item(
        &mut self,
        sink: Sink<'_>,
        node: &Node,
    ) -> Done<Option<(String, Option<ItemStack>)>> {
        match self.item_id(sink, node)? {
            Some(id) => self.with_components(sink, node, id).map(Some),
            None => Ok(None),
        }
    }

    fn with_components(
        &mut self,
        sink: Sink<'_>,
        node: &Node,
        id: String,
    ) -> Done<(String, Option<ItemStack>)> {
        let components = self.string(sink, node, "components")?;
        let found = self.game.item(&id, components.as_deref());
        if let Some(why) = found.wrong {
            self.wrong(
                sink,
                &format!("Failed to parse component string: {why}"),
                node,
            )?;
        }
        Ok((id, found.stack))
    }

    /// `getRequiredBlockAndId`: how a block normally looks.
    pub fn block(&mut self, sink: Sink<'_>, node: &Node) -> Done<Option<BlockState>> {
        let id = self.id(sink, node, "id")?;
        let block = id.as_deref().and_then(|id| self.game.block(id));
        if block.is_none() {
            let id = id.as_deref().unwrap_or("null");
            self.wrong(sink, &format!("Missing block: {id}"), node)?;
        }
        Ok(block)
    }

    /// `applyBlockStateProperties`: the attributes that begin with `p:`, for the properties of a block. `seen` gets
    /// each one that fits.
    fn properties(
        &mut self,
        sink: Sink<'_>,
        node: &Node,
        mut state: BlockState,
        mut seen: impl FnMut(&str, &str),
    ) -> Done<BlockState> {
        let attributes = node.tag().map_or(&[][..], |tag| &tag.attributes);
        for attribute in attributes {
            let Attribute::Named { name, value } = attribute else {
                continue;
            };
            let Some(name) = name.strip_prefix("p:") else {
                continue;
            };
            let text = match value {
                Some(Value::Text(text)) => text,
                Some(Value::Expression(_)) => "",
                None => "null",
            };
            let changed = self.game.with(state, name, text);
            if changed != Err(NoProperty::Unknown) && matches!(value, Some(Value::Expression(_))) {
                return Err(Crash(format!("p:{name} is no text")));
            }
            match changed {
                Ok(changed) => {
                    seen(name, text);
                    state = changed;
                }
                Err(why) => self.bad_property(sink, node, name, text, why)?,
            }
        }
        Ok(state)
    }

    pub fn with_properties(
        &mut self,
        sink: Sink<'_>,
        node: &Node,
        state: BlockState,
    ) -> Done<BlockState> {
        self.properties(sink, node, state, |_, _| {})
    }

    fn bad_property(
        &mut self,
        sink: Sink<'_>,
        node: &Node,
        name: &str,
        value: &str,
        why: NoProperty,
    ) -> Done {
        let text = match why {
            NoProperty::Unknown => format!("block doesn't have property {name}"),
            NoProperty::Value(property) => {
                format!("Invalid value  for property {property}: {value}")
            }
        };
        self.wrong(sink, &text, node)
    }

    /// `getRequiredBlockStatePredicate`.
    pub fn blocks_of(&mut self, sink: Sink<'_>, node: &Node) -> Done<Option<Blocks>> {
        let Some(block) = self.block(sink, node)? else {
            return Ok(None);
        };
        let mut wanted: Vec<(String, String)> = Vec::new();
        self.properties(sink, node, block, |name, value| {
            // The last one counts.
            wanted.retain(|(before, _)| before != name);
            wanted.push((name.to_owned(), value.to_owned()));
        })?;
        Ok(Some(Blocks { block, wanted }))
    }

    pub fn is_one(&self, blocks: &Blocks, state: BlockState) -> bool {
        // A block has this value when giving it that value changes nothing.
        self.game.same_block(blocks.block, state)
            && blocks
                .wanted
                .iter()
                .all(|(name, value)| self.game.with(state, name, value) == Ok(state))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::md;

    fn tag(text: &str) -> Node {
        md::parse(text).unwrap().children.remove(0)
    }

    /// `MdxAttrsTest`.
    #[test]
    fn yes_and_no_as_in_the_original() {
        let read = |text| boolean(&tag(text), "attr", false);
        assert!(matches!(read("<Tag attr={true} />"), Ok(true)));
        assert!(matches!(read("<Tag attr />"), Ok(true)));
        assert!(
            matches!(read("<Tag attr={null} />"), Err(Wrong::Said(why)) if why == "attr should be {true} or {false}")
        );
        assert!(matches!(read("<Tag {...x} attr />"), Err(Wrong::Crash(_))));
    }

    #[test]
    fn numbers_as_in_java() {
        assert_eq!(read_float(" 1.5f "), Some(1.5));
        assert_eq!(read_float(""), None);
        assert_eq!(read_float("inf"), None);
        assert_eq!(read_float("1e40"), Some(f32::INFINITY));
        assert_eq!(read_float("0x1p3"), Some(8.0));
        assert_eq!(read_int("+5"), Some(5));
        assert_eq!(read_int("-2147483648"), Some(i32::MIN));
        assert_eq!(read_int("2147483648"), None);
        assert_eq!(read_int(" 5"), None);
        assert_eq!(read_int("99999999999999999999999"), None);
        assert_eq!(read_int(""), None);
        assert_eq!(three(" 1  2 3 4 "), ["1", "2", "3 4"]);
        assert_eq!(three(""), [""]);
    }

    #[test]
    fn colors_as_they_are_written() {
        assert_eq!(read_color("#ff0000"), Some(Color::Fixed(0xFFFF_0000)));
        assert_eq!(read_color("#80ff0000"), Some(Color::Fixed(0x80FF_0000)));
        assert_eq!(read_color("transparent"), Some(Color::Fixed(0)));
        assert_eq!(read_color("red"), None);
        assert_eq!(read_color("#ff00000"), None);
    }
}
