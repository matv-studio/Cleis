//! A Word document (.docx) read and edited by Cleis (D-202, mockup 64g).
//!
//! The body is cut into its paragraphs and tables, each kept as the XML it came with; only a
//! paragraph that was edited is rewritten (its paragraph and run properties kept, its marks
//! replaced). Styles, numbering, pictures and everything else stay as they were, apart from
//! what an edit needs (a heading style, a list, a link, a picture).

use std::collections::HashMap;
use std::ops::Range;

use super::package::{self, Package, REL_HYPERLINK, REL_IMAGE};
use super::xml::{self, Props, Tok};
use super::{hex_color, twips};

const DOC: &str = "word/document.xml";

/// Order of a paragraph's properties (`CT_PPr`).
const PPR: &[&str] = &[
    "w:pStyle",
    "w:keepNext",
    "w:keepLines",
    "w:pageBreakBefore",
    "w:framePr",
    "w:widowControl",
    "w:numPr",
    "w:suppressLineNumbers",
    "w:pBdr",
    "w:shd",
    "w:tabs",
    "w:suppressAutoHyphens",
    "w:kinsoku",
    "w:wordWrap",
    "w:overflowPunct",
    "w:topLinePunct",
    "w:autoSpaceDE",
    "w:autoSpaceDN",
    "w:bidi",
    "w:adjustRightInd",
    "w:snapToGrid",
    "w:spacing",
    "w:ind",
    "w:contextualSpacing",
    "w:mirrorIndents",
    "w:suppressOverlap",
    "w:jc",
    "w:textDirection",
    "w:textAlignment",
    "w:textboxTightWrap",
    "w:outlineLvl",
    "w:divId",
    "w:cnfStyle",
    "w:rPr",
    "w:sectPr",
    "w:pPrChange",
];

/// Order of a run's properties (`CT_RPr`).
const RPR: &[&str] = &[
    "w:rStyle",
    "w:rFonts",
    "w:b",
    "w:bCs",
    "w:i",
    "w:iCs",
    "w:caps",
    "w:smallCaps",
    "w:strike",
    "w:dstrike",
    "w:outline",
    "w:shadow",
    "w:emboss",
    "w:imprint",
    "w:noProof",
    "w:snapToGrid",
    "w:vanish",
    "w:webHidden",
    "w:color",
    "w:spacing",
    "w:w",
    "w:kern",
    "w:position",
    "w:sz",
    "w:szCs",
    "w:highlight",
    "w:u",
    "w:effect",
    "w:bdr",
    "w:shd",
    "w:fitText",
    "w:vertAlign",
    "w:rtl",
    "w:cs",
    "w:em",
    "w:lang",
    "w:eastAsianLayout",
    "w:specVanish",
    "w:oMath",
];

#[derive(Clone, Debug, PartialEq)]
pub enum Block {
    Para(String),
    Table(Table),
    /// Anything else of the body (a section break, a content control…), kept as it is.
    Other(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Table {
    /// `<w:tbl>`, its properties and grid.
    pub head: String,
    pub rows: Vec<Row>,
    pub tail: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub head: String,
    pub cells: Vec<Cell>,
    pub tail: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Cell {
    pub head: String,
    pub blocks: Vec<Block>,
    pub tail: String,
}

impl Table {
    pub fn write(&self) -> String {
        let mut out = self.head.clone();
        for r in &self.rows {
            out.push_str(&r.head);
            for c in &r.cells {
                out.push_str(&c.head);
                for b in &c.blocks {
                    out.push_str(b.xml().as_str());
                }
                out.push_str(&c.tail);
            }
            out.push_str(&r.tail);
        }
        out.push_str(&self.tail);
        out
    }

    /// The widths of its columns (twentieths of a point).
    pub fn grid(&self) -> Vec<f32> {
        let toks = xml::tokens(&self.head);
        toks.iter()
            .filter_map(|(t, _)| match t {
                Tok::Open {
                    name: "w:gridCol",
                    attrs,
                    ..
                } => Some(
                    xml::attr(attrs, "w:w")
                        .and_then(|v| v.parse().ok())
                        .unwrap_or(1440.),
                ),
                _ => None,
            })
            .collect()
    }

    /// Whether its borders are drawn (its own or its style's: drawn unless set to none).
    pub fn borders(&self) -> bool {
        !self.head.contains("w:val=\"nil\"") && !self.head.contains("w:val=\"none\"")
            || self.head.contains("w:insideH")
    }
}

impl Cell {
    /// How many grid columns it spans.
    pub fn span(&self) -> usize {
        xml::find(&self.head, "w:gridSpan")
            .and_then(|r| {
                let t = &self.head[r];
                xml::attr(t, "w:val")
            })
            .and_then(|v| v.parse().ok())
            .unwrap_or(1)
            .max(1)
    }

    /// Its shade (`w:shd w:fill`).
    pub fn fill(&self) -> Option<u32> {
        xml::find(&self.head, "w:shd")
            .and_then(|r| xml::attr(&self.head[r], "w:fill"))
            .and_then(|v| hex_color(&v))
    }
}

impl Block {
    pub fn xml(&self) -> String {
        match self {
            Block::Para(x) | Block::Other(x) => x.clone(),
            Block::Table(t) => t.write(),
        }
    }
}

/// Where a paragraph is: its block in the body, then for a table its row, cell and block in
/// the cell, and so on.
pub type Path = Vec<usize>;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    #[default]
    Normal,
    Title,
    Heading(u8),
    Bullet(u8),
    Number(u8),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Align {
    #[default]
    Left,
    Center,
    Right,
    Justify,
}

/// A run's look (unset: from its style).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Look {
    pub bold: Option<bool>,
    pub italic: Option<bool>,
    pub underline: Option<bool>,
    pub strike: Option<bool>,
    pub color: Option<u32>,
    /// Points.
    pub size: Option<f32>,
    pub font: Option<String>,
    pub highlight: Option<u32>,
}

impl Look {
    fn read(rpr: &str) -> Self {
        let mut l = Look::default();
        let flag = |a: &str| {
            !matches!(
                xml::attr(a, "w:val").as_deref(),
                Some("0" | "false" | "off" | "none")
            )
        };
        for (t, _) in xml::tokens(rpr) {
            if let Tok::Open { name, attrs, .. } = t {
                match name {
                    "w:b" => l.bold = Some(flag(attrs)),
                    "w:i" => l.italic = Some(flag(attrs)),
                    "w:u" => l.underline = Some(flag(attrs)),
                    "w:strike" => l.strike = Some(flag(attrs)),
                    "w:color" => {
                        l.color = xml::attr(attrs, "w:val").and_then(|v| hex_color(&v));
                    }
                    "w:sz" => {
                        l.size = xml::attr(attrs, "w:val")
                            .and_then(|v| v.parse::<f32>().ok())
                            .map(|v| v / 2.);
                    }
                    "w:rFonts" => {
                        l.font =
                            xml::attr(attrs, "w:ascii").or_else(|| xml::attr(attrs, "w:hAnsi"));
                    }
                    "w:highlight" => {
                        l.highlight = xml::attr(attrs, "w:val").and_then(|v| highlight(&v));
                    }
                    "w:shd" if l.highlight.is_none() => {
                        l.highlight = xml::attr(attrs, "w:fill").and_then(|v| hex_color(&v));
                    }
                    _ => {}
                }
            }
        }
        l
    }

    /// `over` on top of this one.
    fn and(&self, over: &Look) -> Look {
        Look {
            bold: over.bold.or(self.bold),
            italic: over.italic.or(self.italic),
            underline: over.underline.or(self.underline),
            strike: over.strike.or(self.strike),
            color: over.color.or(self.color),
            size: over.size.or(self.size),
            font: over.font.clone().or_else(|| self.font.clone()),
            highlight: over.highlight.or(self.highlight),
        }
    }
}

fn highlight(name: &str) -> Option<u32> {
    Some(match name {
        "yellow" => 0xFFFF00,
        "green" => 0x00FF00,
        "cyan" => 0x00FFFF,
        "magenta" => 0xFF00FF,
        "blue" => 0x0000FF,
        "red" => 0xFF0000,
        "lightGray" => 0xD3D3D3,
        "darkGray" => 0xA9A9A9,
        _ => return None,
    })
}

#[derive(Clone, Debug, Default)]
struct StyleDef {
    name: String,
    based: Option<String>,
    look: Look,
    align: Option<Align>,
    num: Option<(String, u8)>,
    before: Option<f32>,
    after: Option<f32>,
}

/// What a paragraph shows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Para {
    pub kind: Kind,
    pub align: Align,
    pub runs: Vec<Run>,
    /// Its pictures: relationship id, width and height in points.
    pub images: Vec<(String, f32, f32)>,
    /// Its own look (style and defaults), for its size and colour.
    pub look: Look,
    pub before: f32,
    pub after: f32,
    /// List: numbering id and level.
    pub list: Option<(String, u8)>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Run {
    pub text: String,
    pub look: Look,
    pub link: Option<String>,
}

impl Para {
    pub fn text(&self) -> String {
        self.runs.iter().map(|r| r.text.as_str()).collect()
    }
}

/// A run as edited: its text and marks.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NewRun {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
    pub color: Option<u32>,
    pub link: Option<String>,
}

#[derive(Clone)]
pub struct Docx {
    pub pkg: Package,
    head: String,
    pub blocks: Vec<Block>,
    tail: String,
    styles: HashMap<String, StyleDef>,
    defaults: Look,
    default_para: Option<String>,
    /// numId → (abstract id).
    nums: HashMap<String, String>,
    /// abstract id → each level's format.
    formats: HashMap<String, Vec<String>>,
}

impl Docx {
    pub fn read(bytes: &[u8]) -> Result<Self, String> {
        let pkg = Package::read(bytes)?;
        let doc = pkg
            .text(DOC)
            .ok_or_else(|| "This is not a Word document".to_owned())?;
        let toks = xml::tokens(&doc);
        let body = toks
            .iter()
            .position(|(t, _)| {
                matches!(
                    t,
                    Tok::Open {
                        name: "w:body",
                        empty: false,
                        ..
                    }
                )
            })
            .ok_or_else(|| "This document has no body".to_owned())?;
        let kids = xml::children(&toks, body);
        let head = doc[..toks[body].1.end].to_owned();
        let mut blocks = vec![];
        let mut tail_from = xml::element_at(&toks, body).end;
        let end_tag = tail_from - "</w:body>".len();
        for (name, r) in &kids {
            if name == "w:sectPr" {
                tail_from = r.start;
                continue;
            }
            blocks.push(read_block(name, &doc[r.clone()]));
        }
        if tail_from > end_tag {
            tail_from = end_tag;
        }
        let tail = doc[tail_from..].to_owned();
        let mut d = Self {
            pkg,
            head,
            blocks,
            tail,
            styles: HashMap::new(),
            defaults: Look::default(),
            default_para: None,
            nums: HashMap::new(),
            formats: HashMap::new(),
        };
        d.read_styles();
        d.read_numbering();
        Ok(d)
    }

