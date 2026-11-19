//! The look of Droid (`droid.rs`): its mark is drawn for this card and not copied, it takes the ink of the row it stands in, and its words are the ones the first screen already used. No
//! mark and no colour of Factory's is saved here, so the card says `Mono` and none is invented.

use super::*;

fn droid() -> &'static VendorSpec {
    by_key("droid").expect("Droid has a card").spec()
}

#[test]
fn its_mark_is_one_ink_with_a_source_that_says_it_is_drawn_for_the_card_and_its_words_are_droid() {
    let spec = droid();
    assert_eq!(spec.mark.ink, MarkInk::Mono, "no colour of Factory's is saved: nothing is invented for it");
    assert!(spec.mark.source.len() >= 40 && spec.mark.source.contains("original"), "{}", spec.mark.source);
    assert_eq!(spec.logo, "cursio/logo-droid.svg");
    assert_eq!(by_logo(spec.logo), by_key("droid"), "a tile that is handed the logo finds the card");
    assert_eq!((spec.display_name, spec.chip_label), ("Droid", "Droid"));
}

#[test]
fn the_notice_of_the_logos_says_that_the_mark_of_droid_is_drawn_here() {
    let notice = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/logos/NOTICE")).expect("the notice of the logos");
    let paragraph = notice.split("\n\n").find(|paragraph| paragraph.contains("droid.svg")).expect("droid.svg has a paragraph in the notice");
    assert!(paragraph.contains("drawn") && paragraph.to_lowercase().contains("original"), "{paragraph}");
    assert!(!paragraph.to_lowercase().contains("lobe"), "it is not a mark of the set that the other logos come from: {paragraph}");
}

#[cfg(feature = "gui")]
#[test]
fn the_file_of_its_mark_is_registered_whole_in_one_ink_and_holds_nothing_that_is_not_a_drawing() {
    use gpui::AssetSource;
    let held = crate::assets::Assets.load(droid().logo).expect("the loader answers").expect("the mark of Droid is registered");
    let svg = String::from_utf8(held.to_vec()).expect("an SVG is text");
    let on_disk = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/logos/droid.svg")).expect("the file of the mark");
    assert_eq!(svg, on_disk, "the loader holds the file");
    assert!(svg.contains("viewBox=\"0 0 24 24\"") && svg.contains("fill=\"currentColor\""), "one ink, in a box of 24: {svg}");
    // A drawing and nothing else: no picture of another file, no text, no link, no script and no colour of its own.
    for word in ["<image", "<text", "<use", "href", "<script", "<style", "<foreignObject", "fill=\"#", "stroke=\"#", "url("] {
        assert!(!svg.contains(word), "{word} in {svg}");
    }
    assert_eq!(svg.matches("<path").count(), 1, "one path");
}
