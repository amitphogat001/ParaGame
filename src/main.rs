#![cfg_attr(not(test), windows_subsystem = "windows")]
//! Drop Zone: defend one gun against helicopters, parachutists and bombers.
mod art;
mod sim;
mod sound;

use art::*;
use macroquad::prelude::*;
use sim::*;
use sound::{Fx, Sounds};

/// A small parachute, for the window and taskbar.
fn icon<const N: usize>(size: usize) -> [u8; N] {
    let mut out = [0; N];
    for (i, px) in out.chunks_mut(4).enumerate() {
        let x = ((i % size) as f32 + 0.5) / size as f32 * 2.0 - 1.0;
        let y = ((i / size) as f32 + 0.5) / size as f32 * 2.0 - 1.0;
        let canopy = y < -0.05 && x * x / 0.85 + (y + 0.05).powi(2) / 0.75 < 1.0;
        let cord = (-0.05..0.5).contains(&y) && (x.abs() - (0.5 - y) * 1.55).abs() < 0.1;
        let man = x.abs() < 0.17 && (0.4..0.95).contains(&y);
        let c = if canopy { if (x * 2.6).abs().round() as i32 % 2 == 0 { 0xe63946 } else { 0xffffff } }
            else if man { 0x4c6340 } else if cord { 0x7a8792 } else { continue };
        px.copy_from_slice(&[(c >> 16) as u8, (c >> 8) as u8, c as u8, 255]);
    }
    out
}

/// How the game starts. The screenshot tool needs a window of a known size.
const FULL_SCREEN: bool = !cfg!(feature = "capture");

fn conf() -> Conf {
    let icon = miniquad::conf::Icon { small: icon(16), medium: icon(32), big: icon(64) };
    Conf { icon: Some(icon), fullscreen: FULL_SCREEN, window_title: "Drop Zone".into(), window_width: 1280, window_height: 720, high_dpi: true, sample_count: 4, ..Default::default() }
}

const MODES: [(Mode, &str, &str); 3] = [
    (Mode::Modern, "Modern", "Four kinds of parachutist, each with its own colour and speed"),
    (Mode::Classic, "Classic", "The original rules, with regular parachutists only"),
    (Mode::Blitz, "Blitz", "Score all you can in 90 seconds. Every hit you take costs points"),
];

struct Bit { x: f32, y: f32, vx: f32, vy: f32, g: f32, age: f32, life: f32, size: f32, grow: f32, colour: Color }
struct Note { text: String, x: f32, y: f32, age: f32, good: bool }

#[derive(Default)]
struct Effects { bits: Vec<Bit>, notes: Vec<Note>, shake: f32, recoil: f32, banner: Option<(String, f32)> }

