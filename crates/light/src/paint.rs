//! Draws the canvas of the game with the processor, for browsers without a graphics card. There, WebGL would do the same
//! work in a general and much slower way.
use game::canvas::{points_per_pixel, Canvas, Point, ATLAS, HEIGHT, UV, WIDTH};
use wasm_bindgen::{Clamped, JsCast, JsValue};
use web_sys::{CanvasRenderingContext2d, HtmlCanvasElement, ImageData};

/// Numbers with 16 bits behind the point.
const ONE: f32 = 65536.0;

pub struct Paint {
    context: CanvasRenderingContext2d,
    pixels: Vec<u32>,
}
impl Paint {
    pub fn new(target: &HtmlCanvasElement) -> Result<Paint, JsValue> {
        let context = target.get_context("2d")?.ok_or("this browser has neither WebGL 2 nor a 2D canvas")?.unchecked_into();
        // The browser enlarges the picture. This is the fastest way and keeps the pixels of the art sharp.
        target.style().set_property("image-rendering", "pixelated")?;
        Ok(Paint { context, pixels: Vec::new() })
    }
    pub fn draw(&mut self, canvas: &Canvas, target: &HtmlCanvasElement, zoom: f64) -> Result<(), JsValue> {
        let (w, h) = (target.width(), target.height());
        paint(&mut self.pixels, (w as usize, h as usize), canvas, zoom);
        let picture = ImageData::new_with_u8_clamped_array_and_sh(Clamped(bytemuck::cast_slice(&self.pixels)), w, h)?;
        self.context.put_image_data(&picture, 0.0, 0.0)
    }
}

/// A corner in pixels, with its place in the texture and its color.
#[derive(Clone, Copy)]
struct Corner {
    x: f32,
    y: f32,
    /// Two for the texture in texels, then red, green, blue and opacity from 0 to 255.
    v: [f32; 6],
}

pub fn paint(pixels: &mut Vec<u32>, (w, h): (usize, usize), canvas: &Canvas, zoom: f64) {
    pixels.clear();
    pixels.resize(w * h, u32::from_le_bytes([1, 2, 8, 255]));
    let k = 1.0 / points_per_pixel((w as f64, h as f64), zoom);
    let (dx, dy, k) = ((w as f64 / 2.0 - WIDTH / 2.0 * k) as f32, (h as f64 / 2.0 - HEIGHT / 2.0 * k) as f32, k as f32);
    let corner = |i: u32| {
        let Point { at, uv, ink } = canvas.points[i as usize];
        let [u, v] = uv.map(|c| f32::from(c) / f32::from(UV));
        let [r, g, b, a] = ink.map(f32::from);
        Corner { x: at[0] * k + dx, y: at[1] * k + dy, v: [u, v, r, g, b, a] }
    };
    let art = bytemuck::cast_slice(canvas.texture());
    let mut rest = canvas.indices.as_slice();
    while let [a, b, c, more @ ..] = rest {
        let (p, q, r) = (corner(*a), corner(*b), corner(*c));
        // Most shapes are upright rectangles, made of two triangles.
        if let [a2, c2, d, after @ ..] = more {
            if a == a2 && c == c2 {
                let s = corner(*d);
                if p.y == q.y && q.x == r.x && r.y == s.y && s.x == p.x && p.v[2..] == q.v[2..] && p.v[2..] == r.v[2..] {
                    rectangle(pixels, (w, h), art, p, r);
                    rest = after;
                    continue;
                }
            }
        }
        triangle(pixels, (w, h), art, [p, q, r]);
        rest = more;
    }
}

/// The pixels whose middle lies between two places.
fn span(from: f32, to: f32, size: usize) -> std::ops::Range<usize> {
    let end = |v: f32| (v - 0.5).ceil().clamp(0.0, size as f32) as usize;
    end(from)..end(to).max(end(from))
}
/// A color as four numbers of 16 bits each in one, so that one operation works on all of them. Opacity is the highest.
fn spread(color: u32) -> u64 {
    let v = u64::from(color);
    let v = (v | v << 16) & 0x0000_ffff_0000_ffff;
    (v | v << 8) & EACH
}
const EACH: u64 = 0x00ff_00ff_00ff_00ff;
/// Divides all four by 255, rounded.
fn part(v: u64) -> u64 {
    let v = v + 0x0080_0080_0080_0080;
    ((v + (v >> 8 & EACH)) >> 8) & EACH
}
fn pack(v: u64) -> u32 {
    let v = (v | v >> 8) & 0x0000_ffff_0000_ffff;
    (v | v >> 16) as u32
}
/// Lays a color over a pixel. The picture itself is always opaque.
fn cover(under: &mut u32, color: u64) {
    let a = color >> 48;
    if a == 255 {
        *under = pack(color);
    } else if a > 0 {
        let solid = color & 0x0000_ffff_ffff_ffff | 255 << 48;
        *under = pack(part(solid * a + spread(*under) * (255 - a)));
    }
}
fn texel(art: &[u32], u: i32, v: i32) -> u32 {
    let last = ATLAS as i32 - 1;
    art[(v >> 16).clamp(0, last) as usize * ATLAS + (u >> 16).clamp(0, last) as usize]
}
/// Colors a texel. Most pictures keep their own colors.
fn tint(texel: u32, ink: [u64; 4]) -> u64 {
    if ink == [255; 4] || texel >> 24 == 0 {
        return spread(texel);
    }
    let t = u64::from(texel);
    let one = |i: usize| part((t >> (8 * i) & 255) * ink[i]) << (16 * i);
    one(0) | one(1) | one(2) | one(3)
}

