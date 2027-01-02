// What a changed item looks like, wherever the game draws one: `crate::game::native_hooks::fnr_transmog_looks`. The
// original puts the look in the item's place in `LivingEntity.getItemBySlot` while a frame is being made, in
// `ItemModelResolver.updateForTopItem` and in `GuiGraphicsExtractor.item`. Horizon has no such places for everything at
// once, so here the look is handed to each step that draws what somebody wears or holds.
use ::core::ops::ControlFlow::{self, Break, Continue};
use ::horizon_assets::item_model::{DisplayContext, OwnerState};
use ::horizon_client::cit::Hand as CitHand;
use ::horizon_client::item_render::ItemRenderState;
use ::horizon_client::items::ItemStack;
use ::horizon_client::mobs::{Mob, finalize::gear_slot, gear::Gear};
use ::horizon_core::arm_pose::ArmPose;
use ::horizon_core::nbt::{Compound, Tag};
use ::horizon_core::use_animation::UseAnimation;
use ::horizon_items::equipment::{Equipment, MAINHAND, OFFHAND, SADDLE};
use ::horizon_items::item_data::StackData;
use ::horizon_client::text::Text;
use ::horizon_world::damage_source::DamageTypeId;
use ::mod_transmog::settings::Detail;
use ::mod_transmog::{LOOK, NOTHING, looks};
use ::std::cell::RefCell;
use ::std::collections::HashMap;
use ::std::rc::Rc;
use ::std::sync::Arc;

use super::{Game, rgba};

/// The game with a single lifetime, for a mixin that gives back something borrowed from it.
pub type Shared<'a> = &'a Game<'a>;

const AIR: &str = "minecraft:air";

/// What the data of an item says about its look.
enum Seen {
    /// It looks like this. The second is the same one, marked as somebody else's look.
    Like(ItemStack, ItemStack),
    /// It can't be seen. This is marked air, to put in its place.
    Hidden(ItemStack),
    /// It is itself the look of an item, and this is what it is without that mark.
    Look(ItemStack),
    /// Its look is of no use.
    Broken,
}

struct Known {
    /// Kept so that no other data can come to lie at the same place.
    _data: Arc<StackData>,
    seen: Seen,
}

/// The mark says: this isn't the item someone holds but only what it looks like, so it isn't the one that is in use.
fn marked(mut stack: ItemStack) -> ItemStack {
    stack.data_mut().set_other(LOOK, Some(Tag::Compound(Compound::new())));
    stack
}

fn seen(stack: &ItemStack) -> Option<Rc<Known>> {
    let data = stack.extra.as_ref()?;
    let kept = data.other(LOOK)?;
    Some(looks::known(Arc::as_ptr(data) as usize, || {
        let seen = if matches!(kept, Tag::Compound(kept) if kept.is_empty()) {
            let mut plain = stack.clone();
            plain.data_mut().set_other(LOOK, None);
            plain.tidy();
            Seen::Look(plain)
        } else {
            match super::super::lan_crafting::fnr_transmog_menu::look(stack) {
                Some(look) if &*look.item == NOTHING => Seen::Hidden(marked(ItemStack::new(AIR, 1))),
                Some(look) => Seen::Like(look.clone(), marked(look)),
                None => Seen::Broken,
            }
        };
        Known { _data: data.clone(), seen }
    }))
}

/// What to draw in the world in place of `stack`, None when that is `stack` itself. An invisible one becomes air.
fn shown(stack: Option<&ItemStack>) -> Option<ItemStack> {
    if !looks::in_world() {
        return None;
    }
    match &seen(stack?)?.seen {
        Seen::Like(_, look) | Seen::Hidden(look) => Some(look.clone()),
        Seen::Look(_) | Seen::Broken => None,
    }
}

/// As `shown`, for a slot: air is an empty one.
pub fn shown_in_slot(stack: Option<&ItemStack>) -> Option<Option<ItemStack>> {
    shown(stack).map(|look| (&*look.item != AIR).then_some(look))
}

