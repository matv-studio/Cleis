//! Subtitles beside a video (`.srt`, `.vtt` of the same name in its folder).

/// One line of subtitles and when it shows, seconds.
#[derive(Clone, Debug, PartialEq)]
pub struct Cue {
    pub start: f64,
    pub end: f64,
    pub text: String,
}

/// `00:01:02,500` or `01:02.500` in seconds.
fn time(s: &str) -> Option<f64> {
    let s = s.trim().replace(',', ".");
    let parts: Vec<&str> = s.split(':').collect();
    let (h, m, sec) = match parts.as_slice() {
        [h, m, s] => (
            h.parse::<f64>().ok()?,
            m.parse::<f64>().ok()?,
            s.parse::<f64>().ok()?,
        ),
        [m, s] => (0., m.parse::<f64>().ok()?, s.parse::<f64>().ok()?),
        _ => return None,
    };
    Some(h * 3600. + m * 60. + sec)
}

/// The cues of an SRT or WebVTT file (tags such as `<i>` taken out).
pub fn parse(text: &str) -> Vec<Cue> {
    let text = text.trim_start_matches('\u{feff}').replace("\r\n", "\n");
    let mut out = vec![];
    for block in text.split("\n\n") {
        let mut lines = block.lines().skip_while(|l| !l.contains("-->"));
        let Some(head) = lines.next() else { continue };
        let mut sides = head.split("-->");
        let (Some(a), Some(b)) = (sides.next(), sides.next()) else {
            continue;
        };
        // WebVTT settings come after the end time.
        let b = b.split_whitespace().next().unwrap_or("");
        let (Some(start), Some(end)) = (time(a), time(b)) else {
            continue;
        };
        let mut t = lines.collect::<Vec<_>>().join("\n");
        while let (Some(i), Some(j)) = (t.find('<'), t.find('>')) {
            if j < i {
                break;
            }
            t.replace_range(i..=j, "");
        }
        if !t.trim().is_empty() {
            out.push(Cue {
                start,
                end,
                text: t.trim().to_owned(),
            });
        }
    }
    out.sort_by(|a, b| a.start.total_cmp(&b.start));
    out
}

/// The text shown at `t`.
pub fn at(cues: &[Cue], t: f64) -> Option<&str> {
    cues.iter()
        .find(|c| c.start <= t && t < c.end)
        .map(|c| c.text.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn srt_and_vtt() {
        let srt = "1\r\n00:00:01,000 --> 00:00:02,500\r\n— The lobby, <i>first light</i>.\r\n\r\n2\r\n00:00:03,000 --> 00:00:04,000\r\nRooftop.\r\n";
        let c = parse(srt);
        assert_eq!(c.len(), 2);
        assert_eq!(at(&c, 1.5), Some("— The lobby, first light."));
        assert_eq!(at(&c, 2.7), None);
        let vtt = "WEBVTT\n\n00:01.000 --> 00:02.000 align:center\nHello\n";
        assert_eq!(parse(vtt)[0].start, 1.);
    }
}
