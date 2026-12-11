//! The plain words of a table and of a heading at the edges of what Markdown allows: what Copy gives for them is what the window shows, and nothing else of the line that wrote them.

use super::*;

#[test]
fn a_bar_with_a_backslash_before_it_is_a_character_of_its_cell_and_not_the_end_of_it() {
    assert_eq!(plain_of("| command | meaning |\n|---|---|\n| `ls \\| wc` | count |"), "command\tmeaning\nls | wc\tcount");
    assert_eq!(plain_of("| a |\n|---|\n| x \\| y |"), "a\nx | y");
}

#[test]
fn a_row_of_dashes_that_is_data_stays_and_only_the_line_under_the_head_goes() {
    assert_eq!(plain_of("| a | b |\n|---|---|\n| - | - |\n| x | y |"), "a\tb\n-\t-\nx\ty");
    assert_eq!(plain_of("| - | - |\n|---|---|\n| x | y |"), "-\t-\nx\ty", "a head that is dashes is a head");
    // MENDED: the window draws a table for rows that have no bar at their ends (`table_rows::with_leading_pipes`), so what is copied is a table too: cells apart by a tab, and no line of dashes.
    assert_eq!(plain_of("Name | Age\n---|---\nBob | 5"), "Name\tAge\nBob\t5", "a table with no bars at its ends is a table, and loses its line of dashes");
}

#[test]
fn the_line_under_the_head_of_a_table_that_is_quoted_goes_too() {
    assert_eq!(plain_of("> | a | b |\n> |---|---|\n> | 1 | 2 |"), "a\tb\n1\t2");
}

#[test]
fn a_heading_that_is_shut_with_hashes_loses_them_and_a_hash_stuck_to_a_word_stays() {
    assert_eq!(plain_of("## Using C#"), "Using C#");
    assert_eq!(plain_of("# F#"), "F#");
    assert_eq!(plain_of("## Using C# ##"), "Using C#");
    assert_eq!(plain_of("### Title ###\ntext"), "Title\ntext");
}

#[test]
fn an_entity_is_the_character_that_the_window_shows_for_it_and_only_where_the_window_reads_one() {
    assert_eq!(plain_of("a &lt;b&gt; &amp; &quot;c&quot; &copy; 2024 &mdash; &hellip;"), "a <b> & \"c\" \u{a9} 2024 \u{2014} \u{2026}");
    assert_eq!(plain_of("1 &#43; 1 &#x2260; 3 &#x1F600;"), "1 + 1 \u{2260} 3 \u{1f600}");
    assert_eq!(plain_of("**&amp;** and a&nbsp;b and a&#160;b"), "& and a b and a b");
    // Code is not read for entities, by the window or here.
    assert_eq!(plain_of("`&lt;` stays\n```\n&amp;\n```"), "&lt; stays\n&amp;");
    // What is no entity stays as it was written, and so does a number that is no character.
    let kept = "R&D and &b; and &amp and &; and &#0; &#xD800; &#99999999; &#xZZ;";
    assert_eq!(plain_of(kept), kept);
    // An entity is read once, an escaped one is not read, and the character that one stands for opens no emphasis.
    assert_eq!(plain_of("&amp;amp; \\&amp; &#42;a&#42;"), "&amp; &amp; *a*");
}

#[test]
fn the_tag_of_a_line_break_is_a_line_break_in_what_is_copied_and_a_space_in_a_cell() {
    assert_eq!(plain_of("first<br>second<BR/>third<br />fourth"), "first\nsecond\nthird\nfourth");
    assert_eq!(plain_of("| a | b |\n|---|---|\n| one<br>two | three |"), "a\tb\none two\tthree");
    // Code keeps its tag, and a tag that is not a break is words, as the window shows them.
    assert_eq!(plain_of("`x<br>y` and Vec<Brr> and a < b and <br"), "x<br>y and Vec<Brr> and a < b and <br");
}

#[test]
fn an_address_in_angle_brackets_is_the_address_that_the_window_makes_a_link_of_and_other_words_in_them_stay() {
    assert_eq!(plain_of("see <https://example.com/a?b=1&c=2> and <mailto:a@b.c>."), "see https://example.com/a?b=1&c=2 and mailto:a@b.c.");
    assert_eq!(plain_of("use <your-key> and <a:b c> and <x:y and <http://a b>"), "use <your-key> and <a:b c> and <x:y and <http://a b>");
}

