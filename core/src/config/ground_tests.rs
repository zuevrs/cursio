//! The keys of the pane's ground (build108): `[terminal] match_program_background` and, as the pack goes on, the others of the look of a pane
//! (`padding_colour`, `selection_round`, `selection_fg`, `selection_bg`). What the file may say, what an empty file says (what the panes have
//! always been), a value that is no value of the key (it is a line of the file's mistakes, as any other), and the template that names each.

use super::*;

#[test]
fn a_file_that_says_nothing_gives_the_panes_their_own_colour_round_a_program() {
    assert!(!Config::default().terminal.match_program_background);
    assert!(!Config::parse("").unwrap().terminal.match_program_background);
    assert!(!Config::parse("[terminal]\nscrollback = 500\n").unwrap().terminal.match_program_background, "the other keys of the table do not turn it on");
}

#[test]
fn match_program_background_is_a_yes_or_a_no_and_a_word_is_a_mistake_on_its_own_line() {
    for (said, on) in [("true", true), ("false", false)] {
        let config = Config::parse(&format!("[terminal]\nmatch_program_background = {said}\n")).unwrap();
        assert_eq!(config.terminal.match_program_background, on, "match_program_background = {said}");
    }
    assert!(Config::parse("[terminal]\nmatch_program_background = \"yes\"\n").is_err(), "a word is not a yes or a no");
    // The file is kept with its other keys, and the mistake is told with the line it is on.
    let text = "[terminal]\nscrollback = 777\nmatch_program_background = \"yes\"\ncopy_on_select = true\n";
    let (config, left_out) = Config::parse_keeping_the_good_keys(text).unwrap();
    assert_eq!((config.terminal.scrollback, config.terminal.copy_on_select, config.terminal.match_program_background), (777, true, false));
    assert_eq!(left_out.len(), 1, "{left_out:?}");
    assert_eq!(left_out[0].line, 3, "the line of the key that is left out: {left_out:?}");
    assert!(left_out[0].key.contains("match_program_background"), "{left_out:?}");
}

#[test]
fn the_template_names_the_key_at_its_default_in_the_table_that_is_about_the_pane_and_it_reads_back() {
    let line = "# match_program_background = false";
    assert_eq!(TEMPLATE.lines().filter(|template| *template == line).count(), 1, "{line}");
    let config = Config::parse(&format!("[terminal]\n{}\n", &line[2..])).unwrap();
    assert!(!config.terminal.match_program_background);
    let at = |key: &str| TEMPLATE.lines().position(|line| line.starts_with(key)).unwrap();
    assert!(at("# [terminal]") < at("# match_program_background") && at("# remote_echo") < at("# match_program_background"));
    assert!(at("# match_program_background") < at("# [window]"));
}

#[test]
fn a_file_that_says_nothing_gives_the_band_the_panes_own_colour_as_it_always_was() {
    assert_eq!(Config::default().terminal.padding_colour, PaddingColour::Background);
    assert_eq!(Config::parse("").unwrap().terminal.padding_colour, PaddingColour::Background);
    assert_eq!(Config::parse("[terminal]\nscrollback = 500\n").unwrap().terminal.padding_colour, PaddingColour::Background);
}

#[test]
fn padding_colour_is_one_of_three_words_and_any_other_word_is_a_mistake_on_its_own_line() {
    // Mended to the NEW fact (b3174): the key has a third word, `extend-always`; the two it had are read as they were.
    for (said, colour) in [("background", PaddingColour::Background), ("extend", PaddingColour::Extend), ("extend-always", PaddingColour::ExtendAlways)] {
        let config = Config::parse(&format!("[terminal]\npadding_colour = \"{said}\"\n")).unwrap();
        assert_eq!(config.terminal.padding_colour, colour, "padding_colour = {said}");
        assert_eq!(colour.word(), said, "the word that Settings writes is the word that is read");
    }
    assert_eq!(Config::parse("[terminal]\npadding_colour = \" Extend \"\n").unwrap().terminal.padding_colour, PaddingColour::Extend, "a word is read in any case");
    assert_eq!(Config::parse("[terminal]\npadding_colour = \"Extend-Always\"\n").unwrap().terminal.padding_colour, PaddingColour::ExtendAlways, "and so is the third");
    assert!(Config::parse("[terminal]\npadding_colour = \"extend_always\"\n").is_err(), "the word is spelt with a dash, as the Ghostty family spells it");
    assert!(Config::parse("[terminal]\npadding_colour = \"extendalways\"\n").is_err());
    assert!(Config::parse("[terminal]\npadding_colour = true\n").is_err(), "a yes is not a colour");
    assert!(Config::parse("[terminal]\npadding_colour = \"\"\n").is_err(), "and an empty word is no word");
    let text = "[terminal]\nscrollback = 777\npadding_colour = \"wide\"\ncopy_on_select = true\n";
    let (config, left_out) = Config::parse_keeping_the_good_keys(text).unwrap();
    assert_eq!((config.terminal.scrollback, config.terminal.copy_on_select, config.terminal.padding_colour), (777, true, PaddingColour::Background));
    assert_eq!(left_out.len(), 1, "{left_out:?}");
    assert_eq!(left_out[0].line, 3, "the line of the key that is left out: {left_out:?}");
    assert!(left_out[0].key.contains("padding_colour"), "{left_out:?}");
    assert!(left_out[0].said.contains("extend"), "the mistake says what the words are: {left_out:?}");
    assert!(left_out[0].said.contains("extend-always"), "all three of them: {left_out:?}");
}

