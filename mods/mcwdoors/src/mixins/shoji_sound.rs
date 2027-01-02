// The sliding and the stable doors' own sound, played as a sound of a block. Horizon would choose the volume slider by the
// sound's name, and doesn't know this one.
fn shoji_sound(game: &mut Game<'_>) {
    const SHOJI: &str = "mcwdoors:block.shoji";
    if !game.level_events.iter().any(|event| matches!(event, LevelEvent::Sound { sound, .. } if &**sound == SHOJI)) {
        return;
    }
    let (ours, others) = ::std::mem::take(&mut game.level_events)
        .into_iter()
        .partition(|event| matches!(event, LevelEvent::Sound { sound, .. } if &**sound == SHOJI));
    game.level_events = others;
    let ours: ::std::vec::Vec<LevelEvent> = ours;
    for event in ours {
        if let LevelEvent::Sound { pos, volume, pitch, .. } = event {
            let at = [f64::from(pos.x) + 0.5, f64::from(pos.y) + 0.5, f64::from(pos.z) + 0.5];
            game.audio.play_on(::mod_api::SoundSource::Blocks.index(), SHOJI, Some(at), volume, pitch);
        }
    }
}
