# Unrestricted-H

Chat on your server can't be reported to Microsoft, and the server can ask every player to have this mod. A port of
[LobsterJonn's mod](https://www.curseforge.com/minecraft/mc-mods/unrestricted) to Horizon, for Minecraft 26.4.1.

- **On the server:** what players say is never signed, so nobody can report it. That also counts for players without the mod.
- **Players without the mod can join.** With `requireUnrestrictedClient` on they can't, and they read why.
- **With the mod in your own game:** on such a server the warnings about unsigned chat are gone. On any other server a yellow line
  tells you that your chat there can be reported.
- The button to report a player in Social Interactions (key P) is gone.
- `config/unrestricted-server.toml` and `config/unrestricted-client.toml` have the settings. The switches are also under
  Options > Mods.

The H stands for Horizon. The original is "Unrestricted" by LobsterJonn, based on No Chat Reports and No Chat Restrictions by
Aizistral.

It is a native mod made for one Horizon build, `nightly-2026-12-29-fbf1ec3`. It won't build on another one.

## Differences from the original

The codes match the rows in `PORT.md`.

- (B17) What gets around Microsoft's limits on an account is left out: the three server settings that begin with `allow`, and the
  Multiplayer button that also works for a banned account.
- (B16) The switch for Minecraft's data collection is left out. Horizon never sends that data.
- (B14) The settings are on Horizon's own page. A change is saved at once, there is no Undo, the text for players without the mod can
  only be changed in the file, and the server's settings can always be clicked. On somebody else's server a click only changes your
  own file.
- (B20) `"true"` and `"false"` in quotes work. In the original such a setting gives an error when the game asks for it.
- (B21) Turning `convertToGameMessage` off while people play changes nothing for them. In the original the next line of chat throws
  everybody off the server.
- (B2, B9) Made the same, but nobody has seen it work yet: that takes a real Microsoft account. A server never asks for signed chat, and
  your game doesn't sign what you say on a server with the mod.

`PORT.md` lists every behaviour and how it was checked. `MOD.md` says which version it was made from.
