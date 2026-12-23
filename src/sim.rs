//! Game rules only: no drawing, no sound. World is 1280 x 720, y grows downward.

pub const W: f32 = 1280.0;
pub const H: f32 = 720.0;
pub const GROUND: f32 = 664.0;
pub const PIVOT: (f32, f32) = (640.0, 600.0);
pub const BARREL: f32 = 56.0;
pub const BUNKER_HALF: f32 = 66.0;
pub const ROOF: f32 = 612.0;
pub const MAX_ANGLE: f32 = 84.0;
pub const BLITZ_SECONDS: f32 = 90.0;
pub const STEP: f32 = 1.0 / 120.0;

const SHOT_COST: i32 = 1;
const HELI_POINTS: i32 = 10;
const JET_POINTS: i32 = 25;
const BOMB_POINTS: i32 = 30;
pub const BLITZ_LANDING: i32 = 10;
pub const BLITZ_BOMB: i32 = 50;
pub const BLITZ_OVERRUN: i32 = 100;
const BLAST: f32 = 62.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode { Modern, Classic, Blitz }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind { Regular, Diver, Drifter, Heavy }

impl Kind {
    pub fn points(self) -> i32 {
        match self { Kind::Regular => 5, Kind::Diver | Kind::Drifter => 10, Kind::Heavy => 20 }
    }
    fn chute_speed(self) -> f32 {
        match self { Kind::Regular => 62.0, Kind::Diver => 135.0, Kind::Drifter => 44.0, Kind::Heavy => 56.0 }
    }
    pub fn size(self) -> f32 { if self == Kind::Heavy { 1.2 } else { 1.0 } }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fall { Free, Chute, Doomed }

#[derive(Clone, Debug)]
pub struct Trooper {
    pub x: f32, pub y: f32, pub vy: f32, pub kind: Kind, pub fall: Fall, pub hp: i32,
    pub open: f32, pub base_x: f32, pub age: f32, open_y: f32,
}
#[derive(Clone, Debug)]
pub struct Landed { pub x: f32, pub kind: Kind }
#[derive(Clone, Debug)]
pub struct Heli { pub x: f32, pub y: f32, pub vx: f32, drops: Vec<f32> }
#[derive(Clone, Debug)]
pub struct Jet { pub x: f32, pub y: f32, pub vx: f32, drops: Vec<f32> }
#[derive(Clone, Debug)]
pub struct Bomb { pub x: f32, pub y: f32, pub vx: f32, pub vy: f32, g: f32 }
#[derive(Clone, Debug)]
pub struct Bullet { pub x: f32, pub y: f32, pub vx: f32, pub vy: f32 }
#[derive(Clone, Debug)]
pub struct Climber { pub x: f32, pub y: f32, pub kind: Kind, pub moving: bool, leg: usize }
#[derive(Clone, Debug)]
pub struct Assault { pub side: f32, pub men: Vec<Climber> }

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Phase { Helis { left: u32, timer: f32 }, Clearing, Warning(f32), Jets { left: u32, timer: f32 }, JetsLeaving, Rest(f32) }

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Ending { Bombed, Overrun, TimeUp }

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Shot, Points { n: i32, x: f32, y: f32 }, HeliDown { x: f32, y: f32 }, JetDown { x: f32, y: f32 },
    BombShot { x: f32, y: f32 }, TrooperHit { x: f32, y: f32 }, ChuteTorn { x: f32, y: f32 },
    Clank { x: f32, y: f32 }, Splat { x: f32 }, Landing { x: f32 }, GunHit, JetWarning, NewWave(u32),
    AssaultStarted, Tick, Over(Ending),
}

#[derive(Clone, Copy, Default)]
pub struct Input { pub turn: f32, pub aim: Option<f32>, pub fire: bool }

pub struct Game {
    pub mode: Mode, pub score: i32, pub wave: u32, pub time: f32, pub angle: f32, turn_speed: f32,
    pub cooldown: f32, pub stun: f32, pub phase: Phase, pub over: Option<Ending>,
    pub helis: Vec<Heli>, pub jets: Vec<Jet>, pub bombs: Vec<Bomb>, pub bullets: Vec<Bullet>,
    pub air: Vec<Trooper>, pub landed: Vec<Landed>, pub assault: Option<Assault>,
    pub events: Vec<Event>, pub fired: u32, pub hits: u32,
    next_jet: f32, jet_due: f32, rng: u64,
}