    pub fn write(&self) -> Result<Vec<u8>, String> {
        let mut pkg = self.pkg.clone();
        pkg.put(DOC, self.document().into_bytes());
        pkg.write()
    }

    /// The document part as written now.
    pub fn document(&self) -> String {
        let mut out = self.head.clone();
        for b in &self.blocks {
            out.push_str(&b.xml());
        }
        out.push_str(&self.tail);
        out
    }

    fn read_styles(&mut self) {
        let Some(x) = self.pkg.text("word/styles.xml") else {
            return;
        };
        let toks = xml::tokens(&x);
        if let Some(r) = xml::find(&x, "w:rPrDefault") {
            self.defaults = Look::read(&x[r]);
        }
        for (i, (t, _)) in toks.iter().enumerate() {
            let Tok::Open {
                name: "w:style",
                attrs,
                empty: false,
            } = t
            else {
                continue;
            };
            let Some(id) = xml::attr(attrs, "w:styleId") else {
                continue;
            };
            let seg = &x[xml::element_at(&toks, i)];
            let mut s = StyleDef::default();
            let st = xml::tokens(seg);
            for (k, (t, _)) in st.iter().enumerate() {
                if let Tok::Open { name, attrs, .. } = t {
                    match *name {
                        "w:name" => s.name = xml::attr(attrs, "w:val").unwrap_or_default(),
                        "w:basedOn" => s.based = xml::attr(attrs, "w:val"),
                        "w:rPr" => s.look = Look::read(&seg[xml::element_at(&st, k)]),
                        "w:jc" => s.align = xml::attr(attrs, "w:val").map(|v| align_of(&v)),
                        "w:numId" => {
                            let lvl = xml::find(seg, "w:ilvl")
                                .and_then(|r| xml::attr(&seg[r], "w:val"))
                                .and_then(|v| v.parse().ok())
                                .unwrap_or(0);
                            s.num = xml::attr(attrs, "w:val").map(|v| (v, lvl));
                        }
                        "w:spacing" => {
                            s.before = xml::attr(attrs, "w:before")
                                .and_then(|v| v.parse::<f32>().ok())
                                .map(twips);
                            s.after = xml::attr(attrs, "w:after")
                                .and_then(|v| v.parse::<f32>().ok())
                                .map(twips);
                        }
                        _ => {}
                    }
                }
            }
            if xml::attr(attrs, "w:default").as_deref() == Some("1")
                && xml::attr(attrs, "w:type").as_deref() == Some("paragraph")
            {
                self.default_para = Some(id.clone());
            }
            self.styles.insert(id, s);
        }
    }

