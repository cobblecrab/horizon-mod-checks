# Just Enough Recipe Sharing (JERS)-H

Share a recipe with others in the chat. A port of
[Starforcraft's mod](https://modrinth.com/mod/just-enough-recipe-sharing) to Horizon, for Minecraft 26.4.1.

- Look up a recipe in JEI and press the button with the arrow beside it.
- Everyone on the server sees the recipe in the chat, with the items that you saw.
- Click it in the open chat to open it in JEI.
- You can share one every 3 seconds.

The H stands for Horizon. The original is "Just Enough Recipe Sharing (JERS)" by Starforcraft.

It is a native mod for Horizon `nightly-2026-12-29-fbf1ec3`, and it needs our JEI. The server and every player need both.

## Settings

`config/justenoughrecipesharing-client.toml`, for each player:

| Setting | What it does |
| --- | --- |
| `showSharedRecipesInChat = true` | Whether recipes that others share show in your chat |

## Differences from the original

Four on purpose:

- (B22) `"true"` and `"false"` in quotes in the settings file work. The original stops the game on them.
- (B23) With Chat Text Size at OFF, a shared recipe doesn't show. The original crashes the game then.
- (B24) With a bigger Line Spacing, a shared recipe stands below the line that says who shared it. The original covers that name.
- (B25) The item below the mouse shows its name at every Chat Text Size. The original looks beside the mouse.
- **Written, not seen in the game yet:** B2 and B10. They are about recipes that JEI can't write down and pages it doesn't know. The codes
  match the rows in `PORT.md`.
- It keeps the original's other mistakes. `MOD.md` lists them.

`PORT.md` lists every behaviour and how it was checked. `MOD.md` says which version it was made from.
