//! Plays animations: `animation/AnimationController` of the original, step for step.
use crate::animation::{InstructionMarker, Markers, ParticleMarker, SoundMarker};
use crate::easing::EasingType;
use crate::manager::Manager;
use crate::math::{Actor, Variable, VariableValue, clamp};
use crate::point::AnimationPoint;
use crate::raw_animation::RawAnimation;
use crate::render_state::{DataTicket, RenderState, TicketData, tickets};
use crate::said::say;
use crate::subject::Subject;
use crate::timeline::Timeline;
use std::collections::HashMap;
use std::sync::Arc;

/// What a handler answers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlayState {
    Continue,
    Pause,
    Stop,
}

/// Decides in every frame which animation plays.
pub type StateHandler = Arc<dyn Fn(&mut AnimationTest) -> PlayState + Send + Sync>;
/// Hears a marker of the animation file when its moment comes.
pub type MarkerHandler<M> = Arc<dyn Fn(&MarkerEvent<M>) + Send + Sync>;

/// What a state handler can see and do.
pub struct AnimationTest<'a> {
    pub subject: &'a dyn Subject,
    pub state: &'a RenderState,
    /// The data a mod keeps with this one block, mob or item.
    pub instance_data: &'a TicketData,
    pub controller: &'a mut AnimationController,
}

impl AnimationTest<'_> {
    pub fn is_moving(&self) -> bool {
        self.state.get_or(&tickets::IS_MOVING, false)
    }
    pub fn set_and_continue(&mut self, animation: &RawAnimation) -> PlayState {
        self.controller.set_animation(animation);
        PlayState::Continue
    }
    pub fn is_current_animation(&self, animation: &RawAnimation) -> bool {
        self.controller.current_raw_animation() == Some(animation)
    }
    pub fn is_current_animation_stage(&self, name: &str) -> bool {
        self.controller.animation_point().is_some_and(|p| p.animation.name == name)
    }
    pub fn data<T: Send + Sync + 'static>(&self, ticket: &DataTicket<T>) -> Option<&T> {
        self.state.get(ticket)
    }
}

/// A marker whose moment has come.
pub struct MarkerEvent<'a, M> {
    pub subject: &'a dyn Subject,
    pub state: &'a RenderState,
    pub controller: &'a AnimationController,
    pub marker: &'a M,
}

/// What a frame needs to move the bones as one controller wants.
#[derive(Clone)]
pub struct ControllerState {
    pub animation_point: AnimationPoint,
    /// Where it's going over from.
    pub prev_point: Option<AnimationPoint>,
    /// In seconds, or -1 when it isn't going over.
    pub transition_time: f64,
    pub transition_ticks: i32,
    pub additive: bool,
    pub easing_override: Option<EasingType>,
    pub(crate) queries: Arc<[(Arc<Variable>, f64)]>,
}

impl ControllerState {
    /// Only this moment, without a controller: to work out a formula.
    pub fn at(point: AnimationPoint) -> Self {
        Self {
            animation_point: point,
            prev_point: None,
            transition_time: -1.0,
            transition_ticks: 0,
            additive: false,
            easing_override: None,
            queries: Arc::new([]),
        }
    }
    /// The answer that was asked for this frame. 0 when nobody asked.
    pub(crate) fn query_value(&self, variable: &Arc<Variable>) -> f64 {
        self.queries.iter().find(|(v, _)| Arc::ptr_eq(v, variable)).map_or(0.0, |(_, value)| *value)
    }
}

const NOT_TRIGGERED: f64 = -1.0;
const NOT_ANIMATING: f64 = -1.0;
const FINISHED: f64 = -2.0;

/// Plays one row of animations at a time. A mob can have several, each for its own part of what it does.
#[derive(Clone)]
pub struct AnimationController {
    name: String,
    handler: StateHandler,
    triggerable: HashMap<String, RawAnimation>,
    on_sound: Option<MarkerHandler<SoundMarker>>,
    on_particle: Option<MarkerHandler<ParticleMarker>>,
    on_instruction: Option<MarkerHandler<InstructionMarker>>,
    additive: bool,
    transition_ticks: i32,
    speed: f64,
    handles_triggered: bool,
    easing_override: Option<EasingType>,
    timeline: Option<Timeline>,
    play_state: PlayState,
    raw: Option<RawAnimation>,
    from_point: Option<AnimationPoint>,
    point: Option<AnimationPoint>,
    time: f64,
    last_age: f64,
    triggered_at: f64,
}

