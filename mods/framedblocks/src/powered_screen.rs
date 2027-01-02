//! The window of the powered framing saw: `PoweredFramingSawScreen` of the original.
use crate::powered_saw::{CAPACITY, CHOSEN, DURATION, ENERGY, PROGRESS, STATUS};
use crate::saw::{self, ADDITIVES, Fit, INPUT, RESULT, SLOTS, Stack};
use crate::saw_screen::{DARK, cube, ghost, mouse, option_now, picture, why, within};
use crate::saw_window::POWERED;
use crate::tools::colored;

use std::sync::Mutex;

use mod_api::{ClientHost, Flow, GuiDraw, ItemStack, MenuRef, Screen, ScreenDrawEvent, ScreenRenderPostEvent, ScreenView, Text};

const SIZE: [i32; 2] = [176, 182];
const PLACES: [[i32; 2]; SLOTS] = [[34, 46], [56, 46], [74, 46], [92, 46], [148, 46]];
/// Clicking here chooses what is made. What is shown there is smaller.
pub const TARGET: [i32; 4] = [92, 20, 18, 18];
const TARGET_TEXT: [i32; 2] = [88, 24];
const STATE: [i32; 2] = [8, 62 + LINE];
const LINE: i32 = 9;
const POWER: [i32; 4] = [8, 18, 14, 48];
pub const ARROW: [i32; 4] = [115, 46, 22, 16];
const PICTURE: &str = "framedblocks:textures/gui/powered_framing_saw.png";

#[derive(Default)]
struct Shown {
    /// Where the coloured word is, and what it says when the mouse is on it.
    said: Option<([i32; 4], Vec<Text>)>,
    energy: [i32; 2],
    chosen: Option<usize>,
    /// What to press on the server.
    asked: Option<(MenuRef, i32)>,
}

static SHOWN: Mutex<Option<Shown>> = Mutex::new(None);

fn with<R>(act: impl FnOnce(&mut Shown) -> R) -> R {
    act(SHOWN.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_default())
}

pub fn layout() -> Screen {
    Screen {
        width: SIZE[0] as f32,
        height: SIZE[1] as f32,
        slots: PLACES.map(|place| Some(place.map(|v| v as f32))).into(),
        inventory_y: 100.0,
        inventory_x: 8.0,
        own_labels: true,
        own_background: true,
        recipe_book: None,
        recipe_book_toggle: None,
    }
}

fn text(name: &str) -> Text {
    Text::translate(format!("msg.framedblocks.powered_saw.{name}"), vec![])
}

