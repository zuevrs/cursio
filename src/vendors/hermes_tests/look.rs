//! Item 6, the look: an original mark in one colour that is nobody else's, the colour the card writes for it (none), and the words that name it.

use super::hermes;
use crate::vendors::MarkInk;
#[cfg(feature = "gui")]
use gpui_kit::AssetSource as _;

/// The file of the mark, as the repository keeps it.
const MARK: &str = include_str!("../../../assets/logos/hermes.svg");

// The assets and the marks are the window's own (`assets.rs`, `mark.rs`): the server that has no window serves and draws none, so only the window's build asks them.
#[cfg(feature = "gui")]
#[test]
fn its_mark_is_a_file_of_one_colour_that_the_assets_serve_under_the_path_of_its_card() {
    let spec = hermes();
    assert_eq!(spec.logo, "cursio/logo-hermes.svg");
    let served = crate::assets::Assets.load(spec.logo).unwrap().unwrap_or_else(|| panic!("{} is not in the assets", spec.logo));
    assert_eq!(std::str::from_utf8(&served).unwrap(), MARK, "the assets serve the file as it is");
    assert!(MARK.contains("fill=\"currentColor\""), "drawn in the colour of the text, as every logo is, so the tabs and the rail can ink it");
    for forbidden in ["#", "<image", "<text", "<script", "<style", "stroke=", "url(", "gradient", "http://www.w3.org/1999/xlink", "href"] {
        assert!(!MARK.contains(forbidden), "a mark of one colour has no {forbidden:?}");
    }
    assert!(MARK.contains("viewBox=\"0 0 24 24\""), "on the 24 grid");
    assert!(MARK.len() < 1_500, "a drawing of a few shapes: {} bytes", MARK.len());
    assert_eq!(crate::mark::auto_logo("Hermes Agent"), Some(spec.logo), "the name of the agent finds it");
    assert_eq!(crate::mark::auto_logo("hermes"), Some(spec.logo), "so does the name of its program");
}

#[test]
fn its_mark_is_drawn_for_cursio_and_is_a_copy_of_no_other_logo_of_the_folder() {
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets").join("logos");
    let mut others = 0;
    for entry in std::fs::read_dir(&folder).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|extension| extension == "svg") && path.file_name().is_some_and(|name| name != "hermes.svg") {
            others += 1;
            let text = std::fs::read_to_string(&path).unwrap();
            assert_ne!(text.trim(), MARK.trim(), "{} is the same drawing", path.display());
        }
    }
    assert!(others >= 10, "the folder was read: {others} other logos");
    let notice = std::fs::read_to_string(folder.join("NOTICE")).unwrap();
    assert!(notice.contains("hermes.svg") && notice.contains("drawn for Cursio"), "the NOTICE says whose it is and that it is nobody else's");
}

#[test]
fn no_colour_is_written_for_it_because_no_icon_of_it_was_sampled() {
    let spec = hermes();
    assert_eq!(spec.mark.ink, MarkInk::Mono);
    assert!(!spec.mark.source.is_empty() && spec.mark.source.contains("none was sampled"), "{:?}", spec.mark.source);
}

#[test]
fn it_is_called_hermes_agent_and_hermes_on_a_chip() {
    let spec = hermes();
    assert_eq!((spec.display_name, spec.chip_label), ("Hermes Agent", "Hermes"));
    assert_eq!(crate::welcome::Agent::from(crate::vendors::by_key("hermes").unwrap()).title(), "Hermes Agent");
}
