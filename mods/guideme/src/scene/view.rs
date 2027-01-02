//! A 3D scene as a part of a page, `LytGuidebookScene` and `GuidebookScene`: how big it is, its buttons, the marks in it
//! and what the mouse does.
use super::camera::{Camera, Point, Ray};
use super::world::{Seen, World, center_on};
use crate::color::{Color, Name, Tone};
use crate::layout::Context;
use crate::layout::rect::{Rect, Sides, Size, round};
use crate::layout::tree::{Block, BlockId, Document, Kind, Shape, Tooltip};
use mod_api::Text;

/// The buttons beside a scene, `GuideIconButton.Role`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Marks,
    ZoomIn,
    ZoomOut,
    Reset,
}

/// `SceneAnnotation`.
#[derive(Clone, Debug)]
pub struct Mark {
    pub shape: MarkShape,
    pub color: Color,
    pub tooltip: Option<Tooltip>,
    pub hovered: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MarkShape {
    /// `InWorldBoxAnnotation`.
    Box {
        min: Point,
        max: Point,
        thickness: f32,
        on_top: bool,
    },
    /// `InWorldLineAnnotation`.
    Line {
        from: Point,
        to: Point,
        thickness: f32,
        on_top: bool,
    },
    /// `DiamondAnnotation`, which is drawn over the scene.
    Diamond(Point),
}

pub const THICKNESS: f32 = 0.5 / 16.0;

impl Mark {
    pub fn block(place: [i32; 3], color: Color) -> Mark {
        let min = place.map(|part| part as f32);
        let shape = MarkShape::Box {
            min,
            max: min.map(|part| part + 1.0),
            thickness: THICKNESS,
            on_top: false,
        };
        Mark::new(shape, color)
    }

    pub fn new(shape: MarkShape, color: Color) -> Mark {
        Mark {
            shape,
            color,
            tooltip: None,
            hovered: false,
        }
    }

    /// `getScreenBounds`.
    fn seen(&self, seen: &mut Seen, matrix: &super::camera::Matrix) {
        match self.shape {
            MarkShape::Box {
                min,
                max,
                thickness,
                ..
            } => {
                seen.add_box(
                    matrix,
                    min.map(|part| part - thickness),
                    max.map(|part| part + thickness),
                );
            }
            MarkShape::Line {
                from,
                to,
                thickness,
                ..
            } => {
                for end in [from, to] {
                    let half = thickness / 2.0;
                    seen.add_box(
                        matrix,
                        end.map(|part| part - half),
                        end.map(|part| part + half),
                    );
                }
            }
            MarkShape::Diamond(_) => {}
        }
    }

    /// `intersect`. A line tells the square of how far it is, a box doesn't: that's how the original compares them too.
    fn hit(&self, ray: &Ray) -> Option<f32> {
        match self.shape {
            MarkShape::Box {
                min,
                max,
                thickness,
                ..
            } => ray
                .through(
                    min.map(|part| part - thickness),
                    max.map(|part| part + thickness),
                )
                .map(|[near, _]| near),
            MarkShape::Line {
                from,
                to,
                thickness,
                ..
            } => {
                let (apart, place) = ray.nearest(from, to);
                if apart > thickness * thickness / 4.0 {
                    return None;
                }
                let square = |way: Point| way[0] * way[0] + way[1] * way[1] + way[2] * way[2];
                Some(
                    square(std::array::from_fn(|axis| place[axis] - ray.from[axis]))
                        / square(ray.way),
                )
            }
            MarkShape::Diamond(_) => None,
        }
    }

    /// The colour, lighter when the mouse is on it. `behind` is for what stands behind a block.
    pub fn tone(&self, behind: bool) -> u32 {
        let mut tone: Tone = self.color.tone();
        if behind {
            tone = tone.darker(50.0).faded(0.5);
        }
        if self.hovered {
            tone = tone.lighter(50.0);
        }
        tone.argb()
    }
}

/// Which mark the mouse is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum On {
    InWorld(usize),
    Over(usize),
    /// The one around the block under the mouse, which only stays as long as the mouse does.
    Block,
}

/// Turning (left button) or moving (right button) a scene.
#[derive(Clone, Copy, Debug)]
struct Drag {
    turning: bool,
    from: [i32; 2],
    camera: Camera,
}

#[derive(Debug)]
pub struct SceneBox {
    pub world: World,
    pub camera: Camera,
    /// How it looked in the beginning.
    first: Camera,
    pub interactive: bool,
    pub full_width: bool,
    pub background: Option<Color>,
    pub marks: Vec<Mark>,
    pub over: Vec<Mark>,
    /// The mark around the block under the mouse.
    pub around: Option<Mark>,
    on: Option<On>,
    pub marks_hidden: bool,
    pub viewport: BlockId,
    pub toolbar: Option<BlockId>,
    drag: Option<Drag>,
    /// A number of its own among all scenes, for the game's clock.
    pub id: u32,
}

