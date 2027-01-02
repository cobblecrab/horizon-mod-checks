//! Names of animations that many mods share, and controllers that play them: `constant/DefaultAnimations`.
use crate::controller::{AnimationController, AnimationTest, PlayState};
use crate::math::DEG_TO_RAD;
use crate::pose::Pose;
use crate::raw_animation::RawAnimation;
use crate::render_state::{RenderState, tickets};
use std::sync::LazyLock;

type Ready = LazyLock<RawAnimation>;

pub static ITEM_ON_USE: Ready = Ready::new(|| RawAnimation::begin().then_play("item.use"));
pub static IDLE: Ready = Ready::new(|| RawAnimation::begin().then_loop("misc.idle"));
pub static IDLE_FLYING: Ready = Ready::new(|| RawAnimation::begin().then_loop("misc.idle.flying"));
pub static LIVING: Ready = Ready::new(|| RawAnimation::begin().then_loop("misc.living"));
pub static SPAWN: Ready = Ready::new(|| RawAnimation::begin().then_play("misc.spawn"));
pub static DIE: Ready = Ready::new(|| RawAnimation::begin().then_play("misc.die"));
pub static INTERACT: Ready = Ready::new(|| RawAnimation::begin().then_play("misc.interact"));
pub static DEPLOY: Ready = Ready::new(|| RawAnimation::begin().then_play("misc.deploy"));
pub static REST: Ready = Ready::new(|| RawAnimation::begin().then_play("misc.rest"));
pub static SIT: Ready = Ready::new(|| RawAnimation::begin().then_play_and_hold("misc.sit"));
pub static WALK: Ready = Ready::new(|| RawAnimation::begin().then_loop("move.walk"));
pub static SWIM: Ready = Ready::new(|| RawAnimation::begin().then_loop("move.swim"));
pub static RUN: Ready = Ready::new(|| RawAnimation::begin().then_loop("move.run"));
pub static DRIVE: Ready = Ready::new(|| RawAnimation::begin().then_loop("move.drive"));
pub static FLY: Ready = Ready::new(|| RawAnimation::begin().then_loop("move.fly"));
pub static CRAWL: Ready = Ready::new(|| RawAnimation::begin().then_loop("move.crawl"));
pub static JUMP: Ready = Ready::new(|| RawAnimation::begin().then_play("move.jump"));
pub static SNEAK: Ready = Ready::new(|| RawAnimation::begin().then_loop("move.sneak"));
pub static DIVE: Ready = Ready::new(|| RawAnimation::begin().then_play_and_hold("move.dive"));
pub static ATTACK_CAST: Ready = Ready::new(|| RawAnimation::begin().then_play("attack.cast"));
pub static ATTACK_SWING: Ready = Ready::new(|| RawAnimation::begin().then_play("attack.swing"));
pub static ATTACK_THROW: Ready = Ready::new(|| RawAnimation::begin().then_play("attack.throw"));
pub static ATTACK_PUNCH: Ready = Ready::new(|| RawAnimation::begin().then_play("attack.punch"));
pub static ATTACK_BITE: Ready = Ready::new(|| RawAnimation::begin().then_play("attack.bite"));
pub static ATTACK_SLAM: Ready = Ready::new(|| RawAnimation::begin().then_play("attack.slam"));
pub static ATTACK_STOMP: Ready = Ready::new(|| RawAnimation::begin().then_play("attack.stomp"));
pub static ATTACK_STRIKE: Ready = Ready::new(|| RawAnimation::begin().then_play("attack.strike"));
pub static ATTACK_FLYING_ATTACK: Ready = Ready::new(|| RawAnimation::begin().then_play("attack.flying_attack"));
pub static ATTACK_SHOOT: Ready = Ready::new(|| RawAnimation::begin().then_play("attack.shoot"));
pub static ATTACK_BLOCK: Ready = Ready::new(|| RawAnimation::begin().then_play("attack.block"));
pub static ATTACK_CHARGE: Ready = Ready::new(|| RawAnimation::begin().then_play("attack.charge"));
pub static ATTACK_CHARGE_END: Ready = Ready::new(|| RawAnimation::begin().then_play("attack.charge_end"));
pub static ATTACK_POWERUP: Ready = Ready::new(|| RawAnimation::begin().then_play("attack.powerup"));

