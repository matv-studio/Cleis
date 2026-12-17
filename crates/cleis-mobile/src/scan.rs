//! The camera of the first launch (D-294): "Add this phone" reads the computer's QR. Frames come
//! from the back camera on Android (`cleis_android::android::camera`), or from a test
//! (`MobileApp::camera_stand_in`); the pairing QR is looked for in them on a thread of its own,
//! and a small upright square of the frame is shown in the camera's box. Elsewhere (the
//! computer's window of the app) there is no camera: the box opens the code's field.
//!
//! The camera runs only while a screen wants it: the first screen (no other step open), or the
//! 2FA sheet of an item's form (an `otpauth://` QR, D-295); `follow_scan` at each drawing
//! starts or stops it.

use crate::app::{MobileApp, Phase};
use crate::i18n::tr;
use gpui_kit::{Context, RenderImage, SharedString, Window};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// A frame's brightness, row after row, and the sensor's turn from upright (degrees).
#[derive(Clone)]
pub struct Frame {
    pub width: usize,
    pub height: usize,
    pub gray: Vec<u8>,
    pub rotation: u32,
}

/// A test's camera: the frame it puts there is taken once.
pub type StandIn = Arc<Mutex<Option<Frame>>>;

/// The side of the picture shown in the camera's box (pixels of the frame, before scaling).
pub const SHOWN: usize = 240;

#[derive(Clone, PartialEq, Debug)]
pub enum Cam {
    /// The system's question for the camera is on screen.
    Asking,
    On,
    /// Refused, or no camera: the box opens the code's field.
    Off(SharedString),
}

pub struct Scan {
    pub cam: Cam,
    pub for_: ScanFor,
    seq: u64,
    pub image: Option<Arc<RenderImage>>,
    old: Vec<Arc<RenderImage>>,
    reading: Arc<AtomicBool>,
    found: Arc<Mutex<Option<String>>>,
    stop: Arc<AtomicBool>,
    stand_in: Option<StandIn>,
}

impl Drop for Scan {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if self.stand_in.is_none() {
            source::stop();
        }
    }
}

/// The camera of the platform.
mod source {
    use super::Frame;

    #[cfg(target_os = "android")]
    use cleis_android::android::camera;

    #[cfg(target_os = "android")]
    pub fn exists() -> bool {
        true
    }
    #[cfg(not(target_os = "android"))]
    pub fn exists() -> bool {
        false
    }

    #[cfg(target_os = "android")]
    pub fn permitted() -> bool {
        camera::permitted()
    }
    #[cfg(not(target_os = "android"))]
    pub fn permitted() -> bool {
        false
    }

    #[cfg(target_os = "android")]
    pub fn ask() {
        camera::ask();
    }
    #[cfg(not(target_os = "android"))]
    pub fn ask() {}

    #[cfg(target_os = "android")]
    pub fn start() -> Result<(), String> {
        camera::start()
    }
    #[cfg(not(target_os = "android"))]
    pub fn start() -> Result<(), String> {
        Err("no camera".into())
    }

    #[cfg(target_os = "android")]
    pub fn stop() {
        camera::stop();
    }
    #[cfg(not(target_os = "android"))]
    pub fn stop() {}

    #[cfg(target_os = "android")]
    pub fn latest(after: u64) -> Option<(u64, Frame)> {
        camera::latest(after).map(|(n, f)| {
            (
                n,
                Frame {
                    width: f.width,
                    height: f.height,
                    gray: f.gray,
                    rotation: f.rotation,
                },
            )
        })
    }
    #[cfg(not(target_os = "android"))]
    pub fn latest(_after: u64) -> Option<(u64, Frame)> {
        None
    }
}

/// The centre square of the frame, turned upright and brought to `side` pixels, in BGRA.
pub fn preview(f: &Frame, side: usize) -> Vec<u8> {
    let sq = f.width.min(f.height);
    let (x0, y0) = ((f.width - sq) / 2, (f.height - sq) / 2);
    let mut out = vec![255u8; side * side * 4];
    for y in 0..side {
        for x in 0..side {
            // (u, v): the point of the upright square; turned back into the sensor's square.
            let (u, v) = (x * sq / side, y * sq / side);
            let (sx, sy) = match f.rotation {
                90 => (v, sq - 1 - u),
                180 => (sq - 1 - u, sq - 1 - v),
                270 => (sq - 1 - v, u),
                _ => (u, v),
            };
            let g = f.gray[(y0 + sy) * f.width + x0 + sx];
            let o = (y * side + x) * 4;
            out[o] = g;
            out[o + 1] = g;
            out[o + 2] = g;
        }
    }
    out
}

