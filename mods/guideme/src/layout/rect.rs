//! `LytRect` and `LytSize`.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Size {
    pub w: i32,
    pub h: i32,
}

/// What is around something: left, top, right, bottom.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Sides {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Sides {
    pub const fn all(size: i32) -> Sides {
        Sides {
            left: size,
            top: size,
            right: size,
            bottom: size,
        }
    }

    pub fn wide(self) -> i32 {
        self.left + self.right
    }

    pub fn high(self) -> i32 {
        self.top + self.bottom
    }

    pub fn plus(self, other: Sides) -> Sides {
        Sides {
            left: self.left + other.left,
            top: self.top + other.top,
            right: self.right + other.right,
            bottom: self.bottom + other.bottom,
        }
    }
}

impl Rect {
    pub const fn new(x: i32, y: i32, w: i32, h: i32) -> Rect {
        Rect { x, y, w, h }
    }

    pub fn right(self) -> i32 {
        self.x + self.w
    }

    pub fn bottom(self) -> i32 {
        self.y + self.h
    }

    pub fn size(self) -> Size {
        Size {
            w: self.w,
            h: self.h,
        }
    }

    pub fn is_empty(self) -> bool {
        self.w == 0 || self.h == 0
    }

    pub fn shrink(self, by: Sides) -> Rect {
        Rect::new(
            self.x + by.left,
            self.y + by.top,
            (self.w - by.wide()).max(0),
            (self.h - by.high()).max(0),
        )
    }

    pub fn expand(self, by: Sides) -> Rect {
        Rect::new(
            self.x - by.left,
            self.y - by.top,
            (self.w + by.wide()).max(0),
            (self.h + by.high()).max(0),
        )
    }

    pub fn moved(self, x: i32, y: i32) -> Rect {
        Rect {
            x: self.x + x,
            y: self.y + y,
            ..self
        }
    }

    pub fn centered_vertically_in(self, other: Rect) -> Rect {
        Rect {
            y: other.y + other.h / 2 - self.h / 2,
            ..self
        }
    }

    pub fn union(self, other: Rect) -> Rect {
        if self.is_empty() {
            return other;
        }
        if other.is_empty() {
            return self;
        }
        let (x, y) = (self.x.min(other.x), self.y.min(other.y));
        Rect::new(
            x,
            y,
            self.right().max(other.right()) - x,
            self.bottom().max(other.bottom()) - y,
        )
    }

    pub fn contains(self, x: i32, y: i32) -> bool {
        x >= self.x && x < self.right() && y >= self.y && y < self.bottom()
    }

    pub fn contains_point(self, [x, y]: [f32; 2]) -> bool {
        x >= self.x as f32
            && x < self.right() as f32
            && y >= self.y as f32
            && y < self.bottom() as f32
    }

    pub fn intersects(self, other: Rect) -> bool {
        self.right() > other.x
            && self.x < other.right()
            && self.bottom() > other.y
            && self.y < other.bottom()
    }

    pub fn f32(self) -> [f32; 4] {
        [self.x as f32, self.y as f32, self.w as f32, self.h as f32]
    }
}

/// Java's `Math.round(float)`: half always goes up.
pub fn round(value: f32) -> i32 {
    (f64::from(value) + 0.5).floor() as i32
}