/// Finds an animation of the thing that is drawn.
pub type FindAnimation<'a> = &'a dyn Fn(&str) -> Option<Arc<crate::animation::Animation>>;

/// One frame of one thing.
pub(crate) struct Moment<'a> {
    pub subject: &'a dyn Subject,
    pub state: &'a RenderState,
    pub instance_data: &'a TicketData,
    pub first_render_tick: f64,
    pub find: FindAnimation<'a>,
}

impl AnimationController {
    pub fn new(name: &str, transition_ticks: i32, handler: impl Fn(&mut AnimationTest) -> PlayState + Send + Sync + 'static) -> Self {
        Self {
            name: name.to_owned(),
            handler: Arc::new(handler),
            triggerable: HashMap::new(),
            on_sound: None,
            on_particle: None,
            on_instruction: None,
            additive: false,
            transition_ticks,
            speed: 1.0,
            handles_triggered: false,
            easing_override: None,
            timeline: None,
            play_state: PlayState::Stop,
            raw: None,
            from_point: None,
            point: None,
            time: NOT_ANIMATING,
            last_age: 0.0,
            triggered_at: NOT_TRIGGERED,
        }
    }

    // How it's set up.

    pub fn on_sound(mut self, handler: impl Fn(&MarkerEvent<SoundMarker>) + Send + Sync + 'static) -> Self {
        self.on_sound = Some(Arc::new(handler));
        self
    }
    pub fn on_particle(mut self, handler: impl Fn(&MarkerEvent<ParticleMarker>) + Send + Sync + 'static) -> Self {
        self.on_particle = Some(Arc::new(handler));
        self
    }
    pub fn on_instruction(mut self, handler: impl Fn(&MarkerEvent<InstructionMarker>) + Send + Sync + 'static) -> Self {
        self.on_instruction = Some(Arc::new(handler));
        self
    }
    /// Its movements come on top of those of the controllers before it.
    pub fn additive(mut self) -> Self {
        self.additive = true;
        self
    }
    /// Its state handler is asked while a triggered animation plays, too.
    pub fn receive_triggered_animations(mut self) -> Self {
        self.handles_triggered = true;
        self
    }
    /// An animation the server can start by its name.
    pub fn triggerable(mut self, name: &str, animation: RawAnimation) -> Self {
        self.triggerable.insert(name.to_owned(), animation);
        self
    }
    pub fn with_speed(mut self, speed: f64) -> Self {
        self.speed = speed;
        self
    }
    pub fn with_easing(mut self, easing: EasingType) -> Self {
        self.easing_override = Some(easing);
        self
    }
    pub fn set_speed(&mut self, speed: f64) {
        self.speed = speed;
    }
    pub fn set_transition_ticks(&mut self, ticks: i32) {
        self.transition_ticks = ticks;
    }
    pub fn set_easing_override(&mut self, easing: Option<EasingType>) {
        self.easing_override = easing;
    }

    // How it stands.

    pub fn name(&self) -> &str {
        &self.name
    }
    pub fn play_state(&self) -> PlayState {
        self.play_state
    }
    pub fn transition_ticks(&self) -> i32 {
        self.transition_ticks
    }
    pub fn speed(&self) -> f64 {
        self.speed
    }
    pub fn timeline(&self) -> Option<&Timeline> {
        self.timeline.as_ref()
    }
    /// In seconds from the start of the row. Below 0: nothing plays.
    pub fn timeline_time(&self) -> f64 {
        self.time
    }
    /// In seconds from the start of this animation.
    pub fn animation_time(&self) -> f64 {
        self.point.as_ref().map_or(0.0, |p| p.anim_time)
    }
    pub fn animation_point(&self) -> Option<&AnimationPoint> {
        self.point.as_ref()
    }
    pub fn current_raw_animation(&self) -> Option<&RawAnimation> {
        self.raw.as_ref()
    }
    pub fn is_playing_triggered_animation(&self) -> bool {
        self.triggered_at >= 0.0 && self.is_animating_bones()
    }
    pub fn has_animation_finished(&self) -> bool {
        self.point.as_ref().is_some_and(AnimationPoint::has_finished)
            && self.timeline.as_ref().is_some_and(|t| self.time >= t.last_animation_end())
    }
    pub fn is_animating_bones(&self) -> bool {
        self.point.is_some() && self.timeline.is_some() && self.time >= 0.0
    }
    pub fn is_transitioning(&self) -> bool {
        self.time >= 0.0 && self.timeline.as_ref().is_some_and(|t| t.stage(self.time).is_transition)
    }
    pub fn is_triggered_animation(&self, name: &str) -> bool {
        self.raw.is_some() && self.raw.as_ref() == self.triggerable.get(name)
    }