impl Effects {
    fn burst(&mut self, x: f32, y: f32, n: usize, power: f32, colours: &[u32]) {
        for i in 0..n {
            let (a, v) = (rand::gen_range(0.0, std::f32::consts::TAU), rand::gen_range(0.15, 1.0) * power);
            self.bits.push(Bit { x, y, vx: a.cos() * v, vy: a.sin() * v - power * 0.2, g: 260.0, age: 0.0,
                life: rand::gen_range(0.35, 0.95), size: rand::gen_range(2.0, 5.5), grow: -2.0, colour: hex(colours[i % colours.len()]) });
        }
    }
    fn explode(&mut self, x: f32, y: f32, s: f32) {
        for i in 0..14 {
            let a = i as f32 * 0.449;
            let v = rand::gen_range(10.0, 60.0) * s;
            self.bits.push(Bit { x, y, vx: a.cos() * v, vy: a.sin() * v - 25.0, g: -30.0, age: rand::gen_range(-0.12, 0.0), life: rand::gen_range(0.7, 1.4),
                size: 9.0 * s, grow: 20.0 * s, colour: Color::new(0.16, 0.15, 0.17, 0.5) });
        }
        for (c, size, life) in [(0xff6a13, 20.0, 0.38), (0xffb02e, 14.0, 0.32), (0xfff4c2, 9.0, 0.22)] {
            for _ in 0..5 {
                self.bits.push(Bit { x: x + rand::gen_range(-10.0, 10.0) * s, y: y + rand::gen_range(-8.0, 8.0) * s, vx: 0.0, vy: 0.0, g: 0.0,
                    age: 0.0, life: life * rand::gen_range(0.8, 1.3), size: size * s, grow: 40.0 * s, colour: hex(c) });
            }
        }
        self.burst(x, y, (22.0 * s) as usize, 280.0 * s, &[0xffd166, 0xff7b00, 0x3b444b]);
        self.shake = self.shake.max(5.0 * s);
    }
    fn react(&mut self, e: &Event, snd: &Sounds) {
        match e {
            Event::Shot => { self.recoil = 1.0; snd.play(Fx::Shot) }
            Event::Points { n, x, y } => self.notes.push(Note { text: format!("{n:+}"), x: *x, y: *y, age: 0.0, good: *n > 0 }),
            Event::HeliDown { x, y } | Event::JetDown { x, y } => { self.explode(*x, *y, 1.2); snd.play(Fx::Boom) }
            Event::BombShot { x, y } => { self.explode(*x, *y, 1.5); snd.play(Fx::Boom) }
            Event::TrooperHit { x, y } => { self.burst(*x, *y, 12, 150.0, &[0xffd166, 0xffffff, 0x55693f]); snd.play(Fx::Hit) }
            Event::ChuteTorn { x, y } => { self.burst(*x, *y, 14, 120.0, &[0xffffff, 0xd8ccb0]); snd.play(Fx::Tear) }
            Event::Clank { x, y } => { self.burst(*x, *y, 8, 170.0, &[0xffe066]); snd.play(Fx::Clank) }
            Event::Splat { x } => { self.burst(*x, GROUND - 4.0, 16, 130.0, &[0xb79a6a, 0x8f7750]); snd.play(Fx::Thud) }
            Event::Landing { x } => { self.burst(*x, GROUND - 2.0, 7, 60.0, &[0xb79a6a]); snd.play(Fx::Thud) }
            Event::GunHit => { self.explode(PIVOT.0, PIVOT.1, 2.6); self.shake = 20.0; snd.play(Fx::BigBoom) }
            Event::JetWarning => { self.banner = Some(("Jets incoming".into(), 1.6)); snd.play(Fx::Siren) }
            Event::NewWave(n) => { self.banner = Some((format!("Wave {n}"), 1.8)); snd.play(Fx::Wave) }
            Event::AssaultStarted => { self.banner = Some(("They're storming the gun!".into(), 2.2)); snd.play(Fx::Alarm) }
            Event::Tick => snd.play(Fx::Tick),
            Event::Over(Ending::TimeUp) => snd.play(Fx::Win),
            Event::Over(_) => snd.play(Fx::Lose),
        }
    }
    fn update(&mut self, dt: f32) {
        for b in &mut self.bits {
            b.age += dt;
            if b.age < 0.0 { continue; }
            b.vy += b.g * dt; b.x += b.vx * dt; b.y += b.vy * dt;
            b.size = (b.size + b.grow * dt).max(0.0);
            if b.g > 0.0 && b.y > GROUND { b.y = GROUND; b.vy *= -0.3; b.vx *= 0.6; }
        }
        self.bits.retain(|b| b.age < b.life);
        for n in &mut self.notes { n.age += dt; n.y -= 34.0 * dt; }
        self.notes.retain(|n| n.age < 1.0);
        self.shake = (self.shake - self.shake * 5.0 * dt - dt).max(0.0);
        self.recoil = (self.recoil - dt * 9.0).max(0.0);
        if let Some((_, t)) = &mut self.banner { *t -= dt; if *t <= 0.0 { self.banner = None; } }
    }
    fn draw(&self, ui: &Ui) {
        for b in &self.bits {
            if b.age < 0.0 { continue; }
            draw_poly(b.x, b.y, 18, b.size, 0.0, fade(b.colour, b.colour.a * (1.0 - b.age / b.life)));
        }
        for n in &self.notes {
            let a = (2.0 - n.age * 2.0).min(1.0);
            ui.centre(&n.text, n.x + 1.5, n.y + 1.5, 22.0, Color::new(0.0, 0.0, 0.0, a * 0.6));
            ui.centre(&n.text, n.x, n.y, 22.0, fade(if n.good { hex(0xfff1a8) } else { hex(0xff8a80) }, a));
        }
    }
}