#[test]
fn a_prompt_that_another_agent_sent_is_copied_and_quoted_as_its_words_without_the_mark_that_the_window_does_not_show() {
    let sent = |text: &str| Item::User { text: text.into(), queued: false, files: Vec::new() };
    assert_eq!(copy_text(&sent("[cursio: from pane 3 (lead)] fix the build")).as_deref(), Some("fix the build"));
    assert_eq!(copy_text(&sent("[cursio: from pane 7] run the tests\nand say how it went")).as_deref(), Some("run the tests\nand say how it went"));
    // Words that only look like the mark are the person's own.
    assert_eq!(copy_text(&sent("[cursio: from nowhere] hi")).as_deref(), Some("[cursio: from nowhere] hi"));
    assert_eq!(copy_text(&sent("fix the build")).as_deref(), Some("fix the build"));
}

#[test]
fn a_line_of_ticks_that_has_ticks_after_them_is_a_span_of_code_and_no_fence() {
    // The window sets this line as words with a span of code in them. Read as a fence it was dropped, with the words of the span, and the lines under it were taken for code.
    assert_eq!(plain_of("```const x = 1``` is the way\nthen more words"), "const x = 1 is the way\nthen more words");
    // A fence that names its language is still one, and so is one of tildes, which may have a tick in what it names.
    assert_eq!(plain_of("```rust\nfn f() {}\n```\nafter"), "fn f() {}\nafter");
    assert_eq!(plain_of("~~~a`b\ncode\n~~~\nafter"), "code\nafter");
}

// ---- what Copy and Find read as words, against what the window draws (b6032, b6033) ----------------------------------------------------------

#[test]
fn a_line_of_equal_signs_under_a_paragraph_makes_a_heading_and_is_no_words_of_it() {
    assert_eq!(plain_of("Title\n=====\nBody"), "Title\nBody", "the window draws a heading and not the line that made it one");
    assert_eq!(plain_of("Title\n-----\nBody"), "Title\nBody", "and so it does for the line of dashes");
    // Under no paragraph the line is words: alone, under an item of a list (it goes on the item), under a quote, under a heading.
    assert_eq!(plain_of("==="), "===");
    assert_eq!(plain_of("- item\n==="), "- item\n===");
    assert_eq!(plain_of("> quote\n==="), "quote\n===");
    assert_eq!(plain_of("# Head\n==="), "Head\n===");
    assert_eq!(plain_of("a = b\n=a"), "a = b\n=a", "a line that is not only the signs");
}

#[test]
fn a_backslash_at_the_end_of_a_line_is_the_break_and_not_a_letter_of_the_words() {
    assert_eq!(plain_of("one\\\ntwo"), "one\ntwo");
    assert_eq!(plain_of("- item\\\n  more"), "- item\n  more", "in an item too");
    // A pair of them is the character, and one that nothing follows has nothing to break.
    assert_eq!(plain_of("path C:\\\\\nnext"), "path C:\\\nnext");
    assert_eq!(plain_of("end\\"), "end\\");
    assert_eq!(plain_of("end\\\n\nnext"), "end\\\n\nnext");
    assert_eq!(plain_of("# Head\\\ntext"), "Head\\\ntext", "a heading is one line, and its backslash is its own");
}

#[test]
fn a_link_that_a_reference_names_is_its_words_and_its_address_as_a_link_that_is_written_out_is() {
    let said = "See [docs][d], [the same][D] and [d][] or [d].\n\n[d]: https://example.com/docs \"The docs\"\n[other]: <https://example.com/o> 'Other'";
    assert_eq!(plain_of(said), "See docs (https://example.com/docs), the same (https://example.com/docs) and d (https://example.com/docs) or d (https://example.com/docs).");
    assert_eq!(plain_of("![logo][img]\n\n[img]: https://example.com/a.png"), "logo (https://example.com/a.png)");
    // A name that nothing tells stays as it was written, and so do the lines of a definition that stands in code or in the middle of a paragraph.
    assert_eq!(plain_of("see [docs][nope] and [x]"), "see [docs][nope] and [x]");
    assert_eq!(plain_of("```\n[d]: https://x.y\n```\nsee [d]"), "[d]: https://x.y\nsee [d]");
    assert_eq!(plain_of("A paragraph\n[d]: https://x.y\nsee [d]"), "A paragraph\n[d]: https://x.y\nsee [d]");
    // A note of a page is no link.
    assert_eq!(plain_of("word[^1]\n\n[^1]: the note"), "word[^1]\n\n[^1]: the note");
}