    fn read_numbering(&mut self) {
        let Some(x) = self.pkg.text("word/numbering.xml") else {
            return;
        };
        let toks = xml::tokens(&x);
        for (i, (t, _)) in toks.iter().enumerate() {
            match t {
                Tok::Open {
                    name: "w:abstractNum",
                    attrs,
                    empty: false,
                } => {
                    let Some(id) = xml::attr(attrs, "w:abstractNumId") else {
                        continue;
                    };
                    let seg = &x[xml::element_at(&toks, i)];
                    let mut levels = vec![];
                    for (t, _) in xml::tokens(seg) {
                        if let Tok::Open {
                            name: "w:numFmt",
                            attrs,
                            ..
                        } = t
                        {
                            levels.push(xml::attr(attrs, "w:val").unwrap_or_default());
                        }
                    }
                    self.formats.insert(id, levels);
                }
                Tok::Open {
                    name: "w:num",
                    attrs,
                    empty: false,
                } => {
                    let Some(id) = xml::attr(attrs, "w:numId") else {
                        continue;
                    };
                    let seg = &x[xml::element_at(&toks, i)];
                    if let Some(a) =
                        xml::find(seg, "w:abstractNumId").and_then(|r| xml::attr(&seg[r], "w:val"))
                    {
                        self.nums.insert(id, a);
                    }
                }
                _ => {}
            }
        }
    }

    /// A style and those it is based on, closest last.
    fn chain(&self, id: &str) -> Vec<&StyleDef> {
        let mut out = vec![];
        let mut at = Some(id.to_owned());
        while let Some(i) = at {
            let Some(s) = self.styles.get(&i) else { break };
            if out.len() > 10 {
                break;
            }
            out.push(s);
            at = s.based.clone();
        }
        out.reverse();
        out
    }

    fn style_look(&self, id: Option<&str>) -> Look {
        let mut l = self.defaults.clone();
        if let Some(id) = id {
            for s in self.chain(id) {
                l = l.and(&s.look);
            }
        }
        l
    }

    /// The kind a style gives (its name: `heading 1`, `Title`…).
    fn style_kind(&self, id: &str) -> Kind {
        for s in self.chain(id).iter().rev() {
            let n = s.name.to_ascii_lowercase();
            if n == "title" {
                return Kind::Title;
            }
            if let Some(l) = n.strip_prefix("heading ") {
                return Kind::Heading(l.trim().parse::<u8>().unwrap_or(1).clamp(1, 6));
            }
        }
        Kind::Normal
    }

    /// Whether a numbering's level is a bullet.
    fn bullet(&self, num: &str, level: u8) -> bool {
        self.nums
            .get(num)
            .and_then(|a| self.formats.get(a))
            .and_then(|f| f.get(level as usize))
            .is_none_or(|f| f == "bullet")
    }

    /// The style id named `name` (`heading 1`), if the document has it.
    fn style_named(&self, name: &str) -> Option<String> {
        self.styles
            .iter()
            .find(|(_, s)| s.name.eq_ignore_ascii_case(name))
            .map(|(id, _)| id.clone())
    }

    /// What paragraph `xml` shows.
    pub fn para(&self, xml: &str) -> Para {
        let toks = xml::tokens(xml);
        let ppr = toks
            .iter()
            .position(|(t, _)| {
                matches!(
                    t,
                    Tok::Open {
                        name: "w:pPr",
                        empty: false,
                        ..
                    }
                )
            })
            .map(|i| &xml[xml::element_at(&toks, i)])
            .unwrap_or("");
        let style = xml::find(ppr, "w:pStyle")
            .and_then(|r| xml::attr(&ppr[r], "w:val"))
            .or_else(|| self.default_para.clone());
        let mut p = Para {
            look: self.style_look(style.as_deref()),
            ..Para::default()
        };
        let defs = style.as_deref().map(|s| self.chain(s)).unwrap_or_default();
        for s in &defs {
            if let Some(a) = s.align {
                p.align = a;
            }
            if let Some(n) = &s.num {
                p.list = Some(n.clone());
            }
            if let Some(b) = s.before {
                p.before = b;
            }
            if let Some(a) = s.after {
                p.after = a;
            }
        }
        if let Some(r) = xml::find(ppr, "w:jc") {
            p.align = align_of(&xml::attr(&ppr[r], "w:val").unwrap_or_default());
        }
        if let Some(r) = xml::find(ppr, "w:spacing") {
            let a = &ppr[r];
            if let Some(v) = xml::attr(a, "w:before").and_then(|v| v.parse::<f32>().ok()) {
                p.before = twips(v);
            }
            if let Some(v) = xml::attr(a, "w:after").and_then(|v| v.parse::<f32>().ok()) {
                p.after = twips(v);
            }
        }
        if let Some(r) = xml::find(ppr, "w:numPr") {
            let n = &ppr[r];
            let id = xml::find(n, "w:numId").and_then(|r| xml::attr(&n[r], "w:val"));
            let lvl = xml::find(n, "w:ilvl")
                .and_then(|r| xml::attr(&n[r], "w:val"))
                .and_then(|v| v.parse().ok())
                .unwrap_or(0);
            p.list = id.filter(|i| i != "0").map(|i| (i, lvl));
        }
        p.kind = match &p.list {
            Some((n, l)) if self.bullet(n, *l) => Kind::Bullet(*l),
            Some((_, l)) => Kind::Number(*l),
            None => style
                .as_deref()
                .map(|s| self.style_kind(s))
                .unwrap_or_default(),
        };
        // Runs, with their links; deleted text skipped.
        let links: Vec<(Range<usize>, Option<String>)> = toks
            .iter()
            .enumerate()
            .filter_map(|(i, (t, _))| match t {
                Tok::Open {
                    name: "w:hyperlink",
                    attrs,
                    empty: false,
                } => {
                    let url = xml::attr(attrs, "r:id").and_then(|id| {
                        self.pkg
                            .rels(DOC)
                            .into_iter()
                            .find(|r| r.id == id)
                            .map(|r| r.target)
                    });
                    Some((xml::element_at(&toks, i), url))
                }
                _ => None,
            })
            .collect();
        let mut i = 0;
        while i < toks.len() {
            match &toks[i].0 {
                Tok::Open {
                    name: "w:del" | "w:pPr" | "w:moveFrom",
                    empty: false,
                    ..
                } => {
                    let end = xml::element_at(&toks, i).end;
                    while i < toks.len() && toks[i].1.start < end {
                        i += 1;
                    }
                    continue;
                }
                Tok::Open {
                    name: "w:r",
                    empty: false,
                    ..
                } => {
                    let r = xml::element_at(&toks, i);
                    let link = links
                        .iter()
                        .find(|(l, _)| l.start <= r.start && r.end <= l.end)
                        .and_then(|(_, u)| u.clone());
                    self.read_run(&xml[r.clone()], style.as_deref(), link, &mut p);
                    while i < toks.len() && toks[i].1.start < r.end {
                        i += 1;
                    }
                    continue;
                }
                _ => {}
            }
            i += 1;
        }
        p
    }