struct Ui { font: Option<Font>, scale: f32, sharp: f32 }
impl Ui {
    fn load() -> Self {
        // A font that comes with Windows; the built-in one is the fallback.
        let font = ["trebucbd.ttf", "verdanab.ttf", "arialbd.ttf"].iter()
            .filter_map(|f| std::fs::read(format!("C:\\Windows\\Fonts\\{f}")).ok())
            .find_map(|b| load_ttf_font_from_bytes(&b).ok());
        Ui { font, scale: 1.0, sharp: 0.0 }
    }
    /// Prepares every letter at every size used, before anything is drawn. Adding letters
    /// part-way through a frame makes text already drawn in that frame come out as blocks.
    fn set_scale(&mut self, scale: f32) {
        self.scale = scale;
        // Letters are made in steps of a quarter, because they are kept for as long as the
        // game runs and dragging the window edge goes through hundreds of sizes.
        let sharp = (scale * 4.0).ceil() / 4.0;
        if sharp == self.sharp { return; }
        self.sharp = sharp;
        let Some(f) = &self.font else { return };
        for size in Self::SIZES {
            let letters: Vec<char> = if size > 50.0 { Self::HUGE.chars().collect() } else { (' '..='~').collect() };
            f.populate_font_cache(&letters, (self.pixels(size) as f32 * miniquad::window::dpi_scale()).ceil() as u16);
        }
    }
    const SIZES: [f32; 7] = [18.0, 20.0, 22.0, 24.0, 28.0, 44.0, 76.0];
    /// The only letters the largest size is used for: the title and the final score.
    const HUGE: &'static str = "Drop Zone-0123456789";
    fn pixels(&self, size: f32) -> u16 { (size * self.sharp).round().clamp(6.0, 600.0) as u16 }
    fn text(&self, s: &str, x: f32, y: f32, size: f32, color: Color) {
        debug_assert!(Self::SIZES.contains(&size));
        debug_assert!(size < 50.0 || s.chars().all(|c| Self::HUGE.contains(c)));
        let px = self.pixels(size);
        draw_text_ex(s, x, y, TextParams { font: self.font.as_ref(), font_size: px, font_scale: size / px as f32, color, ..Default::default() });
    }
    fn width(&self, s: &str, size: f32) -> f32 {
        let px = self.pixels(size);
        measure_text(s, self.font.as_ref(), px, size / px as f32).width
    }
    fn centre(&self, s: &str, x: f32, y: f32, size: f32, c: Color) { self.text(s, x - self.width(s, size) / 2.0, y, size, c); }
    fn right(&self, s: &str, x: f32, y: f32, size: f32, c: Color) { self.text(s, x - self.width(s, size), y, size, c); }
}

fn panel(x: f32, y: f32, w: f32, h: f32, r: f32, c: Color) {
    draw_rectangle(x + r, y, w - 2.0 * r, h, c);
    draw_rectangle(x, y + r, r, h - 2.0 * r, c);
    draw_rectangle(x + w - r, y + r, r, h - 2.0 * r, c);
    for (cx, cy, a) in [(x + r, y + r, 180.0), (x + w - r, y + r, 270.0), (x + w - r, y + h - r, 0.0), (x + r, y + h - r, 90.0)] {
        Pen::at(cx, cy).arc(0.0, 0.0, r, r, a, a + 90.0, c);
    }
}