/// What a scene is made of before it is on a page.
#[derive(Debug, Default)]
pub struct Plan {
    pub world: World,
    pub camera: Camera,
    pub marks: Vec<Mark>,
    pub over: Vec<Mark>,
}

impl Plan {
    /// `getScreenBounds`, as if the scene wasn't moved.
    fn seen(&self) -> [f32; 4] {
        seen(&self.world, &self.camera, &self.marks)
    }

    /// `centerScene`.
    pub fn center(&mut self) {
        let seen = self.seen();
        center_on(&mut self.camera, seen);
    }

    pub fn add(&mut self, mark: Mark) {
        match mark.shape {
            MarkShape::Diamond(_) => self.over.push(mark),
            _ => self.marks.push(mark),
        }
    }
}

fn seen<'a>(world: &World, camera: &Camera, marks: impl IntoIterator<Item = &'a Mark>) -> [f32; 4] {
    let matrix = Camera {
        offset: [0.0; 2],
        ..*camera
    }
    .matrix();
    let mut all = Seen(world.seen(&matrix).unwrap_or_default());
    marks
        .into_iter()
        .for_each(|mark| mark.seen(&mut all, &matrix));
    all.0
}

/// What the page asks for a scene.
#[derive(Debug)]
pub struct Look {
    pub interactive: bool,
    pub full_width: bool,
    pub background: Option<Color>,
    pub padding: i32,
}

impl Default for Look {
    fn default() -> Look {
        Look {
            interactive: false,
            full_width: false,
            background: None,
            padding: 5,
        }
    }
}

impl Document {
    /// Puts a scene on the page, not in anything yet.
    pub fn scene(&mut self, plan: Plan, look: Look, id: u32) -> BlockId {
        let viewport = self.block(Block::new(Kind::Viewport));
        let marked = !plan.marks.is_empty() || !plan.over.is_empty();
        let scene = SceneBox {
            first: plan.camera,
            world: plan.world,
            camera: plan.camera,
            interactive: look.interactive,
            full_width: look.full_width,
            background: look.background,
            marks: plan.marks,
            over: plan.over,
            around: None,
            on: None,
            marks_hidden: false,
            viewport,
            toolbar: None,
            drag: None,
            id,
        };
        let whole = self.block(Block::holder(Shape::Scene(Box::new(scene))));
        if let Some(holder) = self.holder_mut(whole) {
            holder.padding = Sides::all(look.padding);
        }
        self.append(Some(whole), viewport);
        if look.interactive {
            let toolbar = self.block(Block::holder(Shape::Column));
            let marks = marked.then_some(Button::Marks);
            for button in marks
                .into_iter()
                .chain([Button::ZoomIn, Button::ZoomOut, Button::Reset])
            {
                let button = self.block(Block::new(Kind::Button(button)));
                self.append(Some(toolbar), button);
            }
            self.append(Some(whole), toolbar);
            if let Some(scene) = self.scene_mut(whole) {
                scene.toolbar = Some(toolbar);
            }
        }
        whole
    }

    pub fn scene_mut(&mut self, id: BlockId) -> Option<&mut SceneBox> {
        match &mut self.holder_mut(id)?.shape {
            Shape::Scene(scene) => Some(scene),
            _ => None,
        }
    }

    pub fn scene_ref(&self, id: BlockId) -> Option<&SceneBox> {
        match &self.holder(id)?.shape {
            Shape::Scene(scene) => Some(scene),
            _ => None,
        }
    }

    /// `LytGuidebookScene.computeBoxLayout`.
    pub(crate) fn compute_scene(
        &mut self,
        context: &mut Context<'_>,
        id: BlockId,
        [x, y]: [i32; 2],
        width: i32,
    ) -> Rect {
        let Some(holder) = self.holder(id) else {
            return Rect::default();
        };
        let padding = holder.padding;
        let Shape::Scene(scene) = &holder.shape else {
            return Rect::default();
        };
        let size = scene.preferred();
        let (toolbar, viewport) = (scene.toolbar, scene.viewport);
        let mut scene_width = if scene.full_width {
            width
        } else {
            (size.w + padding.wide()).min(width)
        };
        let mut toolbar_bounds = Rect::default();
        if let Some(toolbar) = toolbar {
            toolbar_bounds = self.lay_out(context, toolbar, [x, y], 0);
            if scene_width + toolbar_bounds.w > width {
                scene_width = width - toolbar_bounds.w;
            }
            toolbar_bounds =
                self.lay_out(context, toolbar, [x + scene_width, y], width - scene_width);
        }
        let bounds = Rect::new(x, y, scene_width.max(10), size.h + padding.high());
        self[viewport].bounds = bounds;
        if let Some(scene) = self.scene_mut(id) {
            scene.camera.viewport = bounds.size();
        }
        bounds.union(toolbar_bounds)
    }
}

