//! A file's video track: its samples (MP4 / MOV or Matroska / WebM), read and decoded in order.

use craft_media::CodecParams;
use craft_video::{TrackDecoder, TrackDecoderOptions};

use crate::{Bytes, Frame};

/// One sample of the track, in decode order.
#[derive(Clone, Copy, Debug)]
pub struct Sample {
    /// Presentation time, seconds.
    pub time: f64,
    /// The timestamp handed to the decoder (the container's ticks).
    pub pts: i64,
    pub key: bool,
}

enum Container {
    Mp4(Box<craft_media::isobmff::Mp4File>),
    Mkv(Box<craft_media::matroska::MkvFile>),
}

pub struct Track {
    file: Container,
    index: usize,
    pub params: CodecParams,
    pub samples: Vec<Sample>,
    pub width: u32,
    pub height: u32,
    pub duration: f64,
}

/// The file's video track, if it has one it can decode.
pub fn open(bytes: &Bytes, ext: &str) -> Result<Option<Track>, String> {
    let head = &bytes[..bytes.len().min(16)];
    let mkv = head.starts_with(&[0x1A, 0x45, 0xDF, 0xA3]) || matches!(ext, "mkv" | "webm");
    if mkv {
        let f = craft_media::matroska::open(bytes.clone()).map_err(|e| e.to_string())?;
        let Some(i) = f.track_of_kind(craft_media::matroska::TrackKind::Video) else {
            return Ok(None);
        };
        let t = &f.tracks[i];
        let (num, den) = t.timebase;
        let secs = |pts: i64| pts as f64 * num as f64 / den.max(1) as f64;
        let samples = t
            .samples
            .iter()
            .map(|s| Sample {
                time: secs(s.pts),
                pts: s.pts,
                key: s.keyframe,
            })
            .collect::<Vec<_>>();
        let (width, height) = t
            .video
            .as_ref()
            .map_or((0, 0), |v| (v.pixel_width, v.pixel_height));
        let duration = f
            .duration_ns()
            .map(|n| n as f64 / 1e9)
            .unwrap_or_else(|| samples.iter().map(|s| s.time).fold(0., f64::max));
        let params = t.codec_params();
        return Ok(Some(Track {
            file: Container::Mkv(Box::new(f)),
            index: i,
            params,
            samples,
            width,
            height,
            duration,
        }));
    }
    let Ok(f) = craft_media::isobmff::open(bytes.clone()) else {
        return Ok(None);
    };
    let Some(i) = f.track_of_kind(craft_media::isobmff::TrackKind::Video) else {
        return Ok(None);
    };
    let t = &f.tracks[i];
    let scale = t.timescale.max(1) as f64;
    let samples = t
        .samples
        .iter()
        .map(|s| Sample {
            time: (s.pts + t.edit_offset) as f64 / scale,
            pts: s.pts,
            key: s.is_sync,
        })
        .collect::<Vec<_>>();
    let params = t.codec_params();
    let (width, height) = t.video().map_or((t.width, t.height), |v| {
        (u32::from(v.width), u32::from(v.height))
    });
    let duration = if f.timescale > 0 && f.duration > 0 {
        f.duration as f64 / f.timescale as f64
    } else {
        t.duration as f64 / scale
    };
    Ok(Some(Track {
        file: Container::Mp4(Box::new(f)),
        index: i,
        params,
        samples,
        width,
        height,
        duration,
    }))
}

impl Track {
    pub fn codec_name(&self) -> String {
        match self.params.codec.name() {
            "H.264 / AVC" | "AVC" | "H.264" => "H.264".into(),
            n => n.to_owned(),
        }
    }

    pub fn fps(&self) -> f32 {
        if self.duration > 0. && self.samples.len() > 1 {
            (self.samples.len() as f64 / self.duration) as f32
        } else {
            0.
        }
    }

    pub fn read(&self, bytes: &Bytes, i: usize) -> Result<Vec<u8>, String> {
        match &self.file {
            Container::Mp4(f) => f
                .read_sample(bytes, self.index, i)
                .map_err(|e| e.to_string()),
            Container::Mkv(f) => f
                .read_sample(bytes, self.index, i)
                .map_err(|e| e.to_string()),
        }
    }

    /// A decoder for the track (frames threads, draft mode: playback only).
    pub fn decoder(&self) -> Result<TrackDecoder, String> {
        TrackDecoder::with_options(
            &self.params,
            TrackDecoderOptions {
                threads: None,
                draft: true,
            },
        )
        .map_err(|e| e.to_string())
    }

    /// The key sample a decode for `time` starts from.
    pub fn key_before(&self, time: f64) -> usize {
        let mut at = 0;
        for (i, s) in self.samples.iter().enumerate() {
            if s.key && s.time <= time + 1e-6 {
                at = i;
            }
        }
        at
    }

    /// The time of a decoder's frame (by the timestamp it was given).
    pub fn time_of(&self, pts: Option<i64>) -> f64 {
        let Some(p) = pts else { return 0. };
        self.samples
            .iter()
            .find(|s| s.pts == p)
            .map_or(0., |s| s.time)
    }

    /// The picture shown at `time`.
    pub fn picture_at(&self, bytes: &Bytes, time: f64, max_w: u32) -> Result<Frame, String> {
        let mut dec = self.decoder()?;
        let start = self.key_before(time);
        let mut best: Option<Frame> = None;
        let take = |frames: Vec<craft_video::frame::VideoFrame>, best: &mut Option<Frame>| {
            for f in frames {
                let t = self.time_of(f.pts);
                if t <= time + 1e-3 && best.as_ref().is_none_or(|b| t >= b.time) {
                    let (w, h, bgra) = crate::convert::bgra(&f, max_w);
                    *best = Some(Frame {
                        width: w,
                        height: h,
                        bgra,
                        time: t,
                    });
                }
            }
        };
        for i in start..self.samples.len() {
            if self.samples[i].time > time + 1.0 {
                break;
            }
            let data = self.read(bytes, i)?;
            let frames = dec
                .decode(&data, self.samples[i].pts)
                .map_err(|e| e.to_string())?;
            take(frames, &mut best);
        }
        take(dec.flush().map_err(|e| e.to_string())?, &mut best);
        best.ok_or_else(|| "No picture at that time".into())
    }
}
