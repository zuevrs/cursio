//! The look of Droid (`droid.rs`): its mark is Factory's own favicon, converted (it was a robot's head drawn for the card before), it takes the ink of the row it stands in, and its words are the
//! ones the first screen already used. The file has no hue of its own, so the card says `Mono` and no colour is written.

use super::*;

fn droid() -> &'static VendorSpec {
    by_key("droid").expect("Droid has a card").spec()
}

#[test]
// Mended to the new fact (the real mark of Droid): the source says that the mark is Factory's own favicon, converted. It said that the mark was an original drawing of the card.
fn its_mark_is_one_ink_with_a_source_that_says_it_is_factorys_own_favicon_converted_and_its_words_are_droid() {
    let spec = droid();
    assert_eq!(spec.mark.ink, MarkInk::Mono, "the file has no hue of its own: no colour is written for it");
    assert!(spec.mark.source.len() >= 40 && spec.mark.source.contains("Factory's own favicon") && spec.mark.source.contains("converted"), "{}", spec.mark.source);
    assert!(spec.mark.source.contains("https://factory.ai/favicon.svg") && spec.mark.source.contains("2026-11-20"), "where it was taken from, and when: {}", spec.mark.source);
    assert!(!spec.mark.source.contains("original"), "it is no longer an original drawing: {}", spec.mark.source);
    assert_eq!(spec.logo, "cursio/logo-droid.svg");
    assert_eq!(by_logo(spec.logo), by_key("droid"), "a tile that is handed the logo finds the card");
    assert_eq!((spec.display_name, spec.chip_label), ("Droid", "Droid"));
}

#[test]
// Mended to the new fact (the real mark of Droid): the notice says that the mark is Factory's own favicon, converted, a trademark of Factory that is not under the licence of the set. It said that
// the mark was drawn here as an original.
fn the_notice_of_the_logos_says_that_the_mark_of_droid_is_factorys_own_favicon_converted_and_is_not_under_the_licence_of_the_set() {
    let notice = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/logos/NOTICE")).expect("the notice of the logos");
    let paragraph = notice.split("\n\n").find(|paragraph| paragraph.contains("droid.svg")).expect("droid.svg has a paragraph in the notice");
    assert!(paragraph.contains("Factory's own favicon") && paragraph.contains("https://factory.ai/favicon.svg") && paragraph.contains("2026-11-20") && paragraph.contains("converted"), "{paragraph}");
    assert!(paragraph.contains("trademark of Factory") && paragraph.contains("NOT under the MIT licence"), "it is not the set's, and its owner is named: {paragraph}");
    assert!(!paragraph.to_lowercase().contains("original") && !paragraph.contains("drawn"), "it is no drawing of Cursio's: {paragraph}");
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
