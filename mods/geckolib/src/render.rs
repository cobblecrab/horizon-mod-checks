//! Draws a thing: `GeoRenderer` and `RenderPassInfo`.
use crate::faces::{self, Batch, FULL_BRIGHT, Face, MISSING, NO_OVERLAY, Overlay};
use crate::geo_model::GeoModel;
use crate::layers::Layer;
use crate::manager::Manager;
use crate::model::Model;
use crate::pose::{Matrix, Pose};
use crate::render_state::{RenderState, tickets};
use crate::render_type::{Material, RenderType};
use crate::resources::{self, Id};
use crate::subject::Subject;
use crate::armor::{CURRENT_SLOT, Segment};
use mod_api::{BlockEntityDrawContext, EquipmentSlot};
use std::sync::Arc;

/// How one kind of thing is drawn. Only `geo_model` is needed; everything else is as the original does it until a mod says otherwise.
pub trait Renderer: Send + Sync {
    type Of: Subject;

    /// The files.
    fn geo_model(&self) -> &dyn GeoModel<Self::Of>;
    /// What is drawn over or on the model, in this order.
    fn layers(&self) -> &[Box<dyn Layer<Self::Of>>] {
        &[]
    }
    /// How wide and how dark the shadow under it is, for a mob that gets another look (`Entities::replace`). Other mobs have that in
    /// `shadow_radius` in the file of their type.
    fn shadow(&self) -> [f32; 2] {
        [0.0, 1.0]
    }
    /// How large it is drawn: its width, and its height.
    fn size(&self) -> [f32; 2] {
        [1.0; 2]
    }
    /// `None`: the model itself isn't drawn.
    fn render_type(&self, state: &RenderState, texture: Id) -> Option<RenderType> {
        usual_render_type(state, texture)
    }
    fn texture(&self, state: &RenderState) -> Id {
        self.geo_model().texture(state)
    }
    /// `0xAARRGGBB`, laid over the picture.
    fn color(&self, _subject: &Self::Of, state: &RenderState) -> u32 {
        usual_color(state)
    }
    /// From what speed on a thing counts as moving.
    fn motion_threshold(&self) -> f32 {
        0.015
    }
    /// How far a mob falls over when it dies, in degrees.
    fn death_rotation(&self, _state: &RenderState) -> f32 {
        90.0
    }
    /// For what flies with its point ahead, such as an arrow: `DirectionalProjectileRenderer`.
    fn directional(&self) -> bool {
        false
    }
    /// Whether `tickets::HELD` is wanted: what the mob holds. It takes some time, so only say so when it's used.
    fn holds(&self) -> bool {
        self.layers().iter().any(|layer| layer.holds())
    }
    /// Keeps what the drawing needs to know.
    fn add_data(&self, _subject: &Self::Of, _state: &mut RenderState) {}
    /// `setMolangQueryValues`: the last moment to change something before the animations are worked out.
    fn set_query_values(&self, _subject: &Self::Of, _state: &mut RenderState) {}
    /// Before anything is moved or drawn.
    fn pre_render(&self, _pass: &mut Pass) {}
    /// `scaleModelForRender`.
    fn scale(&self, pass: &mut Pass) {
        let size = self.size();
        pass.scale_as_usual(size[0], size[1]);
    }
    /// `adjustRenderPose`: puts the model in its place.
    fn place(&self, pass: &mut Pass) {
        pass.place_as_usual();
    }
    /// `adjustModelBonesForRender`: moves bones after the animations did.
    fn adjust_bones(&self, _state: &RenderState, _pose: &mut Pose) {}
    /// `getSegmentsForSlot`: only for armour, which parts of it are drawn in this slot.
    fn segments(&self, _state: &RenderState, slot: EquipmentSlot) -> Vec<Segment> {
        Segment::of(slot).to_vec()
    }
    /// `getBoneNameForSegment`: only for armour.
    fn segment_bone(&self, _state: &RenderState, segment: Segment) -> String {
        segment.bone().to_owned()
    }
    /// When everything is drawn.
    fn post_render(&self, _pass: &mut Pass) {}
}

/// How the original draws a thing when a mod says nothing else.
pub fn usual_render_type(state: &RenderState, texture: Id) -> Option<RenderType> {
    if state.data.has(&CURRENT_SLOT) {
        return Some(RenderType { nearer: true, ..RenderType::cutout(texture) });
    }
    let sight = state.get_or(&tickets::SIGHT, Sight::default());
    match (sight.invisible, sight.invisible_to_player) {
        (false, _) => Some(RenderType::cutout(texture)),
        (true, false) => Some(RenderType::new(texture, Material::TranslucentCull)),
        (true, true) => sight.glowing.map(|_| RenderType::new(texture, Material::Outline)),
    }
}
/// The colour that armour is dyed in. Otherwise white, and nearly gone for an invisible mob that can still be seen.
pub fn usual_color(state: &RenderState) -> u32 {
    if state.data.has(&CURRENT_SLOT) {
        return state.get_or(&tickets::RENDER_COLOR, 0xFFFF_FFFF);
    }
    let sight = state.get_or(&tickets::SIGHT, Sight::default());
    if sight.invisible && !sight.invisible_to_player { 0x26FF_FFFF } else { 0xFFFF_FFFF }
}

