//! Sounds are worked out when the game starts, so there are no sound files.
use macroquad::audio::{load_sound_from_bytes, play_sound, PlaySoundParams, Sound};

const RATE: f32 = 44100.0;

fn wav(seconds: f32, mut f: impl FnMut(f32) -> f32) -> Vec<u8> {
    let n = (seconds * RATE) as u32;
    let mut b = Vec::with_capacity(44 + n as usize * 2);
    b.extend(b"RIFF"); b.extend((36 + n * 2).to_le_bytes()); b.extend(b"WAVEfmt ");
    b.extend(16u32.to_le_bytes()); b.extend(1u16.to_le_bytes()); b.extend(1u16.to_le_bytes());
    b.extend((RATE as u32).to_le_bytes()); b.extend((RATE as u32 * 2).to_le_bytes());
    b.extend(2u16.to_le_bytes()); b.extend(16u16.to_le_bytes());
    b.extend(b"data"); b.extend((n * 2).to_le_bytes());
    for i in 0..n {
        let t = i as f32 / RATE;
        // A short fade at the end avoids a click.
        let v = f(t) * ((seconds - t) * 200.0).min(1.0);
        b.extend(((v.clamp(-1.0, 1.0) * 32000.0) as i16).to_le_bytes());
    }
    b
}

fn noise() -> impl FnMut() -> f32 {
    let mut s = 0x9e3779b9u32;
    move || { s ^= s << 13; s ^= s >> 17; s ^= s << 5; s as f32 / u32::MAX as f32 * 2.0 - 1.0 }
}
/// Falling or rising tone.
fn sweep(from: f32, to: f32, secs: f32, square: bool) -> impl FnMut(f32) -> f32 {
    let mut phase = 0.0f32;
    move |t| {
        phase = (phase + (from + (to - from) * (t / secs).min(1.0)) / RATE).fract();
        if square { if phase < 0.5 { 0.6 } else { -0.6 } } else { (phase * std::f32::consts::TAU).sin() }
    }
}
fn explosion(secs: f32, dull: f32) -> Vec<u8> {
    let (mut n, mut low, mut thump) = (noise(), 0.0f32, sweep(110.0, 32.0, secs, false));
    wav(secs, move |t| {
        low += (n() - low) * (dull * (1.0 - t / secs) + 0.02);
        ((low * 2.2 + thump(t) * 0.7) * (-t * 4.5 / secs).exp()).tanh()
    })
}
fn tune(notes: &[(f32, f32)]) -> Vec<u8> {
    let total: f32 = notes.iter().map(|n| n.1).sum();
    let notes = notes.to_vec();
    let mut phase = 0.0f32;
    wav(total, move |t| {
        let mut start = 0.0;
        for &(hz, len) in &notes {
            if t < start + len {
                phase = (phase + hz / RATE).fract();
                let k = t - start;
                return (if phase < 0.5 { 0.32 } else { -0.32 }) * (-k * 3.0 / len).exp() * (k * 300.0).min(1.0);
            }
            start += len;
        }
        0.0
    })
}

#[derive(Clone, Copy)]
pub enum Fx { Shot, Boom, BigBoom, Hit, Tear, Clank, Thud, Siren, Wave, Alarm, Tick, Lose, Win, Click }

pub struct Sounds { all: Vec<Option<Sound>>, pub muted: bool }

impl Sounds {
    pub async fn load() -> Self {
        let shot = { let (mut n, mut s) = (noise(), sweep(900.0, 160.0, 0.11, true)); wav(0.11, move |t| (n() * 0.4 + s(t) * 0.6) * (-t * 32.0).exp()) };
        let hit = { let mut s = sweep(620.0, 210.0, 0.14, true); wav(0.14, move |t| s(t) * (-t * 16.0).exp()) };
        let tear = { let (mut n, mut s) = (noise(), sweep(1150.0, 280.0, 0.55, false)); wav(0.55, move |t| s(t) * 0.35 * (1.0 - t / 0.55) + n() * 0.5 * (-t * 28.0).exp()) };
        let clank = { let (mut a, mut b) = (sweep(1850.0, 1800.0, 0.2, false), sweep(2790.0, 2750.0, 0.2, false)); wav(0.2, move |t| (a(t) + b(t)) * 0.4 * (-t * 22.0).exp()) };
        let thud = { let mut s = sweep(150.0, 55.0, 0.16, false); wav(0.16, move |t| s(t) * (-t * 18.0).exp()) };
        let siren = { let mut p = 0.0f32; wav(1.3, move |t| { p = (p + (620.0 + 240.0 * (t * 9.7).sin()) / RATE).fract(); (p * 4.0 - 2.0).abs() - 1.0 }) };
        // In the same order as Fx.
        let data = [
            shot, explosion(0.5, 0.35), explosion(1.3, 0.22), hit, tear, clank, thud, siren,
            tune(&[(392.0, 0.1), (523.0, 0.1), (659.0, 0.22)]),
            tune(&[(440.0, 0.13), (330.0, 0.13), (440.0, 0.13), (330.0, 0.13), (440.0, 0.13), (330.0, 0.2)]),
            tune(&[(880.0, 0.07)]),
            tune(&[(392.0, 0.2), (330.0, 0.2), (262.0, 0.2), (196.0, 0.5)]),
            tune(&[(523.0, 0.12), (659.0, 0.12), (784.0, 0.12), (1047.0, 0.4)]),
            tune(&[(660.0, 0.05)]),
        ];
        let mut all = vec![];
        for d in data { all.push(load_sound_from_bytes(&d).await.ok()); }
        Sounds { all, muted: false }
    }
    #[cfg(feature = "capture")]
    pub fn loaded(&self) -> String { format!("{} of {}", self.all.iter().flatten().count(), self.all.len()) }
    pub fn play(&self, fx: Fx) {
        if self.muted { return; }
        let volume = match fx { Fx::Shot => 0.22, Fx::BigBoom => 0.8, Fx::Siren => 0.22, Fx::Boom => 0.55, _ => 0.4 };
        if let Some(s) = &self.all[fx as usize] { play_sound(s, PlaySoundParams { looped: false, volume }); }
    }
}
