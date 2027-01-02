//! What a paint roller put on a frame, over the block inside it: the original's `BlockOverlayGenerator`, `BlockOverlayCacheKey` and
//! `EdgeUVs`.
use super::{Piece, flat_uvs};
use crate::cut::Dir;
use crate::draw::game::Face;
use crate::overlays::{Cover, Edge};
use crate::tables::Covered;

/// Quads that lie on the same side and face the same way.
struct Together<'a> {
    cull: Option<Dir>,
    facing: Dir,
    normal: [i8; 3],
    faces: Vec<&'a Face>,
}

/// The quads that go over `pieces`. `top`: the sides that are covered completely. `covered`: where the block allows it; `None` for whole
/// sides, which always may.
pub(super) fn over(pieces: &[Piece], overlay: &Cover, top: u8, covered: Option<&Covered>) -> Vec<Piece> {
    let is_top = |side: Dir| top & 1 << side as u8 != 0;
    // The sides that have an edge: next to a covered one, and not covered themselves.
    let edges = |side: Dir| Dir::ALL.into_iter().filter(move |edge| edge.axis() != side.axis() && is_top(*edge));
    let mut all: Vec<Together<'_>> = Vec::new();
    for piece in pieces {
        let face = &piece.face;
        if !is_top(face.facing) && (overlay.edge.is_none() || edges(face.facing).next().is_none()) {
            continue;
        }
        let normal = piece.normal.map(|n| (n * 127.0) as i8);
        let known = all.iter().position(|t| (t.cull, t.facing, t.normal) == (face.cull, face.facing, normal));
        let at = known.unwrap_or_else(|| {
            all.push(Together { cull: face.cull, facing: face.facing, normal, faces: Vec::new() });
            all.len() - 1
        });
        let together = &mut all[at];
        if together.faces.iter().all(|known| known.positions != face.positions) {
            together.faces.push(face);
        }
    }
    let see_through = overlay.translucent || pieces.iter().any(|piece| piece.face.translucent);
    let smooth = pieces.iter().all(|piece| piece.smooth);
    let mut out = Vec::new();
    for Together { cull, facing, faces, .. } in &all {
        let mut add = |face: &Face, uvs, sprite, clear: bool| {
            let face = Face {
                positions: face.positions,
                uvs,
                facing: *facing,
                cull: *cull,
                tint: -1,
                shade: true,
                shaded_as: None,
                light: [0; 2],
                color: None,
                smooth: None,
                sprite,
                translucent: see_through || clear,
                opaque: false,
            };
            out.push(Piece { over: true, tint: overlay.tint, ..Piece::own(face, smooth) });
        };
        if is_top(*facing) {
            if cull.is_some() || covered.is_some_and(|covered| covered.sides & 1 << *facing as u8 != 0) {
                for face in faces {
                    add(face, flat_uvs(*facing, &face.positions), overlay.sprite, overlay.clear);
                }
            }
            continue;
        }
        let Some(Edge { sprite, height, clear }) = overlay.edge else { continue };
        for edge in edges(*facing) {
            let away = match covered {
                // Whole sides are taken to reach every edge.
                None => 0.0,
                Some(_) => distance(*facing, faces, edge),
            };
            let (inside, short) = (cull.is_none(), away > 0.0);
            if (inside || short) && !covered.is_some_and(|covered| covered.edge(*facing, edge, inside, short)) {
                continue;
            }
            for face in faces {
                let uvs = edge_uvs(*facing, edge, away, &face.positions);
                if uvs.iter().all(|uv| uv[1] > height) {
                    continue;
                }
                add(face, uvs, sprite, clear);
            }
        }
    }
    out
}

/// How far the quads stay away from side `edge` of the block. On a side that faces up or down, the original measures from west to east
/// for every edge.
fn distance(facing: Dir, faces: &[&Face], edge: Dir) -> f32 {
    let axis = if facing.axis() == 1 { 0 } else { edge.axis() };
    let along = faces.iter().flat_map(|face| face.positions).map(|corner| corner[axis]);
    if edge.positive() { 1.0 - along.fold(0.0, f32::max) } else { along.fold(1.0, f32::min) }
}

/// Which part of an edge's picture comes on a quad that faces `facing`: the picture's upper side lies along `edge`.
fn edge_uvs(facing: Dir, edge: Dir, away: f32, corners: &[[f32; 3]; 4]) -> [[f32; 2]; 4] {
    let (x_face, up_or_down) = (facing.axis() == 0, |side: Dir| side.axis() == 1);
    let (u, v, turn_u, turn_v) = if up_or_down(facing) {
        let (u, v) = if edge.axis() == 0 { (2, 0) } else { (0, 2) };
        (u, v, matches!(edge, Dir::South | Dir::West), matches!(edge, Dir::East | Dir::South))
    } else {
        // Whether the side clockwise of this one is south or east.
        let clockwise = matches!(facing, Dir::North | Dir::East);
        let flat = if x_face { 2 } else { 0 };
        match edge {
            Dir::Up => (flat, 1, clockwise, true),
            Dir::Down => (flat, 1, !clockwise, false),
            // As the original has it: also for the sides west and north.
            _ => (1, flat, clockwise, true),
        }
    };
    let turned = |value: f32, turn: bool| if turn { 1.0 - value } else { value };
    corners.map(|corner| [turned(corner[u], turn_u), turned(corner[v], turn_v) - away])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_upper_side_of_the_picture_lies_along_the_edge() {
        for facing in Dir::ALL {
            for edge in Dir::ALL.into_iter().filter(|edge| edge.axis() != facing.axis()) {
                let on = if edge.positive() { 1.0 } else { 0.0 };
                let corner: [f32; 3] = std::array::from_fn(|axis| if axis == edge.axis() { on } else { 0.5 });
                let v = edge_uvs(facing, edge, 0.0, &[corner; 4])[0][1];
                // The original turns this around for the sides that lie before the middle.
                let wrong = facing.axis() != 1 && matches!(edge, Dir::North | Dir::West);
                assert_eq!(v, if wrong { 1.0 } else { 0.0 }, "{facing:?} {edge:?}");
            }
        }
    }
}
