//! `AutoPlayingSoundKeyframeHandler`: plays the sounds that an animation file names, without anything else from the mod.
use crate::animation::SoundMarker;
use crate::controller::MarkerEvent;
use crate::render_state::tickets;
use crate::resources::{Id, once};
use crate::said::say;
use mod_api::{BlockEntityDrawContext, SoundPlay, SoundSource};
use std::cell::RefCell;

thread_local! {
    /// A controller can't reach the game, so they wait until the drawing goes on.
    static WAITING: RefCell<Vec<SoundPlay>> = const { RefCell::new(Vec::new()) };
}

/// For `AnimationController::on_sound`. The file says `sound`, `sound|volume` or `sound|volume|pitch`. Only for blocks, mobs and other
/// entities: an item has no place, so there it only writes that in the log.
pub fn auto_play(event: &MarkerEvent<SoundMarker>) {
    let text = &event.marker.sound;
    let Some((sound, volume, pitch)) = read(text) else {
        once(format!("Can't read the sound \"{text}\" of an animation, so it isn't played. The original stops the game here"));
        return;
    };
    let Some(place) = event.state.get(&tickets::POSITION) else {
        say!("Found sound keyframe handler, but AnimationState had no position data for animatable: {}", event.controller.name());
        return;
    };
    // The original wants "Blocks" for blocks and "Hostile Creatures" for monsters, but asks it the wrong way round. So all are this.
    let sound = SoundPlay::at(&sound.to_string(), SoundSource::Neutral, *place).with_volume(volume).with_pitch(pitch);
    WAITING.with_borrow_mut(|waiting| waiting.push(sound));
}

/// `None` for what stops the original.
fn read(text: &str) -> Option<(Id, f32, f32)> {
    // Java's `split` forgets empty parts at the end.
    let mut parts: Vec<&str> = text.split('|').collect();
    while parts.len() > 1 && parts.last() == Some(&"") {
        parts.pop();
    }
    let number = |at: usize| parts.get(at).map_or(Some(1.0), |text| float(text));
    Some((Id::parse(parts[0])?, number(1)?, number(2)?))
}

/// `Float.parseFloat`, but for numbers with sixteen digits (`0x1p3`), which nobody writes here.
fn float(text: &str) -> Option<f32> {
    let text = text.trim_matches(|c| c <= ' ');
    let digits = text.trim_start_matches(['+', '-']);
    if matches!(digits, "NaN" | "Infinity") {
        return text.parse().ok();
    }
    let text = text.strip_suffix(['f', 'F', 'd', 'D']).unwrap_or(text);
    // Rust also reads words such as `inf`.
    text.chars().all(|c| c.is_ascii_digit() || "+-.eE".contains(c)).then(|| text.parse().ok())?
}

pub(crate) fn play_waiting(draw: &mut dyn BlockEntityDrawContext) {
    let sounds = WAITING.take();
    if !sounds.is_empty() {
        crate::faces::with_host(draw, move |host| {
            for sound in &sounds {
                host.play_local_sound(sound, 0);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sound_is_read_as_in_java() {
        let id = |text: &str| Id::parse(text).unwrap();
        assert_eq!(read("block.anvil.land"), Some((id("minecraft:block.anvil.land"), 1.0, 1.0)));
        assert_eq!(read("a:b|0.5"), Some((id("a:b"), 0.5, 1.0)));
        assert_eq!(read("a:b|.5f| 2 |more"), Some((id("a:b"), 0.5, 2.0)));
        assert_eq!(read("a:b||"), Some((id("a:b"), 1.0, 1.0)));
        for wrong in ["A:b", "a:b|loud", "a:b||2", "a b"] {
            assert_eq!(read(wrong), None, "{wrong}");
        }
    }
}
