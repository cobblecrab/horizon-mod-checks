//! What JEI does for us: the button beside a recipe, and the recipe that others see (`JeiRecipeSharingPlugin`,
//! `RecipeShareButtonController`, `ClientRecipeShareManager`).
use crate::message::Id;
use crate::packet::{self, Kind, Share, Shown};
use crate::{CHANNEL, ID, chat, settings};
use jei::api::{
    Advanced, AnyRecipe, ButtonController, ButtonState, Context, Focus, FocusGroup, Fuel, IngredientType, Picture, Plugin, RecipeLayout, Role, Texture,
    TooltipBuilder, register_plugin, running,
};
use mod_api::serde_json::{Value, json};
use mod_api::{ClientHost, ClientModifiers, DrawContext, Identifier, PayloadBytes, PayloadId, Tag, Text, encode_payload};
use std::sync::Arc;

fn warn(what: std::fmt::Arguments<'_>) {
    eprintln!("[{ID}] {what}");
}
fn own(path: &str) -> Identifier {
    Identifier::from_parts(ID, path).expect("a right name")
}

struct Ours;

impl Plugin for Ours {
    fn uid(&self) -> Identifier {
        own("jei_plugin")
    }
    fn register_advanced(&self, _: &Context, advanced: &mut Advanced) {
        advanced.add_recipe_button(|cx, layout| {
            let recipe = written(cx, layout)?;
            let icon: Picture = Arc::new(Texture::new(own("textures/gui/icons/share.png"), 0, 0, 9, 9).texture_size(9, 9));
            Some(Box::new(Button { recipe, icon }) as Box<dyn ButtonController>)
        });
    }
}

/// Once, while the mod registers.
pub fn register() {
    register_plugin(Ours);
}

/// `encodeRecipeTag`. None for a recipe that can't be written down: it gets no button.
fn written(cx: &Context, layout: &RecipeLayout) -> Option<Tag> {
    if let Some(fuel) = layout.recipe().downcast_ref::<Fuel>() {
        let inputs = fuel.inputs.iter().map(|input| {
            let input = cx.jei.ingredients().checked(cx.host, input.clone())?;
            cx.jei.ingredients().helper(&input.ty())?.to_json(cx.host, &input)
        });
        let inputs = inputs.collect::<Option<Vec<_>>>()?;
        return Some(packet::wrapped(Kind::Fuel, packet::to_tag(&json!({"inputs": inputs, "burn_time": fuel.burn_time}))));
    }
    let recipe = cx.jei.recipes().to_json(cx, &layout.category().uid(), layout.recipe())?;
    Some(packet::wrapped(Kind::Normal, packet::to_tag(&recipe)))
}

struct Button {
    recipe: Tag,
    icon: Picture,
}

impl ButtonController for Button {
    fn press(&mut self, cx: &Context, layout: &RecipeLayout, simulate: bool, _: ClientModifiers) -> bool {
        if !simulate {
            let page = layout.category().uid().to_string();
            send(cx.host, &Share { page, recipe: self.recipe.clone(), shown: shown(cx, layout), sharer: sharer(cx.host) });
        }
        true
    }
    fn tooltip(&self, _: &Context, _: &RecipeLayout, tooltip: &mut TooltipBuilder) {
        tooltip.add(Text::translate("tooltip.justenoughrecipesharing.share", Vec::new()));
    }
    fn update(&mut self, _: &Context, _: &RecipeLayout, state: &mut ButtonState) {
        state.icon = Some(self.icon.clone());
    }
}

/// `captureDisplayedFocuses`: what each slot shows at this moment.
fn shown(cx: &Context, layout: &RecipeLayout) -> Vec<Shown> {
    let slots = layout.slots().iter().filter_map(|slot| Some((slot.role(), slot.displayed(cx)?)));
    let written = slots.filter_map(|(role, ingredient)| {
        let role = role.name();
        let Some(json) = cx.jei.ingredients().to_json(cx.host, &ingredient) else {
            warn(format_args!("Skipping unencodable JEI focus ingredient (role: {role}): {}", cx.jei.ingredients().info(cx.host, &ingredient)));
            return None;
        };
        Some(Shown { role: role.to_owned(), ingredient: packet::to_tag(&Value::Object(json)) })
    });
    written.collect()
}

/// `getSharerName`.
fn sharer(host: &dyn ClientHost) -> String {
    let name = host.local_player().and_then(|_| chat::name());
    name.map(|name| packet::cut(&name)).or_else(|| host.translate("misc.justenoughrecipesharing.unknown")).unwrap_or_default()
}