struct Scores([i32; 3]);
impl Scores {
    fn path() -> Option<std::path::PathBuf> {
        let dir = std::env::var_os("DROPZONE_DATA").or_else(|| std::env::var_os("LOCALAPPDATA").map(|d| std::path::Path::new(&d).join("DropZone").into()))?;
        std::fs::create_dir_all(&dir).ok()?;
        Some(std::path::Path::new(&dir).join("scores.txt"))
    }
    fn load() -> Self {
        let text = Self::path().and_then(|p| std::fs::read_to_string(p).ok()).unwrap_or_default();
        let mut s = [0; 3];
        for (slot, v) in s.iter_mut().zip(text.split_whitespace()) { *slot = v.parse().unwrap_or(0); }
        Scores(s)
    }
    fn offer(&mut self, mode: usize, score: i32) -> bool {
        if score <= self.0[mode] { return false; }
        self.0[mode] = score;
        if let Some(p) = Self::path() { let _ = std::fs::write(p, format!("{} {} {}", self.0[0], self.0[1], self.0[2])); }
        true
    }
}

#[derive(PartialEq, Clone, Copy)]
enum Screen { Menu, Playing, Paused, Over }

struct App {
    ui: Ui, snd: Sounds, scores: Scores, scenes: Vec<Scenery>, screen: Screen, mode: usize, place: usize, row: usize,
    game: Game, fx: Effects, clock: f32, slack: f32, over_for: f32, record: bool, mouse_aim: bool, last_mouse: Vec2, full: bool, armed: bool, window: (f32, f32),
}

impl App {
    async fn new() -> Self {
        App {
            ui: Ui::load(), snd: Sounds::load().await, scores: Scores::load(), scenes: Place::ALL.iter().map(|&p| Scenery::new(p)).collect(),
            screen: Screen::Menu, mode: 0, place: 0, row: 0, game: Self::parade(), fx: Effects::default(), clock: 0.0, slack: 0.0,
            over_for: 0.0, record: false, mouse_aim: false, last_mouse: Vec2::ZERO, full: FULL_SCREEN, armed: false, window: (W, H),
        }
    }
    /// Helicopters that fly behind the menu.
    fn parade() -> Game { let mut g = Game::new(Mode::Modern, 77); g.events.clear(); g }

    fn start(&mut self) {
        self.game = Game::new(MODES[self.mode].0, (miniquad::date::now() * 1000.0) as u64);
        if self.game.mode == Mode::Blitz { self.game.events = vec![]; self.fx.banner = None; }
        self.fx = Effects::default();
        self.screen = Screen::Playing;
        self.slack = 0.0;
        self.mouse_aim = false;
        self.armed = false;
    }
    fn to_menu(&mut self) { self.screen = Screen::Menu; self.game = Self::parade(); self.fx = Effects::default(); }

    /// Screen scale, and the mouse in world coordinates.
    fn view(&mut self) -> Vec2 {
        let (sw, sh) = (screen_width(), screen_height());
        self.ui.set_scale((sw / W).min(sh / H).max(0.05));
        let m = Vec2::from(mouse_position());
        vec2((m.x - sw / 2.0) / self.ui.scale + W / 2.0, (m.y - sh / 2.0) / self.ui.scale + H / 2.0)
    }

    fn update(&mut self, mouse: Vec2, dt: f32) {
        self.clock += dt;
        if is_key_pressed(KeyCode::M) { self.snd.muted = !self.snd.muted; }
        if is_key_pressed(KeyCode::F) || is_key_pressed(KeyCode::F11) { self.toggle_full(); }
        match self.screen {
            Screen::Menu => self.menu_input(mouse, dt),
            Screen::Playing => {
                if is_key_pressed(KeyCode::Escape) || is_key_pressed(KeyCode::P) { self.screen = Screen::Paused; }
                let input = self.play_input(mouse);
                self.advance(input, dt);
                if self.game.over.is_some() {
                    self.screen = Screen::Over;
                    self.over_for = 0.0;
                    self.record = self.scores.offer(self.mode, self.game.score);
                }
            }
            Screen::Paused => {
                if is_key_pressed(KeyCode::Escape) || is_key_pressed(KeyCode::P) || is_key_pressed(KeyCode::Enter) { self.screen = Screen::Playing; }
                if is_key_pressed(KeyCode::Q) { self.to_menu(); }
            }
            Screen::Over => {
                self.over_for += dt;
                self.fx.update(dt);
                // A short wait, so a held fire key doesn't skip the result.
                if self.over_for > 0.9 {
                    if is_key_pressed(KeyCode::Enter) { self.start(); }
                    else if is_key_pressed(KeyCode::Escape) || is_key_pressed(KeyCode::Q) { self.to_menu(); }
                }
            }
        }
        show_mouse(self.screen != Screen::Playing);
    }