/// `ItemModelResolver.updateForTopItem`: what is drawn, and whose. None when it is the item itself.
pub fn resolve(
    game: &Game<'_>,
    stack: &ItemStack,
    owner: Option<&OwnerState>,
    display: DisplayContext,
    draw: impl FnOnce(&ItemStack, Option<&OwnerState>) -> ItemRenderState,
) -> ControlFlow<ItemRenderState> {
    let in_world = looks::in_world();
    if stack.extra.is_none() || looks::drawing_icon() {
        return Continue(());
    }
    let Some(known) = seen(stack) else { return Continue(()) };
    let (look, count) = match &known.seen {
        Seen::Look(look) => (look, stack.count),
        Seen::Like(look, _) if in_world => (look, look.count),
        Seen::Hidden(look) if in_world => (look, 1),
        _ => return Continue(()),
    };
    if &*look.item == AIR {
        return Break(ItemRenderState {
            display,
            layers: Vec::new(),
            oversized_in_gui: false,
            animated: false,
            cit_glint: None,
            hdr_tier: 0,
            hdr_light: 0,
        });
    }
    let owner = owner.map(|owner| {
        let mut owner = owner.clone();
        // These ask whether the item drawn is the very one its owner uses or holds, and a look never is.
        owner.using_this_item = false;
        owner.is_selected = false;
        owner.is_carried = false;
        if owner.is_local_player {
            owner.fishing_cast_with_this_item = false;
            owner.cooldown_percent = game.player_owner(Some(look)).cooldown_percent;
        }
        owner
    });
    let look = ItemStack { count, ..look.clone() };
    Break(draw(&look, owner.as_ref()))
}

/// `GuiGraphicsExtractor.item`: windows and the hotbar show the look only when the setting says everywhere, and an
/// invisible item as itself.
pub fn icon(stack: &ItemStack, draw: impl FnOnce(&ItemStack)) -> ControlFlow<()> {
    if stack.extra.is_none() || looks::drawing_icon() {
        return Continue(());
    }
    let Some(known) = seen(stack) else { return Continue(()) };
    match &known.seen {
        Seen::Look(_) => return Continue(()),
        Seen::Like(_, look) if looks::in_windows() => draw(&ItemStack { count: stack.count, ..look.clone() }),
        _ => {
            let _icon = looks::Icon::draw();
            draw(stack);
        }
    }
    Break(())
}

/// Whether the icon of `stack` can change without `stack` changing.
pub fn changes(stack: &ItemStack) -> bool {
    seen(stack).is_some()
}

/// The item in its place where the game takes a copy of it to draw.
pub fn instead(stack: ItemStack) -> ItemStack {
    shown(Some(&stack)).unwrap_or(stack)
}

/// The armour you wear as others see it, head to feet. None when nothing about it is changed.
pub fn own_armour(game: &Game<'_>) -> Option<[Option<ItemStack>; 4]> {
    let looks = game.armor.each_ref().map(|worn| shown_in_slot(worn.as_ref()));
    if looks.iter().all(Option::is_none) {
        return None;
    }
    let mut armour = game.armor.clone();
    for (worn, look) in armour.iter_mut().zip(looks) {
        if let Some(look) = look {
            *worn = look;
        }
    }
    Some(armour)
}

/// The wings and the cape on your back go by what you seem to wear on your chest.
pub fn own_chest(
    game: &Game<'_>,
    mob: &Mob,
    worn: Option<&str>,
    draw: impl FnOnce(Option<&str>),
) -> ControlFlow<()> {
    if game.player_model.as_ref().is_none_or(|own| own.id != mob.id || own.kind.id != mob.kind.id) {
        return Continue(());
    }
    let Some(look) = shown_in_slot(game.armor[1].as_ref()) else { return Continue(()) };
    let look = look.as_ref().map(|look| &*look.item);
    if look == worn {
        return Continue(());
    }
    draw(look);
    Break(())
}

/// Whether your main hand seems to hold a fishing rod, for the line and the bent rod. None when it isn't changed.
pub fn seems_a_rod(game: &Game<'_>) -> Option<bool> {
    let look = shown(game.held())?;
    Some(game.can_cast_rod(&look))
}

/// What a mob had before it was dressed in its looks.
struct Before {
    equipment: Equipment,
    gear: Option<Box<Gear>>,
    use_animation: UseAnimation,
    charged: bool,
}

/// The looks of what a mob wears and holds.
struct Looks {
    slots: Vec<(usize, Option<ItemStack>)>,
    use_animation: Option<UseAnimation>,
    charged: Option<bool>,
}

