//! Inline formatting of a Library block (D-151, D-153). A block's text is kept with light marks
//! — `**bold**`, `*italic*`, `~~struck~~`, `` `code` ``, `[text](https://…)`, and the tags
//! `<u>…</u>` (underline), `<c:red>…</c>` (colour), `<bg:red>…</bg>` (background), `<sz:l>…</sz>`
//! (size: s, l, xl) — and is never
//! shown with them: [`parse`] gives the shown text and its styled runs; [`Rich`] is the same text
//! while it is typed in (the box holds the shown text, the styles beside it) and writes the marks
//! back ([`Rich::to_source`]). When a mark cannot be written unambiguously the tags `<b>`, `<i>`,
//! `<s>`, `<code>` and backslash escapes are used. Bare web addresses become links.

use std::ops::Range;

/// The colours of text and backgrounds, as Notion has them.
pub const TONES: [&str; 9] = [
    "gray", "brown", "orange", "yellow", "green", "blue", "purple", "pink", "red",
];

fn tone_index(name: &str) -> Option<u8> {
    TONES.iter().position(|t| *t == name).map(|i| i as u8 + 1)
}

/// Style of a run of shown text. `color` and `bg`: 0 for none, else 1 + an index in [`TONES`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Style {
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
    pub code: bool,
    pub color: u8,
    pub bg: u8,
    /// Mockup 75b: the size of the words, 0 the block's own, else an index in [`SIZES`].
    pub size: u8,
}

/// Sizes the words can take (mockup 75b): Small, Large, Extra large, written `<sz:s>`…
pub const SIZES: [&str; 3] = ["s", "l", "xl"];

fn size_index(name: &str) -> Option<u8> {
    SIZES.iter().position(|x| *x == name).map(|i| i as u8 + 1)
}

impl Style {
    pub fn color_name(&self) -> Option<&'static str> {
        (self.color > 0).then(|| TONES[self.color as usize - 1])
    }
    pub fn bg_name(&self) -> Option<&'static str> {
        (self.bg > 0).then(|| TONES[self.bg as usize - 1])
    }
}

/// A run of shown text (byte range in [`Parsed::text`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Run {
    pub range: Range<usize>,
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
    /// Byte offset in the written text of the shown byte offset `shown`.
    pub fn source_offset(&self, shown: usize) -> usize {
        match self.map.binary_search_by_key(&shown, |(s, _)| *s) {
            Ok(i) => self.map[i].1,
            Err(i) => self.map.get(i.saturating_sub(1)).map_or(0, |m| m.1),
        }
    }
}

const MARKS: [(&str, u8); 4] = [("**", 0), ("~~", 2), ("*", 1), ("_", 1)];
/// Characters a backslash keeps as they are.
const ESCAPABLE: &str = "\\*_~`[]<>:";

