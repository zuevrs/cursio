//! The tree lens (`OutputLens::Tree`): what `cargo tree`, `npm why`, `pnpm why` and `bun why` printed, read as the tree it is, so that a
//! branch of it can be closed and opened again. It reads the TEXT of the block and nothing else: no program is run again, nothing is
//! asked of the network, and a text that is not shaped like a tree is not made into one (`parse` says `None`, and the window says so).
//!
//! The four programs draw a tree four ways (`├── ` and `└── ` with `│   ` rails, `├─ ` with three-wide rails, plain indentation by two
//! spaces) and none of them says how deep a line is. What is common is that a line belongs under the nearest line above it that begins
//! further to the left: the same rule as the indentation of a list. So a line is read as the column where its text, or its branch mark,
//! begins, and the depth is how many of the columns still open are to the left of it.

use std::collections::HashSet;

/// The most lines that are read as a tree. A block of more is not read at all: a lens that reads a flood costs as much as the flood did.
pub const MOST_NODES: usize = 20_000;

/// The most bytes of text that are read.
pub const MOST_BYTES: usize = 4 << 20;

/// A tree of fewer lines than this starts open all through. A larger one starts with its first two levels open, which is what a person
/// has come to see (the roots and what they ask for) and what a tree of thousands of lines can be taken in by.
pub const OPEN_ALL_UNDER: usize = 60;

/// How many levels are drawn each with its own indent: a tree that is a thousand levels deep does not push its words out of the pane.
pub const MOST_INDENT: usize = 24;

/// What the window says when the block is none of the four trees.
pub const NOT_A_TREE: &str = "not a tree I know";

/// The mark that starts a branch, the rail that goes down beside the branches above, and the strokes that may follow a mark before the text.
const BRANCHES: [char; 2] = ['\u{251c}', '\u{2514}'];
const RAIL: char = '\u{2502}';
const STROKES: [char; 4] = ['\u{2500}', '\u{252c}', '\u{2534}', '-'];

/// One line of the tree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Node {
    /// How many lines are above it that it hangs under, one below the other: a root has none.
    pub depth: usize,
    /// What the line says, without the drawing of the branch.
    pub label: String,
    /// The line below it is deeper than it is.
    pub has_children: bool,
}

/// The lines of a block, with how deep each one is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tree {
    pub nodes: Vec<Node>,
}

/// The column where a line begins, and what it says. A branch mark is the start of the line's own text, after the rails of the branches that
/// are above it (`│` and blanks); a line with no mark begins where its first letter does. A line with nothing to say is none.
fn split_line(line: &str) -> Option<(usize, &str)> {
    let line = line.trim_end();
    for (column, (at, c)) in line.char_indices().enumerate() {
        if BRANCHES.contains(&c) {
            let label = line[at + c.len_utf8()..].trim_start_matches(|c: char| STROKES.contains(&c) || c.is_whitespace());
            return (!label.is_empty()).then_some((column + 1, label));
        }
        if !(c.is_whitespace() || c == RAIL) {
            return Some((column, &line[at..]));
        }
    }
    None
}

/// A line that no tree has in it: the legend that `pnpm why` prints above its tree.
fn is_preamble(label: &str) -> bool {
    label.starts_with("Legend:")
}

/// The tree that the text of a block makes, or `None` when it is no tree: fewer than two lines, no line under another, more than
/// `MOST_NODES` lines, or more bytes than `MOST_BYTES`.
pub fn parse(text: &str) -> Option<Tree> {
    if text.len() > MOST_BYTES {
        return None;
    }
    let mut nodes: Vec<Node> = Vec::new();
    // The columns that are still open: the text of each line that may have something under it begins further right than the one before.
    let mut open: Vec<usize> = Vec::new();
    for line in text.lines() {
        let Some((column, label)) = split_line(line) else {
            continue;
        };
        if is_preamble(label) {
            continue;
        }
        while open.last().is_some_and(|&top| top >= column) {
            open.pop();
        }
        if nodes.len() == MOST_NODES {
            return None;
        }
        nodes.push(Node { depth: open.len(), label: label.to_string(), has_children: false });
        open.push(column);
    }
    for at in 1..nodes.len() {
        if nodes[at].depth > nodes[at - 1].depth {
            nodes[at - 1].has_children = true;
        }
    }
    (nodes.len() >= 2 && nodes.iter().any(|node| node.depth > 0)).then_some(Tree { nodes })
}

impl Tree {
    /// The lines that start closed: none for a small tree, and for a large one every line below the roots that has lines under it.
    pub fn closed_at_first(&self) -> HashSet<usize> {
        if self.nodes.len() < OPEN_ALL_UNDER {
            return HashSet::new();
        }
        self.nodes.iter().enumerate().filter(|(_, node)| node.has_children && node.depth >= 1).map(|(at, _)| at).collect()
    }

    /// The lines that are on view when the lines of `closed` are closed: everything but what is under a closed line.
    pub fn visible(&self, closed: &HashSet<usize>) -> Vec<usize> {
        let mut shown = Vec::new();
        // The depth of the closed line whose lines are being passed over.
        let mut under: Option<usize> = None;
        for (at, node) in self.nodes.iter().enumerate() {
            if let Some(depth) = under {
                if node.depth > depth {
                    continue;
                }
                under = None;
            }
            shown.push(at);
            if node.has_children && closed.contains(&at) {
                under = Some(node.depth);
            }
        }
        shown
    }

    /// How many lines are under line `at`, to any depth: what the tests pin the tree's shape by (the window does not need it).
    #[cfg(any(test, test_support))]
    pub fn below(&self, at: usize) -> usize {
        let depth = self.nodes[at].depth;
        self.nodes[at + 1..].iter().take_while(|node| node.depth > depth).count()
    }

    /// The line `at` with its place in the tree and what a press on it does: a triangle that points down while it is open and to the
    /// right while it is closed, and nothing for a line that has none under it. Two blanks go before it for each level.
    pub fn row_text(&self, at: usize, closed: &HashSet<usize>) -> String {
        let node = &self.nodes[at];
        let mark = match (node.has_children, closed.contains(&at)) {
            (false, _) => ' ',
            (true, true) => '\u{25b8}',
            (true, false) => '\u{25be}',
        };
        format!("{}{mark} {}", "  ".repeat(node.depth.min(MOST_INDENT)), node.label)
    }

    /// The lines that are on view, as text, one for each line: the tree as it stands, which is what a script reads.
    pub fn text(&self, closed: &HashSet<usize>) -> String {
        self.visible(closed).into_iter().map(|at| self.row_text(at, closed)).collect::<Vec<_>>().join("\n")
    }
}
