//! The pages in Just Enough Items: the original's `common.compat.jei`, without what is there for Applied Energistics 2.
use crate::filling::Fills;
use crate::saw::{ADDITIVES, INPUT, Recipe, SLOTS, Saw, saw};
use crate::saw_window::{ALL, POWERED, SAW};
use crate::settings::{self, Set};
use crate::{ID, applicator, applicator_screen, camo, carried, crafting, powered_screen, roller, saw_screen, tables};

use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use jei::api::*;
use mod_api::serde_json::Value;
use mod_api::{DrawContext, Host, Identifier, Ingredient, ItemKey, ItemStack, Text};

const SIZE: [i32; 2] = [118, 41];
/// The sign that something is lost when this is cut up.
const WARNING: [i32; 3] = [38, 3, 12];
const MATERIAL: &str = "input";
/// How many different camos the examples are.
const EXAMPLES: usize = 100;

fn id(path: &str) -> Identifier {
    Identifier::parse(&format!("{ID}:{path}")).expect("a name")
}

fn item(host: &dyn Host, name: &str) -> Option<ItemKey> {
    host.item_key(&Identifier::parse(name).ok()?)
}

fn words(name: &str) -> Text {
    Text::translate(format!("msg.framedblocks.{name}"), vec![])
}

fn many(stack: &ItemStack, count: i32) -> Option<ItemStack> {
    let mut stack = stack.clone();
    stack.set_count(u32::try_from(count).ok()?).ok()?;
    Some(stack)
}

/// A recipe of the saws, and the list it is in.
struct Cut {
    saw: Arc<Saw>,
    at: usize,
}

impl Cut {
    fn recipe(&self) -> &Recipe {
        &self.saw.recipes[self.at]
    }
}

fn cuts() -> RecipeType<Cut> {
    RecipeType::new(id("framing_saw"))
}

/// `FramingSawRecipeCategory`
struct Page {
    icon: Option<Picture>,
}

/// Everything the additives can be together: the last one changes first.
fn together(options: &[Vec<ItemStack>]) -> Vec<Vec<ItemStack>> {
    options.iter().fold(vec![Vec::new()], |all, more| {
        all.iter().flat_map(|had| more.iter().map(move |one| had.iter().chain([one]).cloned().collect())).collect()
    })
}

impl Page {
    fn warns(cx: &Context, recipe: &Cut, slots: &[RecipeSlot]) -> bool {
        let input = slots.iter().find(|slot| slot.name() == Some(MATERIAL)).and_then(|slot| slot.displayed_item(cx));
        input.is_some_and(|input| recipe.saw.has_additives(input.item()))
    }
}

impl RecipeCategory for Page {
    type Recipe = Cut;

    fn recipe_type(&self) -> RecipeType<Cut> {
        cuts()
    }

    fn title(&self) -> Text {
        Text::translate("title.framedblocks.framing_saw", vec![])
    }

    fn width(&self) -> i32 {
        SIZE[0]
    }

    fn height(&self) -> i32 {
        SIZE[1]
    }

    fn icon(&self) -> Option<Picture> {
        self.icon.clone()
    }

    fn set_recipe(&self, cx: &Context, builder: &mut LayoutBuilder, cut: &Cut, focuses: &FocusGroup) {
        let recipe = cut.recipe();
        let looked_up = || {
            let cuts = |stack: &&ItemStack| cut.saw.value(stack.item()) > 0;
            focuses.items(Role::Input).find(cuts).map(ItemStack::item).or_else(|| item(cx.host, "framedblocks:framed_cube"))
        };
        let inputs = if focuses.is_empty() { cut.saw.cuts(cx.host) } else { looked_up().into_iter().collect() };
        let options: Vec<_> = (0..recipe.additives.len()).map(|slot| saw_screen::options(cx.host, recipe, slot)).collect();
        let options = together(&options);
        let mut shown: [Vec<ItemStack>; ADDITIVES + 2] = Default::default();
        for input in inputs {
            let input = ItemStack::of(input);
            let turn = cut.saw.turn(recipe, &input);
            let (Some(input), Some(output)) = (many(&input, turn.input()), recipe.result(turn.output(recipe))) else { continue };
            for additives in &options {
                shown[0].push(input.clone());
                shown[ADDITIVES + 1].push(output.clone());
                for (slot, stack) in additives.iter().enumerate() {
                    shown[slot + 1].extend(many(stack, turn.additive(&recipe.additives[slot])));
                }
            }
        }
        let [input, additives @ .., output] = shown;
        let mut slots = vec![builder.input(19, 1).name(MATERIAL).add_all(input).id()];
        for (slot, additive) in additives.into_iter().take(recipe.additives.len()).enumerate() {
            slots.push(builder.input(1 + slot as i32 * 18, 24).add_all(additive).id());
        }
        slots.push(builder.output(97, 13).add_all(output).id());
        if focuses.is_empty() {
            builder.link(&slots);
        }
    }

