//! The window of the framing saw: `FramingSawScreen` of the original, with `SawRecipeFailurePrinter` and `SearchEditBox`.
use crate::camo::Camo;
use crate::carried;
use crate::draw::item::Drawn;
use crate::draw::light;
use crate::pictures;
use crate::roller::sprite;
use crate::saw::{self, ADDITIVES, Fit, INPUT, RESULT, Recipe, SLOTS, Saw, Stack};
use crate::saw_window::{CHOICES, Choice, MENU, POWERED, SAW, renew};
use crate::tables::tables;
use crate::tools::colored;

use std::f32::consts::PI;
use std::sync::{Arc, Mutex};

use mod_api::client::widgets::{TextField, WidgetId, Widgets};
use mod_api::text::TextStyle;
use mod_api::{
    ClientHost, CursorShape, DrawContext, Flow, GuiDraw, Host, Identifier, ItemResource, ItemStack,
    ItemTooltipEvent, MenuRef, MenuScreenDrawEvent, Screen, Scene, SceneTexturedQuad, SceneView, ScreenRenderPostEvent, ScreenView, SoundPlay, Text, TooltipElement,
};

const SIZE: [i32; 2] = [256, 240];
pub const DARK: u32 = 0xFF40_4040;
const WHITE: u32 = 0xFFFF_FFFF;
const RECIPES: [i32; 2] = [48, 22];
const ROWS: usize = 6;
const COLUMNS: usize = 8;
const SHOWN: usize = ROWS * COLUMNS;
const CELL: i32 = 18;
/// Where the bar is, and how big the thing in it.
const BAR: [i32; 4] = [195, 22, 12, 108];
const HANDLE: i32 = 15;
const WARNING: [i32; 2] = [20, 41];
const LOOKS: [i32; 4] = [19, 113, 18, 18];
const SEARCH: [i32; 4] = [SIZE[0] - 120 - 6, 5, 120, 14];
/// The letters in it.
const LETTERS: [i32; 4] = [SEARCH[0] + 4, SEARCH[1] + 3, SEARCH[2] - 8, 8];
/// How long after the last letter the list changes.
const PAUSE: u64 = 250;
/// How long one of several things that fit is shown.
const EACH: u64 = 1700;
const RED: u32 = 0xFFE5_4C4C;
/// How big the turning picture in a tooltip is.
const PICTURE: i32 = 36;
/// How far its top is turned to the viewer.
const TILT: f32 = 22.5;
/// Whose items are flat pictures, with nothing to turn.
const FLAT: [&str; 16] = [
    "banner", "bars", "chain", "copper_torch", "door", "flower_pot", "glowing_item_frame", "hanging_sign", "iron_door", "item_frame", "lever", "pane", "redstone_torch",
    "sign", "soul_torch", "torch",
];

const PLACES: [[i32; 2]; SLOTS] = [[20, 22], [20, 58], [20, 76], [20, 94], [223, 64]];

/// The list of recipes: which of them are shown, and from where.
#[derive(Clone, Debug, Default, PartialEq)]
struct List {
    all: usize,
    /// Those with the letters that were typed.
    found: Vec<usize>,
    first: usize,
    /// How far down it is, from 0 to 1.
    scroll: f32,
}

impl List {
    fn new(all: usize) -> Self {
        Self { all, found: (0..all).collect(), first: 0, scroll: 0.0 }
    }

    fn scrolls(&self) -> bool {
        self.found.len() > SHOWN
    }

    fn hidden_rows(&self) -> i32 {
        self.found.len().div_ceil(COLUMNS) as i32 - ROWS as i32
    }

    fn to(&mut self, scroll: f32) {
        let hidden = self.hidden_rows();
        // Java's `Mth.clamp` keeps what isn't a number.
        self.scroll = scroll.clamp(0.0, 1.0);
        let first = (f64::from(self.scroll * hidden as f32) + 0.5) as i32 * COLUMNS as i32;
        self.first = first.clamp(0, (self.found.len() as i32 - 1).max(0)) as usize;
    }

    /// `tryScrollToRecipe`
    fn show(&mut self, recipe: Option<usize>) {
        let Some(at) = recipe.and_then(|recipe| self.found.iter().position(|found| *found == recipe)) else {
            (self.first, self.scroll) = (0, 0.0);
            return;
        };
        if !(self.first..self.first + SHOWN).contains(&at) {
            // The chosen one in the middle, if that can be.
            self.to(((at / COLUMNS) as i32 - 2) as f32 / self.hidden_rows() as f32);
        }
    }

    fn wheel(&mut self, by: f64) {
        if self.scrolls() {
            self.to(self.scroll - by as f32 / self.hidden_rows() as f32);
        }
    }

    /// The mouse is at `y`, from the top of the bar.
    fn drag(&mut self, y: f32) {
        self.to((y - HANDLE as f32 / 2.0) / (BAR[3] - HANDLE) as f32);
    }

    fn find(&mut self, found: Vec<usize>, chosen: usize) {
        self.found = found;
        self.show(Some(chosen).filter(|chosen| self.found.contains(chosen)));
    }

