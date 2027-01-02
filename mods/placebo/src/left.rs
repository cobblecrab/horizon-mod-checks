//! `DrawsOnLeft`: a tooltip to the left of a window.
use mod_api::{ClientHost, Text, TextFormError};

/// The lines, and where the tooltip is asked for: Minecraft itself puts it 12 further to the right.
pub struct OnLeft {
    pub lines: Vec<Text>,
    pub x: i32,
}

fn split(host: &dyn ClientHost, lines: &[Text], width: i32) -> Result<Vec<Text>, TextFormError> {
    let mut all = Vec::new();
    for line in lines {
        all.extend(host.text_split(line, width)?);
    }
    Ok(all)
}

fn widest(host: &dyn ClientHost, lines: &[Text]) -> Result<i32, TextFormError> {
    lines.iter().try_fold(0, |widest, line| Ok(host.text_width(line)?.max(widest)))
}

/// Where it goes, and how wide it may be.
fn place(left: i32, widest: i32) -> (i32, i32) {
    match left - 16 - widest {
        ..0 => (-8, left - 6),
        x => (x, 9999),
    }
}

/// `left` is the left side of the window. Lines that don't fit next to it are broken. `None` without lines.
pub fn on_left(host: &dyn ClientHost, lines: &[Text], left: i32) -> Result<Option<OnLeft>, TextFormError> {
    if lines.is_empty() {
        return Ok(None);
    }
    let (x, width) = place(left, widest(host, lines)?);
    Ok(Some(OnLeft { lines: split(host, lines, width)?, x }))
}

/// The same, with lines of `width` at most.
pub fn on_left_within(host: &dyn ClientHost, lines: &[Text], left: i32, width: i32) -> Result<Option<OnLeft>, TextFormError> {
    if lines.is_empty() {
        return Ok(None);
    }
    let lines = split(host, lines, width)?;
    Ok(Some(OnLeft { x: left - 16 - widest(host, &lines)?, lines }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn next_to_the_window_or_against_the_edge() {
        assert_eq!(place(150, 100), (34, 9999));
        assert_eq!(place(116, 100), (0, 9999));
        assert_eq!(place(115, 100), (-8, 109));
    }
}
