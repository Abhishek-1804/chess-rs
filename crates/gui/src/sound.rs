//! Move sounds. Every sound is synthesised here at start-up (wooden knocks and a
//! short chime), so the app ships no audio files and owes no sound licences.
//!
//! Playback runs on its own thread, which owns the audio device. If there is no
//! audio device (a server, a test run), the thread quietly ends and every
//! `play` call does nothing.

use std::sync::mpsc::{self, Sender};

use rodio::buffer::SamplesBuffer;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Sound {
    Move,
    Capture,
    Castle,
    Check,
    /// The game ended: a rising chime for a win (or a neutral end), falling for a loss.
    GameEnd {
        lost: bool,
    },
}

const RATE: u32 = 44_100;

pub struct SoundPlayer {
    tx: Sender<Sound>,
}

impl SoundPlayer {
    /// Start the audio thread.
    pub fn spawn() -> Self {
        let (tx, rx) = mpsc::channel::<Sound>();
        let _ = std::thread::Builder::new().name("chess-sounds".into()).spawn(move || {
            let Ok(mut sink) = rodio::DeviceSinkBuilder::open_default_sink() else { return };
            sink.log_on_drop(false);
            let bank = Bank::new();
            while let Ok(s) = rx.recv() {
                sink.mixer().add(bank.get(s));
            }
        });
        SoundPlayer { tx }
    }

    pub fn play(&self, s: Sound) {
        let _ = self.tx.send(s);
    }
}

/// The pre-rendered sounds.
struct Bank {
    mv: Vec<f32>,
    capture: Vec<f32>,
    castle: Vec<f32>,
    check: Vec<f32>,
    win: Vec<f32>,
    loss: Vec<f32>,
}

impl Bank {
    fn new() -> Self {
        let mv = knock(KnockSpec { pitch: 230.0, body: 0.040, noise: 0.006, gain: 0.55 });
        let mut capture = knock(KnockSpec { pitch: 175.0, body: 0.050, noise: 0.014, gain: 0.70 });
        mix(&mut capture, &knock(KnockSpec { pitch: 320.0, body: 0.020, noise: 0.004, gain: 0.35 }), 0.028);
        let mut castle = mv.clone();
        mix(&mut castle, &mv, 0.085);
        let mut check = mv.clone();
        mix(&mut check, &chime(&[(988.0, 0.0)], 0.22, 0.18), 0.015);
        let win = chime(&[(659.3, 0.0), (987.8, 0.13)], 0.55, 0.22);
        let loss = chime(&[(523.3, 0.0), (392.0, 0.15)], 0.60, 0.22);
        Bank { mv, capture, castle, check, win, loss }
    }

    fn get(&self, s: Sound) -> SamplesBuffer {
        let data = match s {
            Sound::Move => &self.mv,
            Sound::Capture => &self.capture,
            Sound::Castle => &self.castle,
            Sound::Check => &self.check,
            Sound::GameEnd { lost: false } => &self.win,
            Sound::GameEnd { lost: true } => &self.loss,
        };
        SamplesBuffer::new(
            std::num::NonZero::new(1).expect("one channel"),
            std::num::NonZero::new(RATE).expect("sample rate"),
            data.clone(),
        )
    }
}

struct KnockSpec {
    /// Pitch of the wooden body, in Hz.
    pitch: f32,
    /// How long the body rings (decay time constant, seconds).
    body: f32,
    /// Length of the click at the start (seconds).
    noise: f32,
    gain: f32,
}

/// A piece set down on a wooden board: a short click plus a low, quickly fading body
/// whose pitch drops slightly.
fn knock(k: KnockSpec) -> Vec<f32> {
    let n = (RATE as f32 * (k.body * 5.0 + 0.01)) as usize;
    let mut out = Vec::with_capacity(n);
    let mut seed: u32 = 0x9E37_79B9;
    let mut lp = 0.0f32;
    let mut phase = 0.0f32;
    for i in 0..n {
        let t = i as f32 / RATE as f32;
        let f = k.pitch * (1.0 + 0.35 * (-t / 0.012).exp());
        phase += std::f32::consts::TAU * f / RATE as f32;
        let body = phase.sin() * (-t / k.body).exp();
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        let white = seed as f32 / u32::MAX as f32 * 2.0 - 1.0;
        lp += 0.35 * (white - lp); // soften the click
        let click = lp * (-t / k.noise).exp();
        let attack = (t / 0.0015).min(1.0);
        out.push(k.gain * attack * (0.75 * body + 0.6 * click));
    }
    out
}

/// Soft bell-like notes `(frequency, start time)`, each fading over `len` seconds.
fn chime(notes: &[(f32, f32)], len: f32, gain: f32) -> Vec<f32> {
    let end = notes.iter().map(|n| n.1).fold(0.0, f32::max) + len;
    let mut out = vec![0.0; (RATE as f32 * end) as usize];
    for &(f, start) in notes {
        let s0 = (start * RATE as f32) as usize;
        for (i, v) in out[s0..].iter_mut().enumerate() {
            let t = i as f32 / RATE as f32;
            let env = (t / 0.004).min(1.0) * (-t / (len * 0.35)).exp();
            let w = std::f32::consts::TAU * f * t;
            *v += gain * env * (w.sin() + 0.3 * (2.0 * w).sin() + 0.12 * (3.01 * w).sin());
        }
    }
    out
}

/// Add `b` into `a`, starting `delay` seconds in (growing `a` if needed).
fn mix(a: &mut Vec<f32>, b: &[f32], delay: f32) {
    let off = (delay * RATE as f32) as usize;
    if a.len() < off + b.len() {
        a.resize(off + b.len(), 0.0);
    }
    for (i, v) in b.iter().enumerate() {
        a[off + i] += v;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sounds_are_short_quiet_enough_and_distinct() {
        let b = Bank::new();
        for (name, s) in [("move", &b.mv), ("capture", &b.capture), ("castle", &b.castle), ("check", &b.check)] {
            let secs = s.len() as f32 / RATE as f32;
            assert!(secs > 0.05 && secs < 0.6, "{name} lasts {secs}s");
            let peak = s.iter().fold(0.0f32, |m, v| m.max(v.abs()));
            assert!(peak > 0.1 && peak <= 1.0, "{name} peak {peak}");
        }
        for s in [&b.win, &b.loss] {
            assert!(s.iter().all(|v| v.abs() <= 1.0));
        }
        assert_ne!(b.mv, b.capture);
        assert_ne!(b.win, b.loss);
    }
}
