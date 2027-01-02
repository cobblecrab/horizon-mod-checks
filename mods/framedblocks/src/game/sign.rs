// The game's own signs, for ours: `crate::game::sign_edit::fnr_framedblocks_sign`. Dye, ink, wax and what a click on a sign does are the same
// there as in the original, which has the game's own block entity underneath. A mod's block entity isn't one of them, so for as long as the
// game's own function runs a sign with the same text stands in its place. What that function did to it is kept afterwards.
use ::core::ops::ControlFlow::{self, Break, Continue};
use ::mod_framedblocks::sign as ours;
use ::std::cell::Cell;

use ::horizon_client::signs::SignData;
use ::horizon_core::nbt::Tag;

use super::*;

thread_local! {
    /// While a sign stands in for one of ours: the side it wanted to open.
    static OPENED: Cell<Option<Option<bool>>> = const { Cell::new(None) };
}

fn kept(game: &Game<'_>, pos: (i32, i32, i32)) -> Option<SignData> {
    let Some(BlockEntity::Mod(own)) = game.world.block_entities.get(&pos) else { return None };
    let mut sign = SignData { hanging: ours::hanging(own.id())?, ..SignData::default() };
    sign.decode(&Tag::Compound(own.nbt.clone()));
    Some(sign)
}

fn as_sign<R>(game: &mut Game<'_>, pos: [i32; 3], run: impl FnOnce(&mut Game<'_>) -> R) -> Option<R> {
    let key = (pos[0], pos[1], pos[2]);
    let mut before = kept(game, key)?;
    let player = game.native_acting_player()?;
    let level = player.entity().level(&*game)?;
    before.allowed_editor = ours::editor(level, pos);
    let own = ::core::mem::replace(game.world.block_entities.get_mut(&key)?, BlockEntity::Sign(before.clone()));
    let outer = OPENED.replace(Some(None));
    let result = run(game);
    let opened = OPENED.replace(outer).flatten();
    // A command on the sign may have taken it away.
    let now = match game.world.block_entities.get_mut(&key) {
        Some(there) => match ::core::mem::replace(there, own) {
            BlockEntity::Sign(now) => Some(now),
            other => {
                *there = other;
                None
            }
        },
        None => None,
    };
    let Some(now) = now else { return Some(result) };
    if (&now.front, &now.back, now.waxed) != (&before.front, &before.back, before.waxed) {
        ours::keep(game, level, pos, now.encode());
    }
    if let Some(front) = opened {
        ours::open(game, player, pos, front);
    }
    Some(result)
}

fn answer<R>(result: Option<R>) -> ControlFlow<R> {
    result.map_or(Continue(()), Break)
}

pub(in crate::game) fn applies(game: &mut Game<'_>, pos: [i32; 3], held: Option<&ItemStack>) -> ControlFlow<bool> {
    answer(as_sign(game, pos, |game| game.use_sign_applicator(pos, held)))
}

pub(in crate::game) fn uses_up(game: &mut Game<'_>, pos: [i32; 3]) -> ControlFlow<bool> {
    answer(as_sign(game, pos, |game| game.sign_consumes_click(pos)))
}

pub(in crate::game) fn empty_hand(game: &mut Game<'_>, pos: [i32; 3]) -> ControlFlow<()> {
    answer(as_sign(game, pos, |game| game.use_sign_empty_hand(pos)))
}

pub(in crate::game) fn opens(front: bool) -> ControlFlow<()> {
    if OPENED.get().is_none() {
        return Continue(());
    }
    OPENED.set(Some(Some(front)));
    Break(())
}

pub(in crate::game) fn runs(game: &Game<'_>, pos: (i32, i32, i32)) -> ControlFlow<bool> {
    let Some(sign) = kept(game, pos) else { return Continue(()) };
    Break(sign.waxed && sign.can_execute_click_commands(game.facing_sign_front(pos)))
}