pub fn draw(host: &dyn ClientHost, event: &mut ScreenDrawEvent<'_>) {
    let Some(menu) = host.screen_menu() else { return };
    let [left, top] = event.origin.map(|v| v.round() as i32);
    let at = |[x, y, w, h]: [i32; 4]| [left + x, top + y, w, h];
    let number = |at: usize| event.data.get(at).copied();
    let slots: [Stack; RESULT] = std::array::from_fn(|slot| menu.slot(host, slot).flatten());
    let saw = saw::saw(host, true);
    let chosen = number(CHOSEN).and_then(|at| usize::try_from(at).ok()).filter(|at| *at < saw.recipes.len());
    let recipe = chosen.map(|at| &saw.recipes[at]);
    let fit = recipe.and_then(|_| Fit::from_number(number(STATUS)?));

    let mut draws = vec![picture(PICTURE, at([0, 0, SIZE[0], SIZE[1]]), [0, 0, SIZE[0], SIZE[1]], 256)];
    let label = |text: Text, x: i32, y: i32| GuiDraw::Text { text, x: left + x, y: top + y, color: DARK, shadow: false };
    let target = Text::translate("title.framedblocks.powered_saw.target_block", vec![]);
    let wide = |text: &Text| host.text_width(text).unwrap_or(0);
    draws.push(label(target.clone(), TARGET_TEXT[0] - wide(&target), TARGET_TEXT[1]));
    if let Some(recipe) = recipe {
        for [x, y] in &PLACES[INPUT + 1 + recipe.additives.len().min(ADDITIVES)..RESULT] {
            draws.push(picture(PICTURE, at([*x, *y, 16, 16]), [176, 64, 16, 16], 256));
        }
        let done = number(PROGRESS).unwrap_or(0) as f32 / number(DURATION).unwrap_or(1).max(1) as f32;
        let width = (ARROW[2] as f32 * done).round() as i32;
        if fit == Some(Fit::Success) && width > 0 {
            draws.push(picture(PICTURE, at([ARROW[0], ARROW[1], width, ARROW[3]]), [176, 0, width, ARROW[3]], 256));
        }
    }
    let (word, tip) = match (recipe, fit) {
        (None, _) => {
            let tip = Text::translate("tooltip.framedblocks.powered_saw.status.no_recipe", vec![]);
            (colored(text("status.no_recipe"), "#DD7700"), Some(vec![tip]))
        }
        (Some(recipe), Some(fit)) if fit != Fit::Success => {
            let mut lines = Vec::new();
            why(host, &saw, recipe, fit, &slots, &mut lines);
            (colored(text("status.no_match"), "#DD0000"), Some(lines))
        }
        _ => (colored(text("status.ready"), "#00DD00"), None),
    };
    let status = text("status");
    let area = [STATE[0] + wide(&status), STATE[1], wide(&word), LINE];
    draws.push(label(status.append(word), STATE[0], STATE[1]));
    let [energy, capacity] = [ENERGY, CAPACITY].map(|at| number(at).unwrap_or(0));
    let height = (energy as f32 / capacity.max(1) as f32 * POWER[3] as f32) as i32;
    if height > 0 {
        let empty = POWER[3] - height;
        draws.push(picture(PICTURE, at([POWER[0], POWER[1] + empty, POWER[2], height]), [176, 16 + empty, POWER[2], height], 256));
    }
    draws.push(label(Text::translate("title.framedblocks.powered_framing_saw", vec![]), 8, 6));
    draws.push(label(Text::translate("container.inventory", vec![]), 8, SIZE[1] - 94));
    let _ = event.draw.gui_paint(&draws);

    let place = |slot: usize| [left + PLACES[slot][0], top + PLACES[slot][1]];
    if let (None, Some(cube)) = (&slots[INPUT], cube(host)) {
        ghost(&mut *event.draw, &cube, place(INPUT));
    }
    if let Some(recipe) = recipe {
        ghost(&mut *event.draw, &recipe.result, [left + TARGET[0], top + TARGET[1]]);
        for slot in 0..recipe.additives.len().min(ADDITIVES) {
            if slots[slot + 1].is_none()
                && let Some(option) = option_now(host, recipe, slot)
            {
                ghost(&mut *event.draw, &option, place(slot + 1));
            }
        }
    }
    with(|shown| {
        shown.said = tip.map(|tip| (area, tip));
        shown.energy = [energy, capacity];
        shown.chosen = chosen;
    });
}

/// What it says where the mouse is.
pub fn after(host: &dyn ClientHost, event: &mut ScreenRenderPostEvent<'_>) {
    if event.screen.menu != Some(POWERED) || host.screen_hovered_stack().is_some() {
        return;
    }
    let mouse = mouse(event.screen);
    let lines = with(|shown| {
        if within(POWER, mouse) {
            let numbers = shown.energy.map(|number| Text::literal(number.to_string())).into();
            return vec![Text::translate("tooltip.framedblocks.powered_saw.energy", numbers)];
        }
        shown.said.as_ref().filter(|(area, _)| within(*area, mouse)).map(|(_, lines)| lines.clone()).unwrap_or_default()
    });
    if !lines.is_empty() {
        crate::saw_screen::tip(host, &mut *event.draw, &lines, event.screen.mouse);
    }
}

/// A click on the target chooses what the item on the mouse is, or nothing without one.
pub fn press(host: &dyn ClientHost, screen: &ScreenView<'_>) -> Flow {
    if screen.menu != Some(POWERED) || !within(TARGET, mouse(screen)) {
        return Flow::Continue;
    }
    if let Some(menu) = host.screen_menu() {
        choose(host, menu.carried(host).flatten().as_ref());
    }
    Flow::Cancel
}

/// `selectRecipe`: the one that makes `stack`, or none without one.
pub fn choose(host: &dyn ClientHost, stack: Option<&ItemStack>) {
    let saw = saw::saw(host, true);
    if stack.is_none_or(|stack| saw.value(stack.item()) != -1) {
        let recipe = stack.and_then(|stack| saw.making(stack.item()));
        if recipe != with(|shown| shown.chosen) {
            ask(host, recipe);
        }
    }
}

pub fn ask(host: &dyn ClientHost, recipe: Option<usize>) {
    if let Some(menu) = host.screen_menu() {
        with(|shown| shown.asked = Some((menu, recipe.map_or(-1, |at| at as i32))));
    }
}

/// What is made now.
#[cfg(feature = "jei")]
pub fn chosen() -> Option<usize> {
    with(|shown| shown.chosen)
}

pub fn frame(host: &mut dyn ClientHost) {
    if let Some((menu, button)) = with(|shown| shown.asked.take()) {
        menu.click_button(host, button);
    }
}
