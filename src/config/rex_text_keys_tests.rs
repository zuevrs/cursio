//! The keys that the Rex-list pack (`build116`) adds to `[terminal]` and `[font]`: each is read in every word it has, a wrong value costs that
//! key and not the file (`fix150`: `bad_value_tests.rs` is the rule, this file is its rows for these keys), and a file written for an older
//! Cursio reads as it did.

use super::*;
use crate::config_edit::{self, Pick};
use crate::testkit::small::{load_config as load};

/// The row of the `[terminal]` section of the reference, where each key of this pack is told.
fn terminal_row() -> &'static str {
    crate::testkit::tree::read("docs/REFERENCE.md").lines().find(|line| line.starts_with("| `[terminal]` |")).expect("REFERENCE.md has the row of the [terminal] section")
}

fn terminal(text: &str) -> TerminalConfig {
    Config::parse(text).unwrap().terminal
}

// ---- t1: the Option key by side -------------------------------------------------------------------------------------------------------------

#[test]
fn the_option_key_is_read_in_its_five_words_and_the_words_it_always_had() {
    for (text, key) in [
        ("true", OptionKey::Alt),
        ("false", OptionKey::Special),
        ("\"alt\"", OptionKey::Alt),
        ("\"special\"", OptionKey::Special),
        ("\"left\"", OptionKey::Left),
        ("\"right\"", OptionKey::Right),
        ("\"auto\"", OptionKey::Auto),
        ("\"Left\"", OptionKey::Left),
        ("\" RIGHT \"", OptionKey::Right),
        ("\"both\"", OptionKey::Alt),
        ("\"on\"", OptionKey::Alt),
        ("\"off\"", OptionKey::Special),
        ("\"none\"", OptionKey::Special),
    ] {
        let table = terminal(&format!("[terminal]\noption_as_meta = {text}\n"));
        assert_eq!((table.option(), table.option_as_meta), (key, key != OptionKey::Special), "{text}");
        let above = terminal(&format!("option_as_meta = {text}\n"));
        assert_eq!((above.option(), above.option_as_meta), (key, key != OptionKey::Special), "above the table: {text}");
    }
}

// Mended to the new fact (b1423): a file that says nothing of the key is `auto` now (Alt, except on a key that types a plain sign under Option on the layout in
// use), where it was `alt` for every Option key. A file that WRITES the key keeps what it wrote, `true` too: that is `alt`, as every Cursio has read it.
#[test]
fn a_file_that_says_nothing_is_auto_and_a_file_that_writes_the_key_keeps_it() {
    let table = terminal("");
    assert_eq!((table.option(), table.option_as_meta, table.option_key), (OptionKey::Auto, true, OptionKey::Auto));
    assert_eq!(TerminalConfig::default().option(), OptionKey::Auto);
    assert_eq!(terminal("[terminal]\nscrollback = 500\n").option(), OptionKey::Auto, "other keys of the table do not say it");
    for (text, key) in [("true", OptionKey::Alt), ("\"alt\"", OptionKey::Alt), ("false", OptionKey::Special), ("\"left\"", OptionKey::Left)] {
        assert_eq!(terminal(&format!("[terminal]\noption_as_meta = {text}\n")).option(), key, "{text} is kept");
        assert_eq!(terminal(&format!("option_as_meta = {text}\n")).option(), key, "above the table: {text} is kept");
    }
}

#[test]
fn the_old_yes_or_no_rules_first_so_a_flag_that_only_one_place_flips_is_still_special() {
    // `CURSIO_OPTION_AS_META=0` sets the yes or no and nothing else; the pane goes by `option()`.
    let mut table = terminal("[terminal]\noption_as_meta = \"left\"\n");
    table.option_as_meta = false;
    assert_eq!(table.option(), OptionKey::Special);
    // And a `true` with no side said is Alt, not a Special that nothing asked for.
    let table = TerminalConfig { option_key: OptionKey::Special, ..TerminalConfig::default() };
    assert_eq!(table.option(), OptionKey::Alt);
}

