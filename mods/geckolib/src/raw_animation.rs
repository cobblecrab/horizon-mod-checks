//! What a mod asks for: which animations, one after the other, and what happens at the end of each.
use crate::controller::AnimationController;
use crate::json::Json;
use crate::render_state::RenderState;
use crate::timeline::Stage;
use std::collections::BTreeMap;
use std::sync::{Arc, PoisonError, RwLock};

/// The name of a stage in which nothing happens.
pub const WAIT: &str = "internal.wait";

/// Decides at the end of a stage. It may put the controller at another time. True: go on playing.
pub type CustomLoop = Arc<dyn Fn(&mut AnimationController, &Stage, &RenderState) -> bool + Send + Sync>;

/// What happens when an animation is over.
#[derive(Clone)]
pub enum LoopType {
    /// Whatever the animation's own file says.
    Default,
    PlayOnce,
    HoldOnLastFrame,
    Loop,
    Custom(CustomLoop),
}

static CUSTOM: RwLock<BTreeMap<String, CustomLoop>> = RwLock::new(BTreeMap::new());

impl LoopType {
    /// `LoopType.register`.
    pub fn register(name: &str, custom: impl Fn(&mut AnimationController, &Stage, &RenderState) -> bool + Send + Sync + 'static) -> Self {
        let custom: CustomLoop = Arc::new(custom);
        CUSTOM.write().unwrap_or_else(PoisonError::into_inner).insert(name.to_owned(), custom.clone());
        Self::Custom(custom)
    }

    /// `LoopType.fromString`: a name nobody knows plays once.
    pub fn named(name: &str) -> Self {
        if let Some(custom) = CUSTOM.read().unwrap_or_else(PoisonError::into_inner).get(name) {
            return Self::Custom(custom.clone());
        }
        match name {
            "hold_on_last_frame" => Self::HoldOnLastFrame,
            "loop" | "true" => Self::Loop,
            _ => Self::PlayOnce,
        }
    }

    /// The name it travels under, as the original's `getId` gives it: of the two names that it knows playing once and repeating by,
    /// the one that its table holds first. `Default` has none: the original can't send it either.
    pub fn id(&self) -> Option<String> {
        Some(match self {
            Self::Default => return None,
            Self::PlayOnce => "false".to_owned(),
            Self::HoldOnLastFrame => "hold_on_last_frame".to_owned(),
            Self::Loop => "true".to_owned(),
            Self::Custom(custom) => {
                let all = CUSTOM.read().unwrap_or_else(PoisonError::into_inner);
                all.iter().find(|(_, c)| Arc::ptr_eq(c, custom))?.0.clone()
            }
        })
    }

    pub(crate) fn from_json(json: Option<&Json>) -> Self {
        match json {
            Some(Json::Bool(true)) => Self::Loop,
            // A number is read as text, and no loop type has a number for a name.
            Some(v @ (Json::String(_) | Json::Number(_))) => Self::named(&v.as_string().unwrap_or_default()),
            _ => Self::PlayOnce,
        }
    }

    pub(crate) fn keeps_playing(&self, controller: &mut AnimationController, stage: &Stage, state: &RenderState) -> bool {
        match self {
            // An animation's own loop type is never `Default`.
            Self::Default => {
                let own = stage.animation.loop_type.clone();
                !matches!(own, Self::Default) && own.keeps_playing(controller, stage, state)
            }
            Self::PlayOnce => false,
            Self::HoldOnLastFrame => {
                controller.set_timeline_time(stage.end);
                true
            }
            Self::Loop => {
                controller.set_timeline_time(stage.start + (controller.timeline_time() - stage.end));
                true
            }
            Self::Custom(custom) => custom(controller, stage, state),
        }
    }
}

impl PartialEq for LoopType {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Custom(a), Self::Custom(b)) => Arc::ptr_eq(a, b),
            _ => std::mem::discriminant(self) == std::mem::discriminant(other),
        }
    }
}

impl std::fmt::Debug for LoopType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&match self {
            Self::PlayOnce => "play_once".to_owned(),
            Self::Loop => "loop".to_owned(),
            other => other.id().unwrap_or_else(|| "default".to_owned()),
        })
    }
}

/// One animation of a row.
#[derive(Clone, Debug)]
pub struct RawStage {
    pub name: String,
    pub loop_type: LoopType,
    pub wait_ticks: i32,
    /// Only a wait that was made here is one. One that came over the network is looked up as an animation, as in the original.
    pub(crate) is_wait: bool,
}

/// The length of a wait doesn't count: two rows that only differ in it are the same row to the original.
impl PartialEq for RawStage {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name && self.loop_type == other.loop_type
    }
}

/// A row of animations. `RawAnimation::begin().then_play("open").then_loop("idle")`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RawAnimation {
    stages: Vec<RawStage>,
}

impl RawAnimation {
    pub fn begin() -> Self {
        Self::default()
    }
    /// Plays it, and does at the end what its file says.
    pub fn then_play(self, name: &str) -> Self {
        self.then(name, LoopType::Default)
    }
    pub fn then_loop(self, name: &str) -> Self {
        self.then(name, LoopType::Loop)
    }
    pub fn then_play_and_hold(self, name: &str) -> Self {
        self.then(name, LoopType::HoldOnLastFrame)
    }
    pub fn then_wait(mut self, ticks: i32) -> Self {
        self.stages.push(RawStage { name: WAIT.to_owned(), loop_type: LoopType::PlayOnce, wait_ticks: ticks, is_wait: true });
        self
    }
    pub fn then_play_x_times(mut self, name: &str, times: i32) -> Self {
        for i in 0..times {
            self = self.then(name, if i == times - 1 { LoopType::Default } else { LoopType::PlayOnce });
        }
        self
    }
    pub fn then(mut self, name: &str, loop_type: LoopType) -> Self {
        self.stages.push(RawStage { name: name.to_owned(), loop_type, wait_ticks: 0, is_wait: false });
        self
    }
    /// The name of the controller that `StatelessAnimatable` makes for it.
    pub fn key(&self) -> String {
        match &self.stages[..] {
            [one] => one.name.clone(),
            all => format!("RawAnimation{{{}}}", all.iter().map(|s| &*s.name).collect::<Vec<_>>().join(" -> ")),
        }
    }
    pub fn stages(&self) -> &[RawStage] {
        &self.stages
    }
    pub(crate) fn from_stages(stages: Vec<RawStage>) -> Self {
        Self { stages }
    }
}
