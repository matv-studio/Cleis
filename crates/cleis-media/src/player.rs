//! The player: a clock, a thread decoding pictures ahead of it, a thread decoding sound ahead of
//! the device.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use crate::sound::{self, Resampler, Ring};
use crate::{Bytes, Frame, Info};

/// What time is measured by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clock {
    /// The sound device (the frames it played), the wall clock when there is no sound.
    Device,
    /// The wall clock, no sound out.
    Wall,
    /// Only [`Player::advance`] moves time (tests).
    Manual,
}

/// Pictures decoded ahead.
const AHEAD: usize = 6;
/// Sound decoded ahead, seconds.
const SOUND_AHEAD: f64 = 0.3;

struct State {
    playing: bool,
    /// Media time when the clock last started or was set.
    base: f64,
    started: Option<Instant>,
    manual: f64,
    speed: f32,
    volume: f32,
    muted: bool,
    looping: bool,
    ended: bool,
    /// Raised by a seek, a speed or a track change: the threads start again from `base`.
    epoch: u64,
    audio_track: Option<usize>,
    frames: VecDeque<Arc<Frame>>,
    current: Option<Arc<Frame>>,
    video_done: bool,
    /// The widest picture made for the screen.
    max_w: u32,
}

struct Shared {
    state: Mutex<State>,
    wake: Condvar,
    stop: AtomicBool,
    ring: Option<Arc<Ring>>,
}

pub struct Player {
    shared: Arc<Shared>,
    info: Info,
    clock: Clock,
    _out: Option<sound::Output>,
}

impl Drop for Player {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::SeqCst);
        self.shared.wake.notify_all();
    }
}

impl Player {
    /// A player for `bytes` (a file with extension `ext`), paused at its start.
    pub fn open(bytes: Bytes, ext: &str, clock: Clock) -> Result<Player, String> {
        let info = crate::probe(&bytes, ext)?;
        let format = if clock == Clock::Device && info.audio.is_some() {
            sound::device_format()
        } else {
            None
        };
        let ring = format.map(|(rate, ch)| Ring::new(rate, ch.clamp(1, 2)));
        let shared = Arc::new(Shared {
            state: Mutex::new(State {
                playing: false,
                base: 0.,
                started: None,
                manual: 0.,
                speed: 1.,
                volume: 1.,
                muted: false,
                looping: false,
                ended: false,
                epoch: 0,
                audio_track: None,
                frames: VecDeque::new(),
                current: None,
                video_done: info.video.is_none(),
                max_w: 1920,
            }),
            wake: Condvar::new(),
            stop: AtomicBool::new(false),
            ring: ring.clone(),
        });
        let out = ring.and_then(sound::open);
        // Without a device the sound is not decoded at all.
        let ring_alive = out.is_some();
        if info.video.is_some() {
            let (s, b, e) = (shared.clone(), bytes.clone(), ext.to_owned());
            std::thread::Builder::new()
                .name("cleis-video".into())
                .spawn(move || video_thread(s, b, e))
                .map_err(|e| e.to_string())?;
        }
        if ring_alive {
            let (s, b, e) = (shared.clone(), bytes, ext.to_owned());
            std::thread::Builder::new()
                .name("cleis-sound".into())
                .spawn(move || sound_thread(s, b, e))
                .map_err(|e| e.to_string())?;
        }
        let clock = if ring_alive || clock != Clock::Device {
            clock
        } else {
            Clock::Wall
        };
        Ok(Player {
            shared,
            info,
            clock,
            _out: out,
        })
    }

    pub fn info(&self) -> &Info {
        &self.info
    }

