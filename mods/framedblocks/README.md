# FramedBlocks-H

Slopes, panels, slabs and many other shapes that can look like almost any block. A port of
[XFactHD's mod](https://www.curseforge.com/minecraft/mc-mods/framedblocks) to Horizon, for Minecraft 26.4.1.

- 253 framed blocks. Place one, then click it with a block: it looks like that block, and behaves like it too.
- The hammer takes the block out again, the wrench turns a shape, and the key keeps it as it is.
- The framing saw makes every shape out of any other. The powered one does that by itself.
- The blueprint copies a framed block. The camo applicator fills frames while you place them, and the paint roller puts moss or
  snow on them.
- Hold a framed block, press **Y**, then hold Ctrl and scroll: you choose how it will stand.

The H stands for Horizon. The original is "FramedBlocks" by XFactHD.

It is a native mod for Horizon `nightly-2026-12-29-fbf1ec3`. The server and every player need it. Its settings are in Options >
Mods. With Just Enough Items it shows what the saws can make.

## Differences from the original

The codes match the rows in `PORT.md`.

- (B80) A framed block that you turn by crafting it with a wrench keeps its camo. In Java the camo is gone.
- (B81) A comparator behind one half of a framed double chest notices items in the other half. In Java it doesn't.
- (B82) A camo applicator that you open from your left hand is filled itself. In Java the blocks can be lost.
- (B84) A framed fancy rail that falls off gives its camo back. In Java the camo is gone.
- (B85) The powered saw still knows its recipe after you close and open the world. In Java it forgets it.
- (B86) A stack of empty buckets can take water out of a frame, one bucket at a time. In Java nothing happens.
- (B87) A framed board on a place that has one already does nothing. In Java the old one is wiped out.
- (B88) Turn a block that was hammered from the top, and the block inside turns along. In Java it turns the other way.
- (B89) A framed block with wood in it that is full of water doesn't burn, like the game's own wet wood. In Java it does.
- (B90) R and U open the recipe page of the very first shape in the saw too. In Java they do nothing on that one.
- (B91) The framed hopper, shelf and lightning rod are as strong as the other frames and sound like wood. In Java one touch breaks them.
- (B92) The green marker on a map goes away when the framed item frame with that map breaks or falls off. In Java it stays.
- (B93) The extended corner slope panel on a wall points the same way as its sister blocks. In Java it points the opposite way.
- (B95) A framed door that you break with a framed axe becomes one door that keeps both its blocks. In Java you lose one, or it falls out loose.
- (B96) When a blueprint can't be built, everybody reads what is missing in their own language. In Java it is always English.
- (B97) A piece of a framed checkered panel keeps its half when a building is copied without mirroring it. In Java it jumps to the other half.
- (B98) The framed chest, secret storage and powered saw save their items under the word `Items`. Java writes `inventory`. Only commands show it.
- (B99) A framed slope with a magma block inside doesn't make the plain blocks beside it glow softly. Horizon can't do that.
- (B101) The see-through preview has flat sides that look a bit sharper. That way water and glass stay visible behind it.
- (B102) If a data pack breaks a cover of the paint roller, the server still starts, without that cover. Java's server doesn't start.
- (B103) When a command puts glowstone in a frame that already stands there, the frame shines. In Java it stays dark. Placed by hand, both shine.
- (B104) A framed hopper that a command puts down switched off opens again when no redstone holds it. In Java it stays off for a while.
- (B105) The recipes that turn a shape with a wrench aren't in the green recipe book. They work, and Just Enough Items shows them.
- (B54) Not there yet: what the original does together with other mods.

`PORT.md` lists every behaviour and how it was checked. `MOD.md` says which versions it was made from. `NOTICE` says whose work
is in it.
