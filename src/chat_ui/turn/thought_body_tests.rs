//! What a thought says under its line once the line is opened (`thought_body`): the title is in the line, so the words do not begin with it again, as Cursor's `ThinkingLine` has it.

use super::*;

#[test]
fn a_thought_of_one_header_opens_to_the_words_under_it() {
    assert_eq!(thought_body("**Mapping the loader**\n\nI should read how a line is taken."), "I should read how a line is taken.");
    assert_eq!(thought_body("# Mapping the loader\nI should read how a line is taken."), "I should read how a line is taken.");
    assert_eq!(thought_body("\n\n  **Mapping the loader**  \r\n\r\nThe words.\nAnd more words."), "The words.\nAnd more words.", "blank lines and the room round the header are not words");
    assert_eq!(thought_body("**Checking the tests.**\nThe words."), "The words.", "the line has cut the full stop, and it is the same title");
}

#[test]
fn a_thought_that_is_its_header_alone_has_nothing_under_its_line() {
    for header_only in ["**Checking the tests**", "**Checking the tests**\n", "**Checking the tests**\n\n  \n", "# Checking the tests\n"] {
        assert_eq!(thought_body(header_only), "", "{header_only:?}");
    }
}

#[test]
fn a_thought_that_is_not_one_header_and_its_words_keeps_every_word_it_said() {
    // More than one header: the line says the last one, and each is a place of the words.
    let two = "**First**\n\ntext\n\n**Second step**\n\nmore";
    assert_eq!(thought_body(two), two);
    let mixed = "# Plan\ntext\n## Next move\nmore";
    assert_eq!(thought_body(mixed), mixed);
    // No header at the head: nothing is cut, and a header that stands later is not the first line.
    for text in ["Let me think about this.", "Let me think.\n\n**Then this**\n\nand that", "", "  \n "] {
        assert_eq!(thought_body(text), text);
    }
    // A phrase in bold in the middle of words is the title of the line (the last one that came), not the header, so the header is still words.
    let inline = "**Mapping the loader**\n\nI should read **parse.rs** first.";
    assert_eq!(thought_body(inline), inline, "the line says `parse.rs`: the first line is not said there");
}

#[test]
fn a_header_that_is_still_being_written_is_not_cut() {
    for text in ["**Mapping the loa", "**Mapping the loader**\nThe wo", "# Mapping the loader", "#nospace\nwords"] {
        let body = thought_body(text);
        assert!(text.ends_with(body), "{text:?} gives {body:?}: what is left is the end of the words");
    }
    assert_eq!(thought_body("**Mapping the loa"), "**Mapping the loa", "no title yet, so the first line is words");
    assert_eq!(thought_body("# Mapping the loader"), "# Mapping the loader", "a heading that has no end may be half of what it will say");
    assert_eq!(thought_body("**Mapping the loader**\nThe wo"), "The wo", "the title is whole, and the words under it come");
}

#[test]
fn what_is_left_is_always_the_end_of_the_text_and_never_cut_inside_a_character() {
    crate::testkit::hostile::each_cut(0, |text, _| {
        for said in [format!("**{}**\n{text}", text.replace(['*', '\n', '\r'], " ")), format!("# {}\n{text}", text.replace('\n', " ")), text.to_string()] {
            let body = thought_body(&said);
            assert!(said.ends_with(body), "{said:?} gives {body:?}");
        }
    });
}