    /// The recipes in the window, with their place in it.
    fn shown(&self) -> impl Iterator<Item = (usize, [i32; 2])> {
        self.found.iter().skip(self.first).take(SHOWN).enumerate().map(|(at, recipe)| {
            (*recipe, [RECIPES[0] + (at % COLUMNS) as i32 * CELL, RECIPES[1] + (at / COLUMNS) as i32 * CELL])
        })
    }

    fn under(&self, mouse: [f32; 2]) -> Option<usize> {
        self.shown().find(|(_, [x, y])| within([*x, *y, CELL, CELL], mouse)).map(|(recipe, _)| recipe)
    }
}

struct Shown {
    menu: MenuRef,
    saw: Arc<Saw>,
    list: List,
    boxes: Widgets,
    text: WidgetId,
    /// What was typed last, and when, while the list doesn't know it yet.
    typed: String,
    typed_at: Option<u64>,
    chosen: usize,
    seen: [Stack; RESULT],
    fits: Vec<Fit>,
    /// The results have an example camo.
    camos: bool,
    /// The results as they are drawn, without and with it.
    results: [Vec<ItemStack>; 2],
    /// What they are called, in small letters.
    names: Vec<String>,
    /// The mouse holds the bar.
    dragged: bool,
    mouse: [f32; 2],
    /// The button for the camos keeps its white edge until something else is clicked.
    lit: bool,
    asked: Vec<Choice>,
}

static OPEN: Mutex<Option<Shown>> = Mutex::new(None);

fn with<R>(act: impl FnOnce(&mut Shown) -> R) -> Option<R> {
    OPEN.lock().unwrap_or_else(|e| e.into_inner()).as_mut().map(act)
}

pub fn within([x, y, w, h]: [i32; 4], [at_x, at_y]: [f32; 2]) -> bool {
    (x as f32..(x + w) as f32).contains(&at_x) && (y as f32..(y + h) as f32).contains(&at_y)
}

pub fn mouse(screen: &ScreenView<'_>) -> [f32; 2] {
    [screen.mouse[0] - screen.rect[0], screen.mouse[1] - screen.rect[1]]
}

fn is_mine(screen: &ScreenView<'_>) -> bool {
    screen.menu == Some(MENU)
}

pub fn layout() -> Screen {
    Screen {
        width: SIZE[0] as f32,
        height: SIZE[1] as f32,
        slots: PLACES.map(|place| Some(place.map(|v| v as f32))).into(),
        inventory_y: 158.0,
        inventory_x: 48.0,
        own_labels: true,
        own_background: true,
        recipe_book: None,
        recipe_book_toggle: None,
    }
}

/// What the results look like with the button pressed: granite, and diorite in the second half.
fn dressed(host: &dyn Host, stack: &ItemStack) -> ItemStack {
    let camos: Option<Vec<Camo>> = ["minecraft:polished_granite", "minecraft:polished_diorite"]
        .into_iter()
        .map(|block| host.block_key(block).and_then(|block| host.block_state_default(block)).map(Camo::block))
        .collect();
    camos.and_then(|camos| carried::filled(host, stack, &camos)).unwrap_or_else(|| stack.clone())
}

impl Shown {
    fn new(host: &dyn ClientHost, menu: MenuRef) -> Self {
        let saw = saw::saw(host, true);
        let mut boxes = Widgets::new();
        let mut field = TextField::new(LETTERS.map(|v| v as f32), 50);
        field.bordered = false;
        field.message = Text::translate("msg.framedblocks.framing_saw.search", vec![]).plain();
        let text = boxes.add_text_field(field);
        let plain: Vec<ItemStack> = saw.recipes.iter().map(|recipe| recipe.result.clone()).collect();
        let name = |stack: &ItemStack| host.text_string(&host.hover_name_text(stack).ok()?).ok();
        let names = plain.iter().map(|stack| name(stack).unwrap_or_default().to_lowercase()).collect();
        let results = [plain.iter().map(|stack| dressed(host, stack)).collect(), plain];
        let [with, without] = results;
        Self {
            menu,
            list: List::new(saw.recipes.len()),
            fits: vec![Fit::MaterialValue; saw.recipes.len()],
            saw,
            boxes,
            text,
            typed: String::new(),
            typed_at: None,
            chosen: 0,
            seen: Default::default(),
            camos: false,
            results: [without, with],
            names,
            dragged: false,
            mouse: [-1.0; 2],
            lit: false,
            asked: Vec::new(),
        }
    }

    fn value(&self) -> &str {
        self.boxes.text_field(self.text).map_or("", TextField::value)
    }

    /// Something was typed or taken away.
    fn typing(&mut self, now: u64) {
        if self.value() != self.typed {
            self.typed = self.value().to_owned();
            self.typed_at = Some(now);
        }
    }

    fn search(&mut self) {
        let asked = self.typed.to_lowercase();
        let found = (0..self.list.all).filter(|at| asked.trim().is_empty() || self.names[*at].contains(&asked)).collect();
        self.list.find(found, self.chosen);
    }

