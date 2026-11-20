//! What `cursio plugin new ID --description TEXT` writes of TEXT in `plugin.toml`: a manifest that a TOML reader reads, and the text as it was given.
//! The quote and the backslash were escaped; a line break, the byte of an escape sequence and the other control characters were not, and a string of
//! TOML ends at the end of its line and holds no control character, so a description that had one made a plugin that `list` showed as invalid.

use super::*;
use crate::plugin_host::parse_manifest;
use crate::testkit::scratch::Scratch;

/// What a person's shell or an agent can hand to `--description`: a line break (a quoted argument may hold one), a carriage return, a tab, the
/// byte of an escape sequence, a bell and a delete, a control character of the Latin-1 table's second block, a zero, and the quote and the
/// backslash that were always escaped (a path of Windows has plenty). None begins or ends with a blank, which the scaffold takes off.
const GIVEN: [&str; 9] = [
    "Counts agents\nand says it twice",
    "A line break\r\nof Windows",
    "tabbed\tcolumns",
    "red \u{1b}[31mtext\u{1b}[0m",
    "a bell\u{7} and a delete\u{7f}",
    "next line\u{85}here",
    "\u{0}a zero first and last\u{0}",
    "say \"hi\" to C:\\Users\\me",
    "a plain one, with an accent: caf\u{e9}",
];

#[test]
fn a_description_with_a_control_character_is_written_so_that_the_manifest_is_read_and_has_the_text_as_it_was_given() {
    let root = Scratch::new("scaffold-description");
    root.create();
    for (number, said) in GIVEN.iter().enumerate() {
        let id = format!("said-{number}");
        let dir = scaffold_plugin(&root, &id, Some(said)).unwrap_or_else(|why| panic!("{said:?}: {why}"));
        let raw = fs::read_to_string(dir.join("plugin.toml")).unwrap();
        let manifest = parse_manifest(&raw, &id).unwrap_or_else(|why| panic!("{said:?} made a manifest that is not read: {why}\n{raw}"));
        assert_eq!(manifest.description, *said, "the text as it was given");
    }
}

#[test]
fn the_manifest_that_is_rendered_is_toml_for_any_text_and_has_the_text_whole() {
    for (name, text) in crate::testkit::hostile::texts().into_iter().chain(GIVEN.iter().map(|text| ("given", text.to_string()))) {
        let raw = render_plugin_toml("demo", &text);
        let value: toml::Value = toml::from_str(&raw).unwrap_or_else(|why| panic!("{name} {text:?}: {why}\n{raw}"));
        assert_eq!(value["description"].as_str(), Some(text.as_str()), "{name}");
        // The rest of the manifest is what it was: the id and the title do not change with the text.
        assert_eq!(value["id"].as_str(), Some("demo"), "{name}");
        assert_eq!(value["commands"][0]["title"].as_str(), Some("Demo: Agent Status"), "{name}");
    }
}
