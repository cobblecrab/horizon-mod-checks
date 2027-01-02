//! What a click does to two blocks after it did nothing to the frame itself: a plant goes in a flower pot or comes out, and the rings of a target
//! get another colour. `FramedFlowerPotBlock.useItemOn`, `FramedTargetBlock.useItemOn`.
use mod_api::{BlockClick, BlockKey, ClientHost, GameEventContext, Hand, Host, InteractionResult, ItemStack, PlayerRef, ServerHost, SoundPlay, SoundSource, StatType};

use crate::entity::{Placed, in_tag, is, pot_of, take_one};
use crate::frame::Special;
use crate::tables::Block;
use crate::{blueprint, giving};

const DYED: &str = "minecraft:item.dye.use";

pub fn is_pot(block: &Block) -> bool {
    block.id == "framedblocks:framed_flower_pot"
}

/// The plant `stack` is, if the game has a pot with it.
fn plant(host: &dyn Host, stack: Option<&ItemStack>) -> Option<BlockKey> {
    host.item_block(stack?.item()).filter(|block| pot_of(host, *block).is_some())
}

/// Whether a click puts a plant in the pot or takes it out.
fn swaps(host: &dyn Host, placed: &Placed, stack: Option<&ItemStack>) -> bool {
    let has = matches!(placed.frame.special, Special::Plant(Some(_)));
    plant(host, stack).is_some() != has
}

pub fn click(host: &mut dyn ServerHost, placed: &mut Placed, player: PlayerRef, hand: Hand, stack: Option<&ItemStack>) -> InteractionResult {
    if !swaps(host, placed, stack) {
        return InteractionResult::Consume;
    }
    if let (Some(plant), Some(stack)) = (plant(host, stack), stack) {
        placed.change(host, |frame| frame.special = Special::Plant(Some(plant)));
        player.award_stat(host, StatType::Custom, "minecraft:pot_flower", 1);
        take_one(host, player, hand, stack);
    } else if let Special::Plant(Some(plant)) = placed.frame.special {
        if let Some(item) = host.block_item(plant) {
            giving::item(host, player, item);
        }
        placed.change(host, |frame| frame.special = Special::Plant(None));
    }
    let told = GameEventContext { source_entity: Some(player.entity()), affected_state: None };
    placed.level.game_event(host, "minecraft:block_change", placed.pos.map(|v| f64::from(v) + 0.5), told);
    InteractionResult::Success
}

/// The same click in the player's own game.
pub fn answer(host: &dyn Host, placed: &Placed, stack: Option<&ItemStack>) -> InteractionResult {
    if swaps(host, placed, stack) { InteractionResult::Success } else { InteractionResult::Consume }
}

/// `DyeColor.getColor`.
fn colour(host: &dyn Host, stack: &ItemStack) -> Option<u8> {
    (0..16).find(|at| {
        let name = blueprint::dye_name(*at);
        is(host, stack, &format!("minecraft:{name}_dye")) || in_tag(host, stack, &format!("c:dyes/{name}"))
    })
}

fn ring(host: &dyn Host, placed: &Placed, player: PlayerRef, stack: &ItemStack) -> Option<u8> {
    let Special::Rings(now) = placed.frame.special else { return None };
    colour(host, stack).filter(|new| *new != now && player.may_build(host).unwrap_or(true))
}

/// The dye isn't used up.
pub fn dye(host: &mut dyn ServerHost, placed: &mut Placed, player: PlayerRef, stack: &ItemStack) -> Option<InteractionResult> {
    let new = ring(host, placed, player, stack)?;
    placed.change(host, |frame| frame.special = Special::Rings(new));
    placed.level.play_sound_except(host, DYED, placed.pos.map(|v| f64::from(v) + 0.5), SoundSource::Blocks, 1.0, 1.0, Some(player));
    let item = stack.item().id(host);
    player.award_stat(host, StatType::Used, &item, 1);
    Some(InteractionResult::Success)
}

/// The player's own game: the target is dyed, and they hear it at once.
pub fn predict(host: &mut dyn ClientHost, click: &BlockClick<'_>) -> Option<InteractionResult> {
    let player = host.player(click.player)?;
    let placed = Placed::at(host, player.entity().level(host)?, click.pos)?;
    ring(host, &placed, player, click.stack?)?;
    let _ = host.play_local_sound(&SoundPlay::at(DYED, SoundSource::Blocks, click.pos.map(|v| f64::from(v) + 0.5)), 0);
    Some(InteractionResult::Success)
}
