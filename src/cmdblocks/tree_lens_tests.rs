//! The tree lens (`tree_lens`): the text of `cargo tree`, `npm why`, `pnpm why` and `bun why` read as the tree it is, which lines are on view when
//! a branch is closed, and what a text that is no tree (or is a flood) does to the reader.

use super::tree_lens::{self, MOST_BYTES, MOST_NODES, Tree, parse};
use std::collections::HashSet;

const CARGO: &str = "\
cursio v0.1.0 (/Users/me/cursio)
├── anyhow v1.0.80
├── serde v1.0.200
│   └── serde_derive v1.0.200 (proc-macro)
│       ├── proc-macro2 v1.0.80
│       │   └── unicode-ident v1.0.12
│       └── quote v1.0.35
│           └── proc-macro2 v1.0.80 (*)
└── tokio v1.37.0
";

const NPM: &str = "\
react@18.2.0
node_modules/react
  react@\"^18.2.0\" from the root project
  peer react@\">=16.8.0\" from react-dom@18.2.0
  node_modules/react-dom
    react-dom@\"^18.2.0\" from the root project
";

const PNPM: &str = "\
Legend: production dependency, optional only, dev only

my-app@1.0.0 /Users/me/app

dependencies:
react 18.2.0
└── react-dom 18.2.0 peer
    └── my-app 1.0.0
";

const BUN: &str = "\
react@18.2.0
  └─ peer react-dom@18.2.0 (requires ^18.2.0)
     └─ my-app@1.0.0 (requires ^18.2.0)
";

fn shape(tree: &Tree) -> Vec<(usize, &str)> {
    tree.nodes.iter().map(|node| (node.depth, node.label.as_str())).collect()
}

fn tree_of(text: &str) -> Tree {
    parse(text).unwrap_or_else(|| panic!("no tree in {text:?}"))
}

#[test]
fn what_cargo_tree_prints_is_the_tree_with_each_line_under_the_one_it_hangs_from() {
    let tree = tree_of(CARGO);
    assert_eq!(
        shape(&tree),
        vec![
            (0, "cursio v0.1.0 (/Users/me/cursio)"),
            (1, "anyhow v1.0.80"),
            (1, "serde v1.0.200"),
            (2, "serde_derive v1.0.200 (proc-macro)"),
            (3, "proc-macro2 v1.0.80"),
            (4, "unicode-ident v1.0.12"),
            (3, "quote v1.0.35"),
            (4, "proc-macro2 v1.0.80 (*)"),
            (1, "tokio v1.37.0"),
        ]
    );
    let parents: Vec<bool> = tree.nodes.iter().map(|node| node.has_children).collect();
    assert_eq!(parents, vec![true, false, true, true, true, false, true, false, false]);
    assert_eq!(tree.below(0), 8);
    assert_eq!(tree.below(2), 5);
    assert_eq!(tree.below(3), 4);
    assert_eq!(tree.below(8), 0, "the last line has nothing under it, and asking is no overrun");
}

#[test]
fn what_npm_why_prints_is_a_tree_of_indentation() {
    let tree = tree_of(NPM);
    assert_eq!(
        shape(&tree),
        vec![
            (0, "react@18.2.0"),
            (0, "node_modules/react"),
            (1, "react@\"^18.2.0\" from the root project"),
            (1, "peer react@\">=16.8.0\" from react-dom@18.2.0"),
            (1, "node_modules/react-dom"),
            (2, "react-dom@\"^18.2.0\" from the root project"),
        ]
    );
    assert!(!tree.nodes[0].has_children, "the line of the version has no line under it: the next begins as far left");
    assert!(tree.nodes[1].has_children && tree.nodes[4].has_children);
}