    fn draw(&self, cx: &Context, draw: &mut dyn DrawContext, cut: &Cut, slots: &[RecipeSlot], _: [f64; 2]) {
        let whole = [0, 0, SIZE[0], SIZE[1]];
        let mut draws = vec![saw_screen::picture("framedblocks:textures/gui/framing_saw_jei.png", whole, whole, 256)];
        if Self::warns(cx, cut, slots) {
            let [x, y, size] = WARNING;
            draws.push(saw_screen::picture("framedblocks:textures/gui/experimental_warning.png", [x, y, size, size], [8, 8, 16, 16], 32));
        }
        let _ = draw.gui_paint(&draws);
    }

    fn tooltip(&self, cx: &Context, tooltip: &mut TooltipBuilder, cut: &Cut, slots: &[RecipeSlot], [x, y]: [f64; 2]) {
        let on = |at: f64, from: i32| (f64::from(from)..=f64::from(from + WARNING[2])).contains(&at);
        if on(x, WARNING[0]) && on(y, WARNING[1]) && Self::warns(cx, cut, slots) {
            tooltip.add(Text::translate("tooltip.framedblocks.framing_saw.loose_additive", vec![]));
        }
    }
}

/// `FramingSawTransferHandler`: puts the ingredients in the window of a saw and chooses the recipe there.
struct Fill {
    powered: bool,
    basic: Box<dyn TransferHandler>,
}

/// Only the recipe of the powered saw changes.
struct OnlyChosen;

impl TransferError for OnlyChosen {
    fn kind(&self) -> TransferErrorType {
        TransferErrorType::Cosmetic
    }

    fn tooltip(&self, _: &Context, tooltip: &mut TooltipBuilder) {
        tooltip.add(words("framing_saw.transfer.only_select_recipe"));
    }
}

impl Fill {
    fn new(powered: bool) -> Self {
        let menu = MenuKind::of(if powered { POWERED } else { SAW });
        let (recipe, inventory) = (INPUT as u32..INPUT as u32 + ADDITIVES as u32 + 1, SLOTS as u32..ALL as u32);
        let basic = InfoHandler(BasicTransfer { menu, recipe_type: cuts().uid().clone(), recipe, inventory });
        Self { powered, basic: if powered { Box::new(basic) } else { Box::new(Fills(basic)) } }
    }

