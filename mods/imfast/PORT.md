# Port: imfast

- Original: imfast 1.0.3, NeoForge 26.1.2, https://modrinth.com/mod/im-fast
- Licence: MIT / MIT, one file LGPL-3.0 -> publishable (this pack stays private)
- Horizon pin: 0342a42bd8279d6d5ba4b06ef6f3271b797f5667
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
| English text | `lang/en_us.json` | not carried over: left from a template, nothing shows it |

## Behaviour

Evidence: `observed:` `data:` `docs:` `author:` `vanilla:` `assumed:`.
Status: `todo`, `coded` (written, nothing shows the game calls it), `done` (a test fires its hook, or it was played),
`adapted` (differs from the original, or may), `blocked` (Horizon lacks something), `dropped` (left out on purpose).
Proof: `rule:test_name`, `host:test_name`, `played:BUILD what was seen`.

"Beside Java" means `tools/imfast/play.py`: the same moves on a server with the original, a plain Java server, one with ours and a plain
Horizon server.

| ID | Behaviour | Evidence | Horizon home | Proof | Status |
|---|---|---|---|---|---|
| B1 | A player on foot or flying isn't put back for speed, in every game mode, up to the edge of the world | observed: original source; docs: Modrinth page | mixin `no_speed_limit` | played:0342a42 beside Java, steps of 1 to 40,000,000 blocks and several in one tick, the same places | done |
| B2 | The same while gliding | observed: original source | mixin `no_speed_limit` | played:0342a42 beside Java, steps of 9 to 50 blocks, the same places | done |
| B3 | A player who ends up elsewhere than the server worked out stays there, as long as the place is free. So also on the other side of a wall | observed: original source | hook `player_move_check` | rule:only_moved_wrongly_stands played:0342a42 beside Java, 63 moves through and into walls, floors, panes, boats and shulkers, with regions off and on, the same places | done |
| B4 | What a player steers isn't put back for speed | observed: original source | module `vehicles`, mixin `vehicle_move` | played:0342a42 beside Java, oak boat, bamboo raft, horse, camel, pig, strider and happy ghast, steps of 0.5 to 45 blocks. Boat and horse up to 40,000,000 | done |
| B5 | What a player steers may end up on the other side of a wall | observed: original source | module `vehicles`, mixin `vehicle_move` | played:0342a42 beside Java, the same seven, the same places | done |
| B6 | What the original leaves alone stays: a player or vehicle that ends inside a new block is put back, and a second passenger can't steer | vanilla: `isEntityCollidingWithAnythingNew`; observed: original source | not changed | played:0342a42 beside Java, the same places and as many times put back; the second seat with two real players, in `tools/twin/scripts/imfast/twin.toml` | done |
| B7 | The game rules `player_movement_check` and `elytra_movement_check` keep their value, and with the mod both values do the same | observed: original source | mixin `no_speed_limit` works after the rules are read | played:0342a42 beside Java, both on and both off | done |
| B8 | "moved too quickly!" and "moved wrongly!" no longer appear in the server's log | observed: original source | all of the above | played:0342a42 beside Java, counted for every move | done |
| B9 | The owner of a single-player world is freed from "moved wrongly" too. Java never checks their speed | vanilla: `isSingleplayerOwner`; observed: original source | module `owner`, mixins `owner_before`, `owner_after`, `owner_rest`, `owner_rest_after` | rule:what_is_lent_is_given_back rule:a_pushs_own_ticks_stay_as_they_are. A throwaway build that took a server's player for the owner did the same as Java in all 63 moves and 4 after a wind charge. Never tried in a real single-player world | coded |
| B10 | A step of more than 10 blocks counts in the statistics, such as Distance Flown | vanilla: `checkMovementStatistics` | mixin `long_moves_count` | played:0342a42 beside Java, walking, flying and gliding, the same numbers | done |
| B11 | Only the server needs the mod | docs: Modrinth page | `side = "server"` | host:players_do_not_need_the_mod played:0342a42 test players without it | done |
| B12 | What lies on the way of one long step does its work: fire and lava burn, portals take you along, tripwires go off, a far cactus hurts. Horizon only looks where the player lands, also without this mod. Allowed by the pack owner (map, D106) | vanilla: `checkInsideBlocks`; observed: played in Java 26.1.2 | not changed | played:0342a42 beside Java, 13 kinds of blocks. Different: fire, soul fire, lava, tripwire, the End portal, the Nether portal in creative mode only, and a cactus 20 blocks on. The same: the Nether portal in survival, cobweb, berry bush, powder snow, water, bubble column, pressure plate | adapted |

## Libraries

None.

## API gaps

| Rows | What is missing | Counterpart in NeoForge or Fabric | Request |
|---|---|---|---|
| B4, B5 | A hook for the checks of a vehicle's move, as `player_move_check` is for a player's | none; the original uses a mixin too | not asked: the pack is private |
| B9 | `player_move_check` isn't asked about the owner of a single-player world | none | not asked |

## Speed and threads

The mod takes checks away and adds none. The hook runs only for a move that Horizon was about to refuse. Nothing is kept between
ticks, and regions share nothing. Not measured.

## Debt

| What | What goes wrong if nobody returns to it |
|---|---|
| Only one Horizon build fits | The build must be kept, or the mixins checked again on the next one |
| `src/vehicles.rs` is a copy of a whole function of Horizon | What a later Horizon repairs in that function is missing in ours. `tools/imfast/same_as_horizon.py` says when it changed |
