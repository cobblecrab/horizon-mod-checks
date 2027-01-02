//! Parts of a frame that move, so they aren't in the still picture of the world: the lid of a chest, the cloth of a banner, and what is
//! in a tank. The original gives them to the game as models beside a block.
use crate::draw::item::Drawn;
use crate::draw::light;
use crate::draw::store::Look;
use crate::{ghost, saw_screen};

use mod_api::{BlockEntityDrawContext, ClientHost};

/// Draws the quads `drawn` of the frame at `pos` where `lay` puts their corners. `tinted`: the place whose colours of grass and leaves they
/// have. A side that faces away isn't drawn, or it would show through the holes in leaves.
pub fn draw(
    host: &dyn ClientHost,
    draw: &mut dyn BlockEntityDrawContext,
    [pos, tinted]: [[i32; 3]; 2],
    look: &Look,
    drawn: Vec<Drawn>,
    lay: &dyn Fn([f32; 3]) -> [f32; 3],
) {
    let around = draw.light();
    let eye = host.camera().map(|camera| std::array::from_fn(|axis| (camera.position[axis] - f64::from(pos[axis])) as f32));
    for Drawn { face, color, sprite } in drawn {
        let camo = look.frame.camos[0].as_ref().filter(|_| face.tint >= 0 && look.tints[0].is_none());
        let color = camo.and_then(|camo| host.block_tint_color(camo.state, face.tint, tinted)).map_or(color, |tint| tint | 0xFF00_0000);
        let quad = Quad { corners: face.positions.map(lay), uvs: face.uvs, color, light: lit(around, face.light) };
        if eye.is_some_and(|eye| !quad.faces(eye)) {
            continue;
        }
        if face.translucent {
            quad.see_through(pos, face.sprite);
        } else {
            quad.solid(draw, &sprite);
        }
    }
    draw.set_light(around);
}

/// The light around it, and what shines of its own.
pub fn lit(around: u32, [block, sky]: [u8; 2]) -> u32 {
    (around >> 8 & 0xFF).max(u32::from(block) * 16) << 8 | (around & 0xFF).max(u32::from(sky) * 16)
}

/// One quad, from its upper left corner against the clock.
pub struct Quad {
    pub corners: [[f32; 3]; 4],
    /// Within the texture: 0 to 1.
    pub uvs: [[f32; 2]; 4],
    /// `0xAARRGGBB`
    pub color: u32,
    pub light: u32,
}

impl Quad {
    /// Whether the front is seen from `eye`.
    fn faces(&self, eye: [f32; 3]) -> bool {
        let normal = light::normal(&self.corners);
        (0..3).map(|axis| normal[axis] * (eye[axis] - self.corners[0][axis])).sum::<f32>() > 0.0
    }

    /// The game draws it, and shades it by the way it faces.
    pub fn solid(&self, draw: &mut dyn BlockEntityDrawContext, sprite: &str) {
        // Texture coordinates go down first, then to the right; a turned texture starts at another corner.
        let first = usize::from((self.uvs[0][0] - self.uvs[1][0]).abs() > 1.0e-5);
        let corner = |i: usize| (first + i) % 4;
        let ([u0, v0], [u1, v1]) = (self.uvs[corner(0)], self.uvs[corner(2)]);
        draw.set_light(self.light);
        let corners = [0, 1, 2, 3].map(|i| self.corners[corner(i)]);
        draw.quad(sprite.strip_prefix("minecraft:").unwrap_or(sprite), corners, [u0, v0, u1, v1].map(|v| v * 16.0), self.color & 0xFF_FFFF);
    }

    /// Drawn together with what else is see-through in the world. `block` is where the corners are counted from.
    pub fn see_through(&self, block: [i32; 3], sprite: u32) {
        let shaded = saw_screen::shaded(self.color, diffuse(light::normal(&self.corners)));
        let [_, r, g, b] = shaded.to_be_bytes().map(u32::from);
        let color = self.color & 0xFF00_0000 | b << 16 | g << 8 | r;
        let place = |at: [f32; 3]| std::array::from_fn(|axis| f64::from(block[axis]) + f64::from(at[axis]));
        ghost::moving(sprite, std::array::from_fn(|i| (place(self.corners[i]), self.uvs[i], color, self.light)));
    }
}

/// How bright a side is that something which moves turns to `normal`: `Lighting` in the world.
fn diffuse(normal: [f32; 3]) -> f32 {
    let long = (0.2_f32 * 0.2 + 1.0 + 0.7 * 0.7).sqrt();
    let light = |x: f32, z: f32| ((x * normal[0] + normal[1] + z * normal[2]) / long).max(0.0);
    ((light(0.2, -0.7) + light(-0.2, 0.7)) * 0.6 + 0.4).min(1.0)
}
