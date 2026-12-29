//! How Antigravity looks in the window: its mark is `antigravity.svg` of Lobe Icons (MIT), one path in one colour that takes the colour of the tile it stands in (it was a disc held above a bowl that
//! Cursio drew for itself before), and the words that name it are one name. `assets/logos/NOTICE` says where the mark is from, and this file reads it.

use super::*;

const MARK: &str = include_str!("../../../assets/logos/antigravity.svg");
const NOTICE: &str = include_str!("../../../assets/logos/NOTICE");

fn card() -> &'static VendorSpec {
    VendorId::Antigravity.spec()
}

#[test]
// Mended to the new fact (the real mark of Antigravity): the file is the one path of Lobe Icons' `antigravity.svg`. It was two paths, a disc held above a bowl, that Cursio drew for itself.
fn its_mark_is_one_path_in_one_colour_and_holds_nothing_that_is_not_a_drawing() {
    assert!(MARK.starts_with("<svg ") && MARK.contains("fill=\"currentColor\""), "one colour, the one that the tile gives it: {MARK}");
    assert!(MARK.contains("viewBox=\"0 0 24 24\""), "on the 24 grid: {MARK}");
    assert_eq!(MARK.matches("<path").count(), 1, "the one path of Lobe's file");
    for foreign in ["<image", "href", "<text", "<style", "<defs", "<linearGradient", "<radialGradient", "<mask", "<clipPath", "<filter", "<script", "<use", "<foreignObject", "fill=\"#", "stroke=\"#", "url("] {
        assert!(!MARK.contains(foreign), "a mark of one ink is a path and nothing else: {foreign}");
    }
    assert!(MARK.len() < 600, "{} bytes", MARK.len());
}

#[test]
// Mended to the new fact (the real mark of Antigravity): the notice says that the mark is Lobe Icons' `antigravity.svg`, at the commit that the other later mark is from. It said that the mark was
// Cursio's own drawing and that Google's was not copied or traced.
fn the_notice_of_the_logos_says_that_the_mark_is_lobe_icons_antigravity_svg_and_where_in_its_history() {
    let line = NOTICE.lines().find(|line| line.contains("antigravity.svg")).expect("the notice names the file");
    assert!(line.contains("Lobe Icons") && line.contains("its one path kept as it is"), "{line}");
    assert!(NOTICE.contains("9752d967494e48d8f83f2808feb2b0207bf70997") && NOTICE.contains("under the same MIT licence"), "the commit it was taken from, and its licence");
    assert!(!NOTICE.contains("drawn for Cursio") && !NOTICE.contains("not copied or traced"), "it is nobody's drawing but Lobe's now");
}

#[test]
// Mended to the new fact (the real mark of Antigravity): the card's source says where the mark is from (it said that the mark was Cursio's own drawing).
fn the_card_says_where_the_mark_is_from_and_that_it_has_no_hue_and_every_name_it_goes_by_finds_that_mark() {
    let card = card();
    assert_eq!(card.logo, "cursio/logo-antigravity.svg");
    assert_eq!(super::by_logo(card.logo), Some(VendorId::Antigravity));
    assert_eq!(card.mark.ink, super::MarkInk::Mono);
    assert!(card.mark.source.contains("Lobe Icons' antigravity.svg") && card.mark.source.contains("9752d967494e48d8f83f2808feb2b0207bf70997"), "{}", card.mark.source);
    assert!(!card.mark.source.contains("Cursio's own drawing"), "{}", card.mark.source);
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
