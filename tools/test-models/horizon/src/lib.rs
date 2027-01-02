//! A block, a mob, another look for mobs and an item that GeckoLib moves, and a command that starts and stops their movements.
//! The other half is ../neoforge/testmodels/TestModels.java.
use geckolib::network::{Order, Target};
use geckolib::raw_animation::{LoopType, RawAnimation};
use mod_api::{
    Command, CommandArgumentValue, CommandInvocation, EquipmentSlot, Flow, Hooks, RegisterCommandsEvent, Registrar, RegistrationContext,
    RunModCommandEvent, ServerHost, Text,
};

/// What the game calls the item in Java, where a thing like it goes by the name of its class.
const WAND: &str = "testmodels.TestModels$Wand0";

#[derive(Default)]
struct Mod;

#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, registrar: &mut dyn Registrar, _: &RegistrationContext) {
        registrar.block_entity_type("model").blocks(&["model"]).build();
    }
    fn register_commands(&self, _: &mut dyn ServerHost, event: &mut RegisterCommandsEvent<'_>) {
        event.commands.push(Command::new("testmodels <what:word> <how:word>"));
    }
    fn run_mod_command(&self, host: &mut dyn ServerHost, event: &mut RunModCommandEvent<'_>) -> Flow {
        let (Some(CommandArgumentValue::String(what)), Some(CommandArgumentValue::String(how))) =
            (event.command.argument("what"), event.command.argument("how"))
        else {
            return Flow::Continue;
        };
        let done = match target(host, event.command, what) {
            None => Err("nothing here"),
            Some(target) => match order(how) {
                None => Err("no such order"),
                Some(None) => Ok(()),
                Some(Some(order)) => target.send(host, &order).map_err(|_| "it could not be sent"),
            },
        };
        match done {
            Ok(()) => drop(host.commands().feedback(Text::literal("done"))),
            Err(why) => drop(host.mod_command_fail(Text::literal(why))),
        }
        Flow::Cancel
    }
}

fn long() -> RawAnimation {
    RawAnimation::begin().then_loop("go").then_wait(300).then("hit", LoopType::PlayOnce).then_play_and_hold("end")
}

/// `None` for a word that isn't one, and nothing in it when only the item gets its number.
fn order(how: &str) -> Option<Option<Order>> {
    let begin = RawAnimation::begin;
    Some(Some(match how {
        "start" => Order::trigger(Some("main"), "go"),
        "find" => Order::trigger(None, "hit"),
        "unknown" => Order::trigger(Some("nobody"), "nothing é😀"),
        "end" => Order::stop_triggered(Some("main"), Some("go")),
        "end_controller" => Order::stop_triggered(Some("main"), None),
        "end_animation" => Order::stop_triggered(None, Some("go")),
        "end_all" => Order::stop_triggered(None, None),
        "play" => Order::Play(begin().then_play("go")),
        "once" => Order::Play(begin().then("go", LoopType::PlayOnce)),
        "loop" => Order::Play(begin().then_loop("go")),
        "hold" => Order::Play(begin().then_play_and_hold("go")),
        "long" => Order::Play(long()),
        "empty" => Order::Play(begin()),
        "still" => Order::StopPlaying("go".to_owned()),
        "still_long" => Order::StopPlaying(long().key()),
        "number" => return Some(None),
        _ => return None,
    }))
}

fn target(host: &mut dyn ServerHost, command: &CommandInvocation, what: &str) -> Option<Target> {
    if what == "block" {
        let level = command.dimension.id(host).and_then(|id| host.level(&id))?;
        let pos = command.position.map(|at| at.floor() as i32);
        let block = level.block(host, pos)?;
        return (block.id(host) == "testmodels:model").then_some(Target::Block(level, pos));
    }
    let entity = command.entity?;
    if what == "other" {
        return Some(Target::Replaced(entity));
    }
    if what == "mob" {
        return (entity.kind(host)?.id(host).to_string() == "testmodels:mob").then_some(Target::Entity(entity));
    }
    let slot = match what {
        "item" => EquipmentSlot::MainHand,
        "worn" => EquipmentSlot::Head,
        _ => return None,
    };
    let living = host.living(entity)?;
    let mut stack = living.equipment(host, slot)?;
    if stack.item().id(host).to_string() != "testmodels:wand" {
        return None;
    }
    let id = geckolib::item::get_or_assign_id(&mut stack);
    living.set_equipment(host, slot, Some(stack)).ok()?;
    Some(Target::Singleton { name: WAND.to_owned(), id: if slot == EquipmentSlot::Head { -id } else { id }, near: entity })
}
