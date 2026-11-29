//! Inline formatting of a Library block (D-151): the text keeps light marks, the way Notion's
//! Markdown shortcuts or Bear do — `**bold**`, `*italic*`, `~~struck~~`, `` `code` ``,
//! `[text](https://…)` — and a block that does not have the keyboard is drawn with the marks
//! applied and hidden. Bare web addresses become links.
//!
//! [`parse`] gives the shown text, its styled runs, and for every shown character the offset of
//! the same character in the written text, so a click on the drawn text puts the cursor at the
//! right place in the box.

/// Style of a run of shown text.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Style {
    pub bold: bool,
    pub italic: bool,
    pub strike: bool,
    pub code: bool,
}

/// A run of shown text (byte range in [`Parsed::text`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Run {
    pub range: std::ops::Range<usize>,
    pub style: Style,
    /// Address of a link.
    pub link: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Parsed {
    /// The text as shown, marks removed.
    pub text: String,
    pub runs: Vec<Run>,
    /// For each byte of `text` that starts a character: the byte offset of that character in
    /// the written text; one more entry for the end.
    map: Vec<(usize, usize)>,
}

impl Parsed {
    /// Byte offset in the written text of the shown byte offset `shown` (a click on the text).
    pub fn source_offset(&self, shown: usize) -> usize {
        match self.map.binary_search_by_key(&shown, |(s, _)| *s) {
            Ok(i) => self.map[i].1,
            Err(i) => self.map.get(i.saturating_sub(1)).map_or(0, |m| m.1),
        }
    }
}

const MARKS: [(&str, u8); 4] = [("**", 0), ("~~", 2), ("*", 1), ("_", 1)];

/// Reads the marks of `src`.
pub fn parse(src: &str) -> Parsed {
    let mut out = Parsed::default();
    let mut style = Style::default();
    let mut i = 0;
    let b = src.as_bytes();
    let mut run_start = 0;
    let mut run_style = style;
    let mut link: Option<String> = None;
    let flush = |out: &mut Parsed, start: &mut usize, st: Style, link: &Option<String>| {
        if out.text.len() > *start {
            out.runs.push(Run {
                range: *start..out.text.len(),
                style: st,
                link: link.clone(),
            });
        }
        *start = out.text.len();
    };
    while i < src.len() {
        // Code: everything to the closing backtick is plain.
        if b[i] == b'`'
            && !style.code
            && let Some(end) = src[i + 1..].find('`')
        {
            {
                flush(&mut out, &mut run_start, run_style, &link);
                for (k, ch) in src[i + 1..i + 1 + end].char_indices() {
                    out.map.push((out.text.len(), i + 1 + k));
                    out.text.push(ch);
                }
                out.runs.push(Run {
                    range: run_start..out.text.len(),
                    style: Style {
                        code: true,
                        ..style
                    },
                    link: None,
                });
                run_start = out.text.len();
                i += end + 2;
                continue;
            }
        }
        // Link: [text](address)
        if b[i] == b'['
            && link.is_none()
            && let Some(close) = src[i..].find("](")
            && let Some(end) = src[i + close..].find(')')
        {
            let label = &src[i + 1..i + close];
            let addr = &src[i + close + 2..i + close + end];
            if !label.is_empty() && !addr.contains(' ') && !label.contains('\n') {
                flush(&mut out, &mut run_start, run_style, &link);
                for (k, ch) in label.char_indices() {
                    out.map.push((out.text.len(), i + 1 + k));
                    out.text.push(ch);
                }
                out.runs.push(Run {
                    range: run_start..out.text.len(),
                    style,
                    link: Some(addr.to_owned()),
                });
                run_start = out.text.len();
                i += close + end + 1;
                continue;
            }
        }
        // Bare web address.
        if (src[i..].starts_with("https://") || src[i..].starts_with("http://"))
            && link.is_none()
            && (i == 0 || !b[i - 1].is_ascii_alphanumeric())
        {
            let end = src[i..]
                .find(|c: char| c.is_whitespace())
                .map_or(src.len(), |e| i + e);
            let addr = src[i..end].trim_end_matches(['.', ',', ')', ';', ':']);
            flush(&mut out, &mut run_start, run_style, &link);
            for (k, ch) in addr.char_indices() {
                out.map.push((out.text.len(), i + k));
                out.text.push(ch);
            }
            out.runs.push(Run {
                range: run_start..out.text.len(),
                style,
                link: Some(addr.to_owned()),
            });
            run_start = out.text.len();
            i += addr.len();
            continue;
        }
        let mut matched = false;
        for (m, which) in MARKS {
            if !src[i..].starts_with(m) {
                continue;
            }
            let on = match which {
                0 => style.bold,
                1 => style.italic,
                _ => style.strike,
            };
            // Opening needs a closing mark further on and text right after; `_` only at a word's
            // edge (snake_case stays as written).
            let after = src[i + m.len()..].chars().next();
            let before = src[..i].chars().next_back();
            let word_edge = m != "_"
                || if on {
                    after.is_none_or(|c| !c.is_alphanumeric())
                } else {
                    before.is_none_or(|c| !c.is_alphanumeric())
                };
            let opens = !on
                && after.is_some_and(|c| !c.is_whitespace())
                && src[i + m.len()..].contains(m)
                && word_edge;
            let closes = on && before.is_some_and(|c| !c.is_whitespace()) && word_edge;
            if opens || closes {
                flush(&mut out, &mut run_start, run_style, &link);
                match which {
                    0 => style.bold = !on,
                    1 => style.italic = !on,
                    _ => style.strike = !on,
                }
                run_style = style;
                i += m.len();
                matched = true;
                break;
            }
        }
        if matched {
            continue;
        }
        let ch = src[i..].chars().next().unwrap_or(' ');
        out.map.push((out.text.len(), i));
        out.text.push(ch);
        i += ch.len_utf8();
    }
    flush(&mut out, &mut run_start, run_style, &link);
    out.map.push((out.text.len(), src.len()));
    let _ = &mut link;
    out
}

