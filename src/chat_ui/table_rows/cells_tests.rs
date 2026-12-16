//! What stands in each cell of a table before the pass and after it. `tests.rs` counts the rows and the columns that the parser finds, and a
//! table whose cells have moved, run together or split has all its rows and columns and is still wrong, so these tests compare the cells.
//! The measure is the very table written the way the parser likes best, with a pipe at both ends of every row: the pass is right when what
//! it gives back reads as that table does, whichever outer pipes the writer left out, and is the writer's text with nothing but pipes added.

use super::*;
use markdown::mdast::Node;
use markdown::{ParseOptions, to_mdast};

/// What the tables of a text hold: the rows of each, and in a row what each cell has in it.
type Cells = Vec<Vec<Vec<String>>>;

/// The parser as the kit's text view sets it up (GFM, and both math constructs on).
fn parse(text: &str) -> Node {
    let mut options = ParseOptions::gfm();
    options.constructs.math_text = true;
    options.constructs.math_flow = true;
    to_mdast(text, &options).expect("the parser refuses no text without MDX")
}

fn without_places(node: &mut Node) {
    node.position_set(None);
    for child in node.children_mut().into_iter().flatten() {
        without_places(child);
    }
}

/// A node as a string that says what it is and what is in it and not where it stands, so that `*a*` and the word `*a*` differ, and the
/// same words in two texts are equal.
fn shown(node: &Node) -> String {
    let inside = |node: &Node| node.children().into_iter().flatten().map(shown).collect::<Vec<_>>().join(" ");
    match node {
        Node::Text(text) => format!("{:?}", text.value),
        Node::InlineCode(code) => format!("code{:?}", code.value),
        Node::InlineMath(math) => format!("math{:?}", math.value),
        Node::Emphasis(_) => format!("em[{}]", inside(node)),
        Node::Strong(_) => format!("strong[{}]", inside(node)),
        Node::Delete(_) => format!("delete[{}]", inside(node)),
        other => {
            let mut bare = other.clone();
            without_places(&mut bare);
            format!("{bare:?}")
        }
    }
}

fn cells(text: &str) -> Cells {
    fn collect(node: &Node, found: &mut Cells) {
        if let Node::Table(table) = node {
            let held = |cell: &Node| cell.children().into_iter().flatten().map(shown).collect::<Vec<_>>().join(" ");
            found.push(table.children.iter().map(|row| row.children().into_iter().flatten().map(held).collect()).collect());
        }
        for child in node.children().into_iter().flatten() {
            collect(child, found);
        }
    }
    let mut found = Vec::new();
    collect(&parse(text), &mut found);
    found
}

/// How many cells each row of each table has: `[[3, 3, 3]]` is one table, a head and two rows, with three cells in each.
fn widths(found: &Cells) -> Vec<Vec<usize>> {
    found.iter().map(|rows| rows.iter().map(Vec::len).collect()).collect()
}

/// How the cells of a row are parted, and what stands at its ends, with the blanks round them that the writer likes.
#[derive(Clone, Copy)]
struct Style {
    between: &'static str,
    start: &'static str,
    end: &'static str,
}

const SPACED: Style = Style { between: " | ", start: "| ", end: " |" };
const TIGHT: Style = Style { between: "|", start: "|", end: "|" };
const TABBED: Style = Style { between: "\t|\t", start: "|\t", end: "\t|" };

/// A pipe at the start of a row and at its end, as the writer left them in or out.
#[derive(Clone, Copy, Debug)]
struct Ends {
    start: bool,
    end: bool,
}

const BOTH: Ends = Ends { start: true, end: true };
const WAYS: [Ends; 4] = [Ends { start: false, end: false }, Ends { start: true, end: false }, Ends { start: false, end: true }, BOTH];

/// A row cannot begin or end with a cell that has nothing in it (or only blanks) unless the pipe is there: ` | b` is a row of one cell.
fn can_be_written(cells: &[&str], ends: Ends) -> bool {
    let has_words = |cell: Option<&&str>| cell.is_some_and(|cell| !cell.trim().is_empty());
    (ends.start || has_words(cells.first())) && (ends.end || has_words(cells.last()))
}