/// Whether a QR's text is what the camera looks for.
fn accepts(for_: ScanFor, text: &str) -> bool {
    match for_ {
        ScanFor::Pair => cleis_places::pair::parse_scanned(text).is_some(),
        ScanFor::Totp => cleis_core::totp::Totp::parse(text).is_ok(),
    }
}

/// The QR looked for in the frame, at half size first (faster), then whole.
pub fn read(f: &Frame, for_: ScanFor) -> Option<String> {
    if f.width >= 960 {
        let (w, h) = (f.width / 2, f.height / 2);
        let mut half = vec![0u8; w * h];
        for y in 0..h {
            for x in 0..w {
                let i = 2 * y * f.width + 2 * x;
                let s = f.gray[i] as u16
                    + f.gray[i + 1] as u16
                    + f.gray[i + f.width] as u16
                    + f.gray[i + f.width + 1] as u16;
                half[y * w + x] = (s / 4) as u8;
            }
        }
        if let Some(t) = cleis_places::pair::read_qr_with(&half, w, h, w, |t| accepts(for_, t)) {
            return Some(t);
        }
    }
    cleis_places::pair::read_qr_with(&f.gray, f.width, f.height, f.width, |t| accepts(for_, t))
}

/// The captures' frame (`--pair camera`): a screen with a QR-like pattern (finder squares and
/// modules drawn from a fixed seed: read as nothing) on a dim desk, turned like a sensor.
pub fn demo_frame() -> Frame {
    let (w, h) = (1280usize, 720usize);
    let mut gray = vec![0u8; w * h];
    let (n, m) = (29usize, 14usize);
    let (ox, oy) = ((w - n * m) / 2, (h - n * m) / 2);
    let mut seed = 0x2545_f491_u32;
    let mut cells = vec![false; n * n];
    for c in cells.iter_mut() {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        *c = seed.is_multiple_of(2);
    }
    let finder = |x: usize, y: usize| -> Option<bool> {
        for (fx, fy) in [(0, 0), (n - 7, 0), (0, n - 7)] {
            if (fx..fx + 7).contains(&x) && (fy..fy + 7).contains(&y) {
                let (dx, dy) = (x - fx, y - fy);
                let ring = dx == 0 || dy == 0 || dx == 6 || dy == 6;
                let core = (2..=4).contains(&dx) && (2..=4).contains(&dy);
                return Some(ring || core);
            }
        }
        None
    };
    for y in 0..h {
        for x in 0..w {
            // The desk, a little lighter towards the middle; the screen around the code.
            let (cx, cy) = (x as i32 - w as i32 / 2, y as i32 - h as i32 / 2);
            let mut g = (70 - (cx.abs() + cy.abs()) / 24).clamp(30, 70) as u8;
            if cx.abs() < 330 && cy.abs() < 290 {
                g = 205;
            }
            if x >= ox && y >= oy && (x - ox) / m < n && (y - oy) / m < n {
                let (mx, my) = ((x - ox) / m, (y - oy) / m);
                let dark = finder(mx, my).unwrap_or(cells[my * n + mx]);
                g = if dark { 28 } else { 222 };
            }
            gray[y * w + x] = g;
        }
    }
    Frame {
        width: w,
        height: h,
        gray,
        rotation: 90,
    }
}

/// What the camera looks for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ScanFor {
    /// The computer's QR on the first screen (85a).
    Pair,
    /// An item's 2FA key (78b): an `otpauth://` QR, in the 2FA sheet of the item's form.
    Totp,
}

impl MobileApp {
    /// What the screen shown wants the camera for (`None`: nothing).
    fn scan_wanted(&self) -> Option<ScanFor> {
        if self.camera_stand_in.is_none() && !source::exists() {
            return None;
        }
        match &self.phase {
            Phase::Welcome(w)
                if w.join.is_none()
                    && w.browse.is_none()
                    && w.pair.is_none()
                    && w.waiting.is_none() =>
            {
                Some(ScanFor::Pair)
            }
            Phase::Main(s) if matches!(s.sheet, Some(crate::app::Sheet::ScanTotp)) => {
                Some(ScanFor::Totp)
            }
            _ => None,
        }
    }