#[test]
fn the_key_inside_the_table_is_read_over_the_one_above_it() {
    let both = terminal("option_as_meta = \"left\"\n[terminal]\noption_as_meta = \"right\"\n");
    assert_eq!(both.option(), OptionKey::Right);
    let above_only = terminal("option_as_meta = \"left\"\n[terminal]\nscrollback = 500\n");
    assert_eq!(above_only.option(), OptionKey::Left);
}

#[test]
fn each_choice_written_by_the_settings_is_read_back_as_itself_and_the_two_old_ones_stay_a_yes_and_a_no() {
    for key in [OptionKey::Alt, OptionKey::Special, OptionKey::Left, OptionKey::Right, OptionKey::Auto] {
        assert_eq!(OptionKey::from_word(key.word()), Some(key), "{key:?}: the word is one it reads");
        let text = config_edit::apply("", &Pick::OptionKey(key).changes()).unwrap();
        assert_eq!(terminal(&text).option(), key, "{key:?}: {text}");
        match key {
            OptionKey::Alt => assert!(text.contains("option_as_meta = true"), "{text}"),
            OptionKey::Special => assert!(text.contains("option_as_meta = false"), "{text}"),
            _ => assert!(text.contains(&format!("option_as_meta = \"{}\"", key.word())), "{text}"),
        }
    }
    // A choice that replaces another in a file that has one: the file has the one key.
    let start = "[terminal]\noption_as_meta = false\ncopy_on_select = true\n";
    let text = config_edit::apply(start, &Pick::OptionKey(OptionKey::Left).changes()).unwrap();
    assert_eq!(text.matches("option_as_meta").count(), 1, "{text}");
    assert_eq!(terminal(&text).option(), OptionKey::Left);
    assert!(terminal(&text).copy_on_select, "the key beside it is kept: {text}");
}

#[test]
fn a_wrong_option_value_costs_that_key_and_not_the_file() {
    for wrong in ["\"sideways\"", "7", "1.5", "[]", "\"\"", "{ left = true }", "\"left right\""] {
        let (config, problem) = load("option-key-wrong", &format!("[terminal]\noption_as_meta = {wrong}\ncopy_on_select = true\n"));
        let problem = problem.unwrap_or_else(|| panic!("{wrong}: the mistake is told"));
        assert!(problem.contains("option_as_meta"), "{wrong}: the line says which key: {problem}");
        assert_eq!(config.terminal.option(), OptionKey::Auto, "{wrong}: the key has its default");
        assert!(config.terminal.copy_on_select, "{wrong}: the key beside it is used");
    }
}

#[test]
fn the_reference_tells_each_word_of_the_option_key() {
    let row = terminal_row();
    for word in [
        "`option_as_meta` says which Option key sends Alt",
        "`\"alt\"`",
        "`\"special\"`",
        "`\"left\"`",
        "`\"right\"`",
        "`\"auto\"`",
        "`\"both\"`",
        "`\"auto\"`, which is what a file that does not say gets",
    ] {
        assert!(row.contains(word), "the row of [terminal] in REFERENCE.md does not say {word}");
    }
}

// ---- t4 ----------------------------------------------------------------------------------------------------

fn weight(text: &str) -> FontWeight {
    Config::parse(&format!("[font]\nweight = {text}\n")).unwrap().font.weight
}

#[test]
fn the_weight_is_read_as_a_word_or_as_a_number_from_100_to_900_in_steps_of_ten() {
    use FontWeight::{Custom, Light, Medium, Regular};
    for (text, want) in [
        ("\"light\"", Light),
        ("\"regular\"", Regular),
        ("\"normal\"", Regular),
        ("\"medium\"", Medium),
        ("\"MEDIUM\"", Medium),
        // The three round numbers are the three words, so a file that says 400 is a file that says regular.
        ("300", Light),
        ("400", Regular),
        ("500", Medium),
        ("350", Custom(350)),
        ("100", Custom(100)),
        ("900", Custom(900)),
        ("450.0", Custom(450)),
        ("\"600\"", Custom(600)),
        ("\" 700 \"", Custom(700)),
        // A step of ten: the nearest.
        ("355", Custom(360)),
        ("354.9", Custom(350)),
        ("404", Regular),
    ] {
        assert_eq!(weight(text), want, "{text}");
    }
}