impl SceneBox {
    /// `getPreferredSize`: as big as it was in the beginning.
    fn preferred(&self) -> Size {
        let camera = Camera {
            center: self.camera.center,
            ..self.first
        };
        let [left, bottom, right, top] =
            seen(&self.world, &camera, self.marks.iter().chain(&self.around));
        Size {
            w: (right - left).abs().ceil() as i32,
            h: (top - bottom).abs().ceil() as i32,
        }
    }

    /// The marks to draw in the scene.
    pub fn shown_marks(&self) -> impl Iterator<Item = &Mark> {
        let marks = if self.marks_hidden {
            &[][..]
        } else {
            &self.marks[..]
        };
        marks.iter().chain(&self.around)
    }

    /// Where a `DiamondAnnotation` is on the page.
    pub fn diamond(&self, mark: &Mark, viewport: Rect) -> Rect {
        let MarkShape::Diamond(place) = mark.shape else {
            return Rect::default();
        };
        let [x, y] = self.camera.to_page(place, viewport);
        Rect::new(round(x) - 8, round(y) - 8, 16, 16)
    }

    /// `getTooltip`: finds what the mouse is on, marks it, and gives what to say about it.
    pub fn hover(&mut self, at: [f32; 2], viewport: Rect) -> Option<Tooltip> {
        if viewport.is_empty() {
            self.leave();
            return None;
        }
        if !self.marks_hidden
            && let Some(on) = self.pick(at, viewport)
        {
            self.set_on(Some(on));
            return self.mark(on)?.tooltip.clone();
        }
        let place = self.world.pick(&self.camera.ray(at, viewport));
        self.set_on(None);
        let place = place?;
        let name = self.world.cells.get(&place)?.name.clone();
        let mut mark = Mark::block(place, Color::Named(Name::InWorldBlockHighlight));
        mark.tooltip = Some(Tooltip::Lines(vec![Text::translate(name, Vec::new())]));
        mark.hovered = true;
        let tooltip = mark.tooltip.clone();
        self.around = Some(mark);
        self.on = Some(On::Block);
        tooltip
    }

    /// `onMouseLeave`.
    pub fn leave(&mut self) {
        self.set_on(None);
    }

    fn mark(&mut self, on: On) -> Option<&mut Mark> {
        match on {
            On::InWorld(index) => self.marks.get_mut(index),
            On::Over(index) => self.over.get_mut(index),
            On::Block => self.around.as_mut(),
        }
    }

    fn set_on(&mut self, on: Option<On>) {
        if self.on == on {
            return;
        }
        if let Some(before) = self.on.take()
            && let Some(mark) = self.mark(before)
        {
            mark.hovered = false;
        }
        self.around = None;
        self.on = on;
        if let Some(on) = on
            && let Some(mark) = self.mark(on)
        {
            mark.hovered = true;
        }
    }

    /// `pickAnnotation`, of the marks that have something to say.
    fn pick(&self, at: [f32; 2], viewport: Rect) -> Option<On> {
        let over = self.over.iter().enumerate().rev();
        for (index, mark) in over.filter(|(_, mark)| mark.tooltip.is_some()) {
            if self.diamond(mark, viewport).contains_point(at) {
                return Some(On::Over(index));
            }
        }
        let ray = self.camera.ray(at, viewport);
        let (mut found, mut nearest) = (None, f32::INFINITY);
        for (index, mark) in self
            .marks
            .iter()
            .enumerate()
            .filter(|(_, mark)| mark.tooltip.is_some())
        {
            if let Some(far) = mark.hit(&ray)
                && far < nearest
            {
                (found, nearest) = (Some(On::InWorld(index)), far);
            }
        }
        found
    }

    /// A click on the scene. True when the mouse belongs to it until the button is let go.
    pub fn press(&mut self, at: [i32; 2], button: u8) -> bool {
        if !self.interactive || button > 1 {
            return false;
        }
        self.drag = Some(Drag {
            turning: button == 0,
            from: at,
            camera: self.camera,
        });
        true
    }

    pub fn release(&mut self) {
        self.drag = None;
    }

    /// True when the scene followed the mouse.
    pub fn drag(&mut self, at: [i32; 2]) -> bool {
        let Some(drag) = self.drag else { return false };
        let (x, y) = ((at[0] - drag.from[0]) as f32, (at[1] - drag.from[1]) as f32);
        if drag.turning {
            self.camera.yaw = drag.camera.yaw + x;
            self.camera.pitch = drag.camera.pitch + y;
        } else {
            self.camera.offset = [drag.camera.offset[0] + x, drag.camera.offset[1] - y];
        }
        true
    }

    /// A click on one of the buttons.
    pub fn button(&mut self, button: Button) {
        match button {
            Button::Marks => self.marks_hidden = !self.marks_hidden,
            Button::ZoomIn => self.camera.zoom = (self.camera.zoom + 0.5).clamp(0.1, 8.0),
            Button::ZoomOut => self.camera.zoom = (self.camera.zoom - 0.5).clamp(0.1, 8.0),
            Button::Reset => {
                let first = self.first;
                self.camera.restore(&first);
            }
        }
    }
}
