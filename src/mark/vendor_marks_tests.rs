//! The marks that the cards of three agents name (`vendors`), asked of the window's own marks and assets: the tab that runs the agent wears the mark of its card, and the file of the mark is the
//! one that the assets serve. They stand with the window's tests because they name `mark` and `assets`; the cards and their facts are the engine's and stay pinned in `vendors`.

use crate::vendors::{MarkInk, VendorId};
#[cfg(feature = "gui")]
use gpui_kit::AssetSource as _;

/// The file of the mark of Hermes Agent, as the repository keeps it.
#[cfg(feature = "gui")]
const MARK: &str = include_str!("../../assets/logos/hermes.svg");

#[cfg(feature = "gui")]
#[test]
fn a_tab_that_runs_devin_wears_the_mark_of_its_card_in_the_colour_of_the_text() {
    assert_eq!(crate::mark::auto_logo("Devin"), Some(VendorId::Devin.spec().logo));
    assert_eq!(crate::mark::auto_logo("devin-cli"), Some(VendorId::Devin.spec().logo));
    assert_eq!(crate::mark::agent_of("my devin"), Some(VendorId::Devin), "a name that has the word is the card's");
    assert_eq!(crate::mark::auto_rgb("devin"), crate::workspace::SHELL_GREY, "the number of a mark with no colour is the grey of a shell");
    let face = crate::widgets::Face::Logo(VendorId::Devin.spec().logo);
    assert_eq!(crate::mark::ink_of(&face, crate::widgets::Tint::from(crate::mark::auto_rgb("devin"))), MarkInk::Mono);
}

#[cfg(feature = "gui")]
#[test]
fn the_file_of_its_mark_is_registered_whole_in_one_ink_and_holds_nothing_that_is_not_a_drawing() {
    use gpui::AssetSource;
    let held = crate::assets::Assets.load(crate::vendors::by_key("droid").expect("Droid has a card").spec().logo).expect("the loader answers").expect("the mark of Droid is registered");
    let svg = String::from_utf8(held.to_vec()).expect("an SVG is text");
    let on_disk = std::fs::read_to_string(crate::testkit::tree::root().join("assets/logos/droid.svg")).expect("the file of the mark");
    assert_eq!(svg, on_disk, "the loader holds the file");
    assert!(svg.contains("viewBox=\"0 0 24 24\"") && svg.contains("fill=\"currentColor\""), "one ink, in a box of 24: {svg}");
    // A drawing and nothing else: no picture of another file, no text, no link, no script and no colour of its own.
    for word in ["<image", "<text", "<use", "href", "<script", "<style", "<foreignObject", "fill=\"#", "stroke=\"#", "url("] {
        assert!(!svg.contains(word), "{word} in {svg}");
    }
    assert_eq!(svg.matches("<path").count(), 1, "one path");
}

// The assets and the marks are the window's own (`assets.rs`, `mark.rs`): the server that has no window serves and draws none, so only the window's build asks them.
#[cfg(feature = "gui")]
#[test]
fn its_mark_is_a_file_of_one_colour_that_the_assets_serve_under_the_path_of_its_card() {
    let spec = crate::vendors::by_key("hermes").expect("a card for Hermes Agent in the registry").spec();
    assert_eq!(spec.logo, "cursio/logo-hermes.svg");
    let served = crate::assets::Assets.load(spec.logo).unwrap().unwrap_or_else(|| panic!("{} is not in the assets", spec.logo));
    assert_eq!(std::str::from_utf8(&served).unwrap(), MARK, "the assets serve the file as it is");
    assert!(MARK.contains("fill=\"currentColor\""), "drawn in the colour of the text, as every logo is, so the tabs and the rail can ink it");
    for forbidden in ["#", "<image", "<text", "<script", "<style", "stroke=", "url(", "gradient", "http://www.w3.org/1999/xlink", "href"] {
        assert!(!MARK.contains(forbidden), "a mark of one colour has no {forbidden:?}");
    }
    assert!(MARK.contains("viewBox=\"0 0 24 24\""), "on the 24 grid");
    // Mended to the new fact (the real mark of Hermes Agent): the file is the portrait of Lobe Icons' `hermesagent.svg`, its three paths joined into one, 19,666 bytes. The pin said that the mark was a drawing of
    // a few shapes under 1,500 bytes (the winged staff that Cursio drew for itself); the size is now the file as it was copied, so a change of the file is a change that this line is mended for.
    assert_eq!(MARK.matches("<path").count(), 1, "the three paths of Lobe's file are joined into one");
    assert_eq!(MARK.len(), 19_666, "the file as it was copied: {} bytes", MARK.len());
    assert_eq!(crate::mark::auto_logo("Hermes Agent"), Some(spec.logo), "the name of the agent finds it");
    assert_eq!(crate::mark::auto_logo("hermes"), Some(spec.logo), "so does the name of its program");
}
