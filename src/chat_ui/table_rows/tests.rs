//! The tests of `with_leading_pipes`. Most of them ask the very parser that the kit's text view reads Markdown with (`markdown` 1.0.0, the
//! `[dev-dependencies]` entry says why it is there), because what a table is, is that parser's word and not this file's: a text is a
//! table when it finds one in it, and the rows it keeps are the rows that are drawn.

use super::*;
use markdown::mdast::Node;
use markdown::{ParseOptions, to_mdast};
use std::time::Instant;

/// The tables that the parser finds in a text, set up as the kit sets it for the text view (GFM, and both math constructs on): the rows
/// of each (the head is one) and the cells of its first row.
fn tables(text: &str) -> Vec<(usize, usize)> {
    let mut options = ParseOptions::gfm();
    options.constructs.math_text = true;
    options.constructs.math_flow = true;
    let tree = to_mdast(text, &options).expect("the parser refuses no text without MDX");
    let mut found = Vec::new();
    find_tables(&tree, &mut found);
    found
}

fn find_tables(node: &Node, found: &mut Vec<(usize, usize)>) {
    if let Node::Table(table) = node {
        let cells = table.children.first().and_then(Node::children).map_or(0, Vec::len);
        found.push((table.children.len(), cells));
    }
    for child in node.children().into_iter().flatten() {
        find_tables(child, found);
    }
}

fn mended(text: &str) -> String {
    with_leading_pipes(text).into_owned()
}

/// A table of three columns and two body rows whose first body row begins with `first`, with pipes at the ends of the rows or not.
fn table_with(first: &str, trailing: bool) -> String {
    let end = if trailing { " |" } else { "" };
    format!("h1 | h2 | h3{end}\n--|--|--{end}\n{first} | b | c{end}\nd | e | f{end}\n")
}

fn is_borrowed(text: &str) -> bool {
    matches!(with_leading_pipes(text), Cow::Borrowed(same) if std::ptr::eq(same, text))
}

/// The beginnings of a row for which the parser drops the rows of a table (it makes a paragraph of them, pipes and all), found with the
/// parser when this was written. The `e`, the `i` and the brace are the places where it tries MDX, which is off, and gives the table up.
const DROPPED: &[&str] = &[
    "**a**", "*a*", "__a__", "_a_", "`a`", "$a", "$$a", "~~a~~", "~~~a", "```a", "#a", "# a", "> a", "- a", "+ a", "1. a", "1) a", "***", "e",
    "i", "{a}", "<div>a</div>", "<!-- a -->",
];

/// Beginnings that the parser keeps a row for, as it has always: the pass adds the pipe to these too, and they stay rows.
const KEPT: &[&str] = &["a", "A", "1", "-a", "(a)", "[a](u)", "\u{42f}", "<b>a</b>", "\\*a", "x"];

#[test]
fn the_parser_drops_the_rows_that_begin_so_and_keeps_the_plain_ones() {
    for first in DROPPED {
        for trailing in [false, true] {
            let raw = tables(&table_with(first, trailing));
            assert!(raw.iter().all(|(rows, _)| *rows < 3), "the parser kept the table of {first:?} (trailing {trailing}): {raw:?}");
        }
    }
    for first in KEPT {
        for trailing in [false, true] {
            assert_eq!(tables(&table_with(first, trailing)), [(3, 3)], "the parser dropped the rows of {first:?} (trailing {trailing})");
        }
    }
}

#[test]
fn a_table_that_begins_so_is_a_table_with_the_pipes() {
    for first in DROPPED.iter().chain(KEPT) {
        for trailing in [false, true] {
            let text = table_with(first, trailing);
            assert_eq!(tables(&mended(&text)), [(3, 3)], "{first:?} (trailing {trailing}) is not a table with the pipes:\n{}", mended(&text));
        }
    }
}