fn rectangle(pixels: &mut [u32], (w, h): (usize, usize), art: &[u32], p: Corner, r: Corner) {
    let (left, right, top, bottom) = (p.x.min(r.x), p.x.max(r.x), p.y.min(r.y), p.y.max(r.y));
    let (across, down) = (span(left, right, w), span(top, bottom, h));
    let ink = [p.v[2], p.v[3], p.v[4], p.v[5]].map(|c| c as u64);
    if across.is_empty() || down.is_empty() {
        return;
    }
    if p.v[..2] == r.v[..2] {
        let color = ink[0] | ink[1] << 16 | ink[2] << 32 | ink[3] << 48;
        for y in down {
            let row = &mut pixels[y * w..][across.clone()];
            if ink[3] == 255 {
                row.fill(pack(color));
            } else {
                row.iter_mut().for_each(|under| cover(under, color));
            }
        }
        return;
    }
    let (du, dv) = ((r.v[0] - p.v[0]) / (r.x - p.x), (r.v[1] - p.v[1]) / (r.y - p.y));
    let first = ((p.v[0] + (across.start as f32 + 0.5 - p.x) * du) * ONE) as i32;
    for y in down {
        let (mut u, v) = (first, ((p.v[1] + (y as f32 + 0.5 - p.y) * dv) * ONE) as i32);
        for under in &mut pixels[y * w..][across.clone()] {
            cover(under, tint(texel(art, u, v), ink));
            u += (du * ONE) as i32;
        }
    }
}

fn triangle(pixels: &mut [u32], (w, h): (usize, usize), art: &[u32], corners: [Corner; 3]) {
    let [p, q, r] = corners;
    let area = (q.x - p.x) * (r.y - p.y) - (r.x - p.x) * (q.y - p.y);
    if area.abs() < 1e-6 {
        return;
    }
    // How much everything changes for each pixel to the right and down.
    let right: [f32; 6] = std::array::from_fn(|i| ((q.v[i] - p.v[i]) * (r.y - p.y) - (r.v[i] - p.v[i]) * (q.y - p.y)) / area);
    let down: [f32; 6] = std::array::from_fn(|i| ((r.v[i] - p.v[i]) * (q.x - p.x) - (q.v[i] - p.v[i]) * (r.x - p.x)) / area);
    // Textured shapes have the same color everywhere.
    let step = [right[0], right[1]].map(|v| (v * ONE) as i32);
    let slope = (2..6).map(|i| ((right[i] * 256.0) as i64) << (16 * (i - 2))).sum::<i64>();
    let plain = [p, q, r].iter().all(|c| c.v[..2] == p.v[..2]);
    let (top, bottom) = (p.y.min(q.y).min(r.y), p.y.max(q.y).max(r.y));
    for y in span(top, bottom, h) {
        let middle = y as f32 + 0.5;
        let (mut from, mut to) = (f32::INFINITY, f32::NEG_INFINITY);
        for (a, b) in [(p, q), (q, r), (r, p)] {
            // Each edge starts at its upper end, so that two triangles find the same place on the edge between them.
            let (a, b) = if a.y <= b.y { (a, b) } else { (b, a) };
            if a.y <= middle && middle < b.y {
                let x = a.x + (middle - a.y) * (b.x - a.x) / (b.y - a.y);
                (from, to) = (from.min(x), to.max(x));
            }
        }
        if from >= to {
            continue;
        }
        let across = span(from, to, w);
        let (dx, dy) = (across.start as f32 + 0.5 - p.x, middle - p.y);
        let now: [f32; 6] = std::array::from_fn(|i| p.v[i] + dx * right[i] + dy * down[i]);
        let row = &mut pixels[y * w..][across];
        if plain {
            // Eight bits behind the point are enough for the length of a line. Half of one is added to round at the end.
            let mut color = (2..6).map(|i| ((now[i].clamp(0.0, 255.0) * 256.0) as u64 + 128) << (16 * (i - 2))).sum::<u64>();
            for under in row {
                cover(under, color >> 8 & EACH);
                color = color.wrapping_add_signed(slope);
            }
            continue;
        }
        let ink = [now[2], now[3], now[4], now[5]].map(|c| (c + 0.5).clamp(0.0, 255.0) as u64);
        let (mut u, mut v) = ((now[0] * ONE) as i32, (now[1] * ONE) as i32);
        for under in row {
            cover(under, tint(texel(art, u, v), ink));
            u = u.wrapping_add(step[0]);
            v = v.wrapping_add(step[1]);
        }
    }
}