    /// One recipe for every value of what the player has.
    fn alternatives<'a>(cx: &Context, transfer: &Transfer<'a>, cut: &Cut) -> Vec<Vec<SlotView<'a>>> {
        let (saw, recipe) = (&cut.saw, cut.recipe());
        let slots = &transfer.menu.slots;
        let mut found: Vec<(i32, Vec<&ItemStack>)> = Vec::new();
        for stack in slots.iter().take(ADDITIVES + 1).chain(slots.iter().skip(SLOTS)).filter_map(|slot| slot.stack.as_ref()) {
            let value = saw.value(stack.item());
            if value <= 0 || saw.has_additives(stack.item()) || carried::camos(cx.host, stack).iter().any(Option::is_some) {
                continue;
            }
            match found.iter_mut().find(|(known, _)| *known == value) {
                Some((_, stacks)) => stacks.push(stack),
                None => found.push((value, vec![stack])),
            }
        }
        let alternative = |stacks: Vec<&ItemStack>| {
            let turn = saw.turn(recipe, stacks[0]);
            if turn.output(recipe) > recipe.most {
                return None;
            }
            let fits = |stack: &&ItemStack| cx.host.max_stack_size(stack.item()).is_none_or(|most| i64::from(turn.input()) <= i64::from(most));
            let inputs: Vec<_> = stacks.into_iter().filter(fits).filter_map(|stack| many(stack, turn.input())).collect();
            if inputs.is_empty() {
                return None;
            }
            let mut additives = recipe.additives.iter();
            let views = transfer.slots.iter().map(|view| {
                if view.slot().name() == Some(MATERIAL) {
                    return view.with_items(inputs.clone());
                }
                let Some(additive) = additives.next().filter(|_| view.slot().role() == Role::Input) else { return view.clone() };
                let all = view.all(cx);
                let stacks: Vec<_> = all.iter().filter_map(TypedIngredient::item).filter_map(|stack| many(stack, turn.additive(additive))).collect();
                if stacks.is_empty() { view.clone() } else { view.with_items(stacks) }
            });
            Some(views.collect())
        };
        found.into_iter().filter_map(|(_, stacks)| alternative(stacks)).collect()
    }

    fn inputs(&self, cx: &Context, transfer: &Transfer, cut: &Cut, act: bool) -> TransferResult {
        if self.powered && !settings::on(Set::PoweredJeiItems) {
            return Ok(());
        }
        let others = settings::on(if self.powered { Set::PoweredJeiOthers } else { Set::SawJeiOthers });
        let alternatives = if others { Self::alternatives(cx, transfer, cut) } else { Vec::new() };
        transfer_alternatives(cx, &*self.basic, transfer, alternatives, act)
            .map_err(|error| if self.powered && error.missing_count().is_some() { Box::new(OnlyChosen) } else { error })
    }
}

impl TransferHandler for Fill {
    fn menu(&self) -> MenuKind {
        self.basic.menu()
    }

    fn transfer(&self, cx: &Context, transfer: &Transfer, act: bool) -> TransferResult {
        let cut: Option<&Cut> = transfer.recipe();
        let Some((cut, at)) = cut.and_then(|cut| Some((cut, saw(cx.host, true).named(&cut.recipe().id)?))) else {
            return Err(user_error(words("framing_saw.transfer.invalid_recipe")));
        };
        let result = self.inputs(cx, transfer, cut, act);
        if act && result.as_ref().err().is_none_or(|error| error.kind().allows_transfer()) {
            if self.powered { powered_screen::ask(cx.host, Some(at)) } else { saw_screen::ask(at) }
        }
        result
    }
}

/// `FramingSawGuiContainerHandler`
struct SawWindow;

impl ContainerHandler for SawWindow {
    fn clickable_ingredient(&self, _: &Context, screen: &Screen, [x, y]: [f64; 2]) -> Option<Clickable> {
        let (stack, [left, top, w, h]) = saw_screen::pointed([x - f64::from(screen.area.x), y - f64::from(screen.area.y)])?;
        Some(Clickable { ingredient: stack.into(), area: Rect::new(screen.area.x + left, screen.area.y + top, w, h) })
    }
}

/// `PoweredFramingSawGuiContainerHandler` and `PoweredFramingSawGhostIngredientHandler`
struct PoweredWindow;

impl ContainerHandler for PoweredWindow {
    fn click_areas(&self, _: &Context, _: &Screen, [x, y]: [f64; 2]) -> Vec<ClickArea> {
        let [left, top, w, h] = powered_screen::ARROW;
        let area = Rect::new(left, top, w, h);
        let click = |cx: &Context| {
            if let Some(powered) = item(cx.host, POWERED) {
                cx.jei.show(Focus::new(Role::CraftingStation, powered));
            }
        };
        let arrow = ClickArea { area, tooltip_enabled: true, tooltip: Vec::new(), click: Arc::new(click) };
        area.contains(x, y).then_some(arrow).into_iter().collect()
    }

