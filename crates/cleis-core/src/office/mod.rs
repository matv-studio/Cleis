//! Office files read and written by Cleis (D-202, mockups 64g, 64h): a Word document or a
//! PowerPoint deck is kept as its zip parts; what is not edited is written back as it came, an
//! edited paragraph or text box is rewritten with the properties it had.

pub mod docx;
pub mod package;
pub mod pptx;
pub mod xml;

/// Twentieths of a point (Word's sizes) to points.
pub fn twips(v: f32) -> f32 {
    v / 20.
}

/// English Metric Units (drawings) to points.
pub fn emu_pt(v: i64) -> f32 {
    v as f32 / 12700.
}

/// A colour written `RRGGBB`.
pub fn hex_color(s: &str) -> Option<u32> {
    (s.len() == 6)
        .then(|| u32::from_str_radix(s, 16).ok())
        .flatten()
}

/// The colours of the marks of a page (`inline::TONES`), as written in a file.
pub const TONE_HEX: [u32; 9] = [
    0x787774, 0x9F6B53, 0xD9730D, 0xCB912F, 0x448361, 0x337EA9, 0x9065B0, 0xC14C8A, 0xD44C47,
];