#[test]
fn the_title_of_a_link_is_no_part_of_its_words() {
    assert_eq!(plain_of("[a](https://x.y \"the title\") and [b](https://x.y 'the title')"), "a (https://x.y) and b (https://x.y)");
    assert_eq!(plain_of("[a](<https://x.y/a b> \"t\")"), "a (https://x.y/a b)");
    assert_eq!(plain_of("[a](https://x.y/a b)"), "a (https://x.y/a b)", "words after an address that are no title are the address as it was");
    assert_eq!(plain_of("[https://x.y](https://x.y \"t\")"), "https://x.y");
}

#[test]
fn the_tags_that_give_a_look_are_left_off_where_they_are_a_pair_and_a_tag_that_nothing_answers_is_words() {
    assert_eq!(plain_of("Press <kbd>Ctrl</kbd>+<kbd>C</kbd> in H<sub>2</sub>O, x<sup>2</sup>, <b>bold</b> and <i class=\"x\">it</i>"), "Press Ctrl+C in H2O, x2, bold and it");
    assert_eq!(plain_of("<B>loud</B> and <strong><em>both</em></strong>"), "loud and both");
    assert_eq!(plain_of("a <b> c and </i> d and <sub>x"), "a <b> c and </i> d and <sub>x");
    assert_eq!(plain_of("Vec<String> and <foo>x</foo> and <b/>"), "Vec<String> and <foo>x</foo> and <b/>");
    assert_eq!(plain_of("`<kbd>Ctrl</kbd>` stays\n```\n<b>x</b>\n```"), "<kbd>Ctrl</kbd> stays\n<b>x</b>");
    // A fold: its tags are left off, its summary and what is under it are said.
    assert_eq!(plain_of("<details>\n<summary>More</summary>\n\nBody text\n\n</details>\nAfter"), "More\n\nBody text\n\nAfter");
    assert_eq!(plain_of("<details open><summary>Inline</summary>words</details>"), "Inlinewords");
}

#[test]
fn a_comment_of_html_is_not_drawn_and_so_not_copied_and_a_comment_in_code_is_code() {
    assert_eq!(plain_of("a <!-- hidden --> b"), "a  b");
    assert_eq!(plain_of("before\n<!-- only a comment -->\nafter"), "before\nafter");
    assert_eq!(plain_of("before\n<!--\nhidden\n\nlines\n-->\nafter"), "before\nafter");
    assert_eq!(plain_of("x <!-- one --> y <!-- two --> z"), "x  y  z");
    assert_eq!(plain_of("`<!-- code -->` and <!-- no -->"), "<!-- code --> and");
    assert_eq!(plain_of("```\n<!-- code -->\n```"), "<!-- code -->");
}

#[test]
fn a_strike_through_is_one_tilde_or_two_and_a_tilde_that_is_a_home_is_a_tilde() {
    assert_eq!(plain_of("~old~ and ~~older~~"), "old and older");
    assert_eq!(plain_of("cd ~/a and ~/b, about ~5 minutes or ~10"), "cd ~/a and ~/b, about ~5 minutes or ~10");
    assert_eq!(plain_of("a ~ b and ~c"), "a ~ b and ~c");
}

#[test]
fn the_rows_of_a_table_that_have_no_bar_at_their_ends_are_cells_apart_by_a_tab() {
    assert_eq!(plain_of("Name | Age\n---|---\nBob | 5\nAnn | 7"), "Name\tAge\nBob\t5\nAnn\t7");
    assert_eq!(plain_of("| Name | Age\n| --- | ---\n| Bob | 5"), "Name\tAge\nBob\t5", "a bar at the start only");
    assert_eq!(plain_of("Name | Age |\n--- | ---\nBob | 5 |"), "Name\tAge\nBob\t5", "a bar at the end only");
    // A line with a bar is not a row where no line of dashes is under it.
    assert_eq!(plain_of("a | b\nnot a table | at all"), "a | b\nnot a table | at all");
    assert_eq!(plain_of("| not | a table\nafter"), "| not | a table\nafter");
}

#[test]
fn the_first_line_of_a_message_keeps_the_room_that_it_was_written_with_as_every_other_line_does() {
    assert_eq!(plain_of("  - a\n  - b"), "  - a\n  - b", "two items of a list that is inside another keep their step in the first line too");
    assert_eq!(plain_of("\n\n  x\n    y\n\n"), "  x\n    y", "the blank lines before it go, its own room does not");
    assert_eq!(plain_of("```py\n    indented()\nback()\n```"), "    indented()\nback()", "a block of code that begins inside a line");
    assert_eq!(plain_of("   \n\t\n"), "", "words that are blanks are nothing");
}
