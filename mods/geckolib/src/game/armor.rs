// What GeckoLib draws of what somebody wears, the game doesn't draw too: `crate::game::armor_stands::fnr_geckolib_armor`.
use super::{ArmorStand, Game, ItemStack, Mob, Part, Poses, apply_pose};
use ::core::sync::atomic::AtomicBool;
use ::horizon_gameplay::api_values::TryIntoApi;
use ::horizon_client::mobs::render::{EquipmentScope, WornArmor, shown_equipment};
use ::mod_api::{EquipmentRenderPart, EquipmentRenderSlot, PosedParts};
use ::mod_geckolib::armor::{SLOTS, any, draw_stand, draws, wears};

/// Head to feet, as the game has them.
const PLACES: [EquipmentRenderSlot; 4] = [EquipmentRenderSlot::Head, EquipmentRenderSlot::Chest, EquipmentRenderSlot::Legs, EquipmentRenderSlot::Feet];

::std::thread_local! {
    static HIDDEN: ::core::cell::RefCell<Option<EquipmentScope>> = const { ::core::cell::RefCell::new(None) };
    static LEFT_OUT: ::core::cell::Cell<[bool; 4]> = const { ::core::cell::Cell::new([false; 4]) };
}

fn ours(stack: Option<&ItemStack>) -> bool {
    stack.is_some_and(|stack| draws(&stack.item))
}
fn worn(mob: &Mob) -> [bool; 4] {
    tell(Some(mob.id), ::horizon_items::equipment::ARMOR.map(|slot| mob.extra.slot_stack(slot)))
}
/// Which of these, head to feet, are ours. Says so to GeckoLib too.
fn tell(who: Option<u32>, stacks: [Option<&ItemStack>; 4]) -> [bool; 4] {
    if !any() {
        return [false; 4];
    }
    let found = stacks.map(ours);
    let [head, chest, legs, feet] = stacks.map(|stack| stack.filter(|s| ours(Some(*s))));
    let given = SLOTS.into_iter().zip([chest, legs, feet, head]);
    wears(who, given.filter_map(|(slot, stack)| Some((slot, stack?.clone().try_into_api().ok()?))).collect());
    found
}

/// From here to `show` the game leaves these out.
fn hide(hidden: [bool; 4]) {
    show();
    if hidden == [false; 4] {
        return;
    }
    let mut shown = shown_equipment();
    for slot in PLACES.into_iter().zip(hidden).filter_map(|(slot, hidden)| hidden.then_some(slot)) {
        shown.hide(slot, EquipmentRenderPart::Base);
    }
    HIDDEN.set(Some(EquipmentScope::enter(shown)));
}
pub fn hide_own(stacks: &[Option<ItemStack>; 4]) {
    hide(tell(None, stacks.each_ref().map(Option::as_ref)));
}
pub fn hide_worn(mob: &Mob) {
    hide(worn(mob));
}
pub fn show() {
    drop(HIDDEN.take());
}

/// The same for mobs, whose armour is picked out first and drawn later.
pub fn leave_out(mob: &Mob) {
    LEFT_OUT.set(worn(mob));
}
pub fn left_out(mut worn: WornArmor<'_>) -> WornArmor<'_> {
    for (piece, out) in worn.armor.iter_mut().zip(LEFT_OUT.take()) {
        if out {
            *piece = None;
        }
    }
    worn
}

/// Draws what GeckoLib draws on an armour stand, and gives back the stand without it. `None` when that's nothing.
pub fn stand(game: &Game<'_>, stand: &ArmorStand, base: ::glam::Mat4, light: u32, out: &mut Vec<::horizon_client::mesher::Vertex>) -> Option<ArmorStand> {
    static FAILED: AtomicBool = AtomicBool::new(false);
    let ours: Vec<_> = SLOTS.into_iter().filter(|slot| ours(stand.equipment[*slot as usize].as_ref())).collect();
    if ours.is_empty() {
        return None;
    }
    let mut rest = stand.clone();
    let mut worn = Vec::new();
    for slot in ours {
        let stack = rest.equipment[slot as usize].take()?;
        worn.extend(stack.try_into_api().ok().map(|stack| (slot, stack)));
    }
    let model: &Part = game.armor_stand_assets.layers.get(&("chestplate", stand.small))?;
    let mut poses = Poses::pooled();
    poses.reset(model);
    apply_pose(&mut poses, &stand.pose);
    let parts = PosedParts::new(|part| Some((poses.pose_of(part.model_name())?, true)))?;
    let partial = game.frame_world_partial_tick() as f32;
    let block = [stand.position.x, stand.position.y, stand.position.z].map(|v| v.floor() as i32);
    game.guarded_entity_draw(&FAILED, partial, None, block, base, None, light, out, |draw| {
        draw_stand(worn, stand.id, stand.age as f32 + partial, &parts, draw);
        Ok(())
    });
    Some(rest)
}
