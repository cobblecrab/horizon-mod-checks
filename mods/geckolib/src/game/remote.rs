//! What only the game's connection to the world knows.
use crate::game::Game;

/// The numbers of everything the player's game knows of: `ClientLevel.entitiesForRendering`.
pub fn everything(game: &Game<'_>) -> Vec<u32> {
    let Some(remote) = game.remote.as_ref() else { return Vec::new() };
    remote.entities.keys().map(|id| *id as u32).chain([remote.entity_id as u32]).collect()
}

/// Whether the player has a cape, also when it's switched off in the options: `ClientUtil.clientPlayerHasCape`.

pub fn own_cape(game: &Game<'_>) -> bool {
    if game.player_model.as_ref().is_some_and(|m| m.cape.is_some()) {
        return true;
    }
    // A recording that is played back shows what was recorded.
    let replay = game.replay.standalone;
    let Some(remote) = game.remote.as_ref() else { return false };
    let has = |textures: &horizon_client::skins::Textures| horizon_client::skins::cape(textures).is_some();
    let sent = remote.skin_textures.get(&remote.profile).is_some_and(|stored| has(&stored.textures));
    let account = !replay && matches!(&remote.own_profile, super::super::OwnProfile::Done(Some(own)) if has(own));
    sent || account || (!replay && horizon_client::skins::offline_cape().is_some())
}
