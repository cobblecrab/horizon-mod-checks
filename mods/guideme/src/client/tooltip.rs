//! What stands beside the mouse. `DocumentScreen.renderTooltip` for what is on the page, and the game's own way for the
//! buttons.
use super::brush::{Brush, WHITE};
use super::frame::{Cuts, PARTS};
use super::paint::{self, Around};
use crate::layout::Context;
use crate::layout::rect::{Rect, Size};
use crate::layout::tree::Tooltip;
use mod_api::{ClientHost, ItemResource, ItemStack, Text, TooltipElement};

/// How wide the text of a button's tooltip can get.
const LINE: i32 = 170;

/// A line and its color, which the game keeps apart.
type Line = (Text, u32);

fn plain(lines: Vec<Text>) -> Vec<Line> {
    lines.into_iter().map(|line| (line, WHITE)).collect()
}

/// `getTooltipFromItem`.
fn item_lines(host: &dyn ClientHost, stack: &ItemStack) -> Vec<Line> {
    let advanced = host.gui_options().advanced_item_tooltips;
    let lines = ItemResource::of(stack).tooltip(host, advanced, false);
    let lines = lines.unwrap_or_default().into_iter();
    lines
        .filter_map(|line| match line {
            // The game keeps blue where red is here.
            TooltipElement::Text(text, color) => {
                let [red, green, blue, alpha] = color.to_le_bytes();
                Some((text, u32::from_be_bytes([alpha, red, green, blue])))
            }
            TooltipElement::Image(_) => None,
        })
        .collect()
}

/// `extractTooltipBackground`.
fn background(brush: &mut Brush<'_>, frame: &[Cuts; 2], [x, y]: [i32; 2], size: Size) {
    let place = Rect::new(x - 12, y - 12, size.w + 24, size.h + 24);
    for (sprite, cuts) in PARTS.into_iter().zip(frame) {
        brush.pieces(sprite, &cuts.pieces(place));
    }
}

fn text(brush: &mut Brush<'_>, lines: Vec<Line>, [x, y]: [i32; 2]) {
    let mut line_y = y;
    for (index, (line, color)) in lines.into_iter().enumerate() {
        brush.line(line, [x, line_y], color, true);
        line_y += if index == 0 { 12 } else { 10 };
    }
}

fn text_size(host: &dyn ClientHost, lines: &[Line]) -> Size {
    let widths = lines
        .iter()
        .map(|(line, _)| host.text_width(line).unwrap_or_default());
    Size {
        w: widths.max().unwrap_or(0).max(0),
        h: lines.len() as i32 * 10 - if lines.len() == 1 { 2 } else { 0 },
    }
}

/// Where the tooltip of something on the page stands.
fn beside_mouse(mouse: [i32; 2], size: Size, screen: [i32; 2]) -> [i32; 2] {
    let [mut x, mut y] = [mouse[0] + 12, mouse[1] - 12];
    if x + size.w > screen[0] {
        x -= 28 + size.w;
    }
    if y + size.h + 6 > screen[1] {
        y = screen[1] - size.h - 6;
    }
    [x, y]
}

/// Draws the tooltip of something on the page. `icon` is whether an item stands beside its lines.
pub fn paint(
    tooltip: &Tooltip,
    icon: bool,
    brush: &mut Brush<'_>,
    around: &Around<'_>,
    mouse: [i32; 2],
    screen: [i32; 2],
) {
    let (lines, stack) = match tooltip {
        Tooltip::Lines(lines) => (plain(lines.clone()), None),
        Tooltip::Item(stack) => (item_lines(around.host, stack), icon.then_some(stack)),
        Tooltip::Content(content, id) => {
            // It never holds itself, so nothing else has it now.
            let Ok(mut content) = content.try_lock() else {
                return;
            };
            let mut context = Context::new(around.metrics);
            let bounds = content.lay_out(&mut context, *id, [0, 0], screen[0] / 2);
            let size = Size {
                h: bounds.h - 2,
                ..bounds.size()
            };
            let [x, y] = beside_mouse(mouse, size, screen);
            background(brush, around.frame, [x, y], size);
            brush.shift(x, y);
            paint::block(&content, *id, brush, around);
            brush.back();
            return;
        }
    };
    if lines.is_empty() {
        return;
    }
    let mut size = text_size(around.host, &lines);
    if stack.is_some() {
        size.w += 18;
        size.h = size.h.max(18);
    }
    let [x, y] = beside_mouse(mouse, size, screen);
    background(brush, around.frame, [x, y], size);
    if let Some(stack) = stack {
        text(brush, lines, [x + 18, y]);
        brush.item_alone(stack, [x, y]);
    } else {
        text(brush, lines, [x, y]);
    }
}