    fn read_run(&self, run: &str, para_style: Option<&str>, link: Option<String>, p: &mut Para) {
        let toks = xml::tokens(run);
        let mut look = self.style_look(para_style);
        let mut text = String::new();
        let mut i = 1;
        while i < toks.len() {
            match &toks[i].0 {
                Tok::Open {
                    name: "w:rPr",
                    empty: false,
                    ..
                } => {
                    let r = xml::element_at(&toks, i);
                    let seg = &run[r.clone()];
                    if let Some(rs) =
                        xml::find(seg, "w:rStyle").and_then(|k| xml::attr(&seg[k], "w:val"))
                    {
                        for s in self.chain(&rs) {
                            look = look.and(&s.look);
                        }
                    }
                    look = look.and(&Look::read(seg));
                    while i < toks.len() && toks[i].1.start < r.end {
                        i += 1;
                    }
                    continue;
                }
                Tok::Open {
                    name: "w:t",
                    empty: false,
                    ..
                } => {
                    if let Some((Tok::Text(s), _)) = toks.get(i + 1) {
                        text.push_str(&xml::unescape(s));
                    }
                }
                Tok::Open { name: "w:tab", .. } => text.push('\t'),
                Tok::Open {
                    name: "w:br" | "w:cr",
                    ..
                } => text.push('\n'),
                Tok::Open {
                    name: "w:noBreakHyphen",
                    ..
                } => text.push('-'),
                Tok::Open {
                    name: "w:drawing" | "w:pict",
                    empty: false,
                    ..
                } => {
                    let r = xml::element_at(&toks, i);
                    let seg = &run[r.clone()];
                    let rid = xml::find(seg, "a:blip")
                        .and_then(|k| xml::attr(&seg[k], "r:embed"))
                        .or_else(|| {
                            xml::find(seg, "v:imagedata").and_then(|k| xml::attr(&seg[k], "r:id"))
                        });
                    let (w, h) = xml::find(seg, "wp:extent")
                        .map(|k| {
                            let a = &seg[k];
                            let v = |n| {
                                xml::attr(a, n)
                                    .and_then(|v| v.parse::<i64>().ok())
                                    .map(super::emu_pt)
                                    .unwrap_or(100.)
                            };
                            (v("cx"), v("cy"))
                        })
                        .unwrap_or((200., 150.));
                    if let Some(rid) = rid {
                        p.images.push((rid, w, h));
                    }
                    while i < toks.len() && toks[i].1.start < r.end {
                        i += 1;
                    }
                    continue;
                }
                _ => {}
            }
            i += 1;
        }
        if !text.is_empty() {
            // One run with the one before when they look the same.
            match p.runs.last_mut() {
                Some(last) if last.look == look && last.link == link => last.text.push_str(&text),
                _ => p.runs.push(Run { text, look, link }),
            }
        }
    }

    /// The paragraph or table at `path`.
    pub fn block(&self, path: &[usize]) -> Option<&Block> {
        let (first, rest) = path.split_first()?;
        let b = self.blocks.get(*first)?;
        walk(b, rest)
    }

    pub fn block_mut(&mut self, path: &[usize]) -> Option<&mut Block> {
        let (first, rest) = path.split_first()?;
        let b = self.blocks.get_mut(*first)?;
        walk_mut(b, rest)
    }

    /// The list of blocks holding `path`'s last step (the body or a cell).
    pub fn list_mut(&mut self, path: &[usize]) -> Option<&mut Vec<Block>> {
        if path.len() == 1 {
            return Some(&mut self.blocks);
        }
        let n = path.len();
        let (cell_path, _) = path.split_at(n - 1);
        let (tpath, rc) = cell_path.split_at(cell_path.len() - 2);
        match self.block_mut(tpath)? {
            Block::Table(t) => Some(&mut t.rows.get_mut(rc[0])?.cells.get_mut(rc[1])?.blocks),
            _ => None,
        }
    }

    /// Every paragraph's place, in reading order.
    pub fn paths(&self) -> Vec<Path> {
        fn go(blocks: &[Block], at: &mut Path, out: &mut Vec<Path>) {
            for (i, b) in blocks.iter().enumerate() {
                at.push(i);
                match b {
                    Block::Para(_) => out.push(at.clone()),
                    Block::Table(t) => {
                        for (r, row) in t.rows.iter().enumerate() {
                            for (c, cell) in row.cells.iter().enumerate() {
                                at.push(r);
                                at.push(c);
                                go(&cell.blocks, at, out);
                                at.pop();
                                at.pop();
                            }
                        }
                    }
                    Block::Other(_) => {}
                }
                at.pop();
            }
        }
        let mut out = vec![];
        go(&self.blocks, &mut vec![], &mut out);
        out
    }

    /// How many words it has.
    pub fn words(&self) -> usize {
        self.paths()
            .iter()
            .filter_map(|p| match self.block(p) {
                Some(Block::Para(x)) => Some(xml::text_of(x, "w:t").split_whitespace().count()),
                _ => None,
            })
            .sum()
    }

    /// The page's size and margins (points): width, height, left, right, top, bottom.
    pub fn page(&self) -> [f32; 6] {
        let mut out = [595.3, 841.9, 72., 72., 72., 72.];
        let t = &self.tail;
        if let Some(r) = xml::find(t, "w:pgSz") {
            let a = &t[r];
            for (k, n) in [(0, "w:w"), (1, "w:h")] {
                if let Some(v) = xml::attr(a, n).and_then(|v| v.parse::<f32>().ok()) {
                    out[k] = twips(v);
                }
            }
        }
        if let Some(r) = xml::find(t, "w:pgMar") {
            let a = &t[r];
            for (k, n) in [(2, "w:left"), (3, "w:right"), (4, "w:top"), (5, "w:bottom")] {
                if let Some(v) = xml::attr(a, n).and_then(|v| v.parse::<f32>().ok()) {
                    out[k] = twips(v).abs();
                }
            }
        }
        out
    }

    /// A picture's bytes and extension, by its relationship id.
    pub fn image(&self, rid: &str) -> Option<(&[u8], String)> {
        let r = self.pkg.rels(DOC).into_iter().find(|r| r.id == rid)?;
        let name = package::resolve(DOC, &r.target);
        let ext = name.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
        Some((self.pkg.get(&name)?, ext))
    }