/// The rows (the head, the delimiter row, then the body), each with its own pipes, and `indent` spaces in front.
fn written(rows: &[&[&str]], style: Style, ends: &[Ends], indent: usize) -> String {
    let mut text = String::new();
    for (cells, ends) in rows.iter().zip(ends) {
        let (start, end) = (if ends.start { style.start } else { "" }, if ends.end { style.end } else { "" });
        text.push_str(&format!("{}{start}{}{end}\n", " ".repeat(indent), cells.join(style.between)));
    }
    text
}

/// The pipes of the head, of the delimiter row and of every row of the body.
fn alike(rows: usize, head: Ends, delimiter: Ends, body: Ends) -> Vec<Ends> {
    [head, delimiter].into_iter().chain(std::iter::repeat_n(body, rows.saturating_sub(2))).collect()
}

/// Whether `fixed` is `text` with `| ` put after the spaces at the start of some of its lines, and nothing else changed.
fn only_pipes_added(text: &str, fixed: &str) -> bool {
    let (before, after): (Vec<&str>, Vec<&str>) = (text.split_inclusive('\n').collect(), fixed.split_inclusive('\n').collect());
    before.len() == after.len()
        && before.iter().zip(&after).all(|(was, is)| {
            let room = was.len() - was.trim_start_matches(' ').len();
            is == was || *is == format!("{}| {}", &was[..room], &was[room..])
        })
}

/// What the pass must do to `text`, a table with some outer pipes left out, when `want` is what the parser reads in the same table with all
/// of them in: add pipes and nothing else, and give back a text that has the same cells.
fn is_read_as(text: &str, want: &Cells) {
    let fixed = with_leading_pipes(text);
    assert!(only_pipes_added(text, &fixed), "{text:?} became {fixed:?}, which is more than pipes");
    assert_eq!(&cells(&fixed), want, "{text:?} (mended: {fixed:?}) does not read as the table with all its pipes");
}

fn is_borrowed(text: &str) -> bool {
    matches!(with_leading_pipes(text), Cow::Borrowed(_))
}

/// What a first cell of a row can begin with: words, marks of inline Markdown, the marks of a block (the parser drops a row that begins so
/// when the row has no pipe at its start, or reads it as another block), and the places where it tries MDX.
const FIRSTS: &[&str] = &[
    "plain", "Two words", "2026-12-16", "**bold**", "*em*", "__strong__", "_em_", "`code`", "$x$", "$$x$$", "~~gone~~", "<b>x</b>", "<!-- c -->",
    "[l](u)", "# one", "## two", "> quote", "- item", "+ item", "* item", "1. one", "1) one", "```a", "~~~a", "***", "e", "i", "{a}",
];

const HEAD: [&str; 3] = ["h1", "h2", "h3"];
const ALIGNED: [&str; 3] = [":--", "---", "--:"];

#[test]
fn a_table_reads_as_it_does_with_all_its_pipes_whichever_the_rows_leave_out() {
    for &first in FIRSTS {
        let rows: [&[&str]; 4] = [&HEAD, &ALIGNED, &[first, "b", "c"], &["d", "e", "f"]];
        let want = cells(&written(&rows, SPACED, &[BOTH; 4], 0));
        assert_eq!(widths(&want), [[3, 3, 3]], "the table with all its pipes, with {first:?} in it, is not the table that is meant");
        for head in WAYS {
            for delimiter in WAYS {
                for body in WAYS {
                    is_read_as(&written(&rows, SPACED, &alike(4, head, delimiter, body), 0), &want);
                }
            }
        }
    }
}

#[test]
fn the_same_when_the_cells_are_parted_by_no_blank_or_by_tabs_and_the_table_stands_in_a_little() {
    for first in ["plain", "**bold**", "`code`", "- item", "# one", "1. one", "$x$"] {
        let rows: [&[&str]; 4] = [&HEAD, &ALIGNED, &[first, "b", "c"], &["d", "e", "f"]];
        for style in [SPACED, TIGHT, TABBED] {
            for indent in 0..=3 {
                let want = cells(&written(&rows, style, &[BOTH; 4], indent));
                assert_eq!(widths(&want), [[3, 3, 3]], "{first:?}, indent {indent}");
                for ends in WAYS {
                    // Every row alike, and the one kind of row (the head, the delimiter row, the body) that has its pipes when the rest have not.
                    let ways = [alike(4, ends, ends, ends), alike(4, BOTH, ends, ends), alike(4, ends, BOTH, ends), alike(4, ends, ends, BOTH)];
                    for pipes in ways {
                        is_read_as(&written(&rows, style, &pipes, indent), &want);
                    }
                }
            }
        }
    }
}