/// What only this kind of thing knows about where it stands.
#[derive(Clone, Copy, Debug, PartialEq)]
#[expect(clippy::large_enum_variant, reason = "there is one at a time, for as long as something is drawn")]
pub enum Kind {
    Block(crate::block::Facing),
    Entity(crate::entity::Stance),
    Armor(crate::armor::Wearing),
    /// An item, or something a mod draws wherever it wants.
    Object,
}

/// How a mob can be seen.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sight {
    pub invisible: bool,
    /// Also for the one who looks. A spectator and, with some teams, a friend can still see an invisible mob.
    pub invisible_to_player: bool,
    /// The colour of the line around it.
    pub glowing: Option<u32>,
}

/// Where a bone is, as `BonePositionListener` hears it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BonePosition {
    /// `local`, counted from `tickets::POSITION`.
    pub world: Option<[f64; 3]>,
    /// In pixels of the model.
    pub model: [f64; 3],
    /// In blocks, from where the thing is drawn.
    pub local: [f64; 3],
}

/// One thing that's being drawn.
pub struct Pass<'a> {
    pub state: &'a mut RenderState,
    pub kind: Kind,
    /// The bones, where they are now.
    pub pose: Pose<'a>,
    /// Where the model is, seen from where `draw` started.
    pub place: Matrix,
    /// The picture of the renderer.
    pub texture: Id,
    /// How the model itself is drawn. `None` when it isn't.
    pub render_type: Option<RenderType>,
    /// Of armour only these bones are drawn, each by itself.
    pub only: Option<Vec<usize>>,
    /// How this renderer draws a model with this picture.
    pub how: &'a dyn Fn(&RenderState, Id) -> Option<RenderType>,
    /// For what isn't a model of GeckoLib: items, texts, fluids. See `at_bone` too.
    pub draw: &'a mut dyn BlockEntityDrawContext,
}

/// Something that's drawn at a bone.
pub type BoneDraw<'l> = Box<dyn Fn(&mut Pass) + 'l>;

impl Pass<'_> {
    /// Only for mobs and other entities.
    pub fn sight(&self) -> Option<Sight> {
        self.state.get(&tickets::SIGHT).copied()
    }
    pub fn model(&self) -> &Model {
        self.pose.model
    }
    pub fn will_render(&self) -> bool {
        self.render_type.is_some()
    }
    pub fn light(&self) -> u32 {
        self.state.get_or(&tickets::PACKED_LIGHT, FULL_BRIGHT)
    }
    pub fn overlay(&self) -> Overlay {
        Overlay::from_packed(self.state.get_or(&tickets::PACKED_OVERLAY, NO_OVERLAY))
    }
    pub fn color(&self) -> u32 {
        self.state.get_or(&tickets::RENDER_COLOR, 0xFFFF_FFFF)
    }

    /// What `scaleModelForRender` of this kind of renderer does.
    pub fn scale_as_usual(&mut self, width: f32, height: f32) {
        let own = if let Kind::Entity(stance) = self.kind { stance.scale } else { 1.0 };
        self.place.scale([width * own, height * own, width * own]);
    }
    /// What `adjustRenderPose` of this kind of renderer does.
    pub fn place_as_usual(&mut self) {
        match self.kind {
            Kind::Block(facing) => facing.turn(&mut self.place),
            Kind::Entity(stance) => stance.turn(self.state, &mut self.place),
            Kind::Armor(_) => {
                self.place.translate([0.0, 1.5, 0.0]);
                self.place.scale([-1.0, -1.0, 1.0]);
            }
            Kind::Object => self.place.translate([0.5, 0.51, 0.5]),
        }
    }

    /// Draws the whole model, as `submitRenderTasks` does. What isn't given apart comes from the state.
    pub fn draw_model(&mut self, how: RenderType) {
        self.draw_model_with(how, self.light(), self.overlay(), self.color());
    }
    pub fn draw_model_with(&mut self, how: RenderType, light: u32, overlay: Overlay, color: u32) {
        let mut faces = Vec::new();
        let only = self.only.as_ref().filter(|_| !self.model().is_missing());
        self.pose.quads_of(only.unwrap_or(&self.model().roots), self.place, |_, corners, normal, quad| {
            faces.push(Face { corners, uv: quad.corners.map(|c| c.uv), normal });
        });
        let RenderType { texture, material, nearer } = if self.model().is_missing() {
            RenderType::cutout(Id::new("minecraft", MISSING))
        } else {
            how
        };
        faces::draw(self.draw, Batch { faces, texture, material, color, light, overlay, nearer, measured_on: None });
    }

    /// Draws something of the game or the mod at a bone's turning point, moved, turned and scaled with it.
    pub fn at_bone(&mut self, bone: usize, draw: impl FnOnce(&mut Self)) {
        self.draw.push();
        faces::enter(self.draw, self.place.then(&self.pose.pivot_matrix(bone)));
        draw(self);
        self.draw.pop();
    }

    /// `None` when there's no such bone, or when it isn't drawn.
    pub fn bone_position(&self, bone: &str) -> Option<BonePosition> {
        let at = self.model().bone(bone)?;
        self.position(at, self.pose.pivot_matrix(at))
    }
    pub fn locator_position(&self, locator: &str) -> Option<BonePosition> {
        let at = self.model().locator(locator)?.bone;
        self.position(at, self.pose.locator_matrix(locator)?)
    }
    fn position(&self, bone: usize, matrix: Matrix) -> Option<BonePosition> {
        let mut above = self.model().bones[bone].parent;
        while let Some(at) = above {
            if self.pose.bones[at].children_hidden {
                return None;
            }
            above = self.model().bones[at].parent;
        }
        if !self.will_render() {
            return None;
        }
        let model = matrix.place[3].map(f64::from);
        let local = self.place.then(&matrix).place[3].map(f64::from);
        let world = self.state.get(&tickets::POSITION).map(|at| std::array::from_fn(|i| at[i] + local[i]));
        Some(BonePosition { world, model: [model[0] * -16.0, model[1] * 16.0, model[2] * 16.0], local })
    }
}