    /// Paragraph `orig` rewritten with new runs, kind and alignment (its other properties
    /// kept). Pictures and other objects stay only when `objects`.
    pub fn write_para(
        &mut self,
        orig: &str,
        runs: &[NewRun],
        kind: Kind,
        align: Align,
        objects: bool,
    ) -> String {
        let was = self.para(orig);
        let toks = xml::tokens(orig);
        let tag = match toks.first() {
            Some((
                Tok::Open {
                    name: "w:p", attrs, ..
                },
                _,
            )) => format!("<w:p{}>", strip_ids(attrs)),
            _ => "<w:p>".to_owned(),
        };
        let ppr = toks
            .iter()
            .position(|(t, _)| matches!(t, Tok::Open { name: "w:pPr", .. }))
            .map(|i| orig[xml::element_at(&toks, i)].to_owned());
        let mut props = Props::read(ppr.as_deref(), "w:pPr");
        if kind != was.kind {
            props.remove("w:pStyle");
            props.remove("w:numPr");
            match kind {
                Kind::Normal => {}
                Kind::Title => {
                    let id = self.ensure_style("Title");
                    props.set("w:pStyle", format!("<w:pStyle w:val=\"{id}\"/>"));
                }
                Kind::Heading(n) => {
                    let id = self.ensure_style(&format!("heading {}", n.clamp(1, 6)));
                    props.set("w:pStyle", format!("<w:pStyle w:val=\"{id}\"/>"));
                }
                Kind::Bullet(l) | Kind::Number(l) => {
                    let id = self.ensure_style("List Paragraph");
                    props.set("w:pStyle", format!("<w:pStyle w:val=\"{id}\"/>"));
                    let num = self.ensure_list(matches!(kind, Kind::Bullet(_)));
                    props.set(
                        "w:numPr",
                        format!(
                            "<w:numPr><w:ilvl w:val=\"{l}\"/><w:numId w:val=\"{num}\"/></w:numPr>"
                        ),
                    );
                }
            }
        }
        if align != was.align {
            props.set(
                "w:jc",
                format!(
                    "<w:jc w:val=\"{}\"/>",
                    match align {
                        Align::Left => "left",
                        Align::Center => "center",
                        Align::Right => "right",
                        Align::Justify => "both",
                    }
                ),
            );
        }
        let style = xml::find(&props.write(PPR), "w:pStyle")
            .and_then(|r| xml::attr(&props.write(PPR)[r], "w:val"))
            .or_else(|| self.default_para.clone());
        let inherited = self.style_look(style.as_deref());
        // The original runs: their properties (to keep their font, size, colour) and objects.
        let mut bases: Vec<(Look, String)> = vec![];
        let mut objects_at: Vec<(usize, String)> = vec![];
        let mut offset = 0;
        let mut i = 0;
        while i < toks.len() {
            if let Tok::Open {
                name: "w:r",
                empty: false,
                ..
            } = toks[i].0
            {
                let r = xml::element_at(&toks, i);
                let run = &orig[r.clone()];
                let rpr = xml::find(run, "w:rPr").map(|k| run[k].to_owned());
                let text: String = {
                    let mut p = Para::default();
                    self.read_run(run, None, None, &mut p);
                    p.text()
                };
                let has_object = ["<w:drawing", "<w:pict", "<w:object"]
                    .iter()
                    .any(|o| run.contains(o));
                if has_object {
                    objects_at.push((offset, run.to_owned()));
                } else if !text.is_empty() {
                    bases.push((
                        Look::read(rpr.as_deref().unwrap_or("")),
                        rpr.unwrap_or_default(),
                    ));
                }
                offset += text.chars().count();
                while i < toks.len() && toks[i].1.start < r.end {
                    i += 1;
                }
                continue;
            }
            i += 1;
        }
        let mut body = String::new();
        let mut at = 0usize;
        let mut objects_at = if objects { objects_at } else { vec![] };
        let mut link_open: Option<String> = None;
        for run in runs {
            let len = run.text.chars().count();
            // An object that stood inside this run goes before it.
            while let Some((o, x)) = objects_at.first().cloned() {
                if o > at + len {
                    break;
                }
                if link_open.take().is_some() {
                    body.push_str("</w:hyperlink>");
                }
                body.push_str(&x);
                objects_at.remove(0);
            }
            if link_open != run.link {
                if link_open.is_some() {
                    body.push_str("</w:hyperlink>");
                }
                if let Some(url) = &run.link {
                    let id = self.pkg.add_rel(DOC, REL_HYPERLINK, url, true);
                    body.push_str(&format!("<w:hyperlink r:id=\"{id}\" w:history=\"1\">"));
                }
                link_open = run.link.clone();
            }
            let base = bases
                .iter()
                .find(|(l, _)| {
                    l.bold.unwrap_or(false) == run.bold
                        && l.italic.unwrap_or(false) == run.italic
                        && l.underline.unwrap_or(false) == run.underline
                })
                .or(bases.first())
                .map(|(_, x)| x.clone());
            let mut rp = Props::read(base.as_deref().filter(|b| !b.is_empty()), "w:rPr");
            rp.remove("w:rStyle");
            for (name, cs, on, from_style) in [
                (
                    "w:b",
                    Some("w:bCs"),
                    run.bold,
                    inherited.bold.unwrap_or(false),
                ),
                (
                    "w:i",
                    Some("w:iCs"),
                    run.italic,
                    inherited.italic.unwrap_or(false),
                ),
                (
                    "w:strike",
                    None,
                    run.strike,
                    inherited.strike.unwrap_or(false),
                ),
            ] {
                rp.remove(name);
                if let Some(c) = cs {
                    rp.remove(c);
                }
                if on != from_style {
                    rp.set(
                        name,
                        if on {
                            format!("<{name}/>")
                        } else {
                            format!("<{name} w:val=\"0\"/>")
                        },
                    );
                }
            }
            rp.remove("w:u");
            if run.underline != inherited.underline.unwrap_or(false) {
                rp.set(
                    "w:u",
                    format!(
                        "<w:u w:val=\"{}\"/>",
                        if run.underline { "single" } else { "none" }
                    ),
                );
            }
            if let Some(c) = run.color {
                rp.set("w:color", format!("<w:color w:val=\"{c:06X}\"/>"));
            }
            if run.link.is_some()
                && let Some(id) = self.style_named("Hyperlink")
            {
                rp.set("w:rStyle", format!("<w:rStyle w:val=\"{id}\"/>"));
            }
            let rpr = rp.write(RPR);
            body.push_str(&runs_xml(&rpr, &run.text));
            at += len;
        }
        if link_open.is_some() {
            body.push_str("</w:hyperlink>");
        }
        for (_, x) in objects_at {
            body.push_str(&x);
        }
        format!("{tag}{}{body}</w:p>", props.write(PPR))
    }

    /// The id of the paragraph style named `name`, added when the document lacks it.
    pub fn ensure_style(&mut self, name: &str) -> String {
        if let Some(id) = self.style_named(name) {
            return id;
        }
        let id: String = name
            .split_whitespace()
            .map(|w| {
                let mut c = w.chars();
                c.next()
                    .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
                    .unwrap_or_default()
            })
            .collect();
        let normal = self.style_named("Normal");
        let based = normal
            .map(|n| format!("<w:basedOn w:val=\"{n}\"/>"))
            .unwrap_or_default();
        let (ppr, rpr) = match name {
            "Title" => ("<w:spacing w:after=\"120\"/>", "<w:sz w:val=\"56\"/>"),
            "heading 1" => (
                "<w:keepNext/><w:spacing w:before=\"240\" w:after=\"120\"/><w:outlineLvl w:val=\"0\"/>",
                "<w:b/><w:color w:val=\"1F3864\"/><w:sz w:val=\"32\"/>",
            ),
            "heading 2" => (
                "<w:keepNext/><w:spacing w:before=\"200\" w:after=\"80\"/><w:outlineLvl w:val=\"1\"/>",
                "<w:b/><w:color w:val=\"1F3864\"/><w:sz w:val=\"26\"/>",
            ),
            "heading 3" => (
                "<w:keepNext/><w:spacing w:before=\"160\" w:after=\"60\"/><w:outlineLvl w:val=\"2\"/>",
                "<w:b/><w:color w:val=\"1F3864\"/><w:sz w:val=\"24\"/>",
            ),
            "List Paragraph" => ("<w:ind w:left=\"720\"/><w:contextualSpacing/>", ""),
            _ => ("", ""),
        };
        let def = format!(
            "<w:style w:type=\"paragraph\" w:styleId=\"{id}\"><w:name w:val=\"{name}\"/>{based}<w:qFormat/>{}{}</w:style>",
            if ppr.is_empty() {
                String::new()
            } else {
                format!("<w:pPr>{ppr}</w:pPr>")
            },
            if rpr.is_empty() {
                String::new()
            } else {
                format!("<w:rPr>{rpr}</w:rPr>")
            },
        );
        let x = match self.pkg.text("word/styles.xml") {
            Some(x) => x,
            None => {
                self.pkg.add_rel(
                    DOC,
                    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles",
                    "styles.xml",
                    false,
                );
                self.pkg.content_type(
                    "/word/styles.xml",
                    "application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml",
                );
                "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<w:styles xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"></w:styles>".into()
            }
        };
        if let Some(k) = x.rfind("</w:styles>") {
            let x = format!("{}{def}{}", &x[..k], &x[k..]);
            self.pkg.put("word/styles.xml", x.into_bytes());
        }
        self.read_styles();
        id
    }

