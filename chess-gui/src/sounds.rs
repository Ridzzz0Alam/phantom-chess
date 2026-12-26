//! Short sounds for moves, made here rather than recorded, so there is no licence to
//! worry about. They are played by a thread of their own: opening the sound device
//! can take a while. Without a device, the app is simply silent.

use rodio::buffer::SamplesBuffer;
use rodio::{ChannelCount, DeviceSinkBuilder, SampleRate};
use std::f32::consts::TAU;
use std::sync::mpsc::{self, Sender};
use std::thread;

const RATE: u32 = 44_100;

/// What happened on the board.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sound {
    Move,
    Capture,
    Check,
    GameOver,
}

/// Handle to the sound thread, which ends when this is dropped.
pub struct Sounds {
    queue: Sender<Sound>,
}

impl Sounds {
    /// Starts the thread. The device is opened at the first sound.
    pub fn new() -> Sounds {
        let (queue, sounds) = mpsc::channel();
        thread::spawn(move || {
            let mut device = None;
            while let Ok(sound) = sounds.recv() {
                if device.is_none() {
                    device = DeviceSinkBuilder::open_default_sink().ok();
                }
                if let (Some(device), Some(rate)) = (&device, SampleRate::new(RATE)) {
                    let buffer = SamplesBuffer::new(ChannelCount::MIN, rate, samples(sound));
                    device.mixer().add(buffer);
                }
            }
        });
        Sounds { queue }
    }

    /// Plays a sound without waiting for it.
    pub fn play(&self, sound: Sound) {
        // Fails only if the thread is gone; then there is no sound.
        let _ = self.queue.send(sound);
    }
}

fn samples(sound: Sound) -> Vec<f32> {
    match sound {
        Sound::Move => knock(190.0, 0.5),
        Sound::Capture => join(knock(260.0, 0.6), 0.045, knock(150.0, 0.6)),
        Sound::Check => join(knock(190.0, 0.5), 0.06, tone(740.0, 0.22)),
        Sound::GameOver => join(
            tone(523.3, 0.22),
            0.14,
            join(tone(659.3, 0.22), 0.14, tone(784.0, 0.26)),
        ),
    }
}

/// Wood on wood: a low tone that dies away at once, with a little noise at the start.
fn knock(pitch: f32, volume: f32) -> Vec<f32> {
    let mut noise = 0x2545_f491u32;
    (0..RATE / 9)
        .map(|i| {
            noise ^= noise << 13;
            noise ^= noise >> 17;
            noise ^= noise << 5;
            let time = i as f32 / RATE as f32;
            let hiss = noise as f32 / u32::MAX as f32 - 0.5;
            let wood = (TAU * pitch * time).sin() + 0.5 * (TAU * pitch * 2.7 * time).sin();
            volume * (0.55 * wood * (-time * 55.0).exp() + 0.6 * hiss * (-time * 260.0).exp())
        })
        .collect()
}

/// A soft bell.
fn tone(pitch: f32, volume: f32) -> Vec<f32> {
    (0..RATE / 2)
        .map(|i| {
            let time = i as f32 / RATE as f32;
            let attack = (time * 200.0).min(1.0);
            volume * attack * (TAU * pitch * time).sin() * (-time * 11.0).exp()
        })
        .collect()
}

/// Mixes `second` into `first`, starting `delay` seconds later.
fn join(mut first: Vec<f32>, delay: f32, second: Vec<f32>) -> Vec<f32> {
    let start = (delay * RATE as f32) as usize;
    first.resize(first.len().max(start + second.len()), 0.0);
    for (sample, added) in first[start..].iter_mut().zip(second) {
        *sample += added;
    }
    first
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sounds_are_short_and_never_clip_or_end_with_a_crack() {
        for sound in [Sound::Move, Sound::Capture, Sound::Check, Sound::GameOver] {
            let samples = samples(sound);
            assert!(samples.len() < RATE as usize, "{sound:?}");
            let loudest = samples.iter().fold(0.0f32, |m, s| m.max(s.abs()));
            assert!((0.1..1.0).contains(&loudest), "{sound:?}: {loudest}");
            assert!(samples.last().unwrap().abs() < 0.01, "{sound:?}");
        }
    }
}