#[test]
fn what_pnpm_why_prints_is_a_tree_without_its_legend() {
    let tree = tree_of(PNPM);
    assert_eq!(
        shape(&tree),
        vec![
            (0, "my-app@1.0.0 /Users/me/app"),
            (0, "dependencies:"),
            (0, "react 18.2.0"),
            (1, "react-dom 18.2.0 peer"),
            (2, "my-app 1.0.0"),
        ],
        "the legend is the program's, no line of the tree, and the blank lines are no lines"
    );
}

#[test]
fn what_bun_why_prints_is_a_tree_of_short_branches() {
    let tree = tree_of(BUN);
    assert_eq!(
        shape(&tree),
        vec![(0, "react@18.2.0"), (1, "peer react-dom@18.2.0 (requires ^18.2.0)"), (2, "my-app@1.0.0 (requires ^18.2.0)")]
    );
}

#[test]
fn a_text_that_is_no_tree_is_none() {
    for text in [
        "",
        "\n\n",
        "   \n  \n",
        "cursio v0.1.0",
        "error: could not find `Cargo.toml` in `/tmp` or any parent directory\n",
        "npm ERR! code E404\nnpm ERR! 404 Not Found - GET https://registry.npmjs.org/nope\n",
        "one\ntwo\nthree\n",
        "Legend: production dependency, optional only, dev only\n",
        "│\n│\n│\n",
        "├──\n└──\n",
    ] {
        assert_eq!(parse(text), None, "{text:?}");
    }
}

#[test]
fn a_branch_mark_that_is_not_where_a_line_begins_is_text_and_not_a_branch() {
    let tree = tree_of("root\n  child ├── not a branch\n");
    assert_eq!(shape(&tree), vec![(0, "root"), (1, "child ├── not a branch")]);
}

#[test]
fn the_lines_that_are_on_view_are_all_but_what_is_under_a_closed_line() {
    let tree = tree_of(CARGO);
    let closed = |at: &[usize]| at.iter().copied().collect::<HashSet<usize>>();
    assert_eq!(tree.visible(&closed(&[])), vec![0, 1, 2, 3, 4, 5, 6, 7, 8]);
    assert_eq!(tree.visible(&closed(&[2])), vec![0, 1, 2, 8], "serde is closed: its five lines go, and its sibling stays");
    assert_eq!(tree.visible(&closed(&[4])), vec![0, 1, 2, 3, 4, 6, 7, 8], "only what is under proc-macro2");
    assert_eq!(tree.visible(&closed(&[4, 6])), vec![0, 1, 2, 3, 4, 6, 8]);
    assert_eq!(tree.visible(&closed(&[0])), vec![0], "the root closed leaves the root");
    assert_eq!(tree.visible(&closed(&[2, 3, 4])), vec![0, 1, 2, 8], "a line closed under a closed line changes nothing while that one is closed");
    assert_eq!(tree.visible(&closed(&[1, 5, 8])), vec![0, 1, 2, 3, 4, 5, 6, 7, 8], "a line that has none under it has nothing to close");
}

#[test]
fn a_line_is_drawn_with_a_triangle_that_says_what_a_press_does_and_two_blanks_for_each_level() {
    let tree = tree_of(CARGO);
    let none = HashSet::new();
    let closed: HashSet<usize> = [2].into_iter().collect();
    assert_eq!(tree.row_text(0, &none), "\u{25be} cursio v0.1.0 (/Users/me/cursio)");
    assert_eq!(tree.row_text(1, &none), "    anyhow v1.0.80", "a line with nothing under it has a blank where the triangle is");
    assert_eq!(tree.row_text(2, &none), "  \u{25be} serde v1.0.200");
    assert_eq!(tree.row_text(2, &closed), "  \u{25b8} serde v1.0.200");
    assert_eq!(tree.row_text(4, &none), "      \u{25be} proc-macro2 v1.0.80");
    assert_eq!(
        tree.text(&closed),
        "\u{25be} cursio v0.1.0 (/Users/me/cursio)\n    anyhow v1.0.80\n  \u{25b8} serde v1.0.200\n    tokio v1.37.0"
    );
}

