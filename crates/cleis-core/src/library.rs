//! The Library (0.3.0, D-128 to D-146, D-151): pages, folders and tables, edited by several
//! people at once.
//!
//! A page is a CRDT document (Loro, MIT): its title, icon and place in the tree, its blocks, and
//! for a table its fields and views; a row of a table is a page whose parent is the table, with
//! a value per field. Two copies edited apart merge without losing a word (§ 7.2 of the design),
//! where events and tasks keep the copy changed last. The vault stores the document's snapshot
//! sealed like any record (`page`); the app keeps the document open and saves it after each
//! change.
//!
//! Block text keeps light marks ([`crate::inline`]); a field value is a small JSON value
//! (last writer wins per field), which merges field by field (§ 9.1).

use crate::money::Money;
use crate::{ContactId, MemberId, PageId, TaskId};
use loro::{
    Container, ContainerTrait, ExportMode, LoroDoc, LoroMap, LoroMovableList, LoroText, LoroValue,
    UndoManager, UpdateOptions, ValueOrContainer,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// What a node of the Library's tree is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NodeKind {
    Page,
    Folder,
    /// A table of rows (Project Table, Social media planning…); its rows are pages under it.
    Table,
    /// A file kept in the Library (lot 4, D-157): its name, size and type here, its content in
    /// the vault's sealed chunks.
    File,
}

impl NodeKind {
    fn key(self) -> &'static str {
        match self {
            NodeKind::Page => "page",
            NodeKind::Folder => "folder",
            NodeKind::Table => "table",
            NodeKind::File => "file",
        }
    }
    fn from_key(k: &str) -> Self {
        match k {
            "folder" => NodeKind::Folder,
            "table" => NodeKind::Table,
            "file" => NodeKind::File,
            _ => NodeKind::Page,
        }
    }
}

/// How a folder's files are kept on an organization's server (D-138): **Readable**, ordinary
/// files anyone with the server can open (the default); **Encrypted**, read only by the members
/// with access. Set on a folder or a page, it holds for everything under it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Protection {
    #[default]
    Readable,
    Encrypted,
}

impl Protection {
    pub fn key(self) -> &'static str {
        match self {
            Protection::Readable => "readable",
            Protection::Encrypted => "encrypted",
        }
    }
    pub fn from_key(k: &str) -> Option<Self> {
        match k {
            "readable" => Some(Protection::Readable),
            "encrypted" => Some(Protection::Encrypted),
            _ => None,
        }
    }
}

/// A file's description (D-157): its content is cut in `chunks` sealed pieces of the vault.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct FileInfo {
    pub size: u64,
    /// The extension, lowercase, without the dot ("pdf", "glb"…).
    pub ext: String,
    /// SHA-256 of the content, in hexadecimal: the pieces read back are checked against it.
    pub hash: String,
    pub chunks: u32,
}

/// The largest piece of a file kept in one sealed record (4 MiB).
pub const CHUNK: usize = 4 << 20;

/// What a file is, for its icon and its viewer (D-139).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileType {
    Image,
    Pdf,
    Video,
    Audio,
    Sheet,
    Word,
    Slides,
    Model,
    Html,
    Text,
    Archive,
    Other,
}

impl FileType {
    pub fn of(ext: &str) -> Self {
        match ext.to_ascii_lowercase().as_str() {
            "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "tif" | "tiff" | "ico" | "svg" => {
                FileType::Image
            }
            "pdf" => FileType::Pdf,
            "mp4" | "mov" | "m4v" | "mkv" | "avi" | "webm" | "wmv" | "mxf" => FileType::Video,
            "mp3" | "wav" | "flac" | "aac" | "m4a" | "ogg" | "opus" | "aif" | "aiff" => {
                FileType::Audio
            }
            "xlsx" | "xlsm" | "xlsb" | "xls" | "ods" | "csv" | "tsv" => FileType::Sheet,
            "docx" | "doc" | "odt" | "rtf" => FileType::Word,
            "pptx" | "ppt" | "odp" | "key" => FileType::Slides,
            "glb" | "gltf" | "obj" | "stl" | "fbx" | "step" | "stp" | "iges" | "igs" | "ply"
            | "3mf" | "usdz" | "dae" => FileType::Model,
            "html" | "htm" => FileType::Html,
            // Mockup 64k: every text format Cleis knows opens in the code view.
            "txt" | "md" | "markdown" | "mdx" | "json" | "jsonc" | "json5" | "xml" | "xsl"
            | "yaml" | "yml" | "toml" | "ini" | "cfg" | "conf" | "config" | "env"
            | "properties" | "editorconfig" | "gitignore" | "gitattributes" | "dockerfile"
            | "makefile" | "mk" | "cmake" | "gradle" | "log" | "rs" | "py" | "pyw" | "pyi"
            | "js" | "mjs" | "cjs" | "ts" | "mts" | "cts" | "jsx" | "tsx" | "vue" | "svelte"
            | "css" | "scss" | "sass" | "less" | "sh" | "bash" | "zsh" | "fish" | "bat" | "cmd"
            | "ps1" | "psm1" | "psd1" | "c" | "h" | "cpp" | "cc" | "cxx" | "hpp" | "hh" | "hxx"
            | "m" | "mm" | "cs" | "fs" | "fsx" | "vb" | "java" | "kt" | "kts" | "swift" | "go"
            | "php" | "rb" | "pl" | "pm" | "lua" | "r" | "dart" | "scala" | "zig" | "nim"
            | "ex" | "exs" | "erl" | "hrl" | "hs" | "clj" | "cljs" | "edn" | "graphql" | "gql"
            | "proto" | "tf" | "hcl" | "nix" | "sql" | "reg" | "plist" | "csproj" | "fsproj"
            | "vbproj" | "vcxproj" | "sln" | "props" | "targets" | "tex" | "bib" | "rst"
            | "adoc" | "org" | "diff" | "patch" | "srt" | "vtt" | "ass" | "ssa" | "lrc" | "ics"
            | "vcf" | "gcode" | "glsl" | "vert" | "frag" | "hlsl" | "wgsl" | "metal" | "cu"
            | "asm" | "s" | "lock" => FileType::Text,
            "zip" | "7z" | "rar" | "tar" | "gz" | "tgz" | "bz2" | "xz" => FileType::Archive,
            _ => FileType::Other,
        }
    }
    /// Cleis' icon for it.
    pub fn icon(self) -> &'static str {
        match self {
            FileType::Image => "image",
            FileType::Pdf | FileType::Word => "file",
            FileType::Video => "play",
            FileType::Audio => "music",
            FileType::Sheet => "table",
            FileType::Slides => "columns",
            FileType::Model => "cube",
            FileType::Html | FileType::Text => "code",
            FileType::Archive => "archive",
            FileType::Other => "file",
        }
    }
    /// Its name in a card ("3D model", "PDF"…).
    pub fn name(self) -> &'static str {
        match self {
            FileType::Image => "Image",
            FileType::Pdf => "PDF",
            FileType::Video => "Video",
            FileType::Audio => "Audio",
            FileType::Sheet => "Spreadsheet",
            FileType::Word => "Document",
            FileType::Slides => "Presentation",
            FileType::Model => "3D model",
            FileType::Html => "Web page",
            FileType::Text => "Text",
            FileType::Archive => "Archive",
            FileType::Other => "File",
        }
    }
}

/// Kinds of block (the "/" menu, D-132, mockup Lib-Insert).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BlockKind {
    Text,
    H1,
    H2,
    H3,
    Bullet,
    Number,
    /// A box to tick; may be tied to a task of the calendar (`target`).
    Task,
    /// A line that folds what it holds (`children`).
    Toggle,
    Quote,
    /// Framed text with an icon.
    Callout,
    Code,
    Divider,
    /// Tabs, each holding blocks (Workflow template).
    Tabs,
    /// A view of a table shown in the page (`target` = table, `view` = its view).
    TableView,
    /// A link to a page, task, event or contact (`target` = `page:<id>`…).
    Link,
    /// The tasks of the calendar that belong to this page (a project's tasks).
    Tasks,
    /// The pages under this one (a project's notes).
    Pages,
    /// A simple table (D-153): its rows are `Row` children, each holding `Text` cells;
    /// `checked`: the first row is a header.
    Grid,
    Row,
    /// A file of the Library shown in the page (D-157): `target` = `page:<file>`; `view`:
    /// `link` for one line, else its preview.
    File,
    /// A folder of the Library shown in the page (D-159): `target` = `page:<folder>`; its files
    /// as tiles when the folder is a media folder (`Meta::media`), else as lines.
    Folder,
    /// Blocks side by side (D-171): each column is a `BlockTab` (its title unused).
    Columns,
    /// The page's headings, each a line that scrolls to it (D-171).
    Toc,
    /// A web page shown as a card (D-171): `target` = its address; `text` its title, `view` its
    /// description, `icon` its site's name, as read when it was added.
    Bookmark,
    /// A formula written in LaTeX (D-171), shown typeset.
    Equation,
    /// The same blocks in several pages (D-171): the original holds them (`children`); a copy
    /// points at it (`target` = `block:<page>/<block>`) and shows and edits them there.
    Synced,
    /// The page's comments, where the block stands (01/12/2026: no comments under a page
    /// unless asked for by "/"; a page commented before keeps them at its foot).
    Comments,
}

impl BlockKind {
    pub const ALL: [BlockKind; 27] = [
        BlockKind::Text,
        BlockKind::H1,
        BlockKind::H2,
        BlockKind::H3,
        BlockKind::Bullet,
        BlockKind::Number,
        BlockKind::Task,
        BlockKind::Toggle,
        BlockKind::Quote,
        BlockKind::Callout,
        BlockKind::Code,
        BlockKind::Divider,
        BlockKind::Tabs,
        BlockKind::TableView,
        BlockKind::Link,
        BlockKind::Tasks,
        BlockKind::Pages,
        BlockKind::Grid,
        BlockKind::Row,
        BlockKind::File,
        BlockKind::Folder,
        BlockKind::Columns,
        BlockKind::Toc,
        BlockKind::Bookmark,
        BlockKind::Equation,
        BlockKind::Synced,
        BlockKind::Comments,
    ];
    pub fn key(self) -> &'static str {
        match self {
            BlockKind::Text => "text",
            BlockKind::H1 => "h1",
            BlockKind::H2 => "h2",
            BlockKind::H3 => "h3",
            BlockKind::Bullet => "bullet",
            BlockKind::Number => "number",
            BlockKind::Task => "task",
            BlockKind::Toggle => "toggle",
            BlockKind::Quote => "quote",
            BlockKind::Callout => "callout",
            BlockKind::Code => "code",
            BlockKind::Divider => "divider",
            BlockKind::Tabs => "tabs",
            BlockKind::TableView => "table_view",
            BlockKind::Link => "link",
            BlockKind::Tasks => "tasks",
            BlockKind::Pages => "pages",
            BlockKind::Grid => "grid",
            BlockKind::Row => "row",
            BlockKind::File => "file",
            BlockKind::Folder => "folder",
            BlockKind::Columns => "columns",
            BlockKind::Toc => "toc",
            BlockKind::Bookmark => "bookmark",
            BlockKind::Equation => "equation",
            BlockKind::Synced => "synced",
            BlockKind::Comments => "comments",
        }
    }
    pub fn from_key(k: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|b| b.key() == k)
            .unwrap_or(BlockKind::Text)
    }
    /// Whether the block has text one types in.
    pub fn has_text(self) -> bool {
        !matches!(
            self,
            BlockKind::Divider
                | BlockKind::Tabs
                | BlockKind::TableView
                | BlockKind::Link
                | BlockKind::Tasks
                | BlockKind::Pages
                | BlockKind::Grid
                | BlockKind::Row
                | BlockKind::File
                | BlockKind::Folder
                | BlockKind::Columns
                | BlockKind::Toc
                | BlockKind::Bookmark
                | BlockKind::Synced
                | BlockKind::Comments
        )
    }

    /// Blocks that hold their blocks in columns or tabs (`Block::tabs`).
    pub fn has_tabs(self) -> bool {
        matches!(self, BlockKind::Tabs | BlockKind::Columns)
    }
    /// A frame that holds any other blocks under its own text (22/12/2026): a callout, a quote.
    pub fn frames(self) -> bool {
        matches!(self, BlockKind::Callout | BlockKind::Quote)
    }
    /// Enter at the end of such a block makes another of the same kind (a list goes on).
    /// A list item: it may hold a list of its own (Tab after Enter, 07/12/2026).
    pub fn is_list(self) -> bool {
        matches!(
            self,
            BlockKind::Bullet | BlockKind::Number | BlockKind::Task
        )
    }

    pub fn continues(self) -> bool {
        matches!(
            self,
            BlockKind::Bullet | BlockKind::Number | BlockKind::Task | BlockKind::Toggle
        )
    }
}

/// Blocks written as Markdown (Copy of selected blocks), the inline marks kept.
pub fn blocks_markdown(blocks: &[Block]) -> String {
    blocks_markdown_with(blocks, &|_| vec![])
}

/// A mention or a link inside Cleis (`[name](cleis:page:…)`) written as its name: outside
/// Cleis the address means nothing (D-183).
pub fn plain_mentions(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find("](cleis:") {
        let Some(open) = rest[..at].rfind('[') else {
            out.push_str(&rest[..at + 2]);
            rest = &rest[at + 2..];
            continue;
        };
        let Some(close) = rest[at..].find(')') else {
            break;
        };
        out.push_str(&rest[..open]);
        out.push_str(&rest[open + 1..at]);
        rest = &rest[at + close + 1..];
    }
    out.push_str(rest);
    out
}