impl Game {
    pub fn new(mode: Mode, seed: u64) -> Self {
        Game {
            mode, score: 0, wave: 1, time: 0.0, angle: 0.0, turn_speed: 0.0, cooldown: 0.0, stun: 0.0,
            phase: Phase::Helis { left: 7, timer: 1.0 }, over: None, helis: vec![], jets: vec![], bombs: vec![],
            bullets: vec![], air: vec![], landed: vec![], assault: None, events: vec![Event::NewWave(1)],
            fired: 0, hits: 0, next_jet: 14.0, jet_due: 0.0, rng: seed | 1,
        }
    }

    fn rand(&mut self) -> f32 {
        self.rng ^= self.rng << 13; self.rng ^= self.rng >> 7; self.rng ^= self.rng << 17;
        (self.rng >> 40) as f32 / (1u64 << 24) as f32
    }
    fn range(&mut self, a: f32, b: f32) -> f32 { a + (b - a) * self.rand() }

    pub fn time_left(&self) -> f32 { (BLITZ_SECONDS - self.time).max(0.0) }
    pub fn landed_on(&self, side: f32) -> usize { self.landed.iter().filter(|l| (l.x - PIVOT.0) * side > 0.0).count() }
    /// How hard the game is right now, counted in waves. Blitz ramps up with time.
    fn level(&self) -> f32 { if self.mode == Mode::Blitz { 4.0 + self.time / 15.0 } else { self.wave as f32 } }

    fn award(&mut self, n: i32, x: f32, y: f32) {
        self.score += n;
        self.events.push(Event::Points { n, x, y });
    }

    pub fn step(&mut self, input: Input) {
        if self.over.is_some() { return; }
        let dt = STEP;
        let before = self.time_left();
        self.time += dt;
        self.stun = (self.stun - dt).max(0.0);
        self.cooldown = (self.cooldown - dt).max(0.0);
        self.gun(input, dt);
        self.spawn(dt);
        self.move_aircraft(dt);
        self.move_bombs(dt);
        self.move_troopers(dt);
        self.move_bullets(dt);
        self.move_assault(dt);
        if self.mode == Mode::Blitz && self.over.is_none() {
            let now = self.time_left();
            if now <= 0.0 { self.finish(Ending::TimeUp) }
            else if now < 10.0 && now.ceil() < before.ceil() { self.events.push(Event::Tick) }
        }
    }

    fn finish(&mut self, e: Ending) {
        if self.over.is_none() { self.over = Some(e); self.events.push(Event::Over(e)); }
    }

    fn gun(&mut self, input: Input, dt: f32) {
        if self.stun > 0.0 { return; }
        if input.turn != 0.0 {
            // Starts slow for fine aiming, then speeds up while the key is held.
            let speed = self.turn_speed.abs().max(55.0);
            let speed = if self.turn_speed * input.turn < 0.0 { 55.0 } else { (speed + 520.0 * dt).min(175.0) };
            self.turn_speed = speed * input.turn.signum();
            self.angle += self.turn_speed * dt;
        } else {
            self.turn_speed = 0.0;
            if let Some(a) = input.aim {
                let max = 420.0 * dt;
                self.angle += (a - self.angle).clamp(-max, max);
            }
        }
        self.angle = self.angle.clamp(-MAX_ANGLE, MAX_ANGLE);
        if input.fire && self.cooldown <= 0.0 {
            self.cooldown = 0.13;
            let (s, c) = self.angle.to_radians().sin_cos();
            self.bullets.push(Bullet { x: PIVOT.0 + s * BARREL, y: PIVOT.1 - c * BARREL, vx: s * 900.0, vy: -c * 900.0 });
            self.fired += 1;
            self.score -= SHOT_COST;
            // Blitz may go below zero, so wild shooting always costs something.
            if self.mode != Mode::Blitz { self.score = self.score.max(0); }
            self.events.push(Event::Shot);
        }
    }

    fn drop_x(&mut self) -> f32 {
        // Never above the bunker, even for a drifter at full sway.
        let x = self.range(50.0, W / 2.0 - 130.0);
        if self.rand() < 0.5 { x } else { W - x }
    }