#[test]
fn a_head_that_begins_with_a_mark_of_inline_markdown_or_of_a_heading_reads_as_it_does_with_all_its_pipes() {
    for first in ["**H1**", "*H1*", "_H1_", "`H1`", "$h$", "~~H1~~", "# H1", "<b>H1</b>", "e", "{h}"] {
        let head = [first, "h2", "h3"];
        let rows: [&[&str]; 3] = [&head, &ALIGNED, &["a", "b", "c"]];
        let want = cells(&written(&rows, SPACED, &[BOTH; 3], 0));
        assert_eq!(widths(&want), [[3, 3]], "{first:?}");
        for ends in WAYS {
            for delimiter in WAYS {
                is_read_as(&written(&rows, SPACED, &alike(3, ends, delimiter, ends), 0), &want);
            }
        }
    }
}

#[test]
fn a_head_that_begins_a_list_or_a_quotation_is_that_to_the_parser_and_the_text_is_left_as_it_is() {
    for first in ["- h1", "* h1", "+ h1", "1. h1", "1) h1", "> h1"] {
        for ends in [WAYS[0], WAYS[2]] {
            let head = [first, "h2", "h3"];
            let rows: [&[&str]; 3] = [&head, &ALIGNED, &["a", "b", "c"]];
            let text = written(&rows, SPACED, &alike(3, ends, ends, ends), 0);
            assert!(is_borrowed(&text), "{text:?} was changed: {:?}", with_leading_pipes(&text));
        }
    }
}

#[test]
fn a_row_that_begins_a_block_has_the_cells_of_the_table_or_it_is_that_block_and_the_table_is_over() {
    // The table has three cells in a row. A line that begins a list, a quotation, a heading or a fence is the row of a table of three
    // cells when it has three, and is what it begins when it has two or four (that is what the parser does with it).
    for opener in ["- a", "+ a", "* a", "1. a", "1) a", "> a", "# a", "## a", "```a", "~~~a"] {
        let table = "h1 | h2 | h3\n:--|---|--:\nx | y | z\n";
        for (line, is_a_row) in [(format!("{opener} | b | c"), true), (format!("{opener} | b"), false), (format!("{opener} | b | c | d"), false)] {
            let text = format!("{table}{line}\n*e* | f | g\n");
            let fixed = with_leading_pipes(&text);
            let mended = "| h1 | h2 | h3\n| :--|---|--:\n| x | y | z\n";
            if is_a_row {
                assert_eq!(&*fixed, format!("{mended}| {line}\n| *e* | f | g\n"), "{line:?} has the cells of the table");
                assert_eq!(widths(&cells(&fixed)), [[3, 3, 3, 3]], "{line:?} in the table");
            } else {
                assert_eq!(&*fixed, format!("{mended}{line}\n*e* | f | g\n"), "{line:?} has not the cells of the table");
                assert_eq!(widths(&cells(&fixed)), [[3, 3]], "{line:?} ends the table");
            }
        }
    }
}

/// Rows of two cells with a backslash in front of a pipe or of another backslash, as a writer writes them: none begins or ends with a pipe
/// that is not escaped, since that would be an outer pipe.
const ESCAPED: &[&str] = &[
    "x \\| y | z",
    "*x* \\| y | z",
    "x \\\\| z",
    "*x* \\\\| z",
    "x \\\\\\| y | z",
    "x \\\\\\\\| z",
    "\\| x | y",
    "*x* | y \\|",
    "x | \\| y",
    "x \\ | y",
    "\\\\ | y",
    "`x` \\| `y` | z",
];

#[test]
fn escaped_pipes_and_backslashes_keep_every_cell_where_the_writer_put_it() {
    for &inner in ESCAPED {
        // The row as a row of the body, and as the head.
        let as_body: [&[&str]; 4] = [&["h1", "h2"], &["---", "---"], &[inner], &["d", "e"]];
        let as_head: [&[&str]; 3] = [&[inner], &["---", "---"], &["d", "e"]];
        let want = cells(&written(&as_body, SPACED, &[BOTH; 4], 0));
        assert_eq!(want.iter().map(Vec::len).collect::<Vec<_>>(), [3], "{inner:?} in the body is not a row of a table");
        let want_head = cells(&written(&as_head, SPACED, &[BOTH; 3], 0));
        assert_eq!(want_head.iter().map(Vec::len).collect::<Vec<_>>(), [2], "{inner:?} as the head is not the head of a table");
        for head in WAYS {
            for delimiter in WAYS {
                for body in WAYS {
                    is_read_as(&written(&as_body, SPACED, &alike(4, head, delimiter, body), 0), &want);
                }
                is_read_as(&written(&as_head, SPACED, &alike(3, head, delimiter, delimiter), 0), &want_head);
            }
        }
    }
}