/// The blocks as Markdown; `more` gives the lines of a block that holds no text of its own (a
/// link, a table, the tasks, the pages, a file, a folder, the comments, the contents), as the
/// app knows them (D-183: they were left out).
pub fn blocks_markdown_with(blocks: &[Block], more: &dyn Fn(&Block) -> Vec<String>) -> String {
    fn walk(
        out: &mut Vec<String>,
        blocks: &[Block],
        depth: usize,
        more: &dyn Fn(&Block) -> Vec<String>,
    ) {
        let pad = "    ".repeat(depth);
        let mut n = 0;
        for b in blocks {
            n = if b.kind == BlockKind::Number {
                n + 1
            } else {
                0
            };
            let text = plain_mentions(&b.text);
            let line = match b.kind {
                BlockKind::H1 => format!("# {text}"),
                BlockKind::H2 => format!("## {text}"),
                BlockKind::H3 => format!("### {text}"),
                BlockKind::Toggle if b.heading().is_some() => {
                    format!(
                        "{} {text}",
                        "#".repeat(usize::from(b.heading().unwrap_or(1)))
                    )
                }
                BlockKind::Bullet | BlockKind::Toggle => format!("{pad}- {text}"),
                BlockKind::Number => format!("{pad}{n}. {text}"),
                BlockKind::Task => {
                    format!("{pad}- [{}] {text}", if b.checked { "x" } else { " " })
                }
                BlockKind::Quote | BlockKind::Callout => {
                    let mut held = match b.kind {
                        BlockKind::Callout => {
                            vec![
                                format!("{} {text}", b.icon.as_deref().unwrap_or("💡"))
                                    .trim_end()
                                    .to_owned(),
                            ]
                        }
                        _ if text.is_empty() && !b.children.is_empty() => vec![],
                        _ => vec![text.clone()],
                    };
                    // What it holds, in the same frame.
                    walk(&mut held, &b.children, 0, more);
                    for l in held.join("\n").lines() {
                        out.push(if l.is_empty() {
                            ">".into()
                        } else {
                            format!("> {l}")
                        });
                    }
                    if held.join("").is_empty() {
                        out.push(">".into());
                    }
                    continue;
                }
                BlockKind::Code => format!("```\n{}\n```", b.text),
                BlockKind::Equation => format!("$$\n{}\n$$", b.text),
                BlockKind::Bookmark => match &b.target {
                    Some(url) if b.text.is_empty() => format!("<{url}>"),
                    Some(url) => format!("[{}]({url})", b.text.replace(']', "\\]")),
                    None => continue,
                },
                // Each tab under its title (they were lost).
                BlockKind::Tabs => {
                    for tab in &b.tabs {
                        out.push(format!("{pad}**{}**", tab.title));
                        walk(out, &tab.children, depth, more);
                    }
                    continue;
                }
                BlockKind::Columns => {
                    for col in &b.tabs {
                        walk(out, &col.children, depth, more);
                    }
                    continue;
                }
                BlockKind::Synced => {
                    walk(out, &b.children, depth, more);
                    continue;
                }
                BlockKind::Divider => "---".into(),
                BlockKind::Grid => {
                    let mut rows = vec![];
                    for (i, r) in b.children.iter().enumerate() {
                        let cells: Vec<String> = r
                            .children
                            .iter()
                            .map(|c| {
                                plain_mentions(&c.text)
                                    .replace('|', "\\|")
                                    .replace('\n', " ")
                            })
                            .collect();
                        rows.push(format!("| {} |", cells.join(" | ")));
                        if i == 0 {
                            rows.push(format!("|{}", " --- |".repeat(cells.len().max(1))));
                        }
                    }
                    rows.join("\n")
                }
                // An empty line once: columns and spacing lines no longer pile them up.
                BlockKind::Text if text.trim().is_empty() => {
                    if out.last().is_some_and(|l| l.is_empty()) {
                        continue;
                    }
                    String::new()
                }
                _ if b.kind.has_text() => format!("{pad}{text}"),
                _ => {
                    let lines = more(b);
                    if lines.is_empty() {
                        continue;
                    }
                    for l in lines {
                        out.push(format!("{pad}{l}"));
                    }
                    if !b.children.is_empty() {
                        walk(out, &b.children, depth + 1, more);
                    }
                    continue;
                }
            };
            out.push(line);
            if b.kind != BlockKind::Grid && !b.children.is_empty() {
                walk(out, &b.children, depth + 1, more);
            }
        }
    }
    let mut out = vec![];
    walk(&mut out, blocks, 0, more);
    out.join("\n")
}

/// A block as read from the document.
#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    pub id: String,
    pub kind: BlockKind,
    pub text: String,
    pub checked: bool,
    /// A toggle folded.
    pub collapsed: bool,
    /// Tone of a callout or of the text (`accent`, `ok`, `warn`, `danger`, `set`).
    pub color: Option<String>,
    /// Emoji of a callout.
    pub icon: Option<String>,
    /// What a link, a task box or a table view points at.
    pub target: Option<String>,
    pub view: Option<String>,
    pub children: Vec<Block>,
    pub tabs: Vec<BlockTab>,
}

impl Block {
    pub fn new(kind: BlockKind, text: &str) -> Self {
        Self {
            id: new_id(),
            kind,
            text: text.to_owned(),
            checked: false,
            collapsed: false,
            color: None,
            icon: None,
            target: None,
            view: None,
            children: vec![],
            tabs: vec![],
        }
    }
    pub fn with_children(mut self, children: Vec<Block>) -> Self {
        self.children = children;
        self
    }
    /// A heading's level: H1 to H3, or a toggle heading (10/12/2026, as in Notion: a toggle
    /// whose `view` is `h1`, `h2` or `h3`).
    pub fn heading(&self) -> Option<u8> {
        match self.kind {
            BlockKind::H1 => Some(1),
            BlockKind::H2 => Some(2),
            BlockKind::H3 => Some(3),
            BlockKind::Toggle => match self.view.as_deref() {
                Some("h1") => Some(1),
                Some("h2") => Some(2),
                Some("h3") => Some(3),
                _ => None,
            },
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct BlockTab {
    pub id: String,
    pub title: String,
    pub children: Vec<Block>,
}

/// Where a new block goes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Place {
    /// After this block, in the same list.
    After(String),
    /// Before this block.
    Before(String),
    /// First in a toggle's content.
    FirstIn(String),
    /// Last in a block's content (a row's cells).
    LastIn(String),
    /// Last in a tab's content (`tab id`).
    InTab(String),
    /// At the end of the page.
    End,
}

/// A field of a table (a column).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Field {
    pub id: String,
    pub name: String,
    pub kind: FieldKind,
    #[serde(default)]
    pub width: Option<u16>,
}

/// The title of a row: every table has it, under its own name ("Project", "Subject").
pub const TITLE: &str = "title";

/// The field holding a project's number (13/12/2026, user's request): the template's `no`,
/// else one named as a file or project number, in French or English ("Numéro de dossier",
/// "N° de projet", "Project number", "Job no."), else an ID field.
pub fn number_field(fields: &[Field]) -> Option<&Field> {
    fn says_number(name: &str) -> bool {
        let n = crate::text::fold(name).replace(['°', 'º', '.', ':', '#'], " ");
        let words: Vec<&str> = n.split_whitespace().collect();
        let number = name.contains('#')
            || words
                .iter()
                .any(|w| matches!(*w, "numero" | "num" | "number" | "no" | "n" | "nr" | "nb"));
        let what = words
            .iter()
            .any(|w| matches!(*w, "dossier" | "projet" | "project" | "file" | "job"));
        number && what
    }
    fields
        .iter()
        .find(|f| f.id == "no")
        .or_else(|| {
            fields
                .iter()
                .find(|f| f.id != TITLE && says_number(&f.name))
        })
        .or_else(|| {
            fields
                .iter()
                .find(|f| matches!(f.kind, FieldKind::AutoId { .. }))
        })
}

/// The number a row of `fields` carries in its number field (see `number_field`), empty when
/// none.
pub fn number_in(fields: &[Field], cells: &std::collections::BTreeMap<String, Cell>) -> String {
    let Some(f) = number_field(fields) else {
        return String::new();
    };
    match cells.get(&f.id) {
        Some(Cell::Number(x)) => format!("{x:.0}"),
        Some(c) => c.display(&f.kind).trim().to_owned(),
        None => String::new(),
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum FieldKind {
    Title,
    Text,
    /// Long text: two lines in the table, all of it in the row's page.
    LongText,
    Number {
        decimals: u8,
    },
    Money {
        currency: String,
    },
    Date,
    Choice {
        options: Vec<Choice>,
    },
    /// Members of the organization (or oneself).
    People,
    Contact,
    Checkbox,
    Url,
    Formula {
        expr: String,
    },
    /// The row's tasks done out of all ("8/14").
    Tasks,
    /// Several options at once (tags).
    Multi {
        options: Vec<Choice>,
    },
    Email,
    Phone,
    /// When the row was made, or last changed, and by whom (kept by the row itself).
    Created,
    Edited,
    /// A number given to each row as it is made, never reused (`PRJ-12`; D-168).
    AutoId {
        #[serde(default)]
        prefix: String,
    },
    /// Rows of another table (a project's shoots, a client's projects).
    Relation {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        table: Option<PageId>,
    },
    /// A value computed from the rows a relation points to.
    Rollup {
        /// The relation field of this table.
        relation: String,
        /// The field of the other table (empty: the rows themselves).
        #[serde(default)]
        field: String,
        how: Rollup,
    },
}

/// How a rollup sums up the related rows' values.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Rollup {
    #[default]
    Count,
    Sum,
    Average,
    Min,
    Max,
    /// The share of ticked boxes (`3/4`).
    Checked,
    /// The values one after the other.
    Values,
}

impl Rollup {
    pub const ALL: [Rollup; 7] = [
        Rollup::Count,
        Rollup::Sum,
        Rollup::Average,
        Rollup::Min,
        Rollup::Max,
        Rollup::Checked,
        Rollup::Values,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Rollup::Count => "Count",
            Rollup::Sum => "Sum",
            Rollup::Average => "Average",
            Rollup::Min => "Smallest",
            Rollup::Max => "Largest",
            Rollup::Checked => "Ticked",
            Rollup::Values => "Show values",
        }
    }

    /// The rollup of the related rows' values (`None`: nothing to show).
    pub fn apply(self, rows: usize, values: &[Cell], kind: &FieldKind) -> Option<String> {
        let nums: Vec<f64> = values
            .iter()
            .filter_map(|c| match c {
                Cell::Number(n) => Some(*n),
                Cell::Money(m) => Some(m.cents as f64 / 100.),
                _ => None,
            })
            .collect();
        let money = values.iter().find_map(|c| match c {
            Cell::Money(m) => Some(m.currency.clone()),
            _ => None,
        });
        let show = |v: f64| match &money {
            Some(cur) => crate::edit::price_text(&crate::Money {
                cents: (v * 100.).round() as i64,
                currency: cur.clone(),
                period: None,
            }),
            None => {
                // `+ 0.0`: no "-0" (an empty sum of floats is negative zero).
                let r = (v * 100.).round() / 100. + 0.0;
                if r.fract() == 0. {
                    format!("{r:.0}")
                } else {
                    format!("{r}")
                }
            }
        };
        if rows == 0 && self != Rollup::Count {
            return None;
        }
        match self {
            Rollup::Count => Some(rows.to_string()),
            Rollup::Sum => Some(show(nums.iter().sum())),
            Rollup::Average if !nums.is_empty() => {
                Some(show(nums.iter().sum::<f64>() / nums.len() as f64))
            }
            Rollup::Min => nums.iter().copied().reduce(f64::min).map(show),
            Rollup::Max => nums.iter().copied().reduce(f64::max).map(show),
            Rollup::Checked => {
                let on = values
                    .iter()
                    .filter(|c| matches!(c, Cell::Bool(true)))
                    .count();
                Some(format!("{on}/{rows}"))
            }
            Rollup::Values => {
                let v: Vec<String> = values
                    .iter()
                    .map(|c| c.display(kind))
                    .filter(|x| !x.is_empty())
                    .collect();
                (!v.is_empty()).then(|| v.join(", "))
            }
            Rollup::Average => None,
        }
    }
}

impl FieldKind {
    /// The options of a choice or a multiple choice.
    pub fn options(&self) -> Option<&Vec<Choice>> {
        match self {
            FieldKind::Choice { options } | FieldKind::Multi { options } => Some(options),
            _ => None,
        }
    }
    pub fn options_mut(&mut self) -> Option<&mut Vec<Choice>> {
        match self {
            FieldKind::Choice { options } | FieldKind::Multi { options } => Some(options),
            _ => None,
        }
    }
    pub fn key(&self) -> &'static str {
        match self {
            FieldKind::Title => "title",
            FieldKind::Text => "text",
            FieldKind::LongText => "long_text",
            FieldKind::Number { .. } => "number",
            FieldKind::Money { .. } => "money",
            FieldKind::Date => "date",
            FieldKind::Choice { .. } => "choice",
            FieldKind::People => "people",
            FieldKind::Contact => "contact",
            FieldKind::Checkbox => "checkbox",
            FieldKind::Url => "url",
            FieldKind::Formula { .. } => "formula",
            FieldKind::Tasks => "tasks",
            FieldKind::Multi { .. } => "multi",
            FieldKind::Email => "email",
            FieldKind::Phone => "phone",
            FieldKind::Created => "created",
            FieldKind::Edited => "edited",
            FieldKind::Relation { .. } => "relation",
            FieldKind::Rollup { .. } => "rollup",
            FieldKind::AutoId { .. } => "auto_id",
        }
    }
    /// Whether a value is typed in the cell (the others are picked or computed).
    pub fn typed(&self) -> bool {
        matches!(
            self,
            FieldKind::Text
                | FieldKind::LongText
                | FieldKind::Number { .. }
                | FieldKind::Money { .. }
                | FieldKind::Url
                | FieldKind::Title
                | FieldKind::Email
                | FieldKind::Phone
        )
    }
}

/// An option of a choice field, with its tone (`ok`, `warn`, `danger`, `set`, `auto`, none).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Choice {
    pub id: String,
    pub label: String,
    #[serde(default)]
    pub tone: Option<String>,
}

impl Choice {
    pub fn new(label: &str, tone: Option<&str>) -> Self {
        Self {
            id: new_id(),
            label: label.to_owned(),
            tone: tone.map(str::to_owned),
        }
    }
}

