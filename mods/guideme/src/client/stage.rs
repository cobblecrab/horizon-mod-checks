//! Draws a 3D scene, `LytGuidebookScene.Viewport`, `GuidebookLevelRenderer` and `InWorldAnnotationRenderer`. Horizon draws
//! what moves: chests, banners and so on. The blocks, mobs, water and marks are added to that, see [`Stage`].
use super::brush::Brush;
use super::paint::{self, Around};
use crate::color::Color;
use crate::engine::{self, Built, Face, Shape, Stage, Thing};
use crate::layout::rect::Rect;
use crate::layout::tree::{BlockId, Document};
use crate::scene::camera::Point;
use crate::scene::filled::unpack;
use crate::scene::view::{Mark, MarkShape, SceneBox};
use mod_api::{ClientHost, GuiEntity, Identifier, Scene, SceneBlock, SceneClock, SceneView};
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

/// The faces of every scene that was drawn on this page, by the scene's number.
#[derive(Default)]
pub struct Shapes {
    mark: u64,
    all: HashMap<u32, Arc<Shape>>,
}

impl Shapes {
    pub fn forget(&mut self) {
        engine::undress();
        self.all.clear();
    }

    fn of(shapes: &RefCell<Shapes>, host: &dyn ClientHost, scene: &SceneBox) -> Arc<Shape> {
        let mut own = shapes.borrow_mut();
        let mark = engine::ask(host, |engine| engine.build_mark()).unwrap_or_default();
        if own.mark != mark {
            own.mark = mark;
            own.all.clear();
        }
        let make = || {
            let places = scene.world.filled.iter().map(unpack);
            let blocks: Vec<Built> = places
                .filter_map(|place| {
                    let cell = scene.world.cells.get(&place)?;
                    let fields = cell.entity.as_ref().map(|entity| entity.fields.nbt.clone());
                    Some(Built {
                        place,
                        state: cell.state,
                        fields,
                    })
                })
                .collect();
            let things: Vec<Thing> = (scene.world.beings.iter())
                .filter_map(|being| match &being.entity.entity {
                    GuiEntity::Kind { kind, data } => Some(Thing {
                        kind: kind.clone(),
                        data: data.clone(),
                        place: being.entity.pos,
                        yaw: being.entity.yaw,
                        pitch: being.entity.head_pitch,
                        around: being.around,
                    }),
                    _ => None,
                })
                .collect();
            let built = engine::ask(host, move |engine| engine.built(&blocks, &things));
            Arc::new(built.unwrap_or_default())
        };
        own.all.entry(scene.id).or_insert_with(make).clone()
    }
}

/// What of a scene Horizon draws itself.
fn cast(scene: &SceneBox, now: u64) -> Scene {
    let mut blocks: Vec<SceneBlock> = scene
        .world
        .cells
        .iter()
        .filter(|(_, cell)| cell.entity.is_some())
        .map(|(place, cell)| SceneBlock::new(*place, cell.state, cell.entity.clone()))
        .collect();
    blocks.sort_unstable_by_key(|block| block.pos);
    let (tick, partial) = (now / 50, (now % 50) as f32 / 50.0);
    let clock = SceneClock::new(scene.id, tick, partial).animate_blocks(false);
    Scene::new(blocks).with_clock(clock)
}

fn plus(a: Point, b: Point, times: f32) -> Point {
    std::array::from_fn(|axis| a[axis] + b[axis] * times)
}

