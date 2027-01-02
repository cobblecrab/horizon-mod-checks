//! A command with signed words in it, such as `/msg`, without the signatures.

const SIGNATURE: usize = 256;

/// Takes the signatures out of the packet's bytes: the command, the time, a number, the signatures by name, and what
/// the player saw last. None when there are none, or when the bytes aren't such a packet.
pub fn without_signatures(body: &[u8]) -> Option<Vec<u8>> {
    let mut at = 0;
    let command = varint(body, &mut at)?;
    at = at.checked_add(command)?.checked_add(16)?;
    let start = at;
    let count = varint(body, &mut at)?;
    if count == 0 {
        return None;
    }
    for _ in 0..count {
        let name = varint(body, &mut at)?;
        at = at.checked_add(name)?.checked_add(SIGNATURE)?;
        if at > body.len() {
            return None;
        }
    }
    let mut unsigned = body[..start].to_vec();
    unsigned.push(0);
    unsigned.extend_from_slice(&body[at..]);
    Some(unsigned)
}

fn varint(body: &[u8], at: &mut usize) -> Option<usize> {
    let mut value = 0u32;
    for shift in [0, 7, 14, 21, 28] {
        let byte = *body.get(*at)?;
        *at += 1;
        value |= u32::from(byte & 0x7f) << shift;
        if byte & 0x80 == 0 {
            return Some(value as usize);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn packet(command: &str, signed: &[&str]) -> Vec<u8> {
        let mut body = vec![command.len() as u8 | 0x80, (command.len() >> 7) as u8];
        body.extend_from_slice(command.as_bytes());
        body.extend_from_slice(&[7; 16]);
        body.push(signed.len() as u8);
        for name in signed {
            body.push(name.len() as u8);
            body.extend_from_slice(name.as_bytes());
            body.extend_from_slice(&[9; SIGNATURE]);
        }
        body.extend_from_slice(&[3, 1, 2, 3, 4]);
        body
    }

    #[test]
    fn a_command_keeps_everything_but_its_signatures() {
        let command = "msg Anna ".to_owned() + &"hé".repeat(60);
        for signed in [&["message"][..], &["targets", "message"]] {
            assert_eq!(without_signatures(&packet(&command, signed)), Some(packet(&command, &[])));
        }
        assert_eq!(without_signatures(&packet(&command, &[])), None);
    }

    #[test]
    fn bytes_that_are_cut_off_are_left_alone() {
        let whole = packet("me waves", &["action"]);
        for end in 0..whole.len() - 5 {
            assert_eq!(without_signatures(&whole[..end]), None, "{end}");
        }
    }
}