    fn results(&self) -> &[ItemStack] {
        &self.results[usize::from(self.camos)]
    }
}

/// Before every frame, and every tick: sends what was clicked, and forgets a window that closed.
pub fn frame(host: &mut dyn ClientHost) {
    let menu = host.screen_menu();
    let mut open = OPEN.lock().unwrap_or_else(|e| e.into_inner());
    let Some(shown) = open.as_mut() else { return };
    let asked = std::mem::take(&mut shown.asked);
    if shown.typed_at.is_some_and(|at| host.millis().saturating_sub(at) > PAUSE) {
        shown.typed_at = None;
        shown.search();
    }
    if menu != Some(shown.menu) {
        *open = None;
    }
    drop(open);
    for choice in asked {
        choose(host, choice);
    }
}

/// Chooses a recipe without a click on it.
#[cfg(feature = "jei")]
pub fn ask(recipe: usize) {
    with(|shown| {
        shown.chosen = recipe;
        shown.list.show(Some(recipe));
        shown.asked.push(Choice { recipe: recipe as i32 });
    });
}

/// `getRecipeAt`: what the recipe below the mouse makes, and its place in the window. As in the original, the
/// right and bottom edge count too. There the very first one of the list doesn't, by mistake: B90 in `PORT.md`.
#[cfg(feature = "jei")]
pub fn pointed([x, y]: [f64; 2]) -> Option<(ItemStack, [i32; 4])> {
    let [x, y] = [x - f64::from(RECIPES[0]), y - f64::from(RECIPES[1])];
    let (wide, high) = (f64::from(COLUMNS as i32 * CELL), f64::from(ROWS as i32 * CELL));
    if !(0.0..=wide).contains(&x) || !(0.0..=high).contains(&y) {
        return None;
    }
    let [column, row] = [x, y].map(|v| v as i32 / CELL);
    with(|shown| {
        let at = (row as usize * COLUMNS) + column as usize + shown.list.first;
        let recipe = *shown.list.found.get(at)?;
        Some((shown.saw.recipes[recipe].result.clone(), [RECIPES[0] + column * CELL, RECIPES[1] + row * CELL, CELL, CELL]))
    })?
}

pub fn choose(host: &mut dyn ClientHost, choice: Choice) {
    if let Some(Err(error)) = CHOICES.get().map(|to| to.send(host, &choice)) {
        say!("[{}] the server didn't get the chosen recipe: {error:?}", crate::ID);
    }
}

/// A click anywhere in the box is one on the nearest letter, where it was last drawn.
fn in_letters(screen: &ScreenView<'_>) -> [f32; 2] {
    let [left, top, wide, high] = place(screen, LETTERS).map(|v| v as f32);
    [screen.mouse[0].clamp(left, left + wide - 1.0), top + high / 2.0]
}

fn click(host: &dyn ClientHost) {
    let _ = host.play_local_sound(&SoundPlay::ui("minecraft:ui.button.click").with_volume(0.25), 0);
}

pub fn press(host: &dyn ClientHost, screen: &ScreenView<'_>, button: i32, modifiers: u32) -> Flow {
    if !is_mine(screen) {
        return Flow::Continue;
    }
    let mouse = mouse(screen);
    let done = with(|shown| {
        shown.dragged = false;
        shown.lit = false;
        if !within(SEARCH, mouse) {
            shown.boxes.set_focus(host, None);
        }
        let list = [RECIPES[0], RECIPES[1], COLUMNS as i32 * CELL, ROWS as i32 * CELL];
        if within(list, mouse) {
            if let Some(recipe) = shown.list.under(mouse) {
                shown.chosen = recipe;
                shown.list.show(Some(recipe));
                shown.asked.push(Choice { recipe: recipe as i32 });
                let _ = host.play_local_sound(&SoundPlay::ui("minecraft:ui.stonecutter.select_recipe"), 0);
            }
            return true;
        }
        if within(SEARCH, mouse) && button < 2 {
            if button == 1 {
                if let Some(field) = shown.boxes.text_field_mut(shown.text) {
                    field.set_value("");
                }
                shown.boxes.set_focus(host, Some(shown.text));
                if !shown.typed.is_empty() {
                    shown.typed.clear();
                    shown.typed_at = Some(host.millis().saturating_sub(PAUSE));
                }
            } else {
                shown.boxes.mouse_pressed(host, in_letters(screen), button, modifiers);
            }
            return true;
        }
        if within(LOOKS, mouse) && button == 0 {
            (shown.camos, shown.lit) = (!shown.camos, true);
            click(host);
            return true;
        }
        shown.dragged = shown.list.scrolls() && within(BAR, mouse);
        shown.dragged
    });
    if done == Some(true) { Flow::Cancel } else { Flow::Continue }
}

pub fn release(screen: &ScreenView<'_>, button: i32) -> Flow {
    if is_mine(screen) && with(|shown| std::mem::take(&mut shown.dragged) | shown.boxes.mouse_released(button).handled()) == Some(true) {
        return Flow::Cancel;
    }
    Flow::Continue
}

