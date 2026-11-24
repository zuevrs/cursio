//! The document of `cursio import --from NAME --json` against its shape file (`cli_contract_tests/shapes/import-from.json`, check 3 of the audit): the keys that `json_of` writes are the keys of
//! the file, for a read that found nothing and for one that found everything that a read can find, `null` for nothing to say. The Mac e2e of the contract compares the file with the real output,
//! so a key that the command gained and the file did not is a fault there and not here, unless this test reads it first.

use super::*;
use crate::cli_contract_tests::shapes_tests::conforms;

/// What the command prints with `--dry-run --json`: the document of `json_of`, and the key that the command adds to it.
fn document(imported: &Imported) -> serde_json::Value {
    let mut value = json_of(imported, Path::new("/home/anna/.config/ghostty/config"));
    value["dry_run"] = serde_json::Value::Bool(true);
    value
}

/// A read in which every field that can be said is said.
fn everything() -> Imported {
    let shade = [0x12, 0x34, 0x56];
    Imported {
        font_family: Some("JetBrains Mono".into()),
        font_size: Some(13.5),
        colours: Some(Palette { fg: shade, bg: shade, cursor: Some(shade), selection_bg: Some(shade), selection_fg: Some(shade), ansi: [shade; 16] }),
        palette_name: Some("Nord".into()),
        scrollback: Some(10_000),
        option_as_meta: Some(true),
        copy_on_select: Some(true),
        cursor_style: Some("beam".into()),
        shell: Some("/bin/zsh".into()),
        working_dir: Some("/work".into()),
        opacity: Some(0.9),
        keybinds_note: vec!["2 entries: Cursio's keys are in Settings, Shortcuts".into()],
        skipped: vec![Skipped { what: "shell (/bin/zsh)".into(), why: "left as it is".into() }],
        notes: vec!["a note".into()],
        warnings: vec!["a warning".into()],
        cursor_shape: Some(CursorShapeSetting::Bar),
        cursor_blink: Some(CursorBlink::Auto),
        cell_width: Some(CellWidth::Percent(110.0)),
        thicken: Some(Thicken::Light),
        option_key: Some(OptionKey::Left),
        cursor_blink_interval: Some(600),
        extended_palette: Some(true),
        padding_x: Some(8.0),
        padding_y: Some(6.0),
        ..Imported::new(Source::Ghostty)
    }
}

#[test]
fn the_document_of_a_read_has_the_keys_of_its_shape_file_whether_it_found_nothing_or_everything() {
    let shape = serde_json::from_str::<serde_json::Value>(include_str!("../cli_contract_tests/shapes/import-from.json")).expect("the shape file is JSON");
    for (what, imported) in [("nothing", Imported::new(Source::Ghostty)), ("everything", everything())] {
        let document = document(&imported);
        let faults = conforms(&shape, &document);
        assert!(faults.is_empty(), "cursio import --from NAME --json against shapes/import-from.json, for a read that found {what}: {faults:#?}\nthe document: {document:#}");
    }
}