    fn clickable_ingredient(&self, cx: &Context, screen: &Screen, [x, y]: [f64; 2]) -> Option<Clickable> {
        let [left, top, ..] = powered_screen::TARGET;
        let (left, top) = (screen.area.x + left, screen.area.y + top);
        let saw = saw(cx.host, true);
        let recipe = saw.recipes.get(powered_screen::chosen()?).filter(|_| Rect::new(left, top, 16, 16).contains(x, y))?;
        // As large as the original's `getTargetStackArea` says.
        Some(Clickable { ingredient: recipe.result.clone().into(), area: Rect::new(left, top, left + 16, top + 16) })
    }
}

impl GhostHandler for PoweredWindow {
    fn targets(&self, cx: &Context, screen: &Screen, ingredient: &TypedIngredient, _: bool) -> Vec<GhostTarget> {
        if !is_cut(cx, ingredient) {
            return Vec::new();
        }
        let [left, top, ..] = powered_screen::TARGET;
        let area = Rect::new(screen.area.x + left - 1, screen.area.y + top - 1, 18, 18);
        vec![GhostTarget { area, accept: Arc::new(|cx, ingredient| powered_screen::choose(cx.host, ingredient.item())) }]
    }

    fn quick_move(&self, cx: &Context, _: &Screen, ingredient: &TypedIngredient) -> bool {
        let is = is_cut(cx, ingredient);
        if is {
            powered_screen::choose(cx.host, ingredient.item());
        }
        is
    }
}

fn is_cut(cx: &Context, ingredient: &TypedIngredient) -> bool {
    ingredient.item().is_some_and(|stack| saw(cx.host, true).value(stack.item()) > 0)
}

/// `CamoApplicatorGuiContainerHandler`
struct ApplicatorWindow;

impl ContainerHandler for ApplicatorWindow {
    fn extra_areas(&self, _: &Context, screen: &Screen) -> Vec<Rect> {
        let [x, y, w, h] = applicator_screen::side();
        vec![Rect::new(screen.area.x + x, screen.area.y + y, w, h)]
    }
}

/// `CamoCraftingHelper`: what the pages about putting on camos are made of.
struct Camos {
    /// The tool, as the recipe names it.
    tool: Option<Ingredient>,
    tools: Vec<ItemStack>,
    examples: Mutex<Vec<ItemStack>>,
    frames: Vec<ItemStack>,
    doubles: Vec<ItemStack>,
}

/// The names of the original's `DummyIngredientType`.
const NONE: &str = "empty";
const SOME_CAMOS: &str = "camo_examples";
const FRAMES: &str = "empty_frames";
const DOUBLES: &str = "empty_double_frames";
/// How the original writes this kind of recipe.
const KIND: &str = "framedblocks:jei_camo";

/// What a place holds: one item, or something with a name.
#[derive(Clone, Copy)]
enum Holds {
    Item(ItemKey),
    All(&'static str),
}

/// The framed block of an item.
fn frame_of(host: &dyn Host, stack: &ItemStack) -> Option<&'static tables::Block> {
    let name = stack.item().id(host);
    tables::tables().blocks.iter().find(|block| block.item == name && !block.kind.is_empty())
}

fn is_empty(host: &dyn Host, stack: &ItemStack) -> bool {
    carried::camos(host, stack).iter().all(Option::is_none)
}

/// `dropCamo`: the items of the camos in an item. None of them when one is of a kind that has no item, such as a fluid.
fn dropped(host: &dyn Host, stack: &ItemStack) -> Vec<Option<ItemStack>> {
    let camos = carried::camos(host, stack);
    if camos.iter().all(Option::is_none) || camos.iter().flatten().any(|camo| &*camo.kind != camo::BLOCK) {
        return Vec::new();
    }
    camos.iter().map(|camo| host.block_item(camo.as_ref()?.state.block()).map(ItemStack::of)).collect()
}