    fn toggle_full(&mut self) {
        self.full = !self.full;
        if self.full { self.window = (screen_width(), screen_height()); }
        set_fullscreen(self.full);
        // The library leaves the window as big as the screen, so put its old size back.
        if !self.full { request_new_screen_size(self.window.0, self.window.1); }
    }

    fn play_input(&mut self, mouse: Vec2) -> Input {
        let down = |a, b| is_key_down(a) || is_key_down(b);
        let turn = down(KeyCode::Right, KeyCode::D) as i32 as f32 - down(KeyCode::Left, KeyCode::A) as i32 as f32;
        if (mouse - self.last_mouse).length() > 3.0 { if self.last_mouse != Vec2::ZERO { self.mouse_aim = true; } self.last_mouse = mouse; }
        if turn != 0.0 { self.mouse_aim = false; self.last_mouse = mouse; }
        let aim = self.mouse_aim.then(|| (mouse.x - PIVOT.0).atan2((PIVOT.1 - mouse.y).max(1.0)).to_degrees());
        let trigger = is_key_down(KeyCode::Space) || is_key_down(KeyCode::Up) || is_mouse_button_down(MouseButton::Left);
        // The press that started the game must be let go before the gun will fire.
        self.armed |= !trigger;
        Input { turn, aim, fire: trigger && self.armed }
    }

    fn advance(&mut self, input: Input, dt: f32) {
        self.slack += dt;
        while self.slack >= STEP { self.slack -= STEP; self.game.step(input); }
        for e in std::mem::take(&mut self.game.events) { self.fx.react(&e, &self.snd); }
        self.fx.update(dt);
    }

    const MODE_Y: f32 = 236.0;
    const PLACE_Y: f32 = 396.0;
    fn card(i: usize, y: f32) -> Rect { Rect::new(295.0 + i as f32 * 235.0, y, 220.0, 84.0) }
    const START: Rect = Rect { x: 530.0, y: 536.0, w: 220.0, h: 56.0 };

