//! A drawing surface of 1280 by 720 points on which later shapes cover earlier ones. All of it becomes one list of triangles
//! with one texture, which a client can draw in a single call.
use std::f64::consts::TAU;

pub const WIDTH: f64 = 1280.0;
pub const HEIGHT: f64 = 720.0;

/// A color as 0xRRGGBBAA.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ink(pub u32);
pub const fn rgb(v: u32) -> Ink {
    Ink(v << 8 | 0xff)
}
pub const fn rgba(v: u32) -> Ink {
    Ink(v)
}
impl Ink {
    pub const fn fade(self, alpha: u8) -> Ink {
        Ink(self.0 & 0xffff_ff00 | alpha as u32)
    }
    fn parts(self, alpha: f32) -> [f32; 4] {
        let [r, g, b, a] = self.0.to_be_bytes().map(|v| f32::from(v) / 255.0);
        [r, g, b, a * alpha]
    }
    fn mix(self, to: Ink, t: f64) -> Ink {
        let (a, b) = (self.0.to_be_bytes(), to.0.to_be_bytes());
        Ink(u32::from_be_bytes(std::array::from_fn(|i| (f64::from(a[i]) + (f64::from(b[i]) - f64::from(a[i])) * t).round() as u8)))
    }
}
/// The color at one place of a gradient.
pub fn gradient(t: f64, stops: &[(f64, Ink)]) -> Ink {
    for pair in stops.windows(2) {
        let ((from, a), (to, b)) = (pair[0], pair[1]);
        if t <= to {
            return a.mix(b, ((t - from) / (to - from)).clamp(0.0, 1.0));
        }
    }
    stops[stops.len() - 1].1
}

/// Rounds halves up, so that shapes land on the same pixels as in the JavaScript version.
pub fn round(v: f64) -> f64 {
    (v + 0.5).floor()
}

const PICTURES: [(usize, &[u8]); 34] = [
    (6, include_bytes!("../../../art/6.png")),
    (7, include_bytes!("../../../art/7.png")),
    (8, include_bytes!("../../../art/8.png")),
    (9, include_bytes!("../../../art/9.png")),
    (13, include_bytes!("../../../art/13.png")),
    (14, include_bytes!("../../../art/14.png")),
    (15, include_bytes!("../../../art/15.png")),
    (16, include_bytes!("../../../art/16.png")),
    (17, include_bytes!("../../../art/17.png")),
    (18, include_bytes!("../../../art/18.png")),
    (19, include_bytes!("../../../art/19.png")),
    (20, include_bytes!("../../../art/20.png")),
    (21, include_bytes!("../../../art/21.png")),
    (22, include_bytes!("../../../art/22.png")),
    (23, include_bytes!("../../../art/23.png")),
    (24, include_bytes!("../../../art/24.png")),
    (25, include_bytes!("../../../art/25.png")),
    (26, include_bytes!("../../../art/26.png")),
    (27, include_bytes!("../../../art/27.png")),
    (28, include_bytes!("../../../art/28.png")),
    (29, include_bytes!("../../../art/29.png")),
    (30, include_bytes!("../../../art/30.png")),
    (31, include_bytes!("../../../art/31.png")),
    (32, include_bytes!("../../../art/32.png")),
    (33, include_bytes!("../../../art/33.png")),
    (34, include_bytes!("../../../art/34.png")),
    (35, include_bytes!("../../../art/35.png")),
    (36, include_bytes!("../../../art/36.png")),
    (37, include_bytes!("../../../art/37.png")),
    (38, include_bytes!("../../../art/38.png")),
    (39, include_bytes!("../../../art/39.png")),
    (40, include_bytes!("../../../art/40.png")),
    (41, include_bytes!("../../../art/41.png")),
    (42, include_bytes!("../../../art/42.png")),
];
/// The two large sheets, of which only these parts are used: logo, column of weapons, and missile, as x, y, w and h.
const SHEETS: [(&[u8], [[usize; 4]; 3]); 2] = [
    (include_bytes!("../../../art/10.png"), [[41, 5, 414, 65], [34, 150, 100, 640], [1270, 148, 250, 85]]),
    (include_bytes!("../../../art/11.png"), [[46, 5, 316, 65], [27, 150, 90, 640], [1232, 159, 284, 77]]),
];

