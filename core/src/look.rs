//! What the boards and pieces are made of. Everything here is painted in
//! half cells (`▀` with two colours), which are close to square: a `Pix`
//! is a sheet of such pixels over the screen, x in columns and y in half
//! rows, the cell (c, r) covering x from c to c + 1 and y from 2r to
//! 2r + 2. Shapes have soft edges (each pixel is sampled several times),
//! and light falls from the top left.
//!
//! A game paints its board and pieces on a `Pix`, puts it on the screen
//! with `blit`, and then writes its letters and marks over it with `ink`,
//! which keeps what is behind.

use crate::draw::BG;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier};

/// A colour in the making, 0 to 255 in each part.
type C = [f32; 3];

fn c(colour: Color) -> C {
    match colour {
        Color::Rgb(r, g, b) => [r as f32, g as f32, b as f32],
        _ => c(BG),
    }
}

fn mix(a: C, b: C, t: f32) -> C {
    let t = t.clamp(0.0, 1.0);
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

/// Lighter for `k` above 0 (toward white at 1), darker below (toward black
/// at -1).
fn lit(a: C, k: f32) -> C {
    if k >= 0.0 {
        mix(a, [255.0, 250.0, 238.0], k)
    } else {
        mix(a, [0.0, 0.0, 0.0], -k)
    }
}

fn rgb(a: C) -> Color {
    let v = |x: f32| x.round().clamp(0.0, 255.0) as u8;
    Color::Rgb(v(a[0]), v(a[1]), v(a[2]))
}

/// `colour` made lighter (`k` from 0 to 1) or darker (0 to -1).
pub fn shade(colour: Color, k: f32) -> Color {
    rgb(lit(c(colour), k))
}

/// What a surface is made of: its texture, over any colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Material {
    /// Long grain along the rows.
    Wood,
    /// Mottled, with a few darker grains.
    Stone,
    /// Dark lava, pitted.
    Lava,
    /// Smooth, with a sheen from the top left.
    Glaze,
    /// Woven, a little uneven.
    Cloth,
    /// Fine and grainy, with low ripples.
    Sand,
}

impl Material {
    pub const ALL: [Material; 6] = [
        Material::Wood,
        Material::Stone,
        Material::Lava,
        Material::Glaze,
        Material::Cloth,
        Material::Sand,
    ];

    /// How much lighter or darker the surface is at a pixel.
    fn grain(self, x: i32, y: i32) -> f32 {
        let (fx, fy) = (x as f32, y as f32);
        match self {
            Material::Wood => {
                // The grain bends a little as it runs.
                let bend = fy + 2.2 * noise(fx * 0.035, fy * 0.06, 1);
                0.15 * (noise(fx * 0.05, bend * 0.55, 2) - 0.5)
                    + 0.05 * (noise(fx * 0.22, bend * 1.1, 3) - 0.5)
            }
            Material::Stone => {
                let speck = if hash(x, y, 4) > 0.965 { -0.09 } else { 0.0 };
                0.13 * (noise(fx * 0.13, fy * 0.13, 5) - 0.5)
                    + 0.045 * (hash(x, y, 6) - 0.5)
                    + speck
            }
            Material::Lava => {
                let pit = if hash(x, y, 7) > 0.93 { -0.2 } else { 0.0 };
                0.09 * (noise(fx * 0.2, fy * 0.2, 8) - 0.4) + 0.05 * (hash(x, y, 9) - 0.5) + pit
            }
            Material::Glaze => 0.05 * (noise(fx * 0.09, fy * 0.09, 10) - 0.5),
            Material::Cloth => {
                let thread = if (x + y) % 2 == 0 { 0.012 } else { -0.012 };
                0.08 * (noise(fx * 0.08, fy * 0.16, 11) - 0.5)
                    + 0.03 * (hash(x, y / 2, 12) - 0.5)
                    + thread
            }
            Material::Sand => {
                let ripple = 0.03 * (fy * 0.55 + 2.0 * noise(fx * 0.06, fy * 0.05, 13)).sin();
                0.07 * (hash(x, y, 14) - 0.5)
                    + 0.06 * (noise(fx * 0.1, fy * 0.1, 15) - 0.5)
                    + ripple
            }
        }
    }
}

/// A number from 0 to 1 that depends only on the pixel, so a texture is
/// the same in every frame.
fn hash(x: i32, y: i32, seed: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x9e37_79b1)
        ^ (y as u32).wrapping_mul(0x85eb_ca77)
        ^ seed.wrapping_mul(0xc2b2_ae3d);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2c1b_3c6d);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297a_2d39);
    h ^= h >> 15;
    (h & 0xffff) as f32 / 65535.0
}

/// Smooth noise from 0 to 1, one hill about a unit wide.
fn noise(x: f32, y: f32, seed: u32) -> f32 {
    let (ix, iy) = (x.floor(), y.floor());
    let s = |t: f32| t * t * (3.0 - 2.0 * t);
    let (u, v) = (s(x - ix), s(y - iy));
    let (ix, iy) = (ix as i32, iy as i32);
    let row = |y| hash(ix, y, seed) * (1.0 - u) + hash(ix + 1, y, seed) * u;
    row(iy) * (1.0 - v) + row(iy + 1) * v
}