pub fn drag(host: &dyn ClientHost, screen: &ScreenView<'_>, button: i32) -> Flow {
    if !is_mine(screen) {
        return Flow::Continue;
    }
    let mouse = mouse(screen);
    let done = with(|shown| {
        if shown.dragged && shown.list.scrolls() {
            shown.list.drag(mouse[1] - BAR[1] as f32);
            return true;
        }
        shown.boxes.mouse_dragged(host, in_letters(screen), button).handled()
    });
    if done == Some(true) { Flow::Cancel } else { Flow::Continue }
}

/// Wherever the mouse is.
pub fn wheel(screen: &ScreenView<'_>, by: f64) -> Flow {
    if !is_mine(screen) {
        return Flow::Continue;
    }
    with(|shown| shown.list.wheel(by));
    Flow::Cancel
}

pub fn key(host: &dyn ClientHost, screen: &ScreenView<'_>, key: &str, modifiers: u32) -> Flow {
    if !is_mine(screen) {
        return Flow::Continue;
    }
    let done = with(|shown| {
        if shown.boxes.focused().is_none() || key == "key.keyboard.escape" {
            return false;
        }
        // The key that closes a window is a letter here.
        if host.all_keybinds().iter().any(|bind| bind.id == "key.inventory" && bind.owner.is_empty() && bind.key == key) {
            return true;
        }
        let taken = shown.boxes.key_pressed(host, key, modifiers).handled();
        shown.typing(host.millis());
        taken
    });
    if done == Some(true) { Flow::Cancel } else { Flow::Continue }
}

pub fn typed(host: &dyn ClientHost, screen: &ScreenView<'_>, letter: char) -> Flow {
    if !is_mine(screen) {
        return Flow::Continue;
    }
    let done = with(|shown| {
        let focused = shown.boxes.focused().is_some();
        if focused {
            shown.boxes.char_typed(host, letter);
            shown.typing(host.millis());
        }
        focused
    });
    if done == Some(true) { Flow::Cancel } else { Flow::Continue }
}

/// A picture of the mod or of the game, `region` of `whole`, drawn at `at`.
pub fn picture(id: &str, at: [i32; 4], region: [i32; 4], whole: i32) -> GuiDraw {
    let [x, y, w, h] = at;
    let [u, v, wide, high] = region;
    GuiDraw::Texture {
        id: Identifier::parse(id).expect("a name"),
        x,
        y,
        w,
        h,
        uv: [u as f32, v as f32],
        src: [wide, high],
        tex: [whole; 2],
        color: WHITE,
    }
}

/// `renderTransparentFakeItem`: an item that isn't there, but could be.
pub fn ghost(draw: &mut dyn DrawContext, stack: &ItemStack, [x, y]: [i32; 2]) {
    let at = [x as f32, y as f32];
    draw.gui_draw_item_with(stack, at, Some(""));
    draw.fill([at[0], at[1], 16.0, 16.0], 0x8088_8888);
}

/// Everything an additive can be, one after the other.
pub fn options(host: &dyn Host, recipe: &Recipe, slot: usize) -> Vec<ItemStack> {
    let items = recipe.additives.get(slot).map(|additive| additive.ingredient.order.as_slice()).unwrap_or_default();
    items.iter().filter_map(|item| host.item_key(&Identifier::parse(item).ok()?)).map(ItemStack::of).collect()
}

pub fn option_now(host: &dyn ClientHost, recipe: &Recipe, slot: usize) -> Option<ItemStack> {
    let options = options(host, recipe, slot);
    let at = (host.millis() / EACH) as usize % options.len().max(1);
    options.into_iter().nth(at)
}

pub fn cube(host: &dyn Host) -> Option<ItemStack> {
    host.item_key(&Identifier::parse("framedblocks:framed_cube").ok()?).map(ItemStack::of)
}