#[test]
fn the_pipe_goes_to_every_row_and_nothing_else_changes() {
    let text = "**a** | b\n--|--\n*c* | d\n";
    assert_eq!(mended(text), "| **a** | b\n| --|--\n| *c* | d\n");
    // The owner's table (a dsh answer): a plain head, rows that begin with bold and end with a pipe, and words that are not English.
    let owner = "Type | What it gives | When |\n--- | --- | --- |\n**Skill** (SKILL.md) | Knowledge for the agent | When the agent writes code |\n\
                 **\u{41f}\u{440}\u{43e}\u{432}\u{435}\u{440}\u{43a}\u{430}** | \u{421}\u{43b}\u{43e}\u{432}\u{430} | \u{422}\u{43e}\u{436}\u{435} |\n";
    let fixed = mended(owner);
    assert!(fixed.lines().all(|line| line.starts_with("| ")), "{fixed}");
    let without: String = fixed.lines().map(|line| format!("{}\n", &line[2..])).collect();
    assert_eq!(without, owner, "nothing but the pipes was added");
    assert_eq!(tables(owner), [(1, 3)], "the raw table lost its body: that is the fault");
    assert_eq!(tables(&fixed), [(3, 3)]);
}

#[test]
fn a_header_that_begins_with_bold_is_a_table_only_with_the_pipe() {
    let text = "**H1** | **H2**\n--|--\n**a** | **b**\n";
    assert_eq!(tables(text), [], "the parser reads a head like this as a paragraph");
    assert_eq!(tables(&mended(text)), [(2, 2)]);
}

#[test]
fn a_head_that_is_a_column_of_numbers_is_a_table_only_with_the_pipe() {
    // `# | Name | Value` is a heading to the parser, and a head to everyone else.
    let text = "# | Name | Value\n--|--|--\n1 | a | b\n2 | c | d\n";
    assert_eq!(tables(text), [], "the parser reads the head as a heading");
    assert_eq!(mended(text), "| # | Name | Value\n| --|--|--\n| 1 | a | b\n| 2 | c | d\n");
    assert_eq!(tables(&mended(text)), [(3, 3)]);
    // The same head of one word, a heading that has a pipe in it, is left to be one when no delimiter row is under it.
    assert!(is_borrowed("# Name | Value\n\ntext\n"));
}

#[test]
fn rows_that_have_their_pipe_are_left_as_they_are() {
    for text in [
        "| *a* | b |\n| --- | --- |\n| *c* | d |\n",
        "|*a* | b\n|--|--\n|*c* | d\n",
        "   | *a* | b |\n   | --- | --- |\n   | *c* | d |\n",
        // The head with its pipe and the rest without: only the rest is given one.
    ] {
        assert!(is_borrowed(text), "{text:?} was changed");
    }
    assert_eq!(mended("| a | b |\n|---|---|\n*c* | d\n"), "| a | b |\n|---|---|\n| *c* | d\n");
    assert_eq!(mended("   a | b\n   --|--\n   *c* | d\n"), "   | a | b\n   | --|--\n   | *c* | d\n");
}

#[test]
fn a_table_at_the_very_start_and_the_very_end() {
    // No line end at the end of the text: the last row is not finished, and it is still a row.
    assert_eq!(mended("a | b\n--|--\n*c* | d"), "| a | b\n| --|--\n| *c* | d");
    assert_eq!(mended("*a* | b\n--|--"), "| *a* | b\n| --|--");
    // A head with no delimiter row yet is no table: it is said still.
    assert!(is_borrowed("*a* | b\n"));
    assert!(is_borrowed("*a* | b"));
    assert!(is_borrowed("*a* | b\n--"));
    assert!(is_borrowed(""));
    assert!(is_borrowed("|"));
    assert!(is_borrowed("\n\n|\n\n"));
}

#[test]
fn a_table_next_to_a_heading_a_list_and_a_paragraph() {
    let text = "# Title\n**a** | b\n--|--\n*c* | d\n- item\n";
    assert_eq!(mended(text), "# Title\n| **a** | b\n| --|--\n| *c* | d\n- item\n");
    let text = "- item\n**a** | b\n--|--\n*c* | d\nWords after.\n";
    assert_eq!(mended(text), "- item\n| **a** | b\n| --|--\n| *c* | d\nWords after.\n");
    let text = "Words before.\n**a** | b\n--|--\n*c* | d\n";
    assert_eq!(mended(text), "Words before.\n| **a** | b\n| --|--\n| *c* | d\n");
}

