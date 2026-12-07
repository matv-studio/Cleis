//! Sound: a file's audio decoded ahead into a ring at the device's rate and channels, the device
//! taking it (Windows, macOS: `cpal`); the frames it took are the player's clock.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

/// What the decoding thread and the device share.
pub struct Ring {
    pub samples: Mutex<VecDeque<f32>>,
    /// Frames the device has played since the last reset.
    pub played: AtomicU64,
    pub playing: AtomicBool,
    /// The decoder reached the end: the device counts silence too.
    pub done: AtomicBool,
    pub volume: AtomicU32,
    pub rate: u32,
    pub channels: u16,
}

impl Ring {
    pub fn new(rate: u32, channels: u16) -> Arc<Self> {
        Arc::new(Self {
            samples: Mutex::new(VecDeque::new()),
            played: AtomicU64::new(0),
            playing: AtomicBool::new(false),
            done: AtomicBool::new(false),
            volume: AtomicU32::new(1f32.to_bits()),
            rate,
            channels,
        })
    }

    /// Frames waiting.
    pub fn queued(&self) -> usize {
        self.samples.lock().map_or(0, |s| s.len()) / self.channels.max(1) as usize
    }

    pub fn clear(&self) {
        if let Ok(mut s) = self.samples.lock() {
            s.clear();
        }
        self.played.store(0, Ordering::SeqCst);
        self.done.store(false, Ordering::SeqCst);
    }

    /// Fills `out` (interleaved) from the ring: what the device asks for.
    #[cfg_attr(not(any(windows, target_os = "macos")), allow(dead_code))]
    pub fn fill(&self, out: &mut [f32]) {
        let ch = self.channels.max(1) as usize;
        if !self.playing.load(Ordering::Relaxed) {
            out.fill(0.);
            return;
        }
        let vol = f32::from_bits(self.volume.load(Ordering::Relaxed));
        let mut got = 0;
        if let Ok(mut s) = self.samples.lock() {
            for o in out.iter_mut() {
                match s.pop_front() {
                    Some(v) => {
                        *o = v * vol;
                        got += 1;
                    }
                    None => *o = 0.,
                }
            }
        }
        let frames = if self.done.load(Ordering::Relaxed) {
            out.len() / ch
        } else {
            got / ch
        };
        self.played.fetch_add(frames as u64, Ordering::Relaxed);
    }
}

/// Linear resampling of planar blocks to the ring's rate and channels, `speed` times faster.
pub struct Resampler {
    pos: f64,
    last: Vec<f32>,
    pub step: f64,
}

impl Resampler {
    pub fn new(in_rate: u32, out_rate: u32, speed: f32) -> Self {
        Self {
            pos: 0.,
            last: vec![],
            step: in_rate as f64 * speed as f64 / out_rate.max(1) as f64,
        }
    }

    /// Output frames for one block, interleaved for `out_ch` channels.
    pub fn run(&mut self, block: &[Vec<f32>], out_ch: u16, out: &mut Vec<f32>) {
        let n = block.first().map_or(0, |c| c.len());
        if n == 0 {
            return;
        }
        let in_ch = block.len();
        // Input frame `i` (-1 = the last frame of the block before).
        let frame = |i: isize, c: usize| -> f32 {
            let c = c.min(in_ch - 1);
            if i < 0 {
                self.last.get(c).copied().unwrap_or(block[c][0])
            } else {
                block[c][i as usize]
            }
        };
        let mut pos = self.pos;
        while pos < n as f64 - 1. - 1e-9 {
            let i = pos.floor() as isize;
            let f = (pos - i as f64) as f32;
            for c in 0..out_ch as usize {
                let v = if in_ch == 1 {
                    frame(i, 0) * (1. - f) + frame(i + 1, 0) * f
                } else if out_ch == 1 {
                    let mut s = 0.;
                    for k in 0..in_ch {
                        s += frame(i, k) * (1. - f) + frame(i + 1, k) * f;
                    }
                    s / in_ch as f32
                } else {
                    frame(i, c) * (1. - f) + frame(i + 1, c) * f
                };
                out.push(v);
            }
            pos += self.step;
        }
        self.pos = pos - n as f64;
        self.last = block.iter().map(|c| c[n - 1]).collect();
    }
}

/// The system's sound output, playing the ring; `None` where Cleis plays no sound (Linux, tests,
/// no device).
pub struct Output {
    #[cfg(any(windows, target_os = "macos"))]
    _stream: cpal::Stream,
}

/// The device's rate and channels, if there is one.
pub fn device_format() -> Option<(u32, u16)> {
    #[cfg(any(windows, target_os = "macos"))]
    {
        use cpal::traits::{DeviceTrait, HostTrait};
        let d = cpal::default_host().default_output_device()?;
        let c = d.default_output_config().ok()?;
        Some((c.sample_rate(), c.channels()))
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    None
}

pub fn open(ring: Arc<Ring>) -> Option<Output> {
    #[cfg(any(windows, target_os = "macos"))]
    {
        use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
        let d = cpal::default_host().default_output_device()?;
        let cfg = cpal::StreamConfig {
            channels: ring.channels,
            sample_rate: ring.rate,
            buffer_size: cpal::BufferSize::Default,
        };
        let r = ring.clone();
        let stream = d
            .build_output_stream(cfg, move |out: &mut [f32], _| r.fill(out), |_| {}, None)
            .ok()?;
        stream.play().ok()?;
        Some(Output { _stream: stream })
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let _ = ring;
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resampled_and_played() {
        let mut r = Resampler::new(24000, 48000, 1.);
        let mut out = vec![];
        r.run(&[vec![0., 1., 0., -1.]], 2, &mut out);
        // Twice as many frames (but the last, waiting for the next block), stereo.
        assert_eq!(&out[..8], &[0., 0., 0.5, 0.5, 1., 1., 0.5, 0.5]);
        let ring = Ring::new(48000, 2);
        ring.samples.lock().unwrap().extend([0.5, 0.5, 0.25, 0.25]);
        let mut dev = [1f32; 6];
        ring.fill(&mut dev);
        assert_eq!(dev, [0.; 6], "paused: silence");
        ring.playing.store(true, Ordering::SeqCst);
        ring.fill(&mut dev);
        assert_eq!(dev, [0.5, 0.5, 0.25, 0.25, 0., 0.]);
        assert_eq!(
            ring.played.load(Ordering::SeqCst),
            2,
            "an under-run does not count"
        );
    }
}