/// The shape of a piece.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    /// A smooth round stone.
    Stone,
    /// A turned disc with a rim.
    Disc,
    /// A glass or clay ball, with a bright spot.
    Ball,
    /// A cone seen from the side.
    Cone,
    /// A spool seen from the side: wide head and foot, a narrow waist.
    Spool,
    /// A fox's face: two ears and a pointed chin.
    Fox,
    /// A block with rounded corners, twice as wide as tall.
    Block,
}

/// The fox's face, square by square.
const FOX: [&[u8; 7]; 6] = [
    b"o.....o", b"oo...oo", b"ooooooo", b"wokokow", b".wwoww.", b"..wkw..",
];

/// A sheet of half-cell pixels over part of the screen.
pub struct Pix {
    area: Rect,
    px: Vec<Option<C>>,
    /// The cells whose halves are drawn as one (see `flat`).
    flat: Vec<bool>,
}

/// Samples along each side of a pixel.
const FINE: i32 = 4;

impl Pix {
    /// A clear sheet over `area` (cells).
    pub fn new(area: Rect) -> Pix {
        let cells = area.width as usize * area.height as usize;
        Pix {
            area,
            px: vec![None; cells * 2],
            flat: vec![false; cells],
        }
    }

    fn index(&self, x: i32, y: i32) -> Option<usize> {
        let (l, t) = (self.area.x as i32, self.area.y as i32 * 2);
        let (w, h) = (self.area.width as i32, self.area.height as i32 * 2);
        ((l..l + w).contains(&x) && (t..t + h).contains(&y))
            .then(|| ((y - t) * w + (x - l)) as usize)
    }

    fn blend(&mut self, x: i32, y: i32, colour: C, alpha: f32) {
        if let Some(i) = self.index(x, y) {
            self.px[i] = Some(mix(self.px[i].unwrap_or(c(BG)), colour, alpha));
        }
    }

    /// Paints every pixel of the box from (`x0`, `y0`) to (`x1`, `y1`) with
    /// the colour and cover `f` gives at the points in it.
    fn paint(
        &mut self,
        (x0, y0): (f32, f32),
        (x1, y1): (f32, f32),
        alpha: f32,
        f: impl Fn(f32, f32) -> Option<C>,
    ) {
        if alpha <= 0.0 {
            return;
        }
        for y in y0.floor() as i32..y1.ceil() as i32 {
            for x in x0.floor() as i32..x1.ceil() as i32 {
                let (mut sum, mut n) = ([0.0; 3], 0.0);
                for sy in 0..FINE {
                    for sx in 0..FINE {
                        let at = |s: i32| (s as f32 + 0.5) / FINE as f32;
                        if let Some(v) = f(x as f32 + at(sx), y as f32 + at(sy)) {
                            (0..3).for_each(|i| sum[i] += v[i]);
                            n += 1.0;
                        }
                    }
                }
                if n > 0.0 {
                    self.blend(x, y, sum.map(|s| s / n), alpha * n / (FINE * FINE) as f32);
                }
            }
        }
    }

    /// A slab of `material` over the cells of `r`, its outer cells lit
    /// along the top and left and in shade along the bottom and right, and
    /// flat so that they can carry ornament and letters.
    pub fn board(&mut self, r: Rect, material: Material, colour: Color) {
        self.surface(r, material, colour);
        if r.width < 3 || r.height < 3 {
            return;
        }
        let (l, t, e, b) = (
            r.left() as i32,
            r.top() as i32,
            r.right() as i32 - 1,
            r.bottom() as i32 - 1,
        );
        for y in t..=b {
            for x in l..=e {
                let k = if y == t || x == l {
                    0.1
                } else if y == b || x == e {
                    -0.2
                } else {
                    continue;
                };
                for half in 0..2 {
                    if let Some(v) = self.index(x, 2 * y + half).and_then(|i| self.px[i]) {
                        self.blend(x, 2 * y + half, lit(v, k), 1.0);
                    }
                }
                self.flat(Rect::new(x as u16, y as u16, 1, 1));
            }
        }
    }

    /// `material` over the cells of `r`, with no edge.
    pub fn surface(&mut self, r: Rect, material: Material, colour: Color) {
        let base = c(colour);
        for y in r.top() as i32 * 2..r.bottom() as i32 * 2 {
            for x in r.left() as i32..r.right() as i32 {
                let mut k = material.grain(x, y);
                if material == Material::Glaze {
                    // The sheen, brighter toward the top left.
                    let u = (x - r.left() as i32) as f32 / r.width as f32
                        + (y - r.top() as i32 * 2) as f32 / (r.height as f32 * 2.0);
                    k += 0.07 * (1.0 - u);
                }
                self.blend(x, y, lit(base, k), 1.0);
            }
        }
    }

