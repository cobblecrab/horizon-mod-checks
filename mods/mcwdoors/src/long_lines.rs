//! What an item shows is broken into lines when it's too wide for the window, as NeoForge does
//! (`ClientHooks.gatherTooltipComponentsFromElements`). Horizon doesn't, and the garage doors have a line that long.
use mod_api::{ClientHost, RenderTooltipGatherComponentsEvent, TooltipElement};
use std::cell::Cell;

std::thread_local! {
    static MOUSE: Cell<i32> = const { Cell::new(0) };
}

/// Called by the mixin `tooltip_place`, just before Horizon asks what an item shows.
pub fn mouse(x: f32) {
    MOUSE.set(x as i32);
}

pub fn break_up(host: &dyn ClientHost, event: &mut RenderTooltipGatherComponentsEvent<'_>) {
    let widest = event.elements.iter().map(|one| match one {
        TooltipElement::Text(text, _) => host.text_width(text).unwrap_or(0),
        TooltipElement::Image(_) => 0,
    });
    if let Some(width) = room(MOUSE.get(), event.screen_width, widest.max().unwrap_or(0)) {
        event.max_width = width;
    }
}

/// How wide a line may be, when `widest` fits on neither side of the mouse.
fn room(mouse: i32, screen: i32, widest: i32) -> Option<i32> {
    if mouse + 12 + widest + 4 <= screen || mouse - 16 - widest >= 4 {
        return None;
    }
    Some(if mouse > screen / 2 {
        mouse - 12 - 8
    } else {
        screen - 16 - mouse
    })
}

#[cfg(test)]
mod tests {
    use super::room;

    #[test]
    fn only_what_fits_on_neither_side_is_broken_up() {
        assert_eq!(room(100, 427, 311), None); // up to the edge on the right
        assert_eq!(room(100, 427, 312), Some(311));
        assert_eq!(room(330, 427, 310), None); // up to the edge on the left
        assert_eq!(room(330, 427, 311), Some(310));
        assert_eq!(room(213, 427, 300), Some(198));
    }
}
