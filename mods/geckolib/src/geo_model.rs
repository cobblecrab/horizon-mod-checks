//! Which files belong to a thing: `GeoModel` and its ready-made kinds.
use crate::render_state::RenderState;
use crate::resources::Id;
use crate::subject::Subject;

/// Where the model, the picture and the animations of something are.
pub trait GeoModel<S: Subject + ?Sized>: Send + Sync {
    /// The model, as `block/x` or `geckolib/models/block/x.geo.json`.
    fn model(&self, state: &RenderState) -> Id;
    /// The picture's file, `textures/block/x.png`.
    fn texture(&self, state: &RenderState) -> Id;
    /// The file with animations, named like a model.
    fn animations(&self, subject: &S) -> Id;
    /// Where to look for an animation that isn't in `animations`.
    fn animation_fallbacks(&self, _subject: &S) -> Vec<Id> {
        Vec::new()
    }
    /// `addAdditionalStateData`: what a renderer wants to know later on.
    fn add_state(&self, _subject: &S, _state: &mut RenderState) {}
}

/// `DefaultedGeoModel`: everything is named after one path.
#[derive(Clone, Debug)]
pub struct DefaultedModel {
    kind: String,
    model: Id,
    texture: Id,
    animations: Id,
}

impl DefaultedModel {
    /// Files in the folder `kind`.
    pub fn new(kind: &str, path: &Id) -> Self {
        let empty = Id::new("", "");
        let new = Self { kind: kind.to_owned(), model: empty.clone(), texture: empty.clone(), animations: empty };
        new.with_alt_model(path).with_alt_animations(path).with_alt_texture(path)
    }
    pub fn block(path: &Id) -> Self {
        Self::new("block", path)
    }
    pub fn entity(path: &Id) -> Self {
        Self::new("entity", path)
    }
    pub fn item(path: &Id) -> Self {
        Self::new("item", path)
    }
    pub fn with_alt_model(mut self, path: &Id) -> Self {
        self.model = path.with_path(&format!("{}/{}", self.kind, path.path));
        self
    }
    pub fn with_alt_animations(mut self, path: &Id) -> Self {
        self.animations = path.with_path(&format!("{}/{}", self.kind, path.path));
        self
    }
    pub fn with_alt_texture(mut self, path: &Id) -> Self {
        self.texture = path.with_path(&format!("textures/{}/{}.png", self.kind, path.path));
        self
    }
}

impl<S: Subject + ?Sized> GeoModel<S> for DefaultedModel {
    fn model(&self, _: &RenderState) -> Id {
        self.model.clone()
    }
    fn texture(&self, _: &RenderState) -> Id {
        self.texture.clone()
    }
    fn animations(&self, _: &S) -> Id {
        self.animations.clone()
    }
}
