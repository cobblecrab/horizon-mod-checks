//! The bar at the right of a page, `GuideScrollbar`.
use super::brush::Brush;
use crate::layout::rect::Rect;

pub const WIDTH: i32 = 8;

#[derive(Debug, Default)]
pub struct Bar {
    pub x: i32,
    pub y: i32,
    pub height: i32,
    content: i32,
    pub at: i32,
    /// How far below its top the mouse holds the handle.
    held: Option<f64>,
}

impl Bar {
    pub fn rect(&self) -> Rect {
        Rect::new(self.x, self.y, WIDTH, self.height)
    }

    fn most(&self) -> i32 {
        (self.content - (self.height - 4)).max(0)
    }

    fn handle_top(&self) -> i32 {
        match self.most() {
            0 => 0,
            most => (self.at.wrapping_mul(self.height - self.handle()) / most).max(0),
        }
    }

    fn handle(&self) -> i32 {
        if self.content <= 0 {
            return 0;
        }
        let share = self.height.wrapping_mul(self.height) as f32 / self.content as f32;
        // `Mth.clamp`: the upper bound counts when the two cross.
        (share as i32).max(32).min(self.height)
    }

    pub fn set_content(&mut self, content: i32) {
        self.content = content;
        self.at = self.at.min(self.most());
    }

    pub fn scroll_to(&mut self, at: i32) {
        self.at = at.max(0).min(self.most());
    }

    /// The left button went down on the bar. Only the handle takes it.
    pub fn press(&mut self, [x, y]: [f64; 2]) -> bool {
        let top = f64::from(self.y + self.handle_top());
        let hit = x >= f64::from(self.x)
            && x <= f64::from(self.x + WIDTH)
            && y >= top
            && y < top + f64::from(self.handle());
        self.held = hit.then_some(y - top);
        hit
    }

    pub fn release(&mut self) {
        self.held = None;
    }

    pub fn drag(&mut self, y: f64) {
        let Some(held) = self.held else { return };
        let top = java_round(y - f64::from(self.y) - held);
        let room = f64::from(self.height - self.handle());
        self.scroll_to(java_round(f64::from(top) / room * f64::from(self.most())));
    }

    pub fn wheel(&mut self, by: f64) {
        self.scroll_to((f64::from(self.at) - by * 10.0) as i32);
    }

    pub fn paint(&self, brush: &mut Brush<'_>) {
        if self.most() == 0 {
            return;
        }
        let handle = Rect::new(self.x, self.y + self.handle_top(), WIDTH, self.handle());
        brush.fill(handle, 0xFF80_8080);
        let light = Rect::new(handle.x, handle.y, handle.w - 1, handle.h - 1);
        brush.fill(light, 0xFFC0_C0C0);
    }
}

/// `(int) Math.round(double)`: up from a half, 0 for what isn't a number, and the lower 32 bits of the rest.
pub fn java_round(value: f64) -> i32 {
    (value + 0.5).floor() as i64 as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bar(height: i32, content: i32) -> Bar {
        let mut bar = Bar {
            x: 100,
            y: 20,
            height,
            ..Bar::default()
        };
        bar.set_content(content);
        bar
    }

    #[test]
    fn the_handle_follows_the_page() {
        let mut bar = bar(200, 1000);
        assert_eq!((bar.most(), bar.handle(), bar.handle_top()), (804, 40, 0));
        bar.scroll_to(10_000);
        assert_eq!((bar.at, bar.handle_top()), (804, 160));
        bar.wheel(1.0);
        assert_eq!(bar.at, 794);
        bar.wheel(-0.05);
        assert_eq!(bar.at, 794);
        // A shorter page pulls it back.
        bar.set_content(300);
        assert_eq!(bar.at, 104);
        bar.set_content(50);
        assert_eq!((bar.at, bar.most()), (0, 0));
    }

    #[test]
    fn dragging_needs_the_handle() {
        let mut bar = bar(200, 1000);
        assert!(!bar.press([104.0, 70.0]));
        bar.drag(120.0);
        assert_eq!(bar.at, 0);
        assert!(bar.press([108.0, 30.0]));
        bar.drag(110.0);
        assert_eq!(bar.at, 402);
        bar.drag(-50.0);
        assert_eq!(bar.at, 0);
        bar.release();
        bar.drag(110.0);
        assert_eq!(bar.at, 0);
    }
}
