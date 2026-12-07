//! What a web page says of itself (D-171: a bookmark of the Library): its title, its description
//! and its site's name, read from `<title>` and the `og:` / `twitter:` / `description` meta tags.

/// A page's card: title, description, site, and its picture's address (mockup 64i).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Card {
    pub title: String,
    pub description: String,
    pub site: String,
    /// `og:image` or `twitter:image`, made absolute; empty when the page gives none.
    pub image: String,
}

/// The card of the page at `url` whose HTML is `html`. The site falls back to the address's
/// host, the title to the site.
pub fn card(html: &str, url: &str) -> Card {
    let head = match find_ci(html, "</head") {
        Some(i) => &html[..i],
        None => &html[..html.len().min(256 * 1024)],
    };
    let mut metas: Vec<(String, String)> = vec![];
    let mut at = 0;
    while let Some(i) = find_ci(&head[at..], "<meta") {
        let start = at + i;
        let Some(end) = head[start..].find('>') else {
            break;
        };
        let tag = &head[start..start + end];
        let key = attr(tag, "property")
            .or_else(|| attr(tag, "name"))
            .map(|k| k.to_ascii_lowercase());
        if let (Some(k), Some(v)) = (key, attr(tag, "content")) {
            metas.push((k, v));
        }
        at = start + end;
    }
    let meta = |keys: &[&str]| -> String {
        keys.iter()
            .find_map(|k| {
                metas
                    .iter()
                    .find(|(m, v)| m == k && !v.trim().is_empty())
                    .map(|(_, v)| clean(v))
            })
            .unwrap_or_default()
    };
    let title_tag = find_ci(head, "<title")
        .and_then(|i| {
            let open = i + head[i..].find('>')? + 1;
            let close = open + find_ci(&head[open..], "</title")?;
            Some(clean(&head[open..close]))
        })
        .unwrap_or_default();
    let host = host_of(url);
    let site = {
        let s = meta(&["og:site_name", "application-name"]);
        if s.is_empty() { host.clone() } else { s }
    };
    let mut title = meta(&["og:title", "twitter:title"]);
    if title.is_empty() {
        title = title_tag;
    }
    if title.is_empty() {
        title = site.clone();
    }
    Card {
        title: cut(&title, 200),
        description: cut(
            &meta(&["og:description", "twitter:description", "description"]),
            300,
        ),
        site: cut(&site, 80),
        image: absolute(&meta(&["og:image", "og:image:url", "twitter:image"]), url),
    }
}

/// `src` made absolute against the page `url` (`/a.png`, `//cdn…/a.png`, `https://…`); only
/// https and http pictures are kept.
pub fn absolute(src: &str, url: &str) -> String {
    let src = src.trim();
    if src.is_empty() {
        return String::new();
    }
    if src.starts_with("https://") || src.starts_with("http://") {
        return src.to_owned();
    }
    let scheme = if url.starts_with("http://") {
        "http"
    } else {
        "https"
    };
    if let Some(rest) = src.strip_prefix("//") {
        return format!("{scheme}://{rest}");
    }
    let origin = url
        .split_once("://")
        .map(|(sch, rest)| {
            let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
            format!("{sch}://{host}")
        })
        .unwrap_or_default();
    if origin.is_empty() || src.contains(':') {
        return String::new();
    }
    if src.starts_with('/') {
        format!("{origin}{src}")
    } else {
        let base = url.rsplit_once('/').map_or(url, |(b, _)| b);
        if base.ends_with(':') || base.ends_with('/') {
            format!("{origin}/{src}")
        } else {
            format!("{base}/{src}")
        }
    }
}

/// `example.com` of `https://www.example.com/a?b`.
pub fn host_of(url: &str) -> String {
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host = host.rsplit('@').next().unwrap_or(host);
    host.trim_start_matches("www.").to_ascii_lowercase()
}

fn find_ci(hay: &str, needle: &str) -> Option<usize> {
    let h = hay.as_bytes();
    let n = needle.as_bytes();
    (0..h.len().checked_sub(n.len())? + 1).find(|&i| h[i..i + n.len()].eq_ignore_ascii_case(n))
}

/// The value of an attribute of a tag (quoted with " or ', or bare).
fn attr(tag: &str, name: &str) -> Option<String> {
    let lower = tag.to_ascii_lowercase();
    let mut from = 0;
    while let Some(i) = lower[from..].find(name) {
        let at = from + i;
        let before = lower[..at].chars().last();
        let rest = lower[at + name.len()..].trim_start();
        if before.is_some_and(|c| c.is_whitespace()) && rest.starts_with('=') {
            let off = tag.len() - rest.len() + 1;
            let v = tag[off..].trim_start();
            return Some(match v.chars().next()? {
                q @ ('"' | '\'') => v[1..].split(q).next()?.to_owned(),
                _ => v
                    .split(|c: char| c.is_whitespace() || c == '/' || c == '>')
                    .next()?
                    .to_owned(),
            });
        }
        from = at + name.len();
    }
    None
}

/// Entities decoded, spaces folded.
fn clean(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let Some(end) = rest[..rest.len().min(12)].find(';') else {
            out.push('&');
            rest = &rest[1..];
            continue;
        };
        let name = &rest[1..end];
        let ch = match name {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            "nbsp" => Some(' '),
            _ => name
                .strip_prefix("#x")
                .or_else(|| name.strip_prefix("#X"))
                .and_then(|h| u32::from_str_radix(h, 16).ok())
                .or_else(|| name.strip_prefix('#').and_then(|d| d.parse().ok()))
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
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn cut(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_owned()
    } else {
        let mut t: String = s.chars().take(max - 1).collect();
        t.push('…');
        t
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_card() {
        let html = r#"<!doctype html><html><head>
            <title>Fallback &amp; title</title>
            <meta property="og:title" content="Studio &#8211; Work">
            <meta name="description" content='Prints,   posters &amp; more'>
            <META PROPERTY="og:site_name" CONTENT="Example Studio" />
            </head><body><meta property="og:title" content="not in the head"></body></html>"#;
        let c = card(html, "https://www.example-studio.com/work?x=1");
        assert_eq!(c.title, "Studio – Work");
        assert_eq!(c.description, "Prints, posters & more");
        assert_eq!(c.site, "Example Studio");
        let bare = card(
            "<html><head><title> Hello </title></head>",
            "http://example-print.com",
        );
        assert_eq!(
            (bare.title.as_str(), bare.site.as_str()),
            ("Hello", "example-print.com")
        );
        let none = card("", "https://example-bank.com/");
        assert_eq!(none.title, "example-bank.com");
        assert_eq!(
            host_of("https://user@www.Example-Studio.com:8443/a"),
            "example-studio.com:8443"
        );
    }

    #[test]
    fn picture_address() {
        let html = r#"<head><meta property="og:image" content="/img/cover.jpg"></head>"#;
        assert_eq!(
            card(html, "https://example-colour.com/looks/film").image,
            "https://example-colour.com/img/cover.jpg"
        );
        assert_eq!(
            absolute("//cdn.example-luts.com/a.png", "https://example-luts.com/"),
            "https://cdn.example-luts.com/a.png"
        );
        assert_eq!(
            absolute("b.png", "https://example-luts.com/packs/rec709"),
            "https://example-luts.com/packs/b.png"
        );
        assert_eq!(absolute("javascript:x", "https://example-luts.com/"), "");
    }
}
