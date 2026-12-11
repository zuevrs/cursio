//! The line that stands where a folder that did not open would show what it holds (`The folder did not open: permission was denied`) is one line of a row whose height is fixed: a panel that is too
//! narrow for all of it keeps what comes first, and the whole line is the tooltip's.

use super::*;

#[test]
fn a_line_that_fits_is_shown_whole_and_one_that_does_not_keeps_what_comes_before_the_colon() {
    let words = shut_words(std::io::ErrorKind::PermissionDenied);
    let lead = words.split(':').next().expect("a first part").to_string();
    assert!(lead.len() < words.len(), "the line says the cause after a colon: {words}");
    assert_eq!(note_shown(&words, |text| text.chars().count() <= words.chars().count()), words, "a panel that is wide enough shows all of it");
    assert_eq!(note_shown(&words, |text| text.chars().count() <= lead.chars().count()), lead, "a narrow one leaves the cause out");
    assert_eq!(name_tip(&words, &lead).as_deref(), Some(words.as_str()), "and the tooltip says all of it");
    assert_eq!(name_tip(&words, &words), None, "a line that is shown whole has nothing to add");
}

#[test]
fn a_line_with_no_colon_has_nothing_to_leave_out() {
    assert_eq!(note_shown("and 12 more", |_| false), "and 12 more", "the row's own cut is what takes the end of it");
    assert_eq!(note_shown(&shut_words(std::io::ErrorKind::Other), |_| false), shut_words(std::io::ErrorKind::Other));
}