    /// A tile set into the board over the cells of `r`: `material`, its top
    /// edge lit and its bottom edge in shade.
    pub fn tile(&mut self, r: Rect, material: Material, colour: Color) {
        self.surface(r, material, colour);
        let (t, b) = (r.top() as i32 * 2, r.bottom() as i32 * 2 - 1);
        for x in r.left() as i32..r.right() as i32 {
            self.tint(x, t, 0.22);
            self.tint(x, b, -0.24);
        }
        for y in t + 1..b {
            self.tint(r.left() as i32, y, 0.08);
            self.tint(r.right() as i32 - 1, y, -0.1);
        }
    }

    fn tint(&mut self, x: i32, y: i32, k: f32) {
        if let Some(v) = self.index(x, y).and_then(|i| self.px[i]) {
            self.blend(x, y, lit(v, k), 1.0);
        }
    }

    /// Washes `colour` over the cells of `r`, `alpha` of it.
    pub fn wash(&mut self, r: Rect, colour: Color, alpha: f32) {
        for y in r.top() as i32 * 2..r.bottom() as i32 * 2 {
            for x in r.left() as i32..r.right() as i32 {
                self.blend(x, y, c(colour), alpha);
            }
        }
    }

    /// Draws both halves of each cell of `r` in one colour, so the cell
    /// stays blank and can carry braille ornament.
    pub fn flat(&mut self, r: Rect) {
        for y in r.top()..r.bottom() {
            for x in r.left()..r.right() {
                if self.area.contains((x, y).into()) {
                    let i = (y - self.area.y) as usize * self.area.width as usize
                        + (x - self.area.x) as usize;
                    self.flat[i] = true;
                }
            }
        }
    }

    /// A line cut into the board: `width` pixels of `colour`, with light on
    /// its lower lip. It runs along the upper half of its cells and the
    /// light along the lower, so a thin one is sharp.
    pub fn groove(&mut self, a: (f32, f32), b: (f32, f32), width: f32, colour: Color) {
        let (a, b) = ((a.0, a.1 - 0.5), (b.0, b.1 - 0.5));
        self.stroke(
            (a.0 + 0.5, a.1 + 1.0),
            (b.0 + 0.5, b.1 + 1.0),
            width,
            shade(colour, 0.85),
            0.28,
        );
        self.stroke(a, b, width, colour, 0.9);
    }

    /// A line with round ends.
    pub fn stroke(&mut self, a: (f32, f32), b: (f32, f32), width: f32, colour: Color, alpha: f32) {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let long = (dx * dx + dy * dy).max(1e-6);
        let v = c(colour);
        let w = width / 2.0;
        let lo = (a.0.min(b.0) - w, a.1.min(b.1) - w);
        let hi = (a.0.max(b.0) + w, a.1.max(b.1) + w);
        self.paint(lo, hi, alpha, |x, y| {
            let t = (((x - a.0) * dx + (y - a.1) * dy) / long).clamp(0.0, 1.0);
            let (ex, ey) = (x - a.0 - t * dx, y - a.1 - t * dy);
            (ex * ex + ey * ey <= w * w).then_some(v)
        });
    }

    /// A fine line painted on the board, sharp where it runs level.
    pub fn rule(&mut self, a: (f32, f32), b: (f32, f32), colour: Color, alpha: f32) {
        self.stroke((a.0, a.1 - 0.5), (b.0, b.1 - 0.5), 1.0, colour, alpha);
    }

    /// A ring `width` pixels thick round (`x`, `y`), its middle line `r`
    /// from there: a mark round a piece or a point.
    pub fn ring(&mut self, (x, y): (f32, f32), r: f32, width: f32, colour: Color, alpha: f32) {
        self.oval((x, y), (r, r), width, colour, alpha);
    }

    /// As `ring`, an oval `rx` by `ry`.
    pub fn oval(
        &mut self,
        (x, y): (f32, f32),
        (rx, ry): (f32, f32),
        width: f32,
        colour: Color,
        alpha: f32,
    ) {
        let v = c(colour);
        let (ox, oy) = (rx + width, ry + width);
        self.paint((x - ox, y - oy), (x + ox, y + oy), alpha, |px, py| {
            let (u, w) = (px - x, py - y);
            let d = (u * u + w * w).sqrt();
            // How far out the oval is in this direction.
            let k = ((u / rx).powi(2) + (w / ry).powi(2)).sqrt().max(1e-4);
            ((d - d / k).abs() <= width / 2.0).then_some(v)
        });
    }

    /// A frame round the cells of `r`, a pixel thick, just inside them: a
    /// square that may be chosen or where a piece went.
    pub fn frame(&mut self, r: Rect, colour: Color, alpha: f32) {
        if r.width < 2 || r.height == 0 {
            return;
        }
        let (l, t, e, b) = (
            r.left() as i32,
            r.top() as i32 * 2,
            r.right() as i32 - 1,
            r.bottom() as i32 * 2 - 1,
        );
        for x in l..=e {
            self.blend(x, t, c(colour), alpha);
            self.blend(x, b, c(colour), alpha);
        }
        for y in t + 1..b {
            self.blend(l, y, c(colour), alpha);
            self.blend(e, y, c(colour), alpha);
        }
    }