#[test]
fn the_head_has_a_key_of_its_own_that_is_on_where_a_file_says_nothing_and_a_word_is_a_mistake_on_its_own_line() {
    assert!(Config::default().terminal.match_program_head);
    assert!(Config::parse("").unwrap().terminal.match_program_head);
    assert!(Config::parse("[terminal]\nmatch_program_background = true\n").unwrap().terminal.match_program_head, "the band's key does not turn the head's off");
    for (said, on) in [("true", true), ("false", false)] {
        let config = Config::parse(&format!("[terminal]\nmatch_program_head = {said}\n")).unwrap();
        assert_eq!(config.terminal.match_program_head, on, "match_program_head = {said}");
        assert!(!config.terminal.match_program_background, "and the head's key does not turn the band's on");
    }
    assert!(Config::parse("[terminal]\nmatch_program_head = \"no\"\n").is_err(), "a word is not a yes or a no");
    let text = "[terminal]\nscrollback = 777\nmatch_program_head = \"no\"\ncopy_on_select = true\n";
    let (config, left_out) = Config::parse_keeping_the_good_keys(text).unwrap();
    assert_eq!((config.terminal.scrollback, config.terminal.copy_on_select, config.terminal.match_program_head), (777, true, true));
    assert_eq!(left_out.len(), 1, "{left_out:?}");
    assert_eq!(left_out[0].line, 3, "the line of the key that is left out: {left_out:?}");
    assert!(left_out[0].key.contains("match_program_head"), "{left_out:?}");
}

#[test]
fn the_template_names_the_head_key_at_its_default_between_the_band_s_key_and_the_colour_and_it_reads_back() {
    let line = "# match_program_head = true";
    assert_eq!(TEMPLATE.lines().filter(|template| *template == line).count(), 1, "{line}");
    let config = Config::parse(&format!("[terminal]\n{}\n", &line[2..])).unwrap();
    assert!(config.terminal.match_program_head);
    let at = |key: &str| TEMPLATE.lines().position(|line| line.starts_with(key)).unwrap();
    assert!(at("# match_program_background") < at("# match_program_head") && at("# match_program_head") < at("# padding_colour"));
    assert!(TEMPLATE.contains("\"extend-always\""), "the template names the third word of the padding colour");
}

#[test]
fn the_template_names_padding_colour_at_its_default_after_the_key_that_goes_with_it_and_it_reads_back() {
    let line = "# padding_colour = \"background\"";
    assert_eq!(TEMPLATE.lines().filter(|template| *template == line).count(), 1, "{line}");
    let config = Config::parse(&format!("[terminal]\n{}\n", &line[2..])).unwrap();
    assert_eq!(config.terminal.padding_colour, PaddingColour::Background);
    let at = |key: &str| TEMPLATE.lines().position(|line| line.starts_with(key)).unwrap();
    assert!(at("# match_program_background") < at("# padding_colour") && at("# padding_colour") < at("# [window]"));
}

#[test]
fn a_file_that_says_nothing_gives_the_selection_the_looks_own_square_one() {
    for config in [Config::default(), Config::parse("").unwrap(), Config::parse("[terminal]\nscrollback = 500\n").unwrap()] {
        assert!(!config.terminal.selection_round);
        assert_eq!((config.terminal.selection_bg, config.terminal.selection_fg), (None, None));
        assert!(!config.terminal.selection_reverse, "a selection is reversed only where the file says so");
    }
}