fn looks_of(game: &Game<'_>, mob: &Mob) -> Option<Looks> {
    let slots: Vec<_> = (MAINHAND..=SADDLE)
        .filter_map(|slot| Some((slot, shown_in_slot(mob.extra.slot_stack(slot))?)))
        .collect();
    if slots.is_empty() {
        return None;
    }
    let used = if mob.extra.using_off_hand { OFFHAND } else { MAINHAND };
    let in_hand = |hand: usize| slots.iter().find(|(slot, _)| *slot == hand).map(|(_, look)| look.as_ref());
    let use_animation = (mob.extra.using_item > 0)
        .then(|| in_hand(used))
        .flatten()
        .map(|look| look.map_or_else(Default::default, |look| game.item_use_animation(look)));
    let charged = (&*mob.kind.id == "minecraft:player")
        .then(|| in_hand(MAINHAND))
        .flatten()
        .map(|look| look.and_then(ItemStack::data).is_some_and(|data| !data.charged.is_empty()));
    Some(Looks { slots, use_animation, charged })
}

fn dress(mob: &mut Mob, looks: Looks) -> Before {
    let extra = &mut mob.extra;
    let before = Before {
        equipment: extra.equipment.clone(),
        gear: extra.gear.clone(),
        use_animation: extra.use_animation,
        charged: extra.charged,
    };
    for (slot, look) in looks.slots {
        extra.set_slot_stack(slot, look);
        // What Horizon knows beside the item is about the item itself: its glint and its trim aren't the look's.
        if let Some(gear) = extra.gear.as_deref_mut().filter(|_| slot < 6) {
            gear.slots[gear_slot(slot)].clear();
            gear.trims[gear_slot(slot)] = None;
        }
    }
    if let Some(animation) = looks.use_animation {
        extra.use_animation = animation;
    }
    if let Some(charged) = looks.charged {
        extra.charged = charged;
    }
    before
}

fn undress(mob: &mut Mob, before: Before) {
    mob.extra.equipment = before.equipment;
    mob.extra.gear = before.gear;
    mob.extra.use_animation = before.use_animation;
    mob.extra.charged = before.charged;
}

/// A copy of a mob that is about to be drawn in a window, in its looks.
pub fn dressed(game: &Game<'_>, mut mob: Mob) -> Mob {
    if let Some(looks) = looks_of(game, &mob) {
        dress(&mut mob, looks);
    }
    mob
}

/// Everything that lives, in its looks for as long as `draw` takes.
pub fn world(game: &mut Game<'_>, draw: impl FnOnce(&mut Game<'_>)) -> ControlFlow<()> {
    if !looks::in_world() {
        return Continue(());
    }
    let mobs: Vec<_> = (0..game.mobs.len())
        .filter_map(|at| Some((at, looks_of(game, &game.mobs[at])?)))
        .collect();
    let stands: Vec<_> = (0..game.armor_stands.len())
        .filter_map(|at| {
            let worn = &game.armor_stands[at].equipment;
            let looks: Vec<_> =
                (MAINHAND..=SADDLE).filter_map(|slot| Some((slot, shown_in_slot(worn.get(slot))?))).collect();
            (!looks.is_empty()).then_some((at, looks))
        })
        .collect();
    let own = game.player_model.as_ref().and_then(|mob| looks_of(game, mob));
    if mobs.is_empty() && stands.is_empty() && own.is_none() {
        return Continue(());
    }
    let Some(_again) = looks::Again::start() else { return Continue(()) };
    let mobs: Vec<_> = mobs
        .into_iter()
        .map(|(at, looks)| (at, game.mobs.update_quiet(at, |mob| dress(mob, looks))))
        .collect();
    let stands: Vec<_> = stands
        .into_iter()
        .map(|(at, looks)| {
            let before = game.armor_stands.update_quiet(at, |stand| {
                let before = stand.equipment.clone();
                for (slot, look) in looks {
                    stand.equipment.set(slot, look);
                }
                before
            });
            (at, before)
        })
        .collect();
    let own = own.and_then(|looks| Some(dress(game.player_model.as_mut()?, looks)));
    // Whatever goes wrong while drawing, nobody may be left with a look for an item: it would be saved like that.
    let drawn = ::std::panic::catch_unwind(::std::panic::AssertUnwindSafe(|| draw(game)));
    for (at, before) in mobs {
        game.mobs.update_quiet(at, |mob| undress(mob, before));
    }
    for (at, before) in stands {
        game.armor_stands.update_quiet(at, |stand| stand.equipment = before);
    }
    if let (Some(before), Some(mob)) = (own, game.player_model.as_mut()) {
        undress(mob, before);
    }
    if let Err(trouble) = drawn {
        ::std::panic::resume_unwind(trouble);
    }
    Break(())
}

