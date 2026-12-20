//! Points, integer rectangles and the coverage buffer.

use std::ops::{Add, Mul, Neg, Sub};

/// A point or an offset, in canvas pixels. Pixel `(i, j)` has its center at
/// `(i + 0.5, j + 0.5)`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vec2 {
    pub x: f32,
    pub y: f32,
}

impl Vec2 {
    pub const ZERO: Vec2 = Vec2 { x: 0.0, y: 0.0 };

    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
    pub fn dot(self, o: Self) -> f32 {
        self.x * o.x + self.y * o.y
    }
    pub fn cross(self, o: Self) -> f32 {
        self.x * o.y - self.y * o.x
    }
    pub fn len2(self) -> f32 {
        self.dot(self)
    }
    pub fn len(self) -> f32 {
        self.len2().sqrt()
    }
}

impl Add for Vec2 {
    type Output = Vec2;
    fn add(self, o: Vec2) -> Vec2 {
        Vec2::new(self.x + o.x, self.y + o.y)
    }
}
impl Sub for Vec2 {
    type Output = Vec2;
    fn sub(self, o: Vec2) -> Vec2 {
        Vec2::new(self.x - o.x, self.y - o.y)
    }
}
impl Mul<f32> for Vec2 {
    type Output = Vec2;
    fn mul(self, k: f32) -> Vec2 {
        Vec2::new(self.x * k, self.y * k)
    }
}
impl Neg for Vec2 {
    type Output = Vec2;
    fn neg(self) -> Vec2 {
        Vec2::new(-self.x, -self.y)
    }
}

/// A half-open rectangle of whole pixels: `x0 <= x < x1`, `y0 <= y < y1`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct IRect {
    pub x0: i32,
    pub y0: i32,
    pub x1: i32,
    pub y1: i32,
}

impl IRect {
    pub const EMPTY: IRect = IRect { x0: 0, y0: 0, x1: 0, y1: 0 };

    pub const fn new(x0: i32, y0: i32, x1: i32, y1: i32) -> Self {
        Self { x0, y0, x1, y1 }
    }
    pub fn is_empty(self) -> bool {
        self.x1 <= self.x0 || self.y1 <= self.y0
    }
    pub fn width(self) -> i32 {
        (self.x1 - self.x0).max(0)
    }
    pub fn height(self) -> i32 {
        (self.y1 - self.y0).max(0)
    }
    pub fn union(self, o: IRect) -> IRect {
        if self.is_empty() {
            o
        } else if o.is_empty() {
            self
        } else {
            IRect::new(self.x0.min(o.x0), self.y0.min(o.y0), self.x1.max(o.x1), self.y1.max(o.y1))
        }
    }
    pub fn intersect(self, o: IRect) -> IRect {
        let r = IRect::new(self.x0.max(o.x0), self.y0.max(o.y0), self.x1.min(o.x1), self.y1.min(o.y1));
        if r.is_empty() {
            IRect::EMPTY
        } else {
            r
        }
    }
    pub fn contains(self, x: i32, y: i32) -> bool {
        x >= self.x0 && x < self.x1 && y >= self.y0 && y < self.y1
    }
    /// The smallest whole-pixel rectangle that holds the float box grown by `grow`.
    pub fn from_bounds(min: Vec2, max: Vec2, grow: f32) -> IRect {
        IRect::new(
            (min.x - grow).floor() as i32,
            (min.y - grow).floor() as i32,
            (max.x + grow).ceil() as i32,
            (max.y + grow).ceil() as i32,
        )
    }
}

/// A rectangle of coverage values in `0.0..=1.0`, one per pixel. Painting
/// only ever raises a value (a union), so overlapping pieces never double up.
#[derive(Clone, Debug, PartialEq)]
pub struct Coverage {
    rect: IRect,
    data: Vec<f32>,
}

impl Coverage {
    pub fn new(rect: IRect) -> Self {
        let n = (rect.width() as usize) * (rect.height() as usize);
        Self { rect: if n == 0 { IRect::EMPTY } else { rect }, data: vec![0.0; n] }
    }
    pub fn rect(&self) -> IRect {
        self.rect
    }
    pub fn data(&self) -> &[f32] {
        &self.data
    }
    fn index(&self, x: i32, y: i32) -> Option<usize> {
        if self.rect.contains(x, y) {
            Some(((y - self.rect.y0) as usize) * (self.rect.width() as usize) + (x - self.rect.x0) as usize)
        } else {
            None
        }
    }
    /// The value at a pixel; zero outside the buffer.
    pub fn get(&self, x: i32, y: i32) -> f32 {
        self.index(x, y).map_or(0.0, |i| self.data[i])
    }
    pub fn raise(&mut self, x: i32, y: i32, v: f32) {
        if let Some(i) = self.index(x, y) {
            if v > self.data[i] {
                self.data[i] = v;
            }
        }
    }
    /// Sets every pixel inside `r` back to zero (the first step of redrawing a dirty rectangle).
    pub fn clear(&mut self, r: IRect) {
        let r = r.intersect(self.rect);
        for y in r.y0..r.y1 {
            for x in r.x0..r.x1 {
                if let Some(i) = self.index(x, y) {
                    self.data[i] = 0.0;
                }
            }
        }
    }
}
