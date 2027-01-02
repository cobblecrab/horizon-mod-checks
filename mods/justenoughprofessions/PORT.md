# Port: justenoughprofessions

- Original: Just Enough Professions (JEP) 11.0.2, NeoForge 26.1.2, https://modrinth.com/mod/just-enough-professions-jep
- Licence: MIT / MIT -> publishable (this pack stays private)
- Horizon pin: 0342a42bd8279d6d5ba4b06ef6f3271b797f5667
- Shape: native route (one module, two mixins), a page in our own JEI
- Scope of this version: everything the original does.

## Parts list

Every file of the original for NeoForge, at the commit in `MOD.md`.

| Part | In the original | Covered by |
|---|---|---|
| The plugin for JEI | `NeoForgeProfessionPlugin` | B1, B2, B3, B4 |
| The page | `jei/ProfessionCategory` | B1, B6, B7 |
| A job and its blocks | `jei/ProfessionEntry`, `jei/ProfessionWrapper` | B3, B6, B8 |
| The villager | `VillagerCache`, `RenderHelper` | B8, B9, B10, B11 |
| Forgetting the villager when a world closes | `JustEnoughProfessionsNeoForge` | B10 |
| Help for Immersive Engineering | `CompatibilityHelper`, `handleTooltips` | does nothing in the original: all of it is switched off |
| Names and platform | `Constants`, `platform/*` | B12 |
| Texts in 6 languages | `lang/*.json` | B1 |
| The picture of the tab | `textures/gui/profession_icon.png` | B1 |
| An older picture of a page | `textures/gui/professions.png` | not carried over: nothing in the original uses it |

## Behaviour

Evidence: `observed:` `data:` `docs:` `author:` `vanilla:` `assumed:`.
Status: `todo`, `coded` (written, nothing shows the game calls it), `done` (a test fires its hook, or it was played),
`adapted` (differs from the original, or may), `blocked` (Horizon lacks something), `dropped` (left out on purpose).
Proof: `rule:test_name`, `host:test_name`, `played:BUILD what was seen`.

"Beside Java" means both real windows next to each other, compared dot by dot: Java 26.1.2 with the original, and ours, both on a server.
"The try mod" is a small mod for both games with a job on the jukebox, one with a very long name on the bookshelf, one on no block, and
hay bales and fire as extra blocks for the farmer.

| ID | Behaviour | Evidence | Horizon home | Proof | Status |
|---|---|---|---|---|---|
| B1 | A page "Professions" in JEI, 72 by 62, with a villager's face on its tab. The title is there in English, Spanish (Argentina), Japanese, Portuguese (Brazil), Turkish and Chinese | observed: original source | `src/page.rs` | played:0342a42 beside Java, the same, in English, German (stays English in both) and Chinese. played:fbf1ec3 the same, in English | done |
| B2 | An emerald and a villager spawn egg stand beside the page. Their uses show every job | observed: original source | `src/page.rs` | played:0342a42 beside Java, the same. played:fbf1ec3 the same | done |
| B3 | Every job except "none" that at least one block gives, each block once, as an item. A block without an item doesn't show. Lava in a cauldron counts as the cauldron | observed: original source | `src/jobs.rs`, module `jobs`, mixin `logging_in` | rule:a_job_shows_each_of_its_blocks_once played:0342a42 beside Java, all 13 of Minecraft and the try mod's, the same. played:fbf1ec3 all 13 of Minecraft, the same | done |
| B4 | Jobs, and blocks of one job, come in no fixed order. It changes each time the game starts and stays until it closes | observed: original source, and Java started several times | `src/jobs.rs` | rule:the_order_stays_until_the_game_closes played:0342a42 two starts, two orders. In ours only the jobs change places. More than one block for a job only happens with other mods; Minecraft's stand first there, which Java may do too. played:fbf1ec3 two starts, two orders | done |
| B5 | How to get a work block shows the page with its job | observed: original source; vanilla: JEI | JEI, from the slot of `src/page.rs` | played:0342a42 beside Java, each of the 13 blocks. played:fbf1ec3 the same again | done |
| B6 | The job's name at the top left. With Shift its id | observed: original source | `src/words.rs` | rule:names_are_looked_up_as_minecraft_writes_them played:0342a42 beside Java, the same. played:fbf1ec3 the same | done |
| B7 | A name wider than 74 moves from side to side, wider than 122 also in smaller letters | observed: original source | `src/words.rs` | rule:a_long_name_goes_from_end_to_start_and_back played:0342a42 beside Java. At interface size 4 all 53 different pictures of ours were also Java's, dot by dot. At size 2 small letters end halfway a dot, and there single dots at the edges are rounded another way. played:fbf1ec3 three ids of Minecraft, moving, the same | done |
| B8 | The villager of the plains in the clothes of its job, also of a mod's job, with the block in a slot beside it | observed: original source | `src/villager.rs`, mixin `dressed` | rule:it_stands_and_looks_where_the_original_does played:0342a42 beside Java, the 13 jobs and the try mod's two, the same but for one dot at an edge. played:fbf1ec3 the 13 jobs, the same | done |
| B9 | The villager turns with the mouse, but looks at a place six times as far away | observed: original source, and played in Java | `src/villager.rs` | rule:it_stands_and_looks_where_the_original_does played:0342a42 beside Java, 20 places of the mouse, the same. played:fbf1ec3 beside Java, 23 places, most of them between two steps of the interface: at most 3 dots off | done |
| B10 | After a world or dimension closes, the first villager to be drawn is left out for one picture | observed: original source | `src/villager.rs`, hook `client_level_unload` | played:0342a42 beside Java, the page after the Nether and after joining again, the same. The one picture without a villager is too short to see. played:fbf1ec3 the page in the Nether and in another world, the same | coded |
| B11 | A job whose mod has no picture for its clothes: Java paints the villager purple and black, ours leaves it plain. Allowed by the pack owner (map, D106) | observed: played in Java with the try mod | Horizon leaves out a picture that is missing | played:0342a42 beside Java | adapted |
| B12 | The server and every player need the mod, and JEI | data: `neoforge.mods.toml` | `side = "both"`, `[dependencies]` | rule:horizon_can_load_it played:0342a42 on a server and in a single-player world. played:fbf1ec3 on a server and in a single-player world | done |

## Libraries

| Library | Version | Ours |
|---|---|---|
| Just Enough Items | 29.54.0.123 | `mods/jei`, still being checked. Played with it as it was in main on December 29, 2026 |

## API gaps

| Rows | What is missing | Counterpart in NeoForge or Fabric | Request |
|---|---|---|---|
| B3 | Which job a kind of work site gives | the registry of villager professions. played:fbf1ec3 all 13 of Minecraft, the same | not asked: the pack is private |
| B8 | A villager made for a screen doesn't get the clothes of a mod's job | none needed there. played:fbf1ec3 the 13 jobs, the same | not asked |

## Speed and threads

The list of jobs is made once, when JEI starts. While the page is open, each villager is drawn once per picture, as in the original.
Horizon keeps the last 8 mobs it made for screens, and JEI shows at most 8 jobs on a page as it comes. If a player lets JEI's window grow
beyond that, the villagers are made again for every picture. Not measured. The server does nothing.

## Debt

| What | What goes wrong if nobody returns to it |
|---|---|
| Only one Horizon build fits | The build must be kept, or the mixins checked again on the next one |
| JEI still waits for its checks | When its interface for other mods changes, `src/page.rs` has to follow |