#[test]
fn a_weight_outside_the_range_is_held_to_it_and_one_that_is_no_weight_is_regular() {
    use FontWeight::{Custom, Regular};
    for (text, want) in [
        ("0", Custom(100)),
        ("-40", Custom(100)),
        ("1000", Custom(900)),
        ("99999999999", Custom(900)),
        ("1e3", Custom(900)),
        ("\"1e3\"", Custom(900)),
        ("\"bold\"", Regular),
        ("\"\"", Regular),
        ("\"nan\"", Regular),
        ("\"inf\"", Regular),
        ("nan", Regular),
        ("inf", Regular),
        ("-inf", Regular),
    ] {
        assert_eq!(weight(text), want, "{text}");
    }
}

#[test]
fn a_weight_of_the_wrong_kind_costs_that_key_and_not_the_file() {
    for wrong in ["true", "[1, 2]", "{ light = true }", "1979-05-27"] {
        let (config, problem) = load("font-weight-wrong", &format!("[font]\nweight = {wrong}\nsize = 15\n"));
        let problem = problem.unwrap_or_else(|| panic!("{wrong}: the mistake is told"));
        assert!(problem.contains("font.weight"), "{wrong}: the line says which key: {problem}");
        assert_eq!(config.font.weight, FontWeight::Regular, "{wrong}: the key has its default");
        assert_eq!(config.font.size, 15.0, "{wrong}: the key beside it is used");
    }
}

// MENDED to the new fact (his A1163d, "the same thing twice"): `weight` is read as it always was and Settings never writes it again (`stroke_weight` is the one row of how thick the strokes are), so what was
// "a number is written as a number" is "a number is read as a number, and a press of the stroke weight takes the key out".
#[test]
fn the_three_words_ask_for_the_numbers_they_always_asked_for_and_a_number_is_read_as_a_number_and_never_written() {
    assert_eq!((FontWeight::Light.number(), FontWeight::Regular.number(), FontWeight::Medium.number()), (300, 400, 500));
    assert_eq!(FontWeight::default(), FontWeight::Regular);
    for (line, want) in [
        ("weight = \"light\"", FontWeight::Light),
        ("weight = \"medium\"", FontWeight::Medium),
        ("weight = 350", FontWeight::Custom(350)),
        ("weight = 100", FontWeight::Custom(100)),
    ] {
        assert_eq!(Config::parse(&format!("[font]\n{line}\n")).unwrap().font.weight, want, "{line}");
    }
    // A press of the stroke weight takes the key out of a file that has it, and the file keeps the rest.
    let text = config_edit::apply("[font]\nweight = \"light\"\nsize = 14\n", &Pick::StrokeWeight(crate::config::StrokeWeight::Thicker).changes()).unwrap();
    assert_eq!(text.matches("weight = \"light\"").count(), 0, "{text}");
    let font = Config::parse(&text).unwrap().font;
    assert_eq!((font.weight, font.size, font.stroke_weight), (FontWeight::Regular, 14.0, Some(crate::config::StrokeWeight::Thicker)), "{text}");
}

#[test]
fn the_reference_says_the_weight_as_a_number_and_the_template_tells_it_in_a_comment() {
    let row = crate::testkit::tree::read("docs/REFERENCE.md").lines().find(|line| line.starts_with("| `[font]` |")).expect("REFERENCE.md has the row of [font]");
    // MENDED to the new fact (his A1163d): the row no longer says that Settings has a `Custom` step, for Settings has no row of its own for the weight; it says it is read while `stroke_weight` is not said.
    for word in ["`weight` is `\"light\"`", "100 to 900", "steps of 10", "nearest step", "while `stroke_weight` is not said"] {
        assert!(row.contains(word), "the row of [font] does not say {word}");
    }
    assert!(!TEMPLATE.lines().any(|line| line.starts_with("# weight = ")), "the template has no line of its own for the older weight");
    assert!(TEMPLATE.contains("weight (\"light\", \"regular\", \"medium\", or a number from 100 to 900"), "the template does not tell the older weight and its numbers");
    assert_eq!(Config::parse("").unwrap().font.weight, FontWeight::Regular, "the default that is written is the one of an empty file");
}