/// Wraps `range` of `src` in a mark (Ctrl+B, Ctrl+I…), or takes the mark away when the range
/// already has it. Returns the new text and the new range of the same words.
pub fn toggle_mark(
    src: &str,
    range: std::ops::Range<usize>,
    mark: &str,
) -> (String, std::ops::Range<usize>) {
    let (a, b) = (range.start.min(src.len()), range.end.min(src.len()));
    let m = mark.len();
    if a >= m && src[..a].ends_with(mark) && src[b..].starts_with(mark) {
        let s = format!("{}{}{}", &src[..a - m], &src[a..b], &src[b + m..]);
        return (s, a - m..b - m);
    }
    let inner = &src[a..b];
    if inner.len() >= 2 * m && inner.starts_with(mark) && inner.ends_with(mark) {
        let s = format!("{}{}{}", &src[..a], &inner[m..inner.len() - m], &src[b..]);
        return (s, a..b - 2 * m);
    }
    let s = format!("{}{mark}{inner}{mark}{}", &src[..a], &src[b..]);
    (s, a + m..b + m)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_are_hidden_and_mapped() {
        let p = parse("a **bold** and *it* `x*y` ~~no~~");
        assert_eq!(p.text, "a bold and it x*y no");
        let bold = p.runs.iter().find(|r| r.style.bold).unwrap();
        assert_eq!(&p.text[bold.range.clone()], "bold");
        let code = p.runs.iter().find(|r| r.style.code).unwrap();
        assert_eq!(&p.text[code.range.clone()], "x*y");
        // "b" of bold is at 4 in the written text.
        assert_eq!(p.source_offset(2), 4);
        assert_eq!(
            p.source_offset(p.text.len()),
            "a **bold** and *it* `x*y` ~~no~~".len()
        );
    }

    #[test]
    fn links_and_plain_stars() {
        let p =
            parse("see [the brief](https://example-print.com/b) or https://example-hotels.com.");
        assert_eq!(p.text, "see the brief or https://example-hotels.com.");
        let links: Vec<_> = p.runs.iter().filter_map(|r| r.link.clone()).collect();
        assert_eq!(
            links,
            vec![
                "https://example-print.com/b".to_string(),
                "https://example-hotels.com".to_string()
            ]
        );
        assert_eq!(parse("2 * 3 = 6").text, "2 * 3 = 6");
        assert_eq!(parse("file_name_here").text, "file_name_here");
        assert_eq!(parse("é **à**").text, "é à");
    }

    #[test]
    fn toggling_a_mark() {
        let (s, r) = toggle_mark("make this bold", 5..9, "**");
        assert_eq!(s, "make **this** bold");
        assert_eq!(&s[r.clone()], "this");
        let (s2, r2) = toggle_mark(&s, r, "**");
        assert_eq!(s2, "make this bold");
        assert_eq!(&s2[r2], "this");
    }
}