    fn add_heli(&mut self) {
        let lvl = self.level();
        let dir = if self.rand() < 0.5 { 1.0 } else { -1.0 };
        let most = if lvl < 3.0 { 2.0 } else { 3.0 };
        let n = self.range(0.35, most + 0.4).round() as usize;
        let drops = (0..n).map(|_| self.drop_x()).collect();
        let y = [92.0, 138.0, 184.0][(self.rand() * 2.999) as usize];
        let speed = (130.0 + lvl * 9.0).min(250.0) * self.range(0.9, 1.15);
        self.helis.push(Heli { x: if dir > 0.0 { -70.0 } else { W + 70.0 }, y, vx: dir * speed, drops });
    }

    fn add_jet(&mut self) {
        let lvl = self.level();
        let dir = if self.rand() < 0.5 { 1.0 } else { -1.0 };
        let n = 1 + ((lvl - 1.0) / 3.0).min(2.0) as usize;
        let drops = (0..n).map(|i| {
            let x = 170.0 + i as f32 * 150.0 + self.range(0.0, 60.0);
            if dir > 0.0 { x } else { W - x }
        }).collect();
        let y = self.range(76.0, 120.0);
        self.jets.push(Jet { x: if dir > 0.0 { -90.0 } else { W + 90.0 }, y, vx: dir * (360.0 + lvl * 12.0).min(520.0), drops });
    }

    fn spawn(&mut self, dt: f32) {
        let lvl = self.level();
        if self.mode == Mode::Blitz {
            if let Phase::Helis { timer, .. } = self.phase {
                let mut t = timer - dt;
                if t <= 0.0 { self.add_heli(); t = (1.5 - lvl * 0.07).max(0.65) * self.range(0.7, 1.3); }
                self.phase = Phase::Helis { left: 1, timer: t };
            }
            if self.jet_due > 0.0 {
                self.jet_due -= dt;
                if self.jet_due <= 0.0 { self.add_jet(); }
            } else if self.time >= self.next_jet {
                self.next_jet = self.time + 13.0;
                self.jet_due = 1.3;
                self.events.push(Event::JetWarning);
            }
            return;
        }
        if self.assault.is_some() { return; }
        self.phase = match self.phase {
            Phase::Helis { left: 0, .. } => Phase::Clearing,
            Phase::Helis { left, timer } if timer <= 0.0 => {
                self.add_heli();
                let gap = (2.1 - lvl * 0.13).max(0.75) * self.range(0.7, 1.3);
                Phase::Helis { left: left - 1, timer: gap }
            }
            Phase::Helis { left, timer } => Phase::Helis { left, timer: timer - dt },
            Phase::Clearing if self.helis.is_empty() => { self.events.push(Event::JetWarning); Phase::Warning(1.6) }
            Phase::Clearing => Phase::Clearing,
            Phase::Warning(t) if t <= 0.0 => Phase::Jets { left: (1 + self.wave / 3).min(4), timer: 0.0 },
            Phase::Warning(t) => Phase::Warning(t - dt),
            Phase::Jets { left: 0, .. } => Phase::JetsLeaving,
            Phase::Jets { left, timer } if timer <= 0.0 => { self.add_jet(); Phase::Jets { left: left - 1, timer: 2.4 } }
            Phase::Jets { left, timer } => Phase::Jets { left, timer: timer - dt },
            Phase::JetsLeaving if self.jets.is_empty() && self.bombs.is_empty() => Phase::Rest(1.5),
            Phase::JetsLeaving => Phase::JetsLeaving,
            Phase::Rest(t) if t <= 0.0 => {
                self.wave += 1;
                self.events.push(Event::NewWave(self.wave));
                Phase::Helis { left: (5 + self.wave * 2).min(22), timer: 1.0 }
            }
            Phase::Rest(t) => Phase::Rest(t - dt),
        };
    }

    fn pick_kind(&mut self) -> Kind {
        if self.mode == Mode::Classic { return Kind::Regular; }
        let lvl = self.level();
        let r = self.rand();
        if lvl >= 4.0 && r < 0.12 { Kind::Heavy }
        else if lvl >= 3.0 && r < 0.32 { Kind::Drifter }
        else if lvl >= 2.0 && r < 0.55 { Kind::Diver }
        else { Kind::Regular }
    }

