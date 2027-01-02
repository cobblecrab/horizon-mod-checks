//! What is known about one thing in one frame: `GeoRenderState` and its data tickets.
use std::any::{Any, TypeId};
use std::collections::HashMap;
use std::marker::PhantomData;
use std::sync::Arc;

/// A name for one kind of data. Two tickets with the same name and type are the same ticket.
pub struct DataTicket<T: 'static> {
    id: &'static str,
    of: PhantomData<fn() -> T>,
}

impl<T: 'static> DataTicket<T> {
    pub const fn new(id: &'static str) -> Self {
        Self { id, of: PhantomData }
    }
    pub fn id(&self) -> &'static str {
        self.id
    }
}

type Data = HashMap<(&'static str, TypeId), Arc<dyn Any + Send + Sync>>;

/// Data kept under tickets.
#[derive(Clone, Default)]
pub struct TicketData(Data);

impl TicketData {
    pub fn set<T: Send + Sync + 'static>(&mut self, ticket: &DataTicket<T>, value: T) {
        self.0.insert((ticket.id, TypeId::of::<T>()), Arc::new(value));
    }
    pub fn get<T: Send + Sync + 'static>(&self, ticket: &DataTicket<T>) -> Option<&T> {
        self.0.get(&(ticket.id, TypeId::of::<T>()))?.downcast_ref()
    }
    pub fn has<T: 'static>(&self, ticket: &DataTicket<T>) -> bool {
        self.0.contains_key(&(ticket.id, TypeId::of::<T>()))
    }
}

/// What is the same for everything drawn in one frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Frame {
    /// `ClientUtil.getCurrentTick`: ticks since the game started, with the part of the tick that is running.
    pub current_tick: f64,
    /// The part of the tick that is running, for the whole game.
    pub partial_tick: f32,
    /// How many things are in view, see `in_view`. 0 as long as no formula asks.
    pub visible_entities: i32,
    /// The player's direction as `Direction.ordinal`.
    pub player_facing: i32,
    pub player_level: i32,
    pub game_time: i64,
    pub clock_time: i64,
    pub moon_phase: usize,
    pub has_cape: bool,
    pub first_person: bool,
}

/// One thing in one frame.
#[derive(Clone, Default)]
pub struct RenderState {
    pub frame: Frame,
    /// How old the thing is, in ticks: what its animations run on.
    pub age: f64,
    pub partial_tick: f32,
    pub instance_id: i64,
    pub data: TicketData,
}

impl RenderState {
    pub fn set<T: Send + Sync + 'static>(&mut self, ticket: &DataTicket<T>, value: T) {
        self.data.set(ticket, value);
    }
    pub fn get<T: Send + Sync + 'static>(&self, ticket: &DataTicket<T>) -> Option<&T> {
        self.data.get(ticket)
    }
    pub fn get_or<T: Copy + Send + Sync + 'static>(&self, ticket: &DataTicket<T>, otherwise: T) -> T {
        self.get(ticket).copied().unwrap_or(otherwise)
    }
}

/// The tickets GeckoLib itself fills in.
pub mod tickets {
    use super::DataTicket;

    pub const RENDER_COLOR: DataTicket<u32> = DataTicket::new("render_color");
    pub const PACKED_OVERLAY: DataTicket<u32> = DataTicket::new("packed_overlay");
    pub const PACKED_LIGHT: DataTicket<u32> = DataTicket::new("packed_light");
    pub const VELOCITY: DataTicket<[f64; 3]> = DataTicket::new("velocity");
    pub const IS_MOVING: DataTicket<bool> = DataTicket::new("is_moving");
    pub const POSITION: DataTicket<[f64; 3]> = DataTicket::new("position");
    pub const HAS_GLINT: DataTicket<bool> = DataTicket::new("has_glint");
    pub const SWINGING_ARM: DataTicket<bool> = DataTicket::new("swinging_arm");
    pub const SPRINTING: DataTicket<bool> = DataTicket::new("sprinting");
    pub const IS_DEAD_OR_DYING: DataTicket<bool> = DataTicket::new("is_dead_or_dying");
    pub const IS_ENCHANTED: DataTicket<bool> = DataTicket::new("is_enchanted");
    pub const IS_STACKABLE: DataTicket<bool> = DataTicket::new("is_stackable");
    pub const MAX_USE_DURATION: DataTicket<i32> = DataTicket::new("max_use_duration");
    pub const MAX_DURABILITY: DataTicket<i32> = DataTicket::new("max_durability");
    pub const REMAINING_DURABILITY: DataTicket<i32> = DataTicket::new("remaining_durability");
    pub const IS_LEFT_HANDED: DataTicket<bool> = DataTicket::new("is_left_handed");
    pub const IS_CROUCHING: DataTicket<bool> = DataTicket::new("is_crouching");
    pub const OUTLINE_COLOR: DataTicket<u32> = DataTicket::new("outline_color");
    pub const INVISIBLE_TO_PLAYER: DataTicket<bool> = DataTicket::new("invisible_to_player");
    pub const IS_SHAKING: DataTicket<bool> = DataTicket::new("is_shaking");
    pub const ENTITY_POSE: DataTicket<mod_api::Pose> = DataTicket::new("entity_pose");
    pub const BLOCKPOS: DataTicket<[i32; 3]> = DataTicket::new("blockpos");
    pub const ITEM_RENDER_PERSPECTIVE: DataTicket<mod_api::ItemDisplayContext> = DataTicket::new("item_render_perspective");
    /// Only mobs and other entities have it.
    pub const SIGHT: DataTicket<crate::render::Sight> = DataTicket::new("sight");
    /// What a mob holds, when `Renderer::holds` says so.
    pub const HELD: DataTicket<crate::faces::Held> = DataTicket::new("held");
    pub const ENTITY_PITCH: DataTicket<f32> = DataTicket::new("entity_pitch");
    pub const ENTITY_YAW: DataTicket<f32> = DataTicket::new("entity_yaw");
    pub const ENTITY_BODY_YAW: DataTicket<f32> = DataTicket::new("entity_body_yaw");
}