/// A value of a row.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "t", content = "v", rename_all = "snake_case")]
pub enum Cell {
    Text(String),
    Number(f64),
    Money(Money),
    /// Days since 1970.
    Date(i64),
    Choice(String),
    People(Vec<MemberId>),
    Contact(ContactId),
    Bool(bool),
    /// Options of a multiple choice, by id.
    Choices(Vec<String>),
    /// Rows of another table (a relation).
    Pages(Vec<PageId>),
}

impl Cell {
    /// Text shown for the value (choices by label; dates and people are drawn by the app).
    pub fn display(&self, kind: &FieldKind) -> String {
        match (self, kind) {
            (Cell::Choice(id), FieldKind::Choice { options }) => options
                .iter()
                .find(|o| &o.id == id)
                .map(|o| o.label.clone())
                .unwrap_or_default(),
            (Cell::Text(s), _) => s.clone(),
            (Cell::Number(n), FieldKind::Number { decimals }) => {
                format!("{n:.*}", usize::from(*decimals))
            }
            (Cell::Number(n), FieldKind::AutoId { prefix }) if prefix.is_empty() => {
                format!("{n:.0}")
            }
            (Cell::Number(n), FieldKind::AutoId { prefix }) => format!("{prefix}-{n:.0}"),
            (Cell::Number(n), _) => n.to_string(),
            (Cell::Money(m), _) => crate::edit::price_text(m),
            (Cell::Date(d), _) => crate::work::iso(*d),
            (Cell::Bool(b), _) => if *b { "Yes" } else { "No" }.into(),
            (Cell::People(p), _) => p.len().to_string(),
            (Cell::Choices(ids), FieldKind::Multi { options }) => ids
                .iter()
                .filter_map(|id| options.iter().find(|o| &o.id == id))
                .map(|o| o.label.clone())
                .collect::<Vec<_>>()
                .join(", "),
            (Cell::Choices(_), _) | (Cell::Pages(_), _) => String::new(),
            (Cell::Contact(_), _) | (Cell::Choice(_), _) => String::new(),
        }
    }

    /// Reads a value typed in a cell; empty text clears it.
    pub fn parse(kind: &FieldKind, text: &str) -> Result<Option<Cell>, BadCell> {
        let v = text.trim();
        if v.is_empty() {
            return Ok(None);
        }
        Ok(Some(match kind {
            FieldKind::Text | FieldKind::LongText | FieldKind::Url | FieldKind::Title => {
                Cell::Text(text.trim_end().to_owned())
            }
            FieldKind::Email => {
                if !v.contains('@') || v.contains(' ') {
                    return Err(BadCell);
                }
                Cell::Text(v.to_owned())
            }
            FieldKind::Phone => {
                if !v.chars().any(|c| c.is_ascii_digit()) {
                    return Err(BadCell);
                }
                Cell::Text(v.to_owned())
            }
            FieldKind::Number { .. } => Cell::Number(
                v.replace(',', ".")
                    .replace([' ', '\u{a0}', '\u{202f}'], "")
                    .parse::<f64>()
                    .map_err(|_| BadCell)?,
            ),
            FieldKind::Money { currency } => {
                Cell::Money(Money::parse(v, currency, None).ok_or(BadCell)?)
            }
            FieldKind::Date => Cell::Date(
                crate::import_csv::parse_date(v)
                    .and_then(|d| crate::work::parse_iso(&d))
                    .ok_or(BadCell)?,
            ),
            FieldKind::Choice { options } => {
                let f = crate::text::fold(v);
                Cell::Choice(
                    options
                        .iter()
                        .find(|o| crate::text::fold(&o.label) == f)
                        .ok_or(BadCell)?
                        .id
                        .clone(),
                )
            }
            FieldKind::Checkbox => Cell::Bool(matches!(
                crate::text::fold(v).as_str(),
                "yes" | "oui" | "true" | "vrai" | "1" | "x"
            )),
            // Mockup 82b: a name typed in a contact field (a brand, a company…).
            FieldKind::Contact => Cell::Text(v.to_owned()),
            _ => return Err(BadCell),
        }))
    }

