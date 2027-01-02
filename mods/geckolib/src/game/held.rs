// An item as the game draws it for whoever holds it: `crate::game::mob_blocks::fnr_geckolib_held`. It lives beside the game's own way
// to draw what mobs hold.
use super::{Game, fishing_cast_item};
use ::horizon_assets::item_model::DisplayContext;
use ::horizon_client::cit::Hand;
use ::horizon_client::item_render::ItemRenderState;
use ::horizon_client::items::ItemStack;
use ::horizon_client::mobs::{gear, held, render};

/// `ItemModelResolver.updateForLiving`, and `updateForNonLiving` for the rest. `off_hand` says which hand the stack is from, if any.
pub fn item(game: &Game<'_>, mut stack: ItemStack, display: DisplayContext, id: u32, off_hand: Option<bool>) -> ItemRenderState {
    let hand = if off_hand == Some(true) { Hand::Off } else { Hand::Main };
    let Some(mob) = game.mobs.iter().find(|m| m.id == id) else {
        let host: &dyn ::mod_api::ClientHost = game;
        let owner = host.entity(id).and_then(|entity| {
            let kind = entity.kind(host).map(|kind| kind.id(host).to_string()).unwrap_or_default();
            Some(super::super::item_draw::owner_at(entity.position(host)?, entity.rotation(host)?[0], &kind))
        });
        return game.resolve_item_in_hand(&stack, display, owner.as_ref(), id as i32, hand);
    };
    let mut owner = super::super::item_draw::owner_at([mob.position.x, mob.position.y, mob.position.z], mob.body_yaw, &mob.kind.id);
    owner.main_arm_left = mob.main_arm_left();
    if let Some(off_hand) = off_hand {
        held::dress(mob, if off_hand { gear::OFF } else { gear::MAIN }, true, &mut stack);
        let rods = game.remote_hooks.iter().filter(|hook| hook.owner_fishing).map(|hook| hook.owner);
        let main_rod = render::held_item_stack(&mob.extra, false).is_some_and(|stack| game.can_cast_rod(&stack));
        owner.fishing_cast_with_this_item = fishing_cast_item(mob.id, rods, main_rod, off_hand);
        if off_hand == mob.extra.using_off_hand && mob.extra.using_item > 0 {
            owner.using_this_item = true;
            owner.use_duration = 72_000;
            owner.use_item_remaining_ticks = 72_000 - mob.extra.using_item;
            owner.crossbow_charge_duration = game.crossbow_charge_preview(&stack, &mob.random);
        }
    }
    game.resolve_item_in_hand(&stack, display, Some(&owner), (id as i32).wrapping_add(display as i32), hand)
}