/// Pictures by number: those of the art folder, then the ones made from them.
/// The names of the third and fourth faction.
pub const NAMES: usize = 29;
/// How players see their own cloaked ship: this many places after its usual picture.
pub const GRAY: usize = 14;
pub const LOGO: usize = 70;
pub const WEAPONS: usize = 72;
pub const MISSILE: usize = 74;
const BLANK: usize = 80;
const LETTERS: usize = 100;
/// The width and height of the texture.
pub const ATLAS: usize = 1024;

const GLYPHS: [(char, u64); 55] = [
    ('A', 0x0e11111f111111), ('B', 0x1e11111e11111e), ('C', 0x0f10101010100f), ('D', 0x1e11111111111e), ('E', 0x1f10101e10101f),
    ('F', 0x1f10101e101010), ('G', 0x0f10101711110f), ('H', 0x1111111f111111), ('I', 0x1f04040404041f), ('J', 0x0702020212120c),
    ('K', 0x11121418141211), ('L', 0x1010101010101f), ('M', 0x111b1515111111), ('N', 0x11191915131311), ('O', 0x0e11111111110e),
    ('P', 0x1e11111e101010), ('Q', 0x0e11111115120d), ('R', 0x1e11111e141211), ('S', 0x0f10100e01011e), ('T', 0x1f040404040404),
    ('U', 0x1111111111110e), ('V', 0x11111111110a04), ('W', 0x11111115151b11), ('X', 0x11110a040a1111), ('Y', 0x11110a04040404),
    ('Z', 0x1f01020408101f), ('0', 0x0e11131519110e), ('1', 0x040c040404040e), ('2', 0x0e11010204081f), ('3', 0x1e01010e01011e),
    ('4', 0x02060a121f0202), ('5', 0x1f10101e01011e), ('6', 0x0e10101e11110e), ('7', 0x1f010204080808), ('8', 0x0e11110e11110e),
    ('9', 0x0e11110f01010e), ('/', 0x01010204081010), ('-', 0x0000001f000000), ('+', 0x0004041f040400), ('<', 0x02040810080402),
    ('>', 0x08040201020408), ('.', 0x00000000000606), (':', 0x00040400040400), ('!', 0x04040404040004), ('?', 0x0e110102040004),
    ('=', 0x00001f001f0000), ('%', 0x11120204080911), (',', 0x00000000000604), ('\'', 0x04040800000000), ('(', 0x02040808080402),
    (')', 0x08040202020408), ('*', 0x00150e1f0e1500), ('[', 0x0e08080808080e), (']', 0x0e02020202020e), ('_', 0x0000000000001f),
];
fn glyph(c: char) -> Option<u64> {
    GLYPHS.iter().find(|g| g.0 == c).map(|g| g.1)
}
fn lit(glyph: u64, x: usize, y: usize) -> bool {
    glyph >> ((6 - y) * 8 + 4 - x) & 1 != 0
}

struct Sheet {
    w: usize,
    h: usize,
    data: Vec<u8>,
}
impl Sheet {
    fn read(bytes: &[u8]) -> Sheet {
        let mut png = png::Decoder::new(std::io::Cursor::new(bytes));
        png.set_transformations(png::Transformations::normalize_to_color8() | png::Transformations::ALPHA);
        let mut png = png.read_info().expect("the art is made of valid PNG files");
        let mut data = vec![0; png.output_buffer_size().expect("the art is small")];
        let info = png.next_frame(&mut data).expect("the art is made of valid PNG files");
        assert_eq!(info.color_type, png::ColorType::Rgba, "the art has colors");
        Sheet { w: info.width as usize, h: info.height as usize, data }
    }
    fn part(&self, [x, y, w, h]: [usize; 4]) -> Sheet {
        let rows = (y..y + h).flat_map(|row| &self.data[(row * self.w + x) * 4..][..w * 4]);
        Sheet { w, h, data: rows.copied().collect() }
    }
    fn map(mut self, f: impl Fn([u8; 4]) -> [u8; 4]) -> Sheet {
        for p in self.data.chunks_exact_mut(4) {
            let new = f([p[0], p[1], p[2], p[3]]);
            p.copy_from_slice(&new);
        }
        self
    }
}

