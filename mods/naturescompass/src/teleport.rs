//! Going to the biome that was found (`TeleportPacket`, `PlayerUtils`). Mostly from our own Explorer's Compass (960291d7).
use crate::{ID, carried, ground, parts, settings};
use mod_api::{
    BlockKey, ConsoleLevel, HostBlockStates, Identifier, ItemKey, PermissionNode, PermissionValue, PermissionValueType, PlayerRef,
    ServerHost,
};

/// `TELEPORT_PERMISSION`, which nobody has until a mod for permissions gives it.
pub fn permission() -> PermissionNode {
    PermissionNode::new("naturescompass.teleport", PermissionValueType::Boolean)
}

/// `canTeleport`.
pub fn may(host: &mut dyn ServerHost, player: PlayerRef) -> bool {
    let Some(level) = player.level(host) else { return false };
    let rights = ground::rights(host, level, player.uuid());
    let given = |host: &mut dyn ServerHost| host.permission_query(&permission(), player.uuid(), &[]);
    rights.cheats || rights.operator || given(host) == Ok(PermissionValue::Boolean(true))
}

/// `TeleportPacket.handle`.
pub fn go(host: &mut dyn ServerHost, player: PlayerRef, compass: ItemKey) {
    let Some((_, stack)) = carried::held(host, player.uuid(), compass) else { return };
    let Some(level) = player.level(host) else { return };
    if !settings::common().allow_teleport || !may(host, player) {
        let name = player.name(host).unwrap_or_default();
        let line = format!("Player {name} tried to teleport but does not have permission.");
        let _ = host.messages().console_log(ID, ConsoleLevel::Warn, &line);
        return;
    }
    if parts::state(&stack) != Some(parts::FOUND) {
        return;
    }
    let [x, z] = [parts::FOUND_X, parts::FOUND_Z].map(|at| parts::number(&stack, &at));
    // Asking for a block there makes the ground in Java, if nobody was there yet.
    if level.block_state(host, [x, 64, z]).is_none() {
        level.load_chunk(host, [x >> 4, z >> 4]);
    }
    let height = level.height(host).unwrap_or((-64, 384));
    let fire: Vec<BlockKey> = Identifier::parse("minecraft:fire")
        .ok()
        .and_then(|fire| host.tags().key(&fire))
        .and_then(|tag| host.tags().blocks(tag))
        .unwrap_or_default();
    // `isFree` also asks for liquids. The game's own can all be replaced too.
    let free = |y: i32| {
        // Above and below the world there is only air.
        let Some(state) = level.block_state(host, [x, y, z]).filter(|_| inside(height, y)) else { return true };
        let states = host.block_states();
        states.is_air(state) == Some(true) || fire.contains(&state.block()) || states.replaceable(state) == Some(true)
    };
    let y = landing(level.sea_level(host).unwrap_or(63), height, free);
    let entity = player.entity();
    let rotation = entity.rotation(host);
    entity.stop_riding(host);
    entity.teleport_to(host, [x, y, z].map(f64::from), rotation);
}

fn inside((bottom, height): (i32, i32), y: i32) -> bool {
    (bottom..bottom + height).contains(&y)
}
/// `findValidTeleportHeight`: from sea level up and down at once, to the first place with room to stand.
fn landing(sea: i32, height: (i32, i32), free: impl Fn(i32) -> bool) -> i32 {
    let valid = |y: i32| free(y) && free(y + 1) && !free(y - 1);
    let (mut up, mut down) = (sea, sea);
    while (inside(height, up) || inside(height, down)) && !(valid(up) || valid(down)) {
        up += 1;
        down -= 1;
    }
    if valid(up) {
        up
    } else if valid(down) {
        down
    } else {
        256
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_player_lands_where_there_is_room_to_stand() {
        let world = (-64, 384);
        let ground = |solid: &'static [std::ops::Range<i32>]| move |y: i32| !solid.iter().any(|solid| solid.contains(&y));
        // Hills, a hole in the ground, and the bottom of the sea.
        assert_eq!(landing(63, world, ground(&[-64..0, 0..80])), 80);
        assert_eq!(landing(63, world, ground(&[-64..0, 0..40])), 40);
        // As far up as down: up comes first.
        assert_eq!(landing(63, world, ground(&[-64..60, 65..66])), 66);
        // A gap one block high is no room.
        assert_eq!(landing(63, world, ground(&[-64..64, 65..70])), 70);
        // The ceiling of the Nether, and nothing at all.
        assert_eq!(landing(32, (0, 256), ground(&[0..9, 9..256])), 256);
        assert_eq!(landing(0, (0, 256), ground(&[])), 256);
    }
}
