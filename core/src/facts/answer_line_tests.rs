//! The plain words of the first line of an answer (`fix182_threads_real_runs`, t2, b717). What the head's grey line, the rail, the overview
//! card, the Go-to-a-tab row and the recap of the Sessions panel show of an answer is ONE function's (`plain_line`), and a table, a fence, a
//! rule and a bare list mark are passed over by it: they say no words. A real Claude Code answer that began with a table was shown as the
//! table's own markup, `| File | Size | |---|---:| |...`, because its header row was read as a line of words and the sentence after the table
//! (`The biggest is ...`) was never reached.

use super::*;

const SENTENCE: &str = "The biggest is fix181_agents_by_hand.md at 11,311 bytes.";

/// The line of an answer that has `markup` first, a blank line and then the sentence.
fn after(markup: &str) -> String {
    plain_line(&format!("{markup}\n\n{SENTENCE}"))
}

#[test]
fn a_table_is_passed_over_with_all_its_rows_and_the_line_is_the_sentence_after_it() {
    let tables = [
        // As a model writes one: pipes at both edges.
        "| File | Size |\n|---|---:|\n| fix181_agents_by_hand.md | 11,311 B |\n| build129_tab_mute_eye_priority.md | 6,960 B |",
        // Colons of alignment on both sides, and blanks round the dashes.
        "| File | Size |\n| :--- | :---: |\n| a.md | 1 |",
        // No pipe at the edges.
        "File | Size\n--- | ---\na.md | 1\nb.md | 2",
        // One column, and marks of the text in the cells.
        "| **File** |\n|---|\n| `a.md` |\n| [b](https://example.com/b) |",
        // Indented, and with blanks at the ends of the rows.
        "   | File | Size |   \n   |---|---|   \n   | a | 1 |   ",
        // A table whose cells are long and hold a pipe of their own, escaped.
        "| Command | Meaning |\n|---|---|\n| `a \\| b` | pipe it |",
    ];
    for table in tables {
        assert_eq!(after(table), SENTENCE, "{table:?}");
    }
}

#[test]
fn an_answer_that_is_a_table_alone_says_no_words() {
    for table in ["| File | Size |\n|---|---:|\n| a.md | 1 |", "File | Size\n--- | ---\na.md | 1", "| a |\n|---|\n| b |\n"] {
        assert_eq!(plain_line(table), "", "{table:?}");
        assert_eq!(first_sentence(table), None, "{table:?}");
    }
}

#[test]
fn a_table_after_words_ends_at_the_blank_line_and_what_follows_it_is_words_again() {
    // The words before it are the line, with the table right under them or not.
    assert_eq!(plain_line("Here are the files:\n| File | Size |\n|---|---|\n| a | 1 |"), "Here are the files:");
    assert_eq!(plain_line("## Result\n\n| a | b |\n|---|---|\n| 1 | 2 |"), "Result");
    // Two tables, a fence between them, then the sentence.
    assert_eq!(after("| a | b |\n|---|---|\n| 1 | 2 |\n\n```text\nModel: sonnet\n```\n\n| c | d |\n|---|---|\n| 3 | 4 |"), SENTENCE);
    // A table with no pipe at its edges ends where a line has no pipe: the next paragraph is words.
    assert_eq!(plain_line("a | b\n--- | ---\n1 | 2\nand then it ends"), "and then it ends");
}

#[test]
fn a_pipe_in_a_sentence_is_a_word_and_not_a_table() {
    for (markdown, plain) in [
        ("Use a | b to pipe the output", "Use a | b to pipe the output"),
        ("cat file | grep word | wc -l prints the count", "cat file | grep word | wc -l prints the count"),
        ("Either x | y, then\nthe rest", "Either x | y, then"),
        // A rule is a rule, also with pipes in it, and a line that holds only a pipe says nothing.
        ("|\n|||\nthen words", "then words"),
    ] {
        assert_eq!(plain_line(markdown), plain, "{markdown:?}");
    }
}

#[test]
fn a_fence_is_passed_over_whole_whatever_it_is_made_of() {
    let fences = [
        "```\nModel: sonnet\n# What it found\n```",
        "```rust\nfn main() {}\n```",
        "~~~\nprompt $ ls\n~~~",
        // A fence of four marks holds a line of three, which does not end it.
        "````markdown\n```\nnested words\n```\nmore nested words\n````",
        // A closing fence may be longer, and may have blanks round it.
        "```\ncode\n`````   ",
        "  ```sh\n  echo hi\n  ```  ",
    ];
    for fence in fences {
        assert_eq!(after(fence), SENTENCE, "{fence:?}");
    }
    // One that never ends has the rest of the answer for its code: there is no line after it.
    assert_eq!(plain_line("```\nfn main() {}\nThe biggest is x."), "");
    // A fence in the middle of a line is no fence.
    assert_eq!(plain_line("use ``` in markdown to fence"), "use ``` in markdown to fence");
    // A closing line that has words after its marks is code and does not end the fence.
    assert_eq!(after("```\ncode\n``` still code\n```"), SENTENCE);
}