    /// Order of two values of the same field (sorting a view).
    pub fn cmp_for(&self, other: &Cell, kind: &FieldKind) -> std::cmp::Ordering {
        use std::cmp::Ordering;
        match (self, other) {
            (Cell::Number(a), Cell::Number(b)) => a.partial_cmp(b).unwrap_or(Ordering::Equal),
            (Cell::Money(a), Cell::Money(b)) => a.cents.cmp(&b.cents),
            (Cell::Date(a), Cell::Date(b)) => a.cmp(b),
            (Cell::Bool(a), Cell::Bool(b)) => a.cmp(b),
            (Cell::Choice(a), Cell::Choice(b)) => {
                if let FieldKind::Choice { options } = kind {
                    let at = |x: &String| options.iter().position(|o| &o.id == x);
                    at(a).cmp(&at(b))
                } else {
                    a.cmp(b)
                }
            }
            _ => {
                crate::text::fold(&self.display(kind)).cmp(&crate::text::fold(&other.display(kind)))
            }
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct BadCell;

/// How a view shows its table (mockup Lib-Projects: All projects, By person, By status, Calendar).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ViewKind {
    /// Rows; grouped by a field when `group` is set (By person).
    Table,
    /// Columns of cards by a choice field (By status).
    Board,
    /// Rows on the month by a date field.
    Calendar,
    /// Cards with a picture (the first image of the row's page) (D-164).
    Gallery,
    /// One line per row: its title and a few values (D-164).
    List,
    /// Bars on a time axis, from a date to another (or one day) (D-164).
    Timeline,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct View {
    pub id: String,
    pub name: String,
    pub kind: ViewKind,
    /// Field grouping the rows (table) or making the columns (board).
    #[serde(default)]
    pub group: Option<String>,
    /// Date field of a calendar or a timeline.
    #[serde(default)]
    pub date: Option<String>,
    /// A timeline's end date field (none: a bar of one day).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until: Option<String>,
    /// Field and direction (true: ascending).
    #[serde(default)]
    pub sort: Option<(String, bool)>,
    #[serde(default)]
    pub filters: Vec<Filter>,
    /// Fields not shown in this view.
    #[serde(default)]
    pub hidden: Vec<String>,
    /// Fields whose values wrap on several lines (mockup 68g): their rows grow with them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub wrap: Vec<String>,
    /// Its tab hidden (09/12/2026, user's request): kept, shown again from the filter's Views or
    /// a tab's right-click.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub off: bool,
    /// A past month's view shown anyway (mockup 69a): past months are hidden by themselves.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub kept: bool,
}

impl View {
    /// A view of a month that ended before `today`'s (days since 1970).
    pub fn past(&self, today: i64) -> bool {
        let (y, m, _) = crate::work::ymd(today);
        month_of_view(self).is_some_and(|x| x < (y, m))
    }

    /// Its tab hidden: by hand (`off`), or a past month's not kept (mockup 69a).
    pub fn hidden_on(&self, today: i64) -> bool {
        self.off || (self.past(today) && !self.kept)
    }

    pub fn new(name: &str, kind: ViewKind) -> Self {
        Self {
            id: new_id(),
            name: name.to_owned(),
            kind,
            group: None,
            date: None,
            until: None,
            sort: None,
            filters: vec![],
            hidden: vec![],
            wrap: vec![],
            off: false,
            kept: false,
        }
    }

    /// A table of one month's rows, sorted by `date` (mockup 68f2): `(year, month)`, or the
    /// current month when `None`.
    pub fn of_month(name: &str, date: &str, month: Option<(i64, u32)>) -> Self {
        let mut v = View::new(name, ViewKind::Table);
        v.sort = Some((date.to_owned(), true));
        v.filters.push(Filter {
            field: date.to_owned(),
            op: FilterOp::Month,
            value: month.map_or_else(|| MONTH_NOW.to_owned(), |(y, m)| format!("{y:04}-{m:02}")),
        });
        v
    }
}

/// A month filter's value for the current month (it follows the calendar).
pub const MONTH_NOW: &str = "now";

/// The months (`year`, `month`) that dates fall in, oldest first.
pub fn months_of(dates: impl IntoIterator<Item = i64>) -> Vec<(i64, u32)> {
    let mut m: Vec<(i64, u32)> = dates
        .into_iter()
        .map(|d| {
            let (y, m, _) = crate::work::ymd(d);
            (y, m)
        })
        .collect();
    m.sort();
    m.dedup();
    m
}

/// The month a view shows when it is a view of one month ([`View::of_month`]).
pub fn month_of_view(v: &View) -> Option<(i64, u32)> {
    let f = v.filters.iter().find(|f| f.op == FilterOp::Month)?;
    let (a, b) = f.value.split_once('-')?;
    Some((a.parse().ok()?, b.parse().ok()?))
}

/// A table made from the Social media planning template (its fields' ids).
/// A table of projects (10/12/2026, user's request: the task form's Project list shows only these,
/// not every advanced table): made from the Projects template, it has its status and one of its
/// number, client, people or tasks fields.
pub fn is_projects(fields: &[Field]) -> bool {
    fields.iter().any(|f| f.id == "status")
        && fields
            .iter()
            .any(|f| ["no", "client", "people", "tasks"].contains(&f.id.as_str()))
}

pub fn is_social(fields: &[Field]) -> bool {
    ["date", "network", "state"]
        .iter()
        .all(|k| fields.iter().any(|f| f.id == *k))
}

/// The views of one month a Social media planning lacks for the months of `dates` (09/12/2026,
/// user's request: a view per month, added by itself), named by `name(year, month)`.
pub fn missing_month_views(
    views: &[View],
    dates: impl IntoIterator<Item = i64>,
    name: &dyn Fn(i64, u32) -> String,
) -> Vec<View> {
    let have: Vec<(i64, u32)> = views.iter().filter_map(month_of_view).collect();
    months_of(dates)
        .into_iter()
        .filter(|m| !have.contains(m))
        .map(|(y, m)| {
            let mut v = View::of_month(&name(y, m), "date", Some((y, m)));
            v.wrap = vec!["text".into()];
            v
        })
        .collect()
}

/// A filter of a view: rows whose field matches.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Filter {
    pub field: String,
    pub op: FilterOp,
    /// Choice id, member id, or text, by the field's kind.
    #[serde(default)]
    pub value: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FilterOp {
    Is,
    IsNot,
    Contains,
    Empty,
    NotEmpty,
    /// A date in a month: `YYYY-MM`, or [`MONTH_NOW`] (mockup 68f2).
    Month,
    /// A date from today to the number of days in `value` after it (68f: the next 30 days).
    Next,
}

impl Filter {
    /// [`Filter::matches_on`] with today taken from the clock (UTC).
    pub fn matches(&self, cell: Option<&Cell>, kind: &FieldKind) -> bool {
        self.matches_on(cell, kind, crate::entry::today_days())
    }

    /// Whether a value passes, `today` (days since 1970) for "this month".
    pub fn matches_on(&self, cell: Option<&Cell>, kind: &FieldKind, today: i64) -> bool {
        if self.op == FilterOp::Next {
            let Some(Cell::Date(d)) = cell else {
                return false;
            };
            let n: i64 = self.value.parse().unwrap_or(30);
            return (today..=today + n).contains(d);
        }
        if self.op == FilterOp::Month {
            let Some(Cell::Date(d)) = cell else {
                return false;
            };
            let (y, m, _) = crate::work::ymd(*d);
            let want = if self.value == MONTH_NOW {
                let (ty, tm, _) = crate::work::ymd(today);
                (ty, tm)
            } else {
                match self.value.split_once('-') {
                    Some((a, b)) => match (a.parse::<i64>(), b.parse::<u32>()) {
                        (Ok(a), Ok(b)) => (a, b),
                        _ => return false,
                    },
                    None => return false,
                }
            };
            return (y, m) == want;
        }
        let empty = match cell {
            None => true,
            Some(Cell::Text(s)) => s.trim().is_empty(),
            Some(Cell::People(p)) => p.is_empty(),
            _ => false,
        };
        let is = |c: &Cell| match c {
            Cell::Choice(id) => id == &self.value,
            Cell::Choices(ids) => ids.iter().any(|id| id == &self.value),
            Cell::People(p) => p.iter().any(|m| m.to_string() == self.value),
            Cell::Contact(id) => id.to_string() == self.value,
            Cell::Bool(b) => (self.value == "true") == *b,
            other => crate::text::fold(&other.display(kind)) == crate::text::fold(&self.value),
        };
        match self.op {
            FilterOp::Empty => empty,
            FilterOp::NotEmpty => !empty,
            FilterOp::Is => cell.is_some_and(is),
            FilterOp::IsNot => !cell.is_some_and(is),
            FilterOp::Contains => cell.is_some_and(|c| {
                crate::text::fold(&c.display(kind)).contains(&crate::text::fold(&self.value))
            }),
            FilterOp::Month | FilterOp::Next => false,
        }
    }
}

/// Fresh short id for blocks, fields, options and views (unique within a page).
pub fn new_id() -> String {
    let u = uuid::Uuid::now_v7();
    data_encoding::BASE32_NOPAD
        .encode(&u.as_bytes()[6..])
        .to_ascii_lowercase()
}

#[derive(Debug, thiserror::Error)]
pub enum PageError {
    #[error("page document: {0}")]
    Doc(String),
    #[error("no such block")]
    NoBlock,
}

impl From<loro::LoroError> for PageError {
    fn from(e: loro::LoroError) -> Self {
        PageError::Doc(e.to_string())
    }
}

type R<T> = Result<T, PageError>;

/// A page of the Library and its document.
pub struct PageDoc {
    pub id: PageId,
    doc: LoroDoc,
}

/// A document that keeps when each change was made (version history, D-168): changes a minute
/// apart or less make one version.
fn history_doc() -> LoroDoc {
    let doc = LoroDoc::new();
    doc.set_record_timestamp(true);
    doc.set_change_merge_interval(60);
    doc
}

/// A comment on a page (D-168): who, when, what; resolved ones fold away.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Comment {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub author: Option<MemberId>,
    pub at: i64,
    pub text: String,
    #[serde(default)]
    pub resolved: bool,
}

impl Comment {
    pub fn new(author: Option<MemberId>, text: &str) -> Self {
        Self {
            id: new_id(),
            author,
            at: crate::now(),
            text: text.to_owned(),
            resolved: false,
        }
    }
}

/// A version of a page (D-168): when, and the state it names.
#[derive(Clone, Debug)]
pub struct Version {
    /// Unix seconds; 0 for what was written before versions were kept (0.3.1 and earlier).
    pub at: i64,
    pub frontiers: loro::Frontiers,
}

impl Clone for PageDoc {
    fn clone(&self) -> Self {
        let doc = history_doc();
        if let Ok(b) = self.doc.export(ExportMode::Snapshot) {
            let _ = doc.import(&b);
        }
        Self { id: self.id, doc }
    }
}

impl std::fmt::Debug for PageDoc {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PageDoc")
            .field("id", &self.id)
            .field("title", &self.title())
            .finish()
    }
}

fn str_of(v: &LoroValue) -> Option<String> {
    match v {
        LoroValue::String(s) => Some(s.to_string()),
        _ => None,
    }
}

fn get_value(m: &LoroMap, k: &str) -> Option<LoroValue> {
    match m.get(k)? {
        ValueOrContainer::Value(v) => Some(v),
        _ => None,
    }
}

fn get_str(m: &LoroMap, k: &str) -> Option<String> {
    get_value(m, k)
        .as_ref()
        .and_then(str_of)
        .filter(|s| !s.is_empty())
}

fn read_file(m: &LoroMap) -> Option<FileInfo> {
    let hash = get_str(m, "file_hash").filter(|h| !h.is_empty())?;
    Some(FileInfo {
        size: get_i64(m, "file_size").unwrap_or(0).max(0) as u64,
        ext: get_str(m, "file_ext").unwrap_or_default(),
        hash,
        chunks: get_i64(m, "file_chunks")
            .unwrap_or(0)
            .clamp(0, i64::from(u32::MAX)) as u32,
    })
}

fn get_bool(m: &LoroMap, k: &str) -> bool {
    matches!(get_value(m, k), Some(LoroValue::Bool(true)))
}

fn get_i64(m: &LoroMap, k: &str) -> Option<i64> {
    match get_value(m, k)? {
        LoroValue::I64(n) => Some(n),
        LoroValue::Double(d) => Some(d as i64),
        _ => None,
    }
}

fn get_f64(m: &LoroMap, k: &str) -> Option<f64> {
    match get_value(m, k)? {
        LoroValue::I64(n) => Some(n as f64),
        LoroValue::Double(d) => Some(d),
        _ => None,
    }
}

fn text_in(m: &LoroMap, k: &str) -> R<LoroText> {
    Ok(m.ensure_mergeable_text(k)?)
}

fn list_in(m: &LoroMap, k: &str) -> R<LoroMovableList> {
    Ok(m.ensure_mergeable_movable_list(k)?)
}

fn read_text(m: &LoroMap, k: &str) -> String {
    match m.get(k) {
        Some(ValueOrContainer::Container(Container::Text(t))) => t.to_string(),
        _ => String::new(),
    }
}

fn map_at(list: &LoroMovableList, i: usize) -> Option<LoroMap> {
    match list.get(i)? {
        ValueOrContainer::Container(Container::Map(m)) => Some(m),
        _ => None,
    }
}

fn list_of(m: &LoroMap, k: &str) -> Option<LoroMovableList> {
    match m.get(k)? {
        ValueOrContainer::Container(Container::MovableList(l)) => Some(l),
        _ => None,
    }
}

fn read_blocks(list: &LoroMovableList) -> Vec<Block> {
    (0..list.len())
        .filter_map(|i| map_at(list, i))
        .map(|m| read_block(&m))
        .collect()
}

fn read_block(m: &LoroMap) -> Block {
    let tabs = list_of(m, "tabs")
        .map(|l| {
            (0..l.len())
                .filter_map(|i| map_at(&l, i))
                .map(|t| BlockTab {
                    id: get_str(&t, "id").unwrap_or_default(),
                    title: read_text(&t, "title"),
                    children: list_of(&t, "children")
                        .map(|c| read_blocks(&c))
                        .unwrap_or_default(),
                })
                .collect()
        })
        .unwrap_or_default();
    Block {
        id: get_str(m, "id").unwrap_or_default(),
        kind: BlockKind::from_key(&get_str(m, "type").unwrap_or_default()),
        text: read_text(m, "text"),
        checked: get_bool(m, "checked"),
        collapsed: get_bool(m, "collapsed"),
        color: get_str(m, "color"),
        icon: get_str(m, "icon"),
        target: get_str(m, "target"),
        view: get_str(m, "view"),
        children: list_of(m, "children")
            .map(|c| read_blocks(&c))
            .unwrap_or_default(),
        tabs,
    }
}

fn write_block(list: &LoroMovableList, at: usize, b: &Block) -> R<LoroMap> {
    let m = list.insert_container(at.min(list.len()), LoroMap::new())?;
    m.insert("id", b.id.as_str())?;
    m.insert("type", b.kind.key())?;
    // A bookmark keeps the title read from its page (D-171).
    if b.kind.has_text() || (b.kind == BlockKind::Bookmark && !b.text.is_empty()) {
        let t = m.ensure_mergeable_text("text")?;
        if !b.text.is_empty() {
            t.insert(0, &b.text)?;
        }
    }
    if b.checked {
        m.insert("checked", true)?;
    }
    if b.collapsed {
        m.insert("collapsed", true)?;
    }
    for (k, v) in [
        ("color", &b.color),
        ("icon", &b.icon),
        ("target", &b.target),
        ("view", &b.view),
    ] {
        if let Some(v) = v {
            m.insert(k, v.as_str())?;
        }
    }
    if matches!(b.kind, BlockKind::Toggle) || !b.children.is_empty() {
        let c = m.ensure_mergeable_movable_list("children")?;
        for (i, ch) in b.children.iter().enumerate() {
            write_block(&c, i, ch)?;
        }
    }
    if b.kind.has_tabs() {
        let tabs = m.ensure_mergeable_movable_list("tabs")?;
        for (i, tab) in b.tabs.iter().enumerate() {
            let tm = tabs.insert_container(i, LoroMap::new())?;
            tm.insert("id", tab.id.as_str())?;
            tm.ensure_mergeable_text("title")?.insert(0, &tab.title)?;
            let c = tm.ensure_mergeable_movable_list("children")?;
            for (j, ch) in tab.children.iter().enumerate() {
                write_block(&c, j, ch)?;
            }
        }
    }
    Ok(m)
}

/// Finds a block: the list holding it, its index, and its map.
fn find_in(list: &LoroMovableList, id: &str) -> Option<(LoroMovableList, usize, LoroMap)> {
    for i in 0..list.len() {
        let Some(m) = map_at(list, i) else { continue };
        if get_str(&m, "id").as_deref() == Some(id) {
            return Some((list.clone(), i, m));
        }
        if let Some(c) = list_of(&m, "children")
            && let Some(f) = find_in(&c, id)
        {
            return Some(f);
        }
        if let Some(tabs) = list_of(&m, "tabs") {
            for j in 0..tabs.len() {
                if let Some(t) = map_at(&tabs, j)
                    && let Some(c) = list_of(&t, "children")
                    && let Some(f) = find_in(&c, id)
                {
                    return Some(f);
                }
            }
        }
    }
    None
}

/// Finds a tab of a tabs block: its map.
fn find_tab(list: &LoroMovableList, id: &str) -> Option<(LoroMovableList, usize, LoroMap)> {
    for i in 0..list.len() {
        let Some(m) = map_at(list, i) else { continue };
        if let Some(tabs) = list_of(&m, "tabs") {
            for j in 0..tabs.len() {
                let Some(t) = map_at(&tabs, j) else { continue };
                if get_str(&t, "id").as_deref() == Some(id) {
                    return Some((tabs.clone(), j, t));
                }
                if let Some(c) = list_of(&t, "children")
                    && let Some(f) = find_tab(&c, id)
                {
                    return Some(f);
                }
            }
        }
        if let Some(c) = list_of(&m, "children")
            && let Some(f) = find_tab(&c, id)
        {
            return Some(f);
        }
    }
    None
}

/// Everything a page says about itself, read in one go for the tree and the lists.
#[derive(Clone, Debug, PartialEq)]
pub struct Meta {
    pub kind: NodeKind,
    pub title: String,
    /// `emoji:🧰`, `cleis:folder`, or none.
    pub icon: Option<String>,
    pub parent: Option<PageId>,
    pub order: f64,
    pub trashed: Option<i64>,
    pub created: i64,
    pub updated: i64,
    pub author: Option<MemberId>,
    pub editor: Option<MemberId>,
    /// A template (Manage templates).
    pub template: bool,
    /// A table nobody edits by mistake (the lock of mockup Lib-Table).
    pub locked: bool,
    /// A file's description (D-157).
    pub file: Option<FileInfo>,
    /// Protection set here (D-138); `None`: as the folder above.
    pub protection: Option<Protection>,
    /// A media folder (D-159): files and media folders only, as in a file browser.
    pub media: bool,
    /// Shown across the whole width of the window (D-168).
    pub wide: bool,
    /// Mockup 75c: the page's text size, "s" (small) or "l" (large); none: the default.
    pub text_size: Option<String>,
    /// A media folder shown as a list rather than as tiles.
    pub as_list: bool,
    /// How a media folder shows its files (mockup 64j): big tiles, small ones, cards, a list.
    pub folder_view: FolderView,
    /// A table whose rows are projects (10/12/2026, user's request: a switch in the table's
    /// settings, off unless turned on; on for the Projects template): the task form's Project
    /// list, the Tasks block, Billing.
    pub projects: bool,
    /// The date column a table shows in the Calendar (10/12/2026, user's request: a switch in
    /// the table's settings, off unless turned on; on for the Social media planning).
    pub calendar: Option<String>,
}

/// How a media folder shows its files (mockup 64j, 07/12/2026).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FolderView {
    /// Big tiles with their preview (the first view).
    #[default]
    Grid,
    /// Small tiles, many on a line.
    Thumbs,
    /// Small cards: picture or icon, name, size.
    Cards,
    /// Lines with columns.
    List,
}

impl FolderView {
    pub fn word(self) -> &'static str {
        match self {
            FolderView::Grid => "",
            FolderView::Thumbs => "thumbs",
            FolderView::Cards => "cards",
            FolderView::List => "list",
        }
    }
    pub fn of(word: &str) -> Self {
        match word {
            "thumbs" => FolderView::Thumbs,
            "cards" => FolderView::Cards,
            "list" => FolderView::List,
            _ => FolderView::Grid,
        }
    }
}

impl PageDoc {
    /// A new page.
    pub fn new(id: PageId, kind: NodeKind, title: &str, parent: Option<PageId>) -> Self {
        let p = Self {
            id,
            doc: history_doc(),
        };
        let m = p.meta();
        let now = crate::now();
        let _ = m.insert("kind", kind.key());
        if let Ok(t) = m.ensure_mergeable_text("title") {
            let _ = t.insert(0, title);
        }
        let _ = m.insert(
            "parent",
            parent.map(|p| p.to_string()).unwrap_or_default().as_str(),
        );
        let _ = m.insert("created", now);
        let _ = m.insert("updated", now);
        p.doc.commit();
        p
    }

    /// The page's versions, newest first (at most `max`): one per change kept by the document,
    /// a change being every edit made within a minute.
    pub fn versions(&self, max: usize) -> Vec<Version> {
        let mut out = vec![];
        let heads: Vec<loro::ID> = self.doc.oplog_frontiers().iter().collect();
        let _ = self.doc.travel_change_ancestors(&heads, &mut |c| {
            let last = loro::ID::new(c.id.peer, c.id.counter + c.len as i32 - 1);
            out.push(Version {
                at: c.timestamp,
                frontiers: loro::Frontiers::from_id(last),
            });
            if out.len() >= max {
                std::ops::ControlFlow::Break(())
            } else {
                std::ops::ControlFlow::Continue(())
            }
        });
        out.sort_by_key(|v| std::cmp::Reverse(v.at));
        out
    }

    /// The page as it was at a version (read only: a copy).
    pub fn at_version(&self, v: &Version) -> R<PageDoc> {
        Ok(PageDoc {
            id: self.id,
            doc: self.doc.fork_at(&v.frontiers)?,
        })
    }

    /// The page brought back to a version, as a new change on top of the others: nothing is
    /// lost, and another computer merges it as any edit.
    pub fn restore_version(&self, v: &Version) -> R<()> {
        self.doc.revert_to(&v.frontiers)?;
        self.doc.commit();
        Ok(())
    }

    pub fn from_bytes(id: PageId, bytes: &[u8]) -> R<Self> {
        let doc = history_doc();
        doc.import(bytes)?;
        Ok(Self { id, doc })
    }

    /// What the document holds so far, as a number: it changes with every change made or
    /// merged (a shared sync's copies, D-236).
    pub fn stamp(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        self.doc.commit();
        let mut h = std::collections::hash_map::DefaultHasher::new();
        self.doc.oplog_vv().encode().hash(&mut h);
        h.finish()
    }

    /// The whole document (history included, so that copies merge).
    pub fn to_bytes(&self) -> Vec<u8> {
        self.doc.commit();
        self.doc.export(ExportMode::Snapshot).unwrap_or_default()
    }

    /// Takes in another copy of the same page. Returns `(changed here, other copy lacks
    /// something of ours)`: the first redraws, the second saves and sends.
    pub fn merge(&mut self, bytes: &[u8]) -> R<(bool, bool)> {
        let before = self.doc.oplog_vv();
        let theirs = history_doc();
        theirs.import(bytes)?;
        if let Err(e) = self.doc.import(bytes) {
            // D-173: this copy's old history was trimmed and the other holds changes made
            // beside it long ago; when the other copy holds all of this one, it is taken whole
            // (it merged this one's changes itself), else the error goes up.
            let theirs_vv = theirs.oplog_vv();
            let covers = before
                .iter()
                .all(|(peer, n)| theirs_vv.get(peer).is_some_and(|m| m >= n));
            if covers {
                self.doc = theirs;
                return Ok((true, false));
            }
            return Err(e.into());
        }
        let after = self.doc.oplog_vv();
        Ok((after != before, after != theirs.oplog_vv()))
    }