impl Camos {
    fn scan(cx: &Context) -> Self {
        let recipes = cx.host.recipes_of_type(crafting::APPLY);
        let written = recipes.first().and_then(|recipe| recipe.json.get("copy_tool").map(Value::to_string));
        let tool = cx.host.recipe_ingredient(written.as_deref().unwrap_or("\"minecraft:brush\"")).ok().flatten();
        let tools = tool.iter().flat_map(|tool| &tool.order).filter_map(|name| item(cx.host, name)).map(ItemStack::of).collect();
        let (mut examples, mut frames, mut doubles) = (Vec::new(), Vec::new(), Vec::new());
        for stack in cx.jei.ingredients().all(&IngredientType::item()).iter().filter_map(TypedIngredient::item) {
            if examples.len() < EXAMPLES && crafting::camo_of(cx.host, stack).is_some() {
                examples.push(stack.clone());
            }
            if let Some(block) = frame_of(cx.host, stack).filter(|_| is_empty(cx.host, stack)) {
                frames.push(stack.clone());
                if block.two_camos_in_recipe() {
                    doubles.push(stack.clone());
                }
            }
        }
        Self { tool, tools, examples: Mutex::new(examples), frames, doubles }
    }

    fn is_tool(&self, host: &dyn Host, stack: &ItemStack) -> bool {
        self.tool.as_ref().is_some_and(|tool| tool.test(host, stack))
    }

    /// Other examples each time.
    fn examples(&self, count: usize) -> Vec<ItemStack> {
        let mut examples = self.examples.lock().unwrap_or_else(|e| e.into_inner());
        shuffle(&mut examples, SystemTime::now().duration_since(UNIX_EPOCH).map_or(1, |since| since.as_nanos() as u64));
        examples.iter().take(count).cloned().collect()
    }

    /// What is in the four places: frame, tool and two camos, where `None` is nothing for a moment.
    fn shown(&self, recipe: &GameRecipe) -> [Vec<Option<ItemStack>>; 4] {
        let Some(GameDisplay::Shaped { ingredients, .. }) = &recipe.display else { return Default::default() };
        let one = |at: usize| if let Some(SlotDisplay::Item(item)) = ingredients.get(at) { Some(ItemStack::of(*item)) } else { None };
        let some = |stacks: Vec<ItemStack>| stacks.into_iter().map(Some).collect::<Vec<_>>();
        // Without a second camo it is a page for frames that take one.
        let single = recipe.id.path().ends_with(&format!("/{NONE}"));
        let frames = match one(0) {
            Some(frame) => vec![Some(frame)],
            None => some(if single { &self.frames } else { &self.doubles }.clone()),
        };
        // 97 is prime, so that more pairs come by. The other is shorter, so that nothing comes by more often.
        let first = one(2).map_or_else(|| some(self.examples(97)), |camo| vec![Some(camo)]);
        let second = match one(3) {
            Some(camo) => vec![Some(camo)],
            None if single => Vec::new(),
            None => std::iter::once(None).chain(self.examples(10).into_iter().map(Some)).collect(),
        };
        [frames, some(self.tools.clone()), first, second]
    }

    /// `createRecipe`
    fn recipe(&self, host: &dyn Host, frame: Holds, camos: [Holds; 2], result: Option<&ItemStack>) -> GameRecipe {
        let name = |holds: Holds| match holds {
            Holds::Item(item) => item.id(host).replacen(':', ".", 1),
            Holds::All(name) => name.to_owned(),
        };
        let shown = |holds: Holds| if let Holds::Item(item) = holds { SlotDisplay::Item(item) } else { SlotDisplay::Empty };
        let path = format!("camo_application/jei_generated/{}/{}/{}", name(frame), name(camos[0]), name(camos[1]));
        let tools = SlotDisplay::Composite(self.tools.iter().map(|tool| SlotDisplay::Item(tool.item())).collect());
        let result = result.map_or(SlotDisplay::Empty, |result| SlotDisplay::Stack(result.clone()));
        let mut recipe = GameRecipe::shaped(id(&path), 2, vec![shown(frame), tools, shown(camos[0]), shown(camos[1])], result);
        recipe.serializer = KIND.into();
        recipe
    }