#[derive(Clone, Copy, Default)]
struct Region {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}
/// Everything that is drawn, in one picture.
struct Atlas {
    data: Vec<u8>,
    regions: Vec<Region>,
}
impl Atlas {
    fn build() -> Atlas {
        let mut parts: Vec<(usize, Sheet)> = Vec::new();
        for (i, bytes) in PICTURES {
            parts.push((i, Sheet::read(bytes)));
        }
        for (i, (bytes, [logo, weapons, missile])) in SHEETS.into_iter().enumerate() {
            let sheet = Sheet::read(bytes);
            for (id, part) in [(LOGO, logo), (WEAPONS, weapons), (MISSILE, missile)] {
                // These have a black background with faint spots. They only appear on dark panels, where all that is darker
                // than the panel must not show.
                let lighter = |[r, g, b, _]: [u8; 4]| {
                    let over = r.saturating_sub(12).max(g.saturating_sub(25)).max(b.saturating_sub(40));
                    [r, g, b, over.saturating_sub(4).saturating_mul(6)]
                };
                parts.push((id + i, sheet.part(part).map(lighter)));
            }
        }
        parts.push((BLANK, Sheet { w: 4, h: 4, data: vec![255; 64] }));
        for (i, (_, g)) in GLYPHS.iter().enumerate() {
            let pixels = (0..35).flat_map(|k| [255, 255, 255, if lit(*g, k % 5, k / 5) { 255 } else { 0 }]);
            parts.push((LETTERS + i, Sheet { w: 5, h: 7, data: pixels.collect() }));
        }
        // Rows of falling height, with a gap so that neighbors never show.
        parts.sort_by_key(|(_, s)| std::cmp::Reverse(s.h));
        let mut atlas = Atlas { data: vec![0; ATLAS * ATLAS * 4], regions: vec![Region::default(); LETTERS + GLYPHS.len()] };
        let (mut x, mut y, mut row) = (1, 1, 0);
        for (id, s) in parts {
            if x + s.w + 1 > ATLAS {
                (x, y, row) = (1, y + row + 2, 0);
            }
            assert!(y + s.h < ATLAS, "the art does not fit in the texture");
            for line in 0..s.h {
                atlas.data[((y + line) * ATLAS + x) * 4..][..s.w * 4].copy_from_slice(&s.data[line * s.w * 4..][..s.w * 4]);
            }
            atlas.regions[id] = Region { x: x as f64, y: y as f64, w: s.w as f64, h: s.h as f64 };
            x += s.w + 2;
            row = row.max(s.h);
        }
        atlas
    }
}

#[derive(Clone, Copy)]
struct Vertex {
    x: f64,
    y: f64,
    u: f64,
    v: f64,
    c: [f32; 4],
}
impl Vertex {
    fn between(self, to: Vertex, t: f64) -> Vertex {
        let mix = |a: f64, b: f64| a + (b - a) * t;
        Vertex {
            x: mix(self.x, to.x), y: mix(self.y, to.y), u: mix(self.u, to.u), v: mix(self.v, to.v),
            c: std::array::from_fn(|i| self.c[i] + (to.c[i] - self.c[i]) * t as f32),
        }
    }
}

/// A corner of a triangle, as small as it can be, because all of them go to the graphics card for every picture.
#[derive(Clone, Copy, Debug, Default, bytemuck::Pod, bytemuck::Zeroable)]
#[repr(C)]
pub struct Point {
    /// On the canvas, with y pointing down.
    pub at: [f32; 2],
    /// On the texture, in parts of `UV` for each pixel.
    pub uv: [u16; 2],
    /// Red, green, blue and opacity.
    pub ink: [u8; 4],
}
pub const UV: u16 = 64;

/// Where and how shapes are drawn at the moment. The matrix is a, b, c, d, e and f, as on a web canvas.
#[derive(Clone, Copy)]
struct Pose {
    m: [f64; 6],
    alpha: f32,
    clip: Option<[f64; 4]>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
    Right,
}

/// The most corners that a circle has.
const CORNERS: usize = 72;

