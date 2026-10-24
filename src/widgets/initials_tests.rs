//! The letters of a tile are counted as a person counts them, a whole cluster for each (b157: `tile_painted` counted `char`s, so a name
//! that begins with a lone family of emoji (seven `char`s) or a flag (two) was set as two letters, in the smaller size).

use super::*;

/// What a count of `char`s gets wrong: a family, a flag, a letter with its accent apart from it, a key cap and a skin tone.
const CLUSTERS: [(&str, &str); 5] = [
    ("a family", "\u{1F468}\u{200d}\u{1F469}\u{200d}\u{1F467}\u{200d}\u{1F466}"),
    ("a flag", "\u{1F1F7}\u{1F1FA}"),
    ("a letter with its accent apart from it", "e\u{301}"),
    ("a key cap", "1\u{fe0f}\u{20e3}"),
    ("a skin tone", "\u{1F44D}\u{1F3FD}"),
];

#[test]
fn a_cluster_is_one_letter_however_many_chars_it_is_made_of() {
    for (what, cluster) in CLUSTERS {
        assert!(cluster.chars().count() > 1, "{what}: the premise of this test");
        assert_eq!(letters_count(cluster), 1, "{what} alone");
        assert_eq!(letters_count(&format!("{cluster}{cluster}")), 2, "{what} twice");
        assert_eq!(letters_count(&format!("{cluster}A")), 2, "{what}, then a letter");
        assert_eq!(letters_count(&format!("A{cluster}")), 2, "a letter, then {what}");
    }
    // Two different clusters are two letters, and a letter of a plain name is one.
    assert_eq!(letters_count(&format!("{}{}", CLUSTERS[0].1, CLUSTERS[1].1)), 2);
    assert_eq!(letters_count("A"), 1);
    assert_eq!(letters_count("AI"), 2);
    assert_eq!(letters_count("\u{416}\u{44f}"), 2, "two letters of Cyrillic");
    assert_eq!(letters_count(""), 0);
}

/// What the count is for: a tile that holds one cluster is set as one letter (0.56 of the disc, or the floor of a small disc), as a
/// tile that holds `A` is, and a tile that holds two as two.
#[test]
fn a_tile_that_holds_one_cluster_is_set_in_the_size_of_one_letter() {
    for disc in [16.0_f32, 20.0, 22.0, 28.0, 32.0, 40.0] {
        for (what, cluster) in CLUSTERS {
            assert_eq!(initials_size(disc, letters_count(cluster)), initials_size(disc, letters_count("A")), "{what} on a disc of {disc}");
            assert_ne!(initials_size(disc, letters_count(cluster)), initials_size(disc, letters_count("AB")), "{what} is not two letters on a disc of {disc}");
        }
        assert_eq!(initials_size(disc, letters_count(&format!("{}{}", CLUSTERS[0].1, CLUSTERS[1].1))), initials_size(disc, letters_count("AB")), "two clusters on a disc of {disc}");
    }
}
