//! Horizon takes one light and one colour for a whole quad of a mod, and none that sticks out of its section. Blocks have both for
//! each corner. So a frame's quads go in with what is in the middle of them, and once a section is ready its corners get what they
//! should have: `src/mixins/exact_corners.rs` calls [`correct`] on it.
//!
//! A quad is found again by where its corners are. Horizon only leaves the four corners as they are when it can't write the quad any
//! shorter, so the first corner's place in the texture is put 1/32768 off; [`correct`] puts that back too.
use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard};

use crate::cut::Dir;
use mod_api::SectionQuad;

/// Horizon counts a texture's width in this many steps.
const STEPS: f32 = 32768.0;
/// The upper half of the alpha that quads go in with: Horizon keeps it only while a shader pack draws.
const MARK: u32 = 0x0F;
/// How many versions of a section can wait. It is drawn again before the last one was shown when much changes at once.
const WAITING: usize = 4;

/// A vertex as Horizon keeps it: place, texture, picture and light, colour.
pub type Vertex = [u32; 6];

pub struct Corners {
    /// From the section's lowest corner.
    pub positions: [[f32; 3]; 4],
    pub uvs: [[f32; 2]; 4],
    /// `0xRRGGBB`.
    pub colors: [u32; 4],
    /// Block light times 16, and sky light times 16 in the upper half.
    pub coords: [u32; 4],
    /// The side that the quad counts for.
    pub facing: Dir,
}

/// How much a quad shines on a screen that can show more than white, and what light it gives: both are Horizon's own.
#[derive(Clone, Copy, Default)]
pub struct Shine {
    pub tier: u8,
    pub level: u8,
}

/// How a quad is drawn.
#[derive(Clone, Copy)]
pub struct Pass {
    pub translucent: bool,
    /// Without looking for holes in the picture.
    pub filled: bool,
}

pub struct Exact {
    key: u64,
    corners: [Vertex; 4],
}

fn uv_word(uv: [f32; 2]) -> u32 {
    let [u, v] = uv.map(|v| (v * STEPS).round().clamp(0.0, 65535.0) as u32);
    u | v << 16
}

/// `picture` without the bit that Horizon may add to it.
fn key(corners: [[u32; 4]; 4], picture: u32) -> u64 {
    let mut hash = u64::from(picture & 0x7FFF).wrapping_add(0x9E37_79B9_7F4A_7C15);
    for word in corners.into_iter().flatten() {
        hash = (hash ^ u64::from(word)).wrapping_mul(0xFF51_AFD7_ED55_8CCD);
        hash ^= hash >> 32;
    }
    hash
}

/// Hands `quad` over to `add` as Horizon takes it, and keeps what its corners should have in `exact`.
pub fn add(quad: &Corners, sprite: u32, shine: Shine, pass: Pass, exact: &mut Vec<Exact>, add: impl FnOnce(SectionQuad)) {
    let positions = quad.positions.map(|p| p.map(|v| v.clamp(0.0, 16.0)));
    let mut uvs = quad.uvs.map(|uv| uv.map(|v| v.clamp(0.0, 1.0)));
    let first = (uvs[0][0] * STEPS).round() as u32;
    uvs[0][0] = (if first & 1 == 1 { first } else if first == 0 { 1 } else { first - 1 }) as f32 / STEPS;
    let words = std::array::from_fn(|i| {
        let [x, y, z] = positions[i].map(f32::to_bits);
        [x, y, z, uv_word(uvs[i])]
    });
    // `ModelBlockRenderer` brightens blocks for screens that can: `emitting` and `giving_off` in Horizon's mesher.
    let base = (shine.tier & 7).min(4);
    let code = if base > 0 && shine.tier & 8 != 0 { base + 4 } else { base };
    let alpha = u32::from(15 - code.min(7)) | u32::from(15 - shine.level.min(15)) << 4;
    let filled = if pass.filled && !pass.translucent { 0x8000 } else { 0 };
    let corners = std::array::from_fn(|i| {
        let [x, y, z] = quad.positions[i].map(f32::to_bits);
        let light = quad.coords[i] >> 16 & 0xFF | (quad.coords[i] & 0xFF) << 8;
        let color = quad.colors[i];
        let color = color >> 16 & 0xFF | color & 0xFF00 | (color & 0xFF) << 16 | alpha << 24;
        [x, y, z, uv_word(quad.uvs[i]), light << 16 | filled, color]
    });
    exact.push(Exact { key: key(words, sprite), corners });
    let middle = |values: [u32; 4], shift: u32| (values.iter().map(|v| v >> shift & 0xFF).sum::<u32>() + 2) / 4;
    let color = middle(quad.colors, 16) << 16 | middle(quad.colors, 8) << 8 | middle(quad.colors, 0);
    let light = [middle(quad.coords, 16), middle(quad.coords, 0)].map(|v| ((v + 8) / 16).min(15) as u8);
    add(SectionQuad { positions, uvs, color: MARK << 24 | color, light, translucent: pass.translucent });
}

