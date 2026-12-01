//! Text normalisation used for matching (import headers, search, duplicates).

/// Lower-case, strip common Latin accents, collapse whitespace.
pub fn fold(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut last_space = true;
    for c in s.chars().flat_map(char::to_lowercase) {
        let c = match c {
            'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' => 'a',
            'ç' => 'c',
            'è' | 'é' | 'ê' | 'ë' => 'e',
            'ì' | 'í' | 'î' | 'ï' => 'i',
            'ñ' => 'n',
            'ò' | 'ó' | 'ô' | 'õ' | 'ö' => 'o',
            'ù' | 'ú' | 'û' | 'ü' => 'u',
            'ý' | 'ÿ' => 'y',
            'œ' => {
                out.push('o');
                'e'
            }
            'æ' => {
                out.push('a');
                'e'
            }
            '’' | '\'' => ' ',
            c => c,
        };
        if c.is_whitespace() {
            if !last_space {
                out.push(' ');
            }
            last_space = true;
        } else {
            out.push(c);
            last_space = false;
        }
    }
    out.trim_end().to_owned()
}

/// Case- and accent-insensitive substring search on every word of `query`.
pub fn matches(haystack: &str, query: &str) -> bool {
    let h = fold(haystack);
    fold(query)
        .split(' ')
        .filter(|w| !w.is_empty())
        .all(|w| h.contains(w))
}

/// Where `q` (already folded by [`fold`]) lies in `hay`, as a byte range of `hay` itself, so the
/// words found can be shown in place (search results, D-167). Each character of `hay` is folded
/// alone; a run of spaces counts as one.
pub fn find_folded(hay: &str, q: &str) -> Option<std::ops::Range<usize>> {
    if q.is_empty() {
        return None;
    }
    // The folded text, each folded character with the byte range it came from.
    let mut folded = String::new();
    let mut from: Vec<(usize, usize)> = vec![];
    let mut last_space = true;
    for (i, c) in hay.char_indices() {
        let end = i + c.len_utf8();
        let f = if c.is_whitespace() || c == '\'' || c == '’' {
            " ".to_owned()
        } else {
            fold(&c.to_string())
        };
        for fc in f.chars() {
            if fc == ' ' {
                if last_space {
                    continue;
                }
                last_space = true;
            } else {
                last_space = false;
            }
            folded.push(fc);
            for _ in 0..fc.len_utf8() {
                from.push((i, end));
            }
        }
    }
    let at = folded.find(q)?;
    let last = at + q.len() - 1;
    Some(from.get(at)?.0..from.get(last)?.1)
}

/// A line around the words found: up to `before` characters ahead and `after` behind, with "…"
/// where it is cut; and the range of the words in that line.
pub fn snippet(
    hay: &str,
    q: &str,
    before: usize,
    after: usize,
) -> Option<(String, std::ops::Range<usize>)> {
    let r = find_folded(hay, q)?;
    let start = hay[..r.start]
        .char_indices()
        .rev()
        .nth(before.saturating_sub(1))
        .map_or(0, |(i, _)| i);
    let end = hay[r.end..]
        .char_indices()
        .nth(after)
        .map_or(hay.len(), |(i, _)| r.end + i);
    let mut line = String::new();
    if start > 0 {
        line.push('…');
    }
    let lead = line.len();
    line.push_str(&hay[start..end]);
    if end < hay.len() {
        line.push('…');
    }
    let line = line.replace('\n', " ");
    Some((line, lead + r.start - start..lead + r.end - start))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folds() {
        assert_eq!(fold("  Coût   Total "), "cout total");
        assert_eq!(fold("Lefèvre"), "lefevre");
        assert!(matches("Paul Lefèvre — Example Bakery", "lefevre bak"));
        assert!(!matches("Paul", "paula"));
    }

    #[test]
    fn found_in_place() {
        let hay = "Le  budget du Tournage à Lyon";
        let r = find_folded(hay, &fold("tournage a")).unwrap();
        assert_eq!(&hay[r], "Tournage à");
        let r = find_folded(hay, "budget du").unwrap();
        assert_eq!(&hay[r], "budget du");
        let (line, r) = snippet(hay, "lyon", 6, 10).unwrap();
        assert_eq!(line, "…age à Lyon");
        assert_eq!(&line[r], "Lyon");
        assert!(find_folded(hay, "paris").is_none());
    }
}