#[test]
fn two_tables_are_mended_each_for_its_own_columns() {
    let text = "*a* | b\n--|--\n*c* | d\n\nbetween\n\n_e_ | f | g\n--|--|--\n_h_ | i | j\n";
    let fixed = mended(text);
    assert_eq!(fixed, "| *a* | b\n| --|--\n| *c* | d\n\nbetween\n\n| _e_ | f | g\n| --|--|--\n| _h_ | i | j\n");
    assert_eq!(tables(&fixed), [(2, 2), (2, 3)]);
    // Two tables with no blank line between them: the second head is a row of the first until the parser says it is not.
    let touching = mended("*a* | b\n--|--\n*c* | d\n*e* | f | g\n--|--|--\n*h* | i | j\n");
    assert_eq!(touching, "| *a* | b\n| --|--\n| *c* | d\n| *e* | f | g\n| --|--|--\n| *h* | i | j\n");
}

#[test]
fn a_blank_line_ends_a_table_and_what_follows_it_is_not_a_row() {
    let text = "*a* | b\n--|--\n*c* | d\n\n*e* | f\n";
    assert_eq!(mended(text), "| *a* | b\n| --|--\n| *c* | d\n\n*e* | f\n");
    // A line of spaces and tabs is blank too.
    assert_eq!(mended("*a* | b\n--|--\n*c* | d\n \t \n*e* | f\n"), "| *a* | b\n| --|--\n| *c* | d\n \t \n*e* | f\n");
}

#[test]
fn a_line_that_is_not_a_row_ends_the_table() {
    // A line with no pipe, a heading and a fence, code, a block of HTML, and a list item, a quotation or a heading that has not the cells of
    // the table (the parser ends the table at each of them, and what has a pipe in its words is more likely what it is than a row).
    for after in [
        "Note: all of it.",
        "**Note**: all of it.",
        "# Heading",
        "```",
        "    code | x",
        "<div>",
        "- item | x | y",
        "> quote | x | y",
        "1. one | x | y",
        "## a | b | c",
        "~~~ | x | y",
    ] {
        let text = format!("*a* | b\n--|--\n*c* | d\n{after}\n");
        assert_eq!(mended(&text), format!("| *a* | b\n| --|--\n| *c* | d\n{after}\n"), "{after:?}");
    }
}

#[test]
fn a_line_with_a_pipe_goes_on_with_the_table_whatever_its_cells_are() {
    // The rows of a bare table are not always so tidy: a cell too few or too many (a pipe in the words), and the table must not fall apart at
    // the first of them. The parser keeps such a row when it begins with a word, and so does this.
    let text = "*a* | b | c\n--|--|--\n*x* | y\n*p* | q | r | s\n`z` | w | v\n**last** | row | here\n";
    assert_eq!(mended(text), "| *a* | b | c\n| --|--|--\n| *x* | y\n| *p* | q | r | s\n| `z` | w | v\n| **last** | row | here\n");
    assert_eq!(tables(&mended(text)), [(5, 3)]);
    // A list item, a quotation or a heading that has the cells of the table is a row: the rows of the owner's agents begin so.
    let text = "*a* | b\n--|--\n- c | d\n> e | f\n# g | h\n1. i | j\n";
    assert_eq!(mended(text), "| *a* | b\n| --|--\n| - c | d\n| > e | f\n| # g | h\n| 1. i | j\n");
    assert_eq!(tables(&mended(text)), [(5, 2)]);
    // A note under the table with a pipe in it and no blank line between is one more row, as it is when it begins with a plain word.
    assert_eq!(mended("*a* | b\n--|--\n*c* | d\n**Note**: a | b | c\n"), "| *a* | b\n| --|--\n| *c* | d\n| **Note**: a | b | c\n");
    // A line with no pipe ends it, and the rows after that line are rows of nothing.
    assert_eq!(mended("*a* | b\n--|--\n*c* | d\nplain\n*e* | f\n"), "| *a* | b\n| --|--\n| *c* | d\nplain\n*e* | f\n");
}

