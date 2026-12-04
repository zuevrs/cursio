//! What its card says of the numbered fence of a file that Hermes Agent read (b4737, `VendorAcpQuirks::read_result_without_numbers`): the answer of its read tool is a header that says what was read and how
//! long it is, then the lines of the file in a fence of their own with the number of each in front (`1|one`). The numbers are the agent's way of citing a line and no part of what a read shows, so the row keeps
//! the header and leaves the fence out. What is not that shape stays as it was said, to the byte: the words of a result are never cut on a guess.

use super::hermes;

/// What the card makes of one answer of a read tool.
fn without(text: &str) -> Option<String> {
    hermes().acp_quirks.read_result_without_numbers(text)
}

#[test]
fn the_answer_of_a_read_that_a_real_hermes_gave_is_its_header_with_no_fence_and_no_blank_line_after_it() {
    // The words of the recorded turn (`traces/hermes/hermes_read.jsonl`, 0.23.2, 2026-12-04): an em dash in the header, a BLANK line between it and the fence, and bars after the numbers. Mended to the
    // new fact (b5359): this pin had the typed copy's words, a hyphen and no blank line, and said `Read a.txt - 3 total lines`.
    assert_eq!(
        without("Read notes.txt \u{2014} 3 total lines\n\n```\n1|alpha line\n2|beta line\n3|gamma line\n```").as_deref(),
        Some("Read notes.txt \u{2014} 3 total lines"),
        "the header stays and the blank line that parted it from the fence goes with the fence"
    );
    // The typed copy's words, with no blank line, are read as they were.
    assert_eq!(without("Read a.txt - 3 total lines\n```\n1|one\n2|two\n3|three\n```").as_deref(), Some("Read a.txt - 3 total lines"));
}

#[test]
fn a_blank_line_that_is_not_the_last_stays_where_it_was_and_only_the_ones_at_the_end_go() {
    // Words after the fence keep the blank lines round them: the card never reflows what it does not take out.
    assert_eq!(without("Read a.txt \u{2014} 1 total line\n\n```\n1|one\n```\n\n[showing the first line]").as_deref(), Some("Read a.txt \u{2014} 1 total line\n\n\n[showing the first line]"));
    // Several blank lines at the end, and blank lines of spaces, are all of one kind.
    assert_eq!(without("Read a.txt \u{2014} 1 total line\n\n  \n```\n1|one\n```\n\n").as_deref(), Some("Read a.txt \u{2014} 1 total line"));
    // A text with no fence to take out is not touched, whatever it ends with.
    assert_eq!(without("Read a.txt \u{2014} 1 total line\n\n"), None);
}

#[test]
fn what_stands_outside_the_fence_stays_in_its_place() {
    assert_eq!(without("Read a.txt - 2 total lines\n```\n1|one\n2|two\n```\n[showing the first 2 of 9 lines]").as_deref(), Some("Read a.txt - 2 total lines\n[showing the first 2 of 9 lines]"));
    assert_eq!(without("```\n1|one\n```").as_deref(), Some(""), "a result that is only the fence has nothing left to show");
}

#[test]
fn an_empty_line_of_the_file_is_numbered_too_and_goes_with_the_rest() {
    assert_eq!(without("Read b.txt - 3 total lines\n```\n1|one\n2|\n3|three\n```").as_deref(), Some("Read b.txt - 3 total lines"));
    assert_eq!(without("Read b.txt - 2 total lines\n```\n 9|nine\n10|ten\r\n```").as_deref(), Some("Read b.txt - 2 total lines"), "padding of the number and a line that ends with a return are the same fence");
}

#[test]
fn a_fence_that_is_not_numbered_is_left_whole_and_so_is_a_text_with_no_fence() {
    for text in [
        "Read a.txt - 1 total line\n```\nfn main() {}\n```",
        "Here is a sample:\n```\n1|one\nand then words that are no line of a file\n```",
        "```\n```",
        "Read a.txt - 3 total lines\n1|one\n2|two\n3|three",
        "1|one",
        "",
        "Read a.txt",
    ] {
        assert_eq!(without(text), None, "{text:?}");
    }
}

#[test]
fn a_number_is_digits_and_a_bar_and_nothing_else() {
    for text in ["```\n1:one\n```", "```\n|one\n```", "```\n1 |one\n```", "```\none|1\n```", "```\n-1|one\n```", "```\n1.|one\n```"] {
        assert_eq!(without(text), None, "{text:?} is no numbered line");
    }
}

#[test]
fn a_fence_that_was_cut_before_its_end_goes_where_every_line_after_its_opening_is_numbered() {
    assert_eq!(without("Read a.txt - 4 total lines\n```\n1|one\n2|two").as_deref(), Some("Read a.txt - 4 total lines"));
    assert_eq!(without("Read a.txt - 4 total lines\n```\n1|one\n[cut]"), None, "a line that is no line of a file is not guessed at");
}

#[test]
fn of_two_fences_the_numbered_one_goes_and_the_other_stays_whole() {
    let text = "Read c.md - 2 total lines\n```\n1|```\n2|text\n```\nand the person's own sample:\n```rust\nfn main() {}\n```";
    assert_eq!(without(text).as_deref(), Some("Read c.md - 2 total lines\nand the person's own sample:\n```rust\nfn main() {}\n```"), "a line of the file that is a fence is a numbered line, and closes nothing");
    let swapped = "```rust\nfn main() {}\n```\n```\n1|one\n```";
    assert_eq!(without(swapped).as_deref(), Some("```rust\nfn main() {}\n```"));
}

#[test]
fn words_in_other_scripts_and_a_very_long_file_are_read_the_same() {
    assert_eq!(without("Read д.txt - 2 total lines\n```\n1|привет\n2|héllo, 世界\n```").as_deref(), Some("Read д.txt - 2 total lines"));
    let mut text = String::from("Read big.txt - 100000 total lines\n```\n");
    for at in 1..=100_000 {
        text.push_str(&format!("{at}|line {at}\n"));
    }
    text.push_str("```");
    assert_eq!(without(&text).as_deref(), Some("Read big.txt - 100000 total lines"));
}
