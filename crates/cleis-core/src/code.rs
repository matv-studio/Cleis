//! What the viewer needs to know of a text file (mockups 64a, 64b): whether it has a rendering,
//! the language its colours come from, its line endings and indentation, and whether a file of
//! an unknown kind is text at all.

/// A file shown rendered first (Preview), its text on demand (Code).
pub fn renders(ext: &str) -> bool {
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "md" | "markdown" | "mdx" | "html" | "htm" | "svg"
    )
}

/// What the rendering is: Markdown, HTML or a picture (SVG).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rendering {
    Markdown,
    Html,
    Svg,
}

pub fn rendering(ext: &str) -> Option<Rendering> {
    match ext.to_ascii_lowercase().as_str() {
        "md" | "markdown" | "mdx" => Some(Rendering::Markdown),
        "html" | "htm" => Some(Rendering::Html),
        "svg" => Some(Rendering::Svg),
        _ => None,
    }
}

/// The token the highlighter finds the language by (its usual extension), from the file's
/// extension or, without one, its name (Dockerfile, Makefile) or its first line (`#!`).
pub fn language(ext: &str, name: &str, first_line: &str) -> String {
    let ext = ext.to_ascii_lowercase();
    let base = name
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(name)
        .to_ascii_lowercase();
    let by_ext = match ext.as_str() {
        "" => None,
        "cfg" | "conf" | "config" | "env" | "properties" | "editorconfig" | "inf" => Some("ini"),
        "dockerfile" => Some("Dockerfile"),
        "makefile" | "mk" => Some("Makefile"),
        "gitignore" | "gitattributes" => Some("gitignore"),
        "jsonc" | "json5" => Some("json"),
        "mjs" | "cjs" => Some("js"),
        "mts" | "cts" => Some("ts"),
        "pyw" | "pyi" => Some("py"),
        "markdown" | "mdx" => Some("md"),
        "htm" => Some("html"),
        "csproj" | "fsproj" | "vbproj" | "vcxproj" | "props" | "targets" | "plist" | "xsl"
        | "svg" => Some("xml"),
        "zsh" | "bash" => Some("sh"),
        "cmd" => Some("bat"),
        "psm1" | "psd1" => Some("ps1"),
        "hh" | "hxx" | "cc" | "cxx" => Some("cpp"),
        "vert" | "frag" => Some("glsl"),
        "ssa" => Some("ass"),
        "lock" => Some("toml"),
        other => Some(other),
    };
    if let Some(l) = by_ext {
        return l.to_owned();
    }
    if base == "dockerfile" || base.starts_with("dockerfile.") {
        return "Dockerfile".into();
    }
    if base == "makefile" || base == "gnumakefile" {
        return "Makefile".into();
    }
    if let Some(rest) = first_line.strip_prefix("#!") {
        let prog = rest
            .split_whitespace()
            .flat_map(|w| w.rsplit('/').next())
            .find(|w| *w != "env" && !w.starts_with('-'))
            .unwrap_or_default();
        return match prog {
            p if p.starts_with("python") => "py",
            "node" | "deno" | "bun" => "js",
            "bash" | "sh" | "zsh" | "dash" | "ksh" => "sh",
            "ruby" => "rb",
            "perl" => "pl",
            "php" => "php",
            "fish" => "fish",
            _ => "txt",
        }
        .into();
    }
    "txt".into()
}

/// A language's name for the chip of the bar (mockup 64b).
pub fn language_label(token: &str) -> String {
    let named = match token {
        "rs" => "Rust",
        "py" => "Python",
        "js" => "JavaScript",
        "ts" => "TypeScript",
        "jsx" => "JSX",
        "tsx" => "TSX",
        "md" => "Markdown",
        "html" => "HTML",
        "css" => "CSS",
        "scss" | "sass" => "Sass",
        "less" => "Less",
        "json" => "JSON",
        "xml" => "XML",
        "yaml" | "yml" => "YAML",
        "toml" => "TOML",
        "ini" => "INI",
        "sh" | "fish" => "Shell",
        "bat" => "Batch",
        "ps1" => "PowerShell",
        "c" | "h" => "C",
        "cpp" | "hpp" => "C++",
        "cs" => "C#",
        "fs" | "fsx" => "F#",
        "java" => "Java",
        "kt" | "kts" => "Kotlin",
        "swift" => "Swift",
        "go" => "Go",
        "php" => "PHP",
        "rb" => "Ruby",
        "pl" | "pm" => "Perl",
        "lua" => "Lua",
        "r" => "R",
        "dart" => "Dart",
        "scala" => "Scala",
        "zig" => "Zig",
        "sql" => "SQL",
        "graphql" | "gql" => "GraphQL",
        "proto" => "Protocol Buffers",
        "tf" | "hcl" => "HCL",
        "tex" => "LaTeX",
        "diff" | "patch" => "Diff",
        "Dockerfile" => "Dockerfile",
        "Makefile" => "Makefile",
        "gitignore" => "Git ignore",
        "txt" => "Plain text",
        other => return other.to_uppercase(),
    };
    named.into()
}