/// Reads the marks of `src`.
pub fn parse(src: &str) -> Parsed {
    let mut out = Parsed::default();
    let mut style = Style::default();
    let mut i = 0;
    let b = src.as_bytes();
    let mut run_start = 0;
    let mut run_style = style;
    let flush = |out: &mut Parsed, start: &mut usize, st: Style| {
        if out.text.len() > *start {
            out.runs.push(Run {
                range: *start..out.text.len(),
                style: st,
                link: None,
            });
        }
        *start = out.text.len();
    };
    while i < src.len() {
        // A character kept as written.
        if b[i] == b'\\'
            && let Some(c) = src[i + 1..].chars().next()
            && ESCAPABLE.contains(c)
        {
            out.map.push((out.text.len(), i));
            out.text.push(c);
            i += 1 + c.len_utf8();
            continue;
        }
        // Tags.
        if b[i] == b'<'
            && let Some(end) = src[i..].find('>')
        {
            let tag = &src[i + 1..i + end];
            let mut st = style;
            let known = match tag {
                "b" | "/b" => {
                    st.bold = tag == "b";
                    true
                }
                "i" | "/i" => {
                    st.italic = tag == "i";
                    true
                }
                "s" | "/s" => {
                    st.strike = tag == "s";
                    true
                }
                "u" | "/u" => {
                    st.underline = tag == "u";
                    true
                }
                "code" | "/code" => {
                    st.code = tag == "code";
                    true
                }
                "/c" => {
                    st.color = 0;
                    true
                }
                "/bg" => {
                    st.bg = 0;
                    true
                }
                "/sz" => {
                    st.size = 0;
                    true
                }
                _ => {
                    if let Some(n) = tag.strip_prefix("c:").and_then(tone_index) {
                        st.color = n;
                        true
                    } else if let Some(n) = tag.strip_prefix("bg:").and_then(tone_index) {
                        st.bg = n;
                        true
                    } else if let Some(n) = tag.strip_prefix("sz:").and_then(size_index) {
                        st.size = n;
                        true
                    } else {
                        false
                    }
                }
            };
            if known {
                flush(&mut out, &mut run_start, run_style);
                style = st;
                run_style = style;
                i += end + 1;
                continue;
            }
        }
        // Code: everything to the closing backtick is plain.
        if b[i] == b'`'
            && !style.code
            && let Some(end) = src[i + 1..].find('`')
        {
            flush(&mut out, &mut run_start, run_style);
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
        // Link: [text](address), `\` keeping brackets in the text.
        if b[i] == b'['
            && let Some((label, addr, len)) = link_at(src, i)
        {
            flush(&mut out, &mut run_start, run_style);
            for (k, ch) in label {
                out.map.push((out.text.len(), k));
                out.text.push(ch);
            }
            out.runs.push(Run {
                range: run_start..out.text.len(),
                style,
                link: Some(addr),
            });
            run_start = out.text.len();
            i += len;
            continue;
        }
        // Bare web address.
        if !style.code
            && let Some(len) = bare_url(src, i)
        {
            flush(&mut out, &mut run_start, run_style);
            for (k, ch) in src[i..i + len].char_indices() {
                out.map.push((out.text.len(), i + k));
                out.text.push(ch);
            }
            out.runs.push(Run {
                range: run_start..out.text.len(),
                style,
                link: Some(src[i..i + len].to_owned()),
            });
            run_start = out.text.len();
            i += len;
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
                flush(&mut out, &mut run_start, run_style);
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
    flush(&mut out, &mut run_start, run_style);
    out.map.push((out.text.len(), src.len()));
    out
}

/// The link written at `i`: its text (each character with its offset), its address, and the
/// length written.
/// A link read: its text (each character with its offset), its address, its written length.
type LinkAt = (Vec<(usize, char)>, String, usize);

fn link_at(src: &str, i: usize) -> Option<LinkAt> {
    let mut label = vec![];
    let mut it = src[i + 1..].char_indices().peekable();
    let close = loop {
        let (k, ch) = it.next()?;
        let at = i + 1 + k;
        match ch {
            '\\' => {
                let (_, n) = *it.peek()?;
                if ESCAPABLE.contains(n) {
                    it.next();
                    label.push((at, n));
                } else {
                    label.push((at, ch));
                }
            }
            '\n' => return None,
            ']' if src[at + 1..].starts_with('(') => break at,
            _ => label.push((at, ch)),
        }
    };
    let end = src[close..].find(')')?;
    let addr = &src[close + 2..close + end];
    if label.is_empty() || addr.is_empty() || addr.contains(char::is_whitespace) {
        return None;
    }
    Some((label, addr.to_owned(), close + end + 1 - i))
}

/// Length of the web address starting at `i`, if one does.
fn bare_url(s: &str, i: usize) -> Option<usize> {
    let rest = &s[i..];
    if !(rest.starts_with("https://") || rest.starts_with("http://")) {
        return None;
    }
    if i > 0 && s.as_bytes()[i - 1].is_ascii_alphanumeric() {
        return None;
    }
    let end = rest.find(|c: char| c.is_whitespace()).unwrap_or(rest.len());
    let addr = rest[..end].trim_end_matches(['.', ',', ')', ';', ':']);
    (addr.len() > "https://".len()).then_some(addr.len())
}

/// One mark, for [`Rich::set`] and [`Rich::toggle`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Mark {
    Bold,
    Italic,
    Underline,
    Strike,
    Code,
    /// 0: none.
    Color(u8),
    Bg(u8),
    /// 0: the block's own size (mockup 75b).
    Size(u8),
    Link(Option<String>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Cell {
    ch: char,
    style: Style,
    link: Option<String>,
}

/// A block's text while it is typed in: the shown text and the style of each character.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Rich {
    cells: Vec<Cell>,
}

impl Rich {
    pub fn plain(text: &str) -> Self {
        Self {
            cells: text
                .chars()
                .map(|ch| Cell {
                    ch,
                    style: Style::default(),
                    link: None,
                })
                .collect(),
        }
    }

    pub fn from_source(src: &str) -> Self {
        let p = parse(src);
        let mut r = Self::plain(&p.text);
        for run in &p.runs {
            let (a, z) = (r.char_at(run.range.start), r.char_at(run.range.end));
            for c in &mut r.cells[a..z] {
                c.style = run.style;
                c.link = run.link.clone();
            }
        }
        r
    }

    pub fn text(&self) -> String {
        self.cells.iter().map(|c| c.ch).collect()
    }

    pub fn is_empty(&self) -> bool {
        self.cells.is_empty()
    }

    /// Length in bytes of the shown text.
    pub fn len(&self) -> usize {
        self.cells.iter().map(|c| c.ch.len_utf8()).sum()
    }

    /// Index of the character at byte `b` of the shown text.
    fn char_at(&self, b: usize) -> usize {
        let mut n = 0;
        for (i, c) in self.cells.iter().enumerate() {
            if n >= b {
                return i;
            }
            n += c.ch.len_utf8();
        }
        self.cells.len()
    }

    fn byte_at(&self, ch: usize) -> usize {
        self.cells[..ch.min(self.cells.len())]
            .iter()
            .map(|c| c.ch.len_utf8())
            .sum()
    }

    /// The styled runs of the shown text, bare web addresses as links.
    pub fn runs(&self) -> Vec<Run> {
        let cells = self.linked();
        let mut out: Vec<Run> = vec![];
        let mut at = 0;
        for c in &cells {
            let n = c.ch.len_utf8();
            match out.last_mut() {
                Some(r) if r.style == c.style && r.link == c.link && r.range.end == at => {
                    r.range.end += n
                }
                _ => out.push(Run {
                    range: at..at + n,
                    style: c.style,
                    link: c.link.clone(),
                }),
            }
            at += n;
        }
        out
    }

    /// The cells, bare web addresses outside links made links (as [`parse`] reads them).
    fn linked(&self) -> Vec<Cell> {
        let mut cells = self.cells.clone();
        let text = self.text();
        let mut i = 0;
        while i < text.len() {
            if let Some(len) = bare_url(&text, i) {
                let (a, z) = (self.char_at(i), self.char_at(i + len));
                if cells[a..z]
                    .iter()
                    .all(|c| c.link.is_none() && !c.style.code)
                {
                    let url = text[i..i + len].to_owned();
                    for c in &mut cells[a..z] {
                        c.link = Some(url.clone());
                    }
                }
                i += len;
            } else {
                i += text[i..].chars().next().map_or(1, char::len_utf8);
            }
        }
        cells
    }

    /// Style and link of the character before byte `b` (what typing there continues).
    pub fn style_at(&self, b: usize) -> Style {
        let i = self.char_at(b);
        if i == 0 {
            return self.cells.first().map(|c| c.style).unwrap_or_default();
        }
        self.cells[i - 1].style
    }

    /// What typing at character `i` gets: the style before, but code and links only inside.
    fn typed_style(&self, i: usize) -> (Style, Option<String>) {
        let Some(prev) = i.checked_sub(1).and_then(|p| self.cells.get(p)) else {
            let mut st = self.cells.first().map(|c| c.style).unwrap_or_default();
            st.code = false;
            return (st, None);
        };
        let next = self.cells.get(i);
        let mut st = prev.style;
        let mut link = prev.link.clone();
        if next.is_none_or(|n| !n.style.code) {
            st.code = false;
        }
        if next.is_none_or(|n| n.link != prev.link) {
            link = None;
        }
        (st, link)
    }

    /// Replaces bytes `range` of the shown text with `text`, styled `style` (or as typing there
    /// would be). Returns the byte range of the inserted text.
    pub fn replace(
        &mut self,
        range: Range<usize>,
        text: &str,
        style: Option<Style>,
    ) -> Range<usize> {
        let (a, z) = (self.char_at(range.start), self.char_at(range.end));
        let (st, link) = match style {
            Some(s) => (s, None),
            None => self.typed_style(a),
        };
        let new: Vec<Cell> = text
            .chars()
            .map(|ch| Cell {
                ch,
                style: st,
                link: link.clone(),
            })
            .collect();
        let n = new.len();
        self.cells.splice(a..z.max(a), new);
        self.byte_at(a)..self.byte_at(a + n)
    }

    /// Follows the box: `new` is its text now, the cursor at byte `cursor`. The change is found
    /// by what both texts share at their start and end; `pending` styles what was typed (Ctrl+B
    /// with nothing selected). Returns the byte range typed.
    pub fn follow(&mut self, new: &str, cursor: usize, pending: Option<Style>) -> Range<usize> {
        let old: Vec<char> = self.cells.iter().map(|c| c.ch).collect();
        let nw: Vec<char> = new.chars().collect();
        let cur = new[..cursor.min(new.len())].chars().count();
        let mut pre = 0;
        while pre < old.len() && pre < nw.len() && pre < cur && old[pre] == nw[pre] {
            pre += 1;
        }
        let mut suf = 0;
        while suf < old.len() - pre
            && suf < nw.len() - pre
            && old[old.len() - 1 - suf] == nw[nw.len() - 1 - suf]
        {
            suf += 1;
        }
        let ins: String = nw[pre..nw.len() - suf].iter().collect();
        let (a, z) = (self.byte_at(pre), self.byte_at(old.len() - suf));
        self.replace(a..z, &ins, pending)
    }

    pub fn slice(&self, range: Range<usize>) -> Self {
        let (a, z) = (self.char_at(range.start), self.char_at(range.end));
        Self {
            cells: self.cells[a..z.max(a)].to_vec(),
        }
    }

    pub fn append(&mut self, other: &Self) {
        self.cells.extend(other.cells.iter().cloned());
    }

    fn apply(c: &mut Cell, mark: &Mark, on: bool) {
        match mark {
            Mark::Bold => c.style.bold = on,
            Mark::Italic => c.style.italic = on,
            Mark::Underline => c.style.underline = on,
            Mark::Strike => c.style.strike = on,
            Mark::Code => c.style.code = on,
            Mark::Color(n) => c.style.color = if on { *n } else { 0 },
            Mark::Bg(n) => c.style.bg = if on { *n } else { 0 },
            Mark::Size(n) => c.style.size = if on { *n } else { 0 },
            Mark::Link(l) => c.link = if on { l.clone() } else { None },
        }
    }

    fn has_cell(c: &Cell, mark: &Mark) -> bool {
        match mark {
            Mark::Bold => c.style.bold,
            Mark::Italic => c.style.italic,
            Mark::Underline => c.style.underline,
            Mark::Strike => c.style.strike,
            Mark::Code => c.style.code,
            Mark::Color(n) => c.style.color == *n,
            Mark::Bg(n) => c.style.bg == *n,
            Mark::Size(n) => c.style.size == *n,
            Mark::Link(l) => c.link == *l,
        }
    }

    /// Every character of `range` has the mark.
    pub fn has(&self, range: Range<usize>, mark: &Mark) -> bool {
        let (a, z) = (self.char_at(range.start), self.char_at(range.end));
        a < z && self.cells[a..z].iter().all(|c| Self::has_cell(c, mark))
    }

    pub fn set(&mut self, range: Range<usize>, mark: &Mark, on: bool) {
        let (a, z) = (self.char_at(range.start), self.char_at(range.end));
        for c in &mut self.cells[a..z.max(a)] {
            Self::apply(c, mark, on);
        }
    }

    /// Ctrl+B, Ctrl+I…: takes the mark away when all of `range` has it, puts it on otherwise.
    pub fn toggle(&mut self, range: Range<usize>, mark: &Mark) {
        let on = !self.has(range.clone(), mark);
        self.set(range, mark, on);
    }

    /// A mark typed the Markdown way, closed just before byte `cursor` (`**bold**`, `*it*`,
    /// `_it_`, `~struck~`, `~~struck~~`, `` `code` ``): the marks go, the style stays, as in
    /// Notion. Returns the cursor after.
    pub fn shortcut(&mut self, cursor: usize) -> Option<usize> {
        let c = self.char_at(cursor);
        let chars: Vec<char> = self.cells.iter().map(|x| x.ch).collect();
        let before = &chars[..c];
        for (m, mark) in [
            ("**", Mark::Bold),
            ("~~", Mark::Strike),
            ("*", Mark::Italic),
            ("_", Mark::Italic),
            ("~", Mark::Strike),
            ("`", Mark::Code),
        ] {
            let mc: Vec<char> = m.chars().collect();
            let n = mc.len();
            if before.len() < 2 * n + 1 || before[before.len() - n..] != mc[..] {
                continue;
            }
            let close = before.len() - n;
            // A single mark that is the end of a double one is not this one.
            if n == 1 && close > 0 && before[close - 1] == mc[0] {
                continue;
            }
            if self.cells[close..c].iter().any(|x| x.style.code) {
                continue;
            }
            // The opening mark, on the same line.
            let mut open = None;
            let mut k = close;
            while k >= n {
                k -= 1;
                if before[k] == '\n' {
                    break;
                }
                if k + 1 >= n && before[k + 1 - n..=k] == mc[..] {
                    let o = k + 1 - n;
                    let solo = n == 2
                        || ((o == 0 || before[o - 1] != mc[0])
                            && before.get(o + 1).is_some_and(|x| *x != mc[0]));
                    if solo {
                        open = Some(o);
                    }
                    break;
                }
            }
            let Some(o) = open else { continue };
            let inner = &before[o + n..close];
            if inner.is_empty()
                || inner[0].is_whitespace()
                || inner[inner.len() - 1].is_whitespace()
                || (m == "_" && o > 0 && before[o - 1].is_alphanumeric())
            {
                continue;
            }
            for cell in &mut self.cells[o + n..close] {
                Self::apply(cell, &mark, true);
            }
            self.cells.drain(close..close + n);
            self.cells.drain(o..o + n);
            return Some(self.byte_at(c - 2 * n));
        }
        None
    }

    /// The text written with its marks.
    pub fn to_source(&self) -> String {
        let want = self.linked();
        for (tags, escape) in [(false, false), (false, true), (true, true)] {
            let s = self.write(tags, escape);
            if Rich::from_source(&s).linked() == want {
                return s;
            }
        }
        self.write(true, true)
    }

    fn write(&self, tags: bool, escape: bool) -> String {
        // Web addresses typed bare are links already: one styled in parts is written as links.
        let linked = Rich {
            cells: self.linked(),
        };
        let this = &linked;
        // Runs, the spaces at the edges of a marked run left outside its `**`, `*` and `~~`.
        let mut runs: Vec<(String, Style, Option<String>)> = vec![];
        for r in this.runs_raw() {
            let text: String = this.cells[r.0..r.1].iter().map(|c| c.ch).collect();
            let (st, link) = (this.cells[r.0].style, this.cells[r.0].link.clone());
            let md = !tags && !st.code && link.is_none() && (st.bold || st.italic || st.strike);
            if md {
                let lead = text.len() - text.trim_start().len();
                let trail = text.len() - text.trim_end().len();
                let mut bare = st;
                bare.bold = false;
                bare.italic = false;
                bare.strike = false;
                if text.trim().is_empty() {
                    runs.push((text, bare, None));
                    continue;
                }
                if lead > 0 {
                    runs.push((text[..lead].to_owned(), bare, None));
                }
                runs.push((text[lead..text.len() - trail].to_owned(), st, None));
                if trail > 0 {
                    runs.push((text[text.len() - trail..].to_owned(), bare, None));
                }
            } else {
                runs.push((text, st, link));
            }
        }
        let mut out = String::new();
        let mut cur = Style::default();
        let close = |out: &mut String, cur: &mut Style, to: &Style| {
            if cur.size != 0 && cur.size != to.size {
                out.push_str("</sz>");
                cur.size = 0;
            }
            if cur.bg != 0 && cur.bg != to.bg {
                out.push_str("</bg>");
                cur.bg = 0;
            }
            if cur.color != 0 && cur.color != to.color {
                out.push_str("</c>");
                cur.color = 0;
            }
            if cur.code && !to.code {
                out.push_str("</code>");
                cur.code = false;
            }
            if cur.underline && !to.underline {
                out.push_str("</u>");
                cur.underline = false;
            }
            if cur.strike && !to.strike {
                out.push_str(if tags { "</s>" } else { "~~" });
                cur.strike = false;
            }
            if cur.italic && !to.italic {
                out.push_str(if tags { "</i>" } else { "*" });
                cur.italic = false;
            }
            if cur.bold && !to.bold {
                out.push_str(if tags { "</b>" } else { "**" });
                cur.bold = false;
            }
        };
        for (text, st, link) in &runs {
            let mut to = *st;
            if !tags {
                to.code = false;
                // Markdown keeps the words, not their size (mockup 75b).
                to.size = 0;
            }
            close(&mut out, &mut cur, &to);
            if to.bold && !cur.bold {
                out.push_str(if tags { "<b>" } else { "**" });
            }
            if to.italic && !cur.italic {
                out.push_str(if tags { "<i>" } else { "*" });
            }
            if to.strike && !cur.strike {
                out.push_str(if tags { "<s>" } else { "~~" });
            }
            if to.underline && !cur.underline {
                out.push_str("<u>");
            }
            if to.color != cur.color && to.color != 0 {
                out.push_str(&format!("<c:{}>", TONES[to.color as usize - 1]));
            }
            if to.bg != cur.bg && to.bg != 0 {
                out.push_str(&format!("<bg:{}>", TONES[to.bg as usize - 1]));
            }
            if to.code && !cur.code {
                out.push_str("<code>");
            }
            if to.size != cur.size && to.size != 0 {
                out.push_str(&format!("<sz:{}>", SIZES[to.size as usize - 1]));
            }
            cur = to;
            let esc = |s: &str| -> String {
                if !escape {
                    return s.to_owned();
                }
                let mut o = String::new();
                let mut i = 0;
                while i < s.len() {
                    // A web address that is no link here: its ":" kept from making one.
                    if s[i..].starts_with("://")
                        && (s[..i].ends_with("http") || s[..i].ends_with("https"))
                    {
                        o.push_str("\\:");
                        i += 1;
                        continue;
                    }
                    let ch = s[i..].chars().next().unwrap_or(' ');
                    if ESCAPABLE.contains(ch) && ch != ':' {
                        o.push('\\');
                    }
                    o.push(ch);
                    i += ch.len_utf8();
                }
                o
            };
            if let Some(l) = link {
                if !tags && bare_url(text, 0) == Some(text.len()) && text == l {
                    out.push_str(text);
                } else {
                    let mut lb = String::new();
                    for ch in text.chars() {
                        if (escape && ESCAPABLE.contains(ch)) || matches!(ch, '[' | ']' | '\\') {
                            lb.push('\\');
                        }
                        lb.push(ch);
                    }
                    out.push_str(&format!("[{lb}]({l})"));
                }
            } else if st.code && !tags {
                out.push_str(&format!("`{text}`"));
            } else {
                out.push_str(&esc(text));
            }
        }
        close(&mut out, &mut cur, &Style::default());
        out
    }

    /// Character ranges of equal style and link.
    fn runs_raw(&self) -> Vec<(usize, usize)> {
        let mut out: Vec<(usize, usize)> = vec![];
        for (i, c) in self.cells.iter().enumerate() {
            match out.last_mut() {
                Some(r) if self.cells[r.0].style == c.style && self.cells[r.0].link == c.link => {
                    r.1 = i + 1
                }
                _ => out.push((i, i + 1)),
            }
        }
        out
    }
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
        assert_eq!(parse(r"a \*b\* c").text, "a *b* c");
    }

    #[test]
    fn tags_and_colours() {
        let p = parse("<u>under</u> <c:red>red</c> <bg:blue>blue</bg> <b>b</b>");
        assert_eq!(p.text, "under red blue b");
        assert!(p.runs[0].style.underline);
        let red = p.runs.iter().find(|r| r.style.color != 0).unwrap();
        assert_eq!(red.style.color_name(), Some("red"));
        let blue = p.runs.iter().find(|r| r.style.bg != 0).unwrap();
        assert_eq!(&p.text[blue.range.clone()], "blue");
        assert!(p.runs.last().unwrap().style.bold);
        // Unknown tags are text.
        assert_eq!(parse("a <div> b").text, "a <div> b");
    }

    /// Whatever the styles, what is written reads back the same.
    #[test]
    fn writing_reads_back() {
        let marks = [
            Mark::Bold,
            Mark::Italic,
            Mark::Strike,
            Mark::Underline,
            Mark::Code,
            Mark::Color(3),
            Mark::Bg(6),
            Mark::Link(Some("https://example-print.com".into())),
        ];
        let texts = [
            "plain words here",
            "a * b _c_ ~ d ` e [f](g) <u> \\ h",
            "x https://example-hotels.com/p y",
            "  spaces  around  ",
            "é à ü 日本 🙂 ok",
        ];
        let mut seed = 7u64;
        let mut next = |n: usize| {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (seed >> 33) as usize % n.max(1)
        };
        for t in texts {
            for _ in 0..300 {
                let mut r = Rich::plain(t);
                for _ in 0..4 {
                    let len = r.cells.len();
                    let a = next(len);
                    let z = a + next(len - a) + 1;
                    let (a, z) = (r.byte_at(a), r.byte_at(z));
                    let m = &marks[next(marks.len())];
                    r.toggle(a..z, m);
                }
                let src = r.to_source();
                assert_eq!(
                    Rich::from_source(&src).linked(),
                    r.linked(),
                    "{t:?} written {src:?}"
                );
            }
        }
    }

    #[test]
    fn plain_text_stays_plain() {
        assert_eq!(Rich::from_source("2 * 3 = 6").to_source(), "2 * 3 = 6");
        assert_eq!(
            Rich::from_source("file_name_here").to_source(),
            "file_name_here"
        );
        let mut r = Rich::plain("make this bold");
        r.toggle(5..9, &Mark::Bold);
        assert_eq!(r.to_source(), "make **this** bold");
        r.toggle(5..9, &Mark::Bold);
        assert_eq!(r.to_source(), "make this bold");
    }

    #[test]
    fn typing_continues_the_style() {
        let mut r = Rich::from_source("a **bold**");
        let typed = r.follow("a bolder", 8, None);
        assert_eq!(typed, 6..8);
        assert_eq!(r.to_source(), "a **bolder**");
        // After code or a link, typing is plain.
        let mut r = Rich::from_source("`x`");
        r.follow("xy", 2, None);
        assert_eq!(r.to_source(), "`x`y");
        // Ctrl+B then typing.
        let mut r = Rich::plain("a ");
        r.follow(
            "a b",
            3,
            Some(Style {
                bold: true,
                ..Default::default()
            }),
        );
        assert_eq!(r.to_source(), "a **b**");
    }

    #[test]
    fn markdown_typed_becomes_style() {
        let mut r = Rich::plain("say **hi**");
        assert_eq!(r.shortcut(10), Some(6));
        assert_eq!(r.text(), "say hi");
        assert_eq!(r.to_source(), "say **hi**");
        let mut r = Rich::plain("an *it* x");
        assert_eq!(r.shortcut(7), Some(5));
        assert_eq!(r.to_source(), "an *it* x");
        let mut r = Rich::plain("run `cargo`");
        assert_eq!(r.shortcut(11), Some(9));
        assert!(r.runs()[1].style.code);
        let mut r = Rich::plain("~gone~");
        r.shortcut(6);
        assert!(r.runs()[0].style.strike);
        // Not a mark: spaces inside, snake_case, a lone star.
        assert_eq!(Rich::plain("2 * 3 *").shortcut(7), None);
        assert_eq!(Rich::plain("a_b_").shortcut(4), None);
        assert_eq!(Rich::plain("**").shortcut(2), None);
    }

    #[test]
    fn cutting_and_joining() {
        let r = Rich::from_source("one **two** three");
        let a = r.slice(0..6);
        let b = r.slice(6..r.len());
        assert_eq!(a.to_source(), "one **tw**");
        assert_eq!(b.to_source(), "**o** three");
        let mut j = a.clone();
        j.append(&b);
        assert_eq!(j.to_source(), "one **two** three");
    }

    #[test]
    fn sizes_read_written_and_set() {
        let p = parse("a <sz:l>big</sz> <sz:s>small</sz> <b><sz:xl>huge</sz></b>");
        assert_eq!(p.text, "a big small huge");
        let size_of = |w: &str| {
            let at = p.text.find(w).unwrap();
            p.runs
                .iter()
                .find(|r| r.range.contains(&at))
                .unwrap()
                .style
                .size
        };
        assert_eq!(
            (size_of("big"), size_of("small"), size_of("huge")),
            (2, 1, 3)
        );
        let mut r = Rich::from_source("one two three");
        r.set(4..7, &Mark::Size(2), true);
        let src = r.to_source();
        assert_eq!(src, "one <sz:l>two</sz> three");
        assert_eq!(
            Rich::from_source(&src).to_source(),
            src,
            "written again the same"
        );
        r.set(4..7, &Mark::Size(2), false);
        assert_eq!(r.to_source(), "one two three");
    }
}
