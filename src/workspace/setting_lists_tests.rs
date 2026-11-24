//! The pages of values that a command of the palette opens (b3519, `setting_lists.rs`): `Change Terminal font weight...` and `Change sound volume...`. Each page lists the values of one
//! setting with the one in use lit, and a pick hands on what the control of that setting on its Settings page writes. Nothing here pins a word of the window: the rows are found by the
//! command's own title and the values are told apart by the pick each makes.

use super::palette_scene_tests::{find_command, list_is_open, open, palette_says, press, type_words};
use super::setting_lists::values_of;
use super::*;
use crate::config::{FontWeight, SoundVolume};
use crate::palette::Command;
use gpui_kit::TestAppContext;

const LISTS: [Command; 2] = [Command::ChangeFontWeight, Command::ChangeSoundVolume];

#[test]
fn each_list_has_one_value_in_use_and_each_pick_is_written_and_read_back_as_that_value() {
    for command in LISTS {
        let values = values_of(command, &Config::default()).expect("a list");
        assert!(values.len() >= 2, "{command:?}");
        assert_eq!(values.iter().filter(|value| value.on).count(), 1, "one value is in use: {command:?}");
        for value in &values {
            // The pick of a value, given to a file that says nothing, makes the settings say that value: the one in use is the one picked.
            let text = crate::config_edit::apply("", &value.pick.changes()).unwrap();
            let config = Config::parse(&text).unwrap();
            let again = values_of(command, &config).unwrap();
            let in_use: Vec<&Pick> = again.iter().filter(|each| each.on).map(|each| &each.pick).collect();
            assert_eq!(in_use, [&value.pick], "{command:?} after {:?}", value.pick);
        }
    }
}

#[test]
fn a_weight_that_the_file_gives_a_number_of_its_own_is_a_row_while_it_says_so() {
    let config = Config::parse("[font]\nweight = 350\n").unwrap();
    assert_eq!(config.font.weight, FontWeight::Custom(350));
    let values = values_of(Command::ChangeFontWeight, &config).unwrap();
    assert_eq!(values.len(), 4, "the three words and the number");
    assert!(values[3].on && values[3].pick == Pick::FontWeight(FontWeight::Custom(350)));
    assert!(values[..3].iter().all(|value| !value.on), "no word is in use");
}

#[test]
fn only_the_commands_of_the_table_open_a_list_of_values_and_each_has_its_page() {
    for command in Command::ALL {
        let has = values_of(*command, &Config::default()).is_some();
        assert_eq!(has, command.values_page().is_some(), "{command:?}: the page and the values agree");
        assert_eq!(has, LISTS.contains(command), "{command:?}");
        if has {
            assert!(command.opens_a_list(), "{command:?} opens a list, so its row ends in a chevron");
        }
    }
}

/// The row that the keys are on, as the script reads it.
fn lit(said: &str) -> String {
    said.lines().find(|line| line.starts_with("  > ")).unwrap_or_else(|| panic!("a row is lit: {said}")).to_string()
}

#[gpui_kit::test]
fn the_font_weight_list_lights_the_weight_in_use_and_a_pick_hands_on_what_the_page_writes(cx: &mut TestAppContext) {
    let o = open(cx, "[font]\nweight = \"light\"\n");
    find_command(cx, &o, Command::ChangeFontWeight);
    press(cx, &o, "enter");
    let said = palette_says(cx, &o);
    assert!(said.starts_with("palette: values"), "the page of the values: {said}");
    assert!(said.contains("3 results"), "{said}");
    assert!(lit(&said).contains("FontWeight(Light), in use"), "the weight in use is the one that is lit: {said}");
    press(cx, &o, "down");
    assert!(lit(&palette_says(cx, &o)).contains("FontWeight(Regular)"));
    press(cx, &o, "enter");
    assert_eq!(*o.heard.borrow(), [Pick::FontWeight(FontWeight::Regular)]);
    assert!(!list_is_open(cx, &o), "the page is gone");
}

#[gpui_kit::test]
fn the_words_of_a_value_find_it_and_escape_leaves_the_page_without_a_pick(cx: &mut TestAppContext) {
    let o = open(cx, "");
    find_command(cx, &o, Command::ChangeFontWeight);
    press(cx, &o, "enter");
    type_words(cx, &o, "medium");
    let said = palette_says(cx, &o);
    assert!(said.contains("1 result\n"), "{said}");
    assert!(lit(&said).contains("FontWeight(Medium)"), "{said}");
    press(cx, &o, "enter");
    assert_eq!(*o.heard.borrow(), [Pick::FontWeight(FontWeight::Medium)]);
    o.heard.borrow_mut().clear();
    find_command(cx, &o, Command::ChangeFontWeight);
    press(cx, &o, "enter");
    press(cx, &o, "escape");
    assert!(!list_is_open(cx, &o), "Esc leaves");
    assert!(o.heard.borrow().is_empty(), "and picks nothing: {:?}", o.heard.borrow());
}

#[gpui_kit::test]
fn the_sound_volume_list_lights_the_volume_in_use_and_a_pick_hands_on_what_the_page_writes(cx: &mut TestAppContext) {
    let o = open(cx, "[notifications]\nsound_volume = \"loud\"\n");
    find_command(cx, &o, Command::ChangeSoundVolume);
    press(cx, &o, "enter");
    let said = palette_says(cx, &o);
    assert!(said.starts_with("palette: values"), "{said}");
    assert!(lit(&said).contains("SoundVolume(Loud), in use"), "{said}");
    press(cx, &o, "up");
    press(cx, &o, "enter");
    assert_eq!(*o.heard.borrow(), [Pick::SoundVolume(SoundVolume::Normal)]);
    assert!(!list_is_open(cx, &o));
}