    fn move_aircraft(&mut self, dt: f32) {
        let mut out = vec![];
        for h in &mut self.helis {
            let old = h.x;
            h.x += h.vx * dt;
            let (a, b) = (old.min(h.x), old.max(h.x));
            let y = h.y;
            h.drops.retain(|&d| { let hit = d >= a && d < b; if hit { out.push((d, y)); } !hit });
        }
        self.helis.retain(|h| h.x > -90.0 && h.x < W + 90.0);
        for (x, y) in out {
            let kind = self.pick_kind();
            let open_y = y + if kind == Kind::Diver { self.range(170.0, 260.0) } else { self.range(55.0, 150.0) };
            self.air.push(Trooper { x, y: y + 34.0, vy: 30.0, kind, fall: Fall::Free, hp: if kind == Kind::Heavy { 2 } else { 1 },
                open: 0.0, base_x: x, age: 0.0, open_y });
        }
        let g = 130.0 + self.level().min(12.0) * 11.0;
        for j in &mut self.jets {
            let old = j.x;
            j.x += j.vx * dt;
            let (a, b) = (old.min(j.x), old.max(j.x));
            let y = j.y + 14.0;
            let bombs = &mut self.bombs;
            j.drops.retain(|&d| {
                let hit = d >= a && d < b;
                if hit {
                    // Chosen so the bomb comes down exactly on the gun.
                    let t = (2.0 * (PIVOT.1 - y) / g).sqrt();
                    bombs.push(Bomb { x: d, y, vx: (PIVOT.0 - d) / t, vy: 0.0, g });
                }
                !hit
            });
        }
        self.jets.retain(|j| j.x > -110.0 && j.x < W + 110.0);
    }

    fn move_bombs(&mut self, dt: f32) {
        let mut hit = false;
        self.bombs.retain_mut(|b| {
            b.vy += b.g * dt; b.x += b.vx * dt; b.y += b.vy * dt;
            let strike = b.y >= PIVOT.1 - 12.0;
            hit |= strike;
            !strike
        });
        if hit {
            self.events.push(Event::GunHit);
            if self.mode == Mode::Blitz { self.award(-BLITZ_BOMB, PIVOT.0, 520.0); self.stun = 1.5; }
            else { self.finish(Ending::Bombed); }
        }
    }

    fn move_troopers(&mut self, dt: f32) {
        let mut i = 0;
        while i < self.air.len() {
            let t = &mut self.air[i];
            t.age += dt;
            match t.fall {
                Fall::Free => {
                    t.vy = (t.vy + 220.0 * dt).min(230.0);
                    if t.y >= t.open_y { t.fall = Fall::Chute; t.age = 0.0; }
                }
                Fall::Chute => {
                    t.open = (t.open + dt * 3.5).min(1.0);
                    let goal = t.kind.chute_speed();
                    t.vy += (goal - t.vy) * (6.0 * dt).min(1.0);
                    if t.kind == Kind::Drifter { t.x = t.base_x + (t.age * 1.3).sin() * 44.0; }
                }
                Fall::Doomed => t.vy = (t.vy + 420.0 * dt).min(520.0),
            }
            t.y += t.vy * dt;
            if t.y < GROUND { i += 1; continue; }
            let t = self.air.swap_remove(i);
            if t.fall == Fall::Doomed {
                self.events.push(Event::Splat { x: t.x });
                let mut squashed = vec![];
                self.landed.retain(|l| { let hit = (l.x - t.x).abs() < 15.0; if hit { squashed.push(l.clone()); } !hit });
                for l in squashed { self.hits += 1; self.award(l.kind.points(), l.x, GROUND - 40.0); }
            } else {
                self.landed.push(Landed { x: t.x, kind: t.kind });
                self.events.push(Event::Landing { x: t.x });
                if self.mode == Mode::Blitz { self.award(-BLITZ_LANDING, t.x, GROUND - 44.0); }
            }
        }
        if self.assault.is_none() {
            for side in [-1.0, 1.0] {
                if self.assault.is_none() && self.landed_on(side) >= 4 { self.start_assault(side); }
            }
        }
    }

    fn start_assault(&mut self, side: f32) {
        self.landed.sort_by(|a, b| (a.x - PIVOT.0).abs().total_cmp(&(b.x - PIVOT.0).abs()));
        let mut men = vec![];
        self.landed.retain(|l| {
            let take = men.len() < 4 && (l.x - PIVOT.0) * side > 0.0;
            if take { men.push(Climber { x: l.x, y: GROUND, kind: l.kind, moving: true, leg: 0 }); }
            !take
        });
        self.assault = Some(Assault { side, men });
        self.events.push(Event::AssaultStarted);
    }

