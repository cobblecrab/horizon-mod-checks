//! How faces are put on the screen: the `RenderType`s the original draws with.
use crate::resources::Id;

/// What happens where a face is drawn over something else, and which light falls on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Material {
    /// `entityCutout`, `armorCutoutNoCull`: a pixel is there or it isn't. A half transparent pixel is solid.
    Cutout,
    /// `entityCutoutCull`: the same, only seen from the front.
    CutoutCull,
    /// `entityTranslucent`: half transparent pixels let through what's behind.
    Translucent,
    /// `entityTranslucentCullItemTarget`: the same, only seen from the front.
    TranslucentCull,
    /// `entityTranslucentEmissive`: always bright, but a side turned away from the light is still darker.
    TranslucentEmissive,
    /// `eyes`: always bright, on every side.
    Eyes,
    /// `energySwirl`: always bright, added to what's behind it, and the picture moves by this part of its size.
    EnergySwirl { u: u32, v: u32 },
    /// `outline`: nothing but the line around something that glows.
    Outline,
}

/// A picture and how it's drawn.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct RenderType {
    /// `VIEW_OFFSET_Z_LAYERING`: a little nearer than it is, so that it's in front of what it lies on. For armour.
    pub nearer: bool,
    /// The file, `ns:textures/block/x.png`.
    pub texture: Id,
    pub material: Material,
}

impl RenderType {
    pub fn new(texture: Id, material: Material) -> Self {
        Self { texture, material, nearer: false }
    }
    /// What GeckoLib draws nearly everything with.
    pub fn cutout(texture: Id) -> Self {
        Self::new(texture, Material::Cutout)
    }
    pub fn translucent(texture: Id) -> Self {
        Self::new(texture, Material::Translucent)
    }
    pub fn eyes(texture: Id) -> Self {
        Self::new(texture, Material::Eyes)
    }
    pub fn energy_swirl(texture: Id, u: f32, v: f32) -> Self {
        Self::new(texture, Material::EnergySwirl { u: u.to_bits(), v: v.to_bits() })
    }
}