pub struct Canvas {
    pose: Pose,
    stack: Vec<Pose>,
    pub points: Vec<Point>,
    /// Three for each triangle.
    pub indices: Vec<u32>,
    atlas: Atlas,
    letters: [Option<u8>; 128],
    /// The sine and cosine of the corners of a circle, for each number of corners.
    circles: Vec<Vec<(f64, f64)>>,
    /// The size of a pixel of the screen in points. Things that move stop at these, not at the larger pixels of the art,
    /// which would make slow movement jerky. With 0 they stop at the pixels of the art, as in the JavaScript version.
    pub grain: f64,
}
impl Canvas {
    pub fn new() -> Canvas {
        let mut letters = [None; 128];
        for (i, (c, _)) in GLYPHS.iter().enumerate() {
            letters[*c as usize] = Some(i as u8);
        }
        Canvas {
            pose: Pose { m: [1.0, 0.0, 0.0, 1.0, 0.0, 0.0], alpha: 1.0, clip: None }, stack: Vec::new(), points: Vec::new(),
            indices: Vec::new(), atlas: Atlas::build(), letters,
            circles: (0..=CORNERS).map(|n| (0..n).map(|i| (TAU * i as f64 / n as f64).sin_cos()).collect()).collect(),
            grain: 0.0,
        }
    }
    pub fn clear(&mut self) {
        self.stack.clear();
        self.pose = Pose { m: [1.0, 0.0, 0.0, 1.0, 0.0, 0.0], alpha: 1.0, clip: None };
        self.points.clear();
        self.indices.clear();
    }

    pub fn save(&mut self) {
        self.stack.push(self.pose);
    }
    pub fn restore(&mut self) {
        self.pose = self.stack.pop().expect("every restore has its save");
    }
    pub fn translate(&mut self, x: f64, y: f64) {
        let [a, b, c, d, e, f] = self.pose.m;
        self.pose.m = [a, b, c, d, a * x + c * y + e, b * x + d * y + f];
    }
    pub fn scale(&mut self, k: f64) {
        self.stretch(k, k);
    }
    pub fn stretch(&mut self, x: f64, y: f64) {
        let [a, b, c, d, e, f] = self.pose.m;
        self.pose.m = [a * x, b * x, c * y, d * y, e, f];
    }
    pub fn rotate(&mut self, r: f64) {
        let ([a, b, c, d, e, f], (s, k)) = (self.pose.m, r.sin_cos());
        self.pose.m = [a * k + c * s, b * k + d * s, c * k - a * s, d * k - b * s, e, f];
    }
    /// The nearest place where a pixel of the screen starts, for something that moves along an axis of the canvas.
    pub fn settle(&self, v: f64) -> f64 {
        let pixel = self.grain / self.unit();
        if pixel > 0.0 { round(v / pixel) * pixel } else { round(v) }
    }
    /// Everything after this is this opaque, until it changes again.
    pub fn alpha(&mut self, a: f64) {
        self.pose.alpha = a.clamp(0.0, 1.0) as f32;
    }
    /// Cuts off what lies outside of an upright rectangle.
    pub fn clip(&mut self, x: f64, y: f64, w: f64, h: f64) {
        let ((l, t), (r, b)) = (self.place(x, y), self.place(x + w, y + h));
        let [l0, t0, r0, b0] = self.pose.clip.unwrap_or([0.0, 0.0, WIDTH, HEIGHT]);
        self.pose.clip = Some([l.max(l0), t.max(t0), r.min(r0), b.min(b0)]);
    }
    fn place(&self, x: f64, y: f64) -> (f64, f64) {
        let [a, b, c, d, e, f] = self.pose.m;
        (a * x + c * y + e, b * x + d * y + f)
    }
    fn unit(&self) -> f64 {
        self.pose.m[0].hypot(self.pose.m[1])
    }