/// `MenuTooltipPositioner`: below or above a button, near the mouse.
fn near_button(mouse: [i32; 2], button: Rect, size: Size, screen: [i32; 2]) -> [i32; 2] {
    let mut x = mouse[0] + 12;
    if x + size.w > screen[0] - 5 {
        x = (mouse[0] - 12 - size.w).max(9);
    }
    let away = |y: i32, edge: i32, high: i32| {
        let far = (y - edge).abs().min(high);
        let share = far as f32 / high as f32;
        let from = (high - 3) as f32;
        (from + share * (5.0 - from) + 0.5).floor() as i32
    };
    let y = mouse[1] + 3;
    let high = size.h + 6;
    let lowest = button.bottom() + 3 + away(0, 0, button.h);
    if lowest + high <= screen[1] - 5 {
        [x, y + away(y, button.y, button.h)]
    } else {
        [x, y - (high + away(y, button.bottom(), button.h))]
    }
}

/// `BelowOrAboveWidgetTooltipPositioner`, for a button the keyboard is on.
fn under_button(button: Rect, size: Size, screen: [i32; 2]) -> [i32; 2] {
    let (mut x, mut y) = (button.x + 3, button.bottom() + 4);
    if y + size.h + 3 > screen[1] {
        y = button.y - size.h - 4;
    }
    if x + size.w > screen[0] {
        x = (button.right() - size.w - 3).max(4);
    }
    [x, y]
}

/// The tooltip of a button. Without a mouse the keyboard is on it.
pub fn button(
    label: &Text,
    around: &Around<'_>,
    brush: &mut Brush<'_>,
    button: Rect,
    mouse: Option<[i32; 2]>,
    screen: [i32; 2],
) {
    let host = around.host;
    let lines = plain(host.text_split(label, LINE).unwrap_or_default());
    if lines.is_empty() {
        return;
    }
    let size = text_size(host, &lines);
    let at = match mouse {
        Some(mouse) => near_button(mouse, button, size, screen),
        None => under_button(button, size, screen),
    };
    background(brush, around.frame, at, size);
    text(brush, lines, at);
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: [i32; 2] = [400, 300];
    const SIZE: Size = Size { w: 50, h: 8 };

    #[test]
    fn a_tooltip_stays_on_the_screen() {
        assert_eq!(beside_mouse([100, 100], SIZE, SCREEN), [112, 88]);
        assert_eq!(beside_mouse([345, 100], SIZE, SCREEN), [279, 88]);
        assert_eq!(beside_mouse([100, 299], SIZE, SCREEN), [112, 286]);
    }

    #[test]
    fn a_buttons_tooltip_stands_where_the_game_puts_it() {
        let top = Rect::new(380, 2, 16, 16);
        assert_eq!(near_button([385, 10], top, SIZE, SCREEN), [323, 21]);
        let bottom = Rect::new(100, 280, 16, 16);
        assert_eq!(near_button([105, 285], bottom, SIZE, SCREEN), [117, 265]);
        assert_eq!(under_button(top, SIZE, SCREEN), [343, 22]);
        assert_eq!(under_button(bottom, SIZE, SCREEN), [103, 268]);
    }
}
