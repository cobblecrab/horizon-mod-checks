//! A row of animations laid out in time: `animation/state/AnimationTimeline` of the original.
use crate::animation::Animation;
use crate::easing::EasingType;
use crate::point::AnimationPoint;
use crate::raw_animation::{LoopType, RawAnimation};
use std::sync::Arc;

/// One piece of the row: an animation, or the going over to the next one.
#[derive(Clone)]
pub struct Stage {
    /// In seconds.
    pub start: f64,
    pub end: f64,
    pub is_transition: bool,
    pub animation: Arc<Animation>,
    pub loop_type: LoopType,
}

/// Never empty.
#[derive(Clone)]
pub struct Timeline(Arc<[Stage]>);

impl Timeline {
    /// `find` looks an animation up by its name. The ones that aren't there are left out.
    pub fn new(raw: &RawAnimation, transition_ticks: i32, find: &dyn Fn(&str) -> Option<Arc<Animation>>) -> Option<Self> {
        // A float in Java: 3 ticks are 0.15000000596 seconds.
        let transition = f64::from(transition_ticks as f32 / 20.0);
        let mut stages: Vec<Stage> = Vec::new();
        let mut now = 0.0;
        for stage in raw.stages() {
            let animation = if stage.is_wait {
                Some(Arc::new(Animation::wait(f64::from(stage.wait_ticks))))
            } else {
                find(&stage.name)
            };
            let Some(animation) = animation else { continue };
            if transition > 0.0 {
                stages.push(going_over(now, transition, animation.clone()));
                now += transition;
            }
            let end = now + animation.length;
            stages.push(Stage { start: now, end, is_transition: false, animation, loop_type: stage.loop_type.clone() });
            now = end;
        }
        // With a transition and no animation at all, Java stops the game here. Here nothing plays, as it does without a transition.
        let last = stages.last()?.animation.clone();
        if transition > 0.0 {
            stages.push(going_over(now, transition, last));
        }
        Some(Self(stages.into()))
    }

    pub fn stages(&self) -> &[Stage] {
        &self.0
    }
    fn last(&self) -> &Stage {
        &self.0[self.0.len() - 1]
    }
    pub fn last_animation_end(&self) -> f64 {
        let last = self.last();
        if last.is_transition { last.start } else { last.end }
    }
    pub fn total_time(&self) -> f64 {
        self.last().end
    }
    pub fn stage_index(&self, time: f64) -> usize {
        self.0.iter().position(|s| time < s.end).unwrap_or(self.0.len() - 1)
    }
    pub fn stage(&self, time: f64) -> &Stage {
        &self.0[self.stage_index(time)]
    }
    /// How long going over takes, in ticks.
    pub fn transition_length(&self) -> i32 {
        let first = &self.0[0];
        if first.is_transition { (first.end * 20.0).ceil() as i32 } else { 0 }
    }
    /// How far it is in going over. -1 when it isn't.
    pub fn transition_time(&self, time: f64) -> f64 {
        let stage = self.stage(time);
        if stage.is_transition { time - stage.start } else { -1.0 }
    }
    /// The animation at this moment, or the one it's going over to. After the last animation it's that one.
    pub fn animation_stage(&self, time: f64) -> usize {
        self.beside(self.stage_index(time))
    }
    fn beside(&self, index: usize) -> usize {
        match &self.0[index] {
            stage if !stage.is_transition => index,
            _ if index >= self.0.len() - 1 => index - 1,
            _ => index + 1,
        }
    }

    pub fn point(&self, time: f64, existing: Option<&AnimationPoint>, easing: Option<&EasingType>) -> AnimationPoint {
        let index = self.stage_index(time);
        let mut at = time - self.0[index].start;
        let stage = &self.0[self.beside(index)];
        if self.0[index].is_transition {
            at = if index >= self.0.len() - 1 { stage.end } else { stage.start - f64::from(self.transition_length()) / 20.0 };
        }
        if let Some(point) = existing
            && Arc::ptr_eq(&point.animation, &stage.animation)
        {
            let existing = stage.start + point.anim_time;
            if self.total_time() - existing >= existing {
                return point.next(at);
            }
        }
        AnimationPoint::new(stage.animation.clone(), easing.cloned(), stage.loop_type.clone(), at)
    }
}

fn going_over(start: f64, length: f64, animation: Arc<Animation>) -> Stage {
    // What happens at its end is never asked of a transition.
    Stage { start, end: start + length, is_transition: true, animation, loop_type: LoopType::PlayOnce }
}