// ---- t5 ----------------------------------------------------------------------------------------------------

#[test]
fn the_blink_has_the_time_it_always_had_until_the_file_says_another() {
    let table = terminal("");
    // MENDED to the new fact (his A1163d, "the same thing twice"): a file with no speed reads `custom`, which is the time of `cursor_blink_interval` (530 ms until the file says another), so a time that is
    // said alone counts; it was `normal`, and the interval of a file was not looked at unless the speed said `custom`.
    assert_eq!((table.cursor_blink_speed, table.cursor_blink_interval, table.blink_half_ms()), (CursorBlinkSpeed::Custom, 530, 530));
    assert_eq!(terminal("[terminal]\ncursor_blink_interval = 1500\n").blink_half_ms(), 1500, "a time said alone counts");
    assert_eq!(terminal("[terminal]\ncursor_blink_speed = \"normal\"\ncursor_blink_interval = 1500\n").blink_half_ms(), 530, "the older word of the speed is read as it always was");
    assert_eq!(terminal("[terminal]\ncursor_blink_speed = \"slow\"\ncursor_blink_interval = 1500\n").blink_half_ms(), 800);
    assert_eq!(terminal("[terminal]\ncursor_blink_speed = \"Fast\"\n").blink_half_ms(), 300);
    assert_eq!(terminal("[terminal]\ncursor_blink_speed = \"custom\"\ncursor_blink_interval = 1500\n").blink_half_ms(), 1500);
    assert_eq!(terminal("[terminal]\ncursor_blink_speed = \"custom\"\n").blink_half_ms(), 530, "custom with no interval is the usual one");
}

#[test]
fn an_interval_out_of_range_is_held_to_it_and_never_makes_a_blink_of_nothing() {
    for (text, want) in [("0", 100), ("99", 100), ("100", 100), ("2000", 2000), ("2001", 2000), ("4294967295", 2000)] {
        let table = terminal(&format!("[terminal]\ncursor_blink_speed = \"custom\"\ncursor_blink_interval = {text}\n"));
        assert_eq!((table.cursor_blink_interval, table.blink_half_ms()), (want, want), "{text}");
    }
}

#[test]
fn a_wrong_blink_value_costs_that_key_and_not_the_file() {
    // A word that is no speed is `normal` with a note (as `cursor_blink` is `off`); a value of the wrong kind is told, and its key has its default.
    assert_eq!(terminal("[terminal]\ncursor_blink_speed = \"warp\"\n").cursor_blink_speed, CursorBlinkSpeed::Normal);
    assert_eq!(terminal("[terminal]\ncursor_blink_speed = 3\n").cursor_blink_speed, CursorBlinkSpeed::Normal);
    assert_eq!(terminal("[terminal]\ncursor_blink_speed = true\n").cursor_blink_speed, CursorBlinkSpeed::Normal);
    for wrong in ["\"fast\"", "-5", "5.5", "[500]", "true", "{ ms = 500 }"] {
        let (config, problem) = load("blink-interval-wrong", &format!("[terminal]\ncursor_blink_interval = {wrong}\ncopy_on_select = true\n"));
        let problem = problem.unwrap_or_else(|| panic!("{wrong}: the mistake is told"));
        assert!(problem.contains("cursor_blink_interval"), "{wrong}: the line says which key: {problem}");
        assert_eq!(config.terminal.cursor_blink_interval, 530, "{wrong}: the key has its default");
        assert!(config.terminal.copy_on_select, "{wrong}: the key beside it is used");
    }
}