    /// A numbering for a bullet (or numbered) list: one of the document's, or one added.
    pub fn ensure_list(&mut self, bullet: bool) -> String {
        let mut ids: Vec<&String> = self.nums.keys().collect();
        ids.sort_by_key(|i| i.parse::<u32>().unwrap_or(u32::MAX));
        if let Some(id) = ids.iter().find(|id| {
            let b = self.bullet(id, 0);
            b == bullet
        }) {
            return (*id).clone();
        }
        let x = match self.pkg.text("word/numbering.xml") {
            Some(x) => x,
            None => {
                self.pkg.add_rel(
                    DOC,
                    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/numbering",
                    "numbering.xml",
                    false,
                );
                self.pkg.content_type(
                    "/word/numbering.xml",
                    "application/vnd.openxmlformats-officedocument.wordprocessingml.numbering+xml",
                );
                "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<w:numbering xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"></w:numbering>".into()
            }
        };
        let next = |v: Vec<&String>| {
            v.iter()
                .filter_map(|i| i.parse::<u32>().ok())
                .max()
                .map_or(1, |m| m + 1)
        };
        let abs = next(self.formats.keys().collect());
        let num = next(self.nums.keys().collect());
        let mut levels = String::new();
        for l in 0..9u32 {
            let (fmt, text) = if bullet {
                ("bullet", ["•", "◦", "▪"][l as usize % 3].to_owned())
            } else {
                (
                    ["decimal", "lowerLetter", "lowerRoman"][l as usize % 3],
                    format!("%{}.", l + 1),
                )
            };
            levels.push_str(&format!(
                "<w:lvl w:ilvl=\"{l}\"><w:start w:val=\"1\"/><w:numFmt w:val=\"{fmt}\"/><w:lvlText w:val=\"{text}\"/><w:lvlJc w:val=\"left\"/><w:pPr><w:ind w:left=\"{}\" w:hanging=\"360\"/></w:pPr></w:lvl>",
                720 * (l + 1)
            ));
        }
        let abs_xml = format!(
            "<w:abstractNum w:abstractNumId=\"{abs}\"><w:multiLevelType w:val=\"hybridMultilevel\"/>{levels}</w:abstractNum>"
        );
        let num_xml =
            format!("<w:num w:numId=\"{num}\"><w:abstractNumId w:val=\"{abs}\"/></w:num>");
        // Abstract numberings go before every <w:num>.
        let toks = xml::tokens(&x);
        let first_num = toks
            .iter()
            .find(|(t, _)| matches!(t, Tok::Open { name: "w:num", .. }))
            .map(|(_, r)| r.start);
        let end = x.rfind("</w:numbering>").unwrap_or(x.len());
        let x = match first_num {
            Some(k) => format!("{}{abs_xml}{}{num_xml}{}", &x[..k], &x[k..end], &x[end..]),
            None => format!("{}{abs_xml}{num_xml}{}", &x[..end], &x[end..]),
        };
        self.pkg.put("word/numbering.xml", x.into_bytes());
        self.read_numbering();
        num.to_string()
    }

    /// A paragraph holding a picture (its bytes, extension, size in points).
    pub fn image_para(&mut self, bytes: Vec<u8>, ext: &str, w: f32, h: f32) -> String {
        let ext = ext.to_ascii_lowercase();
        let name = self.pkg.free_name("word/media/cleis", &ext);
        self.pkg.content_type(&ext, package::image_type(&ext));
        self.pkg.put(&name, bytes);
        let rid = self
            .pkg
            .add_rel(DOC, REL_IMAGE, name.trim_start_matches("word/"), false);
        self.ensure_ns(
            "wp",
            "http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing",
        );
        self.ensure_ns(
            "r",
            "http://schemas.openxmlformats.org/officeDocument/2006/relationships",
        );
        let (cx, cy) = ((w * 12700.) as i64, (h * 12700.) as i64);
        let n = self.pkg.parts.len();
        format!(
            "<w:p><w:r><w:drawing><wp:inline distT=\"0\" distB=\"0\" distL=\"0\" distR=\"0\"><wp:extent cx=\"{cx}\" cy=\"{cy}\"/><wp:docPr id=\"{n}\" name=\"Picture {n}\"/><a:graphic xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\"><a:graphicData uri=\"http://schemas.openxmlformats.org/drawingml/2006/picture\"><pic:pic xmlns:pic=\"http://schemas.openxmlformats.org/drawingml/2006/picture\"><pic:nvPicPr><pic:cNvPr id=\"{n}\" name=\"Picture {n}\"/><pic:cNvPicPr/></pic:nvPicPr><pic:blipFill><a:blip r:embed=\"{rid}\"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill><pic:spPr><a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"{cx}\" cy=\"{cy}\"/></a:xfrm><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></pic:spPr></pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p>"
        )
    }

    /// A table of `rows` × `cols` empty cells, as wide as the text.
    pub fn new_table(&self, rows: usize, cols: usize) -> Table {
        let [w, _, l, r, ..] = self.page();
        let col = (((w - l - r) * 20.) / cols.max(1) as f32) as i64;
        let mut head =
            "<w:tbl><w:tblPr><w:tblW w:w=\"0\" w:type=\"auto\"/><w:tblBorders>".to_owned();
        for side in ["top", "left", "bottom", "right", "insideH", "insideV"] {
            head.push_str(&format!(
                "<w:{side} w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"auto\"/>"
            ));
        }
        head.push_str("</w:tblBorders><w:tblLook w:val=\"04A0\"/></w:tblPr><w:tblGrid>");
        for _ in 0..cols {
            head.push_str(&format!("<w:gridCol w:w=\"{col}\"/>"));
        }
        head.push_str("</w:tblGrid>");
        let cell = || Cell {
            head: format!("<w:tc><w:tcPr><w:tcW w:w=\"{col}\" w:type=\"dxa\"/></w:tcPr>"),
            blocks: vec![Block::Para("<w:p/>".into())],
            tail: "</w:tc>".into(),
        };
        Table {
            head,
            rows: (0..rows)
                .map(|_| Row {
                    head: "<w:tr>".into(),
                    cells: (0..cols).map(|_| cell()).collect(),
                    tail: "</w:tr>".into(),
                })
                .collect(),
            tail: "</w:tbl>".into(),
        }
    }

