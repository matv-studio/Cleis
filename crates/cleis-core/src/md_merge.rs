//! D-296: a page's Markdown file changed outside Cleis, merged back into the page.
//!
//! The page's blocks as they are and the file as it was edited are compared block by block
//! (each block of the page read back from its own Markdown, so that what the export cannot
//! carry compares equal). Blocks the editor left alone keep their id and everything else they
//! hold; a text changed in place is set in place; lines added become new blocks after the block
//! before them; a text block removed is removed. A block Markdown cannot show (a file, a table
//! view, columns…) is never removed by an edit outside.

use crate::import_notion::parse_page;
use crate::library::{Block, BlockKind, blocks_markdown_with};

/// One change to make to the page, in order.
#[derive(Clone, Debug, PartialEq)]
pub enum Op {
    Title(String),
    /// A block's kind, text and tick changed in place.
    Set {
        id: String,
        kind: BlockKind,
        text: String,
        checked: bool,
    },
    /// A new block after `after` (`None`: first in the page).
    Insert {
        after: Option<String>,
        block: Block,
    },
    Remove(String),
}

/// The blocks Markdown carries whole: an edit outside may change or remove them.
fn plain(kind: BlockKind) -> bool {
    matches!(
        kind,
        BlockKind::Text
            | BlockKind::H1
            | BlockKind::H2
            | BlockKind::H3
            | BlockKind::Bullet
            | BlockKind::Number
            | BlockKind::Task
            | BlockKind::Quote
            | BlockKind::Code
            | BlockKind::Divider
    )
}

/// What a block compares by.
fn key(b: &Block) -> (BlockKind, String, bool) {
    (b.kind, b.text.trim().to_owned(), b.checked)
}

/// The changes that bring the page (`title`, `blocks`) to `edited` (the Markdown file).
/// `export` gives a block's own Markdown lines, as the file was written.
pub fn plan(
    title: &str,
    blocks: &[Block],
    export: &dyn Fn(&Block) -> Vec<String>,
    edited: &str,
) -> Vec<Op> {
    let (new_title, new_blocks) = parse_page(edited);
    let mut ops = vec![];
    if !new_title.is_empty() && new_title != title {
        ops.push(Op::Title(new_title));
    }
    // Each block of the page as Markdown would bring it back.
    let seen: Vec<Option<(BlockKind, String, bool)>> = blocks
        .iter()
        .map(|b| {
            let md = blocks_markdown_with(std::slice::from_ref(b), export);
            let (_, back) = parse_page(&md);
            match back.as_slice() {
                [one] => Some(key(one)),
                [] if !plain(b.kind) => None,
                _ => Some(key(b)),
            }
        })
        .collect();
    let new_keys: Vec<(BlockKind, String, bool)> = new_blocks.iter().map(key).collect();
    // Longest common sequence of the blocks as seen and the blocks of the file.
    let (n, m) = (blocks.len(), new_blocks.len());
    let mut lcs = vec![vec![0u32; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            lcs[i][j] = if seen[i].as_ref() == Some(&new_keys[j]) {
                lcs[i + 1][j + 1] + 1
            } else {
                lcs[i + 1][j].max(lcs[i][j + 1])
            };
        }
    }
    let (mut i, mut j) = (0, 0);
    let mut last: Option<String> = None;
    // Old blocks and new blocks between two matches, set side by side.
    let mut gone: Vec<usize> = vec![];
    let mut came: Vec<usize> = vec![];
    let flush = |gone: &mut Vec<usize>,
                 came: &mut Vec<usize>,
                 last: &mut Option<String>,
                 ops: &mut Vec<Op>| {
        let mut g = gone.drain(..).filter(|&k| plain(blocks[k].kind)).peekable();
        for &c in came.iter() {
            let nb = &new_blocks[c];
            if let Some(k) = g.next() {
                let b = &blocks[k];
                ops.push(Op::Set {
                    id: b.id.clone(),
                    kind: nb.kind,
                    text: nb.text.clone(),
                    checked: nb.checked,
                });
                *last = Some(b.id.clone());
            } else {
                let mut block = nb.clone();
                block.id = crate::library::new_id();
                ops.push(Op::Insert {
                    after: last.clone(),
                    block: block.clone(),
                });
                *last = Some(block.id);
            }
        }
        for k in g {
            ops.push(Op::Remove(blocks[k].id.clone()));
        }
        came.clear();
    };
    while i < n || j < m {
        if i < n && j < m && seen[i].as_ref() == Some(&new_keys[j]) {
            flush(&mut gone, &mut came, &mut last, &mut ops);
            last = Some(blocks[i].id.clone());
            i += 1;
            j += 1;
        } else if i < n && (j >= m || lcs[i + 1][j] >= lcs[i][j + 1]) {
            if !plain(blocks[i].kind) || seen[i].is_none() {
                // Kept as it is: Markdown cannot have removed it.
                flush(&mut gone, &mut came, &mut last, &mut ops);
                last = Some(blocks[i].id.clone());
            } else {
                gone.push(i);
            }
            i += 1;
        } else {
            came.push(j);
            j += 1;
        }
    }
    flush(&mut gone, &mut came, &mut last, &mut ops);
    ops
}

