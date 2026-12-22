//! Cleis media (D-202, mockups 64d, 64e): a video or a sound file of the Library played in Cleis,
//! with Cleis' own controls.
//!
//! The containers (MP4 / MOV, Matroska / WebM) and the codecs (H.264, HEVC, VP9, AV1; AAC, MP3,
//! FLAC, ALAC, Opus, Vorbis, PCM…) are the clean-room pure-Rust ones of the Craft apps
//! (`craft-media`, `craft-video`, `craft-audio`, MIT OR Apache-2.0). On top of them this crate
//! keeps a clock, decodes ahead on its own threads, turns pictures into BGRA for the screen and
//! hands sound to the system (`cpal`, on Windows and macOS).
//!
//! The file is read from memory: a Library file is decrypted into it, never written out in clear.

use std::sync::Arc;

mod convert;
mod player;
mod sound;
pub mod subtitles;
mod video;

pub use player::{Clock, Player};

/// What a media file holds.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Info {
    /// Seconds.
    pub duration: f64,
    pub video: Option<VideoInfo>,
    pub audio: Option<AudioInfo>,
    /// The names of its sound tracks (`Stereo`, `English`…), in order.
    pub audio_tracks: Vec<String>,
}

impl Info {
    /// The film's own size, or `None` for a sound.
    pub fn picture_size(&self) -> Option<(f32, f32)> {
        self.video
            .as_ref()
            .filter(|v| v.width > 0 && v.height > 0)
            .map(|v| (v.width as f32, v.height as f32))
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct VideoInfo {
    pub width: u32,
    pub height: u32,
    pub codec: String,
    /// Pictures per second.
    pub fps: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct AudioInfo {
    pub codec: String,
    pub rate: u32,
    pub channels: u16,
    /// Bits per second, from the file's size and length (an estimate for a video).
    pub bitrate: Option<u32>,
}

/// A picture ready for the screen: BGRA, rows `width * 4` bytes apart.
#[derive(Clone, Debug)]
pub struct Frame {
    pub width: u32,
    pub height: u32,
    pub bgra: Vec<u8>,
    /// Seconds from the start.
    pub time: f64,
}

/// The file's bytes, shared between the threads that read it.
pub type Bytes = Arc<Vec<u8>>;

/// What the file holds (container headers; a sound file without a length is decoded to count).
pub fn probe(bytes: &Bytes, ext: &str) -> Result<Info, String> {
    let mut info = Info::default();
    if let Some(v) = video::open(bytes, ext)? {
        info.duration = v.duration;
        info.video = Some(VideoInfo {
            width: v.width,
            height: v.height,
            codec: v.codec_name(),
            fps: v.fps(),
        });
    }
    if let Ok(dec) = craft_audio::Decoder::open(
        bytes.clone(),
        Some(ext),
        &craft_audio::DecodeOptions::default(),
    ) {
        let a = dec.info();
        let secs = a.duration_secs();
        if info.duration <= 0. {
            info.duration = secs;
        }
        let bitrate =
            (secs > 0. && info.video.is_none()).then(|| (bytes.len() as f64 * 8. / secs) as u32);
        info.audio = Some(AudioInfo {
            codec: a.codec.name().to_owned(),
            rate: a.sample_rate,
            channels: a.channels,
            bitrate,
        });
        info.audio_tracks = craft_audio::tracks_of(bytes.clone(), Some(ext))
            .map(|t| {
                t.iter()
                    .map(|t| match t.channels {
                        Some(1) => "Mono".to_owned(),
                        Some(2) => "Stereo".to_owned(),
                        Some(n) => format!("{n} channels"),
                        None => t.codec.name().to_owned(),
                    })
                    .collect()
            })
            .unwrap_or_default();
    }
    if info.video.is_none() && info.audio.is_none() {
        return Err("This file holds neither pictures nor sound Cleis can read".into());
    }
    Ok(info)
}

/// The loudness of a sound file in `buckets` slices, 0 to 1 (its waveform).
pub fn peaks(bytes: &Bytes, ext: &str, buckets: usize) -> Result<Vec<f32>, String> {
    let mut dec = craft_audio::Decoder::open(
        bytes.clone(),
        Some(ext),
        &craft_audio::DecodeOptions::default(),
    )
    .map_err(|e| e.to_string())?;
    let total = dec.info().frames.max(1);
    let per = (total as f64 / buckets.max(1) as f64).max(1.);
    let mut out = vec![0f32; buckets.max(1)];
    let mut at = 0u64;
    while let Some(block) = dec.next_block().map_err(|e| e.to_string())? {
        let n = block.channels.first().map_or(0, |c| c.len());
        for i in 0..n {
            let mut v = 0f32;
            for c in &block.channels {
                v = v.max(c[i].abs());
            }
            let b = ((at + i as u64) as f64 / per) as usize;
            if let Some(slot) = out.get_mut(b) {
                *slot = slot.max(v);
            }
        }
        at += n as u64;
    }
    let top = out.iter().copied().fold(0f32, f32::max);
    if top > 0. {
        for v in &mut out {
            *v /= top;
        }
    }
    Ok(out)
}

/// The picture at `time` seconds (a thumbnail of a video, a frame to copy), at most `max_w` wide.
pub fn picture_at(bytes: &Bytes, ext: &str, time: f64, max_w: u32) -> Result<Frame, String> {
    let v = video::open(bytes, ext)?.ok_or("This file has no pictures")?;
    v.picture_at(bytes, time, max_w)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(name: &str) -> Bytes {
        Arc::new(
            std::fs::read(format!("{}/tests/data/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap(),
        )
    }

    #[test]
    fn probes_video_and_sound() {
        let i = probe(&file("walkthrough.mp4"), "mp4").unwrap();
        let v = i.video.unwrap();
        assert_eq!((v.width, v.height, v.codec.as_str()), (640, 360, "H.264"));
        assert!((v.fps - 24.).abs() < 0.1, "{}", v.fps);
        assert!((i.duration - 4.).abs() < 0.1, "{}", i.duration);
        let a = i.audio.unwrap();
        assert_eq!((a.rate, a.channels), (48000, 2));
        for (name, secs) in [
            ("interview.m4a", 8.),
            ("voice-over.mp3", 5.),
            ("ambience.flac", 3.),
            ("room-tone.wav", 1.5),
        ] {
            let ext = name.rsplit('.').next().unwrap();
            let i = probe(&file(name), ext).unwrap();
            assert!(i.video.is_none());
            assert!((i.duration - secs).abs() < 0.15, "{name}: {}", i.duration);
            assert!(i.audio.unwrap().bitrate.is_some());
        }
    }

    #[test]
    fn waveform_and_picture() {
        let p = peaks(&file("interview.m4a"), "m4a", 120).unwrap();
        assert_eq!(p.len(), 120);
        assert!(p.iter().any(|v| *v > 0.9) && p.iter().any(|v| *v < 0.5));
        let f = picture_at(&file("walkthrough.mp4"), "mp4", 2.0, 320).unwrap();
        assert_eq!((f.width, f.height), (320, 180));
        assert!((f.time - 2.0).abs() < 0.05, "{}", f.time);
        // The sun: a warm pixel where it stands at 2 s (x ≈ 80 + 60 t + 60, y ≈ 150 - 12 t + 60).
        let (x, y) = (
            ((80. + 120. + 60.) / 2.) as usize,
            ((150. - 24. + 60.) / 2.) as usize,
        );
        let px = &f.bgra[(y * 320 + x) * 4..][..4];
        assert!(px[2] > 180 && px[0] < 160, "{px:?}");
    }
}
