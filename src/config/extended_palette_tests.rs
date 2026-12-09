//! The key `[terminal] extended_palette` (build118 t3): on unless the file says off (the colours 16 to 255 are made from the look; MENDED to the new fact when the default
//! was turned on, as Rex Beta's own rows are on when nothing was saved: a file that says `false` keeps xterm's fixed colours, as it always did), a yes or a no, a word that is
//! neither is a mistake on its own line and the rest of the file is kept, the template names the key at its default in the table it belongs to, and the reference says what
//! it does in the row of that table.

use super::*;

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

#[test]
fn a_file_that_says_nothing_has_colours_16_to_255_made_from_the_look_and_a_saved_off_keeps_xterms() {
    assert!(Config::default().terminal.extended_palette);
    assert!(Config::parse("").unwrap().terminal.extended_palette);
    assert!(Config::parse("[terminal]\nscrollback = 500\n").unwrap().terminal.extended_palette, "the other keys of the table do not turn it off");
    assert!(!Config::parse("[terminal]\nextended_palette = false\n").unwrap().terminal.extended_palette, "a saved choice of off stays off whatever the default is");
    let text = "[terminal]\nextended_palette = false\nextended_palette_dark = true\n";
    let terminal = Config::parse(text).unwrap().terminal;
    assert_eq!((terminal.extended_palette_for(true), terminal.extended_palette_for(false)), (true, false), "a saved word of one family stays as it was written");
}

#[test]
fn extended_palette_is_a_yes_or_a_no_and_a_word_is_a_mistake_on_its_own_line() {
    for (said, on) in [("true", true), ("false", false)] {
        let config = Config::parse(&format!("[terminal]\nextended_palette = {said}\n")).unwrap();
        assert_eq!(config.terminal.extended_palette, on, "extended_palette = {said}");
    }
    assert!(Config::parse("[terminal]\nextended_palette = \"yes\"\n").is_err(), "a word is not a yes or a no");
    assert!(Config::parse("[terminal]\nextended_palette = 1\n").is_err(), "and a number is not one either");
    // The file is kept with its other keys, and the mistake is told with the line it is on.
    let text = "[terminal]\nscrollback = 777\nextended_palette = \"yes\"\ncopy_on_select = true\n";
    let (config, left_out) = Config::parse_keeping_the_good_keys(text).unwrap();
    assert_eq!((config.terminal.scrollback, config.terminal.copy_on_select, config.terminal.extended_palette), (777, true, true), "the word that is left out is not read: the default stands");
    assert_eq!(left_out.len(), 1, "{left_out:?}");
    assert_eq!(left_out[0].line, 3, "the line of the key that is left out: {left_out:?}");
    assert!(left_out[0].key.contains("extended_palette"), "{left_out:?}");
}

#[test]
fn the_template_names_the_key_at_its_default_in_the_terminal_table_and_it_reads_back() {
    let line = "# extended_palette = true";
    assert_eq!(TEMPLATE.lines().filter(|template| *template == line).count(), 1, "{line}");
    let config = Config::parse(&format!("[terminal]\n{}\n", &line[2..])).unwrap();
    assert!(config.terminal.extended_palette, "the line of the template is the default, and it reads back as it");
    let at = |key: &str| TEMPLATE.lines().position(|line| line.starts_with(key)).unwrap();
    assert!(at("# [terminal]") < at("# extended_palette") && at("# selection_fg") < at("# extended_palette"));
    assert!(at("# extended_palette") < at("# [window]"));
}

#[test]
fn the_reference_says_what_the_key_does_in_the_row_of_the_terminal_table() {
    let row = REFERENCE.lines().find(|line| line.starts_with("| `[terminal]` |")).expect("the table has a row for [terminal]");
    for word in [
        "`extended_palette` (on unless the file says off)",
        "colours 16 to 255",
        "Oklab",
        "the 24-bit colours of a program",
        "`Enable extended palette`",
        "`palette-generate`",
    ] {
        assert!(row.contains(word), "the row of [terminal] in REFERENCE.md does not say {word}");
    }
}
