//! A small reader of the XML of Office files (D-202): tags with their place in the text, so a
//! part can be cut out, read and put back as it was. Enough for OOXML (no DTD; the five named
//! entities and numeric ones).

use std::ops::Range;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Tok<'a> {
    /// `<name a="v">` (or `<name/>` when `empty`).
    Open {
        name: &'a str,
        attrs: &'a str,
        empty: bool,
    },
    Close {
        name: &'a str,
    },
    Text(&'a str),
    /// `<?…?>`, `<!--…-->`, `<![CDATA[…]]>`, `<!…>`.
    Other,
}

/// The tokens of `xml`, each with its place.
pub fn tokens(xml: &str) -> Vec<(Tok<'_>, Range<usize>)> {
    let b = xml.as_bytes();
    let mut out = vec![];
    let mut i = 0;
    while i < b.len() {
        if b[i] != b'<' {
            let end = xml[i..].find('<').map_or(b.len(), |k| i + k);
            out.push((Tok::Text(&xml[i..end]), i..end));
            i = end;
            continue;
        }
        let rest = &xml[i..];
        let (end, tok) = if rest.starts_with("<!--") {
            (rest.find("-->").map_or(b.len(), |k| i + k + 3), Tok::Other)
        } else if rest.starts_with("<![CDATA[") {
            (rest.find("]]>").map_or(b.len(), |k| i + k + 3), Tok::Other)
        } else if rest.starts_with("<?") {
            (rest.find("?>").map_or(b.len(), |k| i + k + 2), Tok::Other)
        } else {
            // The end of the tag, quotes respected.
            let mut k = 1;
            let mut quote = 0u8;
            while k < rest.len() {
                let c = rest.as_bytes()[k];
                if quote != 0 {
                    if c == quote {
                        quote = 0;
                    }
                } else if c == b'"' || c == b'\'' {
                    quote = c;
                } else if c == b'>' {
                    break;
                }
                k += 1;
            }
            let end = (i + k + 1).min(b.len());
            let inner = &xml[i + 1..end.saturating_sub(1).max(i + 1)];
            let tok = if let Some(n) = inner.strip_prefix('/') {
                Tok::Close { name: n.trim() }
            } else if inner.starts_with('!') {
                Tok::Other
            } else {
                let empty = inner.ends_with('/');
                let inner = inner.strip_suffix('/').unwrap_or(inner);
                let cut = inner
                    .find(|c: char| c.is_ascii_whitespace())
                    .unwrap_or(inner.len());
                Tok::Open {
                    name: &inner[..cut],
                    attrs: &inner[cut..],
                    empty,
                }
            };
            (end, tok)
        };
        out.push((tok, i..end));
        i = end;
    }
    out
}

/// The value of attribute `name` in a tag's attributes (unescaped).
pub fn attr(attrs: &str, name: &str) -> Option<String> {
    let mut i = 0;
    while let Some(k) = attrs[i..].find(name) {
        let at = i + k;
        let before = attrs[..at].chars().last();
        let after = &attrs[at + name.len()..];
        let after_t = after.trim_start();
        if before.is_none_or(|c| c.is_ascii_whitespace()) && after_t.starts_with('=') {
            let v = after_t[1..].trim_start();
            let q = v.chars().next()?;
            if q == '"' || q == '\'' {
                let end = v[1..].find(q)?;
                return Some(unescape(&v[1..1 + end]));
            }
        }
        i = at + name.len();
    }
    None
}