#[test]
fn a_fence_that_holds_a_table_is_left_alone() {
    for text in [
        "```\n*a* | b\n--|--\n*c* | d\n```\n",
        "~~~md\n*a* | b\n--|--\n*c* | d\n~~~\n",
        "````\n```\n*a* | b\n--|--\n*c* | d\n```\n````\n",
        // A fence that is not closed goes to the end of the text, as it does in the chat.
        "```\n*a* | b\n--|--\n*c* | d\n",
        "   ```text\n*a* | b\n--|--\n*c* | d\n   ```\n",
    ] {
        assert!(is_borrowed(text), "{text:?} was changed");
    }
    // The table after the fence is a table again, and the one before it.
    assert_eq!(mended("```\n*a* | b\n```\n*a* | b\n--|--\n*c* | d\n"), "```\n*a* | b\n```\n| *a* | b\n| --|--\n| *c* | d\n");
    assert_eq!(mended("*a* | b\n--|--\n*c* | d\n```\n*e* | f\n--|--\n```\n"), "| *a* | b\n| --|--\n| *c* | d\n```\n*e* | f\n--|--\n```\n");
    // A line that opens a fence and has the cells of the table is a row (that is what the owner's agents write: a cell that begins with a
    // code span or a tilde), and a fence that has none ends the table.
    assert_eq!(mended("*a* | b\n--|--\n```x | y\n*e* | f\n```\n"), "| *a* | b\n| --|--\n| ```x | y\n| *e* | f\n```\n");
    assert_eq!(mended("*a* | b\n--|--\n*c* | d\n```x\n*e* | f\n```\n"), "| *a* | b\n| --|--\n| *c* | d\n```x\n*e* | f\n```\n");
}

#[test]
fn prose_with_a_pipe_and_no_delimiter_row_is_the_same_text() {
    for text in [
        "Use a | b to choose.\nAnd go on.\n",
        "a | b\nc | d\ne | f\n",
        "*a* | b\n---\n*c* | d\n",
        "*a* | b\n- | -\n*c* | d\n",
        "*a* | b\n:\n*c* | d\n",
        "*a* | b\n| |\n*c* | d\n",
        "*a* | b\n--|\n*c* | d\n",
        "a | b | c\n--|--\n*c* | d\n",
        "*a* | b\n--|-- x\n",
        "+-----+-----+\n| a   | b   |\n+-----+-----+\n",
        "echo hi | cat\n---\n",
        "|\n--|--\n",
        "|--|--|\n",
    ] {
        assert!(is_borrowed(text), "{text:?} was changed: {}", mended(text));
    }
}

#[test]
fn a_head_that_is_a_list_item_or_a_quotation_is_not_a_head() {
    for text in ["- a | b\n--|--\n- c | d\n", "> a | b\n--|--\n> c | d\n", "1. a | b\n--|--\n", "* a | b\n--|--\n", "+ a | b\n--|--\n"] {
        assert!(is_borrowed(text), "{text:?} was changed");
    }
    // A line that begins with a mark with no blank after it is words: `-a`, `*a*` and `1.5` are not marks.
    assert_eq!(mended("-a | b\n--|--\n-c | d\n"), "| -a | b\n| --|--\n| -c | d\n");
    assert_eq!(mended("1.5 | b\n--|--\n"), "| 1.5 | b\n| --|--\n");
}

