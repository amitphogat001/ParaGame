//! Everything is drawn from shapes in code, so the game needs no image files.
use crate::sim::*;
use macroquad::prelude::*;

pub fn hex(c: u32) -> Color { Color::from_rgba((c >> 16) as u8, (c >> 8) as u8, c as u8, 255) }
pub fn fade(c: Color, a: f32) -> Color { Color::new(c.r, c.g, c.b, a) }
pub fn mix(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    Color::new(a.r + (b.r - a.r) * t, a.g + (b.g - a.g) * t, a.b + (b.b - a.b) * t, a.a + (b.a - a.a) * t)
}

/// Position, rotation and scale for a drawing.
#[derive(Clone, Copy)]
pub struct Pen { x: f32, y: f32, sin: f32, cos: f32, sx: f32, sy: f32 }
impl Pen {
    pub fn at(x: f32, y: f32) -> Pen { Pen { x, y, sin: 0.0, cos: 1.0, sx: 1.0, sy: 1.0 } }
    pub fn scale(mut self, sx: f32, sy: f32) -> Pen { self.sx *= sx; self.sy *= sy; self }
    pub fn turn(mut self, deg: f32) -> Pen { let (s, c) = deg.to_radians().sin_cos(); self.sin = s; self.cos = c; self }
    fn p(&self, x: f32, y: f32) -> Vec2 {
        let (x, y) = (x * self.sx, y * self.sy);
        vec2(self.x + x * self.cos - y * self.sin, self.y + x * self.sin + y * self.cos)
    }
    /// Convex polygon.
    pub fn poly(&self, pts: &[(f32, f32)], c: Color) {
        let a = self.p(pts[0].0, pts[0].1);
        for w in pts[1..].windows(2) { draw_triangle(a, self.p(w[0].0, w[0].1), self.p(w[1].0, w[1].1), c); }
    }
    pub fn oval(&self, x: f32, y: f32, rx: f32, ry: f32, c: Color) { self.arc(x, y, rx, ry, 0.0, 360.0, c); }
    pub fn arc(&self, x: f32, y: f32, rx: f32, ry: f32, a0: f32, a1: f32, c: Color) {
        // More sides on bigger circles, so they look round at full screen.
        let n = (rx.abs().max(ry.abs()) * self.sx.abs() * 1.2).clamp(14.0, 96.0) as i32;
        let at = |i: i32| { let a = (a0 + (a1 - a0) * i as f32 / n as f32).to_radians(); self.p(x + a.cos() * rx, y + a.sin() * ry) };
        let mid = self.p(x, y);
        for i in 0..n { draw_triangle(mid, at(i), at(i + 1), c); }
    }
    pub fn line(&self, x0: f32, y0: f32, x1: f32, y1: f32, w: f32, c: Color) {
        let (a, b) = (self.p(x0, y0), self.p(x1, y1));
        draw_line(a.x, a.y, b.x, b.y, w * self.sy.abs(), c);
    }
}

fn vertical_strip(tops: &[f32], step: f32, bottom: f32, colour: impl Fn(usize) -> (Color, Color)) {
    let mut vertices = Vec::with_capacity(tops.len() * 2);
    let mut indices = Vec::with_capacity(tops.len() * 6);
    for (i, &y) in tops.iter().enumerate() {
        let x = -40.0 + i as f32 * step;
        let (a, b) = colour(i);
        vertices.push(Vertex::new(x, y, 0.0, 0.0, 0.0, a));
        vertices.push(Vertex::new(x, bottom, 0.0, 0.0, 0.0, b));
        if i > 0 { let k = (i * 2) as u16; indices.extend([k - 2, k - 1, k, k - 1, k + 1, k]); }
    }
    draw_mesh(&Mesh { vertices, indices, texture: None });
}

fn glow(x: f32, y: f32, r: f32, c: Color) {
    let n = 48u16;
    let mut vertices = vec![Vertex::new(x, y, 0.0, 0.0, 0.0, c)];
    let mut indices = vec![];
    for i in 0..=n {
        let a = i as f32 / n as f32 * std::f32::consts::TAU;
        vertices.push(Vertex::new(x + a.cos() * r, y + a.sin() * r, 0.0, 0.0, 0.0, fade(c, 0.0)));
        if i > 0 { indices.extend([0, i, i + 1]); }
    }
    draw_mesh(&Mesh { vertices, indices, texture: None });
}