/// Everything under the items.
pub fn draw(host: &dyn ClientHost, event: &mut MenuScreenDrawEvent<'_>) {
    let Some(menu) = host.screen_menu() else { return };
    let [left, top] = event.origin.map(|v| v.round() as i32);
    let at = |[x, y, w, h]: [i32; 4]| [left + x, top + y, w, h];
    let mut open = OPEN.lock().unwrap_or_else(|e| e.into_inner());
    if open.as_ref().is_none_or(|shown| shown.menu != menu) {
        *open = Some(Shown::new(host, menu));
    }
    let Some(shown) = open.as_mut() else { return };
    let slots: [Stack; RESULT] = std::array::from_fn(|slot| menu.slot(host, slot).flatten());
    if renew(&mut shown.seen, &slots) {
        shown.fits = shown.saw.recipes.iter().map(|recipe| shown.saw.fit(host, recipe, &shown.seen)).collect();
    }

    let mut draws = vec![picture("framedblocks:textures/gui/framing_saw.png", at([0, 0, SIZE[0], SIZE[1]]), [0, 0, SIZE[0], SIZE[1]], 256)];
    let handle = ((BAR[3] - HANDLE) as f32 * shown.list.scroll) as i32;
    let scroller = if shown.list.scrolls() { "framedblocks:framing_saw/scroller" } else { "framedblocks:framing_saw/scroller_disabled" };
    draws.push(sprite(scroller, at([BAR[0], BAR[1] + handle, BAR[2], HANDLE]), WHITE));
    if warns(&shown.saw, &slots) {
        draws.push(picture("framedblocks:textures/gui/experimental_warning.png", at([WARNING[0], WARNING[1], 24, 24]), [8, 8, 24, 24], 32));
    }
    let under = shown.list.under(shown.mouse);
    for (recipe, [x, y]) in shown.list.shown() {
        let look = match (recipe == shown.chosen, under == Some(recipe)) {
            (true, _) => "framedblocks:framing_saw/recipe_selected",
            (_, true) => "framedblocks:framing_saw/recipe_highlighted",
            _ => "framedblocks:framing_saw/recipe",
        };
        let hovered = under == Some(recipe) && recipe != shown.chosen;
        let color = if hovered || shown.fits.get(recipe) == Some(&Fit::Success) { WHITE } else { RED };
        draws.push(sprite(look, at([x, y, CELL, CELL]), color));
    }
    let _ = event.draw.gui_paint(&draws);
    for (recipe, [x, y]) in shown.list.shown() {
        event.draw.gui_draw_item_with(&shown.results()[recipe], [(left + x + 1) as f32, (top + y + 1) as f32], None);
    }
    if let Some(recipe) = shown.saw.recipes.get(shown.chosen) {
        let place = |slot: usize| [left + PLACES[slot][0], top + PLACES[slot][1]];
        if let (None, Some(cube)) = (&slots[INPUT], cube(host)) {
            ghost(&mut *event.draw, &cube, place(INPUT));
        }
        for slot in 0..recipe.additives.len().min(ADDITIVES) {
            if slots[slot + 1].is_none()
                && let Some(option) = option_now(host, recipe, slot)
            {
                ghost(&mut *event.draw, &option, place(slot + 1));
            }
        }
    }

    let lit = shown.lit || within(LOOKS, shown.mouse);
    let _ = event.draw.widget_button(at(LOOKS).map(|v| v as f32), &Text::literal(""), true, lit);
    let look = if shown.camos { "minecraft:textures/block/polished_granite.png" } else { "framedblocks:textures/block/framed_block.png" };
    let label = |key: &str, x, y| GuiDraw::Text { text: Text::translate(key, vec![]), x: left + x, y: top + y, color: DARK, shadow: false };
    let mut draws = vec![
        picture(look, at([LOOKS[0] + 3, LOOKS[1] + 3, LOOKS[2] - 6, LOOKS[3] - 6]), [0, 0, 16, 16], 16),
        label("title.framedblocks.framing_saw", 8, 5),
        label("container.inventory", 47, 147),
    ];
    if shown.value().is_empty() && shown.boxes.focused().is_none() {
        let mut style = TextStyle::default();
        style.shadow_color = Some(0xFF3F_3F3F);
        let text = Text::translate("msg.framedblocks.framing_saw.search", vec![]).with_style(style);
        draws.push(GuiDraw::Text { text, x: left + LETTERS[0], y: top + LETTERS[1], color: 0xFFE0_E0E0, shadow: true });
    }
    let _ = event.draw.gui_paint(&draws);
    if let Some(field) = shown.boxes.text_field_mut(shown.text) {
        field.rect = at(LETTERS).map(|v| v as f32);
    }
    let _ = shown.boxes.draw(&mut *event.draw, host, [-1.0; 2]);
}

/// What is cut up was made with something that is lost then.
fn warns(saw: &Saw, slots: &[Stack]) -> bool {
    slots[INPUT].as_ref().is_some_and(|input| saw.has_additives(input.item()))
}

fn gold(text: Text) -> Text {
    colored(text, "gold")
}

fn said(name: &str, with: Vec<Text>) -> Text {
    Text::translate(format!("tooltip.framedblocks.framing_saw.{name}"), with)
}

fn number(number: i32) -> Text {
    gold(Text::literal(number.to_string()))
}

fn item_name(host: &dyn ClientHost, stack: &ItemStack) -> Text {
    host.hover_name_text(&ItemStack::of(stack.item())).unwrap_or_else(|_| Text::literal(""))
}