    pub fn duration(&self) -> f64 {
        self.info.duration
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.shared.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Media time now, from the clock.
    fn now(&self, s: &State) -> f64 {
        if !s.playing {
            return s.base;
        }
        // Seconds of the clock since it started, then of the media at its speed.
        let gone = match (self.clock, &self.shared.ring) {
            (Clock::Manual, _) => s.manual,
            (Clock::Device, Some(r)) => r.played.load(Ordering::Relaxed) as f64 / r.rate as f64,
            _ => s.started.map_or(0., |t| t.elapsed().as_secs_f64()),
        };
        s.base + gone * s.speed as f64
    }

    /// Where it is, seconds (the end reached: stopped there, or back to the start in a loop).
    pub fn position(&self) -> f64 {
        let mut s = self.lock();
        let t = self.now(&s);
        let d = self.info.duration;
        if s.playing && d > 0. && t >= d {
            if s.looping {
                drop(s);
                self.seek(0.);
                return 0.;
            }
            s.base = d;
            s.playing = false;
            s.ended = true;
            self.set_ring_playing(false);
            return d;
        }
        t.min(d.max(t))
    }

    pub fn playing(&self) -> bool {
        self.lock().playing
    }

    pub fn ended(&self) -> bool {
        self.lock().ended
    }

    fn set_ring_playing(&self, on: bool) {
        if let Some(r) = &self.shared.ring {
            r.playing.store(on, Ordering::SeqCst);
        }
    }

    fn restart_clock(&self, s: &mut State) {
        s.started = Some(Instant::now());
        s.manual = 0.;
        if let Some(r) = &self.shared.ring {
            r.played.store(0, Ordering::SeqCst);
        }
    }

    pub fn play(&self) {
        let ended = self.lock().ended;
        if ended {
            self.seek(0.);
        }
        let mut s = self.lock();
        if s.playing {
            return;
        }
        s.playing = true;
        s.ended = false;
        self.restart_clock(&mut s);
        self.set_ring_playing(true);
        self.shared.wake.notify_all();
    }

    pub fn pause(&self) {
        let mut s = self.lock();
        if !s.playing {
            return;
        }
        s.base = self.now(&s);
        s.playing = false;
        self.set_ring_playing(false);
        // What the device had not played yet comes again from the same place.
        s.epoch += 1;
        let base = s.base;
        s.frames.retain(|f| f.time >= base - 0.001);
        drop(s);
        if let Some(r) = &self.shared.ring {
            r.clear();
        }
        self.shared.wake.notify_all();
    }

    pub fn toggle(&self) {
        if self.playing() {
            self.pause()
        } else {
            self.play()
        }
    }

    /// Goes to `t` seconds (the picture there shown once decoded).
    pub fn seek(&self, t: f64) {
        let d = self.info.duration;
        let t = t.clamp(0., d.max(0.));
        let mut s = self.lock();
        s.base = t;
        s.ended = false;
        s.epoch += 1;
        s.frames.clear();
        s.video_done = self.info.video.is_none();
        self.restart_clock(&mut s);
        drop(s);
        if let Some(r) = &self.shared.ring {
            r.clear();
        }
        self.shared.wake.notify_all();
    }

    /// Moves time on by `dt` seconds of the clock (manual clock).
    pub fn advance(&self, dt: f64) {
        let mut s = self.lock();
        if s.playing {
            s.manual += dt;
        }
    }

    pub fn speed(&self) -> f32 {
        self.lock().speed
    }

    pub fn set_speed(&self, speed: f32) {
        let t = self.position();
        self.lock().speed = speed.clamp(0.25, 4.);
        self.seek(t);
    }

    pub fn volume(&self) -> f32 {
        self.lock().volume
    }

    pub fn muted(&self) -> bool {
        self.lock().muted
    }

    fn apply_volume(&self, s: &State) {
        if let Some(r) = &self.shared.ring {
            let v = if s.muted { 0. } else { s.volume };
            r.volume.store(v.to_bits(), Ordering::SeqCst);
        }
    }

    pub fn set_volume(&self, v: f32) {
        let mut s = self.lock();
        s.volume = v.clamp(0., 1.);
        s.muted = false;
        self.apply_volume(&s);
    }

    pub fn set_muted(&self, m: bool) {
        let mut s = self.lock();
        s.muted = m;
        self.apply_volume(&s);
    }

    pub fn looping(&self) -> bool {
        self.lock().looping
    }

    pub fn set_loop(&self, on: bool) {
        self.lock().looping = on;
    }

    pub fn audio_track(&self) -> usize {
        self.lock().audio_track.unwrap_or(0)
    }

    pub fn set_audio_track(&self, i: usize) {
        let t = self.position();
        self.lock().audio_track = Some(i);
        self.seek(t);
    }

    /// The widest picture made for the screen (the viewer's width).
    pub fn set_max_width(&self, w: u32) {
        let mut s = self.lock();
        let w = w.clamp(160, 3840);
        if (s.max_w as i64 - w as i64).abs() > 64 {
            s.max_w = w;
        }
    }

    /// The picture for now (the last one due), and whether it is new since the last call.
    pub fn frame(&self) -> (Option<Arc<Frame>>, bool) {
        let pos = self.position();
        let mut s = self.lock();
        let fps = self.info.video.as_ref().map_or(25., |v| v.fps.max(1.)) as f64;
        let tol = 0.5 / fps;
        let mut new = false;
        while let Some(f) = s.frames.front() {
            if f.time <= pos + tol {
                let f = s.frames.pop_front();
                s.current = f;
                new = true;
            } else {
                break;
            }
        }
        if new {
            self.shared.wake.notify_all();
        }
        (s.current.clone(), new)
    }

    /// Paused: one picture on (`by` > 0) or back.
    pub fn step(&self, by: i32) {
        let fps = self.info.video.as_ref().map_or(25., |v| v.fps.max(1.)) as f64;
        if self.playing() {
            self.pause();
        }
        let t = self.position() + by as f64 / fps;
        self.seek(t);
    }

    /// Whether every picture due has been decoded (tests wait on it).
    pub fn caught_up(&self) -> bool {
        let pos = self.position();
        let fps = self.info.video.as_ref().map_or(25., |v| v.fps.max(1.)) as f64;
        let s = self.lock();
        s.video_done
            || s.frames.back().is_some_and(|f| f.time >= pos)
            || s.current
                .as_ref()
                .is_some_and(|f| f.time >= pos - 0.5 / fps)
    }
}

fn video_thread(sh: Arc<Shared>, bytes: Bytes, ext: String) {
    let Ok(Some(track)) = crate::video::open(&bytes, &ext) else {
        return;
    };
    let Ok(mut dec) = track.decoder() else { return };
    let mut epoch = u64::MAX;
    let mut next = 0usize;
    let mut skip_before = 0f64;
    let mut flushed = false;
    while !sh.stop.load(Ordering::SeqCst) {
        let (target, ep, max_w) = {
            let mut s = sh.state.lock().unwrap_or_else(|e| e.into_inner());
            loop {
                if sh.stop.load(Ordering::SeqCst) {
                    return;
                }
                let full = s.frames.len() >= AHEAD;
                if s.epoch != epoch || (!full && !(flushed && next >= track.samples.len())) {
                    break;
                }
                s = sh
                    .wake
                    .wait_timeout(s, Duration::from_millis(50))
                    .unwrap_or_else(|e| e.into_inner())
                    .0;
            }
            (s.base, s.epoch, s.max_w)
        };
        if ep != epoch {
            epoch = ep;
            next = track.key_before(target);
            skip_before = target;
            flushed = false;
            let _ = dec.reset();
        }
        let frames = if next < track.samples.len() {
            let i = next;
            next += 1;
            match track.read(&bytes, i) {
                Ok(data) => dec.decode(&data, track.samples[i].pts).unwrap_or_default(),
                Err(_) => vec![],
            }
        } else if !flushed {
            flushed = true;
            dec.flush().unwrap_or_default()
        } else {
            vec![]
        };
        let fps = (track.fps() as f64).max(1.);
        let mut made = vec![];
        for f in frames {
            let t = track.time_of(f.pts);
            if t < skip_before - 0.5 / fps {
                continue;
            }
            let (w, h, bgra) = crate::convert::bgra(&f, max_w);
            made.push(Arc::new(Frame {
                width: w,
                height: h,
                bgra,
                time: t,
            }));
        }
        let mut s = sh.state.lock().unwrap_or_else(|e| e.into_inner());
        if s.epoch != epoch {
            continue;
        }
        for f in made {
            let at = s
                .frames
                .iter()
                .position(|g| g.time > f.time)
                .unwrap_or(s.frames.len());
            s.frames.insert(at, f);
        }
        if flushed {
            s.video_done = true;
        }
    }
}

fn sound_thread(sh: Arc<Shared>, bytes: Bytes, ext: String) {
    let Some(ring) = sh.ring.clone() else { return };
    let mut epoch = u64::MAX;
    let mut dec: Option<craft_audio::Decoder<'static>> = None;
    let mut rs = Resampler::new(48000, ring.rate, 1.);
    let mut buf = vec![];
    while !sh.stop.load(Ordering::SeqCst) {
        let (target, ep, speed, track) = {
            let mut s = sh.state.lock().unwrap_or_else(|e| e.into_inner());
            loop {
                if sh.stop.load(Ordering::SeqCst) {
                    return;
                }
                let want = ring.queued() as f64 / (ring.rate as f64) < SOUND_AHEAD;
                let done = ring.done.load(Ordering::Relaxed);
                if s.epoch != epoch || (want && !done) {
                    break;
                }
                s = sh
                    .wake
                    .wait_timeout(s, Duration::from_millis(20))
                    .unwrap_or_else(|e| e.into_inner())
                    .0;
            }
            (s.base, s.epoch, s.speed, s.audio_track)
        };
        if ep != epoch {
            epoch = ep;
            let opts = match track {
                Some(t) => craft_audio::DecodeOptions::default().with_track(t),
                None => craft_audio::DecodeOptions::default(),
            };
            dec = craft_audio::Decoder::open(bytes.clone(), Some(&ext), &opts).ok();
            if let Some(d) = dec.as_mut() {
                let rate = d.info().sample_rate;
                let _ = d.seek((target * rate as f64) as u64);
                rs = Resampler::new(rate, ring.rate, speed);
            }
        }
        let Some(d) = dec.as_mut() else {
            ring.done.store(true, Ordering::SeqCst);
            continue;
        };
        match d.next_block() {
            Ok(Some(block)) => {
                buf.clear();
                rs.run(&block.channels, ring.channels, &mut buf);
                let s = sh.state.lock().unwrap_or_else(|e| e.into_inner());
                if s.epoch == epoch
                    && let Ok(mut q) = ring.samples.lock()
                {
                    q.extend(buf.iter().copied());
                }
            }
            _ => ring.done.store(true, Ordering::SeqCst),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(name: &str) -> Bytes {
        Arc::new(
            std::fs::read(format!("{}/tests/data/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap(),
        )
    }

    fn settle(p: &Player) {
        for _ in 0..400 {
            // The screen takes the pictures due, as the viewer does at each drawing.
            let _ = p.frame();
            if p.caught_up() {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("pictures never came");
    }

    #[test]
    fn plays_seeks_steps_and_ends() {
        let p = Player::open(file("walkthrough.mp4"), "mp4", Clock::Manual).unwrap();
        assert!(!p.playing());
        settle(&p);
        let f = p.frame().0.unwrap();
        assert_eq!((f.width, f.height, f.time), (640, 360, 0.));
        p.play();
        p.advance(1.0);
        settle(&p);
        let (f, _) = p.frame();
        assert!((f.unwrap().time - 1.0).abs() < 0.05);
        p.seek(3.0);
        settle(&p);
        let (f, _) = p.frame();
        assert!((f.unwrap().time - 3.0).abs() < 0.05);
        p.pause();
        p.step(1);
        settle(&p);
        let (f, _) = p.frame();
        assert!((f.unwrap().time - (3.0 + 1. / 24.)).abs() < 0.02);
        // Twice as fast: one second of the clock is two of the film; past the end it stops.
        p.set_speed(2.);
        p.play();
        p.advance(0.4);
        assert!(
            (p.position() - (3.0 + 1. / 24. + 0.8)).abs() < 0.01,
            "{}",
            p.position()
        );
        p.advance(1.0);
        assert!((p.position() - 4.0).abs() < 1e-6);
        assert!(p.ended() && !p.playing());
        // In a loop it goes back to the start.
        p.set_loop(true);
        p.play();
        assert!(p.position() < 0.01);
        p.advance(2.5);
        assert!(p.position() < 0.01 && p.playing());
    }

    #[test]
    fn sound_alone() {
        let p = Player::open(file("interview.m4a"), "m4a", Clock::Manual).unwrap();
        assert!(p.info().video.is_none());
        p.play();
        p.advance(2.);
        assert!((p.position() - 2.).abs() < 1e-6);
        assert_eq!(p.frame().0.map(|f| f.time), None);
    }
}