#[test]
// MENDED to the new fact (his A1163d, "the same thing twice"): Settings writes the time alone and takes the older word of the speed out of the file; the words are still read.
fn the_time_the_settings_write_is_read_back_and_a_press_of_it_takes_the_older_word_of_the_speed_out_of_the_file() {
    for (word, speed) in [("slow", CursorBlinkSpeed::Slow), ("normal", CursorBlinkSpeed::Normal), ("fast", CursorBlinkSpeed::Fast), ("custom", CursorBlinkSpeed::Custom)] {
        assert_eq!(CursorBlinkSpeed::from_word(word), Some(speed));
    }
    let text = config_edit::apply("[terminal]\ncursor_blink_speed = \"slow\"\ncopy_on_select = true\n", &Pick::CursorBlinkInterval(650).changes()).unwrap();
    let table = terminal(&text);
    assert_eq!((table.cursor_blink_speed, table.cursor_blink_interval, table.blink_half_ms()), (CursorBlinkSpeed::Custom, 650, 650), "{text}");
    assert!(table.copy_on_select, "the key beside it is kept: {text}");
    assert_eq!(text.matches("cursor_blink_speed").count(), 0, "the older word is gone: {text}");
    let alone = config_edit::apply("", &Pick::CursorBlinkInterval(650).changes()).unwrap();
    assert_eq!((terminal(&alone).blink_half_ms(), alone.matches("cursor_blink_speed").count()), (650, 0), "{alone}");
}

#[test]
fn the_reference_and_the_template_say_the_two_blink_keys_and_their_defaults() {
    let row = crate::testkit::tree::read("docs/REFERENCE.md").lines().find(|line| line.starts_with("| `[terminal]` |")).expect("REFERENCE.md has the row of [terminal]");
    for word in ["`cursor_blink_speed`", "`cursor_blink_interval`", "100 to 2000", "530 ms lit", "slow is 800 ms and fast 300 ms", "stays lit"] {
        assert!(row.contains(word), "the row of [terminal] does not say {word}");
    }
    // MENDED to the new fact (his A1163d): the template has the time as a line of its own and speaks of the older word in a comment, not as a line that a person would copy.
    assert!(TEMPLATE.contains("# cursor_blink_interval = 530"), "the template does not say the time");
    assert!(!TEMPLATE.contains("# cursor_blink_speed =") && TEMPLATE.contains("the word cursor_blink_speed"), "the older word is told in a comment and is no line of the template");
    let empty = Config::parse("").unwrap();
    assert_eq!((empty.terminal.cursor_blink_speed, empty.terminal.cursor_blink_interval), (CursorBlinkSpeed::Custom, 530));
}

// ---- t6 ----------------------------------------------------------------------------------------------------

#[test]
fn the_flash_of_a_copy_is_on_until_the_file_says_not() {
    assert!(terminal("").copy_flash && TerminalConfig::default().copy_flash);
    assert!(!terminal("[terminal]\ncopy_flash = false\n").copy_flash);
    assert!(terminal("[terminal]\ncopy_flash = true\n").copy_flash);
    for wrong in ["\"off\"", "0", "[]", "{ a = 1 }"] {
        let (config, problem) = load("copy-flash-wrong", &format!("[terminal]\ncopy_flash = {wrong}\ncopy_on_select = true\n"));
        let problem = problem.unwrap_or_else(|| panic!("{wrong}: the mistake is told"));
        assert!(problem.contains("copy_flash"), "{wrong}: {problem}");
        assert!(config.terminal.copy_flash, "{wrong}: the key has its default");
        assert!(config.terminal.copy_on_select, "{wrong}: the key beside it is used");
    }
    let text = config_edit::apply("", &Pick::CopyFlash(false).changes()).unwrap();
    assert!(!terminal(&text).copy_flash && text.contains("copy_flash = false"), "{text}");
}