    /// `createRecipeForFrame`
    fn for_frame(&self, host: &dyn Host, stack: &ItemStack) -> GameRecipe {
        let two = frame_of(host, stack).is_some_and(tables::Block::two_camos_in_recipe);
        self.recipe(host, Holds::Item(stack.item()), [Holds::All(SOME_CAMOS), Holds::All(if two { SOME_CAMOS } else { NONE })], None)
    }
}

/// `Collections.shuffle`
fn shuffle<T>(all: &mut [T], seed: u64) {
    let mut state = seed | 1;
    for left in (2..=all.len()).rev() {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        all.swap(left - 1, (state % left as u64) as usize);
    }
}

/// `calculateOutput`: the frame with the camos that these make.
fn made(host: &dyn Host, frame: Option<&ItemStack>, camos: [Option<&ItemStack>; 2]) -> Option<ItemStack> {
    let frame = frame?;
    let two = frame_of(host, frame)?.two_camos_in_recipe();
    let [one, other] = camos.map(|stack| stack.map(|stack| crafting::camo_of(host, stack)));
    let mut camos = match one {
        Some(camo) => vec![Some(camo?)],
        None if two => vec![None],
        None => Vec::new(),
    };
    if let Some(camo) = other {
        camos.push(Some(camo?));
    }
    crafting::filled(host, frame, &camos)
}

/// `CamoCraftingRecipeExtension`
struct Shows(Arc<Camos>);

impl CraftingExtension for Shows {
    fn ingredients(&self, _: &Context, recipe: &GameRecipe) -> Vec<SlotDisplay> {
        let all = |stacks: Vec<Option<ItemStack>>| SlotDisplay::Composite(stacks.into_iter().flatten().map(SlotDisplay::Stack).collect());
        self.0.shown(recipe).map(all).into()
    }

    fn size(&self, _: &GameRecipe) -> [usize; 2] {
        [2, 2]
    }

    fn set_recipe(&self, cx: &Context, builder: &mut LayoutBuilder, recipe: &GameRecipe, _: &FocusGroup) {
        let shown = self.0.shown(recipe);
        // A recipe needs something that it makes, or it can't be kept as a bookmark.
        let result = match &recipe.display {
            Some(GameDisplay::Shaped { result: SlotDisplay::Stack(result), .. }) => Some(result.clone()),
            _ => {
                let [frame, _, one, two] = shown.each_ref().map(|stacks| stacks.first().and_then(Option::as_ref));
                made(cx.host, frame, [one, two])
            }
        };
        let empty: [Vec<ItemStack>; 4] = Default::default();
        let places = crafting_grid::listed_inputs(builder, &empty, 2, 2);
        for (at, (stacks, name)) in shown.into_iter().zip(["frames", "copyTool", "camoOne", "camoTwo"]).enumerate() {
            let slot = builder.at(places[crafting_grid::index(at, 2, 2)]).name(name).add_or_empty(stacks);
            if at >= 2 {
                slot.tooltip(|cx, slot, tooltip| {
                    if slot.all(cx).len() > 1 {
                        tooltip.clear();
                        tooltip.add(colored_italic(words("camo_application.camo.most_supported"), "gray"));
                    }
                });
            }
        }
        crafting_grid::output(builder, result.map_or(SlotDisplay::Empty, SlotDisplay::Stack));
    }

    /// There are far too many pairs to know what they make beforehand.
    fn on_displayed_update(&self, cx: &Context, recipe: &GameRecipe, slots: &mut [RecipeSlot], _: &FocusGroup) {
        if !matches!(&recipe.display, Some(GameDisplay::Shaped { result: SlotDisplay::Empty, .. })) {
            return;
        }
        let [frame, one, two] = [0, 3, 4].map(|at| slots.get(at).and_then(|slot| slot.displayed_item(cx)));
        let made = made(cx.host, frame.as_ref(), [one.as_ref(), two.as_ref()]);
        if let Some(slot) = slots.iter_mut().find(|slot| slot.role() == Role::Output) {
            slot.show_instead(cx, |slot| {
                slot.add_or_empty([made]);
            });
        }
    }
}