/// `SawRecipeFailurePrinter.appendRecipeFailure`: why `recipe` can't be made of what is in the slots.
pub fn why(host: &dyn ClientHost, saw: &Saw, recipe: &Recipe, fit: Fit, slots: &[Stack], lines: &mut Vec<Text>) {
    if fit == Fit::Success {
        return;
    }
    let red = |text: Text| colored(text, "red");
    lines.push(red(Text::translate(format!("msg.framedblocks.frame_crafter.fail.{}", fit.name()), vec![])));
    let input = slots[INPUT].as_ref();
    let none = || gold(said("have_item_none", vec![]));
    let turn = input.filter(|input| saw.value(input.item()) > 0).map(|input| (saw.turn(recipe, input), input));
    let there = |slot: usize| slots[slot + 1].as_ref();
    // What is wanted there, after what there is.
    let wants = |has: Text, slot: usize| {
        let additive = &recipe.additives[slot];
        if let Some(tag) = &additive.tag {
            let key = format!("tag.item.{}", tag.replace([':', '/'], "."));
            return said("have_x_but_need_y_tag", vec![has, gold(Text::translate_with_fallback(key, format!("#{tag}"), vec![]))]);
        }
        let options = options(host, recipe, slot);
        let name = if options.len() > 1 { "have_x_but_need_y_item_multi" } else { "have_x_but_need_y_item" };
        let first = options.first().map_or_else(|| Text::literal(""), |first| item_name(host, first));
        said(name, vec![has, gold(first)])
    };
    let mut list = None;
    match fit {
        Fit::Success | Fit::CamoPresent => {}
        Fit::MaterialValue => {
            let has = input.map_or(0, |input| saw.value(input.item()).wrapping_mul(input.count() as i32));
            lines.push(red(said("have_x_but_need_y_material_count", vec![number(has), number(recipe.material)])));
        }
        Fit::MaterialLcm => {
            if let Some((turn, input)) = turn {
                lines.push(red(said("have_x_but_need_y_item_count", vec![number(input.count() as i32), number(turn.input())])));
            }
        }
        Fit::OutputSize => {
            if let Some((turn, _)) = turn {
                let plain = |number: i32| Text::literal(number.to_string());
                lines.push(red(said("output_count", vec![plain(turn.output(recipe)), plain(recipe.most)])));
                lines.push(red(said("use_intermediate", vec![])));
            }
        }
        Fit::Missing(slot) => {
            list = Some(slot);
            lines.push(red(wants(none(), slot)));
        }
        Fit::Unexpected(slot) => {
            let has = there(slot).map_or_else(|| Text::literal(""), |stack| gold(item_name(host, stack)));
            lines.push(red(said("have_x_but_need_y_item", vec![has, none()])));
        }
        Fit::Incorrect(slot) => {
            list = Some(slot);
            let has = there(slot).map_or_else(|| Text::literal(""), |stack| gold(item_name(host, stack)));
            lines.push(red(wants(has, slot)));
        }
        Fit::Insufficient(slot) => {
            if let Some((turn, _)) = turn {
                let has = there(slot).map_or(0, |stack| stack.count() as i32);
                lines.push(red(said("have_x_but_need_y_item_count", vec![number(has), number(turn.additive(&recipe.additives[slot]))])));
            }
        }
    }
    let Some(slot) = list else { return };
    let options = options(host, recipe, slot);
    if recipe.additives[slot].tag.is_none() && options.len() <= 1 {
        return;
    }
    if host.is_key_down("key.keyboard.left.shift") || host.is_key_down("key.keyboard.right.shift") {
        lines.extend(options.iter().map(|option| gold(Text::literal("- ").append(item_name(host, option)))));
    } else {
        let key = host.key_input_glyph("key.keyboard.left.shift").map_or_else(|| "Left Shift".to_owned(), |glyph| glyph.label().to_owned());
        lines.push(red(said("press_to_show", vec![gold(Text::literal(key))])));
    }
}

/// "Material value: 6144"
pub fn worth(saw: &Saw, stack: &ItemStack) -> Option<Text> {
    let value = saw.value(stack.item());
    (value > 0).then(|| said("material", vec![Text::literal(value.to_string())]))
}

/// Everything over the items: what it says where the mouse is.
pub fn after(host: &dyn ClientHost, event: &mut ScreenRenderPostEvent<'_>) {
    if !is_mine(event.screen) {
        return;
    }
    let mouse = mouse(event.screen);
    let at = event.screen.mouse;
    let carries = host.screen_menu().and_then(|menu| menu.carried(host)).flatten().is_some();
    let over = host.screen_hovered_stack().is_some();
    with(|shown| {
        shown.mouse = mouse;
        if within(SEARCH, mouse) {
            event.draw.request_cursor(CursorShape::Ibeam);
        }
        if within(LOOKS, mouse) {
            event.draw.request_cursor(CursorShape::PointingHand);
            let name = if shown.camos { "camo_mode.camo" } else { "camo_mode.raw" };
            let lines = host.text_split(&said(name, vec![]), 170).unwrap_or_default();
            by_widget(host, &mut *event.draw, &lines, place(event.screen, LOOKS), at);
            return;
        }
        if over && !carries {
            return;
        }
        if warns(&shown.saw, &shown.seen) && within([WARNING[0] - 1, WARNING[1] - 1, 18, 18], mouse) {
            tip(host, &mut *event.draw, &[said("loose_additive", vec![])], at);
            return;
        }
        let Some(at_recipe) = shown.list.under(mouse) else { return };
        let recipe = &shown.saw.recipes[at_recipe];
        let mut lines: Vec<Text> = crate::long::uncut(|| ItemResource::of(&recipe.result).tooltip(host, host.gui_options().advanced_item_tooltips, false))
            .unwrap_or_default()
            .into_iter()
            .filter_map(coloured)
            .collect();
        lines.extend(worth(&shown.saw, &recipe.result));
        why(host, &shown.saw, recipe, shown.fits[at_recipe], &shown.seen, &mut lines);
        let turns = tables().blocks.iter().any(|block| {
            host.item_key(&Identifier::parse(block.item).expect("a name")) == Some(recipe.result.item())
                && !FLAT.contains(&block.item.trim_start_matches("framedblocks:framed_"))
        });
        let picture = turns.then(|| &shown.results()[at_recipe]);
        tooltip_with(host, &mut *event.draw, &lines, picture, at);
    });
}

