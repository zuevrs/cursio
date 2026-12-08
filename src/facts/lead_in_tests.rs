//! The line that tells a finished turn (`lead_in_line`): the first line of the answer, and the line it leads to when it breaks off with a colon. Eight recordings of
//! helpers and questions showed the Manager `The first line of README.md is:` and nothing after the colon, which says nothing of the answer.

use super::*;

#[test]
fn a_line_that_breaks_off_with_a_colon_is_told_with_the_line_it_leads_to() {
    // A fence, as a model gives a quoted line; the line in it is the words as they stand.
    assert_eq!(lead_in_line("The first line of README.md is:\n\n```\nCursio check folder.\n```"), "The first line of README.md is: Cursio check folder.");
    assert_eq!(lead_in_line("It is:\n\n```rust\n# not a heading, a line of code\n```"), "It is: # not a heading, a line of code");
    // A paragraph of its own, with its emphasis and its code taken off as the first line's are.
    assert_eq!(lead_in_line("The first line of `README.md` is:\n\n**Cursio check folder.**"), "The first line of README.md is: Cursio check folder.");
    // A list: the mark and the number are no words.
    assert_eq!(lead_in_line("Both finished:\n\n- **README.md first line:** `Cursio check folder.`\n- **Folder:** one file"), "Both finished: README.md first line: Cursio check folder.");
    assert_eq!(lead_in_line("Steps:\n1. Open the file\n2. Read it"), "Steps: Open the file");
    // The very next line, with no blank between, and a quote.
    assert_eq!(lead_in_line("Result:\nall green"), "Result: all green");
    assert_eq!(lead_in_line("Result:\n> all green"), "Result: all green");
    // A link is its text, in both lines.
    assert_eq!(lead_in_line("See [the file](a/b.md):\n\n[Cursio](https://example.com)"), "See the file: Cursio");
}

#[test]
fn a_line_with_no_colon_at_its_end_is_told_as_the_plain_line_says_it() {
    for answer in [
        "The first line is Cursio check folder.\n\n```\ncode\n```",
        "Note: this is it\n\nMore words.",
        "A colon in the middle: of the line, and then more.",
        "Done.",
        "A line that goes on\nin the next one",
        "| a | b |\n|---|---|\n| 1 | 2 |\n\nThe sentence after the table.",
        "```\ncode first\n```\nThe sentence after the fence.",
        "# Title\n\nThe words.",
        "",
        "   \n\n",
    ] {
        assert_eq!(lead_in_line(answer), plain_line(answer), "{answer:?}");
    }
}

#[test]
fn a_colon_with_nothing_to_go_on_with_is_told_as_it_was() {
    // The colon ends the whole answer, with or without blank lines after it.
    assert_eq!(lead_in_line("Here it is:"), "Here it is:");
    assert_eq!(lead_in_line("Here it is:\n\n\n"), "Here it is:");
    // What follows is only code marks, an empty fence or a bare list mark: no words.
    assert_eq!(lead_in_line("Here it is:\n\n```\n```"), "Here it is:");
    assert_eq!(lead_in_line("Here it is:\n\n-"), "Here it is:");
    // A text that is only a colon, or only marks, says no words at all.
    assert_eq!(lead_in_line(":"), "");
    assert_eq!(lead_in_line("::\n---"), "");
}

#[test]
fn a_table_or_a_rule_between_the_colon_and_the_next_words_means_the_words_are_not_what_it_led_to() {
    assert_eq!(lead_in_line("The sizes are:\n\n| File | Size |\n|---|---|\n| a | 1 |\n\nThat is all."), "The sizes are:");
    assert_eq!(lead_in_line("Here it is:\n\n---\n\nAnd more."), "Here it is:");
    // An empty fence in between is no passage either.
    assert_eq!(lead_in_line("Here it is:\n\n```\n```\n\nAnd more."), "Here it is:");
    // A table that follows the line it leads to does not matter.
    assert_eq!(lead_in_line("The sizes are:\n\nabout ten\n\n| File | Size |\n|---|---|\n| a | 1 |"), "The sizes are: about ten");
}

#[test]
fn a_full_width_colon_and_words_that_are_not_english_lead_in_as_well() {
    assert_eq!(lead_in_line("\u{7b2c}\u{4e00}\u{884c}\u{ff1a}\n\n```\nCursio\n```"), "\u{7b2c}\u{4e00}\u{884c}\u{ff1a} Cursio");
    assert_eq!(
        lead_in_line("\u{412}\u{43e}\u{442} \u{43f}\u{435}\u{440}\u{432}\u{430}\u{44f} \u{441}\u{442}\u{440}\u{43e}\u{43a}\u{430}:\n\n**Cursio check folder.**"),
        "\u{412}\u{43e}\u{442} \u{43f}\u{435}\u{440}\u{432}\u{430}\u{44f} \u{441}\u{442}\u{440}\u{43e}\u{43a}\u{430}: Cursio check folder."
    );
    // The emoji is a whole cluster.
    assert_eq!(lead_in_line("Reply:\n\n\u{1f469}\u{200d}\u{1f4bb} ok"), "Reply: \u{1f469}\u{200d}\u{1f4bb} ok");
}