/// Rows with the pipes of code spans: the parser parts a cell at a pipe inside a span unless it is escaped, so a row may have a cell more
/// than the head, and a span may be torn across two cells. The writer's text and the text with all its pipes are one table to it all the same.
const CODED: &[&str] = &[
    "`a` | `b`",
    "`a\\|b` | c",
    "`a|b` | c",
    "c | `a|b`",
    "`a | b` | c",
    "``a|b`` | c",
    "`a\\\\|b` | c",
    "*x* | `a\\|b`",
    "`` ` `` | c",
    "`open | c",
    "a` | `b",
    "`$x|y$` | c",
    "*x* | `a|b|c` | d",
];

#[test]
fn pipes_in_code_spans_give_the_same_cells_with_the_outer_pipes_and_without() {
    for &inner in CODED {
        let rows: [&[&str]; 4] = [&["h1", "h2"], &["---", "---"], &[inner], &["d", "e"]];
        let want = cells(&written(&rows, SPACED, &[BOTH; 4], 0));
        assert_eq!(want.iter().map(Vec::len).collect::<Vec<_>>(), [3], "{inner:?} is not a row of a table");
        for head in WAYS {
            for delimiter in WAYS {
                for body in WAYS {
                    is_read_as(&written(&rows, SPACED, &alike(4, head, delimiter, body), 0), &want);
                }
            }
        }
    }
}

/// Words that are not ASCII, and marks that look like what the pass reads and are not (a fullwidth bar and the box-drawing one are no pipes).
const WORDS: &[&str] = &[
    "\u{42f}\u{437}\u{44b}\u{43a}",
    "\u{1f600} ok",
    "\u{1f469}\u{200d}\u{1f469}\u{200d}\u{1f467} family",
    "e\u{301}",
    "\u{4e2d}\u{6587}",
    "\u{5e9}\u{5dc}\u{5d5}\u{5dd}",
    "\u{a0}nbsp",
    "\u{ff5c}",
    "a\u{ff5c}b",
    "\u{2502} box",
    "a\u{200b}b",
    "\u{feff}bom",
    "caf\u{e9} \u{2014} na\u{ef}ve",
];

#[test]
fn words_that_are_not_ascii_stay_in_their_cells_in_the_first_place_the_middle_and_the_last() {
    for &word in WORDS {
        for place in 0..3 {
            let mut body = ["b", "c", "d"];
            body[place] = word;
            let rows: [&[&str]; 4] = [&HEAD, &ALIGNED, &body, &["e", "f", "g"]];
            let want = cells(&written(&rows, SPACED, &[BOTH; 4], 0));
            assert_eq!(widths(&want), [[3, 3, 3]], "{word:?} at {place}");
            for head_ends in WAYS {
                for body_ends in WAYS {
                    is_read_as(&written(&rows, SPACED, &alike(4, head_ends, BOTH, body_ends), 0), &want);
                }
            }
        }
        // And as the first cell of the head, where the parser has the most to say about what a head is.
        let head = [word, "h2", "h3"];
        let rows: [&[&str]; 3] = [&head, &ALIGNED, &["a", "b", "c"]];
        let want = cells(&written(&rows, SPACED, &[BOTH; 3], 0));
        assert_eq!(widths(&want), [[3, 3]], "{word:?} in the head");
        for ends in WAYS {
            is_read_as(&written(&rows, SPACED, &alike(3, ends, ends, ends), 0), &want);
        }
        // A row that opens a block is a row of the table only when it has the cells of the table, and a head that begins with a mark is
        // a head only with the pipe: here every cell is the word, so that each of them has to be counted.
        for (opener, mark) in [("- ", "**"), ("> ", "_"), ("# ", "`"), ("1. ", "*")] {
            let (first, marked) = (format!("{opener}{word}"), format!("{mark}{word}{mark}"));
            let (body, head) = ([first.as_str(), word, word], [marked.as_str(), word, word]);
            let rows: [&[&str]; 4] = [&head, &ALIGNED, &body, &body];
            let want = cells(&written(&rows, SPACED, &[BOTH; 4], 0));
            assert_eq!(widths(&want), [[3, 3, 3]], "{word:?} with {opener:?}");
            for head_ends in WAYS {
                for body_ends in WAYS {
                    is_read_as(&written(&rows, SPACED, &alike(4, head_ends, BOTH, body_ends), 0), &want);
                }
            }
        }
    }
}