    /// D-313: the page brought back to what a backup of it holds, as a new change on top of the
    /// others (another computer merges it as any edit).
    pub fn back_to(&mut self, backup: &[u8]) -> R<()> {
        let then = history_doc();
        then.import(backup)?;
        self.merge(backup)?;
        self.doc.revert_to(&then.oplog_frontiers())?;
        self.doc.commit();
        Ok(())
    }

    /// D-173: the history older than `keep_secs` (seconds before `now`) dropped, once at least
    /// `min_old` changes are that old: the page as it is stays whole, its versions start there.
    /// Whether the page changed.
    pub fn trim_history(&mut self, now: i64, keep_secs: i64, min_old: usize) -> R<bool> {
        let cutoff = now - keep_secs;
        let heads: Vec<loro::ID> = self.doc.oplog_frontiers().iter().collect();
        let mut old = 0usize;
        let mut cut: Option<(i64, loro::ID)> = None;
        let _ = self.doc.travel_change_ancestors(&heads, &mut |c| {
            if c.timestamp <= cutoff {
                old += 1;
                let last = loro::ID::new(c.id.peer, c.id.counter + c.len as i32 - 1);
                if cut.is_none_or(|(t, _)| c.timestamp > t) {
                    cut = Some((c.timestamp, last));
                }
            }
            std::ops::ControlFlow::Continue(())
        });
        let Some((_, id)) = cut.filter(|_| old >= min_old) else {
            return Ok(false);
        };
        self.doc.commit();
        let bytes = self
            .doc
            .export(loro::ExportMode::shallow_snapshot(
                &loro::Frontiers::from_id(id),
            ))
            .map_err(|e| PageError::Doc(format!("{e:?}")))?;
        let doc = history_doc();
        doc.import(&bytes)?;
        self.doc = doc;
        Ok(true)
    }

    /// Ctrl+Z on this page: the changes made here, typing grouped.
    pub fn undo_manager(&self) -> UndoManager {
        let mut u = UndoManager::new(&self.doc);
        u.set_merge_interval(900);
        u.set_max_undo_steps(200);
        u
    }

    fn meta(&self) -> LoroMap {
        self.doc.get_map("meta")
    }

    fn blocks_list(&self) -> LoroMovableList {
        self.doc.get_movable_list("blocks")
    }

    /// Records who changed the page and when (the "Edited 5 min ago" of the page's bar).
    pub fn touch(&self, by: Option<MemberId>) {
        let m = self.meta();
        let _ = m.insert("updated", crate::now());
        if let Some(by) = by {
            let _ = m.insert("editor", by.to_string().as_str());
        }
        self.doc.commit();
    }

    pub fn meta_info(&self) -> Meta {
        let m = self.meta();
        let member = |k: &str| get_str(&m, k).and_then(|s| s.parse().ok()).map(MemberId);
        Meta {
            kind: NodeKind::from_key(&get_str(&m, "kind").unwrap_or_default()),
            title: read_text(&m, "title"),
            icon: get_str(&m, "icon"),
            parent: get_str(&m, "parent")
                .and_then(|s| s.parse().ok())
                .map(PageId),
            order: get_f64(&m, "order").unwrap_or(0.),
            trashed: get_i64(&m, "trashed"),
            created: get_i64(&m, "created").unwrap_or(0),
            updated: get_i64(&m, "updated").unwrap_or(0),
            author: member("author"),
            editor: member("editor"),
            template: get_bool(&m, "template"),
            locked: get_bool(&m, "locked"),
            file: read_file(&m),
            protection: get_str(&m, "protection").and_then(|k| Protection::from_key(&k)),
            media: get_bool(&m, "media"),
            wide: get_bool(&m, "wide"),
            text_size: get_str(&m, "text_size").filter(|v| v == "s" || v == "l"),
            as_list: get_str(&m, "view").is_some_and(|v| v == "list"),
            folder_view: FolderView::of(get_str(&m, "view").as_deref().unwrap_or_default()),
            projects: get_bool(&m, "projects"),
            calendar: get_str(&m, "calendar"),
        }
    }

    pub fn title(&self) -> String {
        read_text(&self.meta(), "title")
    }
    pub fn kind(&self) -> NodeKind {
        NodeKind::from_key(&get_str(&self.meta(), "kind").unwrap_or_default())
    }

    pub fn set_title(&self, title: &str) -> R<()> {
        let t = text_in(&self.meta(), "title")?;
        t.update(title, UpdateOptions::default())
            .map_err(|e| PageError::Doc(format!("{e:?}")))?;
        self.doc.commit();
        Ok(())
    }

    fn set_meta(&self, k: &str, v: impl Into<LoroValue>) -> R<()> {
        self.meta().insert(k, v)?;
        self.doc.commit();
        Ok(())
    }

    pub fn set_icon(&self, icon: Option<&str>) -> R<()> {
        self.set_meta("icon", icon.unwrap_or(""))
    }
    pub fn set_parent(&self, parent: Option<PageId>) -> R<()> {
        self.set_meta(
            "parent",
            parent.map(|p| p.to_string()).unwrap_or_default().as_str(),
        )
    }
    pub fn set_order(&self, order: f64) -> R<()> {
        self.set_meta("order", order)
    }
    pub fn set_trashed(&self, at: Option<i64>) -> R<()> {
        match at {
            Some(t) => self.set_meta("trashed", t),
            None => self.set_meta("trashed", LoroValue::Null),
        }
    }
    pub fn set_author(&self, by: MemberId) -> R<()> {
        self.set_meta("author", by.to_string().as_str())
    }
    pub fn set_template(&self, on: bool) -> R<()> {
        self.set_meta("template", on)
    }
    /// Mockup 75c: the page's text size ("s", "l"; `None` the default).
    pub fn set_text_size(&self, size: Option<&str>) -> R<()> {
        self.set_meta("text_size", size.unwrap_or(""))
    }
    pub fn set_wide(&self, on: bool) -> R<()> {
        self.set_meta("wide", on)
    }
    pub fn set_locked(&self, on: bool) -> R<()> {
        self.set_meta("locked", on)
    }
    /// Its rows are projects (see [`Meta::projects`]).
    pub fn set_projects(&self, on: bool) -> R<()> {
        self.set_meta("projects", on)
    }
    /// The date column shown in the Calendar, or none (see [`Meta::calendar`]).
    pub fn set_calendar(&self, field: Option<&str>) -> R<()> {
        self.set_meta("calendar", field.unwrap_or(""))
    }
    /// A media folder, or a collection (D-159).
    pub fn set_media(&self, on: bool) -> R<()> {
        self.set_meta("media", on)
    }
    /// A media folder shown as a list, or as tiles.
    pub fn set_as_list(&self, on: bool) -> R<()> {
        self.set_meta("view", if on { "list" } else { "" })
    }
    /// How a media folder shows its files (mockup 64j).
    pub fn set_folder_view(&self, v: FolderView) -> R<()> {
        self.set_meta("view", v.word())
    }

    /// A new file of the Library (D-157).
    pub fn new_file(id: PageId, name: &str, parent: Option<PageId>, info: &FileInfo) -> Self {
        let d = Self::new(id, NodeKind::File, name, parent);
        let _ = d.set_file(info);
        d
    }
    /// The file's description: its content changed (a new version).
    pub fn set_file(&self, info: &FileInfo) -> R<()> {
        let m = self.meta();
        m.insert("file_size", info.size as i64)?;
        m.insert("file_ext", info.ext.as_str())?;
        m.insert("file_hash", info.hash.as_str())?;
        m.insert("file_chunks", i64::from(info.chunks))?;
        self.doc.commit();
        Ok(())
    }
    /// The protection set on this folder or page (`None`: as above).
    pub fn set_protection(&self, p: Option<Protection>) -> R<()> {
        self.set_meta("protection", p.map(|p| p.key()).unwrap_or(""))
    }

    // ---- Blocks ----

    pub fn blocks(&self) -> Vec<Block> {
        read_blocks(&self.blocks_list())
    }

    pub fn block(&self, id: &str) -> Option<Block> {
        find_in(&self.blocks_list(), id).map(|(_, _, m)| read_block(&m))
    }

    /// Adds a block; returns its id.
    pub fn insert(&self, place: Place, block: &Block) -> R<String> {
        let root = self.blocks_list();
        let (list, at) = match &place {
            Place::After(id) => {
                let (l, i, _) = find_in(&root, id).ok_or(PageError::NoBlock)?;
                (l, i + 1)
            }
            Place::Before(id) => {
                let (l, i, _) = find_in(&root, id).ok_or(PageError::NoBlock)?;
                (l, i)
            }
            Place::FirstIn(id) => {
                let (_, _, m) = find_in(&root, id).ok_or(PageError::NoBlock)?;
                (list_in(&m, "children")?, 0)
            }
            Place::LastIn(id) => {
                let (_, _, m) = find_in(&root, id).ok_or(PageError::NoBlock)?;
                let l = list_in(&m, "children")?;
                let n = l.len();
                (l, n)
            }
            Place::InTab(id) => {
                let (_, _, t) = find_tab(&root, id).ok_or(PageError::NoBlock)?;
                let l = list_in(&t, "children")?;
                let n = l.len();
                (l, n)
            }
            Place::End => {
                let n = root.len();
                (root, n)
            }
        };
        write_block(&list, at, block)?;
        self.doc.commit();
        Ok(block.id.clone())
    }

    /// A simple table of `rows` × `cols` empty cells, its first row a header.
    pub fn new_grid(rows: usize, cols: usize) -> Block {
        let mut g = Block::new(BlockKind::Grid, "");
        g.checked = true;
        g.children = (0..rows.max(1))
            .map(|_| {
                Block::new(BlockKind::Row, "").with_children(
                    (0..cols.max(1))
                        .map(|_| Block::new(BlockKind::Text, ""))
                        .collect(),
                )
            })
            .collect();
        g
    }

    /// Adds a row to a simple table, beside `row` (above or below), as wide as the table.
    /// Returns its id.
    pub fn grid_add_row(&self, grid: &str, row: Option<&str>, above: bool) -> R<String> {
        let g = self.block(grid).ok_or(PageError::NoBlock)?;
        let cols = g.children.first().map_or(1, |r| r.children.len().max(1));
        let nr = Block::new(BlockKind::Row, "")
            .with_children((0..cols).map(|_| Block::new(BlockKind::Text, "")).collect());
        let place = match (row, above) {
            (Some(r), true) => Place::Before(r.to_owned()),
            (Some(r), false) => Place::After(r.to_owned()),
            (None, _) => Place::LastIn(grid.to_owned()),
        };
        self.insert(place, &nr)
    }

    /// Adds a column to a simple table at `at` (0: first).
    pub fn grid_add_col(&self, grid: &str, at: usize) -> R<()> {
        let g = self.block(grid).ok_or(PageError::NoBlock)?;
        for r in &g.children {
            let c = Block::new(BlockKind::Text, "");
            let place = match r.children.get(at) {
                Some(x) => Place::Before(x.id.clone()),
                None => Place::LastIn(r.id.clone()),
            };
            self.insert(place, &c)?;
        }
        Ok(())
    }

    /// Takes a column out of a simple table (the last one stays).
    pub fn grid_remove_col(&self, grid: &str, at: usize) -> R<()> {
        let g = self.block(grid).ok_or(PageError::NoBlock)?;
        if g.children.first().is_some_and(|r| r.children.len() <= 1) {
            return Ok(());
        }
        for r in &g.children {
            if let Some(c) = r.children.get(at) {
                self.remove(&c.id)?;
            }
        }
        Ok(())
    }

    /// The block's text as typed (`LoroText::update`: a minimal change, so that what someone
    /// else typed meanwhile stays).
    pub fn set_text(&self, id: &str, text: &str) -> R<()> {
        let (_, _, m) = find_in(&self.blocks_list(), id).ok_or(PageError::NoBlock)?;
        let t = text_in(&m, "text")?;
        if t.to_string() != text {
            t.update(text, UpdateOptions::default())
                .map_err(|e| PageError::Doc(format!("{e:?}")))?;
            self.doc.commit();
        }
        Ok(())
    }

    fn block_map(&self, id: &str) -> R<LoroMap> {
        find_in(&self.blocks_list(), id)
            .map(|(_, _, m)| m)
            .ok_or(PageError::NoBlock)
    }

    pub fn set_kind(&self, id: &str, kind: BlockKind) -> R<()> {
        let m = self.block_map(id)?;
        m.insert("type", kind.key())?;
        if kind.has_text() {
            text_in(&m, "text")?;
        }
        if kind == BlockKind::Toggle {
            list_in(&m, "children")?;
            // A plain toggle: no heading's level left from before (`set_toggle_heading`).
            m.insert("view", "")?;
        }
        if kind == BlockKind::Tabs {
            let tabs = list_in(&m, "tabs")?;
            if tabs.is_empty() {
                for (i, name) in ["Step 1", "Step 2"].iter().enumerate() {
                    let tm = tabs.insert_container(i, LoroMap::new())?;
                    tm.insert("id", new_id().as_str())?;
                    tm.ensure_mergeable_text("title")?.insert(0, name)?;
                    tm.ensure_mergeable_movable_list("children")?;
                }
            }
        }
        // D-171: two columns, a line to write in each.
        if kind == BlockKind::Columns {
            let tabs = list_in(&m, "tabs")?;
            if tabs.is_empty() {
                for i in 0..2 {
                    let tm = tabs.insert_container(i, LoroMap::new())?;
                    tm.insert("id", new_id().as_str())?;
                    tm.ensure_mergeable_text("title")?;
                    let c = tm.ensure_mergeable_movable_list("children")?;
                    write_block(&c, 0, &Block::new(BlockKind::Text, ""))?;
                }
            }
        }
        // D-171: an original synced block starts with a line to write in.
        if kind == BlockKind::Synced && m.get("target").is_none() {
            let c = list_in(&m, "children")?;
            if c.is_empty() {
                write_block(&c, 0, &Block::new(BlockKind::Text, ""))?;
            }
        }
        // A frame turned into something that holds nothing: what was in it comes after it.
        if !(kind.frames()
            || kind.is_list()
            || matches!(
                kind,
                BlockKind::Toggle | BlockKind::Grid | BlockKind::Row | BlockKind::Synced
            ))
            && let Some(c) = list_of(&m, "children")
            && !c.is_empty()
            && let Some((l, i, _)) = find_in(&self.blocks_list(), id)
        {
            let held: Vec<Block> = (0..c.len())
                .filter_map(|k| map_at(&c, k))
                .map(|x| read_block(&x))
                .collect();
            c.delete(0, c.len())?;
            for (k, b) in held.iter().enumerate() {
                write_block(&l, i + 1 + k, b)?;
            }
        }
        self.doc.commit();
        Ok(())
    }

