//! The tags that wrap a line or a block of words and draw nothing in the window (`div`, `p`, `center`, `font`, the headings): Copy and Find read the words and leave the tags off, as they do for `<b>` and `<kbd>`.

use super::*;

#[test]
fn a_tag_that_wraps_words_and_draws_nothing_is_left_off_where_it_has_its_pair() {
    assert_eq!(plain_of("<div>alpha beta</div>"), "alpha beta");
    assert_eq!(plain_of("<div align=\"center\">alpha</div> and <p>beta</p>"), "alpha and beta");
    assert_eq!(plain_of("<h2 align=\"center\">The title</h2>"), "The title");
    assert_eq!(plain_of("<center><font size=\"2\">small words</font></center>"), "small words");
}

#[test]
fn a_tag_that_nothing_answers_is_words_as_it_was_written() {
    assert_eq!(plain_of("press <p> to go on and <div> again"), "press <p> to go on and <div> again");
    assert_eq!(plain_of("a <h1 and b> c"), "a <h1 and b> c");
}

#[test]
fn the_tags_of_a_block_that_stand_on_lines_of_their_own_are_no_words_and_what_is_between_them_is() {
    let readme = "<div align=\"center\">\n  <h1>The title</h1>\n  <p>One line about it.</p>\n</div>\n\nThe text after.";
    assert_eq!(plain_of(readme).trim(), "The title\n  One line about it.\n\nThe text after.");
}
