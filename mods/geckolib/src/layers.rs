//! What is drawn over a model or hung on its bones: `GeoRenderLayer` and the ready-made ones.
use crate::faces::{self, Batch, FULL_SKY, Face, Hand, Held, Holder};
use crate::pose::Matrix;
use crate::render::{BoneDraw, Kind, Pass};
use crate::render_state::{DataTicket, RenderState, tickets};
use crate::render_type::{Material, RenderType};
use crate::resources::{Id, once};
use crate::subject::Subject;
use mod_api::{BlockKey, BlockState, BlockStates, ItemDisplayContext, ItemStack};

pub trait Layer<S: Subject + ?Sized>: Send + Sync {
    /// Whether it uses `tickets::HELD`.
    fn holds(&self) -> bool {
        false
    }
    /// Keeps what the drawing needs to know.
    fn add_data(&self, _subject: &S, _state: &mut RenderState) {}
    /// Before the model is drawn. This may still move or hide bones.
    fn pre_render(&self, _pass: &mut Pass) {}
    /// What to draw at which bone.
    fn bones<'l>(&'l self, _pass: &mut Pass) -> Vec<(usize, BoneDraw<'l>)> {
        Vec::new()
    }
    /// When the model is drawn, and what hangs on its bones.
    fn submit(&self, _pass: &mut Pass) {}
}

/// `TextureLayerGeoLayer`: the whole model once more, with another picture.
pub struct TextureLayer {
    pub texture: Id,
    /// How that picture is drawn. `None`: as the model itself would be.
    pub material: Option<Material>,
}

impl<S: Subject + ?Sized> Layer<S> for TextureLayer {
    fn submit(&self, pass: &mut Pass) {
        let texture = self.texture.clone();
        let how = match self.material {
            Some(material) => Some(RenderType::new(texture, material)),
            None => (pass.how)(pass.state, texture),
        };
        if let Some(how) = how.filter(|_| pass.will_render()) {
            pass.draw_model(how);
        }
    }
}

/// `AutoGlowingGeoLayer`: the parts of the model that shine in the dark. They're in a picture of their own, next to the model's own
/// one, with `_glowmask` behind its name.
pub struct AutoGlowing;

impl AutoGlowing {
    /// `RenderUtil.getEmissiveResource`.
    pub fn picture(texture: &Id) -> Id {
        texture.with_path(&texture.path.replace(".png", "_glowmask.png"))
    }
    /// How this layer draws a picture. `None` when nobody can see the thing.
    pub fn render_type(pass: &Pass, picture: Id) -> Option<RenderType> {
        let Some(sight) = pass.sight() else { return Some(RenderType::eyes(picture)) };
        match (sight.invisible, sight.glowing.is_some()) {
            (true, _) if !sight.invisible_to_player => Some(RenderType::new(picture, Material::TranslucentCull)),
            (true, true) => Some(RenderType::new(picture, Material::Outline)),
            (true, false) => None,
            (false, _) => Some(RenderType::eyes(picture)),
        }
    }
}

impl<S: Subject + ?Sized> Layer<S> for AutoGlowing {
    fn submit(&self, pass: &mut Pass) {
        if !pass.will_render() {
            return;
        }
        if let Some(how) = Self::render_type(pass, Self::picture(&pass.texture)) {
            let how = RenderType { nearer: matches!(pass.kind, Kind::Armor(_)), ..how };
            pass.draw_model_with(how, FULL_SKY, pass.overlay(), pass.color());
        }
    }
}

/// `CustomBoneTextureGeoLayer`: one bone has a picture of its own.
pub struct CustomBoneTexture {
    pub bone: String,
    pub texture: Id,
}

impl CustomBoneTexture {
    fn find(&self, pass: &Pass) -> Option<usize> {
        pass.model().bone(&self.bone).filter(|_| pass.will_render())
    }
}