fn hash(n: i32, seed: i32) -> f32 {
    let mut h = (n.wrapping_mul(374761393) ^ seed.wrapping_mul(668265263)) as u32;
    h = (h ^ (h >> 13)).wrapping_mul(1274126177);
    ((h ^ (h >> 16)) & 0xffff) as f32 / 65535.0
}
/// Smooth random curve between 0 and 1.
fn noise(x: f32, seed: i32) -> f32 {
    let i = x.floor();
    let f = x - i;
    let f = f * f * (3.0 - 2.0 * f);
    hash(i as i32, seed) * (1.0 - f) + hash(i as i32 + 1, seed) * f
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Place { Mountains, Desert, Alpine }
impl Place {
    pub const ALL: [Place; 3] = [Place::Mountains, Place::Desert, Place::Alpine];
    pub fn name(self) -> &'static str { match self { Place::Mountains => "Mountains", Place::Desert => "Desert", Place::Alpine => "Alpine" } }
    pub fn swatch(self) -> [Color; 3] {
        match self {
            Place::Mountains => [hex(0xffb48a), hex(0x8d6796), hex(0x2f2a4d)],
            Place::Desert => [hex(0xffc873), hex(0xc4673f), hex(0x8f4a25)],
            Place::Alpine => [hex(0x6db9ec), hex(0xffffff), hex(0x3d7a40)],
        }
    }
}

const STEP_X: f32 = 4.0;
const COLS: usize = 341;

struct Layer { top: Vec<f32>, lit: Color, shade: Color, foot: Color, snow: f32, seed: i32 }
pub struct Scenery { place: Place, layers: Vec<Layer> }

fn curve(f: impl Fn(f32) -> f32) -> Vec<f32> { (0..COLS).map(|i| f(-40.0 + i as f32 * STEP_X)).collect() }

/// Straight-sided peaks with smaller crags on them.
fn peaks(base: f32, height: f32, width: f32, seed: i32) -> Vec<f32> {
    curve(|x| {
        let mut y = 0.0;
        let (mut w, mut h) = (width, 1.0);
        for o in 0..4 {
            let t = x / w + hash(o, seed) * 9.0;
            let i = t.floor();
            let f = t - i;
            let tall = 0.55 + 0.45 * hash(i as i32, seed + o * 17);
            y += (1.0 - (f * 2.0 - 1.0).abs()) * tall * h;
            w *= 0.43; h *= 0.3;
        }
        base - y * height
    })
}
fn hills(base: f32, height: f32, width: f32, seed: i32) -> Vec<f32> {
    curve(|x| base - height * (noise(x / width, seed) * 0.8 + noise(x / width * 2.7, seed + 5) * 0.2))
}

impl Scenery {
    pub fn new(place: Place) -> Self {
        let l = |top, lit, shade, foot, snow, seed| Layer { top, lit: hex(lit), shade: hex(shade), foot: hex(foot), snow, seed };
        let layers = match place {
            Place::Mountains => vec![
                l(peaks(500.0, 150.0, 330.0, 3), 0xc9929f, 0xa87a9c, 0xe0a193, 0.0, 1),
                l(peaks(560.0, 215.0, 410.0, 11), 0x95658f, 0x68507f, 0x9a6f92, 0.0, 2),
                l(peaks(610.0, 150.0, 290.0, 23), 0x5d4a78, 0x433a66, 0x5f4c78, 0.0, 3),
                l(hills(640.0, 62.0, 210.0, 8), 0x3b3459, 0x322d50, 0x2c2848, 0.0, 4),
            ],
            Place::Desert => vec![
                l(curve(|x| {
                    // Flat-topped mesas.
                    let mesa = |c: f32, half: f32, h: f32| ((half + 26.0 - (x - c).abs()) / 26.0).clamp(0.0, 1.0) * h;
                    let y = mesa(130.0, 85.0, 150.0).max(mesa(250.0, 60.0, 95.0)).max(mesa(905.0, 110.0, 175.0))
                        .max(mesa(1060.0, 90.0, 110.0)).max(mesa(1235.0, 50.0, 145.0)).max(mesa(470.0, 34.0, 70.0));
                    500.0 - y - noise(x / 16.0, 4) * 6.0
                }), 0xd4764a, 0xb05436, 0xe09058, 0.0, 1),
                l(hills(545.0, 85.0, 300.0, 6), 0xefad62, 0xd98a47, 0xe39a52, 0.0, 2),
                l(hills(610.0, 90.0, 380.0, 14), 0xdc9049, 0xbf7038, 0xc97b3d, 0.0, 3),
                l(hills(656.0, 50.0, 330.0, 21), 0xbe713a, 0xa25a2d, 0x9c552a, 0.0, 4),
            ],
            Place::Alpine => vec![
                l(peaks(500.0, 215.0, 300.0, 31), 0xa9c3d9, 0x86a5c2, 0xc3dcea, 385.0, 1),
                l(peaks(560.0, 265.0, 430.0, 42), 0x7f9dba, 0x597a9b, 0x8fb0c4, 415.0, 2),
                l(hills(580.0, 95.0, 260.0, 12), 0x79b562, 0x62a052, 0x6fae5c, 0.0, 3),
                l(hills(650.0, 70.0, 330.0, 25), 0x539749, 0x43823e, 0x3f7a3b, 0.0, 4),
            ],
        };
        Scenery { place, layers }
    }

    pub fn draw(&self, t: f32) {
        let (a, b, ground, soil) = match self.place {
            Place::Mountains => (0x3d4385, 0xffbf94, 0x2a2546, 0x17142b),
            Place::Desert => (0xc94f3d, 0xffdf9a, 0x9a5228, 0x5f2f17),
            Place::Alpine => (0x2f86d0, 0xdff3fb, 0x3a7a38, 0x1f4a26),
        };
        vertical_strip(&vec![-40.0; COLS], STEP_X, 520.0, |_| (hex(a), hex(b)));
        match self.place {
            Place::Mountains => {
                for i in 0..46 {
                    let (x, y) = (hash(i, 90) * W, hash(i, 91) * 210.0);
                    draw_circle(x, y, 0.8 + hash(i, 92), Color::new(1.0, 1.0, 1.0, (0.55 - y / 420.0) * (0.75 + 0.25 * (t * 1.5 + i as f32).sin())));
                }
                glow(930.0, 372.0, 330.0, Color::new(1.0, 0.85, 0.6, 0.65));
                Pen::at(930.0, 372.0).oval(0.0, 0.0, 46.0, 46.0, hex(0xfff3d2));
                self.clouds(t, Color::new(1.0, 0.78, 0.72, 0.32), 250.0);
            }
            Place::Desert => {
                glow(360.0, 350.0, 420.0, Color::new(1.0, 0.93, 0.62, 0.8));
                Pen::at(360.0, 350.0).oval(0.0, 0.0, 74.0, 74.0, hex(0xfff6cf));
                self.clouds(t, Color::new(1.0, 0.72, 0.5, 0.28), 215.0);
            }
            Place::Alpine => {
                glow(1090.0, 110.0, 260.0, Color::new(1.0, 1.0, 0.85, 0.75));
                Pen::at(1090.0, 110.0).oval(0.0, 0.0, 38.0, 38.0, hex(0xfffbe0));
                self.clouds(t, Color::new(1.0, 1.0, 1.0, 0.85), 190.0);
            }
        }
        for (n, l) in self.layers.iter().enumerate() {
            self.layer(l);
            match (self.place, n) {
                (Place::Mountains, 1 | 2) => vertical_strip(&vec![470.0 + n as f32 * 45.0; COLS], STEP_X, 640.0,
                    |_| (Color::new(1.0, 0.75, 0.68, 0.0), Color::new(1.0, 0.75, 0.68, 0.3))),
                (Place::Mountains, 3) => for i in 0..34 { self.on_layer(l, i, 60, |x, y, s| pine(x, y + 6.0, 0.6 + s * 0.6, hex(0x241f40), hex(0x2f2950))) },
                (Place::Desert, 2) => for i in 0..7 { self.on_layer(l, i, 61, |x, y, s| cactus(x, y + 5.0, 0.4 + s * 0.3, hex(0x7f6236), hex(0x94733f))) },
                (Place::Desert, 3) => for i in 0..9 { self.on_layer(l, i, 62, |x, y, s| cactus(x, y + 10.0, 0.9 + s * 0.6, hex(0x3f5b37), hex(0x587a48))) },
                (Place::Alpine, 2) => {
                    for i in 0..40 { self.on_layer(l, i, 63, |x, y, s| pine(x, y + 8.0, 0.4 + s * 0.35, hex(0x3c7a4a), hex(0x4c8d56))) }
                    let p = Pen::at(330.0, 594.0);
                    p.oval(0.0, 0.0, 215.0, 21.0, hex(0x4c9fc4));
                    p.oval(0.0, -2.0, 205.0, 17.0, hex(0x6cc3e2));
                    for i in 0..5 { let x = -120.0 + i as f32 * 58.0 + (t * 0.7 + i as f32).sin() * 9.0; p.oval(x, -7.0 + (i % 3) as f32 * 6.0, 34.0, 1.6, hex(0xc5ebf7)); }
                    chalet(930.0, 588.0);
                }
                (Place::Alpine, 3) => for i in 0..26 { self.on_layer(l, i, 64, |x, y, s| pine(x, y + 12.0, 1.0 + s * 0.7, hex(0x1c4a34), hex(0x2a6244))) },
                _ => {}
            }
        }
        vertical_strip(&vec![GROUND - 3.0; COLS], STEP_X, H + 40.0, |_| (hex(ground), hex(soil)));
        draw_rectangle(-40.0, GROUND - 3.0, W + 80.0, 3.0, mix(hex(ground), WHITE, 0.22));
        for i in 0..70 {
            let (x, y) = (hash(i, 70) * W, GROUND + 8.0 + hash(i, 71) * 44.0);
            Pen::at(x, y).oval(0.0, 0.0, 3.0 + hash(i, 72) * 9.0, 1.4, fade(hex(soil), 0.55));
        }
    }

    fn layer(&self, l: &Layer) {
        let lit = |i: usize| {
            let (a, b) = (l.top[i.saturating_sub(3)], l.top[(i + 3).min(COLS - 1)]);
            // Slopes that face the light are paler.
            let slope = ((b - a) / 24.0).clamp(-1.0, 1.0);
            mix(l.shade, l.lit, 0.5 + slope * 0.8)
        };
        vertical_strip(&l.top, STEP_X, 700.0, |i| (lit(i), l.foot));
        if l.snow > 0.0 {
            let mut vertices = vec![];
            let mut indices = vec![];
            for i in 0..COLS {
                let x = -40.0 + i as f32 * STEP_X;
                let edge = l.snow - 40.0 + noise(x / 11.0, l.seed) * 46.0 + noise(x / 31.0, l.seed + 9) * 34.0;
                let slope = ((l.top[(i + 3).min(COLS - 1)] - l.top[i.saturating_sub(3)]) / 24.0).clamp(-1.0, 1.0);
                let c = mix(hex(0xbcd3e8), WHITE, 0.55 + slope * 0.8);
                vertices.push(Vertex::new(x, l.top[i] - 0.5, 0.0, 0.0, 0.0, c));
                vertices.push(Vertex::new(x, edge.max(l.top[i] - 0.5), 0.0, 0.0, 0.0, c));
                if i > 0 { let k = (i * 2) as u16; indices.extend([k - 2, k - 1, k, k - 1, k + 1, k]); }
            }
            draw_mesh(&Mesh { vertices, indices, texture: None });
        }
    }

    fn on_layer(&self, l: &Layer, i: i32, seed: i32, f: impl Fn(f32, f32, f32)) {
        let x = hash(i, seed) * W;
        // Keep the view behind the gun clear.
        if (x - PIVOT.0).abs() < 105.0 { return; }
        f(x, l.top[((x + 40.0) / STEP_X) as usize].min(GROUND - 8.0), hash(i, seed + 100));
    }

    fn clouds(&self, t: f32, c: Color, y: f32) {
        for i in 0..5 {
            let speed = 5.0 + hash(i, 40) * 7.0;
            let x = (hash(i, 41) * 1700.0 + t * speed) % 1700.0 - 210.0;
            let s = 0.7 + hash(i, 43) * 0.8;
            let p = Pen::at(x, 60.0 + hash(i, 42) * y).scale(s, s);
            let puffs = [(0.0, 0.0, 70.0, 15.0), (-28.0, -11.0, 30.0, 17.0), (12.0, -18.0, 36.0, 24.0), (45.0, -7.0, 27.0, 14.0)];
            for (x, y, rx, ry) in puffs { p.oval(x, y, rx, ry, c); }
        }
    }
}

fn pine(x: f32, y: f32, s: f32, dark: Color, light: Color) {
    let p = Pen::at(x, y).scale(s, s);
    p.poly(&[(-2.5, 0.0), (2.5, 0.0), (2.5, -9.0), (-2.5, -9.0)], mix(dark, hex(0x4a3526), 0.6));
    for (top, base, half) in [(-34.0, -7.0, 16.0), (-46.0, -20.0, 12.5), (-58.0, -34.0, 9.0)] {
        p.poly(&[(0.0, top), (half, base), (-half, base)], dark);
        p.poly(&[(0.0, top), (0.0, base), (-half, base)], light);
    }
}
fn cactus(x: f32, y: f32, s: f32, dark: Color, light: Color) {
    let p = Pen::at(x, y).scale(s, s);
    let limb = |x: f32, y0: f32, y1: f32, w: f32| {
        p.poly(&[(x - w, y0), (x + w, y0), (x + w, y1), (x - w, y1)], dark);
        p.oval(x, y1, w, w, dark);
        p.poly(&[(x - w * 0.6, y0), (x - w * 0.1, y0), (x - w * 0.1, y1), (x - w * 0.6, y1)], light);
    };
    p.poly(&[(-15.0, -20.0), (15.0, -26.0), (15.0, -20.0), (-15.0, -14.0)], dark);
    limb(-14.0, -15.0, -34.0, 3.6);
    limb(14.0, -21.0, -42.0, 3.6);
    limb(0.0, 0.0, -54.0, 5.5);
}
fn chalet(x: f32, y: f32) {
    let p = Pen::at(x, y);
    p.poly(&[(-26.0, 0.0), (26.0, 0.0), (26.0, -20.0), (-26.0, -20.0)], hex(0x8a5a35));
    p.poly(&[(-26.0, 0.0), (26.0, 0.0), (26.0, -7.0), (-26.0, -7.0)], hex(0xe9e2d3));
    p.poly(&[(-35.0, -18.0), (35.0, -18.0), (0.0, -42.0)], hex(0x5d3822));
    p.poly(&[(-35.0, -18.0), (-30.0, -18.0), (4.0, -42.0), (0.0, -44.0)], hex(0x7c4d30));
    for i in [-15.0, 0.0, 15.0] { p.poly(&[(i - 4.0, -10.0), (i + 4.0, -10.0), (i + 4.0, -17.0), (i - 4.0, -17.0)], hex(0xffe3a0)); }
}

const DARK: u32 = 0x1c2328;

/// `y` is the feet. `walk` animates the legs.
pub fn soldier(x: f32, y: f32, s: f32, kind: Kind, arms_up: bool, walk: Option<f32>, place: Place) {
    let p = Pen::at(x, y).scale(s, s);
    // Uniforms that stand out against each landscape.
    let (coat, trim) = match place {
        Place::Mountains => (hex(0x9db07c), hex(0x71855a)),
        Place::Desert => (hex(0x4c6340), hex(0x31432b)),
        Place::Alpine => (hex(0x33477a), hex(0x202d52)),
    };
    let band = canopy_colours(kind).0;
    let swing = walk.map_or(2.5, |t| (t * 14.0).sin() * 5.0);
    p.line(-1.5, -10.0, -swing, 0.0, 3.6, trim);
    p.line(1.5, -10.0, swing, 0.0, 3.6, trim);
    p.poly(&[(-4.6, -20.0), (4.6, -20.0), (3.8, -8.5), (-3.8, -8.5)], coat);
    p.poly(&[(0.5, -20.0), (4.6, -20.0), (3.8, -8.5), (0.5, -8.5)], trim);
    let hand = if arms_up { -28.0 } else { -11.0 };
    p.line(-4.2, -18.5, -7.5, hand, 2.6, coat);
    p.line(4.2, -18.5, 7.5, hand, 2.6, trim);
    p.poly(&[(-4.4, -17.0), (4.4, -17.0), (4.2, -14.6), (-4.2, -14.6)], band);
    p.oval(0.0, -23.0, 3.3, 3.5, hex(0xe7b98c));
    p.arc(0.0, -23.4, 5.6, 5.8, 180.0, 360.0, trim);
    p.arc(0.0, -23.6, 4.7, 4.9, 180.0, 360.0, band);
}

pub fn canopy_colours(k: Kind) -> (Color, Color, Color) {
    match k {
        Kind::Regular => (hex(0xfaf5e6), hex(0xd8ccb0), hex(0xfaf5e6)),
        Kind::Diver => (hex(0xe63946), hex(0xab1f2e), hex(0xffffff)),
        Kind::Drifter => (hex(0x46a6f2), hex(0x1f6fb5), hex(0xffffff)),
        Kind::Heavy => (hex(0xffc021), hex(0xd08400), hex(0x4a3000)),
    }
}

pub fn canopy(x: f32, y: f32, s: f32, open: f32, tilt: f32, kind: Kind) {
    let p = Pen::at(x, y - 20.0 * s).scale(s, s).turn(tilt);
    let (main, dark, mark) = canopy_colours(kind);
    let (r, h) = (27.0 * (0.25 + 0.75 * open), 26.0);
    let rim = -27.0;
    let cord = Color::new(0.12, 0.13, 0.16, 0.8);
    for u in [-1.0f32, -0.6, -0.2, 0.2, 0.6, 1.0] { p.line(u * r, rim + 1.5, u.signum() * 4.5, 1.5, 0.8, cord); }
    let gores = 6;
    let bands = 7;
    let pt = |u: f32, v: f32| { let a = v * std::f32::consts::FRAC_PI_2; (u * r * a.cos(), rim - h * a.sin()) };
    for g in 0..gores {
        let (u0, u1) = (g as f32 / gores as f32 * 2.0 - 1.0, (g + 1) as f32 / gores as f32 * 2.0 - 1.0);
        for b in 0..bands {
            let (v0, v1) = (b as f32 / bands as f32, (b + 1) as f32 / bands as f32);
            let marked = match kind {
                Kind::Regular => false,
                Kind::Diver => (2..4).contains(&g) && (1..5).contains(&b),
                Kind::Drifter => b == 1 || b == 2,
                Kind::Heavy => g % 2 == 0 && b < 6,
            };
            let base = if marked { mark } else if g % 2 == 1 { mix(main, dark, 0.45) } else { main };
            // The right-hand side is in shade.
            let c = mix(base, dark, (g as f32 / gores as f32 - 0.35).max(0.0) * 0.9);
            p.poly(&[pt(u0, v0), pt(u1, v0), pt(u1, v1), pt(u0, v1)], c);
        }
        // Scalloped edge.
        let (a, b) = (pt(u0, 0.0), pt(u1, 0.0));
        p.arc((a.0 + b.0) / 2.0, rim, (b.0 - a.0) / 2.0, 3.0, 0.0, 180.0, mix(dark, BLACK, 0.12));
    }
}

pub fn trooper(t: &Trooper, clock: f32, place: Place) {
    let s = t.kind.size();
    match t.fall {
        Fall::Chute => {
            let tilt = if t.kind == Kind::Drifter { (t.age * 1.3).cos() * 9.0 } else { (t.age * 1.7 + t.base_x).sin() * 3.0 };
            canopy(t.x, t.y, s, t.open, tilt, t.kind);
            // A heavy that has taken one hit shows a tear.
            if t.kind == Kind::Heavy && t.hp == 1 { Pen::at(t.x - 7.0, t.y - 74.0).turn(20.0).oval(0.0, 0.0, 7.0, 4.0, hex(DARK)); }
            soldier(t.x, t.y, s, t.kind, true, None, place);
        }
        Fall::Free => soldier(t.x, t.y, s, t.kind, false, None, place),
        Fall::Doomed => {
            for i in 0..3 { let i = i as f32; Pen::at(t.x + (clock * 22.0 + i * 2.0).sin() * 4.0, t.y - 34.0 - i * 9.0).oval(0.0, 0.0, 5.0 - i, 6.0, canopy_colours(t.kind).0); }
            soldier(t.x, t.y, s, t.kind, true, Some(clock * 1.6), place);
        }
    }
}

pub fn heli(h: &Heli, clock: f32, place: Place) {
    let (a, b) = match place {
        Place::Mountains => (hex(0x7f9c6b), hex(0x4a603f)),
        Place::Desert => (hex(0xd9b87a), hex(0x8f6d3d)),
        Place::Alpine => (hex(0xe3e7e9), hex(0x8494a0)),
    };
    let bob = (clock * 3.0 + h.y).sin() * 1.5;
    let p = Pen::at(h.x, h.y + bob).scale(h.vx.signum() * 1.12, 1.12).turn(h.vx.signum() * 3.0);
    let dark = hex(DARK);
    p.poly(&[(-12.0, -8.0), (-12.0, 2.0), (-46.0, -5.0), (-46.0, -9.0)], b);
    p.poly(&[(-40.0, -8.0), (-47.0, -8.0), (-52.0, -20.0), (-47.0, -20.0)], b);
    p.oval(3.0, 0.0, 25.0, 12.5, b);
    p.oval(3.0, -2.0, 24.5, 10.5, a);
    p.oval(-2.0, -7.0, 15.0, 2.6, mix(a, WHITE, 0.4));
    p.arc(12.0, -1.0, 16.0, 10.5, -88.0, 4.0, hex(0xa8dcf0));
    p.poly(&[(14.0, -9.0), (17.0, -9.0), (24.0, -4.0), (21.0, -4.0)], WHITE);
    p.poly(&[(-10.0, -6.0), (5.0, -6.0), (5.0, 6.0), (-10.0, 6.0)], dark);
    p.line(-8.0, 11.0, -10.0, 17.0, 2.0, dark);
    p.line(12.0, 11.0, 14.0, 17.0, 2.0, dark);
    p.line(-16.0, 17.5, 20.0, 17.5, 2.4, dark);
    p.line(20.0, 17.5, 25.0, 14.5, 2.4, dark);
    p.poly(&[(-7.0, -11.0), (10.0, -11.0), (6.0, -16.0), (-3.0, -16.0)], b);
    p.line(2.0, -15.0, 2.0, -21.0, 2.6, dark);
    let spin = (clock * 34.0 + h.y).cos();
    p.oval(2.0, -21.5, 45.0, 2.2, Color::new(0.1, 0.12, 0.14, 0.22));
    p.line(2.0 - 45.0 * spin, -21.5, 2.0 + 45.0 * spin, -21.5, 2.4, dark);
    p.oval(-49.0, -17.0, 8.5, 8.5, Color::new(0.1, 0.12, 0.14, 0.2));
    let (s, c) = (clock * 41.0).sin_cos();
    p.line(-49.0 - 8.0 * c, -17.0 - 8.0 * s, -49.0 + 8.0 * c, -17.0 + 8.0 * s, 1.8, dark);
}

pub fn jet(j: &Jet, clock: f32) {
    let p = Pen::at(j.x, j.y).scale(j.vx.signum() * 1.1, 1.1);
    let (body, shade, dark) = (hex(0x8b98a5), hex(0x5b6875), hex(0x37424d));
    let f = 1.0 + (clock * 60.0).sin() * 0.25;
    p.poly(&[(-44.0, -4.0), (-44.0, 4.0), (-44.0 - 34.0 * f, 0.0)], hex(0xff8c1a));
    p.poly(&[(-44.0, -2.4), (-44.0, 2.4), (-44.0 - 18.0 * f, 0.0)], hex(0xfff0a8));
    p.poly(&[(-28.0, -5.0), (-40.0, -5.0), (-50.0, -23.0), (-43.0, -23.0)], dark);
    p.poly(&[(52.0, 1.0), (22.0, -7.0), (-44.0, -5.0), (-44.0, 5.0), (20.0, 6.0)], body);
    p.poly(&[(52.0, 1.0), (-44.0, 0.5), (-44.0, 5.0), (20.0, 6.0)], shade);
    p.poly(&[(14.0, 1.0), (-14.0, 1.0), (-36.0, 17.0), (-24.0, 17.0)], dark);
    p.arc(19.0, -5.5, 13.0, 6.5, 180.0, 360.0, hex(0xa8dcf0));
    p.oval(-4.0, -1.0, 4.0, 3.0, hex(0xe63946));
}

pub fn bomb(b: &Bomb) {
    let p = Pen::at(b.x, b.y).turn(b.vx.atan2(-b.vy).to_degrees() + 180.0).scale(1.25, -1.25);
    p.poly(&[(-2.0, 8.0), (2.0, 8.0), (7.0, 17.0), (-7.0, 17.0)], hex(0xe63946));
    p.oval(0.0, 0.0, 6.0, 11.5, hex(0x20272d));
    p.oval(-2.0, -2.0, 1.6, 6.0, hex(0x6d7a85));
}

pub fn gun(g: &Game, recoil: f32) {
    let base = Pen::at(PIVOT.0, GROUND);
    let (light, mid, dark) = (hex(0x9aa7b0), hex(0x66737d), hex(0x3f4a53));
    base.oval(0.0, 1.0, 82.0, 6.0, Color::new(0.0, 0.0, 0.0, 0.28));
    let p = Pen::at(PIVOT.0, PIVOT.1).turn(g.angle);
    let k = recoil * 7.0;
    p.poly(&[(-6.5, 0.0), (6.5, 0.0), (5.0, -BARREL + k), (-5.0, -BARREL + k)], mid);
    p.poly(&[(-6.5, 0.0), (-1.0, 0.0), (-1.0, -BARREL + k), (-5.0, -BARREL + k)], light);
    p.poly(&[(-8.0, -BARREL + 9.0 + k), (8.0, -BARREL + 9.0 + k), (8.0, -BARREL - 1.0 + k), (-8.0, -BARREL - 1.0 + k)], dark);
    if recoil > 0.6 {
        p.poly(&[(-7.0, -BARREL - 2.0), (0.0, -BARREL - 26.0), (7.0, -BARREL - 2.0)], hex(0xffb02e));
        p.poly(&[(-3.5, -BARREL - 2.0), (0.0, -BARREL - 16.0), (3.5, -BARREL - 2.0)], hex(0xfff6c8));
    }
    let t = Pen::at(PIVOT.0, PIVOT.1 + 14.0);
    t.arc(0.0, 0.0, 29.0, 29.0, 180.0, 360.0, hex(0xb8322f));
    t.arc(0.0, 0.0, 29.0, 29.0, 180.0, 262.0, hex(0xe04b41));
    t.oval(-11.0, -15.0, 6.0, 3.4, hex(0xff9d8f));
    let roof = ROOF - GROUND;
    base.poly(&[(-BUNKER_HALF, 0.0), (BUNKER_HALF, 0.0), (48.0, roof), (-48.0, roof)], mid);
    base.poly(&[(12.0, 0.0), (BUNKER_HALF, 0.0), (48.0, roof), (12.0, roof)], dark);
    base.poly(&[(-51.0, roof - 1.0), (51.0, roof - 1.0), (51.0, roof + 7.0), (-51.0, roof + 7.0)], light);
    base.poly(&[(-24.0, -30.0), (24.0, -30.0), (24.0, -22.0), (-24.0, -22.0)], hex(DARK));
    for i in 0..9 {
        let x = -56.0 + i as f32 * 14.0;
        base.oval(x, -4.0, 9.0, 5.2, if i % 2 == 0 { hex(0xb79a6a) } else { hex(0x9b8055) });
    }
    if g.stun > 0.0 {
        for i in 0..4 { let a = g.time * 7.0 + i as f32 * 1.57; Pen::at(PIVOT.0 + a.cos() * 34.0, 560.0 + a.sin() * 8.0).oval(0.0, 0.0, 4.5, 4.5, hex(0xffe066)); }
    }
}

pub fn world(g: &Game, scenery: &Scenery, clock: f32, recoil: f32) {
    scenery.draw(clock);
    for l in &g.landed { soldier(l.x, GROUND, l.kind.size(), l.kind, false, None, scenery.place); }
    for h in &g.helis { heli(h, clock, scenery.place); }
    for j in &g.jets { jet(j, clock); }
    for t in &g.air { trooper(t, clock, scenery.place); }
    for b in &g.bombs { bomb(b); }
    for b in &g.bullets {
        let (dx, dy) = (b.vx / 900.0, b.vy / 900.0);
        draw_line(b.x - dx * 15.0, b.y - dy * 15.0, b.x, b.y, 6.0, Color::new(1.0, 0.65, 0.15, 0.55));
        draw_line(b.x - dx * 11.0, b.y - dy * 11.0, b.x, b.y, 3.0, hex(0xfff7cf));
    }
    if g.over != Some(Ending::Bombed) && g.over != Some(Ending::Overrun) { gun(g, recoil); }
    if let Some(a) = &g.assault { for m in &a.men { soldier(m.x, m.y, 1.0, m.kind, false, m.moving.then_some(clock), scenery.place); } }
}
