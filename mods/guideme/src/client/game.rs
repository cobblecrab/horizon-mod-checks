//! What a page asks of the game, answered by the real one.
use super::properties;
use super::recipes::Book;
use crate::engine::{self, Engine, Thing};
use crate::guides::Icon;
use crate::layout::rect::Size;
use crate::page::game::{Found, Game, NoProperty, Refused};
use crate::page::recipes::Recipe;
use crate::page::yaml::Yaml;
use crate::scene::world::{Around, Being, World};
use mod_api::{
    BlockMetadata, BlockState, BlockStateRecord, ClientHost, Compound, GuiEntity, HostBlockStates,
    Identifier, ItemStack, SceneEntity, Tag, Text,
};
use std::sync::Arc;

pub struct Real<'a> {
    pub host: &'a dyn ClientHost,
    /// `hideMissingRecipeErrors`.
    pub quiet: bool,
    pub book: Arc<Book>,
}

impl Real<'_> {
    fn ask<T: 'static>(&self, question: impl FnOnce(&dyn Engine) -> T + 'static) -> Option<T> {
        engine::ask(self.host, question)
    }

    fn plain(&self, id: &str) -> Option<ItemStack> {
        let id = Identifier::parse(id).ok()?;
        ItemStack::new(self.host.item_key(&id)?, 1)
    }
}

/// Changes a scene inside the game, and brings it back.
fn within<T: 'static>(
    game: &Real<'_>,
    world: &mut World,
    change: impl FnOnce(&dyn Engine, &mut World) -> T + 'static,
) -> Option<T> {
    let mut own = std::mem::take(world);
    let (back, answer) = game.ask(move |engine| {
        let answer = change(engine, &mut own);
        (own, answer)
    })?;
    *world = back;
    Some(answer)
}

