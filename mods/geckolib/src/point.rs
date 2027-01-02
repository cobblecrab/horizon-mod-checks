//! Where an animation is: `animation/state/AnimationPoint` of the original.
use crate::animation::{Animation, Keyframe};
use crate::easing::EasingType;
use crate::math::{clamp, nearly};
use crate::raw_animation::LoopType;
use std::sync::Arc;
use std::sync::atomic::{AtomicI32, Ordering::Relaxed};

/// Which movement of a bone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Transform {
    Scale = 0,
    Rotation = 1,
    Translation = 2,
}

impl Transform {
    /// The value of a bone that isn't moved.
    pub fn default_value(self) -> f32 {
        if self == Self::Scale { 1.0 } else { 0.0 }
    }
}

const NO_KEYFRAME: i32 = -2;
const BEFORE_FIRST: i32 = -1;

/// For each bone, movement and axis: the keyframe it's at.
type Places = Arc<[[[AtomicI32; 3]; 3]]>;

/// A moment in an animation. The original gives the next moment the same list of places and changes it there, so an earlier moment
/// that is kept, to go over from it to something else, changes along. That shows, so it's the same here.
#[derive(Clone)]
pub struct AnimationPoint {
    pub animation: Arc<Animation>,
    pub easing_override: Option<EasingType>,
    pub loop_type: LoopType,
    /// In seconds.
    pub anim_time: f64,
    places: Places,
}

impl AnimationPoint {
    pub fn new(animation: Arc<Animation>, easing_override: Option<EasingType>, loop_type: LoopType, time: f64) -> Self {
        let anim_time = clamp(time, 0.0, animation.length);
        let places = animation.bones.iter().map(|_| Default::default()).collect();
        let point = Self { animation, easing_override, loop_type, anim_time, places };
        point.find_places(false);
        point
    }

    pub fn next(&self, time: f64) -> Self {
        if nearly(time, self.anim_time) {
            return self.clone();
        }
        let anim_time = clamp(time, 0.0, self.animation.length);
        let point = Self { anim_time, ..self.clone() };
        point.find_places(anim_time < self.anim_time);
        point
    }

    pub fn has_finished(&self) -> bool {
        nearly(self.anim_time, self.animation.length)
    }

    pub fn bone(&self, name: &str) -> Option<usize> {
        self.animation.bones.iter().position(|b| b.bone == name)
    }

    /// The keyframe it's at, or the one `offset` further.
    pub fn keyframe(&self, bone: usize, transform: Transform, axis: usize, offset: i32) -> Option<&Keyframe> {
        let frames = &self.animation.bones[bone].frames[transform as usize][axis];
        let at = self.places[bone][transform as usize][axis].load(Relaxed);
        if frames.is_empty() || at == NO_KEYFRAME {
            return None;
        }
        frames.get((at + offset).clamp(0, frames.len() as i32 - 1) as usize)
    }

    fn find_places(&self, reverse: bool) {
        for (bone, places) in self.animation.bones.iter().zip(self.places.iter()) {
            for (stack, places) in bone.frames.iter().zip(places) {
                for (frames, place) in stack.iter().zip(places) {
                    let find = if reverse { find_reverse } else { find_forward };
                    place.store(find(frames, self.anim_time, place.load(Relaxed)), Relaxed);
                }
            }
        }
    }
}

fn find_forward(frames: &[Keyframe], time: f64, start: i32) -> i32 {
    let Some(first) = frames.first() else { return NO_KEYFRAME };
    if first.time > time {
        return BEFORE_FIRST;
    }
    let start = start.max(0) as usize;
    (start..frames.len()).find(|i| frames.get(i + 1).is_some_and(|next| next.time >= time)).unwrap_or(frames.len() - 1) as i32
}

fn find_reverse(frames: &[Keyframe], time: f64, start: i32) -> i32 {
    if frames.is_empty() {
        return NO_KEYFRAME;
    }
    let mut i = start.min(frames.len() as i32 - 1);
    while i >= 1 {
        if frames[i as usize - 1].time <= time {
            return i - 1;
        }
        i -= 1;
    }
    BEFORE_FIRST
}