    pub fn set_checked(&self, id: &str, on: bool) -> R<()> {
        self.block_map(id)?.insert("checked", on)?;
        self.doc.commit();
        Ok(())
    }
    pub fn set_collapsed(&self, id: &str, on: bool) -> R<()> {
        self.block_map(id)?.insert("collapsed", on)?;
        self.doc.commit();
        Ok(())
    }
    fn set_block_str(&self, id: &str, k: &str, v: Option<&str>) -> R<()> {
        self.block_map(id)?.insert(k, v.unwrap_or(""))?;
        self.doc.commit();
        Ok(())
    }
    pub fn set_color(&self, id: &str, tone: Option<&str>) -> R<()> {
        self.set_block_str(id, "color", tone)
    }
    pub fn set_block_icon(&self, id: &str, icon: Option<&str>) -> R<()> {
        self.set_block_str(id, "icon", icon)
    }
    pub fn set_target(&self, id: &str, target: Option<&str>) -> R<()> {
        self.set_block_str(id, "target", target)
    }
    /// A toggle heading (10/12/2026): the block a toggle, its text drawn as a heading.
    pub fn set_toggle_heading(&self, id: &str, level: u8) -> R<()> {
        self.set_kind(id, BlockKind::Toggle)?;
        self.set_view(
            id,
            Some(["h1", "h2", "h3"][usize::from(level.clamp(1, 3) - 1)]),
        )
    }
    pub fn set_view(&self, id: &str, view: Option<&str>) -> R<()> {
        self.set_block_str(id, "view", view)
    }

    pub fn remove(&self, id: &str) -> R<()> {
        let (l, i, _) = find_in(&self.blocks_list(), id).ok_or(PageError::NoBlock)?;
        l.delete(i, 1)?;
        self.doc.commit();
        Ok(())
    }

    /// Moves a block one place up or down in its list (Alt+Shift+↑↓).
    pub fn nudge(&self, id: &str, down: bool) -> R<bool> {
        let (l, i, _) = find_in(&self.blocks_list(), id).ok_or(PageError::NoBlock)?;
        let to = if down { i + 1 } else { i.wrapping_sub(1) };
        if to >= l.len() {
            return Ok(false);
        }
        l.mov(i, to)?;
        self.doc.commit();
        Ok(true)
    }

    /// Moves a block next to another (dragged by its handle), into another list if need be.
    pub fn move_to(&self, id: &str, place: Place) -> R<()> {
        if matches!(&place, Place::After(t) | Place::Before(t) if t == id) {
            return Ok(());
        }
        let root = self.blocks_list();
        let (from, i, m) = find_in(&root, id).ok_or(PageError::NoBlock)?;
        // Same list: a real move (keeps concurrent edits of the text).
        if let Place::After(t) | Place::Before(t) = &place
            && let Some((to, j, _)) = find_in(&root, t)
            && to.id() == from.id()
        {
            let after = matches!(place, Place::After(_));
            let mut dest = if after { j + 1 } else { j };
            if dest > i {
                dest -= 1;
            }
            if dest != i {
                from.mov(i, dest.min(from.len() - 1))?;
                self.doc.commit();
            }
            return Ok(());
        }
        // Elsewhere: copied there, then taken away here.
        let b = read_block(&m);
        if Self::contains(&b, &place) {
            return Ok(());
        }
        from.delete(i, 1)?;
        self.doc.commit();
        self.insert(place, &b)?;
        Ok(())
    }

    fn contains(b: &Block, place: &Place) -> bool {
        let target = match place {
            Place::After(t)
            | Place::Before(t)
            | Place::FirstIn(t)
            | Place::LastIn(t)
            | Place::InTab(t) => t,
            Place::End => return false,
        };
        fn walk(b: &Block, t: &str) -> bool {
            b.children.iter().any(|c| c.id == t || walk(c, t))
                || b.tabs
                    .iter()
                    .any(|tab| tab.id == t || tab.children.iter().any(|c| c.id == t || walk(c, t)))
        }
        b.id == *target || walk(b, target)
    }

    /// Puts a block into the toggle just before it (Tab), or out of its toggle (Shift+Tab).
    pub fn indent(&self, id: &str, out: bool) -> R<bool> {
        let root = self.blocks_list();
        let (l, i, m) = find_in(&root, id).ok_or(PageError::NoBlock)?;
        let b = read_block(&m);
        if out {
            // The list's owner: a toggle somewhere above.
            let owner = self.owner_of(&root, &l);
            let Some(owner) = owner else { return Ok(false) };
            l.delete(i, 1)?;
            self.doc.commit();
            self.insert(Place::After(owner), &b)?;
            return Ok(true);
        }
        if i == 0 {
            return Ok(false);
        }
        let Some(prev) = map_at(&l, i - 1) else {
            return Ok(false);
        };
        // Into a toggle, a callout or a quote above, or a list item into the list item above (a sub-list).
        let above = BlockKind::from_key(&get_str(&prev, "type").unwrap_or_default());
        let fits =
            above == BlockKind::Toggle || above.frames() || (above.is_list() && b.kind.is_list());
        if !fits {
            return Ok(false);
        }
        let c = list_in(&prev, "children")?;
        l.delete(i, 1)?;
        write_block(&c, c.len(), &b)?;
        if above == BlockKind::Toggle {
            prev.insert("collapsed", false)?;
        }
        self.doc.commit();
        Ok(true)
    }

    fn owner_of(&self, root: &LoroMovableList, list: &LoroMovableList) -> Option<String> {
        fn walk(l: &LoroMovableList, target: &loro::ContainerID) -> Option<String> {
            for i in 0..l.len() {
                let m = map_at(l, i)?;
                if let Some(c) = list_of(&m, "children") {
                    if &c.id() == target {
                        return get_str(&m, "id");
                    }
                    if let Some(f) = walk(&c, target) {
                        return Some(f);
                    }
                }
            }
            None
        }
        walk(root, &list.id())
    }

    pub fn add_tab(&self, tabs_block: &str, title: &str) -> R<String> {
        let m = self.block_map(tabs_block)?;
        let tabs = list_in(&m, "tabs")?;
        let id = new_id();
        let tm = tabs.insert_container(tabs.len(), LoroMap::new())?;
        tm.insert("id", id.as_str())?;
        tm.ensure_mergeable_text("title")?.insert(0, title)?;
        tm.ensure_mergeable_movable_list("children")?;
        self.doc.commit();
        Ok(id)
    }
    /// D-171: a column added at the right of a columns block, a line to write in; its id.
    pub fn add_column(&self, columns: &str) -> R<String> {
        let m = self.block_map(columns)?;
        let tabs = list_in(&m, "tabs")?;
        let id = new_id();
        let tm = tabs.insert_container(tabs.len(), LoroMap::new())?;
        tm.insert("id", id.as_str())?;
        tm.ensure_mergeable_text("title")?;
        let c = tm.ensure_mergeable_movable_list("children")?;
        write_block(&c, 0, &Block::new(BlockKind::Text, ""))?;
        self.doc.commit();
        Ok(id)
    }

    /// D-171: a column taken away; its blocks go after the columns block. One column left: the
    /// columns give way to its blocks.
    pub fn remove_column(&self, column: &str) -> R<()> {
        let blocks = self.blocks();
        fn holder_of<'a>(blocks: &'a [Block], column: &str) -> Option<&'a Block> {
            blocks.iter().find_map(|b| {
                if b.kind == BlockKind::Columns && b.tabs.iter().any(|t| t.id == column) {
                    return Some(b);
                }
                holder_of(&b.children, column)
                    .or_else(|| b.tabs.iter().find_map(|t| holder_of(&t.children, column)))
            })
        }
        let holder = holder_of(&blocks, column)
            .cloned()
            .ok_or(PageError::NoBlock)?;
        let left: Vec<&BlockTab> = holder.tabs.iter().filter(|t| t.id != column).collect();
        let last = left.len() <= 1;
        // The blocks that leave: those of the column, and of the one left when it is the last.
        let mut leaving: Vec<String> = vec![];
        if last {
            leaving.extend(
                left.iter()
                    .flat_map(|t| t.children.iter().map(|b| b.id.clone())),
            );
        }
        if let Some(t) = holder.tabs.iter().find(|t| t.id == column) {
            leaving.extend(t.children.iter().map(|b| b.id.clone()));
        }
        let empty = |id: &str| {
            holder
                .tabs
                .iter()
                .flat_map(|t| t.children.iter())
                .any(|b| b.id == id && b.kind == BlockKind::Text && b.text.is_empty())
        };
        let mut after = holder.id.clone();
        for id in leaving.iter().filter(|id| !empty(id)) {
            self.move_to(id, Place::After(after.clone()))?;
            after = id.clone();
        }
        if last {
            self.remove(&holder.id)?;
        } else {
            self.remove_tab(column)?;
        }
        self.doc.commit();
        Ok(())
    }

    pub fn rename_tab(&self, tab: &str, title: &str) -> R<()> {
        let (_, _, t) = find_tab(&self.blocks_list(), tab).ok_or(PageError::NoBlock)?;
        text_in(&t, "title")?
            .update(title, UpdateOptions::default())
            .map_err(|e| PageError::Doc(format!("{e:?}")))?;
        self.doc.commit();
        Ok(())
    }
    pub fn remove_tab(&self, tab: &str) -> R<()> {
        let (l, i, _) = find_tab(&self.blocks_list(), tab).ok_or(PageError::NoBlock)?;
        l.delete(i, 1)?;
        self.doc.commit();
        Ok(())
    }

    // ---- Tables ----

    fn ordered<T: for<'de> Deserialize<'de>>(&self, map: &str, order: &str) -> Vec<T> {
        let m = self.doc.get_map(map);
        let o = self.doc.get_movable_list(order);
        let mut seen = std::collections::BTreeSet::new();
        let mut ids: Vec<String> = (0..o.len())
            .filter_map(|i| match o.get(i)? {
                ValueOrContainer::Value(v) => str_of(&v),
                _ => None,
            })
            .filter(|id| seen.insert(id.clone()))
            .collect();
        // Added elsewhere while the order was being changed: at the end.
        let mut extra: Vec<String> = m.keys().map(|k| k.to_string()).collect();
        extra.sort();
        for k in extra {
            if !seen.contains(&k) {
                ids.push(k);
            }
        }
        ids.iter()
            .filter_map(|id| get_str(&m, id))
            .filter_map(|j| serde_json::from_str(&j).ok())
            .collect()
    }

    fn put_ordered<T: Serialize>(&self, map: &str, order: &str, id: &str, v: &T) -> R<()> {
        let m = self.doc.get_map(map);
        let o = self.doc.get_movable_list(order);
        let known = (0..o.len()).any(|i| {
            matches!(o.get(i), Some(ValueOrContainer::Value(v)) if str_of(&v).as_deref() == Some(id))
        });
        if !known {
            o.insert(o.len(), id)?;
        }
        m.insert(
            id,
            serde_json::to_string(v)
                .map_err(|e| PageError::Doc(e.to_string()))?
                .as_str(),
        )?;
        self.doc.commit();
        Ok(())
    }

    fn remove_ordered(&self, map: &str, order: &str, id: &str) -> R<()> {
        let o = self.doc.get_movable_list(order);
        for i in (0..o.len()).rev() {
            if matches!(o.get(i), Some(ValueOrContainer::Value(v)) if str_of(&v).as_deref() == Some(id))
            {
                o.delete(i, 1)?;
            }
        }
        self.doc.get_map(map).delete(id)?;
        self.doc.commit();
        Ok(())
    }

    fn move_ordered(&self, order: &str, id: &str, to: usize) -> R<()> {
        let o = self.doc.get_movable_list(order);
        let at = (0..o.len()).find(|i| {
            matches!(o.get(*i), Some(ValueOrContainer::Value(v)) if str_of(&v).as_deref() == Some(id))
        });
        if let Some(i) = at {
            let to = to.min(o.len().saturating_sub(1));
            if i != to {
                o.mov(i, to)?;
                self.doc.commit();
            }
        }
        Ok(())
    }

    pub fn fields(&self) -> Vec<Field> {
        self.ordered("fields", "field_order")
    }
    pub fn put_field(&self, f: &Field) -> R<()> {
        self.put_ordered("fields", "field_order", &f.id, f)
    }
    pub fn remove_field(&self, id: &str) -> R<()> {
        self.remove_ordered("fields", "field_order", id)
    }
    pub fn move_field(&self, id: &str, to: usize) -> R<()> {
        self.move_ordered("field_order", id, to)
    }

    pub fn views(&self) -> Vec<View> {
        self.ordered("views", "view_order")
    }
    pub fn put_view(&self, v: &View) -> R<()> {
        self.put_ordered("views", "view_order", &v.id, v)
    }
    pub fn remove_view(&self, id: &str) -> R<()> {
        self.remove_ordered("views", "view_order", id)
    }
    pub fn move_view(&self, id: &str, to: usize) -> R<()> {
        self.move_ordered("view_order", id, to)
    }

    /// What a new row's page holds (the template's "Each project page holds").
    pub fn row_blocks(&self) -> Vec<BlockKind> {
        get_str(&self.meta(), "row_blocks")
            .map(|s| s.split(',').map(BlockKind::from_key).collect())
            .unwrap_or_default()
    }
    pub fn set_row_blocks(&self, kinds: &[BlockKind]) -> R<()> {
        let s: Vec<&str> = kinds.iter().map(|k| k.key()).collect();
        self.set_meta("row_blocks", s.join(",").as_str())
    }

    /// The page's comments (D-168), oldest first.
    pub fn comments(&self) -> Vec<Comment> {
        let m = self.doc.get_map("comments");
        let mut v: Vec<Comment> = m
            .keys()
            .filter_map(|k| serde_json::from_str(&get_str(&m, &k)?).ok())
            .collect();
        v.sort_by(|a: &Comment, b: &Comment| (a.at, &a.id).cmp(&(b.at, &b.id)));
        v
    }
    /// A comment written or changed (resolved, its text edited); each is its own key, so two
    /// people commenting at once both keep theirs.
    pub fn put_comment(&self, c: &Comment) -> R<()> {
        self.doc.get_map("comments").insert(
            &c.id,
            serde_json::to_string(c)
                .map_err(|e| PageError::Doc(e.to_string()))?
                .as_str(),
        )?;
        self.doc.commit();
        Ok(())
    }
    pub fn delete_comment(&self, id: &str) -> R<()> {
        self.doc.get_map("comments").delete(id)?;
        self.doc.commit();
        Ok(())
    }

    /// A row's values.
    pub fn cells(&self) -> BTreeMap<String, Cell> {
        let m = self.doc.get_map("cells");
        m.keys()
            .filter_map(|k| {
                let j = get_str(&m, &k)?;
                Some((k.to_string(), serde_json::from_str(&j).ok()?))
            })
            .collect()
    }
    pub fn cell(&self, field: &str) -> Option<Cell> {
        let j = get_str(&self.doc.get_map("cells"), field)?;
        serde_json::from_str(&j).ok()
    }
    pub fn set_cell(&self, field: &str, v: Option<&Cell>) -> R<()> {
        let m = self.doc.get_map("cells");
        match v {
            Some(c) => m.insert(
                field,
                serde_json::to_string(c)
                    .map_err(|e| PageError::Doc(e.to_string()))?
                    .as_str(),
            )?,
            None => m.delete(field)?,
        }
        self.doc.commit();
        Ok(())
    }

    // ---- Copies ----

    /// A copy of the page under a new id (Duplicate, a template used): its content, fields,
    /// views and values, without the history.
    pub fn copy_as(&self, id: PageId, title: &str, parent: Option<PageId>) -> R<PageDoc> {
        let src = self.meta_info();
        let p = PageDoc::new(id, src.kind, title, parent);
        if let Some(i) = &src.icon {
            p.set_icon(Some(i))?;
        }
        if src.locked {
            p.set_locked(true)?;
        }
        if src.media {
            p.set_media(true)?;
        }
        if src.as_list {
            p.set_as_list(true)?;
        }
        let rb = self.row_blocks();
        if !rb.is_empty() {
            p.set_row_blocks(&rb)?;
        }
        let list = p.blocks_list();
        for (i, b) in self.blocks().iter().enumerate() {
            write_block(&list, i, b)?;
        }
        for f in self.fields() {
            p.put_field(&f)?;
        }
        for v in self.views() {
            p.put_view(&v)?;
        }
        for (k, c) in self.cells() {
            p.set_cell(&k, Some(&c))?;
        }
        p.doc.commit();
        Ok(p)
    }
}