#[test]
fn the_alignment_colons_and_the_blanks_of_the_delimiter_row() {
    assert_eq!(mended("*a* | b | c\n:--|:-:|--:\n*d* | e | f\n"), "| *a* | b | c\n| :--|:-:|--:\n| *d* | e | f\n");
    assert_eq!(mended("*a* | b | c\n | :---  |  :---: | ---:\t\n*d* | e | f\n"), "| *a* | b | c\n | :---  |  :---: | ---:\t\n| *d* | e | f\n");
    assert_eq!(mended("*a* | b | c\n:---|:---:|---:|\n*d* | e | f\n"), "| *a* | b | c\n| :---|:---:|---:|\n| *d* | e | f\n");
    // The colons belong at the ends of the dashes and nowhere else.
    for text in ["*a* | b\n:|:\n", "*a* | b\n-:-|--\n", "*a* | b\n--:|:--:-\n", "*a* | b\n- -|--\n"] {
        assert!(is_borrowed(text), "{text:?}");
    }
}

#[test]
fn a_table_of_one_column() {
    assert_eq!(mended("*a* |\n--|\n*b* |\n*c* |\n"), "| *a* |\n| --|\n| *b* |\n| *c* |\n");
    assert_eq!(tables(&mended("*a* |\n--|\n*b* |\n*c* |\n")), [(3, 1)]);
    // The head with a pipe at the start and the rest with none.
    assert_eq!(mended("| *a*\n--|\n*b* |\n"), "| *a*\n| --|\n| *b* |\n");
    // Without any pipe a one-column row is not a row of the table, and a head with none is not a head, but a delimiter row with its
    // pipe and a head of one word is (the parser takes it for a table).
    assert!(is_borrowed("a\n--\nb\n"));
    assert_eq!(mended("a\n|---|\n*b* |\n"), "| a\n|---|\n| *b* |\n");
}

#[test]
fn a_text_with_crlf_keeps_its_line_ends() {
    let text = "*a* | b\r\n--|--\r\n*c* | d\r\n";
    assert_eq!(mended(text), "| *a* | b\r\n| --|--\r\n| *c* | d\r\n");
    assert_eq!(tables(&mended(text)), [(2, 2)]);
    assert_eq!(mended("*a* | b\r\n--|--\r\n*c* | d"), "| *a* | b\r\n| --|--\r\n| *c* | d");
    // A fence with a CRLF holds a table.
    assert!(is_borrowed("```\r\n*a* | b\r\n--|--\r\n*c* | d\r\n```\r\n"));
    // The blank line of a CRLF text ends the table.
    assert_eq!(mended("*a* | b\r\n--|--\r\n*c* | d\r\n\r\n*e* | f\r\n"), "| *a* | b\r\n| --|--\r\n| *c* | d\r\n\r\n*e* | f\r\n");
}

#[test]
fn escaped_pipes_and_the_pipes_in_code_are_cells_as_the_parser_counts_them() {
    // `\|` is not a pipe that splits: three cells here (and the third is `x`), as the parser has it.
    let text = "*a* \\| a | b\n--|--\n*c* \\| c | d\n";
    assert_eq!(mended(text), "| *a* \\| a | b\n| --|--\n| *c* \\| c | d\n");
    assert_eq!(tables(&mended(text)), [(2, 2)]);
    // A backslash before a backslash is one backslash: the pipe after it splits.
    assert_eq!(mended("*a* \\\\| b\n--|--\n*c* \\\\| d\n"), "| *a* \\\\| b\n| --|--\n| *c* \\\\| d\n");
    // The parser splits a cell at a pipe inside a code span too, so a row with one has a cell more: a row all the same, as a row may have more.
    let text = "*a* | b\n--|--\n*c* | `d|e`\n";
    assert_eq!(mended(text), "| *a* | b\n| --|--\n| *c* | `d|e`\n");
    assert_eq!(tables(&mended(text)), [(2, 2)]);
    // Pipes that are escaped inside a code span are the way to have one in it.
    let text = "*a* | b\n--|--\n*c* | `d\\|e`\n";
    assert_eq!(mended(text), "| *a* | b\n| --|--\n| *c* | `d\\|e`\n");
    assert_eq!(tables(&mended(text)), [(2, 2)]);
}

