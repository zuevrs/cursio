//! The names that plugin tools are listed under (fix139, b421; the rule is `tool_names.rs`). A name of more than 51 letters is listed short and
//! mapped back at a call; a name that fits is never changed; two names never meet. The hostile cases are the ones that a plugin can write: names
//! that share their first sixty letters, a name written on purpose to be the short form of another, a name of exactly the limit and one letter
//! over it, the longest name that the manifest allows (eighty-eight), and letters that are more than one character.

use super::tool_names::{FITS, full_name, listed, looks_short};
use std::collections::HashSet;

/// A name of `total` letters that starts as a plugin tool does and ends with `tail`.
fn padded(total: usize, tail: &str) -> String {
    let start = "plugin_";
    format!("{start}{}{tail}", "x".repeat(total - start.len() - tail.len()))
}

/// The one name of a list of one.
fn alone(name: &str) -> String {
    listed(&[name], &[]).remove(0)
}

#[test]
fn a_name_that_fits_is_never_changed_and_one_letter_more_is_made_exactly_as_long_as_the_limit() {
    for total in 10..=FITS {
        let name = padded(total, "_ab");
        assert_eq!(alone(&name), name, "a name of {total} letters fits and stays");
    }
    for total in (FITS + 1)..=88 {
        let name = padded(total, "_ab");
        let short = alone(&name);
        assert_eq!(short.chars().count(), FITS, "a name of {total} letters is listed with exactly {FITS}");
        assert!(short.starts_with(&name[..42]), "{short} keeps the first 42 letters of {name}");
        assert_eq!(short.as_bytes()[42], b'_', "{short}");
        assert!(short[43..].bytes().all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte)), "eight letters of hex end {short}");
        assert!(looks_short(&short), "{short} has the shape of a short form");
    }
    // The two that matter most, together: the limit and one over it.
    let (edge, over) = (padded(FITS, "_edge"), padded(FITS + 1, "_edge"));
    let shown = listed(&[&edge, &over], &[]);
    assert_eq!(shown[0], edge);
    assert_ne!(shown[1], over);
    assert_eq!(shown[1].chars().count(), FITS);
}

#[test]
fn two_names_that_share_their_first_sixty_letters_are_listed_apart() {
    let (one, two) = (padded(70, "_one_tool"), padded(70, "_two_tool"));
    assert_eq!(one[..60], two[..60], "the two names agree for sixty letters");
    let shown = listed(&[&one, &two], &[]);
    assert_ne!(shown[0], shown[1], "two long names are two names: {shown:?}");
    assert!(shown.iter().all(|name| name.chars().count() == FITS), "{shown:?}");
    assert_eq!(shown[0][..42], shown[1][..42], "they share the first forty-two letters, and the digest tells them apart");
    // The longest that a manifest allows: forty for the plugin's id, forty for the tool's name.
    let longest = format!("plugin_{}_{}", "a".repeat(40), "b".repeat(40));
    assert_eq!(longest.len(), 88);
    assert_eq!(alone(&longest).chars().count(), FITS);
}

#[test]
fn the_rule_depends_on_the_name_alone_and_not_on_the_order_or_the_rest_of_the_list() {
    let fulls: Vec<String> = (0..12)
        .map(|n| padded(60 + n, &format!("_tool_{n}")))
        .chain((0..5).map(|n| format!("plugin_demo_tool_{n}")))
        .collect();
    let refs: Vec<&str> = fulls.iter().map(String::as_str).collect();
    let together = listed(&refs, &[]);
    for (full, name) in refs.iter().zip(&together) {
        assert_eq!(&alone(full), name, "{full} is listed under the same name beside the others and alone");
    }
    let mut backwards = refs.clone();
    backwards.reverse();
    let mut again = listed(&backwards, &[]);
    again.reverse();
    assert_eq!(again, together, "the order of the list the plugin host gave changes nothing");
    assert_eq!(together.iter().collect::<HashSet<_>>().len(), together.len(), "every listed name is its own: {together:?}");
}