/// Turning a shape with a wrench. The original's recipe is a shapeless one and shows itself; ours is of a kind that only we know.
struct Turns;

/// What comes out of such a recipe, and how many.
fn turned(cx: &Context, recipe: &GameRecipe) -> Option<ItemStack> {
    let result = recipe.recipe()?.json.get("result")?;
    let name = result.as_str().or_else(|| result.get("id")?.as_str())?;
    many(&ItemStack::of(item(cx.host, name)?), result.get("count").and_then(Value::as_i64).unwrap_or(1) as i32)
}

impl CraftingExtension for Turns {
    fn is_handled(&self, cx: &Context, recipe: &GameRecipe) -> bool {
        turned(cx, recipe).is_some()
    }

    fn ingredients(&self, cx: &Context, recipe: &GameRecipe) -> Vec<SlotDisplay> {
        let one = |written: &Value| {
            let written = written.as_str()?;
            written.strip_prefix('#').map_or_else(|| item(cx.host, written).map(SlotDisplay::Item), |tag| Identifier::parse(tag).ok().map(SlotDisplay::Tag))
        };
        let shown = |name| match recipe.recipe().and_then(|recipe| recipe.json.get(name)) {
            Some(Value::Array(all)) => SlotDisplay::Composite(all.iter().filter_map(one).collect()),
            written => written.and_then(one).unwrap_or_default(),
        };
        ["tool", "block"].map(shown).into()
    }

    fn set_recipe(&self, cx: &Context, builder: &mut LayoutBuilder, recipe: &GameRecipe, _: &FocusGroup) {
        crafting_grid::output(builder, turned(cx, recipe).map_or(SlotDisplay::Empty, SlotDisplay::Stack));
        crafting_grid::inputs(builder, &self.ingredients(cx, recipe), 0, 0);
    }
}

/// `CamoRecipeManagerPlugin`
struct Finds(Arc<Camos>);

impl SimpleRecipePlugin<GameRecipe> for Finds {
    fn is_handled_input(&self, cx: &Context, input: &TypedIngredient) -> bool {
        input.item().is_some_and(|stack| {
            frame_of(cx.host, stack).is_some_and(|_| is_empty(cx.host, stack)) || self.0.is_tool(cx.host, stack) || crafting::camo_of(cx.host, stack).is_some()
        })
    }

    fn is_handled_output(&self, cx: &Context, output: &TypedIngredient) -> bool {
        output.item().is_some_and(|stack| frame_of(cx.host, stack).is_some() && (1..=2).contains(&dropped(cx.host, stack).len()))
    }

    fn recipes_for_input(&self, cx: &Context, input: &TypedIngredient) -> Vec<GameRecipe> {
        let Some(stack) = input.item() else { return Vec::new() };
        if frame_of(cx.host, stack).is_some() && is_empty(cx.host, stack) {
            return vec![self.0.for_frame(cx.host, stack)];
        }
        if self.0.is_tool(cx.host, stack) {
            return self.all_recipes(cx);
        }
        if crafting::camo_of(cx.host, stack).is_none() {
            return Vec::new();
        }
        let camo = Holds::Item(stack.item());
        [(FRAMES, NONE), (DOUBLES, SOME_CAMOS)].map(|(frames, other)| self.0.recipe(cx.host, Holds::All(frames), [camo, Holds::All(other)], None)).into()
    }

    fn recipes_for_output(&self, cx: &Context, output: &TypedIngredient) -> Vec<GameRecipe> {
        let Some((stack, block)) = output.item().and_then(|stack| Some((stack, frame_of(cx.host, stack)?))) else { return Vec::new() };
        let holds = |camo: &Option<ItemStack>| camo.as_ref().map_or(Holds::All(NONE), |camo| Holds::Item(camo.item()));
        let camos = match dropped(cx.host, stack).as_slice() {
            [one] => [holds(one), Holds::All(NONE)],
            [one, two] if block.two_camos_in_recipe() => [holds(one), holds(two)],
            _ => return Vec::new(),
        };
        vec![self.0.recipe(cx.host, Holds::Item(stack.item()), camos, Some(stack))]
    }