impl Game for Real<'_> {
    fn is_item(&self, id: &str) -> bool {
        Identifier::parse(id).is_ok_and(|id| self.host.item_key(&id).is_some())
    }

    fn item(&self, id: &str, components: Option<&str>) -> Found {
        if id == "minecraft:air" {
            return Found::default();
        }
        let plain = || Found {
            stack: self.plain(id),
            wrong: None,
        };
        let Some(components) = components else {
            return plain();
        };
        let (id, components) = (id.to_owned(), components.to_owned());
        self.ask(move |engine| engine.item(&id, &components))
            .unwrap_or_else(plain)
    }

    fn icon(&self, icon: &Icon) -> Option<ItemStack> {
        let Some(components) = &icon.components else {
            return self.plain(&icon.item);
        };
        let mut saved = Compound::new();
        saved.insert("id".into(), Tag::String(icon.item.as_str().into()));
        saved.insert("components".into(), data(components));
        self.ask(move |engine| engine.stack(&Tag::Compound(saved)))
            .flatten()
            .or_else(|| self.plain(&icon.item))
    }

    fn item_name(&self, stack: &ItemStack) -> Text {
        self.host
            .hover_name_text(stack)
            .unwrap_or_else(|_| Text::literal(self.host.hover_name(stack)))
    }

    fn say(&self, text: &Text) -> String {
        self.host.text_string(text).unwrap_or_default()
    }

    fn key(&self, id: &str) -> Option<Text> {
        if let Ok(Some(key)) = self.host.mapping(id) {
            return Some(key.label);
        }
        // `key.<mod>.<name>` is how a mod names its own.
        self.host
            .all_keybinds()
            .into_iter()
            .find(|key| {
                key.id == id
                    || (!key.owner.is_empty() && format!("key.{}.{}", key.owner, key.id) == id)
            })
            .map(|key| self.key_name(&key.key, key.modifiers))
    }

    fn player(&self) -> String {
        self.ask(|engine| engine.player()).unwrap_or_default()
    }

    fn has_mod(&self, id: &str) -> bool {
        // NeoForge counts the game and itself as mods.
        matches!(id, "minecraft" | "neoforge")
            || self.host.loaded_mod_ids().iter().any(|own| own == id)
    }

    fn recipe(&self, id: &str) -> Option<Arc<Recipe>> {
        self.book.recipe(id)
    }

    fn recipes_for(&self, item: &str) -> Vec<Arc<Recipe>> {
        self.book.making(item)
    }

    fn hides_missing_recipes(&self) -> bool {
        self.quiet
    }

    fn block(&self, id: &str) -> Option<BlockState> {
        self.host.block_state_default(self.host.block_key(id)?)
    }

    fn with(
        &self,
        state: BlockState,
        property: &str,
        value: &str,
    ) -> Result<BlockState, NoProperty> {
        let all = self.host.block_states().definition(state.block());
        let found = all
            .into_iter()
            .flatten()
            .find(|known| known.name == property)
            .ok_or(NoProperty::Unknown)?;
        let wrong = || NoProperty::Value(java_property(&found.name, &found.values));
        let value = match &found.values[..] {
            // `IntegerProperty` reads a number: `07` is 7.
            [first, ..] if first.parse::<i32>().is_ok() => {
                value.parse::<i32>().map_err(|_| wrong())?.to_string()
            }
            _ => value.to_owned(),
        };
        if !found.values.contains(&value) {
            return Err(wrong());
        }
        let record = BlockStateRecord::new(state.block(), state.ordinal());
        self.host
            .block_states()
            .with(record, property, &value)
            .map(Into::into)
            .map_err(|_| wrong())
    }

    fn same_block(&self, a: BlockState, b: BlockState) -> bool {
        a.block() == b.block()
    }

    fn put(&self, world: &mut World, place: [i32; 3], state: Option<BlockState>) {
        // `setBlockAndUpdate`, and taking away changes nothing but what stands beside it.
        let flags = if state.is_some() { 3 } else { 0 };
        within(self, world, move |engine, world| {
            engine.set(world, place, state, flags)
        });
    }

    fn structure(
        &self,
        world: &mut World,
        place: [i32; 3],
        file: &[u8],
        text: bool,
    ) -> Result<(), Refused> {
        let file = file.to_vec();
        within(self, world, move |engine, world| {
            engine::build(engine, world, place, &file, text)
        })
        .unwrap_or_else(|| Err("Failed to place structure".to_owned()))
    }

    fn data(&self, text: &str) -> Result<Option<Compound>, String> {
        let text = text.to_owned();
        match self.ask(move |engine| engine.read(&text, false)) {
            Some(Ok(Tag::Compound(data))) => Ok(Some(data)),
            Some(Err(why)) => Err(why),
            _ => Ok(None),
        }
    }

    fn entity(&self, id: &str, data: Compound) -> Option<GuiEntity> {
        let id = Identifier::parse(id).ok()?.to_string();
        // `entity_type_exists` only knows them on the side that runs the world. Nobody can make a
        // player from its type.
        (id != "minecraft:player" && self.host.entity_type_dimensions(&id).is_some())
            .then(|| GuiEntity::with_data(id, data))
    }

    fn stand(
        &self,
        world: &mut World,
        entity: GuiEntity,
        place: [f32; 3],
        yaw: f32,
        pitch: f32,
    ) -> Option<Being> {
        let place = place.map(f64::from);
        let GuiEntity::Kind { kind, data } = &entity else {
            return None;
        };
        let room = room(self.host, kind, data).map(f64::from);
        let thing = Thing {
            kind: kind.clone(),
            data: data.clone(),
            place,
            yaw,
            pitch,
            around: Around::default(),
        };
        let ([x, y, z], [min, max]) = within(self, world, move |engine, world| {
            engine.ticked(world, &thing, room)
        })??;
        Some(Being {
            entity: SceneEntity::new(entity, [x, y, z]).turned(yaw, yaw, pitch),
            min,
            max,
            around: world.around([x, y, z], min, max),
        })
    }

    fn picture_size(&self, file: &[u8]) -> Option<Size> {
        picture_size(file)
    }
}

impl Real<'_> {
    /// `getTranslatedKeyMessage`.
    fn key_name(&self, key: &str, modifiers: u32) -> Text {
        let mut name = String::new();
        for (bit, before) in [(2, "Ctrl + "), (1, "Shift + "), (4, "Alt + ")] {
            if modifiers & bit != 0 {
                name += before;
            }
        }
        name += &self.host.translate(key).unwrap_or_else(|| {
            let last = key.rsplit('.').next().unwrap_or(key);
            last.to_uppercase()
        });
        Text::literal(name)
    }
}

/// How wide and how high an entity is.
fn room(host: &dyn ClientHost, kind: &str, data: &Compound) -> [f32; 2] {
    let number = |name: &str| match data.get(&name.into()) {
        Some(Tag::Byte(number)) => f64::from(*number),
        Some(Tag::Short(number)) => f64::from(*number),
        Some(Tag::Int(number)) => f64::from(*number),
        _ => 0.0,
    };
    let Some(size) = host.entity_type_dimensions(kind) else {
        return [0.0; 2];
    };
    let scale = match kind {
        "minecraft:slime" | "minecraft:magma_cube" => 1.0 + number("Size").clamp(0.0, 126.0) as f32,
        _ if number("Age") < 0.0 || number("IsBaby") != 0.0 => 0.5,
        _ => 1.0,
    };
    [size.width * scale, size.height * scale]
}

