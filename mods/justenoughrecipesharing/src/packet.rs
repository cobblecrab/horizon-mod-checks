//! What goes to the server and from there to every player (`ShareRecipePacket`), byte for byte as in the original.
use mod_api::serde_json::{Map, Number, Value};
use mod_api::{Compound, PayloadCodec, PayloadDecodeError, PayloadEncodeError, PayloadReader, PayloadWriter, Tag, payload_schema_leaf};
use std::any::TypeId;

/// The longest name, counted as Java does: `stringUtf8(16)`.
pub const LONGEST_NAME: usize = 16;

/// What a slot showed when the recipe was shared: `FocusPayload`.
#[derive(Clone, Debug, PartialEq)]
pub struct Shown {
    /// `INPUT`, `OUTPUT`, `CRAFTING_STATION` or `RENDER_ONLY`.
    pub role: String,
    pub ingredient: Tag,
}

impl Shown {
    fn to_tag(&self) -> Tag {
        Tag::compound([("role", Tag::String(self.role.as_str().into())), ("ingredient", self.ingredient.clone())])
    }
    fn from_tag(tag: &Tag) -> Option<Self> {
        let Some(Tag::String(role)) = tag.get("role") else { return None };
        let role = role.to_string_lossy();
        ROLES.contains(&role.as_str()).then_some(())?;
        Some(Self { role, ingredient: tag.get("ingredient")?.clone() })
    }
}

const ROLES: [&str; 4] = ["INPUT", "OUTPUT", "CRAFTING_STATION", "RENDER_ONLY"];

#[derive(Clone, Debug, PartialEq)]
pub struct Share {
    /// The kind of page, such as `minecraft:crafting`.
    pub page: String,
    /// [`wrapped`].
    pub recipe: Tag,
    pub shown: Vec<Shown>,
    pub sharer: String,
}

/// What kind of recipe [`Share::recipe`] holds. Something burning in a furnace is written apart from all others.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Normal,
    Fuel,
}

/// `wrapPayload`.
pub fn wrapped(kind: Kind, data: Tag) -> Tag {
    let kind = if kind == Kind::Fuel { "fuel" } else { "normal" };
    Tag::compound([("kind", Tag::String(kind.into())), ("data", data)])
}

/// `isFuelPayload` and `unwrapNormalPayload`: what is in it. None when it is wrapped with nothing in it.
pub fn unwrapped(recipe: &Tag) -> (Kind, Option<&Tag>) {
    let kind = match recipe.get("kind") {
        Some(Tag::String(kind)) if kind.to_string_lossy() == "fuel" => Kind::Fuel,
        Some(_) => Kind::Normal,
        None => return (Kind::Normal, Some(recipe)),
    };
    (kind, recipe.get("data"))
}

/// The first 16 letters of a name, as Java counts them.
pub fn cut(name: &str) -> String {
    let units: Vec<u16> = name.encode_utf16().take(LONGEST_NAME).collect();
    String::from_utf16_lossy(&units)
}

impl PayloadCodec for Share {
    fn encode(&self, out: &mut PayloadWriter) {
        out.string(&self.page);
        put(out, &self.recipe);
        out.list(&self.shown, usize::MAX, |out, shown| put(out, &shown.to_tag()));
        out.string(&self.sharer);
    }
    /// It takes all there is: a reader can't show the bytes of a tag, which only the tag's own reader knows the end of.
    fn decode(input: &mut PayloadReader<'_>) -> Result<Self, PayloadDecodeError> {
        let all = (0..input.remaining()).map(|_| input.u8()).collect::<Result<Vec<_>, _>>()?;
        let mut rest = &all[..];
        let page = id(&part(&mut rest, PayloadReader::string)?).ok_or(PayloadDecodeError::InvalidValue)?;
        let recipe = tag(&mut rest)?;
        let count = part(&mut rest, PayloadReader::var_int)?;
        if count < 0 {
            return Err(PayloadDecodeError::InvalidValue);
        }
        let mut shown = Vec::new();
        for _ in 0..count {
            shown.push(Shown::from_tag(&tag(&mut rest)?).ok_or(PayloadDecodeError::InvalidValue)?);
        }
        let sharer = part(&mut rest, PayloadReader::string)?;
        if sharer.encode_utf16().count() > LONGEST_NAME {
            return Err(PayloadDecodeError::InvalidValue);
        }
        if !rest.is_empty() {
            return Err(PayloadDecodeError::Trailing { bytes: rest.len() as u64 });
        }
        Ok(Self { page, recipe, shown, sharer })
    }
    fn schema(_: &mut Vec<TypeId>) -> u64 {
        payload_schema_leaf("justenoughrecipesharing:share_recipe_data/1")
    }
}