#[test]
fn what_stands_four_spaces_in_or_a_tab_is_code_and_not_a_table() {
    assert!(is_borrowed("    *a* | b\n    --|--\n    *c* | d\n"));
    assert!(is_borrowed("\t*a* | b\n\t--|--\n\t*c* | d\n"));
    assert!(is_borrowed(" \t*a* | b\n --|--\n"));
    // A row that stands in four spaces under a table is code, which ends the table.
    assert_eq!(mended("*a* | b\n--|--\n    *c* | d\n"), "| *a* | b\n| --|--\n    *c* | d\n");
    // A row that stands in less than the head has left what the table was in (a list item): the table is over.
    assert_eq!(mended("  *a* | b\n  --|--\n  *c* | d\n*e* | f\n"), "  | *a* | b\n  | --|--\n  | *c* | d\n*e* | f\n");
    assert_eq!(mended("  *a* | b\n  --|--\n   *c* | d\n"), "  | *a* | b\n  | --|--\n   | *c* | d\n");
}

#[test]
fn a_table_in_an_item_and_in_a_quotation() {
    // In an item that the words stand two spaces under: the pass reads them as three spaces or less.
    let text = "- item\n  *a* | b\n  --|--\n  *c* | d\n";
    assert_eq!(mended(text), "- item\n  | *a* | b\n  | --|--\n  | *c* | d\n");
    // In a quotation the marks come first: the words of the quotation are mended on their own, once `blocks` has cut the marks.
    assert!(is_borrowed("> *a* | b\n> --|--\n> *c* | d\n"));
    assert_eq!(mended("*a* | b\n--|--\n*c* | d"), "| *a* | b\n| --|--\n| *c* | d");
    // What stands in a list item that is four spaces in is left to `blocks`, which cuts the item and mends its words.
    assert!(is_borrowed("- item\n    *a* | b\n    --|--\n    *c* | d\n"));
}

#[test]
fn the_parts_of_an_answer_are_cut_from_the_text_with_the_pipes() {
    use super::super::code_blocks::{Block, Bullet, blocks, capped_lines};
    // A row that begins with a list mark is not cut out of the table as an item: it is a row before `blocks` looks at it.
    assert_eq!(
        blocks("Intro\n\n**a** | b\n--|--\n- c | d\n> e | f\n\nOutro"),
        vec![Block::Prose("Intro\n\n| **a** | b\n| --|--\n| - c | d\n| > e | f\n\nOutro".into())]
    );
    // The same in a quotation, whose marks are cut first, and in an item, whose words stand in a little and are cut with it.
    assert_eq!(blocks("> **a** | b\n> --|--\n> *c* | d\n"), vec![Block::Quote("| **a** | b\n| --|--\n| *c* | d".into())]);
    // A table right under a line of a quotation, or of a heading, is a part of its own once `blocks` has cut those away (the library, given
    // the whole text, would take the lines under the quotation for its lazy words), so the pipes make it a table there, and it is the
    // reason why the property of the parser below is tried on lines that are no quotation, item, heading or fence.
    assert_eq!(
        blocks("> said\n**a** | b\n--|--\n*c* | d\n"),
        vec![Block::Quote("said".into()), Block::Prose("| **a** | b\n| --|--\n| *c* | d".into())]
    );
    assert_eq!(
        blocks("## Heading\n**a** | b\n--|--\n*c* | d\n"),
        vec![Block::Heading(2, "Heading".into()), Block::Prose("| **a** | b\n| --|--\n| *c* | d".into())]
    );
    let item = |text: &str| vec![Block::List(vec![Bullet { depth: 0, marker: "\u{2022}".into(), text: text.into() }])];
    assert_eq!(blocks("- item\n  **a** | b\n  --|--\n  *c* | d\n"), item("item\n| **a** | b\n| --|--\n| *c* | d"));
    assert_eq!(blocks("- item\n    **a** | b\n    --|--\n    *c* | d\n"), item("item\n| **a** | b\n| --|--\n| *c* | d"));
    // A table in a fence is code, and a table that has its pipes is as it was.
    assert_eq!(blocks("```\n*a* | b\n--|--\n```\n"), vec![Block::Code { lang: String::new(), code: "*a* | b\n--|--".into() }]);
    assert_eq!(blocks("| *a* | b |\n|---|---|\n| *c* | d |\n"), vec![Block::Prose("| *a* | b |\n|---|---|\n| *c* | d |".into())]);
    // A thought is read whole, with the lines capped as the answer's are.
    assert_eq!(capped_lines("**a** | b\n--|--\n*c* | d\n"), "| **a** | b\n| --|--\n| *c* | d");
    assert_eq!(capped_lines("no table\nat all"), "no table\nat all");
}