#[test]
fn cells_with_nothing_in_them_are_cells_whichever_the_pipes_that_are_left_out() {
    // The last of them begin so that the parser drops the row, or reads it as another block, unless the row has the cells of the table:
    // each of the empty cells has to be counted for that.
    let empties: [&[&str]; 16] = [
        &["", "b", "c"],
        &["a", "", "c"],
        &["a", "b", ""],
        &["", "", ""],
        &["a", "", ""],
        &["", "", "c"],
        &[" ", "b", "c"],
        &["a", "  ", "c"],
        &["**a**", "", "c"],
        &["**a**", "b", ""],
        &["**a**", "", ""],
        &["- a", "", "c"],
        &["- a", "b", ""],
        &["> a", "", ""],
        &["# a", "", "c"],
        &["`a`", "  ", "c"],
    ];
    for style in [SPACED, TIGHT] {
        for empty in empties {
            let rows: [&[&str]; 4] = [&HEAD, &ALIGNED, empty, &["d", "e", "f"]];
            let want = cells(&written(&rows, style, &[BOTH; 4], 0));
            assert_eq!(widths(&want), [[3, 3, 3]], "{empty:?}");
            for head in WAYS {
                for delimiter in WAYS {
                    for body in WAYS {
                        // A row that has a cell with nothing in it at an end needs the pipe of that end to be that row at all.
                        if can_be_written(empty, body) {
                            is_read_as(&written(&rows, style, &alike(4, head, delimiter, body), 0), &want);
                        }
                    }
                }
            }
        }
        // The head too: the same with no word in a cell of it.
        let heads = [
            ["", "h2", "h3"],
            ["h1", "", "h3"],
            ["h1", "h2", ""],
            ["", "", ""],
            ["**h1**", "", "h3"],
            ["**h1**", "h2", ""],
            ["# h1", "", ""],
        ];
        for empty in heads {
            let rows: [&[&str]; 3] = [&empty, &ALIGNED, &["a", "b", "c"]];
            let want = cells(&written(&rows, style, &[BOTH; 3], 0));
            assert_eq!(widths(&want), [[3, 3]], "{empty:?}");
            for head in WAYS.into_iter().filter(|ends| can_be_written(&empty, *ends)) {
                for body in WAYS {
                    is_read_as(&written(&rows, style, &alike(3, head, BOTH, body), 0), &want);
                }
            }
        }
    }
}

#[test]
fn a_table_that_has_all_its_pipes_is_given_back_as_it_was_whatever_is_in_its_cells() {
    for &first in FIRSTS.iter().chain(WORDS).chain(ESCAPED).chain(CODED) {
        for style in [SPACED, TIGHT, TABBED] {
            for indent in 0..=3 {
                let rows: [&[&str]; 4] = [&["h1", "h2", "h3"], &ALIGNED, &[first, "b", "c"], &["d", "e", "f"]];
                let text = written(&rows, style, &[BOTH; 4], indent);
                assert!(is_borrowed(&text), "{text:?} was changed: {:?}", with_leading_pipes(&text));
            }
        }
    }
    // Words that have pipes in them and no table: the very text, and nothing is read in it that the parser does not read.
    for text in [
        "Use a | b to choose.\n",
        "Run `ls | grep x` and then `wc -l`.\n",
        "a | b\n\n--|--\n",
        "| not a table\n| just two lines\n",
        "x \\| y \\| z\n---\n",
        "Option | Meaning\n",
        "\u{42f} | \u{437}\n\u{1f600} | ok\n",
    ] {
        assert!(is_borrowed(text), "{text:?} was changed: {:?}", with_leading_pipes(text));
    }
}