    /// A round hollow of radius `r` cut into the board: dark, its upper
    /// edge in shade and its lower edge catching the light.
    pub fn hollow(&mut self, (x, y): (f32, f32), r: f32, colour: Color) {
        self.bowl((x, y), (r, r), colour);
    }

    /// A wedge, `half` pixels either side of `base` and narrowing to `tip`
    /// above or below it, one flank lit and one in shade.
    pub fn wedge(&mut self, (x, base): (f32, f32), half: f32, tip: f32, colour: Color) {
        let v = c(colour);
        self.paint(
            (x - half, base.min(tip)),
            (x + half, base.max(tip)),
            1.0,
            |px, py| {
                let wide = half * (1.0 - (py - base) / (tip - base));
                let off = px - x;
                (off.abs() <= wide).then(|| {
                    lit(
                        v,
                        if off < -0.4 {
                            0.12
                        } else if off > 0.4 {
                            -0.14
                        } else {
                            0.0
                        },
                    )
                })
            },
        );
    }

    /// The rim of a `bowl`, `width` pixels thick: a pit chosen or lit.
    pub fn lip(
        &mut self,
        (x, y): (f32, f32),
        (rx, ry): (f32, f32),
        width: f32,
        colour: Color,
        alpha: f32,
    ) {
        let v = c(colour);
        let inside = |px: f32, py: f32, k: f32| {
            ((px - x) / (rx + k)).abs().powf(3.2) + ((py - y) / (ry + k)).abs().powf(3.2) <= 1.0
        };
        self.paint(
            (x - rx - width, y - ry - width),
            (x + rx + width, y + ry + width),
            alpha,
            |px, py| (inside(px, py, width) && !inside(px, py, 0.0)).then_some(v),
        );
    }

    /// The cursor: the four corners of a box about a piece of `r` pixels,
    /// white over a dark edge, which shows on every material. Drawn after
    /// the pieces.
    pub fn aim(&mut self, (x, y): (f32, f32), r: f32) {
        // Whole pixels, so that the corners are sharp.
        let (l, t) = (snap(x - r - 1.0), snap(y - r - 1.0));
        let (e, b) = (snap(x + r + 0.99), snap(y + r + 0.99));
        let arm = (r * 0.5).round().max(1.0);
        for (colour, off, alpha) in [
            (Color::Rgb(0, 0, 0), 1.0, 0.55),
            (Color::Rgb(255, 255, 255), 0.0, 1.0),
        ] {
            for (cx, dx) in [(l, arm), (e, -arm)] {
                for (cy, dy) in [(t, arm), (b, -arm)] {
                    let at = (cx + off, cy + off);
                    self.stroke(at, (at.0 + dx, at.1), 1.0, colour, alpha);
                    self.stroke(at, (at.0, at.1 + dy), 1.0, colour, alpha);
                }
            }
        }
    }

    /// As `hollow`, `rx` by `ry`, its corners rounded rather than an oval:
    /// a pit.
    pub fn bowl(&mut self, (x, y): (f32, f32), (rx, ry): (f32, f32), colour: Color) {
        let base = c(colour);
        // How far out a point is, 1 at the edge.
        let power = if rx == ry { 2.0 } else { 3.2 };
        let out = |px: f32, py: f32| {
            ((px - x) / rx).abs().powf(power) + ((py - y) / ry).abs().powf(power)
        };
        let lip = 0.9 / rx.min(ry);
        self.paint(
            (x - rx - 1.0, y - ry - 1.0),
            (x + rx + 1.0, y + ry + 1.0),
            1.0,
            |px, py| {
                let d = out(px, py);
                let down = (py - y) / ry;
                if d <= 1.0 {
                    // Deeper toward the middle, darkest under the upper edge.
                    Some(lit(
                        base,
                        -0.28 * (1.0 - d) - 0.3 * (-down).max(0.0) * d + 0.1 * down.max(0.0) * d,
                    ))
                } else {
                    None
                }
            },
        );
        self.paint(
            (x - rx - 1.0, y - ry - 1.0),
            (x + rx + 1.0, y + ry + 1.0),
            0.35,
            |px, py| {
                let d = out(px, py);
                (d > 1.0 && d <= 1.0 + power * lip * 0.8 && py > y).then_some(lit(base, 0.75))
            },
        );
    }