#[test]
fn a_table_that_is_being_said_is_mended_as_far_as_it_is_there() {
    let owner = "Type | What it gives | When |\n--- | --- | --- |\n**Skill** | Knowledge | When code is written |\n**Rule** | Habits | Always |\n";
    let mut rows_before = 0;
    for end in 0..=owner.len() {
        if !owner.is_char_boundary(end) {
            continue;
        }
        let rows: usize = tables(&mended(&owner[..end])).iter().map(|(rows, _)| rows).sum();
        assert!(rows >= rows_before, "the table lost a row at {end}: {:?}", &owner[..end]);
        rows_before = rows;
    }
    assert_eq!(rows_before, 3);
    // The raw text never gets more rows than the mended one does, at any length.
    for end in (0..=owner.len()).filter(|end| owner.is_char_boundary(*end)) {
        let raw: usize = tables(&owner[..end]).iter().map(|(rows, _)| rows).sum();
        let fixed: usize = tables(&mended(&owner[..end])).iter().map(|(rows, _)| rows).sum();
        assert!(fixed >= raw, "at {end}: {raw} rows raw, {fixed} mended");
    }
}

/// Lines that make tables, with the neighbours of one that are not blocks of another kind: prose, a line of code and blank lines.
const TABLE_STOCK: &[&str] = &[
    "a | b", "*a* | b", "**a** | **b**", "--|--", "| --- | --- |", ":-:|--:", "| a | b |", "x | y | z", "", "text with no pipe", "    a | b", "  *c* | d",
    "$ x | y", "\\| a", "`a|b` | c", "_u_ | v", "| | |", "-|-", "e | f", "\t| a | b |", "***", "<div> | x",
];

/// The same and the lines that begin a block in the parser's own way (a quotation, an item, a heading, a fence), which are cut from the
/// text by `blocks` before the library sees it, so that what the library does with a table under one is not what the window does.
const WIDE_STOCK: &[&str] = &[
    "a | b", "*a* | b", "**a** | **b**", "--|--", "| --- | --- |", ":-:|--:", "| a | b |", "x | y | z", "- item", "  - item", "> quote", "# Title", "",
    "text with no pipe", "```", "~~~", "    a | b", "  *c* | d", "1. one", "$ x | y", "\\| a", "`a|b` | c", "_u_ | v", "***", "| | |", "-|-", "e | f",
    "- x | y", "> x | y", "# x | y", "## | z", "~~~ | x", "1) x | y", "<div> | x", "\t| a | b |",
];

/// A text of lines made from a stock by a counter, so that the same run is the same on every machine.
fn random_text(seed: &mut u64, stock: &[&str]) -> String {
    let mut next = || {
        *seed ^= *seed << 13;
        *seed ^= *seed >> 7;
        *seed ^= *seed << 17;
        *seed
    };
    let count = 2 + (next() % 11) as usize;
    let crlf = next() % 5 == 0;
    let mut text = String::new();
    for _ in 0..count {
        text.push_str(stock[(next() % stock.len() as u64) as usize]);
        text.push_str(if crlf { "\r\n" } else { "\n" });
    }
    if next() % 3 == 0 {
        text.truncate(text.trim_end().len());
    }
    text
}