impl<S: Subject + ?Sized> Layer<S> for CustomBoneTexture {
    fn pre_render(&self, pass: &mut Pass) {
        if let Some(bone) = self.find(pass) {
            pass.pose.bones[bone].hidden = true;
        }
    }
    fn bones<'l>(&'l self, pass: &mut Pass) -> Vec<(usize, BoneDraw<'l>)> {
        let Some(bone) = self.find(pass) else {
            if pass.will_render() {
                once(format!("Unable to find bone for CustomBoneTextureGeoLayer: {}, skipping", self.bone));
            }
            return Vec::new();
        };
        let draw = move |pass: &mut Pass| {
            let Some(how) = (pass.how)(pass.state, self.texture.clone()) else { return };
            let mut faces = Vec::new();
            pass.pose.own_quads(bone, Matrix::IDENTITY, &mut |_, corners, normal, quad| {
                faces.push(Face { corners, uv: quad.corners.map(|c| c.uv), normal });
            });
            // The drawing is at the turning point of the bone here.
            let pivot = pass.model().bones[bone].pivot.map(|p| p / 16.0);
            for face in &mut faces {
                face.corners = face.corners.map(|c| std::array::from_fn(|i| c[i] - pivot[i]));
            }
            let RenderType { texture, material, nearer } = how;
            let (color, light, overlay) = (pass.color(), pass.light(), pass.overlay());
            let measured_on = Some(pass.texture.clone());
            faces::draw(pass.draw, Batch { faces, texture, material, color, light, overlay, nearer, measured_on });
        };
        vec![(bone, Box::new(draw))]
    }
}

/// A thing of the game that hangs on a bone.
#[derive(Clone, Debug)]
pub enum Thing {
    Item {
        stack: ItemStack,
        display: ItemDisplayContext,
        /// The direction of whoever holds it, for a compass.
        owner_yaw: Option<f32>,
        seed: i32,
        /// Whoever holds it. The direction and the seed come from there then.
        holder: Option<Holder>,
    },
    Block { block: BlockKey, properties: Vec<(String, String)> },
}

impl Thing {
    pub fn item(stack: ItemStack, display: ItemDisplayContext) -> Self {
        Self::Item { stack, display, owner_yaw: None, seed: 0, holder: None }
    }
    /// `RenderUtil.createRenderStateForItem` with an owner: an item that knows who holds it.
    pub fn held_item(stack: ItemStack, display: ItemDisplayContext, holder: Holder) -> Self {
        Self::Item { stack, display, owner_yaw: None, seed: 0, holder: Some(holder) }
    }
    pub fn block(state: BlockState, states: &BlockStates) -> Self {
        let mut properties = Vec::new();
        // It only fails for a block that isn't of this game, which has nothing to draw either.
        let _ = state.visit_properties(states, |key, value| properties.push((key.to_owned(), value.to_owned())));
        Self::Block { block: state.block(), properties }
    }
    /// Draws it where `pass.draw` is.
    pub fn draw(&self, pass: &mut Pass) {
        let light = pass.light();
        pass.draw.set_light(light);
        match self {
            Self::Item { stack, display, holder: Some(holder), .. } => {
                faces::item(pass.draw, stack.clone(), *display, *holder);
            }
            Self::Item { stack, display, owner_yaw, seed, holder: None } => {
                pass.draw.item(stack, *display, *owner_yaw, *seed);
            }
            Self::Block { block, properties } => {
                pass.draw.push();
                pass.draw.translate([-0.25; 3]);
                pass.draw.scale([0.5; 3]);
                let properties: Vec<_> = properties.iter().map(|(k, v)| (&**k, &**v)).collect();
                pass.draw.block(*block, &properties);
                pass.draw.pop();
            }
        }
    }
}

type Contents<S> = Box<dyn Fn(&S, &RenderState) -> Vec<(String, Thing)> + Send + Sync>;
type Move = Box<dyn Fn(&mut Pass, &str, &Thing) + Send + Sync>;

/// `BlockAndItemGeoLayer`: items and blocks on bones.
pub struct BlockAndItem<S: ?Sized> {
    contents: Contents<S>,
    moved: Option<Move>,
}

impl<S: ?Sized> BlockAndItem<S> {
    /// `contents` says what hangs on which bone.
    pub fn new(contents: impl Fn(&S, &RenderState) -> Vec<(String, Thing)> + Send + Sync + 'static) -> Self {
        Self { contents: Box::new(contents), moved: None }
    }
    /// Moves, turns or scales `pass.draw` before something is drawn on a bone.
    pub fn moved(mut self, moved: impl Fn(&mut Pass, &str, &Thing) + Send + Sync + 'static) -> Self {
        self.moved = Some(Box::new(moved));
        self
    }
}

/// `BlockAndItemGeoLayer.CONTENTS`.
pub const CONTENTS: DataTicket<Vec<(String, Thing)>> = DataTicket::new("blockanditemgeolayer_contents");

