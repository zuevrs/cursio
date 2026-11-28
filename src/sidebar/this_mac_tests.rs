//! What this Mac is called in a heading of the list of tabs (`this_mac_label`, `build132_rex_small_parity` t2, b649): `This Mac` until the person names it,
//! the name as one line when they do, cut by whole clusters, and never an empty heading.

use super::*;

#[test]
fn no_name_or_a_blank_one_is_this_mac() {
    for named in ["", " ", "   \t ", "\n", "\u{7}\u{1b}"] {
        assert_eq!(this_mac_label(named), this_mac(), "{named:?}");
    }
    assert_eq!(machine_name(None), this_mac(), "the model's own name for it is as it was");
}

#[test]
fn a_name_is_what_the_person_wrote_trimmed() {
    assert_eq!(this_mac_label("Studio"), "Studio");
    assert_eq!(this_mac_label("  Mac mini  "), "Mac mini");
    assert_eq!(this_mac_label("\u{41f}\u{440}\u{438}\u{432}\u{435}\u{442}"), "\u{41f}\u{440}\u{438}\u{432}\u{435}\u{442}");
}

#[test]
fn a_name_is_one_line() {
    assert_eq!(this_mac_label("Studio\nupstairs"), "Studioupstairs", "a line break is no part of a heading");
    assert_eq!(this_mac_label("\u{7}\u{1b}[31mred"), "[31mred", "nor is a control character");
    assert_eq!(this_mac_label("\n\n"), this_mac(), "a name of nothing else is no name");
}

/// The marks that set a stretch of text to run the other way round (`wire::is_turning`) are no control characters, and a name that another program gave this Mac may carry them: a heading that kept
/// them would be set the other way, and with it what stands beside it.
#[test]
fn a_name_has_none_of_the_marks_that_turn_a_line_round() {
    assert_eq!(this_mac_label("Studio\u{202e}upstairs\u{2069}"), "Studioupstairs");
    assert_eq!(this_mac_label("\u{2066}\u{202a} Mac mini \u{202c}"), "Mac mini", "the blanks that they leave at the ends are not shown either");
    assert_eq!(this_mac_label("\u{202e}\u{2069}"), this_mac(), "a name of nothing else is no name");
}

#[test]
fn a_long_name_is_cut_at_a_whole_cluster() {
    let long = "x".repeat(500);
    assert_eq!(this_mac_label(&long).chars().count(), THIS_MAC_NAME_MOST);
    // A family of emoji is one cluster of five chars: a cut that falls in it leaves the whole family out, never a piece of it.
    let family = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}";
    let text = format!("{}{family}", "a".repeat(THIS_MAC_NAME_MOST - 3));
    assert_eq!(this_mac_label(&text), "a".repeat(THIS_MAC_NAME_MOST - 3));
    // A flag is two chars and one cluster.
    let flag = "\u{1F1E8}\u{1F1ED}";
    let text = format!("{}{flag}", "b".repeat(THIS_MAC_NAME_MOST - 1));
    assert_eq!(this_mac_label(&text), "b".repeat(THIS_MAC_NAME_MOST - 1));
    // A name that fits is not touched, a cluster included.
    let fits = format!("{}{flag}", "c".repeat(THIS_MAC_NAME_MOST - 2));
    assert_eq!(this_mac_label(&fits), fits);
}

/// b2734: the start of a long name that is read is cut between clusters too. Where the line is the name with blanks and controls taken out, those are not in its 40 letters but they are in
/// the read (four times as many), so a cluster that falls on the end of the read is in the heading: a flag, a family, a letter with its accent or a key cap is whole there or is not.
#[test]
fn a_name_that_begins_with_blanks_and_controls_is_read_to_a_whole_cluster_and_not_to_a_letter() {
    let before = format!("{}{}", " ".repeat(3 * THIS_MAC_NAME_MOST / 2), "\u{7}".repeat(3 * THIS_MAC_NAME_MOST / 2));
    assert_eq!(before.chars().count(), 3 * THIS_MAC_NAME_MOST);
    crate::testkit::hostile::each_cluster_at_the_cut(THIS_MAC_NAME_MOST, "yyyy", |what, line, kept| {
        assert_eq!(this_mac_label(&format!("{before}{line}")), kept, "{what} on the end of the read of {} letters: {line:?}", 4 * THIS_MAC_NAME_MOST);
    });
}

#[test]
fn a_cut_that_ends_in_a_space_is_trimmed() {
    let text = format!("{} {}", "d".repeat(THIS_MAC_NAME_MOST - 1), "tail");
    assert_eq!(this_mac_label(&text), "d".repeat(THIS_MAC_NAME_MOST - 1), "no space is left at the end");
}

#[test]
fn a_first_cluster_too_long_to_keep_is_no_name() {
    // One letter with a hundred accents on it is ONE cluster of 101 chars: it does not fit, and a heading is never empty.
    let zalgo = format!("a{}", "\u{301}".repeat(100));
    assert_eq!(this_mac_label(&zalgo), this_mac());
}

#[test]
fn a_name_of_20_megabytes_is_read_at_its_start_only() {
    let huge = "e".repeat(20 * 1024 * 1024);
    let started = std::time::Instant::now();
    assert_eq!(this_mac_label(&huge).chars().count(), THIS_MAC_NAME_MOST);
    assert!(started.elapsed() < crate::testkit::slack_for(std::time::Duration::from_secs(5)), "cut, not read twice over: {:?}", started.elapsed());
    // A name that begins with 20 MB of blanks is no name: only the start is read, and it holds nothing.
    let blanks = format!("{}Studio", " ".repeat(20 * 1024 * 1024));
    assert_eq!(this_mac_label(&blanks), this_mac());
}
