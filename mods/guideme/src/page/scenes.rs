//! 3D scenes on a page: `SceneTagCompiler`, `BlockImageTagCompiler` and what can stand in a scene.
use super::attributes::plain;
use super::compile::{Compiler, Crash, Done, Parent, Sink};
use super::ids;
use crate::color::{Color, Name, WHITE};
use crate::layout::tree::{Block, Document, Shape, Tooltip};
use crate::md::Node;
use crate::scene::camera::{Point, Preset};
use crate::scene::filled::unpack;
use crate::scene::view::{Look, Mark, MarkShape, Plan, THICKNESS};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

/// The number of the next scene. The game keeps a clock for each number.
static NEXT: AtomicU32 = AtomicU32::new(1);

const VIEWS: [(&str, Preset); 3] = [
    ("isometric-north-east", Preset::NorthEast),
    ("isometric-north-west", Preset::NorthWest),
    ("up", Preset::Up),
];

fn moved(place: Point, by: [i32; 3]) -> Point {
    std::array::from_fn(|axis| place[axis] + by[axis] as f32)
}

fn is_mark(name: &str) -> bool {
    matches!(
        name,
        "BlockAnnotation" | "BoxAnnotation" | "LineAnnotation" | "DiamondAnnotation"
    )
}

impl Compiler<'_> {
    /// `<BlockImage id="..." />`: a picture of one block.
    pub fn block_image(&mut self, node: &Node, parent: Parent<'_>) -> Done {
        let sink = Sink::Blocks(parent);
        let Some(block) = self.block(sink, node)? else {
            return Ok(());
        };
        let mut plan = Plan::default();
        plan.camera.zoom = self.float(sink, node, "scale", 1.0)?;
        plan.camera
            .look_from(self.one_of(sink, node, "perspective", &VIEWS)?);
        let block = self.with_properties(sink, node, block)?;
        self.game.put(&mut plan.world, [0; 3], Some(block));
        plan.center();
        let scene = self
            .out
            .scene(plan, Look::default(), NEXT.fetch_add(1, Ordering::Relaxed));
        self.append_from(parent, scene, node)
    }

    /// `<GameScene>`.
    pub fn game_scene(&mut self, node: &Node, parent: Parent<'_>) -> Done {
        let sink = Sink::Blocks(parent);
        let mut look = Look {
            padding: self.int(sink, node, "padding", 5)?,
            ..Look::default()
        };
        let mut plan = Plan::default();
        plan.camera.zoom = self.float(sink, node, "zoom", 1.0)?;
        look.background = self.color(
            sink,
            node,
            "background",
            Some(Color::Named(Name::SceneBackground)),
        )?;
        for child in &node.children {
            let Some(tag) = child.tag() else { continue };
            match tag.name.as_deref().unwrap_or_default() {
                "Block" => self.scene_block(&mut plan, sink, child)?,
                "ImportStructure" => self.structure(&mut plan, sink, child)?,
                "Entity" => self.entity(&mut plan, sink, child)?,
                "RemoveBlocks" => self.remove_blocks(&mut plan, sink, child)?,
                "IsometricCamera" => {
                    plan.camera.yaw = self.float(sink, child, "yaw", 0.0)?;
                    plan.camera.pitch = self.float(sink, child, "pitch", 0.0)?;
                    plan.camera.roll = self.float(sink, child, "roll", 0.0)?;
                }
                "BlockAnnotationTemplate" => self.marks_everywhere(&mut plan, sink, child)?,
                name if is_mark(name) => self.mark(&mut plan, sink, name, child, [0; 3])?,
                _ => self.wrong(sink, "Unknown scene element", child)?,
            }
        }
        plan.camera.center = plan.world.center();
        plan.center();
        look.interactive = self.boolean(sink, node, "interactive", false)?;
        look.full_width = self.boolean(sink, node, "fullWidth", false)?;
        let scene = self
            .out
            .scene(plan, look, NEXT.fetch_add(1, Ordering::Relaxed));
        self.append_from(parent, scene, node)
    }

    fn scene_block(&mut self, plan: &mut Plan, sink: Sink<'_>, node: &Node) -> Done {
        let Some(block) = self.block(sink, node)? else {
            return Ok(());
        };
        let block = self.with_properties(sink, node, block)?;
        let place = self.place(sink, node)?;
        self.game.put(&mut plan.world, place, Some(block));
        Ok(())
    }

    fn structure(&mut self, plan: &mut Plan, sink: Sink<'_>, node: &Node) -> Done {
        let Some(address) = plain(node, "src")? else {
            return self.wrong(sink, "Missing src attribute", node);
        };
        let place = self.block_place(sink, node, "pos")?;
        let id = match ids::resolve_link(address, self.page) {
            Ok(id) => id,
            // The original stops the whole page when it can't read the address (B106).
            Err(_) => {
                return self.wrong(sink, &format!("Invalid structure path: {address}"), node);
            }
        };
        let Some(file) = self.files.file(&id) else {
            return self.wrong(sink, "Missing structure file", node);
        };
        let as_text = ids::path(&id).ends_with(".snbt");
        match self.game.structure(&mut plan.world, place, &file, as_text) {
            Ok(()) => Ok(()),
            Err(why) => self.wrong(sink, &why, node),
        }
    }

    fn entity(&mut self, plan: &mut Plan, sink: Sink<'_>, node: &Node) -> Done {
        let Some(id) = self.string(sink, node, "id")? else {
            return self.wrong(sink, "Missing attribute 'id'", node);
        };
        let mut data = mod_api::Compound::new();
        if let Some(text) = self.string(sink, node, "data")? {
            match self.game.data(&text) {
                Ok(Some(read)) => data = read,
                Ok(None) => {
                    return Err(Crash(
                        "The data of an entity has to stand between { and }".to_owned(),
                    ));
                }
                Err(why) => self.wrong(sink, &why, node)?,
            }
        }
        let Some(entity) = self.game.entity(&id, data) else {
            // The original forgets the second mark too.
            return self.wrong(sink, &format!("Failed to load entity '{id}"), node);
        };
        let mut place = [0.5, 0.0, 0.5];
        for (part, name) in place.iter_mut().zip(["x", "y", "z"]) {
            *part = self.float(sink, node, name, *part)?;
        }
        let yaw = self.float(sink, node, "rotationY", -90.0)?;
        let pitch = self.float(sink, node, "rotationX", 0.0)?;
        let being = self.game.stand(&mut plan.world, entity, place, yaw, pitch);
        plan.world.beings.extend(being);
        Ok(())
    }

    /// Takes blocks away while it walks over them. The list of blocks changes under its feet, so it skips some, sees some
    /// twice, or stumbles over the end: that goes as in Java.
    fn remove_blocks(&mut self, plan: &mut Plan, sink: Sink<'_>, node: &Node) -> Done {
        let Some(blocks) = self.blocks_of(sink, node)? else {
            return Ok(());
        };
        let mut walk = plan.world.filled.walk();
        loop {
            let next = walk.next(&plan.world.filled);
            let next = next.map_err(|at| {
                Crash(format!(
                    "Index {} out of bounds for length {}",
                    at.index, at.length
                ))
            })?;
            let Some(place) = next.map(unpack) else {
                return Ok(());
            };
            if plan
                .world
                .cells
                .get(&place)
                .is_some_and(|cell| self.is_one(&blocks, cell.state))
            {
                self.game.put(&mut plan.world, place, None);
            }
        }
    }

    /// `BlockAnnotationTemplate`: the same marks at every block of a kind.
    fn marks_everywhere(&mut self, plan: &mut Plan, sink: Sink<'_>, node: &Node) -> Done {
        let Some(blocks) = self.blocks_of(sink, node)? else {
            return Ok(());
        };
        let world = &plan.world;
        let places: Vec<[i32; 3]> = world
            .filled
            .iter()
            .map(unpack)
            .filter(|place| {
                world
                    .cells
                    .get(place)
                    .is_some_and(|cell| self.is_one(&blocks, cell.state))
            })
            .collect();
        for child in &node.children {
            let Some(tag) = child.tag() else { continue };
            match tag.name.as_deref().filter(|name| is_mark(name)) {
                Some(name) => places
                    .iter()
                    .try_for_each(|place| self.mark(plan, sink, name, child, *place))?,
                None => self.wrong(
                    sink,
                    "Element is not supported as an annotation template",
                    child,
                )?,
            }
        }
        Ok(())
    }

    /// `AnnotationTagCompiler`: a mark in the scene, with what is said when the mouse is on it.
    fn mark(
        &mut self,
        plan: &mut Plan,
        sink: Sink<'_>,
        name: &str,
        node: &Node,
        by: [i32; 3],
    ) -> Done {
        let white = Some(WHITE);
        let mut mark = match name {
            "BlockAnnotation" => {
                let place = self.place(sink, node)?;
                let color = self.color(sink, node, "color", white)?;
                Mark::block(
                    std::array::from_fn(|axis| place[axis].wrapping_add(by[axis])),
                    color.unwrap_or(WHITE),
                )
            }
            "DiamondAnnotation" => {
                let place = self.vector(sink, node, "pos")?;
                let color = self.color(sink, node, "color", white)?;
                Mark::new(MarkShape::Diamond(moved(place, by)), color.unwrap_or(WHITE))
            }
            _ => {
                let line = name == "LineAnnotation";
                let (from, to) = if line { ("from", "to") } else { ("min", "max") };
                let (mut from, mut to) =
                    (self.vector(sink, node, from)?, self.vector(sink, node, to)?);
                let color = self.color(sink, node, "color", white)?;
                let thickness = self.float(sink, node, "thickness", THICKNESS)?;
                let on_top = self.boolean(sink, node, "alwaysOnTop", false)?;
                if !line {
                    for axis in 0..3 {
                        if from[axis] > to[axis] {
                            std::mem::swap(&mut from[axis], &mut to[axis]);
                        }
                    }
                }
                let (from, to) = (moved(from, by), moved(to, by));
                let shape = if line {
                    MarkShape::Line {
                        from,
                        to,
                        thickness,
                        on_top,
                    }
                } else {
                    MarkShape::Box {
                        min: from,
                        max: to,
                        thickness,
                        on_top,
                    }
                };
                Mark::new(shape, color.unwrap_or(WHITE))
            }
        };
        mark.tooltip = self.tooltip(node)?;
        plan.add(mark);
        Ok(())
    }

    /// What stands in a tag, as a small page of its own.
    fn tooltip(&mut self, node: &Node) -> Done<Option<Tooltip>> {
        let page = std::mem::take(&mut self.out);
        let holder = self.out.block(Block::holder(Shape::Column));
        self.out.append(None, holder);
        let done = self.blocks(&node.children, Parent::In(holder));
        let mut small: Document = std::mem::replace(&mut self.out, page);
        done?;
        let children = small.children(holder);
        let Some((first, last)) = children.first().copied().zip(children.last().copied()) else {
            return Ok(None);
        };
        small[first].margin.top = 0;
        small[last].margin.bottom = 0;
        Ok(Some(Tooltip::Content(Arc::new(Mutex::new(small)), holder)))
    }
}
