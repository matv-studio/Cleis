//! The zip parts of an Office file, their relationships and content types (OPC).

use std::io::{Read, Write};
use std::sync::Arc;

use super::xml::{self, Tok};

#[derive(Clone, Default)]
pub struct Package {
    /// Every part, in the order of the file.
    pub parts: Vec<(String, Arc<Vec<u8>>)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rel {
    pub id: String,
    pub kind: String,
    pub target: String,
    pub external: bool,
}

pub const REL_HYPERLINK: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink";
pub const REL_IMAGE: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/image";

impl Package {
    pub fn read(bytes: &[u8]) -> Result<Self, String> {
        let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|e| e.to_string())?;
        let mut parts = vec![];
        for i in 0..z.len() {
            let mut f = z.by_index(i).map_err(|e| e.to_string())?;
            if f.is_dir() {
                continue;
            }
            let name = f.name().map_err(|e| e.to_string())?.into_owned();
            let mut b = Vec::with_capacity(f.size() as usize);
            f.read_to_end(&mut b).map_err(|e| e.to_string())?;
            parts.push((name, Arc::new(b)));
        }
        Ok(Self { parts })
    }

    pub fn write(&self) -> Result<Vec<u8>, String> {
        let mut out = vec![];
        {
            let mut z = zip::ZipWriter::new(std::io::Cursor::new(&mut out));
            for (name, b) in &self.parts {
                let packed = [".png", ".jpg", ".jpeg", ".gif", ".mp4", ".m4a", ".mp3"]
                    .iter()
                    .any(|e| name.to_ascii_lowercase().ends_with(e));
                let o = zip::write::SimpleFileOptions::default().compression_method(if packed {
                    zip::CompressionMethod::Stored
                } else {
                    zip::CompressionMethod::Deflated
                });
                z.start_file(name, o).map_err(|e| e.to_string())?;
                z.write_all(b).map_err(|e| e.to_string())?;
            }
            z.finish().map_err(|e| e.to_string())?;
        }
        Ok(out)
    }