/// Ctrl+Z on a page: the changes made on this device, typing grouped (Loro's undo manager;
/// what others wrote is never undone here).
pub struct UndoKeeper {
    undo: UndoManager,
    /// The last change was a step of its own: typing after it starts a new one.
    last_step: bool,
}

/// Typing within this many milliseconds is one step for Ctrl+Z.
const TYPING_MS: i64 = 900;

impl UndoKeeper {
    pub fn new(doc: &PageDoc) -> Self {
        Self {
            undo: doc.undo_manager(),
            last_step: false,
        }
    }
    pub fn undo(&mut self) -> bool {
        self.undo.undo().unwrap_or(false)
    }
    pub fn redo(&mut self) -> bool {
        self.undo.redo().unwrap_or(false)
    }
    /// Steps that Ctrl+Z can take back (one more after each change made a step).
    pub fn steps(&self) -> usize {
        self.undo.undo_count()
    }
    /// A change begins: `step`, one of its own (a block moved, copied, taken away…), never
    /// merged with the typing before or after it; else typing, grouped with the typing just
    /// before (D-155). Every commit until [`Self::end`] is one step.
    pub fn begin(&mut self, step: bool) {
        let merge = if step || self.last_step { 0 } else { TYPING_MS };
        self.undo.set_merge_interval(merge);
        let _ = self.undo.group_start();
        self.last_step = step;
    }
    pub fn end(&mut self) {
        self.undo.group_end();
    }
    /// Typing that follows starts a step of its own (another block typed in, 13/12/2026).
    pub fn cut(&mut self) {
        self.last_step = true;
    }
}

/// The task a task box stands for (`target` of a [`BlockKind::Task`]: `task:<id>`).
pub fn task_target(b: &Block) -> Option<TaskId> {
    b.target
        .as_deref()?
        .strip_prefix("task:")?
        .parse()
        .ok()
        .map(TaskId)
}

/// What a link block points at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Page(PageId),
    Task(TaskId),
    Event(crate::EventId),
    Contact(ContactId),
    /// An item of the vault (its name only shows; D-155).
    Entry(crate::EntryId),
}

impl Target {
    pub fn parse(s: &str) -> Option<Self> {
        let (k, id) = s.split_once(':')?;
        let u: uuid::Uuid = id.parse().ok()?;
        Some(match k {
            "page" => Target::Page(PageId(u)),
            "task" => Target::Task(TaskId(u)),
            "event" => Target::Event(crate::EventId(u)),
            "contact" => Target::Contact(ContactId(u)),
            "entry" => Target::Entry(crate::EntryId(u)),
            _ => return None,
        })
    }
    pub fn key(&self) -> String {
        match self {
            Target::Page(i) => format!("page:{i}"),
            Target::Task(i) => format!("task:{i}"),
            Target::Event(i) => format!("event:{i}"),
            Target::Contact(i) => format!("contact:{i}"),
            Target::Entry(i) => format!("entry:{i}"),
        }
    }
}

/// Position between two neighbours of the tree (pages dragged or added).
pub fn order_between(before: Option<f64>, after: Option<f64>) -> f64 {
    match (before, after) {
        (Some(a), Some(b)) => (a + b) / 2.,
        (Some(a), None) => a + 1.,
        (None, Some(b)) => b - 1.,
        (None, None) => 0.,
    }
}

/// Supplies a row's numbers to a formula field (`[Budget] * 1.2`).
pub struct FormulaRow<'a> {
    pub fields: &'a [Field],
    pub cells: &'a BTreeMap<String, Cell>,
}

impl crate::formula::Row for FormulaRow<'_> {
    fn get(
        &self,
        column: &str,
    ) -> Result<Option<crate::formula::Num>, crate::formula::FormulaError> {
        let f = self
            .fields
            .iter()
            .find(|f| crate::text::fold(&f.name) == crate::text::fold(column))
            .ok_or_else(|| crate::formula::FormulaError::UnknownColumn(column.to_owned()))?;
        Ok(match self.cells.get(&f.id) {
            Some(Cell::Number(n)) => Some(crate::formula::Num::plain(*n)),
            Some(Cell::Money(m)) => Some(crate::formula::Num {
                value: m.cents as f64 / 100.,
                currency: Some(m.currency.clone()),
                per_year: None,
            }),
            Some(Cell::Date(d)) => Some(crate::formula::Num::plain(*d as f64)),
            Some(Cell::Bool(b)) => Some(crate::formula::Num::plain(if *b { 1. } else { 0. })),
            _ => None,
        })
    }
}

#[cfg(test)]
mod rollup_tests {
    use super::*;

    #[test]
    fn rollups() {
        let n = |v: f64| Cell::Number(v);
        let k = FieldKind::Number { decimals: 0 };
        assert_eq!(
            Rollup::Sum.apply(2, &[n(2.), n(1.5)], &k).as_deref(),
            Some("3.5")
        );
        assert_eq!(Rollup::Sum.apply(0, &[], &k), None);
        assert_eq!(Rollup::Count.apply(0, &[], &k).as_deref(), Some("0"));
        assert_eq!(
            Rollup::Average.apply(2, &[n(2.), n(4.)], &k).as_deref(),
            Some("3")
        );
        assert_eq!(
            Rollup::Max.apply(3, &[n(2.), n(9.), n(4.)], &k).as_deref(),
            Some("9")
        );
        let b = FieldKind::Checkbox;
        assert_eq!(
            Rollup::Checked
                .apply(
                    3,
                    &[Cell::Bool(true), Cell::Bool(false), Cell::Bool(true)],
                    &b
                )
                .as_deref(),
            Some("2/3")
        );
        assert_eq!(
            Rollup::Values
                .apply(
                    2,
                    &[Cell::Text("Lobby".into()), Cell::Text("Pool".into())],
                    &FieldKind::Title
                )
                .as_deref(),
            Some("Lobby, Pool")
        );
    }
}

#[cfg(test)]
mod tests {

    #[test]
    fn past_month_views_hide_themselves() {
        let today = crate::work::days(2026, 12, 9);
        let past = View::of_month("Nov", "date", Some((2026, 11)));
        let now = View::of_month("Dec", "date", Some((2026, 12)));
        let year = View::new("This year", ViewKind::Table);
        assert!(past.hidden_on(today));
        assert!(!now.hidden_on(today) && !year.hidden_on(today));
        let mut kept = past.clone();
        kept.kept = true;
        assert!(!kept.hidden_on(today));
        // January: December went by.
        assert!(now.hidden_on(crate::work::days(2027, 1, 2)));
    }

    #[test]
    fn month_and_next_days_filters() {
        use crate::work::days;
        let today = days(2026, 12, 9);
        let kind = FieldKind::Date;
        let next = Filter {
            field: "date".into(),
            op: FilterOp::Next,
            value: "30".into(),
        };
        assert!(next.matches_on(Some(&Cell::Date(today)), &kind, today));
        assert!(next.matches_on(Some(&Cell::Date(days(2027, 1, 8))), &kind, today));
        assert!(!next.matches_on(Some(&Cell::Date(days(2027, 1, 9))), &kind, today));
        assert!(!next.matches_on(Some(&Cell::Date(days(2026, 12, 8))), &kind, today));
        assert!(!next.matches_on(None, &kind, today));
        let v = View::of_month("December 2026", "date", Some((2026, 12)));
        let f = &v.filters[0];
        assert!(f.matches_on(Some(&Cell::Date(days(2026, 12, 31))), &kind, today));
        assert!(!f.matches_on(Some(&Cell::Date(days(2027, 1, 1))), &kind, today));
        assert_eq!(month_of_view(&v), Some((2026, 12)));
        let name = |y: i64, m: u32| format!("{m}/{y}");
        let more = missing_month_views(
            std::slice::from_ref(&v),
            [days(2026, 12, 2), days(2027, 2, 3), days(2027, 2, 9)],
            &name,
        );
        let names: Vec<&str> = more.iter().map(|v| v.name.as_str()).collect();
        assert_eq!(names, ["2/2027"]);
    }
    use super::*;

    #[test]
    fn comments_from_two_copies() {
        let id = PageId::new();
        let mut a = PageDoc::new(id, NodeKind::Page, "Brief", None);
        let b = a.clone();
        a.put_comment(&Comment::new(None, "Shorter intro?"))
            .unwrap();
        let mut c = Comment::new(None, "Logo is final");
        b.put_comment(&c).unwrap();
        a.merge(&b.to_bytes()).unwrap();
        assert_eq!(a.comments().len(), 2);
        c.resolved = true;
        a.put_comment(&c).unwrap();
        assert!(a.comments().iter().any(|x| x.resolved));
        a.delete_comment(&c.id).unwrap();
        assert_eq!(a.comments().len(), 1);
    }

    #[test]
    fn brought_back_to_a_backup() {
        let mut p = PageDoc::new(PageId::new(), NodeKind::Page, "Plan", None);
        p.set_title("Before").unwrap();
        let backup = p.to_bytes();
        let mut other = PageDoc::from_bytes(p.id, &backup).unwrap();
        p.set_title("After").unwrap();
        other.merge(&p.to_bytes()).unwrap();
        p.back_to(&backup).unwrap();
        assert_eq!(p.meta_info().title, "Before");
        other.merge(&p.to_bytes()).unwrap();
        assert_eq!(other.meta_info().title, "Before");
    }

    #[test]
    fn versions_kept_and_restored() {
        let p = PageDoc::new(PageId::new(), NodeKind::Page, "Draft", None);
        // Each edit its own version here (the app merges those a minute apart).
        p.doc.set_change_merge_interval(-1);
        p.set_title("Plan").unwrap();
        p.doc.commit();
        p.set_title("Plan v2").unwrap();
        p.doc.commit();
        let v = p.versions(50);
        assert!(v.len() >= 3, "{}", v.len());
        assert!(v.iter().all(|x| x.at > 0));
        // The version where the title was "Plan": read, then brought back.
        let old = v
            .iter()
            .find(|x| p.at_version(x).unwrap().title() == "Plan")
            .unwrap()
            .clone();
        p.restore_version(&old).unwrap();
        assert_eq!(p.title(), "Plan");
        // The restoring is itself a version: the later one can still come back.
        assert!(p.versions(50).len() > v.len());
    }