/// A line of an item's tooltip in its own colour, which the game keeps beside the text with red in the lowest byte.
fn coloured(line: TooltipElement) -> Option<Text> {
    let TooltipElement::Text(mut text, color) = line else { return None };
    if color != u32::MAX && text.style.color.is_none() {
        let [red, green, blue, _] = color.to_le_bytes();
        text.style.color = Some(format!("#{red:02X}{green:02X}{blue:02X}"));
    }
    Some(text)
}

/// Where something of the window is on the screen.
pub fn place(screen: &ScreenView<'_>, [x, y, wide, high]: [i32; 4]) -> [i32; 4] {
    [screen.rect[0] as i32 + x, screen.rect[1] as i32 + y, wide, high]
}

/// A tooltip beside the mouse.
pub fn tip(host: &dyn ClientHost, draw: &mut dyn DrawContext, lines: &[Text], mouse: [f32; 2]) {
    let lines = crate::long::lines(host, lines, mouse[0], draw.size()[0] as i32);
    let _ = draw.gui_tooltip(&lines, mouse);
}

/// The tooltip of a button: `MenuTooltipPositioner`, which keeps it off the button.
pub fn by_widget(host: &dyn ClientHost, draw: &mut dyn DrawContext, lines: &[Text], widget: [i32; 4], mouse: [f32; 2]) {
    let w = lines.iter().filter_map(|line| host.text_width(line).ok()).max().unwrap_or(0);
    let h = if lines.len() == 1 { 8 } else { lines.len() as i32 * 10 };
    let [x, y] = beside(draw.size().map(|v| v as i32), widget, mouse.map(|v| v.floor() as i32), [w, h]);
    // The game puts it that far from the mouse.
    let _ = draw.gui_tooltip(lines, [(x - 12) as f32, (y + 12) as f32]);
}

fn beside([wide, high]: [i32; 2], [_, top, _, tall]: [i32; 4], [mouse_x, mouse_y]: [i32; 2], [w, h]: [i32; 2]) -> [i32; 2] {
    let off = |at: i32, edge: i32| {
        let (start, away) = ((tall - 3) as f32, (at - edge).abs().min(tall) as f32);
        (start + away / tall as f32 * (5.0 - start) + 0.5).floor() as i32
    };
    let x = if mouse_x + 12 + w > wide - 5 { (mouse_x - 12 - w).max(9) } else { mouse_x + 12 };
    let y = mouse_y + 3;
    let under = top + tall + 3 + off(0, 0) + h + 6 <= high - 5;
    [x, if under { y + off(y, top) } else { y - (h + 6 + off(y, top + tall)) }]
}

/// The box behind a tooltip's words: `TooltipRenderUtil.extractTooltipBackground`. A sprite in `gui_paint` is stretched instead.
pub fn tooltip_box(draw: &mut dyn DrawContext, [x, y, w, h]: [i32; 4]) {
    let edge = [x - 12, y - 12, w + 24, h + 24].map(|v| v as f32);
    draw.gui_nine_slice("gui/sprites/tooltip/background", edge, WHITE);
    draw.gui_nine_slice("gui/sprites/tooltip/frame", edge, WHITE);
}

/// A tooltip as the game draws it, with a turning picture under its first line, however many pieces that is cut into.
fn tooltip_with(host: &dyn ClientHost, draw: &mut dyn DrawContext, lines: &[Text], picture: Option<&ItemStack>, mouse: [f32; 2]) {
    let [wide, high] = draw.size().map(|v| v as i32);
    let [mouse_x, mouse_y] = mouse.map(|v| v as i32);
    let width = |lines: &[Text]| lines.iter().filter_map(|line| host.text_width(line).ok()).max().unwrap_or(0);
    // What doesn't fit beside the mouse goes on more lines, as NeoForge does it.
    let mut lines = lines.to_vec();
    let mut names = 1;
    let long = width(&lines);
    if mouse_x + 12 + long + 4 > wide && mouse_x - 16 - long < 4 {
        let room = if mouse_x > wide / 2 { mouse_x - 12 - 8 } else { wide - 16 - mouse_x };
        let cut: Vec<Vec<Text>> = lines.iter().map(|line| host.text_split(line, room).unwrap_or_default()).collect();
        names = cut.first().map_or(0, Vec::len);
        lines = cut.concat();
    }
    let w = width(&lines).max(if picture.is_some() { PICTURE } else { 0 });
    let extra = if picture.is_some() { PICTURE } else { 0 };
    let h = lines.len() as i32 * 10 + extra - if lines.len() == 1 && picture.is_none() { 2 } else { 0 };
    let (mut x, mut y) = (mouse_x + 12, mouse_y - 12);
    if x + w > wide {
        x = (x - 24 - w).max(4);
    }
    if y + h + 3 > high {
        y = high - h - 3;
    }
    tooltip_box(draw, [x, y, w, h]);
    let mut line_y = y;
    let mut draws = Vec::new();
    for (at, line) in lines.into_iter().enumerate() {
        draws.push(GuiDraw::Text { text: line, x, y: line_y, color: WHITE, shadow: true });
        line_y += 10;
        if at == 0 {
            line_y += 2;
        }
        if at + 1 == names {
            line_y += extra;
        }
    }
    let _ = draw.gui_paint(&draws);
    if let Some(stack) = picture {
        turning(host, draw, stack, [x, y + 2 + 10 * names as i32]);
    }
}