    /// Two men stand at the wall, the third climbs onto them, the fourth climbs over all of them.
    fn climb_path(man: usize, side: f32) -> Vec<(f32, f32)> {
        let e = PIVOT.0 + side * BUNKER_HALF;
        let p = |d: f32, up: f32| (e + side * d, GROUND - up);
        match man {
            0 => vec![p(9.0, 0.0)],
            1 => vec![p(27.0, 0.0)],
            2 => vec![p(46.0, 0.0), p(28.0, 28.0), p(12.0, 28.0)],
            _ => vec![p(46.0, 0.0), p(28.0, 28.0), p(12.0, 56.0), (PIVOT.0 + side * 40.0, ROOF), (PIVOT.0 + side * 24.0, ROOF)],
        }
    }

    fn move_assault(&mut self, dt: f32) {
        let Some(a) = &mut self.assault else { return };
        let mut ahead_done = true;
        for (i, m) in a.men.iter_mut().enumerate() {
            let path = Self::climb_path(i, a.side);
            let may_climb = m.leg == 0 || ahead_done;
            m.moving = m.leg < path.len() && may_climb;
            if m.moving {
                let (tx, ty) = path[m.leg];
                let (dx, dy) = (tx - m.x, ty - m.y);
                let d = (dx * dx + dy * dy).sqrt();
                let go = if m.leg == 0 { 150.0 } else { 62.0 } * dt;
                if d <= go { m.x = tx; m.y = ty; m.leg += 1; } else { m.x += dx / d * go; m.y += dy / d * go; }
            }
            ahead_done = m.leg >= path.len();
        }
        if ahead_done {
            self.assault = None;
            self.events.push(Event::GunHit);
            if self.mode == Mode::Blitz { self.award(-BLITZ_OVERRUN, PIVOT.0, 520.0); self.stun = 2.0; }
            else { self.finish(Ending::Overrun); }
        }
    }

    fn kill_trooper(&mut self, i: usize) {
        let t = self.air.swap_remove(i);
        self.events.push(Event::TrooperHit { x: t.x, y: t.y - 13.0 });
        // A man already falling was paid for when his parachute was hit.
        if t.fall != Fall::Doomed { self.award(t.kind.points(), t.x, t.y - 40.0); }
    }

    fn blast(&mut self, x: f32, y: f32) {
        let mut i = 0;
        while i < self.air.len() {
            let t = &self.air[i];
            let canopy = if t.fall == Fall::Chute { 58.0 } else { 13.0 };
            let near = |dy: f32| (t.x - x).powi(2) + (t.y - dy - y).powi(2) < BLAST * BLAST;
            if near(13.0) || near(canopy) { self.kill_trooper(i); } else { i += 1; }
        }
    }

    fn bullet_hits(&mut self, x: f32, y: f32) -> bool {
        if let Some(i) = self.bombs.iter().position(|b| (b.x - x).powi(2) + (b.y - y).powi(2) < 17.0 * 17.0) {
            let b = self.bombs.swap_remove(i);
            self.events.push(Event::BombShot { x: b.x, y: b.y });
            self.award(BOMB_POINTS, b.x, b.y - 20.0);
            self.blast(b.x, b.y);
            return true;
        }
        if let Some(i) = self.jets.iter().position(|j| (j.x - x).abs() < 46.0 && (j.y - y).abs() < 14.0) {
            let j = self.jets.swap_remove(i);
            self.events.push(Event::JetDown { x: j.x, y: j.y });
            self.award(JET_POINTS, j.x, j.y - 20.0);
            return true;
        }
        if let Some(i) = self.helis.iter().position(|h| (h.x - x).abs() < 40.0 && (h.y - y).abs() < 19.0) {
            let h = self.helis.swap_remove(i);
            self.events.push(Event::HeliDown { x: h.x, y: h.y });
            self.award(HELI_POINTS, h.x, h.y - 24.0);
            return true;
        }
        for i in 0..self.air.len() {
            let t = &mut self.air[i];
            let s = t.kind.size();
            let body = (t.x - x).abs() < 8.0 * s && (t.y - 13.0 * s - y).abs() < 15.0 * s;
            let (cx, cy) = ((t.x - x) / (27.0 * s), (t.y - 58.0 * s - y) / (15.0 * s));
            let canopy = t.fall == Fall::Chute && cx * cx + cy * cy < 1.0;
            if !body && !canopy { continue; }
            t.hp -= 1;
            if t.hp > 0 && t.fall != Fall::Doomed {
                self.events.push(Event::Clank { x, y });
            } else if body {
                self.kill_trooper(i);
            } else {
                t.fall = Fall::Doomed;
                let (tx, ty, n) = (t.x, t.y, t.kind.points());
                self.events.push(Event::ChuteTorn { x: tx, y: ty - 58.0 });
                self.award(n, tx, ty - 80.0);
            }
            return true;
        }
        false
    }