    pub fn get(&self, name: &str) -> Option<&[u8]> {
        self.parts
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, b)| b.as_slice())
    }

    pub fn text(&self, name: &str) -> Option<String> {
        self.get(name)
            .map(|b| String::from_utf8_lossy(b).into_owned())
    }

    pub fn has(&self, name: &str) -> bool {
        self.parts.iter().any(|(n, _)| n == name)
    }

    /// Writes a part (a new one goes last).
    pub fn put(&mut self, name: &str, bytes: Vec<u8>) {
        match self.parts.iter_mut().find(|(n, _)| n == name) {
            Some(p) => p.1 = Arc::new(bytes),
            None => self.parts.push((name.to_owned(), Arc::new(bytes))),
        }
    }

    pub fn remove(&mut self, name: &str) {
        self.parts.retain(|(n, _)| n != name);
    }

    /// The relationships of part `of` (`word/document.xml` → `word/_rels/document.xml.rels`).
    pub fn rels(&self, of: &str) -> Vec<Rel> {
        let Some(x) = self.text(&rels_name(of)) else {
            return vec![];
        };
        xml::tokens(&x)
            .into_iter()
            .filter_map(|(t, _)| match t {
                Tok::Open {
                    name: "Relationship",
                    attrs,
                    ..
                } => Some(Rel {
                    id: xml::attr(attrs, "Id")?,
                    kind: xml::attr(attrs, "Type").unwrap_or_default(),
                    target: xml::attr(attrs, "Target").unwrap_or_default(),
                    external: xml::attr(attrs, "TargetMode").as_deref() == Some("External"),
                }),
                _ => None,
            })
            .collect()
    }

    /// Adds a relationship to part `of` (or finds the same one): its id.
    pub fn add_rel(&mut self, of: &str, kind: &str, target: &str, external: bool) -> String {
        let rels = self.rels(of);
        if let Some(r) = rels
            .iter()
            .find(|r| r.kind == kind && r.target == target && r.external == external)
        {
            return r.id.clone();
        }
        let mut n = rels.len() + 1;
        while rels.iter().any(|r| r.id == format!("rId{n}")) {
            n += 1;
        }
        let id = format!("rId{n}");
        let name = rels_name(of);
        let x = self.text(&name).unwrap_or_else(|| {
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"></Relationships>".into()
        });
        let line = format!(
            "<Relationship Id=\"{id}\" Type=\"{kind}\" Target=\"{}\"{}/>",
            xml::escape(target),
            if external {
                " TargetMode=\"External\""
            } else {
                ""
            }
        );
        let x = match x.rfind("</Relationships>") {
            Some(k) => format!("{}{line}{}", &x[..k], &x[k..]),
            None => x.replace("/>", &format!(">{line}</Relationships>")),
        };
        self.put(&name, x.into_bytes());
        id
    }

    /// Removes relationship `id` of part `of`.
    pub fn remove_rel(&mut self, of: &str, id: &str) {
        let name = rels_name(of);
        let Some(x) = self.text(&name) else { return };
        let toks = xml::tokens(&x);
        let Some((_, r)) = toks.iter().find(|(t, _)| {
            matches!(t, Tok::Open { name: "Relationship", attrs, .. }
                if xml::attr(attrs, "Id").as_deref() == Some(id))
        }) else {
            return;
        };
        let out = format!("{}{}", &x[..r.start], &x[r.end..]);
        self.put(&name, out.into_bytes());
    }

    /// Makes sure `[Content_Types].xml` knows an extension (`Default`) or a part (`Override`).
    pub fn content_type(&mut self, ext_or_part: &str, kind: &str) {
        let name = "[Content_Types].xml";
        let x = self.text(name).unwrap_or_default();
        let line = if let Some(part) = ext_or_part.strip_prefix('/') {
            if x.contains(&format!("PartName=\"/{part}\"")) {
                return;
            }
            format!("<Override PartName=\"/{part}\" ContentType=\"{kind}\"/>")
        } else {
            if x.to_ascii_lowercase().contains(&format!(
                "extension=\"{}\"",
                ext_or_part.to_ascii_lowercase()
            )) {
                return;
            }
            format!("<Default Extension=\"{ext_or_part}\" ContentType=\"{kind}\"/>")
        };
        let x = match x.rfind("</Types>") {
            Some(k) => format!("{}{line}{}", &x[..k], &x[k..]),
            None => return,
        };
        self.put(name, x.into_bytes());
    }

    /// A part named after `prefix` that does not exist yet (`word/media/cleis1.png`…).
    pub fn free_name(&self, prefix: &str, ext: &str) -> String {
        let mut n = 1;
        loop {
            let name = format!("{prefix}{n}.{ext}");
            if !self.has(&name) {
                return name;
            }
            n += 1;
        }
    }
}

/// `word/document.xml` → `word/_rels/document.xml.rels`.
pub fn rels_name(of: &str) -> String {
    match of.rfind('/') {
        Some(k) => format!("{}/_rels/{}.rels", &of[..k], &of[k + 1..]),
        None => format!("_rels/{of}.rels"),
    }
}

/// A relationship's target, from the folder of part `of` (`media/a.png` → `word/media/a.png`).
pub fn resolve(of: &str, target: &str) -> String {
    if let Some(abs) = target.strip_prefix('/') {
        return abs.to_owned();
    }
    let mut dir: Vec<&str> = of.split('/').collect();
    dir.pop();
    for seg in target.split('/') {
        match seg {
            ".." => {
                dir.pop();
            }
            "." | "" => {}
            s => dir.push(s),
        }
    }
    dir.join("/")
}

/// The content type of a picture's extension.
pub fn image_type(ext: &str) -> &'static str {
    match ext.to_ascii_lowercase().as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "bmp" => "image/bmp",
        "svg" => "image/svg+xml",
        "webp" => "image/webp",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_of_parts() {
        assert_eq!(
            rels_name("word/document.xml"),
            "word/_rels/document.xml.rels"
        );
        assert_eq!(
            resolve("ppt/slides/slide1.xml", "../media/a.png"),
            "ppt/media/a.png"
        );
        assert_eq!(
            resolve("word/document.xml", "media/a.png"),
            "word/media/a.png"
        );
    }
}