/// How the arms are held: by what the items look like.
pub fn arms(
    game: &Game<'_>,
    mob: &Mob,
    held: [Option<&ItemStack>; 2],
    pose: impl FnOnce(&Mob, [Option<&ItemStack>; 2]) -> [Option<ArmPose>; 2],
) -> ControlFlow<[Option<ArmPose>; 2]> {
    let looks = held.map(shown_in_slot);
    if looks.iter().all(Option::is_none) {
        return Continue(());
    }
    let Some(_again) = looks::Again::start() else { return Continue(()) };
    // Only other mods look at the mob here.
    let copy = ::mod_api::__private::listened(::mod_api::HookId::GetArmPose).then(|| dressed(game, mob.clone()));
    let held = [0, 1].map(|hand: usize| looks[hand].as_ref().map_or(held[hand], Option::as_ref));
    Break(pose(copy.as_ref().unwrap_or(mob), held))
}

thread_local! {
    /// Who hurt each player last, and with what kind of damage. The player is told in the same turn.
    static HURT_BY: RefCell<HashMap<i32, (Box<str>, i32)>> = RefCell::default();
}

pub fn hurt_by(player: i32, kind: &str, by: i32) {
    HURT_BY.with_borrow_mut(|all| all.insert(player, (kind.into(), by)));
}

/// Tells everyone near that a player was hurt by a player. False when it was something else, which Horizon tells by itself.
pub fn say_who(game: &Game<'_>, conn: u32, source: DamageTypeId) -> bool {
    let Some(host) = &game.lan else { return false };
    let Some(hurt) = host.hub.guest(conn) else { return false };
    let Some((kind, by)) = HURT_BY.with_borrow_mut(|all| all.remove(&hurt.entity_id)) else { return false };
    let same = game.health_resources.damage.definition(source).is_some_and(|told| *told.name == *kind);
    if !same || !host.hub.guests.iter().any(|one| one.entity_id == by) {
        return false;
    }
    host.hub.damage_event(hurt.entity_id, &kind, Some(by), None, hurt.position);
    true
}

/// You hit something, or were hurt by something: with another player it is a fight (`TransmogUtils.startPvP`).
pub fn fight(game: &Game<'_>, with: i32) {
    let player = |mob: &Mob| mob.id as i32 == with && &*mob.kind.id == "minecraft:player";
    if with == game.own_entity_id() || game.mobs.iter().any(|mob| player(mob)) {
        ::mod_transmog::fight::start(::mod_transmog::settings::Settings::now().pause);
    }
}

type Line = (Text, u32);

/// What the tooltip of an item needs from where the game makes one.
pub struct Tooltip<'a> {
    pub advanced: bool,
    /// The colour of an item's name.
    pub colour: &'a dyn Fn(&ItemStack) -> u32,
    /// `ItemStack.getTooltipLines`.
    pub whole: &'a dyn Fn(&ItemStack) -> Vec<Line>,
    /// The warning for operators, for an item that has one.
    pub warning: &'a dyn Fn(&ItemStack, &mut Vec<Line>),
    /// The tooltip that was asked for.
    pub same: &'a dyn Fn() -> Vec<Line>,
}

thread_local! {
    /// Whether the next tooltip is one that was started here.
    static OURS: ::std::cell::Cell<bool> = const { ::std::cell::Cell::new(false) };
    /// What is to come after the item's own lines of the tooltips being made now, from the outer one to the inner one.
    static AFTER: ::std::cell::RefCell<Vec<Vec<Line>>> = const { ::std::cell::RefCell::new(Vec::new()) };
}