/// An `Identifier`, written out. None for a text that can't be one.
fn id(text: &str) -> Option<String> {
    let (space, path) = text.split_once(':').unwrap_or(("", text));
    let space = if space.is_empty() { "minecraft" } else { space };
    let right = |part: &str, slash: bool| part.bytes().all(|c| matches!(c, b'a'..=b'z' | b'0'..=b'9' | b'_' | b'-' | b'.') || slash && c == b'/');
    (right(space, false) && right(path, true)).then(|| format!("{space}:{path}"))
}

/// `ByteBufCodecs.TAG`.
fn put(out: &mut PayloadWriter, tag: &Tag) {
    match tag.to_network_bytes() {
        Ok(bytes) => out.raw(&bytes),
        // Only what is nested more than 512 deep, or has a text of more than 65535 bytes.
        Err(_) => out.fail(PayloadEncodeError::TooDeep),
    }
}
fn tag(rest: &mut &[u8]) -> Result<Tag, PayloadDecodeError> {
    match Tag::from_network_bytes(rest, None) {
        Ok((tag, read)) if tag != Tag::End => {
            *rest = &rest[read..];
            Ok(tag)
        }
        _ => Err(PayloadDecodeError::InvalidValue),
    }
}
/// Reads one piece that isn't a tag.
fn part<'a, T>(rest: &mut &'a [u8], read: impl FnOnce(&mut PayloadReader<'a>) -> Result<T, PayloadDecodeError>) -> Result<T, PayloadDecodeError> {
    let mut reader = PayloadReader::new(rest);
    let value = read(&mut reader)?;
    *rest = &rest[rest.len() - reader.remaining()..];
    Ok(value)
}

/// JEI writes recipes and ingredients as JSON. On the way they are what Minecraft sends: whole numbers stay whole, yes and no become
/// a byte, and nothing at all, which Minecraft's own form doesn't know, a row of no bytes. So the other side reads back the same.
pub fn to_tag(value: &Value) -> Tag {
    match value {
        Value::Null => Tag::ByteArray(Vec::new()),
        Value::Bool(on) => Tag::Byte((*on).into()),
        Value::Number(number) => match number.as_i64() {
            Some(whole) => i32::try_from(whole).map_or(Tag::Long(whole), Tag::Int),
            None => Tag::Double(number.as_f64().unwrap_or_default().to_bits()),
        },
        Value::String(text) => Tag::String(text.as_str().into()),
        Value::Array(all) => Tag::List(all.iter().map(to_tag).collect()),
        Value::Object(all) => Tag::Compound(all.iter().map(|(key, value)| (key.as_str().into(), to_tag(value))).collect::<Compound>()),
    }
}