    // What can be asked of it.

    /// Starts this row, unless it's the one that plays already.
    pub fn set_animation(&mut self, animation: &RawAnimation) {
        if animation.stages().is_empty() {
            say!("Tried to set an empty or null animation on controller {}!", self.name);
            return;
        }
        if self.raw.as_ref() == Some(animation) {
            return;
        }
        self.start(animation.clone());
        self.triggered_at = NOT_TRIGGERED;
    }
    fn start(&mut self, animation: RawAnimation) {
        self.raw = Some(animation);
        let point = self.point.take();
        self.from_point = if self.time > 0.0 { point } else { None };
    }
    /// Starts one of the triggerable animations. `now` is `Frame::current_tick`.
    pub fn trigger_animation(&mut self, name: &str, now: f64) -> bool {
        let Some(animation) = self.triggerable.get(name).cloned() else { return false };
        self.start(animation);
        self.triggered_at = now;
        self.play_state = PlayState::Continue;
        true
    }
    pub fn stop_triggered_animation(&mut self) -> bool {
        if self.triggered_at == NOT_TRIGGERED {
            return false;
        }
        self.triggered_at = NOT_TRIGGERED;
        match (&self.timeline, &mut self.point, &self.raw) {
            (Some(timeline), Some(point), Some(_)) => {
                self.time = timeline.last_animation_end();
                point.loop_type = crate::raw_animation::LoopType::PlayOnce;
            }
            _ => self.reset(),
        }
        true
    }
    /// Puts the animation that plays at this many seconds. Below 0 is a mistake, and Java stops the game at it. Here it's 0.
    pub fn set_animation_time(&mut self, time: f64) {
        let time = if time < 0.0 { 0.0 } else { time };
        match (&self.timeline, &self.point) {
            (Some(timeline), Some(point)) if self.time >= 0.0 => {
                let mut stage = &timeline.stages()[timeline.animation_stage(self.time)];
                if !Arc::ptr_eq(&stage.animation, &point.animation) {
                    stage = &timeline.stages()[timeline.animation_stage(0.0)];
                }
                self.time = crate::math::java_min(stage.start + time, stage.end);
            }
            _ => self.time = time + f64::from(self.transition_ticks as f32 / 20.0),
        }
    }
    pub fn set_timeline_time(&mut self, time: f64) {
        self.time = time;
    }
    pub fn reset(&mut self) {
        self.play_state = PlayState::Stop;
        self.from_point = None;
        self.point = None;
        self.timeline = None;
        self.raw = None;
        self.time = 0.0;
        self.triggered_at = NOT_TRIGGERED;
    }

    // What happens in every frame.

    pub(crate) fn extract(&mut self, moment: &Moment) -> Option<ControllerState> {
        self.check(moment);
        if !self.is_animating_bones() {
            return None;
        }
        let (point, timeline) = (self.point.clone()?, self.timeline.as_ref()?);
        let actor = Actor {
            subject: moment.subject,
            state: moment.state,
            controller_speed: self.speed,
            render_time: moment.first_render_tick - moment.state.age,
        };
        let mut queries: Vec<(Arc<Variable>, f64)> = Vec::new();
        let from = self.from_point.iter().flat_map(|p| &p.animation.used_variables);
        for variable in point.animation.used_variables.iter().chain(from) {
            if let VariableValue::Actor(answer) = variable.value()
                && !queries.iter().any(|(v, _)| Arc::ptr_eq(v, variable))
            {
                queries.push((variable.clone(), answer(&actor)));
            }
        }
        Some(ControllerState {
            prev_point: self.from_point.clone(),
            transition_time: timeline.transition_time(self.time),
            transition_ticks: timeline.transition_length(),
            additive: self.additive,
            easing_override: self.easing_override.clone(),
            queries: queries.into(),
            animation_point: point,
        })
    }

