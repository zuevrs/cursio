//! What a report tells of a helper's words is cut between clusters of letters. A helper's last answer is told to its Manager in a `[cursio]` line of at most
//! `REPORT_MAX_CHARS` letters, and what is cut off the end of a longer one is cut where a cluster ends (`graphemes::head`): a flag is two letters, a family of
//! emoji is five, a letter with its accents is several, and a cut in the middle of any of them leaves a part that no one wrote.

use super::*;

/// What the cut of a line that is longer than the limit keeps of it: all but the last letter that the limit allows, which is the ellipsis's.
const KEPT: usize = REPORT_MAX_CHARS - 1;

fn ellipsis(kept: &str) -> String {
    format!("{kept}\u{2026}")
}

#[test]
fn an_answer_that_is_cut_inside_a_flag_is_cut_before_the_flag_and_one_that_has_room_for_it_keeps_it() {
    // The flag of Germany is two letters and one cluster.
    const FLAG: &str = "\u{1F1E9}\u{1F1EA}";
    let tail = "b".repeat(100);

    // The flag begins at the last letter that the cut keeps, so the cut falls between its two letters.
    let torn = clean_report_excerpt(&format!("{}{FLAG}{tail}", "a".repeat(KEPT - 1)));
    assert_eq!(torn, ellipsis(&"a".repeat(KEPT - 1)), "the flag is whole or it is not there");

    // The flag ends at the last letter that the cut keeps: it is whole in the cut.
    let whole = clean_report_excerpt(&format!("{}{FLAG}{tail}", "a".repeat(KEPT - 2)));
    assert_eq!(whole, ellipsis(&format!("{}{FLAG}", "a".repeat(KEPT - 2))), "a flag that fits is kept");
}

#[test]
fn a_family_of_emoji_and_a_letter_with_its_accents_are_whole_in_the_cut_or_gone_from_it() {
    for (name, cluster) in [("a family of emoji", "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}"), ("a letter with three accents", "e\u{301}\u{302}\u{303}")] {
        let said = clean_report_excerpt(&format!("{}{cluster}{}", "a".repeat(KEPT - 1), "b".repeat(100)));
        assert_eq!(said, ellipsis(&"a".repeat(KEPT - 1)), "{name}: it is whole or it is not there");
    }
}