#[test]
fn a_plugin_that_writes_the_short_form_of_another_tool_as_its_own_name_keeps_it_and_the_long_name_takes_the_next_form() {
    let long = padded(70, "_the_long_one");
    let first = alone(&long);
    // A tool whose whole name is the first short form of the long one, on purpose.
    let crafted = first.clone();
    assert!(crafted.chars().count() <= FITS, "the crafted name fits, so it is kept as it is");
    let shown = listed(&[&long, &crafted], &[]);
    assert_eq!(shown[1], crafted, "a name that fits is never changed, whoever wrote it");
    assert_ne!(shown[0], crafted, "the long name does not take what is taken");
    assert_eq!(shown[0].chars().count(), FITS);
    assert_eq!(full_name(&shown[0], &[&long, &crafted], &[]), Some(long.as_str()), "the long name is called by its own");
    assert_eq!(full_name(&crafted, &[&long, &crafted], &[]), Some(crafted.as_str()), "and the other by its own");
    // Without the other tool the long name has its usual form.
    assert_eq!(listed(&[&long], &[]), vec![first.clone()]);
    // A name of the server's own does the same.
    assert_eq!(listed(&[&long], &[first.as_str()])[0], shown[0]);
    // And the next forms may be taken too: the third is the long name's.
    let second = shown[0].clone();
    let third = listed(&[&long, &crafted, &second], &[])[0].clone();
    assert!(third != first && third != second, "{third}");
    assert_eq!(third.chars().count(), FITS);
}

#[test]
fn a_call_is_mapped_back_for_every_tool_by_its_listed_name_and_by_no_other() {
    let fulls: Vec<String> = (0..40)
        .map(|n| if n % 3 == 0 { format!("plugin_demo_tool_{n}") } else { padded(55 + n % 30, &format!("_tool_{n}")) })
        .collect();
    let refs: Vec<&str> = fulls.iter().map(String::as_str).collect();
    let shown = listed(&refs, &[]);
    for (full, name) in refs.iter().zip(&shown) {
        assert!(name.chars().count() <= FITS, "{name}");
        assert_eq!(full_name(name, &refs, &[]), Some(*full), "{name} is {full}");
    }
    assert_eq!(full_name("plugin_nothing_here", &refs, &[]), None, "a name that was never listed is none");
    for full in refs.iter().filter(|full| full.chars().count() > FITS) {
        assert_eq!(full_name(full, &refs, &[]), None, "a full long name was never listed, and goes through as it is");
    }
}

#[test]
fn what_looks_like_a_short_form_is_only_what_has_its_shape() {
    let short = alone(&padded(70, "_shape"));
    assert!(looks_short(&short));
    assert!(!looks_short("plugin_demo_greet"), "a name that is no short form");
    assert!(!looks_short(&padded(70, "_00000000")), "more than the limit");
    assert!(!looks_short(&format!("{}_ABCDEF01", &short[..42])), "capital letters are not the digest's");
    assert!(!looks_short(&format!("{}_abcdefgh", &short[..42])), "g and h are not hex");
    assert!(!looks_short(&format!("{}-abcdef01", &short[..42])), "the underscore is the one that comes before the digest");
    assert!(!looks_short(""));
    assert!(!looks_short("_abcdef01"), "nothing before the underscore is not a name");
}

#[test]
fn letters_that_are_more_than_one_character_are_never_cut_inside() {
    // `e` and the accent that goes on it, forty times: 80 characters, 40 letters.
    let accented = format!("plugin_{}", "e\u{301}".repeat(40));
    // A family of emoji (seven characters, one letter), ten times.
    let family = format!("plugin_{}", "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}\u{200D}\u{1F466}".repeat(10));
    for full in [accented, family] {
        assert!(full.chars().count() > FITS);
        let short = alone(&full);
        assert!(short.chars().count() <= FITS, "{short}");
        let (head, digest) = short.rsplit_once('_').expect("an underscore before the digest");
        assert_eq!(digest.len(), 8);
        assert!(full.starts_with(head), "the kept start is the start of the name: {head}");
        assert_eq!(head, crate::graphemes::head(&full, 42), "and it ends where a whole letter ends");
    }
}