pub fn unescape(s: &str) -> String {
    if !s.contains('&') {
        return s.to_owned();
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(k) = rest.find('&') {
        out.push_str(&rest[..k]);
        rest = &rest[k..];
        let Some(end) = rest.find(';') else { break };
        let ent = &rest[1..end];
        let ch = match ent {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            _ => ent
                .strip_prefix("#x")
                .and_then(|h| u32::from_str_radix(h, 16).ok())
                .or_else(|| ent.strip_prefix('#').and_then(|d| d.parse().ok()))
                .and_then(char::from_u32),
        };
        match ch {
            Some(c) => {
                out.push(c);
                rest = &rest[end + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

pub fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            c => out.push(c),
        }
    }
    out
}

/// The elements directly inside the element that opens at token `open` of `toks`: each child's
/// name and place (tag to end tag). Text between them is skipped.
pub fn children(toks: &[(Tok<'_>, Range<usize>)], open: usize) -> Vec<(String, Range<usize>)> {
    let mut out = vec![];
    let mut depth = 0usize;
    let mut start: Option<(usize, String)> = None;
    for (tok, r) in &toks[open + 1..] {
        match tok {
            Tok::Open { name, empty, .. } => {
                if depth == 0 {
                    if *empty {
                        out.push(((*name).to_owned(), r.clone()));
                        continue;
                    }
                    start = Some((r.start, (*name).to_owned()));
                }
                if !*empty {
                    depth += 1;
                }
            }
            Tok::Close { .. } => {
                if depth == 0 {
                    break;
                }
                depth -= 1;
                if depth == 0
                    && let Some((s, n)) = start.take()
                {
                    out.push((n, s..r.end));
                }
            }
            _ => {}
        }
    }
    out
}

/// The first element called `name` in `xml` (depth-first): its place, tag to end tag.
pub fn find(xml: &str, name: &str) -> Option<Range<usize>> {
    let toks = tokens(xml);
    let i = toks
        .iter()
        .position(|(t, _)| matches!(t, Tok::Open { name: n, .. } if *n == name))?;
    Some(element_at(&toks, i))
}

/// The place of the element opening at token `i`, tag to end tag.
pub fn element_at(toks: &[(Tok<'_>, Range<usize>)], i: usize) -> Range<usize> {
    let start = toks[i].1.start;
    if let Tok::Open { empty: true, .. } = toks[i].0 {
        return toks[i].1.clone();
    }
    let mut depth = 0usize;
    for (tok, r) in &toks[i..] {
        match tok {
            Tok::Open { empty: false, .. } => depth += 1,
            Tok::Close { .. } => {
                depth -= 1;
                if depth == 0 {
                    return start..r.end;
                }
            }
            _ => {}
        }
    }
    start..toks.last().map_or(start, |t| t.1.end)
}

/// The text of every `<w:t>` / `<a:t>` in `xml`.
pub fn text_of(xml: &str, tag: &str) -> String {
    let mut out = String::new();
    let toks = tokens(xml);
    let mut inside = false;
    for (t, _) in &toks {
        match t {
            Tok::Open { name, empty, .. } if *name == tag => inside = !*empty,
            Tok::Close { name } if *name == tag => inside = false,
            Tok::Text(s) if inside => out.push_str(&unescape(s)),
            _ => {}
        }
    }
    out
}

/// The children of an element written as `<name…>children</name>`, kept in the order given by
/// `order` (names not listed go last, as they came).
#[derive(Clone, Debug, Default)]
pub struct Props {
    /// The opening tag (`<w:pPr>`), its name.
    pub tag: String,
    pub name: String,
    pub kids: Vec<(String, String)>,
}

impl Props {
    /// The properties element `xml` (`<w:pPr>…</w:pPr>`), or an empty one named `name`.
    pub fn read(xml: Option<&str>, name: &str) -> Self {
        let Some(xml) = xml else {
            return Self {
                tag: format!("<{name}>"),
                name: name.to_owned(),
                kids: vec![],
            };
        };
        let toks = tokens(xml);
        let Some(i) = toks.iter().position(|(t, _)| matches!(t, Tok::Open { .. })) else {
            return Self::read(None, name);
        };
        let tag = match &toks[i].0 {
            Tok::Open { name: n, attrs, .. } => format!("<{n}{attrs}>"),
            _ => unreachable!(),
        };
        let kids = children(&toks, i)
            .into_iter()
            .map(|(n, r)| (n, xml[r].to_owned()))
            .collect();
        Self {
            tag,
            name: name.to_owned(),
            kids,
        }
    }
    pub fn get(&self, name: &str) -> Option<&str> {
        self.kids
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, x)| x.as_str())
    }
    pub fn remove(&mut self, name: &str) {
        self.kids.retain(|(n, _)| n != name);
    }
    pub fn set(&mut self, name: &str, xml: String) {
        self.remove(name);
        self.kids.push((name.to_owned(), xml));
    }
    pub fn write(&self, order: &[&str]) -> String {
        if self.kids.is_empty() {
            return String::new();
        }
        let mut kids: Vec<&(String, String)> = self.kids.iter().collect();
        kids.sort_by_key(|(n, _)| order.iter().position(|o| o == n).unwrap_or(order.len()));
        let mut out = self.tag.clone();
        for (_, x) in kids {
            out.push_str(x);
        }
        out.push_str(&format!("</{}>", self.name));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_children_and_text() {
        let x = r#"<w:p a="1"><w:pPr><w:jc w:val="center"/></w:pPr><w:r><w:t xml:space="preserve">A &amp; B</w:t></w:r></w:p>"#;
        let toks = tokens(x);
        let kids = children(&toks, 0);
        assert_eq!(
            kids.iter().map(|k| k.0.as_str()).collect::<Vec<_>>(),
            ["w:pPr", "w:r"]
        );
        assert_eq!(text_of(x, "w:t"), "A & B");
        assert_eq!(
            attr(r#" w:val="center""#, "w:val").as_deref(),
            Some("center")
        );
        assert_eq!(attr(r#" x:w:val="no""#, "w:val"), None);
        let r = find(x, "w:jc").unwrap();
        assert_eq!(&x[r], r#"<w:jc w:val="center"/>"#);
        let mut p = Props::read(Some(&x[find(x, "w:pPr").unwrap()]), "w:pPr");
        p.set("w:pStyle", r#"<w:pStyle w:val="Heading1"/>"#.into());
        assert_eq!(
            p.write(&["w:pStyle", "w:jc"]),
            r#"<w:pPr><w:pStyle w:val="Heading1"/><w:jc w:val="center"/></w:pPr>"#
        );
        assert_eq!(unescape("&#233;&#x41;"), "éA");
    }
}