    fn menu_input(&mut self, mouse: Vec2, dt: f32) {
        // Keep a few helicopters and parachutists drifting by.
        self.slack += dt;
        while self.slack >= STEP { self.slack -= STEP; self.game.step(Input::default()); }
        self.game.events.clear(); self.game.landed.clear(); self.game.bombs.clear();
        if self.game.over.is_some() || self.game.wave > 1 { self.game = Self::parade(); }
        self.game.score = 0;

        let was = (self.mode, self.place, self.row);
        if is_key_pressed(KeyCode::Up) || is_key_pressed(KeyCode::Down) { self.row = 1 - self.row; }
        let go = is_key_pressed(KeyCode::Right) as usize + 2 * is_key_pressed(KeyCode::Left) as usize;
        let slot = if self.row == 0 { &mut self.mode } else { &mut self.place };
        *slot = (*slot + go) % 3;
        let mut begin = is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::Space);
        if is_mouse_button_pressed(MouseButton::Left) {
            for i in 0..3 {
                if Self::card(i, Self::MODE_Y).contains(mouse) { self.mode = i; self.row = 0; }
                if Self::card(i, Self::PLACE_Y).contains(mouse) { self.place = i; self.row = 1; }
            }
            begin |= Self::START.contains(mouse);
        }
        if was != (self.mode, self.place, self.row) { self.snd.play(Fx::Click); }
        if begin { self.start(); }
        if is_key_pressed(KeyCode::Escape) { miniquad::window::quit(); }
    }

    fn draw(&self, mouse: Vec2) {
        clear_background(BLACK);
        let k = self.ui.scale;
        let zoom = vec2(2.0 * k / screen_width(), 2.0 * k / screen_height());
        let camera = |dx: f32, dy: f32| set_camera(&Camera2D { target: vec2(W / 2.0 + dx, H / 2.0 + dy), zoom, ..Default::default() });
        let s = if self.screen == Screen::Paused { 0.0 } else { self.fx.shake };
        camera((self.clock * 71.0).sin() * s, (self.clock * 89.0).cos() * s);
        world(&self.game, &self.scenes[self.place], self.clock, self.fx.recoil);
        self.fx.draw(&self.ui);
        camera(0.0, 0.0);
        match self.screen {
            Screen::Menu => self.menu(mouse),
            Screen::Playing => {
                self.hud();
                if self.mouse_aim {
                    draw_circle_lines(mouse.x, mouse.y, 11.0, 2.0, WHITE);
                    for (dx, dy) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
                        draw_line(mouse.x + dx * 6.0, mouse.y + dy * 6.0, mouse.x + dx * 16.0, mouse.y + dy * 16.0, 2.0, WHITE);
                    }
                }
            }
            Screen::Paused => { self.hud(); self.paused() }
            Screen::Over => { self.hud(); if self.over_for > 0.9 { self.result() } }
        }
        // Cover anything outside the 16:9 picture.
        for r in [(-4000.0, -4000.0, 4000.0, 9000.0), (W, -4000.0, 4000.0, 9000.0), (-4000.0, -4000.0, 9000.0, 4000.0), (-4000.0, H, 9000.0, 4000.0)] {
            draw_rectangle(r.0, r.1, r.2, r.3, BLACK);
        }
    }

    fn hud(&self) {
        let (g, ui) = (&self.game, &self.ui);
        let back = Color::new(0.05, 0.08, 0.12, 0.72);
        panel(18.0, 14.0, 190.0, 40.0, 8.0, back);
        ui.text(&format!("Score {}", g.score), 34.0, 42.0, 24.0, WHITE);
        panel(W - 208.0, 14.0, 190.0, 40.0, 8.0, back);
        ui.right(&format!("Best {}", self.scores.0[self.mode]), W - 34.0, 42.0, 24.0, WHITE);
        panel(W / 2.0 - 80.0, 14.0, 160.0, 40.0, 8.0, back);
        if g.mode == Mode::Blitz {
            let left = g.time_left().ceil() as i32;
            let c = if left <= 10 { hex(0xff8a80) } else { WHITE };
            ui.centre(&format!("{}:{:02}", left / 60, left % 60), W / 2.0, 43.0, 28.0, c);
        } else { ui.centre(&format!("Wave {}", g.wave), W / 2.0, 42.0, 24.0, WHITE); }
        // How many have landed on each side; four storm the gun.
        for side in [-1.0f32, 1.0] {
            let n = if g.assault.as_ref().is_some_and(|a| a.side == side) { 4 } else { g.landed_on(side) };
            for i in 0..4 {
                let x = PIVOT.0 + side * (112.0 + i as f32 * 20.0);
                draw_circle(x, 694.0, 7.5, Color::new(0.0, 0.0, 0.0, 0.5));
                draw_circle(x, 694.0, 5.5, if i < n { hex(if n >= 3 { 0xff5a4f } else { 0xffd166 }) } else { Color::new(1.0, 1.0, 1.0, 0.22) });
            }
        }
        if self.snd.muted { ui.text("Muted", 34.0, 76.0, 18.0, WHITE); }
        if let Some((text, t)) = &self.fx.banner {
            let a = (t * 3.0).min(1.0);
            ui.centre(text, W / 2.0 + 2.0, 292.0, 44.0, Color::new(0.0, 0.0, 0.0, a * 0.55));
            ui.centre(text, W / 2.0, 290.0, 44.0, fade(WHITE, a));
        }
    }

    fn menu(&self, mouse: Vec2) {
        let ui = &self.ui;
        let soft = Color::new(1.0, 1.0, 1.0, 0.82);
        panel(265.0, 44.0, 750.0, 632.0, 18.0, Color::new(0.04, 0.07, 0.11, 0.84));
        ui.centre("Drop Zone", W / 2.0, 128.0, 76.0, WHITE);
        ui.centre("One gun. Don't let four of them land on the same side.", W / 2.0, 164.0, 20.0, soft);
        let rows = [("Game", Self::MODE_Y, self.mode), ("Landscape", Self::PLACE_Y, self.place)];
        for (r, (title, y, chosen)) in rows.into_iter().enumerate() {
            ui.text(title, 295.0, y - 14.0, 20.0, if self.row == r { hex(0xffd166) } else { soft });
            for i in 0..3 {
                let c = Self::card(i, y);
                let on = i == chosen;
                if on { panel(c.x - 3.0, c.y - 3.0, c.w + 6.0, c.h + 6.0, 13.0, if self.row == r { hex(0xffd166) } else { WHITE }); }
                let base = if on { hex(0x2b5876) } else if c.contains(mouse) { hex(0x2c3a47) } else { hex(0x1d2832) };
                panel(c.x, c.y, c.w, c.h, 10.0, base);
                if r == 0 {
                    ui.centre(MODES[i].1, c.x + c.w / 2.0, c.y + 40.0, 28.0, WHITE);
                    ui.centre(&format!("Best {}", self.scores.0[i]), c.x + c.w / 2.0, c.y + 66.0, 18.0, soft);
                } else {
                    let sw = Place::ALL[i].swatch();
                    let p = Pen::at(c.x + 12.0, c.y + 12.0);
                    p.poly(&[(0.0, 0.0), (74.0, 0.0), (74.0, 60.0), (0.0, 60.0)], sw[0]);
                    let flat = if Place::ALL[i] == Place::Desert { 10.0 } else { 0.0 };
                    p.poly(&[(flat * 0.6, 46.0), (24.0 - flat, 16.0), (24.0 + flat, 16.0), (46.0 - flat * 0.6, 46.0)], sw[1]);
                    p.poly(&[(30.0 + flat, 46.0), (52.0 - flat * 0.7, 26.0), (52.0 + flat * 0.7, 26.0), (74.0 - flat, 46.0)], mix(sw[1], sw[2], 0.3));
                    p.poly(&[(0.0, 44.0), (74.0, 44.0), (74.0, 60.0), (0.0, 60.0)], sw[2]);
                    ui.text(Place::ALL[i].name(), c.x + 98.0, c.y + 49.0, 22.0, WHITE);
                }
            }
        }
        ui.centre(MODES[self.mode].2, W / 2.0, Self::MODE_Y + 116.0, 20.0, WHITE);
        let s = Self::START;
        panel(s.x, s.y, s.w, s.h, 12.0, if s.contains(mouse) { hex(0xffdf8e) } else { hex(0xffd166) });
        ui.centre("Start", W / 2.0, s.y + 38.0, 28.0, hex(0x1d2832));
        ui.centre("Aim: Left and Right, or the mouse     Fire: Space, or click", W / 2.0, 626.0, 18.0, soft);
        ui.centre("P pause     M sound     F full screen or window     Esc quit", W / 2.0, 654.0, 18.0, soft);
    }

    fn veil(&self, title: &str) {
        draw_rectangle(-40.0, -40.0, W + 80.0, H + 80.0, Color::new(0.0, 0.0, 0.0, 0.35));
        panel(390.0, 180.0, 500.0, 340.0, 18.0, Color::new(0.04, 0.07, 0.11, 0.92));
        self.ui.centre(title, W / 2.0, 246.0, 44.0, WHITE);
    }
    fn paused(&self) {
        self.veil("Paused");
        self.ui.centre("P or Enter to carry on", W / 2.0, 340.0, 24.0, WHITE);
        self.ui.centre("Q to go back to the main screen", W / 2.0, 384.0, 24.0, WHITE);
    }
    fn result(&self) {
        let (g, ui) = (&self.game, &self.ui);
        self.veil(match g.over { Some(Ending::TimeUp) => "Time's up", Some(Ending::Overrun) => "Your gun was stormed", _ => "Your gun was bombed" });
        ui.centre(&g.score.to_string(), W / 2.0, 336.0, 76.0, hex(0xffd166));
        ui.centre(&if self.record { "New best score!".to_string() } else { format!("Best {}", self.scores.0[self.mode]) }, W / 2.0, 372.0, 24.0, WHITE);
        let accuracy = if g.fired == 0 { 0 } else { (g.hits * 100 / g.fired).min(100) };
        let line = if g.mode == Mode::Blitz { format!("{} shots, {accuracy}% on target", g.fired) } else { format!("Wave {}, {} shots, {accuracy}% on target", g.wave, g.fired) };
        ui.centre(&line, W / 2.0, 412.0, 20.0, WHITE);
        ui.centre("Enter to play again     Esc for the main screen", W / 2.0, 474.0, 20.0, WHITE);
    }
}