/// A tree of `count` roots' children, each with three of its own: `1 + count + 3 * count` lines.
fn wide(count: usize) -> String {
    let mut text = String::from("root v1.0.0\n");
    for dep in 0..count {
        let last = dep + 1 == count;
        text.push_str(&format!("{}── dep{dep} v1.0.0\n", if last { "└" } else { "├" }));
        for sub in 0..3 {
            text.push_str(&format!("{}   {}── sub{dep}-{sub} v1.0.0\n", if last { " " } else { "│" }, if sub == 2 { "└" } else { "├" }));
        }
    }
    text
}

#[test]
fn a_small_tree_starts_open_all_through_and_a_large_one_starts_with_its_first_two_levels_open() {
    let small = tree_of(&wide(5));
    assert_eq!(small.nodes.len(), 21);
    assert!(small.closed_at_first().is_empty());

    let big = tree_of(&wide(20));
    assert_eq!(big.nodes.len(), 81);
    let closed = big.closed_at_first();
    assert_eq!(closed.len(), 20, "each of the twenty lines under the root, which each have lines under them");
    assert!(closed.iter().all(|&at| big.nodes[at].depth == 1 && big.nodes[at].has_children));
    let shown = big.visible(&closed);
    assert_eq!(shown.len(), 21, "the root and the twenty");
    assert_eq!(shown.len(), 1 + 20);

    let edge = tree_of(&wide(14));
    assert_eq!(edge.nodes.len(), tree_lens::OPEN_ALL_UNDER - 3, "{}", edge.nodes.len());
    assert!(edge.closed_at_first().is_empty(), "under the limit");
    let at_limit = tree_of(&wide(15));
    assert_eq!(at_limit.nodes.len(), tree_lens::OPEN_ALL_UNDER + 1);
    assert_eq!(at_limit.closed_at_first().len(), 15);
}

/// The lines of a tree given in preorder as (depth, label), drawn as `cargo tree` draws them: a root, then a mark for each line and the rails of
/// the lines above it that have later lines at their own depth.
fn drawn_as_cargo(tree: &[(usize, String)]) -> String {
    let has_later_sibling = |at: usize| tree[at + 1..].iter().take_while(|line| line.0 >= tree[at].0).any(|line| line.0 == tree[at].0);
    let ancestor = |at: usize, level: usize| (0..at).rev().find(|&before| tree[before].0 == level).expect("an ancestor at each level");
    let mut out = String::new();
    for (at, (depth, label)) in tree.iter().enumerate() {
        if *depth == 0 {
            out.push_str(&format!("{label}\n"));
            continue;
        }
        for level in 1..*depth {
            out.push_str(if has_later_sibling(ancestor(at, level)) { "│   " } else { "    " });
        }
        out.push_str(if has_later_sibling(at) { "├── " } else { "└── " });
        out.push_str(&format!("{label}\n"));
    }
    out
}

fn drawn_as_indentation(tree: &[(usize, String)], by: usize) -> String {
    tree.iter().map(|(depth, label)| format!("{}{label}\n", " ".repeat(depth * by))).collect()
}

/// A tree of `lines` lines that has the shape that `seed` says: every line is at most one level deeper than the one before it.
fn random_tree(seed: u64, lines: usize) -> Vec<(usize, String)> {
    let mut state = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
    let mut next = move |most: usize| {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((state >> 33) as usize) % most
    };
    let mut tree = vec![(0usize, "root v1.0.0".to_string())];
    for at in 1..lines {
        let before = tree[at - 1].0;
        let depth = 1 + next(before + 1);
        tree.push((depth, format!("crate{at} v0.{} (*)", next(50))));
    }
    tree
}