/// How Java writes a property of a block.
fn java_property(name: &str, values: &[String]) -> String {
    let sort = |values: &mut Vec<&str>| values.sort_unstable();
    let mut own: Vec<&str> = values.iter().map(String::as_str).collect();
    let (kind, class, shown) = if own.iter().all(|value| matches!(*value, "true" | "false")) {
        ("Boolean", "java.lang.Boolean", "true, false".to_owned())
    } else if own.iter().all(|value| value.parse::<i32>().is_ok()) {
        own.sort_by_key(|value| value.parse::<i32>().unwrap_or_default());
        ("Integer", "java.lang.Integer", own.join(", "))
    } else {
        sort(&mut own);
        let known = properties::TABLE.lines().find_map(|line| {
            let mut parts = line.splitn(4, ' ');
            let (known, values) = (parts.next()?, parts.next()?);
            let mut values: Vec<&str> = values.split(',').collect();
            sort(&mut values);
            (known == name && values == own)
                .then(|| Some((parts.next()?, parts.next()?)))
                .flatten()
        });
        let (class, shown) = known.unwrap_or(("java.lang.Enum", ""));
        let shown = match shown {
            "" => values.join(", "),
            shown => shown.to_owned(),
        };
        ("Enum", class, shown)
    };
    format!("{kind}Property{{name={name}, clazz=class {class}, values=[{shown}]}}")
}

/// Settings as the game's own data.
fn data(value: &Yaml) -> Tag {
    match value {
        Yaml::Bool(yes) => Tag::Byte(i8::from(*yes)),
        Yaml::Int(number) => Tag::Int(*number),
        Yaml::Long(number) => Tag::Long(*number),
        Yaml::Float(number) => Tag::Double(number.to_bits()),
        Yaml::Text(text) => Tag::String((&**text).into()),
        Yaml::List(list) => Tag::List(list.iter().map(data).collect()),
        Yaml::Map(pairs) => {
            let mut map = Compound::new();
            for (key, value) in pairs.iter() {
                if let Yaml::Text(key) = key {
                    map.insert((&**key).into(), data(value));
                }
            }
            Tag::Compound(map)
        }
        _ => Tag::Compound(Compound::new()),
    }
}

/// How big a picture is. The game only reads PNG files.
fn picture_size(file: &[u8]) -> Option<Size> {
    let head = file.strip_prefix(b"\x89PNG\r\n\x1a\n")?;
    if head.get(4..8)? != b"IHDR" {
        return None;
    }
    let number = |at: usize| {
        let bytes: [u8; 4] = head.get(at..at + 4)?.try_into().ok()?;
        i32::try_from(u32::from_be_bytes(bytes)).ok()
    };
    Some(Size {
        w: number(8)?,
        h: number(12)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn properties_as_java_writes_them() {
        let own = |values: &str| -> Vec<String> { values.split(' ').map(str::to_owned).collect() };
        assert_eq!(
            java_property("facing", &own("north east south west up down")),
            "EnumProperty{name=facing, clazz=class net.minecraft.core.Direction, \
             values=[north, east, south, west, up, down]}"
        );
        assert_eq!(
            java_property("lit", &own("true false")),
            "BooleanProperty{name=lit, clazz=class java.lang.Boolean, values=[true, false]}"
        );
        assert_eq!(
            java_property("stage", &own("1 0")),
            "IntegerProperty{name=stage, clazz=class java.lang.Integer, values=[0, 1]}"
        );
        assert_eq!(
            java_property("type", &own("single left right")),
            "EnumProperty{name=type, clazz=class \
             net.minecraft.world.level.block.state.properties.ChestType, \
             values=[SINGLE, LEFT, RIGHT]}"
        );
    }

    #[test]
    fn sizes_of_pictures() {
        let mut file = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
        assert_eq!(picture_size(&file), None);
        file.extend([0, 0, 1, 0, 0, 0, 0, 7]);
        assert_eq!(picture_size(&file), Some(Size { w: 256, h: 7 }));
        assert_eq!(picture_size(b"GIF89a"), None);
    }
}
