//! An animation as the game plays it: `cache/animation` of the original.
use crate::easing::EasingType;
use crate::math::{MathValue, Variable};
use crate::raw_animation::{LoopType, WAIT};
use std::sync::Arc;

pub struct Keyframe {
    /// The moment this keyframe is reached, in seconds.
    pub time: f64,
    /// How long the way to it takes.
    pub length: f64,
    pub from: MathValue,
    pub to: MathValue,
    pub easing: EasingType,
    pub args: Vec<MathValue>,
}

/// The keyframes of x, y and z.
pub type KeyframeStack = [Vec<Keyframe>; 3];

pub struct BoneAnimation {
    pub bone: String,
    /// In the order of `Transform`: scale, rotation, position.
    pub frames: [KeyframeStack; 3],
}

/// A sound to play at a moment.
#[derive(Clone, Debug, PartialEq)]
pub struct SoundMarker {
    pub time: f64,
    pub sound: String,
    pub locator: Option<String>,
}

/// Particles to show at a moment.
#[derive(Clone, Debug, PartialEq)]
pub struct ParticleMarker {
    pub time: f64,
    pub effect: String,
    pub locator: Option<String>,
}

/// Something else the mod does at a moment.
#[derive(Clone, Debug, PartialEq)]
pub struct InstructionMarker {
    pub time: f64,
    pub instructions: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Markers {
    pub sounds: Vec<SoundMarker>,
    pub particles: Vec<ParticleMarker>,
    pub instructions: Vec<InstructionMarker>,
}

pub struct Animation {
    pub name: String,
    /// In seconds.
    pub length: f64,
    pub loop_type: LoopType,
    pub bones: Vec<BoneAnimation>,
    pub used_variables: Vec<Arc<Variable>>,
    pub markers: Markers,
}

impl Animation {
    pub fn new(name: String, length: f64, loop_type: LoopType, bones: Vec<BoneAnimation>, markers: Markers) -> Self {
        let mut used_variables = Vec::new();
        for frame in bones.iter().flat_map(|b| b.frames.iter().flatten().flatten()) {
            for value in [&frame.from, &frame.to].into_iter().chain(&frame.args) {
                if value.is_mutable() {
                    value.used_variables(&mut used_variables);
                }
            }
        }
        Self { name, length, loop_type, bones, used_variables, markers }
    }

    /// An animation in which nothing happens. `RawAnimation::then_wait` counts in ticks and this in seconds, and the original hands
    /// the one to the other as it is: a wait of 20 ticks takes 20 seconds.
    pub fn wait(length: f64) -> Self {
        Self::new(WAIT.to_owned(), length, LoopType::PlayOnce, Vec::new(), Markers::default())
    }
}
