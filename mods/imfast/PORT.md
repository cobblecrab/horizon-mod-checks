# Port: imfast

- Original: imfast 1.0.3, NeoForge 26.1.2, https://modrinth.com/mod/im-fast
- Licence: MIT / MIT, one file LGPL-3.0 -> publishable (this pack stays private)
- Horizon pin: fbf1ec3bd1fa6b7749fb4e9c66f58f94a2e6c5b6
- Shape: native route (one hook, seven mixins, two modules)
- Scope of this version: everything the original does.

## Parts list

Every file of the original, at the commit in `MOD.md`.

| Part | In the original | Covered by |
|---|---|---|
| A player's speed limit of 100 | `VelocityMixin`, `imfast_PlayerMaxSpeed` | B1 |
| A gliding player's speed limit of 300 | `VelocityMixin`, `imfast_ElytraMaxSpeed` | B2 |
| A vehicle's speed limit of 100 | `VelocityMixin`, `imfast_VehicleMaxSpeed` | B4 |
| A player's "moved wrongly" of 0.0625 | `VelocityMixin`, `imfast_MovedWrong` | B3, B9 |
| A vehicle's "moved wrongly" of 0.0625 | `VelocityMixin`, `imfast_VehicleMovedWrong` | B5 |
| The mod's main class | `imfast` | empty in the original |
| English text | `lang/en_us.json` | the same file. Left from a template, nothing shows it |

## Behaviour

Evidence: `observed:` `data:` `docs:` `author:` `vanilla:` `assumed:`.
Status: `todo`, `coded` (written, nothing shows the game calls it), `done` (a test fires its hook, or it was played),
`adapted` (differs from the original, or may), `blocked` (Horizon lacks something), `dropped` (left out on purpose).
Proof: `rule:test_name`, `host:test_name`, `played:BUILD what was seen`.

"played:fbf1ec3" is what the test of `tools/twin/scripts/imfast/` or `play.py` played on the build of the pin. Where it says 0342a42, it was
only played on the build before it.

"Beside Java" means `tools/imfast/play.py`: the same moves on a server with the original, a plain Java server, one with ours and a plain
Horizon server.