#[cfg(test)]
mod tests {
    use super::*;

    fn b(kind: BlockKind, text: &str) -> Block {
        Block::new(kind, text)
    }

    fn page() -> Vec<Block> {
        vec![
            b(BlockKind::H2, "Plan"),
            b(BlockKind::Text, "First line"),
            b(BlockKind::Bullet, "One"),
            b(BlockKind::Bullet, "Two"),
            b(BlockKind::File, ""),
            b(BlockKind::Text, "Last line"),
        ]
    }

    fn md(title: &str, blocks: &[Block]) -> String {
        format!("# {title}\n\n{}", blocks_markdown_with(blocks, &|_| vec![]))
    }

    #[test]
    fn nothing_changed_nothing_to_do() {
        let p = page();
        assert_eq!(plan("Notes", &p, &|_| vec![], &md("Notes", &p)), vec![]);
    }

    #[test]
    fn a_line_changed_added_and_removed() {
        let p = page();
        let text = md("Notes", &p)
            .replace("First line", "First line, edited")
            .replace("- Two\n", "- Two\n- Three\n")
            .replace("Last line", "");
        let ops = plan("Notes", &p, &|_| vec![], &text);
        assert!(ops.contains(&Op::Set {
            id: p[1].id.clone(),
            kind: BlockKind::Text,
            text: "First line, edited".into(),
            checked: false
        }));
        assert!(ops.iter().any(|o| match o {
            Op::Insert { block, .. } => block.text == "Three",
            Op::Set { text, .. } => text == "Three",
            _ => false,
        }));
        // The last line became "Three" or went: either way the file block Markdown cannot
        // show stays.
        assert!(!ops.contains(&Op::Remove(p[4].id.clone())));
    }

    #[test]
    fn a_line_removed() {
        let p = vec![
            b(BlockKind::Text, "Keep"),
            b(BlockKind::Text, "Drop"),
            b(BlockKind::File, ""),
        ];
        let text = md("T", &p).replace("Drop", "");
        let ops = plan("T", &p, &|_| vec![], &text);
        assert_eq!(ops, vec![Op::Remove(p[1].id.clone())]);
    }

    #[test]
    fn the_title_follows_the_file() {
        let p = page();
        let ops = plan("Notes", &p, &|_| vec![], &md("Meeting notes", &p));
        assert_eq!(ops, vec![Op::Title("Meeting notes".into())]);
    }

    #[test]
    fn a_task_ticked_outside() {
        let p = vec![b(BlockKind::Task, "Call the client")];
        let text = md("T", &p).replace("[ ]", "[x]");
        let ops = plan("T", &p, &|_| vec![], &text);
        assert_eq!(
            ops,
            vec![Op::Set {
                id: p[0].id.clone(),
                kind: BlockKind::Task,
                text: "Call the client".into(),
                checked: true
            }]
        );
    }
}
