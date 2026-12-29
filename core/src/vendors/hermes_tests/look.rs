//! Item 6, the look: the mark of Hermes Agent in one colour (it was a winged staff that Cursio drew for itself before), the colour the card writes for it (none), and the words that name it.

use super::hermes;
use crate::vendors::MarkInk;

/// The file of the mark, as the repository keeps it.
const MARK: &str = include_str!("../../../../assets/logos/hermes.svg");

#[test]
// Mended to the new fact (the real mark of Hermes Agent): the mark is Lobe Icons' `hermesagent.svg` with its paths joined, and the notice says so. It was a mark drawn for Cursio, and the notice said that.
fn its_mark_is_lobe_icons_hermesagent_with_its_paths_joined_and_is_a_copy_of_no_other_logo_of_the_folder() {
    let folder = crate::testkit::tree::root().join("assets").join("logos");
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
    let line = notice.lines().find(|line| line.contains("hermes.svg")).expect("the NOTICE names the file");
    assert!(line.contains("hermesagent.svg") && line.contains("Lobe Icons") && line.contains("three paths joined into one path"), "the NOTICE says whose it is and what was done to it: {line}");
    assert!(notice.contains("9752d967494e48d8f83f2808feb2b0207bf70997") && !notice.contains("drawn for Cursio"), "the commit it was taken from, and no word that it is a drawing of Cursio's");
}

#[test]
// Mended to the new fact (the real mark of Hermes Agent): no colour is written because the file has no hue of its own. It said that no icon of it was sampled, when the mark was a stand-in.
fn no_colour_is_written_for_it_because_its_mark_has_no_hue_of_its_own() {
    let spec = hermes();
    assert_eq!(spec.mark.ink, MarkInk::Mono);
    assert!(spec.mark.source.contains("Lobe Icons' hermesagent.svg") && spec.mark.source.contains("no hue of its own"), "{:?}", spec.mark.source);
}

#[test]
fn it_is_called_hermes_agent_and_hermes_on_a_chip() {
    let spec = hermes();
    assert_eq!((spec.display_name, spec.chip_label), ("Hermes Agent", "Hermes"));
    assert_eq!(crate::welcome::Agent::from(crate::vendors::by_key("hermes").unwrap()).title(), "Hermes Agent");
}