    fn move_bullets(&mut self, dt: f32) {
        let mut i = 0;
        while i < self.bullets.len() {
            let b = &mut self.bullets[i];
            b.x += b.vx * dt; b.y += b.vy * dt;
            let (x, y) = (b.x, b.y);
            let gone = x < -10.0 || x > W + 10.0 || y < -10.0;
            let hit = !gone && self.bullet_hits(x, y);
            if hit { self.hits += 1; }
            if gone || hit { self.bullets.swap_remove(i); } else { i += 1; }
        }
    }
}

/// A simple computer player, used by the tests and the screenshot demo.
#[cfg(any(test, feature = "capture"))]
pub fn bot(g: &Game) -> Input {
    let mut best: Option<(f32, f32)> = None;
    let mut see = |x: f32, y: f32, vx: f32, vy: f32, urgency: f32| {
        let (mut px, mut py) = (x, y);
        for _ in 0..3 {
            let t = ((px - PIVOT.0).powi(2) + (py - PIVOT.1).powi(2)).sqrt() / 900.0;
            px = x + vx * t; py = y + vy * t;
        }
        if px < 10.0 || px > W - 10.0 || py > PIVOT.1 - 15.0 { return; }
        let a = (px - PIVOT.0).atan2(PIVOT.1 - py).to_degrees();
        if a.abs() < MAX_ANGLE && best.map_or(true, |b| urgency > b.0) { best = Some((urgency, a)); }
    };
    for b in &g.bombs { see(b.x, b.y, b.vx, b.vy, 5000.0 + b.y); }
    for t in &g.air { if t.fall != Fall::Doomed { see(t.x, t.y - 13.0, 0.0, t.vy, 1000.0 + t.y); } }
    for h in &g.helis { see(h.x, h.y, h.vx, 0.0, 100.0); }
    for j in &g.jets { see(j.x, j.y, j.vx, 0.0, 200.0); }
    match best {
        Some((_, a)) => Input { turn: 0.0, aim: Some(a), fire: (a - g.angle).abs() < 0.7 },
        None => Input::default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn quiet(mode: Mode) -> Game { let mut g = Game::new(mode, 7); g.phase = Phase::Rest(1e9); g.next_jet = 1e9;
        if mode == Mode::Blitz { g.phase = Phase::Clearing; } g }
    fn man(x: f32, y: f32, kind: Kind) -> Trooper {
        Trooper { x, y, vy: 60.0, kind, fall: Fall::Chute, hp: if kind == Kind::Heavy { 2 } else { 1 }, open: 1.0, base_x: x, age: 0.0, open_y: 0.0 }
    }
    fn run(g: &mut Game, secs: f32) { for _ in 0..(secs / STEP) as usize { g.step(Input::default()); } }

    #[test] fn shots_cost_a_point_and_only_blitz_goes_negative() {
        let fire = Input { fire: true, ..Default::default() };
        let mut g = quiet(Mode::Classic); g.score = 1; g.step(fire); assert_eq!(g.score, 0);
        for _ in 0..60 { g.step(fire); } assert_eq!(g.score, 0);
        let mut b = quiet(Mode::Blitz); b.step(fire); assert_eq!(b.score, -1);
    }
    #[test] fn body_and_canopy_hits() {
        let mut g = quiet(Mode::Classic); g.air.push(man(300.0, 400.0, Kind::Regular));
        assert!(g.bullet_hits(300.0, 387.0)); assert!(g.air.is_empty()); assert_eq!(g.score, 5);
        g.air.push(man(300.0, 400.0, Kind::Regular));
        assert!(g.bullet_hits(300.0, 340.0)); assert_eq!(g.air[0].fall, Fall::Doomed); assert_eq!(g.score, 10);
        run(&mut g, 3.0); assert!(g.air.is_empty() && g.landed.is_empty()); assert_eq!(g.score, 10);
    }
    #[test] fn heavy_takes_two_hits() {
        let mut g = quiet(Mode::Modern); g.air.push(man(300.0, 400.0, Kind::Heavy));
        assert!(g.bullet_hits(300.0, 385.0)); assert_eq!((g.air.len(), g.score), (1, 0));
        assert!(g.bullet_hits(300.0, 385.0)); assert_eq!((g.air.len(), g.score), (0, 20));
    }
    #[test] fn falling_man_crushes_landed_one() {
        let mut g = quiet(Mode::Classic); g.landed.push(Landed { x: 305.0, kind: Kind::Regular });
        g.air.push(man(300.0, 500.0, Kind::Regular)); g.air[0].fall = Fall::Doomed;
        run(&mut g, 2.0); assert!(g.landed.is_empty()); assert_eq!(g.score, 5);
    }
    #[test] fn four_on_one_side_end_the_game_but_three_each_side_do_not() {
        for side in [-1.0f32, 1.0] {
            let mut g = quiet(Mode::Classic);
            for i in 0..3 { for s in [-1.0, 1.0] { g.landed.push(Landed { x: 640.0 + s * (200.0 + 90.0 * i as f32), kind: Kind::Regular }); } }
            run(&mut g, 20.0); assert!(g.over.is_none() && g.assault.is_none());
            g.landed.push(Landed { x: 640.0 + side * 580.0, kind: Kind::Regular });
            run(&mut g, 1.0); assert_eq!(g.assault.as_ref().unwrap().side, side);
            run(&mut g, 20.0); assert_eq!(g.over, Some(Ending::Overrun));
        }
    }
    #[test] fn every_bomb_reaches_the_gun_unless_shot() {
        for seed in 1..30 {
            let mut g = quiet(Mode::Classic); g.rng = seed * 7919 + 1; g.add_jet();
            run(&mut g, 8.0); assert_eq!(g.over, Some(Ending::Bombed));
        }
        let mut g = quiet(Mode::Classic); g.bombs.push(Bomb { x: 300.0, y: 300.0, vx: 0.0, vy: 0.0, g: 0.0 });
        g.air.push(man(330.0, 310.0, Kind::Regular)); g.air.push(man(500.0, 310.0, Kind::Regular));
        assert!(g.bullet_hits(302.0, 300.0)); assert!(g.bombs.is_empty());
        assert_eq!((g.air.len(), g.score), (1, 35));
    }
    #[test] fn blitz_penalties_and_clock() {
        let mut g = quiet(Mode::Blitz); g.air.push(man(300.0, 650.0, Kind::Regular));
        run(&mut g, 1.0); assert_eq!(g.score, -10);
        g.bombs.push(Bomb { x: 640.0, y: 560.0, vx: 0.0, vy: 200.0, g: 0.0 });
        run(&mut g, 1.0); assert_eq!(g.score, -60); assert!(g.stun > 0.0 && g.over.is_none());
        for i in 0..3 { g.landed.push(Landed { x: 200.0 + 60.0 * i as f32, kind: Kind::Diver }); }
        run(&mut g, 15.0); assert_eq!(g.score, -160); assert!(g.landed.is_empty() && g.over.is_none());
        run(&mut g, 80.0); assert_eq!(g.over, Some(Ending::TimeUp));
    }
    #[test] fn nobody_lands_on_the_bunker() {
        for seed in 1..40 {
            let mut g = Game::new(Mode::Modern, seed * 104729); g.wave = 6;
            for _ in 0..(60.0 / STEP) as usize { g.step(Input::default());
                for l in &g.landed { assert!((l.x - PIVOT.0).abs() > BUNKER_HALF + 15.0); assert!(l.x > 0.0 && l.x < W); }
                if g.over.is_some() { break; } }
        }
    }
    #[test] fn balance_report() {
        for mode in [Mode::Classic, Mode::Modern, Mode::Blitz] {
            for play in [true, false] {
                let mut line = vec![];
                for seed in 1..9 {
                    let mut g = Game::new(mode, seed * 15485863);
                    while g.over.is_none() && g.time < 600.0 { let i = if play { bot(&g) } else { Input::default() }; g.step(i); g.events.clear(); }
                    line.push(format!("w{} {:.0}s {}", g.wave, g.time, g.score));
                }
                println!("{mode:?} {} {}", if play { "bot " } else { "idle" }, line.join(" | "));
            }
        }
    }
}