/// The tooltip of `stack` with what it tells about its look at the end, but before other mods add their lines.
pub fn tooltip(game: &Game<'_>, stack: &ItemStack, make: &Tooltip<'_>) -> ControlFlow<Vec<Line>> {
    if OURS.replace(false) || stack.extra.is_none() || seen(stack).is_none() {
        return Continue(());
    }
    // The look's own tooltip is made first, and is none of the outer one's business.
    AFTER.with_borrow_mut(|after| after.push(Vec::new()));
    let mut told = Vec::new();
    tell(game, stack, make, &mut told);
    AFTER.with_borrow_mut(|after| *after.last_mut().unwrap() = told);
    OURS.set(true);
    let mut lines = (make.same)();
    lines.append(&mut AFTER.with_borrow_mut(|after| after.pop().unwrap()));
    Break(lines)
}

/// Other mods are about to add their lines.
pub fn before_others(lines: &mut Vec<(::mod_api::Text, u32)>) {
    use crate::game::api_values::TryIntoApi;
    let told = AFTER.with_borrow_mut(|after| after.last_mut().map(::std::mem::take));
    if let Some(Ok(mut told)) = told.map(|told| told.try_into_api()) {
        lines.append(&mut told);
    }
}

/// `TransmogAppearanceItem.addToTooltip`: what the tooltip of `stack` tells about its look.
fn tell(game: &Game<'_>, stack: &ItemStack, make: &Tooltip<'_>, lines: &mut Vec<Line>) {
    let Some(known) = seen(stack) else { return };
    let detail = ::mod_transmog::settings::Settings::now().detail;
    if detail == Some(Detail::None) || !::horizon_client::item_tooltip::tooltip_display(stack).shows(LOOK) {
        return;
    }
    let look = match &known.seen {
        Seen::Like(look, _) => Some(look),
        Seen::Hidden(_) => None,
        Seen::Look(_) | Seen::Broken => return,
    };
    let purple = rgba(255, 85, 255, 255);
    lines.push((Text::empty(), u32::MAX));
    lines.push((Text::translate("transmog.transmog_description", &[]), purple));
    let Some(look) = look else {
        lines.push((Text::translate("transmog.transmog_hidden", &[]), purple));
        return;
    };
    if detail != Some(Detail::Minimal) {
        lines.append(&mut whole_look(game, look, make));
        return;
    }
    // `Item.getName`: not what someone called it at an anvil, and not the title of a book.
    let mut plain = look.clone();
    if plain.extra.is_some() {
        let data = plain.data_mut();
        data.custom_name = None;
        data.written = None;
    }
    lines.push((game.styled_stack_name(&plain), (make.colour)(look)));
    if make.advanced {
        lines.push((Text::literal(look.item.to_string()), rgba(85, 85, 85, 255)));
    }
}

/// The tooltip of the look without what is about the item itself: `TransmogAppearanceItem.keepTooltipLine`.
fn whole_look(game: &Game<'_>, look: &ItemStack, make: &Tooltip<'_>) -> Vec<Line> {
    let mut lines = {
        let _nobody = looks::Nobodys::tooltip();
        (make.whole)(look)
    };
    // Horizon has most of these lines as finished text, so they are known by what they say.
    let mut unwanted = Vec::new();
    (make.warning)(look, &mut unwanted);
    let count = ::horizon_client::item_tooltip::component_count(look, game.items().get(&look.item));
    let text = game.translate_with_fallback("item.components", "%s component(s)").replacen("%s", &count.to_string(), 1);
    if make.advanced {
        unwanted.push((Text::legacy(&text), rgba(85, 85, 85, 255)));
    }
    let disabled = game.translate_with_fallback("item.disabled", "item.disabled");
    unwanted.push((Text::legacy(&disabled), rgba(255, 85, 85, 255)));
    for line in unwanted {
        if let Some(at) = lines.iter().rposition(|it| *it == line) {
            lines.remove(at);
        }
    }
    lines.retain(|(text, _)| text.translation_key() != Some("item.durability"));
    // Up to 1.8.0 the original stops the game when there is no line left or the last one is empty. This is what its maker
    // made of it in 1.8.1. An empty name or an empty line of lore isn't such a line: each has a colour of its own.
    while lines.len() > 1 && lines.last() == Some(&(Text::empty(), u32::MAX)) {
        lines.pop();
    }
    lines
}