    /// Declares namespace `prefix` on the document when it lacks it.
    fn ensure_ns(&mut self, prefix: &str, uri: &str) {
        let decl = format!("xmlns:{prefix}=");
        if self.head.contains(&decl) {
            return;
        }
        if let Some(k) = self.head.find("<w:document") {
            let at = k + "<w:document".len();
            self.head
                .insert_str(at, &format!(" xmlns:{prefix}=\"{uri}\""));
        }
    }
}

fn walk<'a>(b: &'a Block, rest: &[usize]) -> Option<&'a Block> {
    if rest.is_empty() {
        return Some(b);
    }
    let Block::Table(t) = b else { return None };
    let cell = t.rows.get(rest[0])?.cells.get(rest[1])?;
    walk(cell.blocks.get(*rest.get(2)?)?, &rest[3..])
}

fn walk_mut<'a>(b: &'a mut Block, rest: &[usize]) -> Option<&'a mut Block> {
    if rest.is_empty() {
        return Some(b);
    }
    let Block::Table(t) = b else { return None };
    let cell = t.rows.get_mut(rest[0])?.cells.get_mut(rest[1])?;
    walk_mut(cell.blocks.get_mut(*rest.get(2)?)?, &rest[3..])
}

fn align_of(v: &str) -> Align {
    match v {
        "center" => Align::Center,
        "right" | "end" => Align::Right,
        "both" | "distribute" => Align::Justify,
        _ => Align::Left,
    }
}

/// `w14:paraId` and `w14:textId` must stay unique: a rewritten paragraph drops them.
fn strip_ids(attrs: &str) -> String {
    let mut out = attrs.to_owned();
    for n in ["w14:paraId", "w14:textId"] {
        if let Some(k) = out.find(&format!("{n}=\"")) {
            let rest = &out[k + n.len() + 2..];
            if let Some(e) = rest.find('"') {
                let end = k + n.len() + 2 + e + 1;
                out.replace_range(k..end, "");
            }
        }
    }
    out.split_whitespace().map(|a| format!(" {a}")).collect()
}

/// Runs for `text`: tabs and line breaks as Word writes them.
fn runs_xml(rpr: &str, text: &str) -> String {
    let mut out = String::new();
    let mut part = String::new();
    let flush = |part: &mut String, out: &mut String| {
        if !part.is_empty() {
            out.push_str(&format!(
                "<w:t xml:space=\"preserve\">{}</w:t>",
                xml::escape(part)
            ));
            part.clear();
        }
    };
    let mut inner = String::new();
    for c in text.chars() {
        match c {
            '\t' => {
                flush(&mut part, &mut inner);
                inner.push_str("<w:tab/>");
            }
            '\n' => {
                flush(&mut part, &mut inner);
                inner.push_str("<w:br/>");
            }
            c => part.push(c),
        }
    }
    flush(&mut part, &mut inner);
    if inner.is_empty() {
        return String::new();
    }
    out.push_str(&format!("<w:r>{rpr}{inner}</w:r>"));
    out
}

fn read_block(name: &str, x: &str) -> Block {
    match name {
        "w:p" => Block::Para(x.to_owned()),
        "w:tbl" => read_table(x).map_or_else(|| Block::Other(x.to_owned()), Block::Table),
        _ => Block::Other(x.to_owned()),
    }
}

/// Cuts an element into what comes before its children called `child`, those children, and
/// what follows them.
fn split<'a>(x: &'a str, child: &str) -> Option<(&'a str, Vec<&'a str>, &'a str)> {
    let toks = xml::tokens(x);
    let kids = xml::children(&toks, 0);
    let mine: Vec<&(String, Range<usize>)> = kids.iter().filter(|(n, _)| n == child).collect();
    let first = mine.first()?.1.start;
    let last = mine.last()?.1.end;
    // Anything else between them stays with the child before.
    let mut parts = vec![];
    for (k, (_, r)) in mine.iter().enumerate() {
        let end = mine.get(k + 1).map_or(r.end, |n| n.1.start);
        parts.push(&x[r.start..end]);
    }
    Some((&x[..first], parts, &x[last..]))
}

fn read_table(x: &str) -> Option<Table> {
    let (head, rows, tail) = split(x, "w:tr")?;
    let mut out = vec![];
    for r in rows {
        let (rh, cells, rt) = split(r, "w:tc").unwrap_or((r, vec![], ""));
        let mut cs = vec![];
        for c in cells {
            let toks = xml::tokens(c);
            let kids = xml::children(&toks, 0);
            let close = c.rfind("</w:tc>")?;
            let mut head_end = toks[0].1.end;
            let mut blocks = vec![];
            for (n, r) in &kids {
                if n == "w:tcPr" {
                    head_end = r.end;
                } else if r.end <= close {
                    blocks.push(read_block(n, &c[r.clone()]));
                }
            }
            if blocks.is_empty() {
                blocks.push(Block::Para("<w:p/>".into()));
            }
            cs.push(Cell {
                head: c[..head_end].to_owned(),
                blocks,
                tail: c[close..].to_owned(),
            });
        }
        out.push(Row {
            head: rh.to_owned(),
            cells: cs,
            tail: rt.to_owned(),
        });
    }
    Some(Table {
        head: head.to_owned(),
        rows: out,
        tail: tail.to_owned(),
    })
}

impl Table {
    /// A row added after row `after` (as many cells as it has, empty).
    pub fn add_row(&mut self, after: usize) {
        let Some(r) = self.rows.get(after).cloned() else {
            return;
        };
        let mut r = r;
        for c in &mut r.cells {
            c.blocks = vec![Block::Para(empty_like(&c.blocks))];
        }
        r.head = format!("<w:tr{}", r.head.trim_start_matches("<w:tr"));
        self.rows.insert(after + 1, r);
    }

    pub fn remove_row(&mut self, at: usize) {
        if self.rows.len() > 1 && at < self.rows.len() {
            self.rows.remove(at);
        }
    }

    /// A column added after column `after` (an empty copy of its cells, its grid width).
    pub fn add_column(&mut self, after: usize) {
        for r in &mut self.rows {
            if let Some(c) = r.cells.get(after).cloned() {
                let mut c = c;
                c.blocks = vec![Block::Para(empty_like(&c.blocks))];
                r.cells.insert(after + 1, c);
            }
        }
        self.grid_edit(after, true);
    }

    pub fn remove_column(&mut self, at: usize) {
        if self.rows.iter().all(|r| r.cells.len() <= 1) {
            return;
        }
        for r in &mut self.rows {
            if at < r.cells.len() && r.cells.len() > 1 {
                r.cells.remove(at);
            }
        }
        self.grid_edit(at, false);
    }