    fn all_recipes(&self, cx: &Context) -> Vec<GameRecipe> {
        self.0.frames.iter().map(|frame| self.0.for_frame(cx.host, frame)).collect()
    }
}

/// `FramedJeiPlugin`
/// The list of a paint roller. In the original it is a window like all others, so JEI's own list stands beside it.
struct RollerWindow;

impl ScreenHandler for RollerWindow {
    fn properties(&self, _: &Context, screen: &Screen) -> Option<GuiProperties> {
        let [x, y] = roller::corner(screen.window.map(|side| side as f32));
        Some(GuiProperties { area: Rect::new(x, y, roller::SIZE[0], roller::SIZE[1]), window: screen.window })
    }
}

#[derive(Default)]
struct Viewer {
    /// Not there when the player turned the pages about camos off.
    camos: Mutex<Option<Arc<Camos>>>,
}

impl Viewer {
    fn camos(&self) -> Option<Arc<Camos>> {
        self.camos.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
}

impl Plugin for Viewer {
    fn uid(&self) -> Identifier {
        id("jei_plugin")
    }

    fn register_categories(&self, cx: &Context, categories: &mut Categories) {
        categories.add(Page { icon: item(cx.host, SAW).map(ingredient_picture) });
    }

    fn register_vanilla_extensions(&self, cx: &Context, extensions: &mut VanillaExtensions) {
        extensions.add_crafting(crafting::ROTATE, Turns);
        let camos = settings::on(Set::CamoInJei).then(|| Arc::new(Camos::scan(cx)));
        if let Some(camos) = &camos {
            extensions.add_crafting(KIND, Shows(camos.clone()));
        }
        *self.camos.lock().unwrap_or_else(|e| e.into_inner()) = camos;
    }

    fn register_crafting_stations(&self, cx: &Context, stations: &mut Stations) {
        for saw in [SAW, POWERED].into_iter().filter_map(|name| item(cx.host, name)) {
            stations.add(&[cuts().uid()], saw);
        }
    }

    fn register_advanced(&self, _: &Context, advanced: &mut Advanced) {
        if let Some(camos) = self.camos() {
            advanced.add_simple_recipe_plugin(recipe_types::crafting(), Finds(camos));
        }
    }

    fn register_recipes(&self, cx: &Context, recipes: &mut RecipeRegistration) {
        let saw = saw(cx.host, true);
        recipes.add(cx, &cuts(), (0..saw.recipes.len()).map(|at| Cut { saw: saw.clone(), at }));
    }

    fn register_transfer_handlers(&self, _: &Context, transfers: &mut Transfers) {
        for powered in [false, true] {
            transfers.add(Fill::new(powered), cuts().uid().clone());
        }
    }

    fn register_gui_handlers(&self, _: &Context, screens: &mut ScreenHandlers) {
        screens.add_container(Screens::Menu(SAW.into()), SawWindow);
        screens.add_ghost(Screens::Menu(POWERED.into()), PoweredWindow);
        screens.add_container(Screens::Menu(POWERED.into()), PoweredWindow);
        screens.add_container(Screens::Menu(applicator::MENU.into()), ApplicatorWindow);
        screens.add_screen(Screens::Mod(roller::SCREEN.into()), RollerWindow);
    }

    fn on_runtime_unavailable(&self, _: &Context) {
        *self.camos.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }
}

pub fn register() {
    register_plugin(Viewer::default());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_example_stays_when_shuffled() {
        let mut all: Vec<_> = (0..97).collect();
        shuffle(&mut all, 12345);
        assert_ne!(all, (0..97).collect::<Vec<_>>());
        all.sort_unstable();
        assert_eq!(all, (0..97).collect::<Vec<_>>());
    }
}