#[test]
fn a_tree_that_is_drawn_either_way_is_read_back_to_the_depths_it_was_drawn_with() {
    for seed in 0..60 {
        let lines = 2 + (seed as usize * 7) % 90;
        let tree = random_tree(seed, lines);
        for (way, text) in [("cargo", drawn_as_cargo(&tree)), ("two blanks", drawn_as_indentation(&tree, 2)), ("four blanks", drawn_as_indentation(&tree, 4))] {
            let read = parse(&text).unwrap_or_else(|| panic!("{way}, seed {seed}: no tree in\n{text}"));
            let read: Vec<(usize, String)> = read.nodes.iter().map(|node| (node.depth, node.label.clone())).collect();
            assert_eq!(read, tree, "{way}, seed {seed}\n{text}");
        }
    }
}

#[test]
fn a_tree_of_more_lines_than_the_lens_reads_is_none_and_a_tree_of_exactly_that_many_is_read() {
    let lines = |count: usize| {
        let mut text = String::from("root\n");
        for at in 1..count {
            text.push_str(&format!("  line {at}\n"));
        }
        text
    };
    let all = parse(&lines(MOST_NODES)).expect("the most that is read");
    assert_eq!(all.nodes.len(), MOST_NODES);
    assert_eq!(parse(&lines(MOST_NODES + 1)), None, "one line more is a flood, and a flood is not read");
}

#[test]
fn a_text_of_more_bytes_than_the_lens_reads_is_none_whatever_it_holds() {
    let mut text = String::from("root\n  child\n");
    text.push_str(&" ".repeat(MOST_BYTES));
    assert!(parse(&text).is_none());
    // The same text under the bound is read, and a line of a megabyte is one line.
    let long = format!("root\n  {}\n", "x".repeat(1 << 20));
    let tree = tree_of(&long);
    assert_eq!(tree.nodes[1].label.len(), 1 << 20);
}

#[test]
fn a_tree_that_goes_fifteen_hundred_levels_down_is_read_and_drawn_with_an_indent_that_stops() {
    let text: String = (0..1_500).map(|depth| format!("{}n{depth}\n", " ".repeat(depth * 2))).collect();
    let tree = tree_of(&text);
    assert_eq!(tree.nodes.len(), 1_500);
    assert_eq!(tree.nodes[1_499].depth, 1_499);
    assert_eq!(tree.below(0), 1_499);
    let row = tree.row_text(1_499, &HashSet::new());
    assert_eq!(row, format!("{}n1499", " ".repeat(tree_lens::MOST_INDENT * 2 + 2)), "the words are not pushed out of the pane");
    let closed: HashSet<usize> = [10].into_iter().collect();
    assert_eq!(tree.visible(&closed).len(), 11);
}

#[test]
fn the_endings_the_blanks_and_the_letters_of_other_scripts_do_not_change_what_is_read() {
    let crlf = CARGO.replace('\n', "\r\n");
    assert_eq!(shape(&tree_of(&crlf)), shape(&tree_of(CARGO)));
    let spaced = CARGO.replace('\n', "   \n");
    assert_eq!(shape(&tree_of(&spaced)), shape(&tree_of(CARGO)), "blanks at the end of a line are nothing");
    let words = tree_of("корень 1.0\n├── зависимость 2.0\n│   └── 依存関係 3.0\n└── 👨‍👩‍👧 4.0\n");
    assert_eq!(shape(&words), vec![(0, "корень 1.0"), (1, "зависимость 2.0"), (2, "依存関係 3.0"), (1, "👨‍👩‍👧 4.0")]);
    // A non-breaking blank before a branch is a blank, and the lines hang as they hang with a plain one.
    let nbsp = tree_of("root\n\u{a0}\u{a0}└── child\n");
    assert_eq!(shape(&nbsp), vec![(0, "root"), (1, "child")]);
}

#[test]
fn the_words_the_window_says_are_the_ones_pinned() {
    assert_eq!(tree_lens::NOT_A_TREE, "not a tree I know");
}