#[macroquad::main(conf)]
async fn main() {
    rand::srand((miniquad::date::now() * 1000.0) as u64);
    let mut app = App::new().await;
    #[cfg(feature = "capture")]
    { capture(&mut app).await; return; }
    #[allow(unreachable_code)]
    loop {
        let mouse = app.view();
        app.update(mouse, get_frame_time().min(0.05));
        app.draw(mouse);
        next_frame().await
    }
}

#[cfg(feature = "capture")]
fn snap(path: &str) {
    let mut image = get_screen_data();
    for p in image.bytes.chunks_mut(4) { p[3] = 255; }
    image.export_png(path);
}

/// Developer tool: saves pictures of each screen, with the computer playing.
#[cfg(feature = "capture")]
async fn capture(app: &mut App) {
    println!("sounds loaded: {}", app.snd.loaded());
    app.snd.muted = true;
    std::fs::create_dir_all("shots").unwrap();
    let off = vec2(-99.0, -99.0);
    // Mode, landscape, starting wave, seconds of play, whether the bot plays.
    let runs = [("mountain", 0, 0, 5, 9.0, true), ("desert", 0, 1, 8, 7.5, true), ("alpine", 0, 2, 5, 12.0, true),
        ("blitz", 2, 1, 1, 15.5, true), ("assault", 1, 2, 4, 0.0, false), ("jets", 0, 0, 9, 0.0, false)];
    for p in 0..3 {
        app.place = p; app.row = p % 2; app.mode = p;
        for _ in 0..500 { app.game.step(Input::default()); }
        for f in 0..3 { app.view(); app.draw(off); if f == 2 { snap(&format!("shots/menu{p}.png")); } next_frame().await; }
        app.game = App::parade();
    }
    for (name, mode, place, wave, secs, play) in runs {
        app.mode = mode; app.place = place; app.start();
        app.game = Game::new(MODES[mode].0, 4242);
        app.game.wave = wave;
        let dt = 1.0 / 60.0;
        let mut t = 0.0;
        loop {
            let i = if play { bot(&app.game) } else { Input::default() };
            app.clock += dt; app.advance(i, dt); t += dt;
            let g = &app.game;
            let ready = match name {
                "assault" => g.assault.as_ref().is_some_and(|a| a.men[2].y < GROUND - 26.0 && a.men[3].y < GROUND - 10.0),
                "jets" => !g.bombs.is_empty() && g.bombs[0].y > 260.0,
                _ => t >= secs,
            };
            if name == "jets" { app.game.landed.clear(); }
            if ready || t > 90.0 { break; }
        }
        app.view(); app.draw(off);
        snap(&format!("shots/{name}.png"));
        next_frame().await;
    }
    while app.game.over.is_none() { app.advance(Input::default(), 0.016); }
    app.screen = Screen::Over; app.over_for = 1.0;
    app.view(); app.draw(off); snap("shots/over.png"); next_frame().await;
    let t = std::time::Instant::now();
    app.screen = Screen::Playing;
    for _ in 0..300 { app.draw(off); }
    println!("average draw cost: {:.2} ms", t.elapsed().as_secs_f32() / 300.0 * 1000.0);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn best_scores_are_kept_between_games() {
        let dir = std::env::temp_dir().join(format!("dropzone-test-{}", std::process::id()));
        std::env::set_var("DROPZONE_DATA", &dir);
        let mut s = Scores::load();
        assert_eq!(s.0, [0; 3]);
        assert!(!s.offer(2, -40));
        assert!(s.offer(1, 120) && !s.offer(1, 90));
        assert_eq!(Scores::load().0, [0, 120, 0]);
        std::fs::remove_file(dir.join("scores.txt")).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }
}