    fn check(&mut self, moment: &Moment) {
        let was_stopped = self.play_state == PlayState::Stop;
        let transition_ticks = self.transition_ticks;
        let prev_raw = self.raw.clone();
        let prev_speed = self.speed;
        let prev_time = self.time;
        let (age, partial) = (moment.state.age, moment.state.partial_tick);
        let delta = if self.play_state == PlayState::Pause || partial == 1.0 {
            0.0
        } else {
            (later_tick(age, self.last_age) - self.last_age) / 20.0 * prev_speed
        };
        self.time = match &self.timeline {
            None => NOT_ANIMATING,
            Some(_) if self.time < 0.0 => self.time,
            Some(timeline) => clamp(self.time + delta, 0.0, timeline.total_time()),
        };
        if partial != 1.0 || moment.state.frame.partial_tick == 1.0 {
            self.last_age = age;
        }
        if self.triggered_at == NOT_TRIGGERED || self.handles_triggered {
            let handler = self.handler.clone();
            let Moment { subject, state, instance_data, .. } = *moment;
            self.play_state = handler(&mut AnimationTest { subject, state, instance_data, controller: self });
        }
        // Is it past an end, and does time run towards the row again?
        let coming_back = |time: f64| (delta < 0.0) == (time == FINISHED);
        if self.play_state != PlayState::Stop {
            if self.point.is_none() || self.timeline.is_none() || prev_raw != self.raw {
                self.begin(moment, prev_speed, transition_ticks);
            } else if self.time >= 0.0 || coming_back(self.time) {
                self.go_on(moment, prev_time, delta);
            } else if was_stopped {
                self.time = 0.0;
                self.put_point();
            }
        } else if !was_stopped {
            if self.time >= 0.0 {
                self.time = self.timeline.as_ref().map_or(NOT_ANIMATING, Timeline::last_animation_end);
                self.put_point();
            }
        } else if self.point.is_some() && self.timeline.is_some() && (self.time >= 0.0 || coming_back(self.time)) {
            self.go_on(moment, prev_time, delta);
        }
    }

    fn put_point(&mut self) {
        self.point = self.timeline.as_ref().map(|t| t.point(self.time, self.point.as_ref(), self.easing_override.as_ref()));
    }

    fn begin(&mut self, moment: &Moment, prev_speed: f64, prev_transition_ticks: i32) {
        let Some(raw) = &self.raw else { return };
        let offset = if self.triggered_at >= 0.0 {
            (later_tick(moment.state.frame.current_tick, self.triggered_at) - self.triggered_at) / 20.0 * prev_speed
        } else {
            0.0
        };
        let ticks = if self.triggered_at > 0.0 { prev_transition_ticks } else { self.transition_ticks };
        self.timeline = Timeline::new(raw, ticks, moment.find);
        if self.timeline.is_none() {
            return;
        }
        self.time = offset;
        self.put_point();
        if offset > 0.0 {
            self.call_markers(moment, 0.0, offset);
        }
        self.warn_without_handlers();
    }