#[test]
fn two_lines_that_are_longer_than_a_last_message_keeps_are_cut_between_whole_clusters() {
    let lead = "You picked Explore the workspace \u{2014} here's what I found:";
    let long = format!("{lead}\n\n{}", "word ".repeat(80));
    let told = lead_in_line(&long);
    // Mended to the new fact (a cut falls before the word that it would end in the middle of, `a_cut_inside_a_word_falls_before_the_word`): the line is a little shorter than a last message keeps.
    assert!(told.chars().count() <= LAST_MOST, "{told}");
    assert!(told.starts_with(lead) && told.ends_with('\u{2026}'), "{told}");
    assert!(told.trim_end_matches('\u{2026}').ends_with("word"), "{told}");
    // A family of emoji across the cut is kept whole or left out, never torn.
    let family = "\u{1f469}\u{200d}\u{1f4bb}";
    let told = lead_in_line(&format!("Lead:\n\n{}", family.repeat(LAST_MOST)));
    assert!(told.starts_with("Lead: ") && told.ends_with('\u{2026}'), "{told}");
    assert!(told.trim_end_matches('\u{2026}').trim_start_matches("Lead: ").chars().count().is_multiple_of(3), "no cluster is torn: {told}");
    // A lead-in that is itself long and has nothing after it is not cut here: that is the one who takes the message's to do.
    let alone = format!("{}:", "word ".repeat(80).trim_end());
    assert_eq!(lead_in_line(&alone), alone);
}

/// Grok Build's answer in `grok_question` broke off at `cr` of `created` and the Manager was told half of a word.
#[test]
fn a_cut_inside_a_word_falls_before_the_word_and_takes_the_comma_with_it() {
    let told = lead_in_line(
        "You picked **Explore the workspace** \u{2014} here's what I found:\n\nThe workspace at `/work/project` is completely empty. No files, no subdirectories, not even hidden ones like `.git` \u{2014} just the directory itself, created today.\n\nSo there's no project here yet.",
    );
    assert_eq!(
        told,
        "You picked Explore the workspace \u{2014} here's what I found: The workspace at /work/project is completely empty. No files, no subdirectories, not even hidden ones like .git \u{2014} just the directory itself\u{2026}"
    );
}

#[test]
fn a_cut_between_words_at_a_mark_or_in_a_word_too_long_to_step_back_over_is_cut_as_cut_chars_cuts_it() {
    // Inside a word: before it.
    assert_eq!(cut_chars_at_word("aaaa bbbb cccc", 12), "aaaa bbbb\u{2026}");
    // At a space, and at the mark after a word: nothing to step back over.
    assert_eq!(cut_chars_at_word("aaaa bbbb cccc", 10), cut_chars("aaaa bbbb cccc", 10));
    assert_eq!(cut_chars_at_word("one, two, three", 9), "one, two\u{2026}");
    // Text that fits, and text that already ends with an ellipsis, are left as they are.
    assert_eq!(cut_chars_at_word("short", 10), "short");
    assert_eq!(cut_chars_at_word("fits\u{2026}", 10), "fits\u{2026}");
    // A word longer than a cut steps back over is cut where it falls.
    let long_word = format!("x {}", "y".repeat(60));
    assert_eq!(cut_chars_at_word(&long_word, 30), cut_chars(&long_word, 30));
    // A cut that would take the whole of the first word leaves the cut as it was.
    assert_eq!(cut_chars_at_word("abcdefghij klmnop", 6), cut_chars("abcdefghij klmnop", 6));
    // Text with no space, Chinese for one, is cut between its letters as before.
    let chinese = "\u{7b2c}\u{4e00}\u{884c}".repeat(100);
    assert_eq!(cut_chars_at_word(&chinese, 50), cut_chars(&chinese, 50));
}

#[test]
fn the_line_that_leads_in_is_not_taken_from_inside_a_fence_that_comes_first() {
    // The first line of words is the first outside the fences, as `plain_line` has it; the colon is that line's.
    assert_eq!(lead_in_line("```\ncode:\nmore\n```\nThe words:\n\nthe rest"), "The words: the rest");
    assert_eq!(lead_in_line("```\ncode:\nmore\n```\nThe words."), "The words.");
}