#[test]
fn the_reference_and_the_template_say_the_copy_flash() {
    let row = crate::testkit::tree::read("docs/REFERENCE.md").lines().find(|line| line.starts_with("| `[terminal]` |")).expect("REFERENCE.md has the row of [terminal]");
    for word in ["`copy_flash` (on unless turned off)", "0.7 s"] {
        assert!(row.contains(word), "the row of [terminal] does not say {word}");
    }
    assert!(TEMPLATE.contains("# copy_flash = true"), "the template does not say the usual");
}

// ---- t7 ----------------------------------------------------------------------------------------------------

#[test]
fn a_tab_goes_by_the_title_the_program_sets_until_the_file_says_generated() {
    assert_eq!(terminal("").tab_title, TabTitle::Shell, "today's names: the program's own title, when it has set one");
    assert_eq!(terminal("[terminal]\ntab_title = \"generated\"\n").tab_title, TabTitle::Generated);
    assert_eq!(terminal("[terminal]\ntab_title = \"GENERATED\"\n").tab_title, TabTitle::Generated);
    assert_eq!(terminal("[terminal]\ntab_title = \" shell \"\n").tab_title, TabTitle::Shell);
    // A word that is neither is `shell` with a note; a value of another kind is `shell` too.
    assert_eq!(terminal("[terminal]\ntab_title = \"prompt\"\n").tab_title, TabTitle::Shell);
    assert_eq!(terminal("[terminal]\ntab_title = 4\n").tab_title, TabTitle::Shell);
    assert_eq!(terminal("[terminal]\ntab_title = true\ncopy_on_select = true\n").tab_title, TabTitle::Shell);
    for title in [TabTitle::Shell, TabTitle::Generated] {
        assert_eq!(TabTitle::from_word(title.word()), Some(title));
        let text = config_edit::apply("", &Pick::TabTitle(title).changes()).unwrap();
        assert_eq!(terminal(&text).tab_title, title, "{text}");
    }
}

#[test]
fn the_reference_and_the_template_say_the_tab_title_and_what_still_wins() {
    let row = crate::testkit::tree::read("docs/REFERENCE.md").lines().find(|line| line.starts_with("| `[terminal]` |")).expect("REFERENCE.md has the row of [terminal]");
    for word in ["`tab_title`", "`\"shell\"`", "`\"generated\"`", "`cursio name`"] {
        assert!(row.contains(word), "the row of [terminal] does not say {word}");
    }
    assert!(TEMPLATE.contains("# tab_title = \"shell\""), "the template does not say the usual");
}

// ---- t8 ----------------------------------------------------------------------------------------------------

#[test]
fn the_palette_is_forced_only_when_the_file_says_so() {
    assert!(!terminal("").force_palette && !TerminalConfig::default().force_palette);
    assert!(terminal("[terminal]\nforce_palette = true\n").force_palette);
    assert!(!terminal("[terminal]\nforce_palette = false\n").force_palette);
    for wrong in ["\"on\"", "1", "[true]", "{ on = true }"] {
        let (config, problem) = load("force-palette-wrong", &format!("[terminal]\nforce_palette = {wrong}\ncopy_on_select = true\n"));
        let problem = problem.unwrap_or_else(|| panic!("{wrong}: the mistake is told"));
        assert!(problem.contains("force_palette"), "{wrong}: {problem}");
        assert!(!config.terminal.force_palette, "{wrong}: the key has its default");
        assert!(config.terminal.copy_on_select, "{wrong}: the key beside it is used");
    }
    let text = config_edit::apply("", &Pick::ForcePalette(true).changes()).unwrap();
    assert!(terminal(&text).force_palette && text.contains("force_palette = true"), "{text}");
}

#[test]
fn the_reference_and_the_template_say_the_forced_palette_and_what_it_leaves_alone() {
    let row = terminal_row();
    for word in ["`force_palette` (off unless turned on)", "Oklab", "minimum contrast", "stays hidden", "never changed"] {
        assert!(row.contains(word), "the row of [terminal] does not say {word}");
    }
    assert!(TEMPLATE.contains("# force_palette = false"), "the template does not say the usual");
}