/// `Lighting.setupFor` with `ITEMS_FLAT`: how bright a side is that faces along `normal` on the screen, with y down and z to the viewer.
fn lit(normal: [f32; 3]) -> f32 {
    let turned = |[x, y, z]: [f32; 3]| {
        let ((sin, cos), (sin_y, cos_y)) = ((PI * 0.75).sin_cos(), (-PI / 8.0).sin_cos());
        let (y, z) = (y * cos - z * sin, y * sin + z * cos);
        [x * cos_y + z * sin_y, y, z * cos_y - x * sin_y]
    };
    let long = (0.2_f32 * 0.2 + 1.0 + 0.7 * 0.7).sqrt();
    let light = |x: f32, z: f32| {
        let light = turned([x / long, 1.0 / long, z / long]);
        light.iter().zip(normal).map(|(a, b)| a * b).sum::<f32>().max(0.0)
    };
    ((light(0.2, -0.7) + light(-0.2, 0.7)) * 0.6 + 0.4).min(1.0)
}

/// The colour with its red, green and blue made darker.
pub fn shaded(color: u32, by: f32) -> u32 {
    let [alpha, rgb @ ..] = color.to_be_bytes();
    let [r, g, b] = rgb.map(|channel| light::scale(channel.into(), by) as u8);
    u32::from_be_bytes([alpha, r, g, b])
}

/// A block in a window: `yaw` degrees round, seen from `tilt` above, a block `scale` big and the place `center` of it in the middle.
pub fn in_window(draw: &mut dyn DrawContext, drawn: &[Drawn], rect: [f32; 4], [yaw, tilt, scale]: [f32; 3], center: [f32; 3]) {
    let ((sin, cos), (sin_x, cos_x)) = (yaw.to_radians().sin_cos(), tilt.to_radians().sin_cos());
    let quads: Vec<SceneTexturedQuad> = drawn
        .iter()
        .filter_map(|drawn| {
            let [nx, ny, nz] = light::normal(&drawn.face.positions);
            let (nx, nz) = (nx * cos + nz * sin, nz * cos - nx * sin);
            let (ny, nz) = (ny * cos_x - nz * sin_x, ny * sin_x + nz * cos_x);
            // Its far sides aren't drawn, also not through the holes.
            if nz <= 0.0 {
                return None;
            }
            let color = shaded(drawn.color, lit([nx, -ny, nz]));
            Some(SceneTexturedQuad::new(drawn.sprite.clone(), drawn.face.positions, drawn.face.uvs, color))
        })
        .collect();
    // A scene is looked at from the north, a picture in Java's windows from the south.
    let view = SceneView::new(center, yaw + 180.0, tilt, scale);
    if let Err(error) = draw.draw_scene_with_quads(rect, &Scene::new(Vec::new()), view, &quads) {
        static TOLD: std::sync::Once = std::sync::Once::new();
        TOLD.call_once(|| say!("[{}] couldn't show a block in a window: {error:?}", crate::ID));
    }
}

/// `SpinningItemPictureInPictureRenderer`: the block, once round in a little more than seven seconds.
fn turning(host: &dyn ClientHost, draw: &mut dyn DrawContext, stack: &ItemStack, [x, y]: [i32; 2]) {
    let Some(picture) = pictures::sides(host, stack) else { return };
    let yaw = (host.millis() / 20 % 360) as f32;
    // 48 on the screen, and the item's own half.
    in_window(draw, &picture.drawn, [x, y, x + PICTURE, y + PICTURE].map(|v| v as f32), [yaw, TILT, 24.0], [0.5; 3]);
}

/// What an item in one of the slots says of itself, and how much material is in it.
pub fn tooltip(host: &dyn ClientHost, event: &mut ItemTooltipEvent<'_>) {
    let kind = host.screen_menu().and_then(|menu| menu.kind(host)).flatten();
    if !kind.is_some_and(|kind| [SAW, POWERED].contains(&kind.as_str())) {
        return;
    }
    let same = host.screen_hovered_stack().is_some_and(|stack| stack.item() == event.stack.item());
    if same && let Some(line) = worth(&saw::saw(host, true), event.stack) {
        event.lines.push((line, WHITE));
    }
}

#[cfg(test)]
#[path = "saw_screen_tests.rs"]
mod tests;