    fn go_on(&mut self, moment: &Moment, prev_time: f64, advanced: f64) {
        let (Some(timeline), Some(point)) = (self.timeline.clone(), self.point.clone()) else { return };
        if advanced == 0.0 {
            return;
        }
        let back = advanced < 0.0;
        if self.time < 0.0 && back == (self.time == FINISHED) {
            self.time = if back { timeline.total_time() } else { 0.0 };
        }
        let (prev_index, index) = (timeline.animation_stage(prev_time), timeline.animation_stage(self.time));
        let (prev, current) = (&timeline.stages()[prev_index], &timeline.stages()[index]);
        if prev_index != index {
            self.from_point = None;
        }
        if prev_index != index || self.time >= current.end {
            let before_loop = self.time;
            if self.play_state != PlayState::Stop && !back && point.loop_type.keeps_playing(self, prev, moment.state) {
                self.call_markers(moment, prev_time, prev.end);
                self.put_point();
                self.from_point = None;
                if self.time > prev.start && self.time < crate::math::java_min(before_loop, prev.end) {
                    self.call_markers(moment, prev.start, self.time);
                }
                return;
            }
            if prev_time < current.end && self.time < timeline.last_animation_end() {
                self.from_point = if prev_time < self.time {
                    self.point.clone()
                } else {
                    Some(timeline.point(current.end, None, self.easing_override.as_ref()))
                };
            }
        }
        self.call_markers(moment, prev_time, self.time);
        self.put_point();
        if if advanced > 0.0 { self.time >= timeline.total_time() } else { self.time == 0.0 } {
            self.time = if back { NOT_ANIMATING } else { FINISHED };
        }
    }

    fn call_markers(&self, moment: &Moment, from: f64, to: f64) {
        let Some(timeline) = &self.timeline else { return };
        self.call(moment, timeline, from, to, &self.on_sound, |m| &m.sounds, |m| m.time);
        self.call(moment, timeline, from, to, &self.on_particle, |m| &m.particles, |m| m.time);
        self.call(moment, timeline, from, to, &self.on_instruction, |m| &m.instructions, |m| m.time);
    }

    #[allow(clippy::too_many_arguments)]
    fn call<M>(
        &self,
        moment: &Moment,
        timeline: &Timeline,
        from: f64,
        to: f64,
        handler: &Option<MarkerHandler<M>>,
        of: impl Fn(&Markers) -> &Vec<M>,
        time: impl Fn(&M) -> f64,
    ) {
        let Some(handler) = handler else { return };
        let (min, max) = (from.min(to), from.max(to));
        let mut found: Vec<&M> = Vec::new();
        for stage in timeline.stages() {
            if stage.start > max {
                break;
            }
            if stage.end > min && !stage.is_transition {
                let start = (min - stage.start).max(0.0);
                let end = stage.animation.length.min(max - stage.start);
                let markers = of(&stage.animation.markers).iter().take_while(|m| time(m) <= end);
                found.extend(markers.filter(|m| time(m) > start || start == 0.0));
            }
        }
        if to < from {
            found.reverse();
        }
        for marker in found {
            handler(&MarkerEvent { subject: moment.subject, state: moment.state, controller: self, marker });
        }
    }

    fn warn_without_handlers(&self) {
        for stage in self.timeline.iter().flat_map(Timeline::stages) {
            let (markers, name) = (&stage.animation.markers, &stage.animation.name);
            for (missing, kind) in [
                (!markers.instructions.is_empty() && self.on_instruction.is_none(), "custom"),
                (!markers.sounds.is_empty() && self.on_sound.is_none(), "sound"),
                (!markers.particles.is_empty() && self.on_particle.is_none(), "particle"),
            ] {
                if missing {
                    let me = &self.name;
                    say!("AnimationController {me} loaded animation {name} with {kind} instruction keyframe markers, but no {kind} instruction handler has been set!");
                }
            }
        }
    }
}

/// Time that seems to run back a little is taken as the next part of the same tick, and more than a tick back as no time at all.
fn later_tick(now: f64, before: f64) -> f64 {
    if now > before {
        now
    } else if now < before - 1.0 {
        before
    } else {
        f64::from(before as i32) + (now - f64::from(now as i32))
    }
}

impl Manager {
    /// `AnimationProcessor.extractControllerStates`: lets every controller do its frame.
    pub fn extract(&mut self, subject: &dyn Subject, state: &RenderState, find: FindAnimation) -> Vec<ControllerState> {
        self.mark_rendered_at(state.age);
        let first_render_tick = self.first_render_tick();
        let (controllers, instance_data) = self.parts();
        let moment = Moment { subject, state, instance_data, first_render_tick, find };
        controllers.iter_mut().filter_map(|controller| controller.extract(&moment)).collect()
    }
}