    fn push(&mut self, v: Vertex) {
        let uv = [v.u, v.v].map(|k| (k * f64::from(UV) + 0.5) as u16);
        self.points.push(Point { at: [v.x as f32, v.y as f32], uv, ink: v.c.map(|k| (k * 255.0 + 0.5) as u8) });
    }
    /// If nothing between these places can be cut off.
    fn unclipped(&self, [l, t, r, b]: [f64; 4]) -> bool {
        self.pose.clip.is_none_or(|c| l >= c[0] && t >= c[1] && r <= c[2] && b <= c[3])
    }
    /// The two triangles of four corners that lie next to each other in this order.
    fn quad(&mut self, corners: [u32; 4]) {
        let [a, b, c, d] = corners;
        self.indices.extend([a, b, c, a, c, d]);
    }
    /// A convex shape in screen points.
    fn shape(&mut self, corners: &[Vertex]) {
        let first = self.points.len() as u32;
        let mut n = corners.len() as u32;
        let inside = |v: &Vertex, [l, t, r, b]: [f64; 4]| v.x >= l && v.x <= r && v.y >= t && v.y <= b;
        match self.pose.clip {
            Some(clip) if !corners.iter().all(|v| inside(v, clip)) => {
                let mut shape = corners.to_vec();
                for (k, edge) in clip.into_iter().enumerate() {
                    let depth = |v: &Vertex| match k {
                        0 => v.x - edge,
                        1 => v.y - edge,
                        2 => edge - v.x,
                        _ => edge - v.y,
                    };
                    let old = std::mem::take(&mut shape);
                    for (i, v) in old.iter().enumerate() {
                        let next = &old[(i + 1) % old.len()];
                        let (d, e) = (depth(v), depth(next));
                        if d >= 0.0 {
                            shape.push(*v);
                        }
                        if (d >= 0.0) != (e >= 0.0) {
                            shape.push(v.between(*next, d / (d - e)));
                        }
                    }
                }
                if shape.len() < 3 {
                    return;
                }
                n = shape.len() as u32;
                shape.into_iter().for_each(|v| self.push(v));
            }
            _ => corners.iter().for_each(|v| self.push(*v)),
        }
        for i in 2..n {
            self.indices.extend([first, first + i - 1, first + i]);
        }
    }
    fn blank(&self) -> (f64, f64) {
        let r = self.atlas.regions[BLANK];
        (r.x + 2.0, r.y + 2.0)
    }
    /// A part of a picture, stretched over a rectangle.
    fn stamp(&mut self, r: Region, [x, y, w, h]: [f64; 4], ink: Ink) {
        let c = ink.parts(self.pose.alpha);
        if c[3] <= 0.0 {
            return;
        }
        let corner = |fx: f64, fy: f64| {
            let (px, py) = self.place(x + w * fx, y + h * fy);
            Vertex { x: px, y: py, u: r.x + r.w * fx, v: r.y + r.h * fy, c }
        };
        let corners = [corner(0.0, 0.0), corner(1.0, 0.0), corner(1.0, 1.0), corner(0.0, 1.0)];
        self.shape(&corners);
    }
    pub fn rect(&mut self, x: f64, y: f64, w: f64, h: f64, ink: Ink) {
        let (u, v) = self.blank();
        self.stamp(Region { x: u, y: v, w: 0.0, h: 0.0 }, [round(x), round(y), round(w), round(h)], ink);
    }
    /// A rectangle that may lie between the pixels of the art.
    pub fn fine(&mut self, x: f64, y: f64, w: f64, h: f64, ink: Ink) {
        let (u, v) = self.blank();
        self.stamp(Region { x: u, y: v, w: 0.0, h: 0.0 }, [x, y, w, h], ink);
    }
    /// A small square that moves.
    pub fn speck(&mut self, x: f64, y: f64, size: f64, ink: Ink) {
        let (u, v) = self.blank();
        self.stamp(Region { x: u, y: v, w: 0.0, h: 0.0 }, [self.settle(x), self.settle(y), size, size], ink);
    }
    pub fn size(&self, picture: usize) -> (f64, f64) {
        let r = self.atlas.regions[picture];
        (r.w, r.h)
    }
    /// A picture around its center.
    pub fn sprite(&mut self, picture: usize, x: f64, y: f64, w: f64, h: f64, turn: f64) {
        self.save();
        self.translate(round(x), round(y));
        self.rotate(turn);
        // Whole sizes would make a ship grow in jumps while the view comes closer.
        let area = if self.grain > 0.0 { [-w / 2.0, -h / 2.0, w, h] } else { [-round(w / 2.0), -round(h / 2.0), round(w), round(h)] };
        self.stamp(self.atlas.regions[picture], area, rgb(0xffffff));
        self.restore();
    }
    pub fn picture(&mut self, picture: usize, part: Option<[f64; 4]>, to: [f64; 4]) {
        let r = self.atlas.regions[picture];
        let r = part.map_or(r, |[x, y, w, h]| Region { x: r.x + x, y: r.y + y, w, h });
        self.stamp(r, to, rgb(0xffffff));
    }
    /// A rectangle whose color changes from place to place.
    pub fn shade(&mut self, [x, y, w, h]: [f64; 4], cells: usize, ink: impl Fn(f64, f64) -> Ink) {
        let ((u, v), alpha, n) = (self.blank(), self.pose.alpha, cells as f64);
        let at = |i: usize, j: usize| {
            let (px, py) = (x + w * i as f64 / n, y + h * j as f64 / n);
            let (sx, sy) = self.place(px, py);
            Vertex { x: sx, y: sy, u, v, c: ink(px, py).parts(alpha) }
        };
        let grid: Vec<Vertex> = (0..=cells).flat_map(|j| (0..=cells).map(move |i| (i, j))).map(|(i, j)| at(i, j)).collect();
        let ends = [grid[0], grid[cells], grid[grid.len() - 1], grid[grid.len() - 1 - cells]];
        let side = |pick: fn(f64, f64) -> f64, of: fn(&Vertex) -> f64| ends.iter().map(of).reduce(pick).unwrap_or(0.0);
        let whole = self.unclipped([side(f64::min, |v| v.x), side(f64::min, |v| v.y), side(f64::max, |v| v.x), side(f64::max, |v| v.y)]);
        let first = self.points.len() as u32;
        if whole {
            // Neighbors share their corners.
            grid.iter().for_each(|v| self.push(*v));
        }
        for j in 0..cells {
            for i in 0..cells {
                let k = j * (cells + 1) + i;
                if whole {
                    let (k, next) = (first + k as u32, cells as u32 + 1);
                    self.quad([k, k + 1, k + next + 1, k + next]);
                    continue;
                }
                self.shape(&[grid[k], grid[k + 1], grid[k + cells + 2], grid[k + cells + 1]]);
            }
        }
    }

