//! A decoded picture (planar YCbCr, RGB or gray, 8 to 16 bits) to BGRA for the screen, scaled down
//! to at most a given width on the way (nearest sample: playback, not export).

use craft_video::frame::{ColorFamily, Samples, VideoFrame};

/// `frame` as BGRA, at most `max_w` wide (its shape kept).
pub fn bgra(frame: &VideoFrame, max_w: u32) -> (u32, u32, Vec<u8>) {
    let (w, h) = (frame.width(), frame.height());
    let (ow, oh) = if max_w > 0 && w > max_w {
        (max_w, ((h as u64 * max_w as u64) / w as u64).max(1) as u32)
    } else {
        (w, h)
    };
    let mut out = vec![0u8; ow as usize * oh as usize * 4];
    let planes = frame.planes();
    let depth = frame.bit_depth();
    let sample = |p: usize, x: u32, y: u32| -> i32 {
        let Some(pl) = planes.get(p) else { return 0 };
        let x = x.min(pl.width().saturating_sub(1)) as usize;
        let y = y.min(pl.height().saturating_sub(1)) as usize;
        let i = y * pl.stride() + x;
        match pl.samples() {
            Samples::U8(v) => v.get(i).copied().map_or(0, i32::from),
            Samples::U16(v) => v
                .get(i)
                .copied()
                .map_or(0, |s| i32::from(s >> (depth.saturating_sub(8)))),
        }
    };
    let sub = frame.subsampling();
    let full = frame.color.full_range;
    // BT.709 for HD (and when the stream says 1), BT.601 otherwise; fixed point, 16 bits.
    let hd = frame.color.matrix == 1 || (frame.color.matrix == 2 && h >= 600);
    let (rv, gu, gv, bu) = if hd {
        (101_581, 12_083, 30_197, 119_669)
    } else {
        (91_881, 22_554, 46_802, 116_130)
    };
    let family = frame.family();
    for oy in 0..oh {
        let y = (oy as u64 * h as u64 / oh as u64) as u32;
        let row = &mut out[(oy * ow * 4) as usize..][..(ow * 4) as usize];
        for ox in 0..ow {
            let x = (ox as u64 * w as u64 / ow as u64) as u32;
            let (r, g, b) = match family {
                ColorFamily::Rgb => (sample(0, x, y), sample(1, x, y), sample(2, x, y)),
                ColorFamily::Gray => {
                    let v = sample(0, x, y);
                    (v, v, v)
                }
                ColorFamily::YCbCr => {
                    let mut yy = sample(0, x, y);
                    let cx = x >> sub.x;
                    let cy = y >> sub.y;
                    let mut u = sample(1, cx, cy) - 128;
                    let mut v = sample(2, cx, cy) - 128;
                    if !full {
                        // 16-235 / 16-240 to full range.
                        yy = ((yy - 16) * 76_309) >> 16;
                        u = (u * 74_565) >> 16;
                        v = (v * 74_565) >> 16;
                    }
                    let yy = yy << 16;
                    (
                        (yy + rv * v) >> 16,
                        (yy - gu * u - gv * v) >> 16,
                        (yy + bu * u) >> 16,
                    )
                }
            };
            let px = &mut row[(ox * 4) as usize..][..4];
            px[0] = b.clamp(0, 255) as u8;
            px[1] = g.clamp(0, 255) as u8;
            px[2] = r.clamp(0, 255) as u8;
            px[3] = 255;
        }
    }
    (ow, oh, out)
}