    #[test]
    fn two_copies_merge_without_losing_words() {
        let id = PageId::new();
        let a = PageDoc::new(id, NodeKind::Page, "Workflow", None);
        let b1 = a
            .insert(Place::End, &Block::new(BlockKind::Text, "Hello world"))
            .unwrap();
        let mut b = PageDoc::from_bytes(id, &a.to_bytes()).unwrap();
        // Typed apart: one at the start, one at the end; a block added on each side.
        a.set_text(&b1, "Oh Hello world").unwrap();
        b.set_text(&b1, "Hello world!").unwrap();
        a.insert(Place::End, &Block::new(BlockKind::Task, "Check the export"))
            .unwrap();
        b.set_title("Workflows").unwrap();
        let (changed, send) = b.merge(&a.to_bytes()).unwrap();
        assert!(changed && send);
        let blocks = b.blocks();
        assert_eq!(blocks[0].text, "Oh Hello world!");
        assert_eq!(blocks[1].kind, BlockKind::Task);
        assert_eq!(b.title(), "Workflows");
        // Merging again changes nothing.
        let (changed, _) = b.merge(&a.to_bytes()).unwrap();
        assert!(!changed);
        let mut a2 = PageDoc::from_bytes(id, &a.to_bytes()).unwrap();
        let (_, send) = a2.merge(&b.to_bytes()).unwrap();
        assert!(!send, "a now holds all of b");
    }

    /// D-173: old history dropped, the page whole; a copy with all of it merges back into the
    /// trimmed one by being taken whole.
    #[test]
    fn history_trimmed() {
        let mut p = PageDoc::new(PageId::new(), NodeKind::Page, "Notes", None);
        let b = p
            .insert(Place::End, &Block::new(BlockKind::Text, "one"))
            .unwrap();
        for i in 0..5 {
            p.set_text(&b, &format!("one {i}")).unwrap();
        }
        let other = PageDoc::from_bytes(p.id, &p.to_bytes()).unwrap();
        // Everything is "old" an hour from now: trimmed (and only once).
        let later = crate::now() + 3600;
        assert!(p.trim_history(later, 60, 1).unwrap());
        assert_eq!(p.blocks()[0].text, "one 4");
        assert!(
            !p.trim_history(later, 60, 2).unwrap(),
            "nothing old enough left"
        );
        // A full copy with a newer change still merges.
        other.set_text(&b, "from the other").unwrap();
        p.merge(&other.to_bytes()).unwrap();
        assert_eq!(p.blocks()[0].text, "from the other");
    }

    /// D-171: columns side by side (Markdown one after the other), a column taken away, the
    /// last one giving way to its blocks; an equation and a bookmark in Markdown.
    #[test]
    fn markdown_keeps_tabs_names_mentions_and_asks_for_the_rest() {
        let mut tabs = Block::new(BlockKind::Tabs, "");
        tabs.tabs = vec![
            BlockTab {
                id: "a".into(),
                title: "Brief".into(),
                children: vec![Block::new(BlockKind::Text, "Six services")],
            },
            BlockTab {
                id: "b".into(),
                title: "Delivery".into(),
                children: vec![Block::new(BlockKind::Bullet, "Friday")],
            },
        ];
        let mut link = Block::new(BlockKind::Link, "");
        link.target = Some("page:00000000-0000-0000-0000-000000000001".into());
        let blocks = vec![
            Block::new(
                BlockKind::Text,
                "Ask [Camille](cleis:contact:00000000-0000-0000-0000-000000000002) first",
            ),
            tabs,
            link,
            Block::new(BlockKind::Tasks, ""),
        ];
        let md = blocks_markdown_with(&blocks, &|b| match b.kind {
            BlockKind::Link => vec!["→ Site redesign".into()],
            _ => vec![],
        });
        assert_eq!(
            md,
            "Ask Camille first\n**Brief**\nSix services\n**Delivery**\n- Friday\n→ Site redesign"
        );
        assert_eq!(
            plain_mentions("[a](https://x.com) [b](cleis:page:1)"),
            "[a](https://x.com) b"
        );
    }

    #[test]
    fn columns_equation_bookmark() {
        let p = PageDoc::new(PageId::new(), NodeKind::Page, "Notes", None);
        let c = p
            .insert(Place::End, &Block::new(BlockKind::Text, ""))
            .unwrap();
        p.set_kind(&c, BlockKind::Columns).unwrap();
        let cols = p.blocks()[0].tabs.clone();
        assert_eq!(cols.len(), 2);
        assert_eq!(cols[0].children[0].kind, BlockKind::Text);
        p.set_text(&cols[0].children[0].id, "Left").unwrap();
        p.set_text(&cols[1].children[0].id, "Right").unwrap();
        let third = p.add_column(&c).unwrap();
        assert_eq!(p.blocks()[0].tabs.len(), 3);
        assert_eq!(blocks_markdown(&p.blocks()), "Left\nRight\n");
        p.remove_column(&third).unwrap();
        assert_eq!(p.blocks()[0].tabs.len(), 2);
        p.remove_column(&cols[0].id).unwrap();
        let b = p.blocks();
        assert_eq!(b.len(), 2, "{b:?}");
        assert_eq!((b[0].text.as_str(), b[1].text.as_str()), ("Right", "Left"));

        let e = p
            .insert(
                Place::End,
                &Block::new(BlockKind::Equation, "e^{i\\pi}+1=0"),
            )
            .unwrap();
        let mut bm = Block::new(BlockKind::Bookmark, "Example");
        bm.target = Some("https://example-studio.com/".into());
        p.insert(Place::After(e), &bm).unwrap();
        let md = blocks_markdown(&p.blocks());
        assert!(md.contains("$$\ne^{i\\pi}+1=0\n$$"), "{md}");
        assert!(
            md.contains("[Example](https://example-studio.com/)"),
            "{md}"
        );
        let s = p
            .insert(Place::End, &Block::new(BlockKind::Text, ""))
            .unwrap();
        p.set_kind(&s, BlockKind::Synced).unwrap();
        assert_eq!(
            p.block(&s).unwrap().children.len(),
            1,
            "an original starts with a line"
        );
    }

    /// 07/12/2026: Tab after Enter in a list makes a sub-list; text does not go under a bullet.
    #[test]
    fn list_items_hold_sub_lists() {
        let p = PageDoc::new(PageId::new(), NodeKind::Page, "Shots", None);
        p.insert(Place::End, &Block::new(BlockKind::Number, "Wide"))
            .unwrap();
        let n = p
            .insert(Place::End, &Block::new(BlockKind::Number, "Close"))
            .unwrap();
        assert!(p.indent(&n, false).unwrap());
        assert_eq!(p.blocks()[0].children[0].text, "Close");
        let b = p
            .insert(Place::End, &Block::new(BlockKind::Bullet, "Gear"))
            .unwrap();
        let x = p
            .insert(Place::End, &Block::new(BlockKind::Text, "Note"))
            .unwrap();
        assert!(
            !p.indent(&x, false).unwrap(),
            "text stays out of a list item"
        );
        assert!(p.indent(&n, true).unwrap());
        assert_eq!(p.blocks()[1].text, "Close");
        assert_eq!(p.blocks()[2].id, b);
    }

    /// 22/12/2026: a callout holds any block; Tab puts the line below in it, turned into text it
    /// leaves what it held after it; written in Markdown in its frame, read back from it.
    #[test]
    fn callout_holds_blocks() {
        let p = PageDoc::new(PageId::new(), NodeKind::Page, "Doc", None);
        let c = p
            .insert(Place::End, &Block::new(BlockKind::Callout, "Note"))
            .unwrap();
        let h = p
            .insert(
                Place::FirstIn(c.clone()),
                &Block::new(BlockKind::H2, "Plan"),
            )
            .unwrap();
        let x = p
            .insert(Place::End, &Block::new(BlockKind::Bullet, "One"))
            .unwrap();
        assert!(p.indent(&x, false).unwrap());
        let b = p.block(&c).unwrap();
        assert_eq!(b.children.len(), 2);
        let md = blocks_markdown(&p.blocks());
        assert_eq!(md, "> 💡 Note\n> ## Plan\n> - One");
        let back = crate::import_notion::pasted_blocks(&md);
        assert_eq!(back.len(), 1);
        assert_eq!(back[0].children[0].kind, BlockKind::H2);
        assert_eq!(back[0].children[1].kind, BlockKind::Bullet);
        p.set_kind(&c, BlockKind::Text).unwrap();
        let ids: Vec<String> = p.blocks().iter().map(|b| b.id.clone()).collect();
        assert_eq!(ids, [c, h, x], "nothing lost");
    }

    /// 10/12/2026: a toggle heading keeps its children, reads as a heading, exports as one;
    /// turned into a plain toggle it loses its level.
    #[test]
    fn toggle_headings() {
        let p = PageDoc::new(PageId::new(), NodeKind::Page, "Notes", None);
        let t = p
            .insert(Place::End, &Block::new(BlockKind::Text, "Setup"))
            .unwrap();
        let x = p
            .insert(Place::End, &Block::new(BlockKind::Text, "Inside"))
            .unwrap();
        p.set_toggle_heading(&t, 2).unwrap();
        assert!(p.indent(&x, false).unwrap());
        let b = &p.blocks()[0];
        assert_eq!((b.kind, b.heading()), (BlockKind::Toggle, Some(2)));
        assert_eq!(b.children[0].text, "Inside");
        assert!(blocks_markdown(&p.blocks()).starts_with("## Setup"));
        p.set_kind(&t, BlockKind::Toggle).unwrap();
        assert_eq!(p.blocks()[0].heading(), None);
    }

    #[test]
    fn toggles_tabs_and_moves() {
        let p = PageDoc::new(PageId::new(), NodeKind::Page, "Colmap", None);
        let t = p
            .insert(Place::End, &Block::new(BlockKind::Toggle, "Steps"))
            .unwrap();
        let x = p
            .insert(Place::End, &Block::new(BlockKind::Text, "Inside"))
            .unwrap();
        assert!(p.indent(&x, false).unwrap());
        assert_eq!(p.blocks()[0].children[0].text, "Inside");
        assert!(p.indent(&x, true).unwrap());
        assert_eq!(p.blocks().len(), 2);
        assert_eq!(p.blocks()[1].id, x);
        let tabs = p
            .insert(Place::End, &Block::new(BlockKind::Text, ""))
            .unwrap();
        p.set_kind(&tabs, BlockKind::Tabs).unwrap();
        let tab = p.blocks()[2].tabs[1].id.clone();
        p.move_to(&x, Place::InTab(tab.clone())).unwrap();
        let b = p.blocks();
        assert_eq!(b.len(), 2);
        assert_eq!(b[1].tabs[1].children[0].text, "Inside");
        p.rename_tab(&tab, "Export").unwrap();
        assert_eq!(p.blocks()[1].tabs[1].title, "Export");
        p.move_to(&x, Place::Before(t.clone())).unwrap();
        assert_eq!(p.blocks()[0].id, x);
        assert!(p.nudge(&x, true).unwrap());
        assert_eq!(p.blocks()[1].id, x);
    }

    #[test]
    fn fields_views_and_cells() {
        let t = PageDoc::new(PageId::new(), NodeKind::Table, "Projects", None);
        let status = Field {
            id: "status".into(),
            name: "Status".into(),
            kind: FieldKind::Choice {
                options: vec![Choice::new("To do", None), Choice::new("Done", Some("ok"))],
            },
            width: None,
        };
        t.put_field(&Field {
            id: TITLE.into(),
            name: "Project".into(),
            kind: FieldKind::Title,
            width: None,
        })
        .unwrap();
        t.put_field(&status).unwrap();
        t.move_field("status", 0).unwrap();
        assert_eq!(t.fields()[0].id, "status");
        let mut v = View::new("By status", ViewKind::Board);
        v.group = Some("status".into());
        t.put_view(&v).unwrap();
        assert_eq!(t.views()[0].group.as_deref(), Some("status"));

        let row = PageDoc::new(PageId::new(), NodeKind::Page, "Site redesign", Some(t.id));
        let FieldKind::Choice { options } = &status.kind else {
            unreachable!()
        };
        row.set_cell("status", Some(&Cell::Choice(options[1].id.clone())))
            .unwrap();
        let f = Filter {
            field: "status".into(),
            op: FilterOp::Is,
            value: options[1].id.clone(),
        };
        assert!(f.matches(row.cell("status").as_ref(), &status.kind));
        assert_eq!(
            Cell::parse(&status.kind, "done").unwrap(),
            Some(Cell::Choice(options[1].id.clone()))
        );
        let copy = t.copy_as(PageId::new(), "Projects 2", None).unwrap();
        assert_eq!(copy.fields().len(), 2);
        assert_eq!(copy.views().len(), 1);
    }
}

#[cfg(test)]
mod number_tests {
    use super::*;

    fn field(id: &str, name: &str, kind: FieldKind) -> Field {
        Field {
            id: id.into(),
            name: name.into(),
            kind,
            width: None,
        }
    }

    #[test]
    fn project_numbers_found_by_their_names() {
        let named = |name: &str| {
            let fields = vec![
                field(TITLE, "Projet", FieldKind::Text),
                field("f1", "Client", FieldKind::Text),
                field("f2", name, FieldKind::Number { decimals: 0 }),
            ];
            number_field(&fields).map(|f| f.id.clone())
        };
        for n in [
            "Numéro de dossier",
            "N° de dossier",
            "N° dossier",
            "Numéro de projet",
            "No. projet",
            "Project number",
            "File number",
            "Job no.",
            "Project #",
        ] {
            assert_eq!(named(n).as_deref(), Some("f2"), "{n}");
        }
        for n in [
            "Numéro de téléphone",
            "Budget",
            "Dossier",
            "Number of pages",
        ] {
            assert_eq!(named(n), None, "{n}");
        }
        // The template's own `no` comes first.
        let fields = vec![
            field("f2", "Numéro de dossier", FieldKind::Text),
            field("no", "No.", FieldKind::Number { decimals: 0 }),
        ];
        assert_eq!(number_field(&fields).unwrap().id, "no");
        let mut cells = std::collections::BTreeMap::new();
        cells.insert("no".to_owned(), Cell::Number(2412.));
        assert_eq!(number_in(&fields, &cells), "2412");
        let fields = vec![field("f2", "Numéro de dossier", FieldKind::Text)];
        let mut cells = std::collections::BTreeMap::new();
        cells.insert("f2".to_owned(), Cell::Text(" 24-031 ".into()));
        assert_eq!(number_in(&fields, &cells), "24-031");
    }
}