    /// Rings of points around a center, each with its radius and opacity.
    fn rings(&mut self, x: f64, y: f64, rings: &[(f64, f32)], ink: Ink) {
        let c = ink.parts(self.pose.alpha);
        let ((u, v), (cx, cy), unit) = (self.blank(), self.place(x, y), self.unit());
        let largest = rings.iter().map(|r| r.0).fold(0.0, f64::max) * unit;
        let n = ((largest * 1.6) as usize).clamp(10, CORNERS);
        let circle = std::mem::take(&mut self.circles[n]);
        let at = |(r, a): (f64, f32), i: usize| {
            let (s, k) = circle[i % n];
            Vertex { x: cx + k * r * unit, y: cy + s * r * unit, u, v, c: [c[0], c[1], c[2], c[3] * a] }
        };
        if self.unclipped([cx - largest, cy - largest, cx + largest, cy + largest]) {
            // Neighbors share their corners.
            let (first, n) = (self.points.len() as u32, n as u32);
            for ring in rings {
                (0..n as usize).for_each(|i| self.push(at(*ring, i)));
            }
            for (j, pair) in (0..).zip(rings.windows(2)) {
                let inner = first + j * n;
                for i in 0..n {
                    let next = (i + 1) % n;
                    if pair[0].0 <= 0.0 {
                        self.indices.extend([inner + i, inner + n + i, inner + n + next]);
                    } else {
                        self.quad([inner + i, inner + n + i, inner + n + next, inner + next]);
                    }
                }
            }
        } else {
            for pair in rings.windows(2) {
                for i in 0..n {
                    if pair[0].0 <= 0.0 {
                        self.shape(&[at(pair[0], i), at(pair[1], i), at(pair[1], i + 1)]);
                    } else {
                        self.shape(&[at(pair[0], i), at(pair[1], i), at(pair[1], i + 1), at(pair[0], i + 1)]);
                    }
                }
            }
        }
        self.circles[n] = circle;
    }
    pub fn disc(&mut self, x: f64, y: f64, r: f64, ink: Ink) {
        // The outermost half point fades out, for a smooth edge.
        let soft = 0.5 / self.unit();
        if r > 0.0 {
            self.rings(x, y, &[(0.0, 1.0), ((r - soft).max(0.01), 1.0), (r + soft, 0.0)], ink);
        }
    }
    /// A circle of short dashes.
    pub fn dashes(&mut self, x: f64, y: f64, r: f64, width: f64, ink: Ink) {
        let n = round(std::f64::consts::TAU * r / 9.0).max(4.0);
        self.save();
        self.translate(x, y);
        for _ in 0..n as u32 {
            self.rotate(std::f64::consts::TAU / n);
            self.fine(r - width / 2.0, -2.5, width, 5.0, ink);
        }
        self.restore();
    }
    /// A straight line, one unit wide.
    pub fn line(&mut self, (x, y): (f64, f64), (to_x, to_y): (f64, f64), ink: Ink) {
        self.save();
        self.translate(x, y);
        self.rotate((to_y - y).atan2(to_x - x));
        self.fine(0.0, -0.5, (to_x - x).hypot(to_y - y), 1.0, ink);
        self.restore();
    }
    pub fn circle(&mut self, x: f64, y: f64, r: f64, ink: Ink) {
        self.ring(x, y, r, 1.0, ink);
    }
    pub fn ring(&mut self, x: f64, y: f64, r: f64, width: f64, ink: Ink) {
        let (soft, half) = (0.5 / self.unit(), width / 2.0);
        if r > 0.0 {
            let inner = (r - half).max(0.02);
            let rings = [((inner - soft).max(0.01), 0.0), (inner + soft.min(half), 1.0), (r + (half - soft).max(0.0), 1.0), (r + half + soft, 0.0)];
            self.rings(x, y, &rings, ink);
        }
    }