/// Back from [`to_tag`].
pub fn to_json(tag: &Tag) -> Value {
    match tag {
        Tag::End => Value::Null,
        Tag::ByteArray(all) if all.is_empty() => Value::Null,
        Tag::Byte(on @ 0..=1) => Value::Bool(*on == 1),
        Tag::Byte(value) => (*value).into(),
        Tag::Short(value) => (*value).into(),
        Tag::Int(value) => (*value).into(),
        Tag::Long(value) => (*value).into(),
        Tag::Float(bits) => Number::from_f64(f32::from_bits(*bits).into()).into(),
        Tag::Double(bits) => Number::from_f64(f64::from_bits(*bits)).into(),
        Tag::String(text) => text.to_string_lossy().into(),
        Tag::ByteArray(all) => all.iter().map(|value| Value::from(*value as i8)).collect(),
        Tag::IntArray(all) => all.iter().map(|value| Value::from(*value)).collect(),
        Tag::LongArray(all) => all.iter().map(|value| Value::from(*value)).collect(),
        Tag::List(all) => all.iter().map(to_json).collect(),
        Tag::Compound(all) => Value::Object(all.iter().map(|(key, value)| (key.to_string_lossy(), to_json(value))).collect::<Map<_, _>>()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mod_api::serde_json::json;
    use mod_api::{decode_payload, encode_payload};

    fn share() -> Share {
        Share {
            page: "minecraft:crafting".into(),
            recipe: wrapped(Kind::Normal, Tag::String("minecraft:stick".into())),
            shown: vec![Shown { role: "INPUT".into(), ingredient: to_tag(&json!({"type": "item_stack", "ingredient": {"id": "minecraft:oak_planks"}})) }],
            sharer: "Steve".into(),
        }
    }
    fn read(share: &Share) -> Result<Share, PayloadDecodeError> {
        decode_payload(&encode_payload(share, 100_000).unwrap())
    }

    /// The bytes that `ShareRecipePacket.STREAM_CODEC` writes: a text is its length and its letters, a tag is its kind and what is in it,
    /// and in a tag every name has a length of two bytes.
    #[test]
    fn its_bytes_are_those_of_the_original() {
        let small = Share { shown: Vec::new(), recipe: wrapped(Kind::Normal, Tag::String("a:b".into())), page: "a:p".into(), sharer: "Al".into() };
        let bytes = b"\x03a:p\x0a\x08\x00\x04data\x00\x03a:b\x08\x00\x04kind\x00\x06normal\x00\x00\x02Al";
        assert_eq!(encode_payload(&small, 1000).unwrap(), bytes);
        assert_eq!(decode_payload::<Share>(bytes), Ok(small));
        assert_eq!(read(&share()), Ok(share()));
    }

    #[test]
    fn what_the_original_refuses_is_refused() {
        let bad = |change: fn(&mut Share)| {
            let mut share = share();
            change(&mut share);
            read(&share)
        };
        assert!(bad(|_| ()).is_ok());
        assert!(bad(|share| share.sharer = "a".repeat(16)).is_ok());
        assert!(bad(|share| share.sharer = "a".repeat(17)).is_err());
        assert!(bad(|share| share.page = "Not an id".into()).is_err());
        assert!(bad(|share| share.recipe = Tag::End).is_err());
        assert!(bad(|share| share.shown[0].role = "input".into()).is_err());
        let few = b"\x03a:p\x08\x00\x01x\xff\xff\xff\xff\x0f\x02Al";
        assert!(decode_payload::<Share>(few).is_err(), "fewer slots than none");
        let mut long = encode_payload(&share(), 1000).unwrap();
        long.push(0);
        assert!(decode_payload::<Share>(&long).is_err());
        for end in 0..long.len() - 1 {
            assert!(decode_payload::<Share>(&long[..end]).is_err(), "{end}");
        }
    }

    #[test]
    fn a_page_without_the_name_of_its_mod_is_one_of_the_game() {
        for (text, whole) in [("crafting", Some("minecraft:crafting")), (":crafting", Some("minecraft:crafting")), ("a:b/c", Some("a:b/c")), ("a/b:c", None)] {
            assert_eq!(id(text).as_deref(), whole, "{text}");
        }
    }

    #[test]
    fn a_recipe_is_wrapped_with_its_kind() {
        let data = Tag::Int(3);
        for kind in [Kind::Normal, Kind::Fuel] {
            assert_eq!(unwrapped(&wrapped(kind, data.clone())), (kind, Some(&data)));
        }
        assert_eq!(unwrapped(&data), (Kind::Normal, Some(&data)), "one without a kind is the recipe itself");
        assert_eq!(unwrapped(&Tag::compound([("kind", Tag::String("normal".into()))])), (Kind::Normal, None));
    }

    #[test]
    fn a_name_is_cut_after_16_letters() {
        assert_eq!(cut("Steve"), "Steve");
        assert_eq!(cut("ABCDEFGHIJKLMNOPQ"), "ABCDEFGHIJKLMNOP");
    }

    #[test]
    fn json_comes_back_as_it_went() {
        let all = json!({"a": null, "b": [true, false, 1, -7, 5_000_000_000_i64, 0.5, "x", [], {}], "c": {"d": [[1], ["y"]]}});
        assert_eq!(to_json(&to_tag(&all)), all);
        let tag = to_tag(&all);
        let sent = Tag::from_network_bytes(&tag.to_network_bytes().unwrap(), None).unwrap().0;
        assert_eq!(to_json(&sent), all);
    }
}