    /// A piece of `colour` standing at (`x`, `y`), `r` from its middle to
    /// its edge, `lift` pixels above the board, `alpha` of it there (less
    /// than 1 while it comes or goes). It throws a shadow.
    pub fn piece(
        &mut self,
        shape: Shape,
        (x, y): (f32, f32),
        r: f32,
        colour: Color,
        lift: f32,
        alpha: f32,
    ) {
        let s = 0.35 + lift * 0.5;
        let soft = 0.42 / (1.0 + 0.25 * lift);
        // The shadow on the board, down and to the right.
        let (sx, sy) = (x + s, y + s + 0.25);
        let foot = match shape {
            Shape::Cone | Shape::Spool => (sy + r * 0.75, r * 0.4),
            _ => (sy, r),
        };
        self.paint(
            (sx - r - 1.0, foot.0 - r - 1.0),
            (sx + r + 1.0, foot.0 + r + 1.0),
            soft * alpha,
            |px, py| {
                (((px - sx) / (r + 0.3)).powi(2) + ((py - foot.0) / (foot.1 + 0.3)).powi(2) <= 1.0)
                    .then_some([0.0; 3])
            },
        );
        let y = y - lift;
        let base = c(colour);
        // A dark piece shows by a paler edge, a pale one by a darker.
        let dark = base.iter().sum::<f32>() < 200.0;
        let edge = if dark {
            lit(base, 0.24)
        } else {
            lit(base, -0.3)
        };
        let wide = if shape == Shape::Block { 1.9 * r } else { r };
        self.paint(
            (x - wide - 0.5, y - r - 0.5),
            (x + wide + 0.5, y + r + 0.5),
            alpha,
            |px, py| {
                let (u, v) = ((px - x) / r, (py - y) / r);
                match shape {
                    Shape::Stone | Shape::Disc | Shape::Ball => {
                        let d = (u * u + v * v).sqrt();
                        if d > 1.0 {
                            return None;
                        }
                        // Lit from the top left.
                        let lean = -(u * 0.55 + v * 0.83);
                        if shape == Shape::Disc && r >= 2.2 {
                            // The rim and the groove inside it.
                            if d > 0.8 {
                                return Some(lit(edge, 0.25 * lean));
                            }
                            if d > 0.6 && r >= 3.0 {
                                return Some(lit(base, -0.16 - 0.2 * lean));
                            }
                            return Some(lit(base, 0.08 * lean));
                        }
                        let strength = if dark { 0.22 } else { 0.3 };
                        let mut v0 = lit(base, strength * lean * d);
                        if d > 0.86 && r >= if dark { 2.6 } else { 1.8 } {
                            v0 = mix(v0, edge, 0.55);
                        }
                        let spot = ((u + 0.36).powi(2) + (v + 0.42).powi(2)).sqrt();
                        let shine = if shape == Shape::Ball {
                            0.85
                        } else if dark {
                            if r < 2.6 { 0.3 } else { 0.42 }
                        } else {
                            0.5
                        };
                        Some(lit(v0, shine * (1.0 - spot / 0.42).max(0.0)))
                    }
                    Shape::Cone => {
                        // A rounded point, straight sides, a rounded foot.
                        let half = 0.2 + 0.72 * ((v + 0.95) / 1.7).clamp(0.0, 1.0);
                        let foot = 0.8 + 0.18 * (1.0 - (u / 0.92).powi(2)).max(0.0).sqrt();
                        if v < -0.98 || v > foot || u.abs() > half {
                            return None;
                        }
                        Some(lit(
                            base,
                            0.12 - 0.42 * (u / half + 0.25).max(0.0)
                                + if v > 0.72 { -0.14 } else { 0.0 },
                        ))
                    }
                    Shape::Spool => {
                        let half = if v.abs() > 0.5 {
                            0.86
                        } else {
                            0.4 + 0.46 * (v.abs() / 0.5).powi(3)
                        };
                        if v.abs() > 0.92 || u.abs() > half {
                            return None;
                        }
                        let round = if dark { 0.34 } else { 0.2 };
                        let top = if v < -0.68 { 0.16 } else { 0.0 };
                        Some(lit(base, top + round * (0.55 - (u / half + 0.45).abs())))
                    }
                    Shape::Fox => {
                        // Seven by six squares: ears, eyes, pale cheeks, a nose.
                        let (col, row) = (((u + 1.0) * 3.5) as usize, (v * 7.0 / 6.0 + 1.0) * 3.0);
                        if row < 0.0 || u < -1.0 {
                            return None;
                        }
                        let look = *FOX.get(row as usize)?.get(col)?;
                        match look {
                            b'o' => Some(lit(base, 0.12 - 0.12 * u - 0.1 * v)),
                            b'w' => Some([250.0, 238.0, 220.0]),
                            b'k' => Some([26.0, 16.0, 12.0]),
                            _ => None,
                        }
                    }
                    Shape::Block => {
                        let u = u / 1.9;
                        if u.abs().powi(6) + v.abs().powi(6) > 1.0 {
                            return None;
                        }
                        let k = if v < -0.55 {
                            0.22
                        } else if v > 0.55 {
                            -0.26
                        } else {
                            0.0
                        };
                        Some(lit(base, k - 0.06 * u))
                    }
                }
            },
        );
    }

    /// A small round dot, for the dots on a piece.
    pub fn dot(&mut self, at: (f32, f32), r: f32, colour: Color, alpha: f32) {
        let v = c(colour);
        self.paint((at.0 - r, at.1 - r), (at.0 + r, at.1 + r), alpha, |x, y| {
            ((x - at.0).powi(2) + (y - at.1).powi(2) <= r * r).then_some(v)
        });
    }

