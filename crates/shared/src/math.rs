//! Angles, distances and the wraparound arena.
use std::f64::consts;

pub const PI: f64 = consts::PI;
pub const TAU: f64 = 2.0 * PI;
/// Size of the arena, which wraps around at its edges.
pub const W: f64 = 3000.0 * SCALE;
pub const H: f64 = 1930.0 * SCALE;
/// The square root of 1.33 * 0.85, because the area changed by these shares.
const SCALE: f64 = 1.0632497354808041;
/// Seconds per simulation step.
pub const DT: f64 = 1.0 / 120.0;

pub fn sin(a: f64) -> f64 {
    libm::sin(a)
}
pub fn cos(a: f64) -> f64 {
    libm::cos(a)
}
pub fn atan2(y: f64, x: f64) -> f64 {
    libm::atan2(y, x)
}
pub fn asin(x: f64) -> f64 {
    libm::asin(x)
}
pub fn exp(x: f64) -> f64 {
    libm::exp(x)
}
pub fn wrap(a: f64, n: f64) -> f64 {
    a - n * (a / n).floor()
}
/// The shortest way around, between -n/2 and n/2.
pub fn diff(a: f64, n: f64) -> f64 {
    wrap(a + n / 2.0, n) - n / 2.0
}
pub fn clamp(x: f64, min: f64, max: f64) -> f64 {
    min.max(max.min(x))
}
pub fn dist(x: f64, y: f64) -> f64 {
    (x * x + y * y).sqrt()
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}
pub const fn at(x: f64, y: f64) -> Point {
    Point { x, y }
}

/// Where one thing is as seen from another: offset, distance and direction.
#[derive(Clone, Copy, Debug)]
pub struct Frame {
    pub x: f64,
    pub y: f64,
    pub d: f64,
    pub a: f64,
}
pub fn frame(a: Point, b: Point) -> Frame {
    let (x, y) = offset(a, b);
    Frame { x, y, d: dist(x, y), a: atan2(y, x) }
}
fn offset(a: Point, b: Point) -> (f64, f64) {
    (diff(b.x - a.x, W), diff(b.y - a.y, H))
}
/// The distance alone, which is much cheaper than a whole frame.
pub fn gap(a: Point, b: Point) -> f64 {
    let (x, y) = offset(a, b);
    dist(x, y)
}
