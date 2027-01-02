//! Whether other blocks take a block for a solid one, in Horizon's own list of all blocks.

/// Takes the mark "solid" off the block state `state` in the text of `block-behaviours.json`. No byte is added or taken
/// away. `Some(false)` when it wasn't there, None when the list has no such state.
pub fn unset(list: &mut [u8], state: usize) -> Option<bool> {
    const STATES: &[u8] = b"\"states\":[";
    let start = list.windows(STATES.len()).position(|it| it == STATES)? + STATES.len();
    let (mut depth, mut quoted, mut escaped) = (0, false, false);
    let (mut row, mut comma) = (0, 0);
    for at in start..list.len() {
        let byte = list[at];
        if quoted {
            (quoted, escaped) = (escaped || byte != b'"', !escaped && byte == b'\\');
            continue;
        }
        match byte {
            b'"' => quoted = true,
            b'[' | b'{' => depth += 1,
            b']' | b'}' if depth == 0 => return None,
            b']' | b'}' => depth -= 1,
            b',' if depth == 0 => (row, comma) = (row + 1, 0),
            // A row is which sides hold something up, then the marks as one number, of which "solid" is the 1.
            b',' if depth == 1 && row == state => {
                comma += 1;
                if comma == 2 {
                    let last = list[..at].iter_mut().rfind(|it| !it.is_ascii_whitespace())?;
                    return last.is_ascii_digit().then(|| {
                        let solid = (*last - b'0') % 2 == 1;
                        *last -= u8::from(solid);
                        solid
                    });
                }
            }
            _ => {}
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIST: &str = r#"{"blocks":[{"name":"a"}],"states":[[0,34,0,"],\"["],[262143,5,[1,2],"HARP"],[7,19,0]],"more":[[1,1,1]]}"#;

    #[test]
    fn only_the_table_stops_being_solid() {
        let told = |state| {
            let mut list = LIST.as_bytes().to_vec();
            let answer = unset(&mut list, state);
            (answer, String::from_utf8(list).unwrap())
        };
        assert_eq!(told(0), (Some(false), LIST.into()));
        assert_eq!(told(1), (Some(true), LIST.replace("262143,5", "262143,4")));
        assert_eq!(told(2), (Some(true), LIST.replace("7,19", "7,18")));
        assert_eq!(told(3), (None, LIST.into()));
    }
}