#[test]
fn a_rule_is_passed_over_in_every_way_it_is_written() {
    for rule in ["---", "***", "___", "- - -", "* * *", "_ _ _", "=====", "----------------", "- - - - - -  ", "***   ***"] {
        assert_eq!(after(rule), SENTENCE, "{rule:?}");
    }
}

#[test]
fn a_bare_list_mark_is_no_words() {
    for mark in ["-", "*", "+", "\u{2022}", "1.", "12.", "3)", "- [ ]", "* [x]", "1. [ ]", "-   ", "> -", ">"] {
        assert_eq!(after(mark), SENTENCE, "{mark:?}");
    }
    // With words after it the mark is taken off and the words are the line.
    assert_eq!(plain_line("\u{2022} a bullet of the kind that a terminal draws"), "a bullet of the kind that a terminal draws");
    assert_eq!(plain_line("-\nthe words under it"), "the words under it");
    // What looks like a mark in a word stays: a number that ends a sentence, a dash that joins.
    assert_eq!(plain_line("2024. A year"), "2024. A year");
    assert_eq!(plain_line("12345. is too many digits to be a list"), "12345. is too many digits to be a list");
    assert_eq!(plain_line("1.5 is a number"), "1.5 is a number");
    assert_eq!(plain_line("-1 is a number"), "-1 is a number");
}

#[test]
fn the_marks_of_a_heading_emphasis_code_and_a_link_are_taken_off_and_the_words_stay() {
    let cases = [
        ("## **Done** with `cargo test`", "Done with cargo test"),
        ("**[the table](https://example.com/t \"a title\")** is below", "the table is below"),
        ("###### *six* levels _deep_ ######", "six levels deep"),
        ("| not | a | **table** | line |\n\nafter", "after"),
        ("~~struck~~ and `` `quoted` ``", "struck and `quoted`"),
    ];
    for (markdown, plain) in cases {
        assert_eq!(plain_line(markdown), plain, "{markdown:?}");
    }
}

#[test]
fn the_lines_that_have_words_are_all_of_them_and_in_order() {
    let answer = "## Files\n\n| File | Size |\n|---|---|\n| a | 1 |\n\n```text\nhidden\n```\n\n- the biggest is `a`\n- the smallest is **b**\n\n---\n\nDone.";
    assert_eq!(plain_lines(answer).collect::<Vec<_>>(), ["Files", "the biggest is a", "the smallest is b", "Done."]);
    assert_eq!(plain_lines("").count(), 0);
    assert_eq!(plain_lines("| a |\n|---|").count(), 0);
}

/// An answer of a hundred thousand rows of a table, and one that is made of a hundred thousand rules: read through once, with no more work
/// for each line than for the one before it.
#[test]
fn an_answer_of_a_hundred_thousand_lines_that_say_nothing_is_read_through_and_the_sentence_after_them_is_the_line() {
    let table = format!("| a | b |\n|---|---|\n{}\n{SENTENCE}", "| 1 | 2 |\n".repeat(100_000));
    assert_eq!(plain_line(&table), SENTENCE);
    let rules = format!("{}{SENTENCE}", "---\n".repeat(100_000));
    assert_eq!(plain_line(&rules), SENTENCE);
    let fence = format!("```\n{}```\n{SENTENCE}", "code\n".repeat(100_000));
    assert_eq!(plain_line(&fence), SENTENCE);
}

#[test]
fn words_that_are_not_ascii_are_the_line_and_a_table_of_them_is_passed_over() {
    let table = "| \u{418}\u{43c}\u{44f} | \u{420}\u{430}\u{437}\u{43c}\u{435}\u{440} |\n|---|---|\n| \u{444}\u{430}\u{439}\u{43b} | 1 |";
    assert_eq!(plain_line(&format!("{table}\n\n\u{413}\u{43e}\u{442}\u{43e}\u{432}\u{43e}.")), "\u{413}\u{43e}\u{442}\u{43e}\u{432}\u{43e}.");
    assert_eq!(plain_line("\u{1f469}\u{200d}\u{1f4bb} wrote it: **ok**"), "\u{1f469}\u{200d}\u{1f4bb} wrote it: ok");
    // A line of only an emoji is words: it says something, and nothing of it is a mark.
    assert_eq!(plain_line("\u{1f44d}"), "\u{1f44d}");
}