/// Does nothing by itself, and waits to be triggered.
pub fn trigger_only() -> AnimationController {
    AnimationController::new("Actions", 0, |_| PlayState::Stop)
}
/// Plays what `choose` answers, or nothing.
pub fn basic_predicate(choose: impl Fn(&AnimationTest) -> Option<RawAnimation> + Send + Sync + 'static) -> AnimationController {
    AnimationController::new("Generic", 0, move |test| match choose(test) {
        Some(animation) => test.set_and_continue(&animation),
        None => PlayState::Stop,
    })
}
fn either(name: &str, moving: &'static Ready, still: &'static Ready) -> AnimationController {
    AnimationController::new(name, 0, move |test| test.set_and_continue(if test.is_moving() { moving } else { still }))
}
fn moving(name: &str, animation: &'static Ready) -> AnimationController {
    AnimationController::new(name, 0, move |test| if test.is_moving() { test.set_and_continue(animation) } else { PlayState::Stop })
}
pub fn generic_living() -> AnimationController {
    AnimationController::new("Living", 0, |test| test.set_and_continue(&LIVING))
}
pub fn generic_death() -> AnimationController {
    AnimationController::new("Death", 0, |test| {
        if test.state.get_or(&tickets::IS_DEAD_OR_DYING, false) { test.set_and_continue(&DIE) } else { PlayState::Stop }
    })
}
pub fn generic_idle() -> AnimationController {
    AnimationController::new("Idle", 0, |test| test.set_and_continue(&IDLE))
}
pub fn spawn(ticks: i32) -> AnimationController {
    AnimationController::new("Spawn", 0, move |test| {
        if test.state.age <= f64::from(ticks) { test.set_and_continue(&SPAWN) } else { PlayState::Stop }
    })
}
pub fn generic_walk() -> AnimationController {
    moving("Walk", &WALK)
}
pub fn generic_attack(animation: RawAnimation) -> AnimationController {
    AnimationController::new("Attack", 0, move |test| {
        if test.state.get_or(&tickets::SWINGING_ARM, false) { test.set_and_continue(&animation) } else { PlayState::Stop }
    })
}
pub fn generic_walk_idle() -> AnimationController {
    either("Walk/Idle", &WALK, &IDLE)
}
pub fn generic_swim() -> AnimationController {
    moving("Swim", &SWIM)
}
pub fn generic_swim_idle() -> AnimationController {
    either("Swim/Idle", &SWIM, &IDLE)
}
pub fn generic_fly() -> AnimationController {
    moving("Fly", &FLY)
}
pub fn generic_fly_idle() -> AnimationController {
    either("Fly/Idle", &FLY, &IDLE)
}
/// `on_ground` answers whether the mob stands or walks on something.
pub fn generic_walk_fly_idle(on_ground: impl Fn(&AnimationTest) -> bool + Send + Sync + 'static) -> AnimationController {
    AnimationController::new("Walk/Fly/Idle", 0, move |test| {
        let animation = match (on_ground(test), test.is_moving()) {
            (true, true) => &WALK,
            (true, false) => &IDLE,
            (false, true) => &FLY,
            (false, false) => &IDLE_FLYING,
        };
        test.set_and_continue(animation)
    })
}
pub fn generic_walk_run_idle() -> AnimationController {
    AnimationController::new("Walk/Run/Idle", 0, |test| {
        let animation = match (test.is_moving(), test.state.get_or(&tickets::SPRINTING, false)) {
            (false, _) => &IDLE,
            (true, true) => &RUN,
            (true, false) => &WALK,
        };
        test.set_and_continue(animation)
    })
}

/// Turns a bone to where the mob looks.
pub fn head_rotation(pose: &mut Pose, state: &RenderState, bone: &str) {
    if let Some(bone) = pose.bone(bone) {
        bone.rotate[0] = -state.get_or(&tickets::ENTITY_PITCH, 0.0_f32) * DEG_TO_RAD;
        bone.rotate[1] = -state.get_or(&tickets::ENTITY_YAW, 0.0_f32) * DEG_TO_RAD;
    }
}
