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
    assert_eq!(plain_of("Name | Age\n---|---\nBob | 5"), "Name | Age\nBob | 5", "a table with no bars at its ends loses its line of dashes too");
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
