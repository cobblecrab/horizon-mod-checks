# Checks of our Horizon mods

This project plays the automatic checks of a few mods for [Horizon](https://github.com/horizon-rust/horizon), a remake of
Minecraft: Java Edition in Rust. Each mod here is a port of an open-source Java mod, and the checks compare the two: the same
situations are played in both games, and everything that happens has to be the same.

- `mods/`: the ports. Each has its own `LICENSE`, and a `NOTICE` that names the original and its author. The authors of the
  originals did not make these ports. Please don't send them questions about these.
- `builds/`: the versions of a port that were handed out before, to check updates. They hold the port's source.
- `proofs/`: which mistakes, made on purpose to test the checks, an earlier run noticed.
- `tools/`: the checks.
- `files.txt`: every file in here. A run doesn't start when one is missing.
- `.github/workflows/checks.yml`: plays them on GitHub's computers, only when started by hand.

There are no files of Minecraft, of the original mods or of Horizon in here. A run fetches them from their own makers, uses
them on that one computer, and saves only a report. The test servers can't be reached from outside. Whoever starts a run has to
accept [Minecraft's EULA](https://aka.ms/MinecraftEULA) for them.

A result says PASS, FAIL, NOT PROVEN, NOT TESTED or SKIPPED. The check of our own notes isn't done here, so it says NOT TESTED.

Not an official Minecraft product. Not approved by or associated with Mojang or Microsoft.