    /// A split throwing stick `h` pixels long about (`x`, `y`): flat and
    /// pale side up, or round and dark, leaning `lean` pixels at its top.
    pub fn stick(
        &mut self,
        (x, y): (f32, f32),
        h: f32,
        lean: f32,
        flat: Option<Color>,
        back: Color,
    ) {
        let (top, foot) = ((x + lean, y - h / 2.0 + 1.0), (x - lean, y + h / 2.0 - 1.0));
        self.stroke(
            (top.0 + 0.6, top.1 + 0.6),
            (foot.0 + 0.6, foot.1 + 0.6),
            2.0,
            Color::Rgb(0, 0, 0),
            0.4,
        );
        let body = flat.unwrap_or(back);
        self.stroke(top, foot, 2.0, body, 1.0);
        // The round back catches a line of light; the flat side a dark edge.
        let (side, light) = if flat.is_some() {
            (0.65, shade(body, -0.35))
        } else {
            (-0.45, shade(body, 0.3))
        };
        self.stroke(
            (top.0 + side, top.1),
            (foot.0 + side, foot.1),
            0.7,
            light,
            0.8,
        );
    }

    /// A cowrie shell about (`x`, `y`), `r` high from its middle: mouth up,
    /// a dark toothed slit down it, or its smooth back up.
    pub fn cowrie(&mut self, (x, y): (f32, f32), r: f32, mouth: bool) {
        let base = if mouth {
            [246.0, 236.0, 214.0]
        } else {
            [206.0, 172.0, 122.0]
        };
        let w = r * 0.78;
        self.paint((x - w, y - r), (x + w + 1.0, y + r + 1.0), 0.4, |px, py| {
            (((px - x - 0.5) / w).powi(2) + ((py - y - 0.5) / r).powi(2) <= 1.0).then_some([0.0; 3])
        });
        self.paint((x - w, y - r), (x + w, y + r), 1.0, |px, py| {
            let (u, v) = ((px - x) / w, (py - y) / r);
            if u * u + v * v > 1.0 {
                return None;
            }
            if mouth && u.abs() < 0.24 && v.abs() < 0.8 {
                return Some([70.0, 44.0, 34.0]);
            }
            let spot = ((u + 0.35).powi(2) + (v + 0.4).powi(2)).sqrt();
            Some(lit(
                base,
                0.5 * (1.0 - spot / 0.5).max(0.0) - 0.22 * (u * 0.5 + v * 0.8).max(0.0),
            ))
        });
    }

    /// A die over the cells of `r` (seven by three looks square): an ivory
    /// block. Its pips are written with `pips`, after the blit.
    pub fn die(&mut self, r: Rect, colour: Color) {
        let (x, y) = (
            r.x as f32 + r.width as f32 / 2.0,
            r.y as f32 * 2.0 + r.height as f32,
        );
        let (rx, ry) = (r.width as f32 / 2.0, r.height as f32);
        let base = c(colour);
        self.paint((x - rx, y - ry), (x + rx, y + ry), 1.0, |px, py| {
            let (u, v) = ((px - x) / rx, (py - y) / ry);
            if u.abs().powi(8) + v.abs().powi(8) > 1.0 {
                return None;
            }
            let k = if v < -0.7 || u < -0.78 {
                0.3
            } else if v > 0.7 || u > 0.78 {
                -0.28
            } else {
                0.0
            };
            Some(lit(base, k))
        });
    }

    /// A four-sided pyramid over 5 by 3 cells from (`x`, `y`), one face lit
    /// and one in shade, its tip `tip`.
    pub fn pyramid(&mut self, x: u16, y: u16, colour: Color, tip: Option<Color>) {
        let (cx, top) = (x as f32 + 2.5, y as f32 * 2.0 + 0.2);
        let base = c(colour);
        self.paint((cx - 2.6, top), (cx + 2.6, top + 5.8), 1.0, |px, py| {
            let down = (py - top) / 5.6;
            let half = 0.35 + 2.15 * down;
            if down > 1.0 || (px - cx).abs() > half {
                return None;
            }
            if down < 0.36
                && let Some(tip) = tip
            {
                return Some(c(tip));
            }
            // The ridge between the two faces leans to the right.
            Some(lit(
                base,
                if px < cx + 0.5 * down {
                    0.16 - 0.1 * down
                } else {
                    -0.36
                },
            ))
        });
    }

    /// Puts the sheet on the screen. Cells nothing was painted on keep what
    /// is there; cells of (nearly) one colour are left blank on it.
    pub fn blit(&self, buf: &mut Buffer) {
        let w = self.area.width as usize;
        for y in 0..self.area.height as usize {
            for x in 0..w {
                let (upper, lower) = (self.px[2 * y * w + x], self.px[(2 * y + 1) * w + x]);
                if upper.is_none() && lower.is_none() {
                    continue;
                }
                let at = (self.area.x + x as u16, self.area.y + y as u16);
                let Some(cell) = buf.cell_mut(at) else {
                    continue;
                };
                let behind = c(cell.bg);
                let (a, b) = (upper.unwrap_or(behind), lower.unwrap_or(behind));
                let apart = (0..3).map(|i| (a[i] - b[i]).abs()).fold(0.0, f32::max);
                cell.modifier = Modifier::empty();
                if self.flat[y * w + x] || apart < 7.0 {
                    let one = rgb(mix(a, b, 0.5));
                    cell.set_char(' ').set_bg(one).set_fg(one);
                } else {
                    cell.set_char('▀').set_fg(rgb(a)).set_bg(rgb(b));
                }
            }
        }
    }
}