| ID | Behaviour | Evidence | Horizon home | Proof | Status |
|---|---|---|---|---|---|
| B1 | A player on foot or flying isn't put back for speed, in every game mode, up to the edge of the world | observed: original source; docs: Modrinth page | mixin `no_speed_limit` | played:fbf1ec3 beside Java, steps of 1 to 40,000,000 blocks and several in one tick, the same places. In both real windows on a server: speed 5 on foot and flying, spectator, after dying and in the End, never put back; without the mod 14 and 15 times | done |
| B2 | The same while gliding | observed: original source | mixin `no_speed_limit` | played:fbf1ec3 beside Java, steps of 9 to 50 blocks, the same places. In both real windows with rockets, and a dive of 22 blocks a tick. That dive isn't put back without the mod either | done |
| B3 | A player who ends up elsewhere than the server worked out stays there, as long as the place is free. So also on the other side of a wall | observed: original source | hook `player_move_check` | rule:only_moved_wrongly_stands played:fbf1ec3 beside Java, 63 moves through and into walls, floors, panes, boats and shulkers, the same places. With regions on the situations of `twin.toml`, and all 63 on 0342a42 | done |
| B4 | What a player steers isn't put back for speed | observed: original source | module `vehicles`, mixin `vehicle_move` | played:fbf1ec3 beside Java, oak boat, bamboo raft, horse, camel, pig, strider and happy ghast, steps of 0.5 to 45 blocks. Boat and horse up to 40,000,000. In both real windows: a horse of speed 5, a boat on blue ice, a strider over lava, never put back | done |
| B5 | What a player steers may end up on the other side of a wall | observed: original source | module `vehicles`, mixin `vehicle_move` | played:fbf1ec3 beside Java, the same seven, the same places | done |
| B6 | What the original leaves alone stays: a player or vehicle that ends in something it didn't touch before is put back, also when it was stuck a little already. For a vehicle that is a block, a boat, a shulker or a happy ghast that stands still, and for a boat also a minecart, an animal or a player. Lava counts for a strider that was above it. Powder snow never counts, also not for what fell far. A second passenger can't steer | vanilla: `isEntityCollidingWithAnythingNew`, `canVehicleCollide`; observed: original source | for players not changed; for vehicles `touches_anything_new` in module `vehicles`, because Horizon's own check there looks at less | played:fbf1ec3 beside Java, 21 situations in `tools/twin/scripts/imfast/twin.toml`, with regions off and on, the same places. Not played: a horse into a happy ghast that stands still. The moves of `play.py` too, as many times put back, and the second seat with two real players. In both real windows: a boat into a cow, a horse at a wall | done |
| B7 | The game rules `player_movement_check` and `elytra_movement_check` keep their value, and with the mod both values do the same | observed: original source | mixin `no_speed_limit` works after the rules are read | played:fbf1ec3 beside Java, both on and both off. Both keep their value in both real windows | done |
| B8 | "moved too quickly!" and "moved wrongly!" no longer appear in the server's log | observed: original source | all of the above | played:fbf1ec3 beside Java, counted for every move. No such line in both real windows | done |
| B9 | The owner of a single-player world is freed from "moved wrongly" too. Java never checks their speed | vanilla: `isSingleplayerOwner`; observed: original source | module `owner`, mixins `owner_before`, `owner_after`, `owner_rest`, `owner_rest_after` | rule:what_is_lent_is_given_back rule:a_pushs_own_ticks_stay_as_they_are played:fbf1ec3. On 0342a42 a throwaway build that took a server's player for the owner did the same as Java in all 63 moves and 4 after a wind charge. In a real single-player world beside Java: on foot, falling, a wind charge, boat, horse, ladder, water, bed, the End and back, dying, ten saves while walking, the same. A move that Java calls wrong can't be made by hand there | coded |
| B10 | A step of more than 10 blocks counts in the statistics, such as Distance Flown | vanilla: `checkMovementStatistics` | mixin `long_moves_count` | played:fbf1ec3 beside Java, walking, flying and gliding, the same numbers | done |
| B11 | Only the server needs the mod | docs: Modrinth page | `side = "server"` | host:players_do_not_need_the_mod played:fbf1ec3 test players without it | done |
| B12 | What lies on the way of one long step does its work: fire and lava burn, portals take you along, tripwires go off, a far cactus hurts. Horizon only looks where the player lands, also without this mod. Allowed by the pack owner (map, D106) | vanilla: `checkInsideBlocks`; observed: played in Java 26.1.2 | not changed | played:fbf1ec3 beside Java, 13 kinds of blocks. Different: fire, soul fire, lava, tripwire, the End portal, the Nether portal in creative mode only, and a cactus 20 blocks on. The same: the Nether portal in survival, cobweb, berry bush, powder snow, water, bubble column, pressure plate | adapted |

## Libraries

None.

## API gaps

| Rows | What is missing | Counterpart in NeoForge or Fabric | Request |
|---|---|---|---|
| B4, B5 | A hook for the checks of a vehicle's move, as `player_move_check` is for a player's | none; the original uses a mixin too | not asked: the pack is private |
| B9 | `player_move_check` isn't asked about the owner of a single-player world | none | not asked |

## Speed and threads

The mod takes checks away. The one it repairs, whether a vehicle ends in something new, looks once at the blocks where it lands,
where Horizon looks at two places, and at the entities there, as Java does. The hook runs only for a move that Horizon was about to refuse. Nothing is kept between
ticks, and regions share nothing. Not measured.

## Debt

| What | What goes wrong if nobody returns to it |
|---|---|
| Only one Horizon build fits | The build must be kept, or the mixins checked again on the next one |
| `src/vehicles.rs` is a copy of a whole function of Horizon | What a later Horizon repairs in that function is missing in ours. `tools/imfast/same_as_horizon.py` says when it changed |
