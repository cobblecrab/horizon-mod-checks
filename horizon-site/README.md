# Horizon's own signed list, and the source files it names

Unchanged files of the [Horizon project](https://github.com/horizon-rust/horizon) for its build `nightly-2026-12-29-fbf1ec3` (LGPL-3.0-or-later, `LICENSE-horizon`) and
of its mixin library (MIT, `LICENSE-horizon-mixins`). Horizon's launcher asks its site for them, and that stops naming old builds. On a test computer `mirror.py` hands them to
the launcher, which is unchanged and still checks the signature and every file. Never use this on a player's computer.
