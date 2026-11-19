//! How Antigravity looks in the window: its mark is a drawing of Cursio's own, in one colour that takes the colour of the tile it stands in, and the words that name it are one name. Lobe Icons has no
//! mark of this program and Google's is not copied or traced, so the mark says which program runs in a pane and nothing more (`assets/logos/NOTICE` says so too, and this file reads it).

use super::*;

const MARK: &str = include_str!("../../assets/logos/antigravity.svg");
const NOTICE: &str = include_str!("../../assets/logos/NOTICE");

fn card() -> &'static VendorSpec {
    VendorId::Antigravity.spec()
}

#[test]
fn its_mark_is_two_plain_paths_in_one_colour_and_nothing_a_brand_would_hold() {
    assert!(MARK.starts_with("<svg ") && MARK.contains("fill=\"currentColor\""), "one colour, the one that the tile gives it: {MARK}");
    assert_eq!(MARK.matches("<path").count(), 2, "a disc held above a bowl");
    for foreign in ["<image", "href", "<text", "<style", "<defs", "<linearGradient", "<radialGradient", "<mask", "<clipPath", "<filter", "<script", "<use"] {
        assert!(!MARK.contains(foreign), "a mark of Cursio's own drawing is paths only: {foreign}");
    }
    assert!(MARK.len() < 600, "{} bytes", MARK.len());
}

#[test]
fn the_notice_of_the_logos_says_whose_drawing_it_is_and_that_google_s_mark_was_not_copied() {
    let line = NOTICE.lines().find(|line| line.contains("antigravity.svg")).expect("the notice names the file");
    assert!(line.contains("Cursio's own") && line.contains("not copied or traced"), "{line}");
}

#[test]
fn the_card_says_it_is_drawn_in_one_colour_and_why_and_every_name_it_goes_by_finds_that_mark() {
    let card = card();
    assert_eq!(card.logo, "cursio/logo-antigravity.svg");
    assert_eq!(super::by_logo(card.logo), Some(VendorId::Antigravity));
    assert_eq!(card.mark.ink, super::MarkInk::Mono);
    assert!(card.mark.source.contains("Cursio's own drawing"), "{}", card.mark.source);
    // A pane, a chip and a row ask for the mark by the name a program or a person gives, and each of these is this card's.
    for name in ["agy", "antigravity", "Antigravity", "antigravity-cli", "Antigravity CLI", "Google Antigravity"] {
        assert_eq!(super::by_key(name).map(|id| id.spec().logo), Some("cursio/logo-antigravity.svg"), "{name}");
    }
}

#[test]
fn the_words_the_window_uses_for_it_are_one_name() {
    let card = card();
    assert_eq!((card.display_name, card.chip_label), ("Antigravity", "Antigravity"), "a row, a chip and a sentence of the window say the same word");
    // The program is `agy` and the name is not: the window says the name and never the program (`tui_binary` is for starting it).
    assert_ne!(card.display_name, card.tui_binary);
    assert!(card.display_name.chars().count() <= 24, "it fits where a name is cut");
}