    fn grid_edit(&mut self, at: usize, add: bool) {
        let toks = xml::tokens(&self.head);
        let cols: Vec<Range<usize>> = toks
            .iter()
            .filter(|(t, _)| {
                matches!(
                    t,
                    Tok::Open {
                        name: "w:gridCol",
                        ..
                    }
                )
            })
            .map(|(_, r)| r.clone())
            .collect();
        let Some(r) = cols.get(at).cloned() else {
            return;
        };
        if add {
            let c = self.head[r.clone()].to_owned();
            self.head.insert_str(r.end, &c);
        } else if cols.len() > 1 {
            self.head.replace_range(r, "");
        }
    }
}

/// An empty paragraph keeping the properties of the first one of `blocks`.
fn empty_like(blocks: &[Block]) -> String {
    let Some(Block::Para(p)) = blocks.first() else {
        return "<w:p/>".into();
    };
    match xml::find(p, "w:pPr") {
        Some(r) => format!("<w:p>{}</w:p>", &p[r]),
        None => "<w:p/>".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let doc = r#"<?xml version="1.0" encoding="UTF-8"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><w:body><w:p w14:paraId="1A"><w:pPr><w:pStyle w:val="Titre1"/></w:pPr><w:r><w:t>Studio lease</w:t></w:r></w:p><w:p><w:r><w:rPr><w:rFonts w:ascii="Calibri"/><w:sz w:val="22"/></w:rPr><w:t xml:space="preserve">Between </w:t></w:r><w:r><w:rPr><w:rFonts w:ascii="Calibri"/><w:b/><w:sz w:val="22"/></w:rPr><w:t>Example Studio</w:t></w:r><w:r><w:t>.</w:t></w:r></w:p><w:tbl><w:tblPr/><w:tblGrid><w:gridCol w:w="4000"/><w:gridCol w:w="2000"/></w:tblGrid><w:tr><w:tc><w:tcPr><w:tcW w:w="4000" w:type="dxa"/></w:tcPr><w:p><w:r><w:t>Monthly rent</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>2 400 EUR</w:t></w:r></w:p></w:tc></w:tr></w:tbl><w:sectPr><w:pgSz w:w="11906" w:h="16838"/></w:sectPr></w:body></w:document>"#;
        let styles = r#"<?xml version="1.0"?><w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:docDefaults><w:rPrDefault><w:rPr><w:sz w:val="24"/></w:rPr></w:rPrDefault></w:docDefaults><w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/></w:style><w:style w:type="paragraph" w:styleId="Titre1"><w:name w:val="heading 1"/><w:basedOn w:val="Normal"/><w:rPr><w:b/><w:color w:val="1F3864"/><w:sz w:val="40"/></w:rPr></w:style></w:styles>"#;
        let mut p = Package::default();
        p.put("[Content_Types].xml", br#"<?xml version="1.0"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="xml" ContentType="application/xml"/></Types>"#.to_vec());
        p.put("word/document.xml", doc.as_bytes().to_vec());
        p.put("word/styles.xml", styles.as_bytes().to_vec());
        p.write().unwrap()
    }

    #[test]
    fn read_kept_and_edited() {
        let d = Docx::read(&sample()).unwrap();
        // Nothing edited: the same document part.
        assert_eq!(
            d.document(),
            String::from_utf8(Package::read(&sample()).unwrap().get(DOC).unwrap().to_vec())
                .unwrap()
        );
        assert_eq!(d.blocks.len(), 3);
        let Block::Para(t) = &d.blocks[0] else {
            panic!()
        };
        let title = d.para(t);
        assert_eq!(title.kind, Kind::Heading(1));
        assert_eq!(title.runs[0].look.size, Some(20.));
        assert_eq!(title.runs[0].look.bold, Some(true));
        let Block::Para(x) = &d.blocks[1] else {
            panic!()
        };
        let p = d.para(x);
        assert_eq!(p.text(), "Between Example Studio.");
        assert_eq!(p.runs[1].look.bold, Some(true));
        assert_eq!(p.runs[0].look.font.as_deref(), Some("Calibri"));
        assert_eq!(d.words(), 10);
        assert_eq!(
            d.paths(),
            vec![vec![0], vec![1], vec![2, 0, 0, 0], vec![2, 0, 1, 0]]
        );
        let Some(Block::Table(t)) = d.block(&[2]) else {
            panic!()
        };
        assert_eq!(t.grid(), vec![4000., 2000.]);
        assert_eq!(d.page()[0], 595.3);
    }

    #[test]
    fn a_paragraph_rewritten() {
        let mut d = Docx::read(&sample()).unwrap();
        let Block::Para(x) = d.blocks[1].clone() else {
            panic!()
        };
        let runs = vec![
            NewRun {
                text: "Between ".into(),
                ..Default::default()
            },
            NewRun {
                text: "Example Studio".into(),
                bold: true,
                italic: true,
                ..Default::default()
            },
            NewRun {
                text: " site".into(),
                link: Some("https://example-studio.com".into()),
                ..Default::default()
            },
        ];
        let new = d.write_para(&x, &runs, Kind::Bullet(0), Align::Center, true);
        assert!(
            new.contains("<w:rFonts w:ascii=\"Calibri\"/><w:b/><w:i/>"),
            "{new}"
        );
        assert!(new.contains("<w:jc w:val=\"center\"/>"));
        assert!(new.contains("<w:hyperlink r:id="));
        d.blocks[1] = Block::Para(new);
        let back = Docx::read(&d.write().unwrap()).unwrap();
        let Block::Para(x) = &back.blocks[1] else {
            panic!()
        };
        let p = back.para(x);
        assert_eq!(p.kind, Kind::Bullet(0));
        assert_eq!(p.align, Align::Center);
        assert_eq!(p.text(), "Between Example Studio site");
        assert_eq!(
            p.runs[2].link.as_deref(),
            Some("https://example-studio.com")
        );
        assert!(back.pkg.has("word/numbering.xml"));
        // The heading made Normal, then bold taken away from its text explicitly.
        let Block::Para(t) = back.blocks[0].clone() else {
            panic!()
        };
        let mut back = back;
        let t2 = back.write_para(
            &t,
            &[NewRun {
                text: "Studio lease".into(),
                ..Default::default()
            }],
            Kind::Heading(1),
            Align::Left,
            true,
        );
        assert!(t2.contains("<w:b w:val=\"0\"/>"), "{t2}");
        assert!(!t2.contains("paraId"));
        let p = back.para(&t2);
        assert_eq!(p.runs[0].look.bold, Some(false));
    }

    #[test]
    fn tables_grow_and_shrink() {
        let d = Docx::read(&sample()).unwrap();
        let Some(Block::Table(t)) = d.block(&[2]) else {
            panic!()
        };
        let mut t = t.clone();
        t.add_row(0);
        t.add_column(1);
        assert_eq!(t.rows.len(), 2);
        assert_eq!(t.rows[1].cells.len(), 3);
        assert_eq!(t.grid().len(), 3);
        t.remove_column(0);
        t.remove_row(0);
        assert_eq!(t.grid(), vec![2000., 2000.]);
        let back = read_table(&t.write()).unwrap();
        assert_eq!(back, t);
        let n = d.new_table(2, 3);
        assert_eq!(read_table(&n.write()).unwrap().rows[1].cells.len(), 3);
    }
}