/// How a text is laid out: its line endings and its indentation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Layout {
    pub crlf: bool,
    /// Indented by tabs (else spaces).
    pub tabs: bool,
    /// The width of one level of indentation, in spaces.
    pub width: u8,
}

/// Reads the line endings and the indentation from the text itself.
pub fn layout(text: &str) -> Layout {
    let crlf = text.contains("\r\n");
    let (mut tabs, mut spaces) = (0usize, 0usize);
    let mut widths = [0usize; 9];
    let mut last = 0usize;
    for line in text.lines().take(5000) {
        if line.trim().is_empty() {
            continue;
        }
        if line.starts_with('\t') {
            tabs += 1;
            continue;
        }
        let n = line.len() - line.trim_start_matches(' ').len();
        if n > 0 {
            spaces += 1;
        }
        let step = n.abs_diff(last);
        if (2..=8).contains(&step) {
            widths[step] += 1;
        }
        last = n;
    }
    let width = (2..=8)
        .max_by_key(|w| (widths[*w], usize::from(*w == 4)))
        .filter(|w| widths[*w] > 0)
        .unwrap_or(4) as u8;
    Layout {
        crlf,
        tabs: tabs > spaces,
        width,
    }
}

/// A file of unknown kind is text when its start has no NUL byte, is UTF-8 (a character cut at
/// the end is allowed) and has few control characters.
pub fn looks_text(bytes: &[u8]) -> bool {
    let head = &bytes[..bytes.len().min(8192)];
    if head.is_empty() || head.contains(&0) {
        return head.is_empty() && bytes.is_empty();
    }
    let valid = match std::str::from_utf8(head) {
        Ok(_) => true,
        Err(e) => e.error_len().is_none() && head.len() == 8192,
    };
    let controls = head
        .iter()
        .filter(|b| **b < 0x20 && !matches!(**b, b'\n' | b'\r' | b'\t' | 0x0c))
        .count();
    valid && controls * 100 <= head.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn languages_by_extension_name_and_first_line() {
        assert_eq!(language("cfg", "farm.cfg", ""), "ini");
        assert_eq!(language("py", "a.py", ""), "py");
        assert_eq!(language("", "Dockerfile", "FROM rust"), "Dockerfile");
        assert_eq!(language("", "Makefile", "all:"), "Makefile");
        assert_eq!(language("", "deploy", "#!/usr/bin/env python3"), "py");
        assert_eq!(language("", "run", "#!/bin/bash -e"), "sh");
        assert_eq!(language("", "notes", "hello"), "txt");
        assert_eq!(language_label("py"), "Python");
        assert_eq!(language_label("ini"), "INI");
        assert!(renders("MD") && renders("html") && !renders("py"));
    }

    #[test]
    fn layout_of_a_text() {
        let l = layout("def a():\n    if b:\n        return 1\n");
        assert_eq!((l.crlf, l.tabs, l.width), (false, false, 4));
        let l = layout("a:\r\n  b: 1\r\n  c:\r\n    d: 2\r\n");
        assert_eq!((l.crlf, l.tabs, l.width), (true, false, 2));
        let l = layout("fn a() {\n\tb();\n}\n");
        assert!(l.tabs);
    }

    #[test]
    fn text_or_not() {
        assert!(looks_text(b"[farm]\nname = \"example\"\n"));
        assert!(looks_text("caf\u{e9}\n".as_bytes()));
        assert!(!looks_text(b"PK\x03\x04\x00\x00binary"));
        assert!(!looks_text(&[0xff, 0xfe, 0x41, 0x00]));
        assert!(looks_text(b""));
    }
}