/// The middle of the pixel at `v`: a dot there is sharp.
pub fn snap(v: f32) -> f32 {
    v.floor() + 0.5
}

/// The middle of the cell (`x`, `y`) in pixels.
pub fn mid(x: u16, y: u16) -> (f32, f32) {
    (x as f32 + 0.5, y as f32 * 2.0 + 1.0)
}

/// The middle of the cells of `r` in pixels.
pub fn middle(r: Rect) -> (f32, f32) {
    (
        r.x as f32 + r.width as f32 / 2.0,
        r.y as f32 * 2.0 + r.height as f32,
    )
}

/// The cells to leave round the outer points of a board, across and down,
/// and the reach of its pieces in pixels: `reach` and enough board round it
/// for the pieces to stand on where `area` has the room, less of both where
/// it has not. The points span `across` by `down` cells and `side` columns
/// go to what stands beside the board.
pub fn margins(area: Rect, across: u16, down: u16, side: u16, reach: f32) -> (u16, u16, f32) {
    let x = (area.width.saturating_sub(side + across + 1) / 2)
        .min(reach.ceil() as u16 + 1)
        .max(3);
    let y = (area.height.saturating_sub(down + 1) / 2)
        .min((reach / 2.0).ceil() as u16 + 1)
        .max(1);
    (
        x,
        y,
        reach.min(x as f32 + 0.2).min(y as f32 * 2.0 - 0.2).max(1.0),
    )
}

/// The cells a piece of `r` pixels about the cell (`x`, `y`) covers, for
/// clicks.
pub fn around(x: u16, y: u16, r: f32) -> Rect {
    let (w, h) = ((r as u16).max(1), (r / 2.0) as u16);
    Rect::new(
        x.saturating_sub(w),
        y.saturating_sub(h),
        2 * w + 1,
        2 * h + 1,
    )
}

/// Writes `text` from (`x`, `y`) over what is painted there, keeping its
/// colour behind the letters. Spaces leave the picture as it is.
pub fn ink(buf: &mut Buffer, x: u16, y: u16, text: &str, colour: Color, bold: bool) {
    for (i, ch) in text.chars().enumerate() {
        if ch == ' ' {
            continue;
        }
        let Some(cell) = buf.cell_mut((x + i as u16, y)) else {
            continue;
        };
        if cell.symbol() == "▀" {
            let both = rgb(mix(c(cell.fg), c(cell.bg), 0.5));
            cell.set_bg(both);
        }
        cell.set_char(ch).set_fg(colour);
        cell.modifier = if bold {
            Modifier::BOLD
        } else {
            Modifier::empty()
        };
    }
}