#[test]
fn whatever_the_text_is_the_pass_only_puts_a_pipe_at_the_start_of_a_line_and_does_it_once() {
    let mut seed = 0x9e37_79b9_7f4a_7c15u64;
    let mut changed = 0;
    for _ in 0..4000 {
        let text = random_text(&mut seed, WIDE_STOCK);
        let fixed = mended(&text);
        // Line for line the same, or the same with `| ` after the spaces at its start.
        let (before, after): (Vec<&str>, Vec<&str>) = (text.split('\n').collect(), fixed.split('\n').collect());
        assert_eq!(before.len(), after.len(), "{text:?}");
        for (was, is) in before.iter().zip(&after) {
            let spaces = was.len() - was.trim_start_matches(' ').len();
            assert!(is == was || *is == format!("{}| {}", &was[..spaces], &was[spaces..]), "{was:?} became {is:?} in {text:?}");
        }
        // The same text comes back as it was, byte for byte and with no copy, when no row was given a pipe.
        assert_eq!(is_borrowed(&text), fixed == text, "{text:?}");
        changed += usize::from(fixed != text);
        // A second pass finds nothing to add.
        assert!(is_borrowed(&fixed), "{text:?} gave {fixed:?} and that is not done");
    }
    assert!(changed > 100, "the stock of lines makes tables too rarely to say anything: {changed} of 4000");
}

#[test]
fn what_the_parser_kept_of_a_text_it_keeps_when_the_pipes_are_in() {
    let mut seed = 0x2545_f491_4f6c_dd1du64;
    let mut more = 0;
    for _ in 0..4000 {
        let text = random_text(&mut seed, TABLE_STOCK);
        let fixed = mended(&text);
        let raw: usize = tables(&text).iter().map(|(rows, _)| rows).sum();
        let kept: usize = tables(&fixed).iter().map(|(rows, _)| rows).sum();
        assert!(kept >= raw, "{text:?} had {raw} rows and {fixed:?} has {kept}");
        more += usize::from(kept > raw);
    }
    assert!(more > 100, "the stock of lines mends too rarely to say anything: {more} of 4000");
}

#[test]
fn the_tables_of_the_golden_scenes_and_the_stand_in_agents_come_back_as_they_were() {
    // Every table that the golden pictures and the scripts draw has its outer pipes (the scenes of the golden pictures and the scripts of the e2e suite), so the pass hands
    // the very text back for them, and no picture of a table moves with this change.
    for text in [
        "| a | b |\\n|---|---|\\n| 1 | 2 |\\n",
        "| name | a much longer heading than the others | third column | fourth column | fifth column |\\n|---|---|---|---|---|\\n| one | two | three | four | five |\\n",
        "| path | note |\\n|---|---|\\n| short.rs | short |\\n\\nAfter it.\\n",
        "Before.\\n\\n| a | b |\\n|---|---|\\n| 1 | 2 |\\n",
    ] {
        assert!(is_borrowed(text), "{text:?}");
    }
}

#[test]
fn a_text_that_has_nothing_to_mend_is_given_back_with_no_copy() {
    for text in ["", "no pipe at all", "a | b", "| a | b |\n|---|---|\n| c | d |\n", "a\n\nb\n"] {
        assert!(is_borrowed(text), "{text:?}");
    }
}

#[test]
fn a_long_answer_costs_next_to_nothing_and_never_more_than_its_length() {
    // 100,000 characters of prose with a pipe in each line, and the same with a table of a thousand rows in it, and one made of nothing but
    // pipes: the pass reads a line once, so a text ten times as long takes about ten times as long. The bound is far: it is a test of the
    // shape of the cost, which a pass that looked back (a table head found again and again) would fail by a mile, at opt-level 0 too.
    let prose = "Use a | b to choose, and then go on with it.\n".repeat(2300);
    let table = format!("*a* | b | c\n--|--|--\n{}", "**row** | some words | and more\n".repeat(3000));
    let pipes = "|".repeat(100_000);
    let heads = "*a* | b\n".repeat(12_000);
    for (name, text) in [("prose", &prose), ("table", &table), ("pipes", &pipes), ("heads", &heads)] {
        let began = Instant::now();
        for _ in 0..20 {
            std::hint::black_box(with_leading_pipes(std::hint::black_box(text)));
        }
        let each = began.elapsed() / 20;
        assert!(each < crate::testkit::slack_for(std::time::Duration::from_millis(400)), "{name}: {} bytes took {each:?}", text.len());
    }
}