    fn start(text: &str, x: f64, size: f64, align: Align) -> f64 {
        let w = (text.chars().count() as f64 * 6.0 - 1.0) * size;
        match align {
            Align::Left => x.floor(),
            Align::Center => (x - w / 2.0).floor(),
            Align::Right => (x - w).floor(),
        }
    }
    /// Text in the game's own letters of five by seven dots. Other characters stay empty.
    pub fn text(&mut self, text: &str, x: f64, y: f64, ink: Ink, size: f64, align: Align) {
        let (mut x, y) = (Canvas::start(text, x, size, align), round(y));
        for c in text.chars() {
            if let Some(i) = self.letters.get(c as usize).copied().flatten() {
                self.stamp(self.atlas.regions[LETTERS + i as usize], [x, y, 5.0 * size, 7.0 * size], ink);
            }
            x += 6.0 * size;
        }
    }
    /// Centered text.
    pub fn label(&mut self, text: &str, x: f64, y: f64, ink: Ink, size: f64) {
        self.text(text, x, y, ink, size, Align::Center);
    }
    /// Large text: slanted, with wider dots, and with a color for each of its seven rows.
    #[allow(clippy::too_many_arguments)]
    pub fn title(&mut self, text: &str, x: f64, y: f64, inks: [Ink; 7], size: f64, align: Align, slant: f64, wide: f64) {
        let mut x = Canvas::start(text, x, size, align);
        for g in text.chars().map(glyph) {
            for (row, ink) in inks.into_iter().enumerate() {
                let mut i = 0;
                while let (Some(g), true) = (g, i < 5) {
                    let run = (i..5).take_while(|&k| lit(g, k, row)).count();
                    if run > 0 {
                        let left = x + i as f64 * size + (6 - row) as f64 * slant;
                        self.rect(left, y + row as f64 * size, run as f64 * size + wide, size, ink);
                    }
                    i += run.max(1);
                }
            }
            x += 6.0 * size;
        }
    }
    pub fn bold(&mut self, text: &str, x: f64, y: f64, ink: Ink, size: f64) {
        self.title(text, x, y, [ink; 7], size, Align::Center, 0.0, 1.0);
    }

    /// The pixels of the texture, with four bytes each.
    pub fn texture(&self) -> &[u8] {
        &self.atlas.data
    }
}

/// How many points of the canvas one pixel of a window covers. All of the canvas shows in a window of any shape, and a zoom
/// below 1 leaves a margin.
pub fn points_per_pixel(window: (f64, f64), zoom: f64) -> f64 {
    (WIDTH / window.0).max(HEIGHT / window.1) / zoom
}
/// The place on the canvas under a place in the window.
pub fn from_window(p: (f64, f64), window: (f64, f64), zoom: f64) -> (f64, f64) {
    let k = points_per_pixel(window, zoom);
    ((p.0 - window.0 / 2.0) * k + WIDTH / 2.0, (p.1 - window.1 / 2.0) * k + HEIGHT / 2.0)
}
