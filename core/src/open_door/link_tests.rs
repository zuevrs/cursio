//! The link as a question to the window (`Asked::Link`, b2578): `cursio ADDRESS` puts the address that was typed, or that the launcher of a PC handed over for a link pressed in a browser or a
//! tracker, on one line, and the window reads back the very characters. What is pinned is that the line is ONE word whatever the address holds, so that no address can end its question early
//! or begin another, and that what is cut or wrong is nobody's question.

use super::*;

#[test]
fn a_link_is_one_word_on_one_line_and_comes_back_as_it_was_written_whatever_it_holds() {
    for link in [
        "cursio://prompt?text=hello%20world",
        "cursio://prompt?text=a b",
        "cursio://prompt?text=line\nbreak\r\nand\ttab",
        "cursio://prompt?text=100%25%zz%",
        "cursio://prompt?text=\u{2713} done \u{1F600}",
        "cursio://prompt?text=\u{202E}bidi\u{200B}hidden\u{E0041}",
        "cursio://prompt?text=nul\0inside",
        "cursio://prompt?text=\"quoted\" 'single' `tick` $(sub) ; | & > <",
        "  cursio://padded  ",
        "cursio://",
        "x",
    ] {
        let line = question(&Asked::Link(link.to_string()));
        assert!(line.starts_with("link "), "{line:?}");
        assert!(line.is_ascii() && !line[5..].contains(|ch: char| ch.is_whitespace() || ch.is_control()), "one word on one line: {line:?}");
        assert_eq!(parse(&line), Some(Asked::Link(link.to_string())), "{link:?}");
    }
}

#[test]
fn the_letters_of_an_address_stay_as_they_are_and_only_what_could_end_the_word_is_written_as_a_number() {
    assert_eq!(question(&Asked::Link("cursio://prompt?text=a".to_string())), "link cursio://prompt?text=a");
    assert_eq!(question(&Asked::Link("cursio://open?folder=%2Ftmp".to_string())), "link cursio://open?folder=%252Ftmp");
    assert_eq!(question(&Asked::Link("a b\n".to_string())), "link a%20b%0A");
}

#[test]
fn a_question_that_is_cut_or_wrong_is_nobodys_and_the_other_questions_are_as_they_were() {
    for line in ["link", "link ", "link %", "link %2", "link %zz", "link %FF", "link %C3", "link a%E2%80", "links cursio://x", "LINK cursio://x", "linkcursio://x"] {
        assert_eq!(parse(line), None, "{line:?}");
    }
    assert_eq!(parse("link cursio://x"), Some(Asked::Link("cursio://x".to_string())));
    assert_eq!(question(&Asked::Show), "show");
    assert_eq!(question(&Asked::Go(7)), "go 7");
    assert_eq!(parse("show"), Some(Asked::Show));
    assert_eq!(parse("go 7"), Some(Asked::Go(7)));
}

#[test]
fn a_link_fits_the_door_when_its_line_is_under_what_the_window_reads() {
    // A link of letters and signs that an address keeps is written as it is: the five bytes of `link ` and the link, which the line's end follows.
    assert!(link_fits(&"a".repeat(MOST_QUESTION - 6)));
    assert!(!link_fits(&"a".repeat(MOST_QUESTION - 5)));
    // A byte that is written as a number takes three, so a link of those is three times as long on the line.
    assert!(link_fits(&"%".repeat((MOST_QUESTION - 6) / 3)));
    assert!(!link_fits(&"%".repeat(MOST_QUESTION / 3)));
    assert!(link_fits("cursio://prompt?text=hello"));
}
