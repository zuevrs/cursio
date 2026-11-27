//! An initial is the first whole cluster of a name, and the short word of a computer is made of whole letters: a name that begins with a
//! family of emoji, a flag, a letter with its accent apart from it or a key cap is told by all of it and never by the first `char` of it
//! (b132: `monogram` and `host_labels` took `chars().take(n)`, so a tile of an agent called by a family had one man in it).

use super::*;
use crate::testkit::hostile;

/// What a cut by `char`s tears, and the same cluster in capitals (the letters of a tile are capitals; a mark that joins a letter stays with it).
const CLUSTERS: [(&str, &str, &str); 5] = [
    ("a flag", "\u{1F1F7}\u{1F1FA}", "\u{1F1F7}\u{1F1FA}"),
    ("a family", "\u{1F468}\u{200d}\u{1F469}\u{200d}\u{1F467}\u{200d}\u{1F466}", "\u{1F468}\u{200d}\u{1F469}\u{200d}\u{1F467}\u{200d}\u{1F466}"),
    ("a letter with its accent", "e\u{301}", "E\u{301}"),
    ("a key cap", "1\u{fe0f}\u{20e3}", "1\u{fe0f}\u{20e3}"),
    ("a skin tone", "\u{1F44D}\u{1F3FD}", "\u{1F44D}\u{1F3FD}"),
];

#[test]
fn an_initial_is_the_first_whole_cluster_of_a_word() {
    for (what, cluster, capital) in CLUSTERS {
        // The first of two words, the second of two, both, and a name that is nothing else.
        assert_eq!(monogram(&format!("{cluster}qq rr")), format!("{capital}R"), "{what} begins the first word");
        assert_eq!(monogram(&format!("qq {cluster}rr")), format!("Q{capital}"), "{what} begins the second word");
        assert_eq!(monogram(&format!("{cluster}qq {cluster}rr")), format!("{capital}{capital}"), "{what} begins both");
        assert_eq!(monogram(cluster), capital, "{what} is the whole name");
        // One word says its first two letters: two whole clusters, never more.
        assert_eq!(monogram(&format!("{cluster}qq")), format!("{capital}Q"), "{what}, then a letter");
        assert_eq!(monogram(&format!("q{cluster}q")), format!("Q{capital}"), "a letter, then {what}");
        assert_eq!(monogram(&format!("{cluster}{cluster}q")), format!("{capital}{capital}"), "{what} twice, then a letter");
    }
}

/// A letter of Devanagari and one of Thai: a base and a vowel mark, two `char`s and one cluster. The marks are letters in their own right
/// (`char::is_alphanumeric`), so the name of a computer keeps them in the words its short word is made of.
const KI: &str = "\u{915}\u{93f}";
const KO: &str = "\u{e01}\u{e31}";

#[test]
fn the_short_word_of_a_computer_is_made_of_whole_letters() {
    for letter in [KI, KO] {
        assert!(letter.chars().all(char::is_alphanumeric), "{letter:?}: the premise of these names");
    }
    let one = |name: &str| host_labels(&[name]);
    // The first two letters of one word, where the second is a base and its mark.
    assert_eq!(one(&format!("{KI}{KI}{KI}")), [format!("{KI}{KI}")]);
    assert_eq!(one(&format!("{KO}{KO}{KO}")), [format!("{KO}{KO}")]);
    assert_eq!(one(&format!("\u{915}{KI}")), [format!("\u{915}{KI}")], "a bare base, then a base with its mark");
    // The initials of two words are the first whole letter of each.
    assert_eq!(one(&format!("{KI}x {KO}y")), [format!("{KI}{KO}")]);
    // The same four letters at the start: the first three, whole, and the place in the list.
    let (first, second) = (format!("{KI}{KI}{KI}{KI}1"), format!("{KI}{KI}{KI}{KI}2"));
    assert_eq!(host_labels(&[first.as_str(), second.as_str()]), [format!("{KI}{KI}{KI}1"), format!("{KI}{KI}{KI}2")]);
}

/// The line of a reply that the rail shows is its first 95 letters and an ellipsis, and the cut is where a whole cluster ends: a flag, a family of
/// emoji, a letter with its accent or a key cap that stands at the 95th letter is left out whole and never torn (`last_reply_snippet` took
/// `chars().take(95)`).
#[test]
fn a_long_line_of_a_reply_is_cut_between_whole_clusters() {
    hostile::each_cluster_at_the_cut(95, "yy", |what, line, kept| {
        assert_eq!(last_reply_snippet(line), [format!("{kept}\u{2026}")], "{what} at the 95th letter");
    });
}