    /// At each drawing: the camera runs while a screen wants it (D-294, D-295).
    pub fn follow_scan(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let wanted = self.scan_wanted();
        if self.scan.as_ref().map(|s| s.for_) != wanted {
            self.scan = None;
        }
        let Some(for_) = wanted else { return };
        if self.scan.is_some() {
            return;
        }
        let stand_in = self.camera_stand_in.clone();
        let permitted = stand_in.is_some() || source::permitted();
        let mut scan = Scan {
            cam: Cam::Asking,
            for_,
            seq: 0,
            image: None,
            old: Vec::new(),
            reading: Arc::new(AtomicBool::new(false)),
            found: Arc::new(Mutex::new(None)),
            stop: Arc::new(AtomicBool::new(false)),
            stand_in,
        };
        if permitted {
            scan.cam = turn_on(&scan);
        } else {
            source::ask();
        }
        let stop = scan.stop.clone();
        self.scan = Some(Box::new(scan));
        cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(100))
                    .await;
                if stop.load(Ordering::Relaxed) {
                    return;
                }
                if this
                    .update_in(cx, |this, window, cx| this.scan_tick(window, cx))
                    .is_err()
                {
                    return;
                }
            }
        })
        .detach();
    }

    /// The camera's box tapped while the camera is refused or still asked about.
    pub fn scan_tapped(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(s) = &self.scan
            && s.cam == Cam::Asking
        {
            source::ask();
            return;
        }
        match self.scan.as_ref().map(|s| s.for_) {
            Some(ScanFor::Totp) => self.set(cx, |s| s.sheet = None),
            _ => self.open_pair(window, cx),
        }
    }

    /// The text read by the camera, where it was wanted.
    fn scanned(
        &mut self,
        for_: ScanFor,
        text: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.scan = None;
        match for_ {
            ScanFor::Pair => {
                self.open_pair(window, cx);
                if let Phase::Welcome(w) = &mut self.phase
                    && let Some(f) = &w.pair
                {
                    f.input
                        .update(cx, |i, cx| i.set_value(text.clone(), window, cx));
                }
                self.pair_continue(cx);
            }
            ScanFor::Totp => {
                if let Some(s) = self.session() {
                    s.sheet = None;
                    if let Some(f) = &s.edit {
                        let input = f.totp.clone();
                        input.update(cx, |i, cx| i.set_value(text.clone(), window, cx));
                    }
                    s.toast = Some(tr("2FA key read").into());
                }
                cx.notify();
            }
        }
    }

    /// A tenth of a second: the answer to the question, the latest frame, the QR found.
    pub fn scan_tick(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(s) = &mut self.scan else { return };
        for old in s.old.drain(..) {
            let _ = window.drop_image(old);
        }
        if s.cam == Cam::Asking && (s.stand_in.is_some() || source::permitted()) {
            s.cam = turn_on(s);
            cx.notify();
        }
        if s.cam != Cam::On {
            return;
        }
        let found = s.found.lock().ok().and_then(|mut f| f.take());
        if let Some(text) = found {
            let for_ = s.for_;
            self.scanned(for_, text, window, cx);
            return;
        }
        let next = match &s.stand_in {
            Some(si) => si
                .lock()
                .ok()
                .and_then(|mut f| f.take())
                .map(|f| (s.seq + 1, f)),
            None => source::latest(s.seq),
        };
        let Some((n, frame)) = next else { return };
        s.seq = n;
        if frame.width == 0 || frame.height == 0 || frame.gray.len() < frame.width * frame.height {
            return;
        }
        let bgra = preview(&frame, SHOWN);
        if let Some(img) = image::RgbaImage::from_raw(SHOWN as u32, SHOWN as u32, bgra) {
            let r = Arc::new(RenderImage::new(vec![image::Frame::new(img)]));
            if let Some(old) = s.image.replace(r) {
                s.old.push(old);
            }
        }
        if !s.reading.swap(true, Ordering::AcqRel) {
            let (reading, found, for_) = (s.reading.clone(), s.found.clone(), s.for_);
            std::thread::spawn(move || {
                if let Some(t) = read(&frame, for_)
                    && let Ok(mut f) = found.lock()
                {
                    *f = Some(t);
                }
                reading.store(false, Ordering::Release);
            });
        }
        cx.notify();
    }
}

fn turn_on(s: &Scan) -> Cam {
    if s.stand_in.is_some() {
        return Cam::On;
    }
    match source::start() {
        Ok(()) => Cam::On,
        Err(e) => {
            log_off(&e);
            Cam::Off(e.into())
        }
    }
}

#[cfg(target_os = "android")]
fn log_off(e: &str) {
    log::warn!("camera: {e}");
}
#[cfg(not(target_os = "android"))]
fn log_off(_: &str) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_turns_the_frame_upright() {
        // A 4 × 2 frame whose left column is dark: turned 90°, the dark side is on top.
        let mut gray = vec![200u8; 8];
        gray[1] = 10;
        gray[5] = 10;
        let f = Frame {
            width: 4,
            height: 2,
            gray,
            rotation: 90,
        };
        let p = preview(&f, 2);
        assert_eq!((p[0], p[4]), (10, 10));
        assert_eq!((p[8], p[12]), (200, 200));
        let p0 = preview(
            &Frame {
                rotation: 0,
                ..f.clone()
            },
            2,
        );
        assert_eq!((p0[0], p0[4], p0[8], p0[12]), (10, 200, 10, 200));
    }
}