type Sections = HashMap<[i32; 3], Vec<HashMap<u64, [Vertex; 4]>>>;

static KEPT: Mutex<Option<Sections>> = Mutex::new(None);

fn sections() -> MutexGuard<'static, Option<Sections>> {
    KEPT.lock().unwrap_or_else(|e| e.into_inner())
}

/// Keeps the corners of the section at `origin` until it is shown.
pub fn keep(origin: [i32; 3], bottom: i32, exact: &mut Vec<Exact>) {
    if exact.is_empty() {
        return;
    }
    let mut corners = HashMap::with_capacity(exact.len());
    for Exact { key, corners: these } in exact.drain(..) {
        corners.entry(key).or_insert(these);
    }
    let section = [origin[0] >> 4, (origin[1] - bottom) >> 4, origin[2] >> 4];
    let mut kept = sections();
    let kept = kept.get_or_insert_default().entry(section).or_default();
    if kept.len() == WAITING {
        kept.remove(0);
    }
    kept.push(corners);
}

/// Whether nothing waits, so that a game without frames pays nothing.
pub fn idle() -> bool {
    sections().as_ref().is_none_or(HashMap::is_empty)
}

/// Gives the frames' corners in a finished section what they should have. `section` counts in sections, its height from the world's
/// lowest one; `parts` are the places where Horizon keeps vertices.
pub fn correct(section: (i32, i32, i32), parts: [&mut [Vertex]; 4]) {
    let section = [section.0, section.1, section.2];
    let mut sections = sections();
    let Some(kept) = sections.as_mut().and_then(|all| all.get(&section)) else { return };
    let mut used = None;
    for part in parts {
        for quad in part.as_chunks_mut::<4>().0 {
            // The mark: no other quad of four corners has it, but looking costs nothing then.
            if quad[0][3] & 1 == 0 {
                continue;
            }
            let words = quad.map(|v| [v[0], v[1], v[2], v[3]]);
            let key = key(words, quad[0][4]);
            // The newest one that has the first quad has them all.
            let version = match used {
                Some(version) => version,
                None => match kept.iter().rposition(|version| version.contains_key(&key)) {
                    Some(version) => *used.insert(version),
                    None => continue,
                },
            };
            let Some(corners) = kept[version].get(&key) else { continue };
            for (vertex, corner) in quad.iter_mut().zip(corners) {
                let picture = vertex[4] & 0xFFFF;
                let shaders = vertex[5] >> 28 == 0;
                *vertex = *corner;
                vertex[4] |= picture;
                if shaders {
                    vertex[5] |= 0xF800_0000;
                }
            }
        }
    }
    let Some(version) = used else { return };
    let all = sections.as_mut().expect("it was there");
    let kept = all.get_mut(&section).expect("it was there");
    // The game may still show the same one again, so only the older ones go.
    kept.drain(..version);
}

/// Forgets the sections of a column that is gone.
pub fn forget(x: i32, z: i32) {
    if let Some(all) = sections().as_mut() {
        all.retain(|section, _| section[0] != x || section[2] != z);
    }
}

pub fn clear() {
    *sections() = None;
}