#[test]
fn a_colour_is_hash_and_six_or_three_hex_digits_and_the_hash_may_be_left_off() {
    for (text, colour) in [
        ("#264f78", [0x26, 0x4f, 0x78]),
        ("264F78", [0x26, 0x4f, 0x78]),
        ("#fff", [255, 255, 255]),
        ("#0a3", [0x00, 0xaa, 0x33]),
        (" #000000 ", [0, 0, 0]),
    ] {
        assert_eq!(ColourSetting::from_text(text), Some(ColourSetting(colour)), "{text:?}");
    }
    // Everything else is no colour: the wrong length, a sign (`from_str_radix` alone takes one), a space inside, other scripts, an emoji, nothing.
    for text in ["", "#", "#12", "#1234", "#12345", "#1234567", "#+f+f+f", "#-1-1-1", "#ff ff", "#ggg", "red", "#\u{ff11}\u{ff12}\u{ff13}", "#\u{1f468}\u{200d}\u{1f469}", "#e\u{301}ee"] {
        assert_eq!(ColourSetting::from_text(text), None, "{text:?}");
    }
    assert_eq!(ColourSetting([0x26, 0x4f, 0x78]).hex(), "#264f78");
    assert_eq!(ColourSetting::from_text(&ColourSetting([1, 2, 255]).hex()), Some(ColourSetting([1, 2, 255])), "what Settings writes is read back");
}

#[test]
fn the_selection_keys_are_read_and_a_colour_that_is_not_one_is_a_mistake_on_its_own_line_with_the_other_keys_kept() {
    let config = Config::parse("[terminal]\nselection_round = true\nselection_bg = \"#264f78\"\nselection_fg = \"ffffff\"\n").unwrap();
    assert!(config.terminal.selection_round);
    assert_eq!((config.terminal.selection_bg, config.terminal.selection_fg), (Some(ColourSetting([0x26, 0x4f, 0x78])), Some(ColourSetting([255, 255, 255]))));
    assert!(Config::parse("[terminal]\nselection_bg = \"navy\"\n").is_err(), "a name is not a colour");
    assert!(Config::parse("[terminal]\nselection_fg = 255\n").is_err(), "nor is a number");
    assert!(Config::parse("[terminal]\nselection_round = \"yes\"\n").is_err(), "nor is a word a yes");
    let text = "[terminal]\nscrollback = 777\nselection_bg = \"navy\"\nselection_fg = \"#fff\"\ncopy_on_select = true\n";
    let (config, left_out) = Config::parse_keeping_the_good_keys(text).unwrap();
    assert_eq!((config.terminal.scrollback, config.terminal.copy_on_select), (777, true));
    assert_eq!((config.terminal.selection_bg, config.terminal.selection_fg), (None, Some(ColourSetting([255, 255, 255]))), "the good colour is kept");
    assert_eq!(left_out.len(), 1, "{left_out:?}");
    assert_eq!(left_out[0].line, 3, "the line of the key that is left out: {left_out:?}");
    assert!(left_out[0].key.contains("selection_bg") && left_out[0].said.contains("#rrggbb"), "{left_out:?}");
}

#[test]
fn the_template_names_the_selection_keys_in_the_table_of_the_pane_and_each_line_reads_back() {
    let at = |key: &str| TEMPLATE.lines().position(|line| line.starts_with(key)).unwrap();
    assert!(at("# padding_colour") < at("# selection_round") && at("# selection_round") < at("# selection_bg") && at("# selection_bg") < at("# selection_fg"));
    assert!(at("# selection_fg") < at("# [window]"));
    for key in ["selection_round", "selection_bg", "selection_fg", "selection_reverse"] {
        let line = TEMPLATE.lines().find(|line| line.starts_with(&format!("# {key} = "))).unwrap_or_else(|| panic!("the template has no line for {key}"));
        assert!(Config::parse(&format!("[terminal]\n{}\n", &line[2..])).is_ok(), "{line}");
    }
    // The comment lines of the pane's keys are as wide as the rest of the template: 80 columns.
    let (from, to) = (at("# match_program_background") - 6, at("# selection_fg"));
    for line in TEMPLATE.lines().skip(from).take(to + 1 - from) {
        assert!(line.chars().count() <= 80, "{line}");
    }
}