fn send(host: &dyn ClientHost, share: &Share) {
    let sent = encode_payload(share, mod_api::PAYLOAD_DECODE_BUDGET)
        .map_err(|error| format!("{error:?}"))
        .and_then(|body| host.queue_payload_to_server(&PayloadId(CHANNEL.into()), PayloadBytes(body)).map_err(|error| format!("{error:?}")));
    if let Err(error) = sent {
        warn(format_args!("a recipe can't be shared: {error}"));
    }
}

/// A recipe with all it takes to open it.
#[derive(Clone)]
pub struct Whole {
    page: Identifier,
    recipe: AnyRecipe,
    focuses: FocusGroup,
}

/// `SharedRecipeDrawable`.
pub struct Shared {
    whole: Whole,
    layout: RecipeLayout,
}

impl Shared {
    pub fn whole(&self) -> Whole {
        self.whole.clone()
    }
    pub fn height(&self) -> i32 {
        self.layout.area().h
    }
    /// Draws it here, and says where a click counts: its left, top, width and height, with the box around it. `mouse` is in the same
    /// pixels as the recipe, and `cursor` in those of the screen, where the name of an item shows.
    pub fn draw(&mut self, host: &dyn ClientHost, draw: &mut dyn DrawContext, [x, y]: [i32; 2], mouse: [f64; 2], cursor: [f64; 2]) -> Option<[i32; 4]> {
        self.layout.set_position(x, y);
        let area = self.layout.area_with_border();
        if let Some(jei) = running() {
            let cx = Context { host, jei: &jei };
            self.layout.draw(&cx, draw, mouse);
            self.layout.tooltip(&cx, mouse).show(&cx, cursor.map(|at| at as i32));
        }
        Some([area.x, area.y, area.w, area.h])
    }
}

/// `openSharedRecipe`: the page of JEI with this recipe, and what was looked at.
pub fn open(whole: Whole) {
    if let Some(jei) = running() {
        jei.show_recipes(whole.page, vec![whole.recipe], whole.focuses);
    }
}

/// `ClientRecipeShareManager.receive`: somebody shared a recipe.
pub fn receive(host: &dyn ClientHost, share: Share) {
    if !settings::show() {
        return;
    }
    let Some(jei) = running() else { return warn(format_args!("a recipe came in while JEI wasn't ready")) };
    let cx = Context { host, jei: &jei };
    let Some((id, shared)) = read(&cx, &share) else { return };
    chat::add(share.sharer, id, shared);
}

fn read(cx: &Context, share: &Share) -> Option<(Id, Shared)> {
    let page = Identifier::parse(&share.page).ok()?;
    let category = cx.jei.recipes().category(&page)?.clone();
    let recipe = match packet::unwrapped(&share.recipe) {
        (Kind::Fuel, data) => fuel(cx, data).or_else(|| {
            warn(format_args!("Failed to decode FuelPayload from recipeTag: {:?}", share.recipe));
            None
        })?,
        (Kind::Normal, data) => data.and_then(|data| cx.jei.recipes().from_json(cx, &page, &packet::to_json(data))).or_else(|| {
            warn(format_args!("Failed to decode shared JEI recipe {page}"));
            None
        })?,
    };
    let focuses = share.shown.iter().map(|shown| {
        let ingredient = cx.jei.ingredients().from_json(cx.host, &packet::to_json(&shown.ingredient));
        ingredient.zip(Role::named(&shown.role)).map(|(ingredient, role)| Focus::new(role, ingredient)).or_else(|| {
            warn(format_args!("Failed to decode JEI focus ingredient: {:?}", shown.ingredient));
            None
        })
    });
    let focuses = FocusGroup(focuses.collect::<Option<_>>()?);
    if !category.is_handled(cx, &recipe) {
        return None;
    }
    let layout = cx.jei.recipes().layout(cx, &page, &recipe, &focuses)?;
    Some((new_id(), Shared { whole: Whole { page, recipe, focuses }, layout }))
}

/// `decodeFuelPayload`.
fn fuel(cx: &Context, data: Option<&Tag>) -> Option<AnyRecipe> {
    let helper = cx.jei.ingredients().helper(&IngredientType::item())?;
    let (Some(Tag::List(inputs)), Some(Tag::Int(burn_time))) = (data?.get("inputs"), data?.get("burn_time")) else { return None };
    let input = |tag: &Tag| cx.jei.ingredients().checked(cx.host, helper.from_json(cx.host, &packet::to_json(tag))?)?.item().cloned();
    Some(Arc::new(Fuel { inputs: inputs.iter().map(input).collect::<Option<_>>()?, burn_time: *burn_time }))
}

/// `UUID.randomUUID`.
fn new_id() -> Id {
    use std::hash::{BuildHasher, RandomState};
    let half = |salt: u8| u128::from(RandomState::new().hash_one((salt, std::time::Instant::now())));
    let random = half(0) << 64 | half(1);
    random & !(0xF << 76 | 0x3 << 62) | 0x4 << 76 | 0x2 << 62
}