fn cross(a: Point, b: Point) -> Point {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// Not a number for a line without a length, as in Java. Such a line isn't drawn.
fn normal(a: Point) -> Point {
    let length = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt();
    a.map(|part| part / length)
}

/// `ARGB.multiply` with a grey, from `argb` to how the game wants it: red in the lowest byte.
fn shaded(argb: u32, shade: f32) -> u32 {
    let grey = (shade * 255.0) as u32;
    let part = |shift: u32| (argb >> shift & 0xFF) * grey / 255;
    argb & 0xFF00_0000 | part(0) << 16 | part(8) << 8 | part(16)
}

/// `strut`: a beam from one place to another.
fn strut(faces: &mut Vec<Face>, from: Point, to: Point, argb: u32, thickness: f32, ends: bool) {
    let along = normal(plus(to, from, -1.0));
    let upright = (from[0] - to[0]).abs() < 0.01 && (from[2] - to[2]).abs() < 0.01;
    let above = if upright {
        [1.0, 0.0, 0.0]
    } else {
        [0.0, 1.0, 0.0]
    };
    let right = normal(cross(along, above));
    let up = normal(cross(right, along));
    let half = thickness * 0.5;
    // Which end, how far up and how far to the right.
    let corner =
        |end: Point, ups: f32, rights: f32| plus(plus(end, up, ups * half), right, rights * half);
    let mut face = |facing: Point, corners: [Point; 4]| {
        // The side of a block that this face looks like most. The first one wins, in Java's order.
        let mut best = (f32::MIN, 1.0);
        for (side, shade) in engine::SIDES.iter().zip([0.5, 1.0, 0.8, 0.8, 0.6, 0.6]) {
            let near = (0..3).map(|axis| facing[axis] * side[axis] as f32).sum();
            if near > best.0 {
                best = (near, shade);
            }
        }
        faces.push(Face {
            corners,
            uv: [[0.0, 1.0], [0.0, 0.0], [1.0, 0.0], [1.0, 1.0]],
            colors: [shaded(argb, best.1); 4],
            shine: None,
        });
    };
    let back = |way: Point| way.map(|part| -part);
    let (a, b) = (from, to);
    if ends {
        // The original gives the first end the shade of its underside.
        face(
            back(up),
            [
                corner(a, 1.0, -1.0),
                corner(a, -1.0, -1.0),
                corner(a, -1.0, 1.0),
                corner(a, 1.0, 1.0),
            ],
        );
        face(
            along,
            [
                corner(b, 1.0, 1.0),
                corner(b, -1.0, 1.0),
                corner(b, -1.0, -1.0),
                corner(b, 1.0, -1.0),
            ],
        );
    }
    face(
        back(right),
        [
            corner(a, 1.0, -1.0),
            corner(b, 1.0, -1.0),
            corner(b, -1.0, -1.0),
            corner(a, -1.0, -1.0),
        ],
    );
    face(
        right,
        [
            corner(b, -1.0, 1.0),
            corner(b, 1.0, 1.0),
            corner(a, 1.0, 1.0),
            corner(a, -1.0, 1.0),
        ],
    );
    face(
        up,
        [
            corner(a, 1.0, -1.0),
            corner(a, 1.0, 1.0),
            corner(b, 1.0, 1.0),
            corner(b, 1.0, -1.0),
        ],
    );
    face(
        back(up),
        [
            corner(b, -1.0, -1.0),
            corner(b, -1.0, 1.0),
            corner(a, -1.0, 1.0),
            corner(a, -1.0, -1.0),
        ],
    );
}

/// `InWorldAnnotationRenderer.render` for one mark.
fn beams(faces: &mut Vec<Face>, mark: &Mark, argb: u32) {
    match mark.shape {
        MarkShape::Line {
            from,
            to,
            thickness,
            ..
        } => strut(faces, from, to, argb, thickness, true),
        MarkShape::Box {
            min,
            max,
            thickness,
            ..
        } => {
            let half = thickness * 0.5;
            for axis in 0..3 {
                // The beams to the side go over the corners, the others stay between them.
                let (out, ends) = if axis == 0 {
                    (half, true)
                } else {
                    (-half, false)
                };
                let (next, last) = ((axis + 1) % 3, (axis + 2) % 3);
                if (max[axis] - min[axis]) == 0.0 {
                    continue;
                }
                let away = if max[axis] > min[axis] { out } else { -out };
                for corner in 0..4 {
                    let (mut from, mut to) = (min, max);
                    from[next] = if corner & 1 == 0 {
                        min[next]
                    } else {
                        max[next]
                    };
                    from[last] = if corner & 2 == 0 {
                        min[last]
                    } else {
                        max[last]
                    };
                    (to[next], to[last]) = (from[next], from[last]);
                    from[axis] -= away;
                    to[axis] += away;
                    strut(faces, from, to, argb, thickness, ends);
                }
            }
        }
        MarkShape::Diamond(_) => {}
    }
}

/// `TheEndGatewayRenderer` and `BeaconRenderer.submitBeaconBeam`. A gateway in a guide never gets older than what is left
/// over of a tick, so it's always just appearing: its beam grows for a twentieth of a second and starts again.
fn gateway(place: engine::Place, now: u64, [left, above, right, below]: [f32; 4]) -> Vec<Face> {
    const TOP_OF_THE_WORLD: f32 = 319.0;
    let part = (now % 50) as f32 / 50.0;
    let time = (now / 50 % 40) as f32 + part;
    let scale = (part / 200.0 * std::f32::consts::PI).sin();
    let height = (scale * TOP_OF_THE_WORLD).floor();
    if height <= 0.0 {
        return Vec::new();
    }
    let whole = |number: f32| number - number.floor();
    let last = whole(-time * 0.2 - (-time * 0.1).floor()) - 1.0;
    let turned = (time * 2.25 - 45.0).to_radians();
    let turn = |x: f32, z: f32| {
        [
            x * turned.cos() + z * turned.sin(),
            z * turned.cos() - x * turned.sin(),
        ]
    };
    let (thin, wide) = (0.15, 0.175);
    let inner = [
        turn(0.0, thin),
        turn(thin, 0.0),
        turn(-thin, 0.0),
        turn(0.0, -thin),
    ];
    let outer = [[-wide, -wide], [wide, -wide], [-wide, wide], [wide, wide]];
    let mut faces = Vec::new();
    // Around it is the same colour once more, nearly clear.
    for (corners, stretched, alpha) in [(inner, 0.5 / thin, 0xFF), (outer, 1.0, 32)] {
        let first = height * 2.0 * scale * stretched + last;
        for (a, b) in [(0, 1), (3, 2), (1, 3), (2, 0)] {
            let at = |corner: usize, up: f32| {
                let [x, z] = corners[corner];
                [
                    place[0] as f32 + 0.5 + x,
                    place[1] as f32 + up,
                    place[2] as f32 + 0.5 + z,
                ]
            };
            let face = Face {
                corners: [at(a, height), at(a, -height), at(b, -height), at(b, height)],
                uv: [[right, first], [right, last], [left, last], [left, first]],
                colors: [alpha << 24 | 0xBD_4EC7; 4],
                shine: None,
            };
            faces.extend(face.repeated(above, below - above));
        }
    }
    faces
}

/// Light that is added to nothing hides what is behind the scene in the original, because a scene is a picture of its own
/// there. So behind everything comes a black face in the same shape, as solid as that light.
fn darkened(faces: Vec<Face>, shine: &[Face]) -> Vec<Face> {
    let depths = faces
        .iter()
        .chain(shine)
        .flat_map(|face| face.corners)
        .map(|corner| corner[2]);
    let far = depths.fold(f32::MAX, f32::min) - 1.0;
    let light = shine.iter().filter(|face| face.shine.is_none());
    let dark = light.map(|face| Face {
        corners: face.corners.map(|[x, y, _]| [x, y, far]),
        colors: face.colors.map(|color| color & 0xFF00_0000),
        ..*face
    });
    dark.chain(faces).collect()
}

/// Light that is added also hides the light that comes after it and is further away. Horizon can add light, but without that.
/// So here each face loses the parts that are behind an earlier one.
fn unhidden(shine: Vec<Face>) -> Vec<Face> {
    type Point = ([f32; 3], [f32; 2]);
    /// The part of a flat shape with straight sides where `side` isn't below zero.
    fn cut(shape: &[Point], side: impl Fn([f32; 3]) -> f32) -> Vec<Point> {
        let mut kept = Vec::with_capacity(shape.len() + 1);
        for (at, from) in shape.iter().enumerate() {
            let to = &shape[(at + 1) % shape.len()];
            let (here, there) = (side(from.0), side(to.0));
            if here >= 0.0 {
                kept.push(*from);
            }
            if (here > 0.0 && there < 0.0) || (here < 0.0 && there > 0.0) {
                let part = here / (here - there);
                let between = |from: f32, to: f32| from + (to - from) * part;
                kept.push((
                    std::array::from_fn(|axis| between(from.0[axis], to.0[axis])),
                    std::array::from_fn(|axis| between(from.1[axis], to.1[axis])),
                ));
            }
        }
        kept
    }
    fn size(shape: &[Point]) -> f32 {
        let turn = |at: usize| {
            let ([x, y, _], [to_x, to_y, _]) = (shape[at].0, shape[(at + 1) % shape.len()].0);
            x * to_y - to_x * y
        };
        (0..shape.len()).map(turn).sum::<f32>() / 2.0
    }
    /// A triangle of an earlier face: where it is, its three sides, and how near it is at each place.
    struct Before {
        low: [f32; 2],
        high: [f32; 2],
        sides: [[f32; 3]; 3],
        depth: [f32; 3],
    }
    let value = |[a, b, c]: [f32; 3], [x, y, _]: [f32; 3]| a * x + b * y + c;
    let mut before: Vec<Before> = Vec::new();
    let mut left = Vec::with_capacity(shine.len());
    for face in shine {
        if face.shine.is_some() {
            left.push(face);
            continue;
        }
        let mut own = Vec::with_capacity(2);
        for corners in [[0, 1, 2], [0, 2, 3]] {
            let mut shape = corners.map(|corner| (face.corners[corner], face.uv[corner]));
            let twice = size(&shape) * 2.0;
            if twice.abs() < 1e-4 {
                continue;
            }
            if twice < 0.0 {
                shape.swap(1, 2);
            }
            let points = shape.map(|(point, _)| point);
            let sides = [0, 1, 2].map(|at| {
                let ([x, y, _], [to_x, to_y, _]) = (points[at], points[(at + 1) % 3]);
                let (a, b) = (y - to_y, to_x - x);
                [a, b, -(a * x + b * y)]
            });
            // Each side's value is `twice` at the corner across from it, and nothing at the other two.
            let depth = std::array::from_fn(|part| {
                let across = [2, 0, 1].map(|corner: usize| points[corner][2]);
                (0..3).map(|at| sides[at][part] * across[at]).sum::<f32>() / twice.abs()
            });
            let edge = |axis: usize, pick: fn(f32, f32) -> f32| {
                pick(pick(points[0][axis], points[1][axis]), points[2][axis])
            };
            let made = Before {
                low: [edge(0, f32::min), edge(1, f32::min)],
                high: [edge(0, f32::max), edge(1, f32::max)],
                sides,
                depth,
            };
            let mut pieces = vec![shape.to_vec()];
            for other in &before {
                if (0..2).any(|axis| {
                    made.high[axis] <= other.low[axis] || made.low[axis] >= other.high[axis]
                }) {
                    continue;
                }
                let nearer: [f32; 3] =
                    std::array::from_fn(|part| other.depth[part] - made.depth[part]);
                // At the same place both are seen, as in the original.
                let nearer = [nearer[0], nearer[1], nearer[2] - 1e-3];
                pieces = pieces
                    .into_iter()
                    .flat_map(|piece| {
                        let mut out = Vec::new();
                        let mut rest = piece.clone();
                        for side in other.sides.into_iter().chain([nearer]) {
                            out.push(cut(&rest, |point| -value(side, point)));
                            rest = cut(&rest, |point| value(side, point));
                            if rest.len() < 3 {
                                return vec![piece];
                            }
                        }
                        out
                    })
                    .filter(|piece| piece.len() > 2 && size(piece) > 1e-3)
                    .collect();
            }
            for piece in pieces {
                for at in (1..piece.len() - 1).step_by(2) {
                    let corners =
                        [0, at, at + 1, (at + 2).min(piece.len() - 1)].map(|at| piece[at]);
                    left.push(Face {
                        corners: corners.map(|(point, _)| point),
                        uv: corners.map(|(_, uv)| uv),
                        ..face
                    });
                }
            }
            own.push(made);
        }
        before.append(&mut own);
    }
    left
}

/// Which faces are drawn, and which of them first.
#[derive(Clone, Copy, PartialEq)]
enum Order {
    /// Those that show their front, in the order they came in.
    Front,
    /// The same, but sorted the way the original does it for everything see-through: by where they are from north to south,
    /// wherever the camera is. What comes later and is behind isn't seen, such as the block inside a slime block.
    North,
}

/// Puts faces where the camera sees them, `scale` dots of the interface for each of the page.
fn seen(
    mut faces: Vec<Face>,
    order: Order,
    scene: &SceneBox,
    scale: f32,
    off: [f32; 2],
) -> Vec<Face> {
    if order == Order::North {
        faces.sort_by(|a, b| a.north().total_cmp(&b.north()));
    }
    let matrix = scene.camera.matrix();
    for face in &mut faces {
        face.corners = face.corners.map(|corner| {
            let [x, y, z] = matrix.apply(corner);
            [(x - off[0]) * scale, (off[1] - y) * scale, z * scale]
        });
    }
    faces.retain(|face| {
        let [a, b, c, d] = face.corners;
        // The two lines from corner to corner, so that a face with two corners in one place has a front too.
        let (one, two) = (plus(c, a, -1.0), plus(d, b, -1.0));
        one[0] * two[1] - one[1] * two[0] < 0.0
    });
    faces
}

pub fn scene(document: &Document, id: BlockId, brush: &mut Brush<'_>, around: &Around<'_>) {
    let Some(scene) = document.scene_ref(id) else {
        return;
    };
    let viewport = document[scene.viewport].bounds;
    if let Some(color) = scene.background {
        brush.fill_color(viewport, color);
    }
    let clip = brush.viewport();
    let (left, top) = (viewport.x.max(clip.x), viewport.y.max(clip.y));
    let (right, bottom) = (
        viewport.right().min(clip.right()),
        viewport.bottom().min(clip.bottom()),
    );
    if right > left && bottom > top {
        let part = Rect::new(left, top, right - left, bottom - top);
        let middle = |start: i32, size: i32| start as f32 + size as f32 / 2.0;
        let off = [
            middle(part.x, part.w) - middle(viewport.x, viewport.w),
            middle(viewport.y, viewport.h) - middle(part.y, part.h),
        ];
        let camera = &scene.camera;
        let scale = brush.scale();
        let shape = Shapes::of(around.shapes, around.host, scene);
        // As good as in the same place, but before the same block that Horizon draws for a chest or a machine.
        let nearer = |mut face: Face| {
            for corner in &mut face.corners {
                corner[2] += 0.01;
            }
            face
        };
        let mut faces = seen(shape.solid.clone(), Order::Front, scene, scale, off);
        let columns = shape.gateways.iter().zip(std::iter::repeat(shape.beam));
        let columns =
            columns.filter_map(|(place, picture)| Some(gateway(*place, around.now, picture?)));
        faces.extend(seen(
            columns.flatten().collect(),
            Order::Front,
            scene,
            scale,
            off,
        ));
        // These came in their order already.
        faces.extend(seen(shape.clear.clone(), Order::Front, scene, scale, off));
        let shine = unhidden(seen(shape.shine.clone(), Order::North, scene, scale, off));
        let mut stage = Stage {
            roll: camera.roll,
            faces: darkened(faces, &shine).into_iter().map(nearer).collect(),
            stars: seen(shape.stars.clone(), Order::Front, scene, scale, off),
            now: around.now,
            shine: shine.into_iter().map(nearer).collect(),
            ..Stage::default()
        };
        let (mut behind, mut marks, mut on_top) = (Vec::new(), Vec::new(), Vec::new());
        for mark in scene.shown_marks() {
            let above = matches!(
                mark.shape,
                MarkShape::Box { on_top: true, .. } | MarkShape::Line { on_top: true, .. }
            );
            if above {
                beams(&mut on_top, mark, mark.tone(false));
            } else {
                beams(&mut behind, mark, mark.tone(true));
                beams(&mut marks, mark, mark.tone(false));
            }
        }
        // The original draws these as if they were items, but doesn't say which way each face looks. So the light of the
        // sun and the moon never falls on them, and what is left is 40 percent.
        let dim = |color: u32| {
            let part = |shift: u32| (f64::from(color >> shift & 0xFF) * 0.4).round() as u32;
            color & 0xFF00_0000 | part(0) | part(8) << 8 | part(16) << 16
        };
        for face in &mut behind {
            face.colors = face.colors.map(dim);
        }
        stage.behind = seen(behind, Order::Front, scene, scale, off);
        stage.marks = seen(marks, Order::North, scene, scale, off);
        stage.on_top = seen(on_top, Order::North, scene, scale, off);
        let view = SceneView::new(
            camera.seen_at(off[0], off[1]),
            camera.yaw + 180.0,
            camera.pitch,
            camera.scale() * scale,
        );
        brush.flush();
        let [x, y, w, h] = brush.on_screen(part);
        let cast = cast(scene, around.now);
        let drawn = engine::on_stage(stage, || {
            brush.draw.draw_scene([x, y, x + w, y + h], &cast, view)
        });
        if let Err(why) = drawn {
            say!("[guideme] can't draw a scene: {why:?}");
        }
    }
    if !scene.marks_hidden && !scene.over.is_empty() {
        brush.clip(viewport);
        for mark in &scene.over {
            let place = scene.diamond(mark, viewport);
            let tone = |color: Color| {
                let tone = color.tone();
                let tone = if mark.hovered {
                    tone.lighter(20.0)
                } else {
                    tone
                };
                tone.argb()
            };
            let Ok(file) = Identifier::parse("guideme:textures/guide/diamond.png") else {
                continue;
            };
            // The rim is the left half of the picture, what is in it the right one.
            let half = Rect::new(0, 0, 16, 16);
            let rim = tone(Color::Fixed(0xFFCC_CCCC));
            brush.picture(file.clone(), place, half, [32, 16], rim);
            brush.picture(file, place, half.moved(16, 0), [32, 16], tone(mark.color));
        }
        brush.unclip();
    }
    // The buttons beside it.
    if let Some(toolbar) = scene.toolbar {
        paint::block(document, toolbar, brush, around);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_gateways_beam_grows_and_starts_again() {
        let high = |now: u64| {
            let faces = gateway([0, 0, 0], now, [0.25, 0.5, 0.5, 0.75]);
            let corners = faces.iter().flat_map(|face| face.corners);
            corners.map(|corner| corner[1]).fold(0.0, f32::max)
        };
        assert_eq!(
            [high(0), high(9), high(10), high(49), high(50)],
            [0.0, 0.0, 1.0, 4.0, 0.0]
        );
        for face in gateway([0, 0, 0], 1234, [0.25, 0.5, 0.5, 0.75]) {
            assert!(
                face.uv.iter().all(|[_, v]| (0.5..=0.75).contains(v)),
                "{face:?}"
            );
        }
    }
}

#[cfg(test)]
mod light {
    use super::*;

    fn sheet(low: [f32; 2], high: [f32; 2], depth: f32) -> Face {
        Face {
            corners: [
                [low[0], low[1], depth],
                [low[0], high[1], depth],
                [high[0], high[1], depth],
                [high[0], low[1], depth],
            ],
            uv: [low, [low[0], high[1]], high, [high[0], low[1]]],
            colors: [0xFF80_8080; 4],
            shine: None,
        }
    }

    /// How much light is at a place.
    fn count(faces: &[Face], x: f32, y: f32) -> usize {
        let inside = |[a, b, c]: [[f32; 3]; 3]| {
            let turn =
                |a: [f32; 3], b: [f32; 3]| (b[0] - a[0]) * (y - a[1]) - (b[1] - a[1]) * (x - a[0]);
            let all = [turn(a, b), turn(b, c), turn(c, a)];
            all.iter().all(|side| *side > 0.0) || all.iter().all(|side| *side < 0.0)
        };
        let halves = faces.iter().flat_map(|face| {
            let [a, b, c, d] = face.corners;
            [[a, b, c], [a, c, d]]
        });
        halves.filter(|half| inside(*half)).count()
    }

    #[test]
    fn hides_what_is_behind_and_comes_later() {
        let near = sheet([2.0, 2.0], [6.0, 6.0], 5.0);
        let far = sheet([0.0, 0.0], [10.0, 10.0], 1.0);
        let first_near = unhidden(vec![near, far]);
        assert_eq!(count(&first_near, 3.1, 4.3), 1);
        assert_eq!(count(&first_near, 8.1, 4.3), 1);
        assert_eq!(count(&first_near, 1.1, 0.3), 1);
        let first_far = unhidden(vec![far, near]);
        assert_eq!(count(&first_far, 3.1, 4.3), 2);
        // Two at the same place both count, and the picture stays where it was.
        let same = unhidden(vec![far, far]);
        assert_eq!(count(&same, 3.1, 4.3), 2);
        for face in first_near {
            for (corner, uv) in face.corners.iter().zip(face.uv) {
                assert!((corner[0] - uv[0]).abs() < 1e-4 && (corner[1] - uv[1]).abs() < 1e-4);
            }
        }
    }

    #[test]
    fn hides_only_the_half_that_is_behind() {
        let mut slope = sheet([0.0, 0.0], [10.0, 10.0], 0.0);
        for corner in &mut slope.corners {
            corner[2] = corner[0];
        }
        let both = unhidden(vec![slope, sheet([0.0, 0.0], [10.0, 10.0], 5.0)]);
        assert_eq!(count(&both, 2.1, 4.3), 2);
        assert_eq!(count(&both, 8.1, 4.3), 1);
    }
}