/// `fillRenderState`, and then `performRenderPass`. `state` already has what this kind of thing always knows.
pub(crate) fn render<R: Renderer + ?Sized>(
    renderer: &R,
    subject: &R::Of,
    manager: &mut Manager,
    mut state: RenderState,
    mut kind: Kind,
    draw: &mut dyn BlockEntityDrawContext,
) {
    let files = renderer.geo_model();
    let color = renderer.color(subject, &state);
    state.set(&tickets::RENDER_COLOR, color);
    renderer.add_data(subject, &mut state);
    files.add_state(subject, &mut state);
    let layers = renderer.layers();
    for layer in layers {
        layer.add_data(subject, &mut state);
    }
    renderer.set_query_values(subject, &mut state);
    let known = resources::current();
    let (file, others) = (files.animations(subject), files.animation_fallbacks(subject));
    let controllers = manager.extract(subject, &state, &|name| known.animation(&file, &others, name));
    crate::sounds::play_waiting(draw);

    if let Kind::Entity(stance) = &mut kind {
        stance.death_rotation = renderer.death_rotation(&state);
    }
    let texture = renderer.texture(&state);
    let render_type = renderer.render_type(&state, texture.clone());
    let model = known.model(&files.model(&state)).unwrap_or_else(|| Arc::new(Model::missing()));
    let mut pose = Pose::new(&model);
    for controller in &controllers {
        pose.apply(controller);
    }
    let how = |state: &RenderState, texture| renderer.render_type(state, texture);
    let place = Matrix::IDENTITY;
    let mut pass = Pass { state: &mut state, kind, pose, place, texture, render_type, only: None, how: &how, draw };
    if let Kind::Block(_) = kind {
        pass.place.translate([0.5, 0.0, 0.5]);
    }
    renderer.pre_render(&mut pass);
    renderer.scale(&mut pass);
    renderer.place(&mut pass);
    if let Kind::Armor(wearing) = kind {
        let segments = renderer.segments(pass.state, wearing.slot).into_iter();
        let bone = |segment| Some((segment, pass.model().bone(&renderer.segment_bone(pass.state, segment))?));
        let segments: Vec<_> = segments.filter_map(bone).collect();
        wearing.dress(&segments, &mut pass.pose);
        pass.only = Some(segments.into_iter().map(|(_, bone)| bone).collect());
    }
    renderer.adjust_bones(pass.state, &mut pass.pose);
    let mut at_bones: Vec<(usize, Vec<BoneDraw>)> = Vec::new();
    for layer in layers {
        layer.pre_render(&mut pass);
        for (bone, draw) in layer.bones(&mut pass) {
            match at_bones.iter_mut().find(|(b, _)| *b == bone) {
                Some((_, draws)) => draws.push(draw),
                None => at_bones.push((bone, vec![draw])),
            }
        }
    }
    if let Some(how) = pass.render_type.clone() {
        pass.draw_model(how);
    }
    for (bone, draws) in at_bones {
        for draw in draws {
            pass.at_bone(bone, |pass| draw(pass));
        }
    }
    for layer in layers {
        layer.submit(&mut pass);
    }
    renderer.post_render(&mut pass);
}