/// Tables as an answer says them, each with the number of the line (from 0) that the delimiter row stands on, and the table written whole,
/// with every pipe, as the parser is to read it (none for a table that is meant to end where the parser would go on).
const SAID: &[(&str, usize, Option<&str>)] = &[
    (
        "Type | What it gives | When |\n--- | --- | --- |\n**Skill** | Knowledge | Code |\n**Rule** | Habits | Always |\n",
        1,
        Some("| Type | What it gives | When |\n| --- | --- | --- |\n| **Skill** | Knowledge | Code |\n| **Rule** | Habits | Always |\n"),
    ),
    (
        "Intro line.\n\n*a* | b\n:--|--:\n_c_ | d\n`e` | f\n\nAfter.\n",
        3,
        Some("Intro line.\n\n| *a* | b |\n| :-- | --: |\n| _c_ | d |\n| `e` | f |\n\nAfter.\n"),
    ),
    (
        "  **a** | b\n  --|--\n  - c | d\n  > e | f\n",
        1,
        Some("  | **a** | b |\n  | --- | --- |\n  | - c | d |\n  | > e | f |\n"),
    ),
    (
        "*a* | b | c\r\n--|--|--\r\n*d* | e | f\r\n",
        1,
        Some("| *a* | b | c |\r\n| --- | --- | --- |\r\n| *d* | e | f |\r\n"),
    ),
    ("# | n | v\n--|--|--\n1 | a | b\n2 | c | d", 1, Some("| # | n | v |\n| --- | --- | --- |\n| 1 | a | b |\n| 2 | c | d |")),
    ("**h** |\n--|\n*r* |\n", 1, Some("| **h** |\n| --- |\n| *r* |\n")),
    ("*a* | b\n--|--\n*c* | d\nplain\n*e* | f\n", 1, None),
    (
        "Words before.\n*a* | b\n--|--\n*c* | d\n",
        2,
        Some("Words before.\n| *a* | b |\n| --- | --- |\n| *c* | d |\n"),
    ),
    (
        "\u{41f}\u{440}\u{438}\u{43c}\u{435}\u{440} | \u{417}\u{43d}\u{430}\u{447}\u{435}\u{43d}\u{438}\u{435}\n--|--\n\
         **\u{43e}\u{434}\u{438}\u{43d}** | \u{434}\u{432}\u{430}\n",
        1,
        Some(
            "| \u{41f}\u{440}\u{438}\u{43c}\u{435}\u{440} | \u{417}\u{43d}\u{430}\u{447}\u{435}\u{43d}\u{438}\u{435} |\n| --- | --- |\n\
             | **\u{43e}\u{434}\u{438}\u{43d}** | \u{434}\u{432}\u{430} |\n",
        ),
    ),
];

#[test]
fn a_table_that_is_being_said_has_each_line_it_has_said_as_it_will_have_it_when_it_is_whole() {
    for (said, delimiter_line, whole) in SAID {
        let full = with_leading_pipes(said).into_owned();
        let full_lines: Vec<&str> = full.split_inclusive('\n').collect();
        let mut had_the_pipe: Vec<bool> = Vec::new();
        for end in (0..=said.len()).filter(|end| said.is_char_boundary(*end)) {
            let so_far = &said[..end];
            let fixed = with_leading_pipes(so_far);
            assert!(only_pipes_added(so_far, &fixed), "{so_far:?} became {fixed:?}, which is more than pipes");
            // A line that is said to its end and has its pipe keeps it as the words come: a pipe is never taken back.
            let complete = so_far.matches('\n').count();
            let has_the_pipe: Vec<bool> =
                so_far.split_inclusive('\n').zip(fixed.split_inclusive('\n')).take(complete).map(|(was, is)| was != is).collect();
            assert!(
                had_the_pipe.iter().zip(&has_the_pipe).all(|(before, now)| !before || *now),
                "a pipe was taken back from a line that was said, at {end} of {said:?}"
            );
            had_the_pipe = has_the_pipe;
            // The head and the delimiter row, once both are said, are what they are, so is each line that comes after them.
            if complete > *delimiter_line {
                let lines: Vec<&str> = fixed.split_inclusive('\n').take(complete).collect();
                assert_eq!(lines, full_lines[..complete], "the lines said of {said:?} at {end}");
            }
        }
        if let Some(whole) = whole {
            assert_eq!(cells(&full), cells(whole), "{said:?} whole does not read as {whole:?}");
            assert!(!cells(&full).is_empty(), "{said:?} is not a table when it is whole");
        }
    }
}

