//! NeoForge cuts the lines of a tooltip that would stick out of the window (`ClientHooks.gatherTooltipComponents`). The game itself doesn't.
use mod_api::{ClientHost, ItemTooltipEvent, Text};

/// How wide the lines may be when the widest of them is `longest`; `None` when they all fit.
fn room(mouse: i32, screen: i32, longest: i32) -> Option<i32> {
    if mouse + 12 + longest + 4 <= screen || mouse - 16 - longest >= 4 {
        return None;
    }
    Some(if mouse > screen / 2 { mouse - 12 - 8 } else { screen - 16 - mouse })
}

fn cut<T: Clone>(host: &dyn ClientHost, lines: &[(Text, T)], mouse: f32, screen: i32) -> Option<Vec<(Text, T)>> {
    let longest = lines.iter().filter_map(|(line, _)| host.text_width(line).ok()).max()?;
    let room = room(mouse as i32, screen, longest)?;
    let pieces = lines.iter().flat_map(|(line, more)| {
        let cut = host.text_split(line, room).ok().filter(|cut| !cut.is_empty()).unwrap_or_else(|| vec![line.clone()]);
        cut.into_iter().map(|line| (line, more.clone()))
    });
    Some(pieces.collect())
}

pub fn lines(host: &dyn ClientHost, lines: &[Text], mouse: f32, screen: i32) -> Vec<Text> {
    let with: Vec<_> = lines.iter().map(|line| (line.clone(), ())).collect();
    cut(host, &with, mouse, screen).unwrap_or(with).into_iter().map(|(line, ())| line).collect()
}

thread_local! {
    /// While the saw's window asks for the lines of an item: it cuts them itself, together with its own.
    static UNCUT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Whatever `asks` gets has its lines whole.
pub fn uncut<T>(asks: impl FnOnce() -> T) -> T {
    UNCUT.set(true);
    let got = asks();
    UNCUT.set(false);
    got
}

/// One of the mod's own items, once everything has said something about it.
pub fn item(host: &dyn ClientHost, event: &mut ItemTooltipEvent<'_>) {
    if UNCUT.get() {
        return;
    }
    let id = event.stack.item().id(host);
    let (Some([wide, _]), Some(scale)) = (host.window_size(), host.gui_scale().filter(|scale| *scale > 0)) else { return };
    if !id.to_string().starts_with("framedblocks:") {
        return;
    }
    if let Some(cut) = cut(host, event.lines, host.cursor()[0], wide.div_ceil(scale) as i32) {
        *event.lines = cut;
    }
}

#[cfg(test)]
mod tests {
    use super::room;

    #[test]
    fn lines_are_cut_only_when_neither_side_has_room() {
        assert_eq!(room(100, 427, 311), None);
        assert_eq!(room(100, 427, 312), Some(311));
        assert_eq!(room(300, 427, 280), None);
        assert_eq!(room(300, 427, 281), Some(280));
        // Not past the middle: the right side.
        assert_eq!(room(213, 427, 400), Some(198));
    }
}