/// The pips of a die's face `n` (1 to 6) over the cells of `r`, seven by
/// three.
pub fn pips(buf: &mut Buffer, r: Rect, n: u8, colour: Color) {
    let spots: &[(u16, u16)] = match n {
        1 => &[(3, 1)],
        2 => &[(1, 0), (5, 2)],
        3 => &[(1, 0), (3, 1), (5, 2)],
        4 => &[(1, 0), (5, 0), (1, 2), (5, 2)],
        5 => &[(1, 0), (5, 0), (3, 1), (1, 2), (5, 2)],
        _ => &[(1, 0), (5, 0), (1, 1), (5, 1), (1, 2), (5, 2)],
    };
    for &(x, y) in spots {
        ink(buf, r.x + x, r.y + y, "●", colour, false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREA: Rect = Rect {
        x: 0,
        y: 0,
        width: 20,
        height: 10,
    };

    fn screen(pix: &Pix) -> Buffer {
        let mut buf = Buffer::empty(AREA);
        crate::draw::fill(&mut buf, AREA, BG);
        pix.blit(&mut buf);
        buf
    }

    fn bright(colour: Color) -> f32 {
        c(colour).iter().sum()
    }

    #[test]
    fn the_cursor_shows_on_every_material() {
        for material in Material::ALL {
            for colour in [Color::Rgb(40, 30, 20), Color::Rgb(220, 200, 160)] {
                let mut pix = Pix::new(AREA);
                pix.surface(AREA, material, colour);
                pix.aim(mid(10, 5), 2.0);
                let buf = screen(&pix);
                let white = |c: Color| bright(c) > 740.0;
                assert!(
                    buf.content
                        .iter()
                        .any(|cell| white(cell.fg) || white(cell.bg)),
                    "{material:?}"
                );
            }
        }
    }

    #[test]
    fn nothing_painted_leaves_the_screen() {
        let buf = screen(&Pix::new(AREA));
        assert!(
            buf.content
                .iter()
                .all(|cell| cell.symbol() == " " && cell.bg == BG)
        );
    }

    #[test]
    fn a_board_is_lit_above_and_its_rim_stays_blank() {
        for material in Material::ALL {
            let mut pix = Pix::new(AREA);
            pix.board(Rect::new(2, 1, 16, 8), material, Color::Rgb(150, 110, 70));
            let buf = screen(&pix);
            // The rim carries ornament, which only goes on blank cells.
            for x in 2..18 {
                assert_eq!(buf[(x, 1)].symbol(), " ", "{material:?}");
                assert_eq!(buf[(x, 8)].symbol(), " ", "{material:?}");
            }
            let row = |y| (3..17).map(|x| bright(buf[(x, y)].bg)).sum::<f32>();
            assert!(row(1) > row(8), "{material:?} is not lit from above");
            assert_eq!(buf[(1, 1)].bg, BG);
            assert_eq!(buf[(18, 8)].bg, BG);
        }
    }

    #[test]
    fn the_texture_is_the_same_every_time() {
        let draw = || {
            let mut pix = Pix::new(AREA);
            pix.board(AREA, Material::Wood, Color::Rgb(150, 110, 70));
            screen(&pix)
        };
        assert_eq!(draw(), draw());
    }

    #[test]
    fn every_shape_covers_its_middle_and_not_its_corners() {
        let shapes = [
            Shape::Stone,
            Shape::Disc,
            Shape::Ball,
            Shape::Cone,
            Shape::Spool,
            Shape::Fox,
            Shape::Block,
        ];
        for shape in shapes {
            let mut pix = Pix::new(AREA);
            pix.piece(
                shape,
                (10.0, 10.0),
                4.0,
                Color::Rgb(240, 230, 210),
                0.0,
                1.0,
            );
            let at = |x: i32, y: i32| pix.px[pix.index(x, y).unwrap()];
            assert!(at(10, 10).unwrap()[0] > 120.0, "{shape:?} has no middle");
            assert_eq!(at(1, 1), None, "{shape:?} spills over");
        }
    }

    #[test]
    fn pale_and_dark_pieces_are_far_apart() {
        for shape in [Shape::Stone, Shape::Disc] {
            let middle = |colour| {
                let mut pix = Pix::new(AREA);
                pix.surface(AREA, Material::Stone, Color::Rgb(120, 110, 90));
                pix.piece(shape, (10.0, 10.0), 1.5, colour, 0.0, 1.0);
                pix.px[pix.index(10, 10).unwrap()]
                    .unwrap()
                    .iter()
                    .sum::<f32>()
            };
            assert!(middle(Color::Rgb(245, 240, 230)) > middle(Color::Rgb(24, 20, 18)) + 350.0);
        }
    }

    #[test]
    fn a_piece_nearly_gone_barely_shows() {
        let mut pix = Pix::new(AREA);
        pix.surface(AREA, Material::Glaze, Color::Rgb(100, 100, 100));
        let before = pix.px.clone();
        pix.piece(
            Shape::Stone,
            (10.0, 10.0),
            3.0,
            Color::Rgb(255, 255, 255),
            0.0,
            0.0,
        );
        assert_eq!(before, pix.px);
    }

    #[test]
    fn shapes_off_the_sheet_are_cut_off() {
        let mut pix = Pix::new(AREA);
        pix.piece(
            Shape::Stone,
            (-1.0, -1.0),
            4.0,
            Color::Rgb(255, 255, 255),
            2.0,
            1.0,
        );
        pix.groove((15.0, 15.0), (60.0, 60.0), 1.0, Color::Rgb(255, 255, 255));
        pix.board(
            Rect::new(15, 5, 40, 40),
            Material::Sand,
            Color::Rgb(255, 255, 255),
        );
        screen(&pix);
    }

    #[test]
    fn ink_keeps_what_is_behind() {
        let mut pix = Pix::new(AREA);
        pix.stroke((0.0, 0.5), (20.0, 0.5), 1.0, Color::Rgb(200, 200, 200), 1.0);
        let mut buf = screen(&pix);
        assert_eq!(buf[(5, 0)].symbol(), "▀");
        ink(&mut buf, 5, 0, "a b", Color::Rgb(255, 0, 0), true);
        assert_eq!(buf[(5, 0)].symbol(), "a");
        assert!(
            bright(buf[(5, 0)].bg) > bright(BG) + 100.0,
            "between the two halves"
        );
        assert_eq!(buf[(6, 0)].symbol(), "▀", "a space leaves the picture");
    }

    #[test]
    fn a_die_has_as_many_pips_as_its_number() {
        for n in 1..=6 {
            let r = Rect::new(2, 2, 7, 3);
            let mut pix = Pix::new(AREA);
            pix.die(r, Color::Rgb(240, 232, 212));
            let mut buf = screen(&pix);
            pips(&mut buf, r, n, BG);
            assert_eq!(
                buf.content
                    .iter()
                    .filter(|cell| cell.symbol() == "●")
                    .count(),
                n as usize
            );
        }
    }
}