#[test]
fn the_part_of_an_answer_that_is_drawn_as_the_table_has_every_cell_of_it() {
    let rows: [&[&str]; 4] = [&HEAD, &ALIGNED, &["**a**", "b", "`c`"], &["- d", "e", "f"]];
    let want = cells(&written(&rows, SPACED, &[BOTH; 4], 0));
    assert_eq!(widths(&want), [[3, 3, 3]]);
    let around = [
        ("", ""),
        ("Words before.\n\n", ""),
        ("Words before.\n", "\nWords after.\n"),
        ("# Title\n", "\n- item\n"),
        ("", "Words after, with no blank line.\n"),
        ("> quote\n", "\n"),
    ];
    for (before, after) in around {
        for ends in WAYS {
            let text = format!("{before}{}{after}", written(&rows, SPACED, &[ends; 4], 0));
            let fixed = with_leading_pipes(&text).into_owned();
            let parts = cut_at_tables(&fixed).unwrap_or_else(|| panic!("{fixed:?} has a table in it"));
            let tables: Vec<&str> = parts.iter().filter(|(_, is_table)| *is_table).map(|(place, _)| &fixed[place.clone()]).collect();
            assert_eq!(tables.len(), 1, "{text:?}");
            // What the library is given for the table is the table with every cell, and is no more than the table.
            assert_eq!(&cells(tables[0]), &want, "{text:?}: the part that is drawn as the table");
            assert_eq!(tables[0].lines().count(), 4, "{text:?}: the part that is drawn as the table");
            for (place, _) in parts.iter().filter(|(_, is_table)| !*is_table) {
                assert!(cells(&fixed[place.clone()]).is_empty(), "{text:?}: a table was left in the words");
            }
        }
    }
}

#[test]
fn a_one_column_table_whose_delimiter_row_has_a_colon_and_no_pipe_is_a_table_to_the_pass_as_to_the_parser() {
    // The parser takes a row of dashes for the delimiter row when a pipe or a colon is in it, and the colon of an alignment is one: `:--`
    // is a delimiter row with no pipe, and the rows under a head of one cell are the rows of a table. The parser drops the rows that begin
    // with `*` unless they have a pipe at their start.
    for delimiter in [":--", "--:", ":-:", ":-", " :--", "   :-:", ":-- ", ":---   "] {
        let text = format!("a |\n{delimiter}\n*b* |\n*c* |\n");
        let fixed = with_leading_pipes(&text);
        assert_eq!(widths(&cells(&text)), [[1]], "the parser is meant to keep only the head of {text:?}");
        assert!(only_pipes_added(&text, &fixed), "{text:?} became {fixed:?}, which is more than pipes");
        assert_eq!(widths(&cells(&fixed)), [[1, 1, 1]], "{text:?} (mended: {fixed:?})");
    }
    // A head that is a word with no pipe is a head of one cell, and a row of the body that has more cells is a row all the same.
    let text = "Name\n--:\n*b* | x\n";
    assert_eq!(&*with_leading_pipes(text), "| Name\n| --:\n| *b* | x\n");
    assert_eq!(widths(&cells(&with_leading_pipes(text))), [[1, 2]]);
}

#[test]
fn what_is_not_a_delimiter_row_to_the_parser_is_not_one_to_the_pass_whatever_colons_are_in_it() {
    for text in [
        // Dashes alone are a rule or the underline of a heading, and a lone colon is no cell.
        "a |\n---\n*b* |\n",
        "a |\n--\n*b* |\n",
        "a |\n:\n*b* |\n",
        "a |\n::\n*b* |\n",
        "a |\n:-:-\n*b* |\n",
        "a |\n-:-\n*b* |\n",
        "a |\n:--x\n*b* |\n",
        "a |\n-- :\n*b* |\n",
        "a |\n:-- :--\n*b* |\n",
        // The head has two cells and the delimiter row one, or the other way.
        "a | b\n:--\n*c* | d\n",
        "a |\n:--|:--\n*c* | d\n",
        // A list item, a quotation or a heading is what it is, whatever follows.
        "a |\n- :--\n*b* |\n",
        "a |\n> :--\n*b* |\n",
        // Four spaces in is code.
        "a |\n    :--\n*b* |\n",
        "a |\n\t:--\n*b* |\n",
    ] {
        assert!(is_borrowed(text), "{text:?} was changed: {:?}", with_leading_pipes(text));
        assert!(!has_table(text), "{text:?} is a table to the pass");
    }
}
