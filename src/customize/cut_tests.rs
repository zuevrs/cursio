//! A line of what a thing says that is cut shows the cut (b1888, his A616): the first row of Customize said `Use only when the user asks you to` and stopped,
//! as if that were the whole sentence. What `clean` takes off ends in an ellipsis that is one of the `most` letters, so the line is never longer than it was;
//! what fits is left as it was.

use super::*;

#[test]
fn a_line_that_is_cut_ends_in_an_ellipsis_and_one_that_fits_is_left_whole() {
    let said = "Use only when the user asks you to review a pull request, and then read every file it touches before saying a word about it";
    assert!(said.chars().count() > MOST_ABOUT);
    let (_, about) = describe(&format!("---\nname: review\ndescription: {said}\n---\nBody"));
    assert!(about.ends_with('\u{2026}'), "the cut is shown: {about}");
    assert!(about.chars().count() <= MOST_ABOUT, "and it is still inside the line: {} letters", about.chars().count());
    let kept = about.trim_end_matches('\u{2026}');
    assert!(said.starts_with(kept), "what stands before the mark is the start of what the file says");
    assert!(!kept.ends_with(' '), "and no space stands before the mark");

    // A line of exactly the most is whole: nothing is taken, so there is no mark.
    let whole = "a".repeat(MOST_ABOUT);
    assert_eq!(clean(&whole, MOST_ABOUT), whole);
    // One letter more is cut, and the mark takes the place of the last one.
    let over = "a".repeat(MOST_ABOUT + 1);
    assert_eq!(clean(&over, MOST_ABOUT), format!("{}\u{2026}", "a".repeat(MOST_ABOUT - 1)));
    // A cluster that would be torn by the cut is left out whole: a family of emoji is one letter, five chars of it.
    let family = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}";
    assert_eq!(clean(&format!("{}{family}", "a".repeat(MOST_ABOUT - 2)), MOST_ABOUT), format!("{}\u{2026}", "a".repeat(MOST_ABOUT - 2)));
    // Nothing is asked for, nothing is said, not even the mark.
    assert_eq!(clean("anything", 0), "");
}