impl<S: Subject + ?Sized> Layer<S> for BlockAndItem<S> {
    fn add_data(&self, subject: &S, state: &mut RenderState) {
        let contents = (self.contents)(subject, state);
        state.set(&CONTENTS, contents);
    }
    fn bones<'l>(&'l self, pass: &mut Pass) -> Vec<(usize, BoneDraw<'l>)> {
        if !pass.will_render() {
            return Vec::new();
        }
        let contents = pass.state.get(&CONTENTS).cloned().unwrap_or_default();
        let mut out: Vec<(usize, BoneDraw)> = Vec::new();
        for (name, thing) in contents {
            let Some(bone) = pass.model().bone(&name) else {
                // The original names another layer here.
                once(format!("Unable to find bone for ItemArmorGeoLayer: {name}, skipping"));
                continue;
            };
            let draw = move |pass: &mut Pass| {
                if let Some(moved) = &self.moved {
                    moved(pass, &name, &thing);
                }
                thing.draw(pass);
            };
            out.push((bone, Box::new(draw)));
        }
        out
    }
}

/// `ItemInHandGeoLayer`: what a mob holds, in its hands. The model needs bones for them.
pub struct ItemInHand {
    pub right: Option<String>,
    pub left: Option<String>,
}

impl Default for ItemInHand {
    fn default() -> Self {
        Self { right: Some("RightHandItem".to_owned()), left: Some("LeftHandItem".to_owned()) }
    }
}

impl ItemInHand {
    /// What is held, on which bone, and whether it's a shield.
    fn held(&self, held: &Held, id: u32) -> Vec<(String, Thing, bool)> {
        use ItemDisplayContext::{FirstPersonRightHand, ThirdPersonLeftHand, ThirdPersonRightHand};
        let hands = [(&self.right, false), (&self.left, true)];
        let hand = |(bone, left): (&Option<String>, bool)| {
            let main = left == held.left_handed;
            let stack = if main { &held.main_hand } else { &held.off_hand };
            let display = match (main, held.left_handed) {
                (true, false) => ThirdPersonRightHand,
                (true, true) | (false, false) => ThirdPersonLeftHand,
                // The other hand of a left-handed mob: the original takes first person here.
                (false, true) => FirstPersonRightHand,
            };
            let stack = stack.clone()?;
            let shield = held.shields[usize::from(!main)];
            let holder = Holder { id, hand: Some(if main { Hand::Main } else { Hand::Off }) };
            Some((bone.clone()?, Thing::held_item(stack, display, holder), shield))
        };
        hands.into_iter().filter_map(hand).collect()
    }
}

impl<S: Subject + ?Sized> Layer<S> for ItemInHand {
    fn holds(&self) -> bool {
        true
    }
    fn bones<'l>(&'l self, pass: &mut Pass) -> Vec<(usize, BoneDraw<'l>)> {
        // A mob's number in a drawing is the one it has in the world.
        let id = pass.state.instance_id as u32;
        let Some(held) = pass.state.get(&tickets::HELD).filter(|_| pass.will_render()).map(|held| self.held(held, id)) else {
            return Vec::new();
        };
        let mut out: Vec<(usize, BoneDraw)> = Vec::new();
        for (name, thing, shield) in held {
            let Some(bone) = pass.model().bone(&name) else {
                once(format!("Unable to find bone for ItemArmorGeoLayer: {name}, skipping"));
                continue;
            };
            let draw = move |pass: &mut Pass| {
                pass.draw.push();
                if let Thing::Item { display, .. } = &thing {
                    faces::enter(pass.draw, in_hand(*display, shield));
                }
                thing.draw(pass);
                pass.draw.pop();
            };
            out.push((bone, Box::new(draw)));
        }
        out
    }
}

/// `submitItemStackRender`.
fn in_hand(display: ItemDisplayContext, shield: bool) -> Matrix {
    let mut place = Matrix::IDENTITY;
    let left = display == ItemDisplayContext::ThirdPersonLeftHand;
    if left || display == ItemDisplayContext::ThirdPersonRightHand {
        place.rotate_zyx([-std::f32::consts::FRAC_PI_2, 0.0, 0.0]);
        place.translate([0.0, 0.125, -0.0625]);
        if shield {
            place.translate([0.0, 0.125, if left { 0.25 } else { -0.25 }]);
            if left {
                place.rotate_zyx([0.0, std::f32::consts::PI, 0.0]);
            }
        }
    }
    place
}
