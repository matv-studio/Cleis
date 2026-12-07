//! A PowerPoint deck (.pptx) read and edited by Cleis (D-202, mockup 64h).
//!
//! Each slide stays the XML it came with; an edit rewrites only what it touches: a text box's
//! paragraphs (their first paragraph's and run's properties kept), a shape's place and size, a
//! shape added or removed, a slide added, copied, hidden, moved or removed.

use std::collections::HashMap;
use std::ops::Range;

use super::package::{self, Package, REL_IMAGE};
use super::xml::{self, Tok};
use super::{emu_pt, hex_color};

const PRES: &str = "ppt/presentation.xml";

/// A shape tree's place and its children (name, place).
type Tree = (Range<usize>, Vec<(String, Range<usize>)>);
const REL_SLIDE: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/slide";
const REL_LAYOUT: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideLayout";
const REL_NOTES: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/notesSlide";
const SLIDE_TYPE: &str = "application/vnd.openxmlformats-officedocument.presentationml.slide+xml";

#[derive(Clone, Debug)]
pub struct Slide {
    pub part: String,
    /// Its relationship from the presentation.
    pub rid: String,
    pub id: u32,
    pub xml: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Align {
    #[default]
    Left,
    Center,
    Right,
    Justify,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Anchor {
    #[default]
    Top,
    Middle,
    Bottom,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    Text,
    Picture,
    Table,
    Other,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Run {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
    /// Points.
    pub size: f32,
    pub color: u32,
    pub font: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Para {
    pub runs: Vec<Run>,
    pub align: Align,
    pub level: u8,
    pub bullet: Option<String>,
    /// Points: the size an empty line has.
    pub size: f32,
    pub color: u32,
}

impl Para {
    pub fn text(&self) -> String {
        self.runs.iter().map(|r| r.text.as_str()).collect()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Shape {
    /// Its place among the slide's shapes (`p:spTree` children), for edits.
    pub at: usize,
    pub kind: Kind,
    /// Placeholder type (`title`, `body`…), when it is one.
    pub ph: Option<String>,
    /// Points.
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub fill: Option<u32>,
    pub line: Option<u32>,
    pub round: bool,
    pub ellipse: bool,
    pub paras: Vec<Para>,
    pub anchor: Anchor,
    /// Inner margins (points): left, top, right, bottom.
    pub inset: [f32; 4],
    pub image: Option<String>,
    pub table: Vec<Vec<Vec<Para>>>,
    pub cols: Vec<f32>,
}

impl Shape {
    pub fn text(&self) -> String {
        self.paras
            .iter()
            .map(|p| p.text())
            .collect::<Vec<_>>()
            .join("\n")
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Back {
    Solid(u32),
    Gradient(u32, u32),
    /// A picture: its part.
    Image(String),
}

/// A run as edited.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NewRun {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
    pub color: Option<u32>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct NewPara {
    pub runs: Vec<NewRun>,
    pub align: Option<Align>,
}

#[derive(Clone)]
pub struct Deck {
    pub pkg: Package,
    pub slides: Vec<Slide>,
    /// Points.
    pub size: (f32, f32),
    theme: HashMap<String, u32>,
    /// A slide layout's or master's XML, by part.
    parts: HashMap<String, String>,
}

impl Deck {
    pub fn read(bytes: &[u8]) -> Result<Self, String> {
        let pkg = Package::read(bytes)?;
        let pres = pkg
            .text(PRES)
            .ok_or_else(|| "This is not a PowerPoint deck".to_owned())?;
        let rels = pkg.rels(PRES);
        let mut size = (720., 540.);
        if let Some(r) = xml::find(&pres, "p:sldSz") {
            let a = &pres[r];
            let v = |n| xml::attr(a, n).and_then(|v| v.parse::<i64>().ok());
            if let (Some(cx), Some(cy)) = (v("cx"), v("cy")) {
                size = (emu_pt(cx), emu_pt(cy));
            }
        }
        let mut slides = vec![];
        for (t, _) in xml::tokens(&pres) {
            if let Tok::Open {
                name: "p:sldId",
                attrs,
                ..
            } = t
            {
                let (Some(id), Some(rid)) = (xml::attr(attrs, "id"), xml::attr(attrs, "r:id"))
                else {
                    continue;
                };
                let Some(rel) = rels.iter().find(|r| r.id == rid) else {
                    continue;
                };
                let part = package::resolve(PRES, &rel.target);
                let Some(xml) = pkg.text(&part) else { continue };
                slides.push(Slide {
                    part,
                    rid,
                    id: id.parse().unwrap_or(256),
                    xml,
                });
            }
        }
        let mut parts = HashMap::new();
        for (name, b) in &pkg.parts {
            if (name.starts_with("ppt/slideLayouts/slideLayout")
                || name.starts_with("ppt/slideMasters/slideMaster")
                || name.starts_with("ppt/notesSlides/"))
                && name.ends_with(".xml")
            {
                parts.insert(name.clone(), String::from_utf8_lossy(b).into_owned());
            }
        }
        let mut d = Self {
            pkg,
            slides,
            size,
            theme: HashMap::new(),
            parts,
        };
        d.read_theme();
        Ok(d)
    }

    pub fn write(&self) -> Result<Vec<u8>, String> {
        let mut pkg = self.pkg.clone();
        for s in &self.slides {
            pkg.put(&s.part, s.xml.clone().into_bytes());
        }
        for (name, x) in &self.parts {
            if name.starts_with("ppt/notesSlides/") {
                pkg.put(name, x.clone().into_bytes());
            }
        }
        // The slides' order.
        if let Some(pres) = pkg.text(PRES) {
            let list: String = self
                .slides
                .iter()
                .map(|s| format!("<p:sldId id=\"{}\" r:id=\"{}\"/>", s.id, s.rid))
                .collect();
            let out = match xml::find(&pres, "p:sldIdLst") {
                Some(r) => format!(
                    "{}<p:sldIdLst>{list}</p:sldIdLst>{}",
                    &pres[..r.start],
                    &pres[r.end..]
                ),
                None => match pres.find("<p:sldSz") {
                    Some(k) => format!(
                        "{}<p:sldIdLst>{list}</p:sldIdLst>{}",
                        &pres[..k],
                        &pres[k..]
                    ),
                    None => pres,
                },
            };
            pkg.put(PRES, out.into_bytes());
        }
        pkg.write()
    }

    fn read_theme(&mut self) {
        let name = self
            .pkg
            .parts
            .iter()
            .map(|(n, _)| n)
            .find(|n| n.starts_with("ppt/theme/theme") && n.ends_with(".xml"))
            .cloned();
        let Some(x) = name.and_then(|n| self.pkg.text(&n)) else {
            return;
        };
        let Some(r) = xml::find(&x, "a:clrScheme") else {
            return;
        };
        let cs = &x[r];
        let toks = xml::tokens(cs);
        for (name, r) in xml::children(&toks, 0) {
            let key = name.trim_start_matches("a:").to_owned();
            let seg = &cs[r];
            let c = xml::find(seg, "a:srgbClr")
                .and_then(|k| xml::attr(&seg[k], "val"))
                .or_else(|| xml::find(seg, "a:sysClr").and_then(|k| xml::attr(&seg[k], "lastClr")))
                .and_then(|v| hex_color(&v));
            if let Some(c) = c {
                self.theme.insert(key, c);
            }
        }
        for (a, b) in [
            ("tx1", "dk1"),
            ("bg1", "lt1"),
            ("tx2", "dk2"),
            ("bg2", "lt2"),
        ] {
            if let Some(c) = self.theme.get(b).copied() {
                self.theme.insert(a.into(), c);
            }
        }
    }

    /// The first colour named in `x` (`srgbClr`, `schemeClr`, `sysClr`, `prstClr`), with its
    /// luminance changes.
    pub fn color_in(&self, x: &str) -> Option<u32> {
        let toks = xml::tokens(x);
        let i = toks.iter().position(|(t, _)| {
            matches!(
                t,
                Tok::Open {
                    name: "a:srgbClr" | "a:schemeClr" | "a:sysClr" | "a:prstClr",
                    ..
                }
            )
        })?;
        let Tok::Open { name, attrs, .. } = &toks[i].0 else {
            return None;
        };
        let base = match *name {
            "a:srgbClr" => xml::attr(attrs, "val").and_then(|v| hex_color(&v)),
            "a:schemeClr" => xml::attr(attrs, "val").and_then(|v| {
                self.theme.get(&v).copied().or(match v.as_str() {
                    "tx1" | "dk1" => Some(0x000000),
                    "bg1" | "lt1" => Some(0xFFFFFF),
                    _ => None,
                })
            }),
            "a:sysClr" => xml::attr(attrs, "lastClr").and_then(|v| hex_color(&v)),
            "a:prstClr" => match xml::attr(attrs, "val").as_deref() {
                Some("white") => Some(0xFFFFFF),
                Some("black") => Some(0),
                _ => None,
            },
            _ => None,
        }?;
        let el = &x[xml::element_at(&toks, i)];
        let num = |n: &str| {
            xml::find(el, n)
                .and_then(|r| xml::attr(&el[r], "val"))
                .and_then(|v| v.parse::<f32>().ok())
                .map(|v| v / 100000.)
        };
        let (m, o) = (num("a:lumMod"), num("a:lumOff"));
        let (shade, tint) = (num("a:shade"), num("a:tint"));
        if m.is_none() && o.is_none() && shade.is_none() && tint.is_none() {
            return Some(base);
        }
        let (h, s, mut l) = hsl(base);
        if let Some(m) = m {
            l *= m;
        }
        if let Some(o) = o {
            l += o;
        }
        if let Some(sh) = shade {
            l *= sh;
        }
        if let Some(ti) = tint {
            l = l * ti + (1. - ti);
        }
        Some(rgb(h, s, l.clamp(0., 1.)))
    }

    /// The layout and master behind a slide (or a layout).
    fn behind(&self, part: &str) -> Vec<String> {
        let mut out = vec![];
        let mut at = part.to_owned();
        for _ in 0..2 {
            let next = self
                .pkg
                .rels(&at)
                .into_iter()
                .find(|r| r.kind.ends_with("/slideLayout") || r.kind.ends_with("/slideMaster"));
            let Some(r) = next else { break };
            let p = package::resolve(&at, &r.target);
            out.push(p.clone());
            at = p;
        }
        out
    }

    /// A slide's background (its own, its layout's or its master's).
    pub fn back(&self, i: usize) -> Back {
        let Some(s) = self.slides.get(i) else {
            return Back::Solid(0xFFFFFF);
        };
        let mut chain = vec![(s.part.clone(), s.xml.clone())];
        for p in self.behind(&s.part) {
            if let Some(x) = self.parts.get(&p) {
                chain.push((p, x.clone()));
            }
        }
        for (part, x) in chain {
            let Some(r) = xml::find(&x, "p:bg") else {
                continue;
            };
            let bg = &x[r];
            if let Some(r) = xml::find(bg, "a:blip")
                && let Some(id) = xml::attr(&bg[r], "r:embed")
                && let Some(rel) = self.pkg.rels(&part).into_iter().find(|x| x.id == id)
            {
                return Back::Image(package::resolve(&part, &rel.target));
            }
            if let Some(r) = xml::find(bg, "a:gradFill") {
                let g = &bg[r];
                let toks = xml::tokens(g);
                let stops: Vec<u32> = toks
                    .iter()
                    .enumerate()
                    .filter(|(_, (t, _))| {
                        matches!(
                            t,
                            Tok::Open {
                                name: "a:gs",
                                empty: false,
                                ..
                            }
                        )
                    })
                    .filter_map(|(k, _)| self.color_in(&g[xml::element_at(&toks, k)]))
                    .collect();
                if let (Some(a), Some(b)) = (stops.first(), stops.last()) {
                    return Back::Gradient(*a, *b);
                }
            }
            if let Some(c) = self.color_in(bg) {
                return Back::Solid(c);
            }
        }
        Back::Solid(self.theme.get("lt1").copied().unwrap_or(0xFFFFFF))
    }

    /// The `p:spTree` of `x`: its tokens' range of children.
    fn tree(x: &str) -> Option<Tree> {
        let toks = xml::tokens(x);
        let i = toks.iter().position(|(t, _)| {
            matches!(
                t,
                Tok::Open {
                    name: "p:spTree",
                    empty: false,
                    ..
                }
            )
        })?;
        let r = xml::element_at(&toks, i);
        Some((r, xml::children(&toks, i)))
    }

    /// The placeholder shape of a layout or master matching `ph` (type, index).
    fn ph_shape(&self, part: &str, ty: &str, idx: Option<&str>) -> Option<String> {
        let x = self.parts.get(part)?;
        let (_, kids) = Self::tree(x)?;
        let mut by_type = None;
        for (_, r) in kids {
            let seg = &x[r];
            let Some(k) = xml::find(seg, "p:ph") else {
                continue;
            };
            let a = &seg[k];
            let t = xml::attr(a, "type").unwrap_or_else(|| "body".into());
            let same_type =
                t == ty || (ty == "ctrTitle" && t == "title") || (ty == "subTitle" && t == "body");
            if idx.is_some() && xml::attr(a, "idx").as_deref() == idx && t == ty {
                return Some(seg.to_owned());
            }
            if same_type && by_type.is_none() {
                by_type = Some(seg.to_owned());
            }
        }
        by_type
    }

    /// The shapes of slide `i`, as drawn.
    pub fn shapes(&self, i: usize) -> Vec<Shape> {
        let Some(s) = self.slides.get(i) else {
            return vec![];
        };
        self.shapes_of(&s.part, &s.xml)
    }

    fn shapes_of(&self, part: &str, x: &str) -> Vec<Shape> {
        let Some((_, kids)) = Self::tree(x) else {
            return vec![];
        };
        let behind = self.behind(part);
        let mut out = vec![];
        for (at, (name, r)) in kids.iter().enumerate() {
            let seg = &x[r.clone()];
            match name.as_str() {
                "p:sp" | "p:pic" | "p:graphicFrame" | "p:cxnSp" => {
                    if let Some(sh) = self.shape(at, name, seg, &behind, part) {
                        out.push(sh);
                    }
                }
                "p:grpSp" => {
                    // A group's shapes, at their own places (its offset is usually kept).
                    for (n, r) in xml::children(&xml::tokens(seg), 0) {
                        if matches!(n.as_str(), "p:sp" | "p:pic")
                            && let Some(mut sh) = self.shape(at, &n, &seg[r], &behind, part)
                        {
                            sh.at = usize::MAX;
                            out.push(sh);
                        }
                    }
                }
                _ => {}
            }
        }
        out
    }

    fn shape(
        &self,
        at: usize,
        name: &str,
        seg: &str,
        behind: &[String],
        part: &str,
    ) -> Option<Shape> {
        let ph = xml::find(seg, "p:ph").map(|r| {
            let a = &seg[r];
            (
                xml::attr(a, "type").unwrap_or_else(|| "body".into()),
                xml::attr(a, "idx"),
            )
        });
        // Dates, footers and slide numbers of the layout are not drawn (PowerPoint shows them
        // only when asked).
        if let Some((t, _)) = &ph
            && matches!(t.as_str(), "dt" | "ftr" | "sldNum")
        {
            return None;
        }
        let inherited: Vec<String> = match &ph {
            Some((t, idx)) => behind
                .iter()
                .filter_map(|p| self.ph_shape(p, t, idx.as_deref()))
                .collect(),
            None => vec![],
        };
        let geo = |s: &str| -> Option<[f32; 4]> {
            let r = xml::find(s, "a:xfrm").or_else(|| xml::find(s, "p:xfrm"))?;
            let x = &s[r];
            let off = xml::find(x, "a:off").map(|k| x[k].to_owned())?;
            let ext = xml::find(x, "a:ext").map(|k| x[k].to_owned())?;
            let v = |a: &str, n| {
                xml::attr(a, n)
                    .and_then(|v| v.parse::<i64>().ok())
                    .unwrap_or(0)
            };
            Some([
                emu_pt(v(&off, "x")),
                emu_pt(v(&off, "y")),
                emu_pt(v(&ext, "cx")),
                emu_pt(v(&ext, "cy")),
            ])
        };
        let sppr = |s: &str| xml::find(s, "p:spPr").map(|r| s[r].to_owned());
        let own = sppr(seg).and_then(|p| geo(&p)).or_else(|| {
            if name == "p:graphicFrame" {
                geo(seg)
            } else {
                None
            }
        });
        let [x, y, w, h] = own
            .or_else(|| inherited.iter().find_map(|s| sppr(s).and_then(|p| geo(&p))))
            .unwrap_or([0., 0., self.size.0, 60.]);
        let sp = sppr(seg).unwrap_or_default();
        let fill = if sp.contains("<a:noFill") {
            None
        } else {
            xml::find(&sp, "a:solidFill").and_then(|r| self.color_in(&sp[r]))
        };
        let line = xml::find(&sp, "a:ln")
            .map(|r| sp[r].to_owned())
            .filter(|l| !l.contains("<a:noFill"))
            .and_then(|l| xml::find(&l, "a:solidFill").and_then(|r| self.color_in(&l[r])));
        let geom = xml::find(&sp, "a:prstGeom").and_then(|r| xml::attr(&sp[r], "prst"));
        let kind = match name {
            "p:pic" => Kind::Picture,
            "p:graphicFrame" if seg.contains("<a:tbl") => Kind::Table,
            "p:sp" => Kind::Text,
            _ => Kind::Other,
        };
        let image = (kind == Kind::Picture)
            .then(|| xml::find(seg, "a:blip").and_then(|r| xml::attr(&seg[r], "r:embed")))
            .flatten();
        let ty = ph.as_ref().map(|(t, _)| t.clone());
        let mut shape = Shape {
            at,
            kind,
            ph: ty.clone(),
            x,
            y,
            w,
            h,
            fill,
            line,
            round: geom.as_deref() == Some("roundRect"),
            ellipse: geom.as_deref() == Some("ellipse"),
            paras: vec![],
            anchor: Anchor::Top,
            inset: [7.2, 3.6, 7.2, 3.6],
            image,
            table: vec![],
            cols: vec![],
        };
        // Its text: the paragraphs, sized and coloured by what they inherit.
        let styles = self.text_styles(ty.as_deref(), seg, &inherited, behind);
        if let Some(r) = xml::find(seg, "p:txBody") {
            let body = &seg[r];
            self.body_props(body, &inherited, &mut shape);
            shape.paras = self.paras(body, &styles, part);
        }
        if shape.kind == Kind::Table {
            let toks = xml::tokens(seg);
            shape.cols = toks
                .iter()
                .filter_map(|(t, _)| match t {
                    Tok::Open {
                        name: "a:gridCol",
                        attrs,
                        ..
                    } => xml::attr(attrs, "w")
                        .and_then(|v| v.parse::<i64>().ok())
                        .map(emu_pt),
                    _ => None,
                })
                .collect();
            for (k, (t, _)) in toks.iter().enumerate() {
                if let Tok::Open {
                    name: "a:tr",
                    empty: false,
                    ..
                } = t
                {
                    let tr = &seg[xml::element_at(&toks, k)];
                    let tt = xml::tokens(tr);
                    let cells = xml::children(&tt, 0)
                        .into_iter()
                        .filter(|(n, _)| n == "a:tc")
                        .map(|(_, r)| {
                            let tc = &tr[r];
                            let st = vec![TextStyle {
                                size: 18.,
                                color: self.theme.get("dk1").copied().unwrap_or(0),
                                ..Default::default()
                            }];
                            xml::find(tc, "a:txBody")
                                .map(|b| self.paras(&tc[b], &st, part))
                                .unwrap_or_default()
                        })
                        .collect();
                    shape.table.push(cells);
                }
            }
        }
        Some(shape)
    }

    fn body_props(&self, body: &str, inherited: &[String], s: &mut Shape) {
        let mut chain: Vec<String> = vec![];
        if let Some(r) = xml::find(body, "a:bodyPr") {
            chain.push(body[r].to_owned());
        }
        for i in inherited {
            if let Some(r) = xml::find(i, "a:bodyPr") {
                chain.push(i[r].to_owned());
            }
        }
        let tag = |b: &str| {
            let toks = xml::tokens(b);
            match toks.first() {
                Some((Tok::Open { attrs, .. }, _)) => (*attrs).to_owned(),
                _ => String::new(),
            }
        };
        for b in chain.iter().rev() {
            let a = tag(b);
            match xml::attr(&a, "anchor").as_deref() {
                Some("ctr") => s.anchor = Anchor::Middle,
                Some("b") => s.anchor = Anchor::Bottom,
                Some("t") => s.anchor = Anchor::Top,
                _ => {}
            }
            for (k, n) in [(0, "lIns"), (1, "tIns"), (2, "rIns"), (3, "bIns")] {
                if let Some(v) = xml::attr(&a, n).and_then(|v| v.parse::<i64>().ok()) {
                    s.inset[k] = emu_pt(v);
                }
            }
        }
    }

    /// The text styles of a shape's levels, from the master's text styles up to its own.
    fn text_styles(
        &self,
        ph: Option<&str>,
        seg: &str,
        inherited: &[String],
        behind: &[String],
    ) -> Vec<TextStyle> {
        let base = TextStyle {
            size: 18.,
            color: self.theme.get("dk1").copied().unwrap_or(0),
            ..Default::default()
        };
        let mut levels = vec![base; 9];
        let master = behind
            .last()
            .and_then(|m| self.parts.get(m))
            .cloned()
            .unwrap_or_default();
        let which = match ph {
            Some("title" | "ctrTitle") => "p:titleStyle",
            Some("body" | "subTitle" | "obj") => "p:bodyStyle",
            _ => "p:otherStyle",
        };
        let mut chain = vec![];
        if let Some(r) = xml::find(&master, "p:txStyles") {
            let ts = &master[r];
            if let Some(r) = xml::find(ts, which) {
                chain.push(ts[r].to_owned());
            }
        }
        for i in inherited.iter().rev() {
            if let Some(r) = xml::find(i, "a:lstStyle") {
                chain.push(i[r].to_owned());
            }
        }
        if let Some(r) = xml::find(seg, "a:lstStyle") {
            chain.push(seg[r].to_owned());
        }
        for st in &chain {
            for (l, lv) in levels.iter_mut().enumerate() {
                let Some(r) = xml::find(st, &format!("a:lvl{}pPr", l + 1)) else {
                    continue;
                };
                let p = &st[r];
                lv.read(self, p);
            }
        }
        if ph.is_some_and(|p| matches!(p, "title" | "ctrTitle" | "subTitle")) {
            for l in &mut levels {
                l.bullet = None;
            }
        }
        levels
    }

    fn paras(&self, body: &str, styles: &[TextStyle], _part: &str) -> Vec<Para> {
        let toks = xml::tokens(body);
        let mut out = vec![];
        let scale = xml::find(body, "a:normAutofit")
            .and_then(|r| xml::attr(&body[r], "fontScale"))
            .and_then(|v| v.parse::<f32>().ok())
            .map_or(1., |v| v / 100000.);
        for (k, (t, _)) in toks.iter().enumerate() {
            let Tok::Open {
                name: "a:p", empty, ..
            } = t
            else {
                continue;
            };
            let seg = if *empty {
                String::new()
            } else {
                body[xml::element_at(&toks, k)].to_owned()
            };
            let ppr = xml::find(&seg, "a:pPr")
                .map(|r| seg[r].to_owned())
                .unwrap_or_default();
            let ptag = first_attrs(&ppr);
            let level = xml::attr(&ptag, "lvl")
                .and_then(|v| v.parse::<u8>().ok())
                .unwrap_or(0)
                .min(8);
            let mut st = styles.get(level as usize).cloned().unwrap_or_default();
            st.read(self, &ppr);
            let mut p = Para {
                align: st.align,
                level,
                bullet: st.bullet.clone(),
                size: st.size * scale,
                color: st.color,
                runs: vec![],
            };
            let pt = xml::tokens(&seg);
            for (j, (t, _)) in pt.iter().enumerate() {
                match t {
                    Tok::Open {
                        name: "a:r",
                        empty: false,
                        ..
                    } => {
                        let r = &seg[xml::element_at(&pt, j)];
                        let rpr = xml::find(r, "a:rPr")
                            .map(|k| r[k].to_owned())
                            .unwrap_or_default();
                        let mut rs = st.clone();
                        rs.read_run(self, &rpr);
                        p.runs.push(Run {
                            text: xml::text_of(r, "a:t"),
                            bold: rs.bold,
                            italic: rs.italic,
                            underline: rs.underline,
                            strike: rs.strike,
                            size: rs.size * scale,
                            color: rs.color,
                            font: rs.font.clone(),
                        });
                    }
                    Tok::Open { name: "a:br", .. } => {
                        if let Some(last) = p.runs.last_mut() {
                            last.text.push('\n');
                        }
                    }
                    Tok::Open {
                        name: "a:fld",
                        empty: false,
                        ..
                    } => {
                        let r = &seg[xml::element_at(&pt, j)];
                        p.runs.push(Run {
                            text: xml::text_of(r, "a:t"),
                            size: st.size * scale,
                            color: st.color,
                            ..Default::default()
                        });
                    }
                    _ => {}
                }
            }
            out.push(p);
        }
        out
    }

    fn tree_child(&self, i: usize, at: usize) -> Option<Range<usize>> {
        let s = self.slides.get(i)?;
        let (_, kids) = Self::tree(&s.xml)?;
        kids.get(at).map(|(_, r)| r.clone())
    }

    /// A shape's text replaced (each paragraph keeping the properties of the one it replaces,
    /// or of the first).
    pub fn set_text(&mut self, i: usize, at: usize, paras: &[NewPara]) {
        let Some(r) = self.tree_child(i, at) else {
            return;
        };
        let xml = self.slides[i].xml.clone();
        let seg = &xml[r.clone()];
        let new = set_body(seg, "p:txBody", paras);
        self.slides[i].xml = format!("{}{new}{}", &xml[..r.start], &xml[r.end..]);
    }

    /// A shape moved or resized (points).
    pub fn set_place(&mut self, i: usize, at: usize, x: f32, y: f32, w: f32, h: f32) {
        let Some(r) = self.tree_child(i, at) else {
            return;
        };
        let xml = self.slides[i].xml.clone();
        let seg = &xml[r.clone()];
        let e = |v: f32| (v * 12700.).round() as i64;
        let xfrm = format!(
            "<a:off x=\"{}\" y=\"{}\"/><a:ext cx=\"{}\" cy=\"{}\"/>",
            e(x),
            e(y),
            e(w.max(1.)),
            e(h.max(1.))
        );
        let new = if seg.starts_with("<p:graphicFrame") {
            match xml::find(seg, "p:xfrm") {
                Some(k) => format!(
                    "{}<p:xfrm>{xfrm}</p:xfrm>{}",
                    &seg[..k.start],
                    &seg[k.end..]
                ),
                None => seg.to_owned(),
            }
        } else {
            let Some(k) = xml::find(seg, "p:spPr") else {
                return;
            };
            let sp = &seg[k.clone()];
            let new_sp = match xml::find(sp, "a:xfrm") {
                Some(x) => {
                    let old = &sp[x.clone()];
                    let tag_end = old.find('>').map_or(0, |t| t + 1);
                    let open = &old[..tag_end];
                    let open = open.trim_end_matches("/>").trim_end_matches('>');
                    format!("{}{open}>{xfrm}</a:xfrm>{}", &sp[..x.start], &sp[x.end..])
                }
                None if sp.ends_with("/>") => {
                    format!(
                        "{}><a:xfrm>{xfrm}</a:xfrm></p:spPr>",
                        sp.trim_end_matches("/>")
                    )
                }
                None => {
                    let open_end = sp.find('>').map_or(0, |t| t + 1);
                    format!(
                        "{}<a:xfrm>{xfrm}</a:xfrm>{}",
                        &sp[..open_end],
                        &sp[open_end..]
                    )
                }
            };
            format!("{}{new_sp}{}", &seg[..k.start], &seg[k.end..])
        };
        self.slides[i].xml = format!("{}{new}{}", &xml[..r.start], &xml[r.end..]);
    }

    pub fn remove_shape(&mut self, i: usize, at: usize) {
        let Some(r) = self.tree_child(i, at) else {
            return;
        };
        let xml = &self.slides[i].xml;
        self.slides[i].xml = format!("{}{}", &xml[..r.start], &xml[r.end..]);
    }

    fn next_shape_id(&self, i: usize) -> u32 {
        xml::tokens(&self.slides[i].xml)
            .iter()
            .filter_map(|(t, _)| match t {
                Tok::Open {
                    name: "p:cNvPr",
                    attrs,
                    ..
                } => xml::attr(attrs, "id").and_then(|v| v.parse::<u32>().ok()),
                _ => None,
            })
            .max()
            .unwrap_or(1)
            + 1
    }

    fn add_to_tree(&mut self, i: usize, el: &str) -> usize {
        let Some((r, kids)) = Self::tree(&self.slides[i].xml) else {
            return 0;
        };
        let xml = &self.slides[i].xml;
        let close = r.end - "</p:spTree>".len();
        self.slides[i].xml = format!("{}{el}{}", &xml[..close], &xml[close..]);
        kids.len()
    }

    /// A text box added (points); its place among the shapes.
    pub fn add_text_box(&mut self, i: usize, x: f32, y: f32, w: f32, h: f32, text: &str) -> usize {
        let id = self.next_shape_id(i);
        let e = |v: f32| (v * 12700.).round() as i64;
        let el = format!(
            "<p:sp><p:nvSpPr><p:cNvPr id=\"{id}\" name=\"TextBox {id}\"/><p:cNvSpPr txBox=\"1\"/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x=\"{}\" y=\"{}\"/><a:ext cx=\"{}\" cy=\"{}\"/></a:xfrm><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom><a:noFill/></p:spPr><p:txBody><a:bodyPr wrap=\"square\" rtlCol=\"0\"><a:spAutoFit/></a:bodyPr><a:lstStyle/><a:p><a:r><a:rPr lang=\"en-US\" sz=\"2000\" dirty=\"0\"/><a:t>{}</a:t></a:r></a:p></p:txBody></p:sp>",
            e(x),
            e(y),
            e(w),
            e(h),
            xml::escape(text)
        );
        self.add_to_tree(i, &el)
    }

    /// A picture added (its bytes, extension, place in points).
    #[allow(clippy::too_many_arguments)]
    pub fn add_picture(
        &mut self,
        i: usize,
        bytes: Vec<u8>,
        ext: &str,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
    ) -> usize {
        let ext = ext.to_ascii_lowercase();
        let name = self.pkg.free_name("ppt/media/cleis", &ext);
        self.pkg.content_type(&ext, package::image_type(&ext));
        self.pkg.put(&name, bytes);
        let part = self.slides[i].part.clone();
        let rid = self.pkg.add_rel(
            &part,
            REL_IMAGE,
            &format!("../media/{}", name.trim_start_matches("ppt/media/")),
            false,
        );
        let id = self.next_shape_id(i);
        let e = |v: f32| (v * 12700.).round() as i64;
        let el = format!(
            "<p:pic><p:nvPicPr><p:cNvPr id=\"{id}\" name=\"Picture {id}\"/><p:cNvPicPr><a:picLocks noChangeAspect=\"1\"/></p:cNvPicPr><p:nvPr/></p:nvPicPr><p:blipFill><a:blip r:embed=\"{rid}\"/><a:stretch><a:fillRect/></a:stretch></p:blipFill><p:spPr><a:xfrm><a:off x=\"{}\" y=\"{}\"/><a:ext cx=\"{}\" cy=\"{}\"/></a:xfrm><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></p:spPr></p:pic>",
            e(x),
            e(y),
            e(w),
            e(h)
        );
        self.add_to_tree(i, &el)
    }

    /// A table of `rows` × `cols` added (points).
    #[allow(clippy::too_many_arguments)]
    pub fn add_table(
        &mut self,
        i: usize,
        rows: usize,
        cols: usize,
        x: f32,
        y: f32,
        w: f32,
    ) -> usize {
        let id = self.next_shape_id(i);
        let e = |v: f32| (v * 12700.).round() as i64;
        let col = e(w / cols.max(1) as f32);
        let row_h = 370840;
        let mut grid = String::new();
        for _ in 0..cols {
            grid.push_str(&format!("<a:gridCol w=\"{col}\"/>"));
        }
        let cell = "<a:tc><a:txBody><a:bodyPr/><a:lstStyle/><a:p><a:endParaRPr lang=\"en-US\" dirty=\"0\"/></a:p></a:txBody><a:tcPr/></a:tc>";
        let mut trs = String::new();
        for _ in 0..rows {
            trs.push_str(&format!("<a:tr h=\"{row_h}\">{}</a:tr>", cell.repeat(cols)));
        }
        let el = format!(
            "<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id=\"{id}\" name=\"Table {id}\"/><p:cNvGraphicFramePr><a:graphicFrameLocks noGrp=\"1\"/></p:cNvGraphicFramePr><p:nvPr/></p:nvGraphicFramePr><p:xfrm><a:off x=\"{}\" y=\"{}\"/><a:ext cx=\"{}\" cy=\"{}\"/></p:xfrm><a:graphic><a:graphicData uri=\"http://schemas.openxmlformats.org/drawingml/2006/table\"><a:tbl><a:tblPr firstRow=\"1\" bandRow=\"1\"><a:tableStyleId>{{5C22544A-7EE6-4342-B048-85BDC9FD1C3A}}</a:tableStyleId></a:tblPr><a:tblGrid>{grid}</a:tblGrid>{trs}</a:tbl></a:graphicData></a:graphic></p:graphicFrame>",
            e(x),
            e(y),
            e(w),
            row_h * rows as i64
        );
        self.add_to_tree(i, &el)
    }

    /// A table cell's text replaced.
    pub fn set_cell(&mut self, i: usize, at: usize, row: usize, col: usize, paras: &[NewPara]) {
        let Some(r) = self.tree_child(i, at) else {
            return;
        };
        let xml = self.slides[i].xml.clone();
        let seg = &xml[r.clone()];
        let toks = xml::tokens(seg);
        let trs: Vec<Range<usize>> = toks
            .iter()
            .enumerate()
            .filter(|(_, (t, _))| {
                matches!(
                    t,
                    Tok::Open {
                        name: "a:tr",
                        empty: false,
                        ..
                    }
                )
            })
            .map(|(k, _)| xml::element_at(&toks, k))
            .collect();
        let Some(tr) = trs.get(row).cloned() else {
            return;
        };
        let trx = &seg[tr.clone()];
        let tt = xml::tokens(trx);
        let tcs: Vec<Range<usize>> = xml::children(&tt, 0)
            .into_iter()
            .filter(|(n, _)| n == "a:tc")
            .map(|(_, r)| r)
            .collect();
        let Some(tc) = tcs.get(col).cloned() else {
            return;
        };
        let new_tc = set_body(&trx[tc.clone()], "a:txBody", paras);
        let new_tr = format!("{}{new_tc}{}", &trx[..tc.start], &trx[tc.end..]);
        let new = format!("{}{new_tr}{}", &seg[..tr.start], &seg[tr.end..]);
        self.slides[i].xml = format!("{}{new}{}", &xml[..r.start], &xml[r.end..]);
    }

    /// A picture's bytes and extension: `rid` of slide `i`, or a part named whole.
    pub fn image(&self, i: usize, rid: &str) -> Option<(&[u8], String)> {
        let part = &self.slides.get(i)?.part;
        let r = self.pkg.rels(part).into_iter().find(|r| r.id == rid)?;
        self.image_part(&package::resolve(part, &r.target))
    }

    /// The part a picture of slide `i` points to.
    pub fn image_name(&self, i: usize, rid: &str) -> Option<String> {
        let part = &self.slides.get(i)?.part;
        let r = self.pkg.rels(part).into_iter().find(|r| r.id == rid)?;
        Some(package::resolve(part, &r.target))
    }

    pub fn image_part(&self, name: &str) -> Option<(&[u8], String)> {
        let ext = name.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
        Some((self.pkg.get(name)?, ext))
    }

    pub fn hidden(&self, i: usize) -> bool {
        self.slides.get(i).is_some_and(|s| {
            let toks = xml::tokens(&s.xml);
            toks.iter().any(|(t, _)| {
                matches!(t, Tok::Open { name: "p:sld", attrs, .. } if xml::attr(attrs, "show").as_deref() == Some("0"))
            })
        })
    }

    pub fn set_hidden(&mut self, i: usize, hide: bool) {
        let Some(s) = self.slides.get_mut(i) else {
            return;
        };
        let Some(k) = s.xml.find("<p:sld") else {
            return;
        };
        let end = k + s.xml[k..].find('>').unwrap_or(0);
        let tag = &s.xml[k..end];
        let mut tag = tag.replace(" show=\"0\"", "").replace(" show=\"1\"", "");
        if hide {
            tag.push_str(" show=\"0\"");
        }
        s.xml = format!("{}{tag}{}", &s.xml[..k], &s.xml[end..]);
    }

    pub fn move_slide(&mut self, from: usize, to: usize) {
        if from < self.slides.len() && to < self.slides.len() {
            let s = self.slides.remove(from);
            self.slides.insert(to, s);
        }
    }

    fn add_slide_part(&mut self, xml: String, rels: Option<String>, after: usize) -> usize {
        let name = self.pkg.free_name("ppt/slides/slide", "xml");
        self.pkg.put(&name, xml.clone().into_bytes());
        if let Some(r) = rels {
            self.pkg.put(&package::rels_name(&name), r.into_bytes());
        }
        self.pkg.content_type(&format!("/{name}"), SLIDE_TYPE);
        let rid = self
            .pkg
            .add_rel(PRES, REL_SLIDE, name.trim_start_matches("ppt/"), false);
        let id = self.slides.iter().map(|s| s.id).max().unwrap_or(255) + 1;
        let at = (after + 1).min(self.slides.len());
        self.slides.insert(
            at,
            Slide {
                part: name,
                rid,
                id,
                xml,
            },
        );
        at
    }

    /// A copy of slide `i` after it (its notes not copied).
    pub fn duplicate(&mut self, i: usize) -> usize {
        let Some(s) = self.slides.get(i).cloned() else {
            return i;
        };
        let rels = self.pkg.text(&package::rels_name(&s.part)).map(|r| {
            let toks = xml::tokens(&r);
            let mut out = r.clone();
            for (t, range) in toks.iter().rev() {
                if let Tok::Open {
                    name: "Relationship",
                    attrs,
                    ..
                } = t
                    && xml::attr(attrs, "Type").as_deref() == Some(REL_NOTES)
                {
                    out.replace_range(range.clone(), "");
                }
            }
            out
        });
        self.add_slide_part(s.xml, rels, i)
    }

    /// The deck's layouts: part and name.
    pub fn layouts(&self) -> Vec<(String, String)> {
        let mut out: Vec<(String, String)> = self
            .parts
            .iter()
            .filter(|(n, _)| n.starts_with("ppt/slideLayouts/"))
            .map(|(n, x)| {
                let name = xml::find(x, "p:cSld")
                    .and_then(|r| {
                        let t = &x[r];
                        let tag = &t[..t.find('>').unwrap_or(0)];
                        xml::attr(tag, "name")
                    })
                    .unwrap_or_else(|| "Layout".into());
                (n.clone(), name)
            })
            .collect();
        out.sort_by_key(|(n, _)| {
            n.trim_start_matches("ppt/slideLayouts/slideLayout")
                .trim_end_matches(".xml")
                .parse::<u32>()
                .unwrap_or(0)
        });
        out
    }

    /// The layout slide `i` uses.
    pub fn layout_of(&self, i: usize) -> Option<String> {
        self.behind(&self.slides.get(i)?.part).into_iter().next()
    }

    /// A new slide after `after`, from layout `layout` (its title and text placeholders,
    /// empty).
    pub fn new_slide(&mut self, layout: &str, after: usize) -> usize {
        let lx = self.parts.get(layout).cloned().unwrap_or_default();
        let mut shapes = String::new();
        if let Some((_, kids)) = Self::tree(&lx) {
            for (n, r) in kids {
                if n != "p:sp" {
                    continue;
                }
                let seg = &lx[r];
                let Some(k) = xml::find(seg, "p:ph") else {
                    continue;
                };
                let ty = xml::attr(&seg[k.clone()], "type").unwrap_or_else(|| "body".into());
                if matches!(ty.as_str(), "dt" | "ftr" | "sldNum") {
                    continue;
                }
                let nv = xml::find(seg, "p:nvSpPr")
                    .map(|r| seg[r].to_owned())
                    .unwrap_or_default();
                shapes.push_str(&format!(
                    "<p:sp>{nv}<p:spPr/><p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:endParaRPr lang=\"en-US\" dirty=\"0\"/></a:p></p:txBody></p:sp>"
                ));
            }
        }
        let xml = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<p:sld xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" xmlns:p=\"http://schemas.openxmlformats.org/presentationml/2006/main\"><p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id=\"1\" name=\"\"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr><a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"0\" cy=\"0\"/><a:chOff x=\"0\" y=\"0\"/><a:chExt cx=\"0\" cy=\"0\"/></a:xfrm></p:grpSpPr>{shapes}</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sld>"
        );
        let rels = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"{REL_LAYOUT}\" Target=\"../slideLayouts/{}\"/></Relationships>",
            layout.trim_start_matches("ppt/slideLayouts/")
        );
        self.add_slide_part(xml, Some(rels), after)
    }

    /// Slide `i` removed (with its notes).
    pub fn remove_slide(&mut self, i: usize) {
        if self.slides.len() <= 1 || i >= self.slides.len() {
            return;
        }
        let s = self.slides.remove(i);
        self.pkg.remove_rel(PRES, &s.rid);
        if let Some(n) = self.notes_part(&s.part) {
            self.pkg.remove(&package::rels_name(&n));
            self.pkg.remove(&n);
            self.parts.remove(&n);
        }
        self.pkg.remove(&package::rels_name(&s.part));
        self.pkg.remove(&s.part);
        if let Some(ct) = self.pkg.text("[Content_Types].xml") {
            let gone = format!(
                "<Override PartName=\"/{}\" ContentType=\"{SLIDE_TYPE}\"/>",
                s.part
            );
            self.pkg
                .put("[Content_Types].xml", ct.replace(&gone, "").into_bytes());
        }
    }

    fn notes_part(&self, slide: &str) -> Option<String> {
        self.pkg
            .rels(slide)
            .into_iter()
            .find(|r| r.kind == REL_NOTES)
            .map(|r| package::resolve(slide, &r.target))
    }

    /// The speaker notes of slide `i` (None: the slide has no notes page).
    pub fn notes(&self, i: usize) -> Option<String> {
        let n = self.notes_part(&self.slides.get(i)?.part)?;
        let x = self.parts.get(&n)?;
        let (_, kids) = Self::tree(x)?;
        for (_, r) in kids {
            let seg = &x[r];
            if xml::find(seg, "p:ph")
                .is_some_and(|k| xml::attr(&seg[k], "type").as_deref() == Some("body"))
            {
                let body = xml::find(seg, "p:txBody")
                    .map(|b| seg[b].to_owned())
                    .unwrap_or_default();
                let toks = xml::tokens(&body);
                let paras: Vec<String> = toks
                    .iter()
                    .enumerate()
                    .filter(|(_, (t, _))| matches!(t, Tok::Open { name: "a:p", .. }))
                    .map(|(k, _)| xml::text_of(&body[xml::element_at(&toks, k)], "a:t"))
                    .collect();
                return Some(paras.join("\n"));
            }
        }
        Some(String::new())
    }

    pub fn set_notes(&mut self, i: usize, text: &str) {
        let Some(n) = self.slides.get(i).and_then(|s| self.notes_part(&s.part)) else {
            return;
        };
        let Some(x) = self.parts.get(&n).cloned() else {
            return;
        };
        let Some((_, kids)) = Self::tree(&x) else {
            return;
        };
        for (_, r) in kids {
            let seg = &x[r.clone()];
            if xml::find(seg, "p:ph")
                .is_some_and(|k| xml::attr(&seg[k], "type").as_deref() == Some("body"))
            {
                let paras: Vec<NewPara> = text
                    .split('\n')
                    .map(|l| NewPara {
                        runs: vec![NewRun {
                            text: l.to_owned(),
                            ..Default::default()
                        }],
                        align: None,
                    })
                    .collect();
                let new = set_body(seg, "p:txBody", &paras);
                self.parts
                    .insert(n.clone(), format!("{}{new}{}", &x[..r.start], &x[r.end..]));
                return;
            }
        }
    }
}

#[derive(Clone, Debug, Default)]
struct TextStyle {
    size: f32,
    color: u32,
    bold: bool,
    italic: bool,
    underline: bool,
    strike: bool,
    align: Align,
    bullet: Option<String>,
    font: Option<String>,
}

impl TextStyle {
    /// A level's paragraph properties (`a:lvl1pPr`, `a:pPr`) on top of this style.
    fn read(&mut self, deck: &Deck, p: &str) {
        if p.is_empty() {
            return;
        }
        let tag = first_attrs(p);
        match xml::attr(&tag, "algn").as_deref() {
            Some("ctr") => self.align = Align::Center,
            Some("r") => self.align = Align::Right,
            Some("just") => self.align = Align::Justify,
            Some("l") => self.align = Align::Left,
            _ => {}
        }
        if p.contains("<a:buNone") {
            self.bullet = None;
        } else if let Some(r) = xml::find(p, "a:buChar") {
            self.bullet = xml::attr(&p[r], "char");
        } else if p.contains("<a:buAutoNum") {
            self.bullet = Some("1.".into());
        }
        if let Some(r) = xml::find(p, "a:defRPr") {
            self.read_run(deck, &p[r]);
        }
    }

    fn read_run(&mut self, deck: &Deck, r: &str) {
        if r.is_empty() {
            return;
        }
        let tag = first_attrs(r);
        if let Some(v) = xml::attr(&tag, "sz").and_then(|v| v.parse::<f32>().ok()) {
            self.size = v / 100.;
        }
        let flag = |n: &str| xml::attr(&tag, n).map(|v| v == "1" || v == "true");
        if let Some(b) = flag("b") {
            self.bold = b;
        }
        if let Some(b) = flag("i") {
            self.italic = b;
        }
        if let Some(u) = xml::attr(&tag, "u") {
            self.underline = u != "none";
        }
        if let Some(s) = xml::attr(&tag, "strike") {
            self.strike = s != "noStrike";
        }
        if let Some(k) = xml::find(r, "a:solidFill")
            && let Some(c) = deck.color_in(&r[k])
        {
            self.color = c;
        }
        if let Some(k) = xml::find(r, "a:latin")
            && let Some(f) = xml::attr(&r[k], "typeface")
            && !f.starts_with('+')
        {
            self.font = Some(f);
        }
    }
}

/// The attributes of the first tag of `x`.
fn first_attrs(x: &str) -> String {
    match xml::tokens(x).into_iter().next() {
        Some((Tok::Open { attrs, .. }, _)) => attrs.to_owned(),
        _ => String::new(),
    }
}

/// `seg` with the paragraphs of its text body `body` (`p:txBody`, `a:txBody`) replaced.
fn set_body(seg: &str, body: &str, paras: &[NewPara]) -> String {
    let Some(b) = xml::find(seg, body) else {
        return seg.to_owned();
    };
    let bx = &seg[b.clone()];
    let toks = xml::tokens(bx);
    let kids = xml::children(&toks, 0);
    let mut head = String::new();
    let mut old: Vec<String> = vec![];
    for (n, r) in &kids {
        if n == "a:p" {
            old.push(bx[r.clone()].to_owned());
        } else {
            head.push_str(&bx[r.clone()]);
        }
    }
    if head.is_empty() {
        head = "<a:bodyPr/><a:lstStyle/>".into();
    }
    let open = &bx[..toks[0].1.end];
    let mut out = format!("{open}{head}");
    for (k, p) in paras.iter().enumerate() {
        let base = old.get(k).or(old.first()).cloned().unwrap_or_default();
        let ppr = xml::find(&base, "a:pPr").map(|r| base[r].to_owned());
        let rpr = xml::find(&base, "a:rPr")
            .map(|r| base[r].to_owned())
            .or_else(|| {
                xml::find(&base, "a:endParaRPr").map(|r| base[r].replace("a:endParaRPr", "a:rPr"))
            });
        let mut ppr = ppr.unwrap_or_default();
        if let Some(a) = p.align {
            let v = match a {
                Align::Left => "l",
                Align::Center => "ctr",
                Align::Right => "r",
                Align::Justify => "just",
            };
            ppr = if ppr.is_empty() {
                format!("<a:pPr algn=\"{v}\"/>")
            } else {
                with_attr(&ppr, "algn", Some(v))
            };
        }
        out.push_str("<a:p>");
        out.push_str(&ppr);
        let mut wrote = false;
        for r in &p.runs {
            for (n, line) in r.text.split('\n').enumerate() {
                if n > 0 {
                    out.push_str("<a:br/>");
                }
                if line.is_empty() {
                    continue;
                }
                let mut rp = rpr
                    .clone()
                    .unwrap_or_else(|| "<a:rPr lang=\"en-US\" dirty=\"0\"/>".into());
                rp = with_attr(&rp, "b", r.bold.then_some("1"));
                rp = with_attr(&rp, "i", r.italic.then_some("1"));
                rp = with_attr(&rp, "u", r.underline.then_some("sng"));
                rp = with_attr(&rp, "strike", r.strike.then_some("sngStrike"));
                if let Some(c) = r.color {
                    rp = with_fill(&rp, c);
                }
                out.push_str(&format!("<a:r>{rp}<a:t>{}</a:t></a:r>", xml::escape(line)));
                wrote = true;
            }
        }
        let end = rpr
            .clone()
            .map(|r| {
                r.replacen("<a:rPr", "<a:endParaRPr", 1)
                    .replace("</a:rPr>", "</a:endParaRPr>")
            })
            .unwrap_or_else(|| "<a:endParaRPr lang=\"en-US\" dirty=\"0\"/>".into());
        let _ = wrote;
        out.push_str(&end);
        out.push_str("</a:p>");
    }
    let close = format!("</{}>", body);
    out.push_str(&close);
    format!("{}{out}{}", &seg[..b.start], &seg[b.end..])
}

/// A tag with attribute `name` set (or removed).
fn with_attr(el: &str, name: &str, value: Option<&str>) -> String {
    let end = el.find('>').unwrap_or(el.len());
    let (tag, rest) = el.split_at(end);
    let empty = tag.ends_with('/');
    let tag = tag.trim_end_matches('/');
    let mut tag = tag.to_owned();
    if let Some(k) = tag.find(&format!(" {name}=\"")) {
        let s = k + name.len() + 3;
        if let Some(e) = tag[s..].find('"') {
            tag.replace_range(k..s + e + 1, "");
        }
    }
    if let Some(v) = value {
        tag.push_str(&format!(" {name}=\"{v}\""));
    }
    format!("{tag}{}{rest}", if empty { "/" } else { "" })
}

/// A run's properties with its colour set.
fn with_fill(rpr: &str, c: u32) -> String {
    let fill = format!("<a:solidFill><a:srgbClr val=\"{c:06X}\"/></a:solidFill>");
    if let Some(r) = xml::find(rpr, "a:solidFill") {
        return format!("{}{fill}{}", &rpr[..r.start], &rpr[r.end..]);
    }
    if rpr.ends_with("/>") {
        return format!("{}>{fill}</a:rPr>", rpr.trim_end_matches("/>"));
    }
    // The fill goes first among the children (before fonts).
    let open = rpr.find('>').map_or(0, |k| k + 1);
    format!("{}{fill}{}", &rpr[..open], &rpr[open..])
}

fn hsl(c: u32) -> (f32, f32, f32) {
    let r = ((c >> 16) & 255) as f32 / 255.;
    let g = ((c >> 8) & 255) as f32 / 255.;
    let b = (c & 255) as f32 / 255.;
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) / 2.;
    if max == min {
        return (0., 0., l);
    }
    let d = max - min;
    let s = if l > 0.5 {
        d / (2. - max - min)
    } else {
        d / (max + min)
    };
    let h = if max == r {
        (g - b) / d + if g < b { 6. } else { 0. }
    } else if max == g {
        (b - r) / d + 2.
    } else {
        (r - g) / d + 4.
    };
    (h / 6., s, l)
}

fn rgb(h: f32, s: f32, l: f32) -> u32 {
    let f = |p: f32, q: f32, mut t: f32| {
        if t < 0. {
            t += 1.;
        }
        if t > 1. {
            t -= 1.;
        }
        if t < 1. / 6. {
            p + (q - p) * 6. * t
        } else if t < 0.5 {
            q
        } else if t < 2. / 3. {
            p + (q - p) * (2. / 3. - t) * 6.
        } else {
            p
        }
    };
    let (r, g, b) = if s == 0. {
        (l, l, l)
    } else {
        let q = if l < 0.5 { l * (1. + s) } else { l + s - l * s };
        let p = 2. * l - q;
        (f(p, q, h + 1. / 3.), f(p, q, h), f(p, q, h - 1. / 3.))
    };
    let c = |v: f32| (v * 255.).round().clamp(0., 255.) as u32;
    (c(r) << 16) | (c(g) << 8) | c(b)
}

/// A small deck made from nothing (tests, the demo): a title slide and a content slide on a
/// master with a title and body placeholder.
pub fn sample(slides: &[(&str, &[&str])]) -> Vec<u8> {
    let ns = "xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" xmlns:p=\"http://schemas.openxmlformats.org/presentationml/2006/main\"";
    let tree = |shapes: &str| {
        format!(
            "<p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id=\"1\" name=\"\"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>{shapes}</p:spTree></p:cSld>"
        )
    };
    let ph = |id: u32, ty: &str, x: i64, y: i64, w: i64, h: i64| {
        format!(
            "<p:sp><p:nvSpPr><p:cNvPr id=\"{id}\" name=\"{ty} {id}\"/><p:cNvSpPr/><p:nvPr><p:ph type=\"{ty}\"/></p:nvPr></p:nvSpPr><p:spPr><a:xfrm><a:off x=\"{x}\" y=\"{y}\"/><a:ext cx=\"{w}\" cy=\"{h}\"/></a:xfrm></p:spPr><p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:endParaRPr lang=\"en-US\"/></a:p></p:txBody></p:sp>"
        )
    };
    let master = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><p:sldMaster {ns}>{}<p:txStyles><p:titleStyle><a:lvl1pPr><a:defRPr sz=\"4000\" b=\"1\"><a:solidFill><a:schemeClr val=\"accent1\"/></a:solidFill></a:defRPr></a:lvl1pPr></p:titleStyle><p:bodyStyle><a:lvl1pPr><a:buChar char=\"•\"/><a:defRPr sz=\"2400\"><a:solidFill><a:schemeClr val=\"tx1\"/></a:solidFill></a:defRPr></a:lvl1pPr></p:bodyStyle><p:otherStyle><a:lvl1pPr><a:defRPr sz=\"1800\"/></a:lvl1pPr></p:otherStyle></p:txStyles></p:sldMaster>",
        tree(&format!(
            "{}{}",
            ph(2, "title", 457200, 274638, 8229600, 1143000),
            ph(3, "body", 457200, 1371600, 8229600, 3200400)
        ))
    );
    let layout = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><p:sldLayout {ns}><p:cSld name=\"Title and Content\"><p:spTree><p:nvGrpSpPr><p:cNvPr id=\"1\" name=\"\"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>{}{}</p:spTree></p:cSld></p:sldLayout>",
        ph(2, "title", 457200, 274638, 8229600, 1143000),
        ph(3, "body", 457200, 1371600, 8229600, 3200400)
    );
    let theme = "<?xml version=\"1.0\" encoding=\"UTF-8\"?><a:theme xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" name=\"Cleis\"><a:themeElements><a:clrScheme name=\"Cleis\"><a:dk1><a:srgbClr val=\"1F2430\"/></a:dk1><a:lt1><a:srgbClr val=\"FFFFFF\"/></a:lt1><a:dk2><a:srgbClr val=\"1F3864\"/></a:dk2><a:lt2><a:srgbClr val=\"E7E6E6\"/></a:lt2><a:accent1><a:srgbClr val=\"2E3F8F\"/></a:accent1><a:accent2><a:srgbClr val=\"C8A165\"/></a:accent2></a:clrScheme></a:themeElements></a:theme>";
    let mut pkg = Package::default();
    let mut ct = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"xml\" ContentType=\"application/xml\"/><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Override PartName=\"/ppt/presentation.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.presentationml.presentation.main+xml\"/><Override PartName=\"/ppt/slideMasters/slideMaster1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.presentationml.slideMaster+xml\"/><Override PartName=\"/ppt/slideLayouts/slideLayout1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.presentationml.slideLayout+xml\"/><Override PartName=\"/ppt/theme/theme1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.theme+xml\"/>",
    );
    let mut ids = String::new();
    let mut prels = String::from(
        "<Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideMaster\" Target=\"slideMasters/slideMaster1.xml\"/>",
    );
    let mut slide_parts = vec![];
    for (n, (title, lines)) in slides.iter().enumerate() {
        let k = n + 1;
        let body: String = lines
            .iter()
            .map(|l| {
                format!(
                    "<a:p><a:r><a:rPr lang=\"en-US\" dirty=\"0\"/><a:t>{}</a:t></a:r></a:p>",
                    xml::escape(l)
                )
            })
            .collect();
        let shapes = format!(
            "<p:sp><p:nvSpPr><p:cNvPr id=\"2\" name=\"Title\"/><p:cNvSpPr/><p:nvPr><p:ph type=\"title\"/></p:nvPr></p:nvSpPr><p:spPr/><p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r>{}<a:t>{}</a:t></a:r></a:p></p:txBody></p:sp>{}",
            if n == 0 {
                "<a:rPr lang=\"en-US\" dirty=\"0\"><a:solidFill><a:srgbClr val=\"FFFFFF\"/></a:solidFill></a:rPr>"
            } else {
                "<a:rPr lang=\"en-US\" dirty=\"0\"/>"
            },
            xml::escape(title),
            if lines.is_empty() {
                String::new()
            } else {
                format!(
                    "<p:sp><p:nvSpPr><p:cNvPr id=\"3\" name=\"Content\"/><p:cNvSpPr/><p:nvPr><p:ph idx=\"1\"/></p:nvPr></p:nvSpPr><p:spPr/><p:txBody><a:bodyPr/><a:lstStyle/>{body}</p:txBody></p:sp>"
                )
            }
        );
        let back = if n == 0 {
            "<p:bg><p:bgPr><a:gradFill><a:gsLst><a:gs pos=\"0\"><a:srgbClr val=\"2E3F8F\"/></a:gs><a:gs pos=\"100000\"><a:srgbClr val=\"1B2456\"/></a:gs></a:gsLst></a:gradFill></p:bgPr></p:bg>"
        } else {
            ""
        };
        let xml = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?><p:sld {ns}><p:cSld>{back}<p:spTree><p:nvGrpSpPr><p:cNvPr id=\"1\" name=\"\"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>{shapes}</p:spTree></p:cSld></p:sld>"
        );
        let name = format!("ppt/slides/slide{k}.xml");
        ct.push_str(&format!(
            "<Override PartName=\"/{name}\" ContentType=\"{SLIDE_TYPE}\"/>"
        ));
        ids.push_str(&format!(
            "<p:sldId id=\"{}\" r:id=\"rId{}\"/>",
            255 + k,
            k + 1
        ));
        prels.push_str(&format!(
            "<Relationship Id=\"rId{}\" Type=\"{REL_SLIDE}\" Target=\"slides/slide{k}.xml\"/>",
            k + 1
        ));
        slide_parts.push((name, xml));
    }
    ct.push_str("</Types>");
    pkg.put("[Content_Types].xml", ct.into_bytes());
    pkg.put(
        PRES,
        format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?><p:presentation {ns}><p:sldMasterIdLst><p:sldMasterId id=\"2147483648\" r:id=\"rId1\"/></p:sldMasterIdLst><p:sldIdLst>{ids}</p:sldIdLst><p:sldSz cx=\"9144000\" cy=\"5143500\"/><p:notesSz cx=\"6858000\" cy=\"9144000\"/></p:presentation>").into_bytes(),
    );
    pkg.put(
        "ppt/_rels/presentation.xml.rels",
        format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?><Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">{prels}</Relationships>").into_bytes(),
    );
    pkg.put("ppt/slideMasters/slideMaster1.xml", master.into_bytes());
    pkg.put(
        "ppt/slideMasters/_rels/slideMaster1.xml.rels",
        b"<?xml version=\"1.0\" encoding=\"UTF-8\"?><Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideLayout\" Target=\"../slideLayouts/slideLayout1.xml\"/><Relationship Id=\"rId2\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/theme\" Target=\"../theme/theme1.xml\"/></Relationships>".to_vec(),
    );
    pkg.put("ppt/slideLayouts/slideLayout1.xml", layout.into_bytes());
    pkg.put(
        "ppt/slideLayouts/_rels/slideLayout1.xml.rels",
        b"<?xml version=\"1.0\" encoding=\"UTF-8\"?><Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideMaster\" Target=\"../slideMasters/slideMaster1.xml\"/></Relationships>".to_vec(),
    );
    pkg.put("ppt/theme/theme1.xml", theme.as_bytes().to_vec());
    for (name, xml) in slide_parts {
        pkg.put(&package::rels_name(&name), format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?><Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"{REL_LAYOUT}\" Target=\"../slideLayouts/slideLayout1.xml\"/></Relationships>").into_bytes());
        pkg.put(&name, xml.into_bytes());
    }
    pkg.write().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn deck() -> Deck {
        Deck::read(&sample(&[
            ("Shoot plan", &[]),
            ("Day one", &["07:30 gear check", "08:00 rooftop"]),
        ]))
        .unwrap()
    }

    #[test]
    fn slides_shapes_and_looks() {
        let d = deck();
        assert_eq!(d.slides.len(), 2);
        assert_eq!(d.size, (720., 405.));
        assert!(matches!(d.back(0), Back::Gradient(0x2E3F8F, 0x1B2456)));
        assert_eq!(d.back(1), Back::Solid(0xFFFFFF));
        let s = d.shapes(1);
        assert_eq!(s.len(), 2);
        // The title: placed and styled by the layout and master.
        assert_eq!(s[0].ph.as_deref(), Some("title"));
        assert_eq!(s[0].x, 36.);
        let t = &s[0].paras[0];
        assert_eq!(
            (t.runs[0].size, t.runs[0].bold, t.runs[0].color),
            (40., true, 0x2E3F8F)
        );
        // The body: bulleted lines.
        assert_eq!(s[1].text(), "07:30 gear check\n08:00 rooftop");
        assert_eq!(s[1].paras[0].bullet.as_deref(), Some("•"));
        assert_eq!(s[1].paras[0].runs[0].size, 24.);
        assert_eq!(s[1].paras[0].runs[0].color, 0x1F2430);
    }

    #[test]
    fn edited_and_written_back() {
        let mut d = deck();
        d.set_text(
            1,
            s_at(&d, 1, 1),
            &[
                NewPara {
                    runs: vec![NewRun {
                        text: "07:30 gear check".into(),
                        bold: true,
                        ..Default::default()
                    }],
                    align: Some(Align::Center),
                },
                NewPara {
                    runs: vec![NewRun {
                        text: "13:00 lobby & interviews".into(),
                        color: Some(0xD44C47),
                        ..Default::default()
                    }],
                    align: None,
                },
            ],
        );
        d.set_place(1, s_at(&d, 1, 0), 10., 20., 300., 50.);
        let tb = d.add_text_box(1, 100., 300., 200., 40., "Note");
        d.set_hidden(0, true);
        let n = d.duplicate(1);
        assert_eq!(n, 2);
        let new = d.new_slide(&d.layouts()[0].0.clone(), 2);
        d.move_slide(new, 0);
        let back = Deck::read(&d.write().unwrap()).unwrap();
        assert_eq!(back.slides.len(), 4);
        assert!(back.hidden(1));
        assert!(back.shapes(0).iter().all(|s| s.text().is_empty()));
        let s = back.shapes(2);
        assert_eq!(s[0].x, 10.);
        assert_eq!(s[0].w, 300.);
        let body = &s[1];
        assert_eq!(body.text(), "07:30 gear check\n13:00 lobby & interviews");
        assert!(body.paras[0].runs[0].bold);
        assert_eq!(body.paras[0].align, Align::Center);
        assert_eq!(body.paras[1].runs[0].color, 0xD44C47);
        assert_eq!(s[2].at, tb);
        assert_eq!(s[2].text(), "Note");
        assert_eq!(back.shapes(3)[1].text(), body.text());
        let mut back = back;
        back.remove_shape(2, tb);
        back.remove_slide(0);
        let again = Deck::read(&back.write().unwrap()).unwrap();
        assert_eq!(again.slides.len(), 3);
        assert_eq!(again.shapes(1).len(), 2);
    }

    #[test]
    fn tables_added_and_filled() {
        let mut d = deck();
        let at = d.add_table(1, 2, 3, 36., 200., 600.);
        d.set_cell(
            1,
            at,
            1,
            2,
            &[NewPara {
                runs: vec![NewRun {
                    text: "Lobby".into(),
                    ..Default::default()
                }],
                align: None,
            }],
        );
        let back = Deck::read(&d.write().unwrap()).unwrap();
        let t = back
            .shapes(1)
            .into_iter()
            .find(|s| s.kind == Kind::Table)
            .unwrap();
        assert_eq!(t.table.len(), 2);
        assert_eq!(t.table[1][2][0].text(), "Lobby");
        assert_eq!(t.cols.len(), 3);
    }

    fn s_at(d: &Deck, i: usize, n: usize) -> usize {
        d.shapes(i)[n].at
    }
}
