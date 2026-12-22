//! What a plugin does besides showing scenes, read from its manifest and from the text of its code, and never run.

use super::*;
use crate::plugin_host::discover_one;
use crate::plugin_proto::{PLACE_COMPOSER_LINE, PLACE_PANE_CHIP, PLACE_PANE_MENU};
use crate::thread_theme::support::{Kind, home, plugin, png};
use std::fs;

/// The codes for a plugin of the tests: made in a folder of its own, its manifest changed by `edit` where a test needs a line that the helper does not write.
fn left_behind(kind: Kind, extra: &str, edit: &dyn Fn(String) -> String) -> Vec<String> {
    let home = home("theme-lost");
    let dir = plugin(&home.places.plugins_dir, "demo", kind, extra, &[("dawn", png(4, 3, 10))]);
    let manifest_file = dir.join("plugin.toml");
    let text = fs::read_to_string(&manifest_file).expect("the manifest");
    fs::write(&manifest_file, edit(text)).expect("the manifest is changed");
    let found = discover_one("demo", &dir);
    let manifest = found.manifest.unwrap_or_else(|why| panic!("the plugin reads: {why}"));
    of_plugin(&manifest, &dir)
}

fn same(text: String) -> String {
    text
}

#[test]
fn a_plugin_that_is_a_look_and_nothing_else_leaves_nothing_behind() {
    assert_eq!(left_behind(Kind::Scenes, "", &same), Vec::<String>::new());
    // The window's own choices are the look, not code: a plugin that offers them leaves nothing behind either.
    let steps = "\n[[settings]]\nkey = \"parallax\"\nkind = \"choice\"\ntitle = \"Parallax\"\nchoices = [\"off\", \"normal\"]\ndefault = \"normal\"\n";
    assert_eq!(left_behind(Kind::Scenes, steps, &same), Vec::<String>::new());
}

#[test]
fn luau_code_is_named_and_so_is_each_place_of_the_window_that_its_text_reaches_for() {
    let code = format!("-- fills {PLACE_PANE_CHIP} and {PLACE_COMPOSER_LINE}\nreturn {{}}\n");
    let codes = left_behind(Kind::Luau(code), "", &same);
    assert_eq!(codes, ["code", "chip", "line"]);
    assert!(!codes.contains(&"menu".to_string()), "{PLACE_PANE_MENU} is not in the text");
    // Code that reaches for nothing is still code.
    assert_eq!(left_behind(Kind::Luau("return {}\n".to_string()), "", &same), ["code"]);
}

#[test]
fn a_program_and_what_the_manifest_declares_are_named_in_a_fixed_order_and_once() {
    let extra = "\n[[commands]]\nid = \"go\"\ntitle = \"Go\"\n[[commands]]\nid = \"stop\"\ntitle = \"Stop\"\n[[rail]]\nid = \"chip\"\ntitle = \"Chip\"\n[[panels]]\nid = \"side\"\ntitle = \"Side\"\n";
    let codes = left_behind(Kind::Program, extra, &same);
    assert_eq!(codes, ["program", "commands", "rail", "panels"]);
}

#[test]
fn access_beyond_the_one_word_that_scenes_need_is_named_and_that_word_is_not() {
    let wider = |text: String| text.replace("capabilities = [\"places\"]", "capabilities = [\"places\", \"panes.read\"]");
    assert_eq!(left_behind(Kind::Program, "", &wider), ["program", "access"]);
    assert_eq!(left_behind(Kind::Program, "", &same), ["program"]);
}

#[test]
fn every_surface_that_luau_code_can_fill_through_the_manifest_is_named() {
    let home = home("theme-lost-surfaces");
    let dir = plugin(&home.places.plugins_dir, "demo", Kind::Luau("return {}\n".to_string()), "", &[("dawn", png(4, 3, 10))]);
    let mut manifest = discover_one("demo", &dir).manifest.expect("the plugin reads");
    assert_eq!(of_plugin(&manifest, &dir), ["code"]);
    manifest.blocks.push(Default::default());
    manifest.sidebar_lists.push(Default::default());
    manifest.board_sections.push(Default::default());
    manifest.message_actions.push(Default::default());
    manifest.draft_transforms.push(Default::default());
    let codes = of_plugin(&manifest, &dir);
    assert_eq!(codes, ["code", "blocks", "sidebar_lists", "board_sections", "message_actions", "draft_transforms"]);
    for code in &codes {
        assert!(!words(code).contains("Something else"), "{code} has words of its own");
    }
}

#[test]
fn a_part_that_this_cursio_does_not_know_is_named_as_such() {
    assert_eq!(left_behind(Kind::Scenes, "\n[mystery]\nfrom = \"elsewhere\"\n", &same), ["other"]);
}

#[test]
fn a_setting_that_the_window_does_not_answer_is_code_and_one_that_it_answers_is_not() {
    let both = "\n[[settings]]\nkey = \"parallax\"\nkind = \"choice\"\ntitle = \"Parallax\"\nchoices = [\"off\", \"normal\"]\ndefault = \"normal\"\n[[settings]]\nkey = \"token\"\nkind = \"string\"\ntitle = \"Token\"\ndefault = \"\"\n";
    let codes = left_behind(Kind::Program, both, &same);
    assert_eq!(codes, ["program", "settings"]);
}

#[test]
fn only_the_text_of_luau_files_is_read_and_a_folder_below_the_first_is_read_too() {
    let home = home("theme-lost-folder");
    let dir = plugin(&home.places.plugins_dir, "demo", Kind::Luau("return {}\n".to_string()), "", &[("dawn", png(4, 3, 10))]);
    // A file that is not code and has the words in it says nothing; a file of code one folder down does.
    fs::write(dir.join("notes.txt"), PLACE_PANE_CHIP).expect("a note");
    fs::create_dir_all(dir.join("lib")).expect("a folder of code");
    fs::write(dir.join("lib").join("more.luau"), format!("-- {PLACE_PANE_MENU}\n")).expect("code");
    let manifest = discover_one("demo", &dir).manifest.expect("the plugin reads");
    assert_eq!(of_plugin(&manifest, &dir), ["code", "menu"]);
}

#[test]
fn a_folder_of_very_many_files_of_code_is_cut_short_and_still_answers() {
    let home = home("theme-lost-many");
    let dir = plugin(&home.places.plugins_dir, "demo", Kind::Luau("return {}\n".to_string()), "", &[("dawn", png(4, 3, 10))]);
    fs::create_dir_all(dir.join("many")).expect("a folder of many files");
    for number in 0..(MOST_CODE_FILES + 10) {
        fs::write(dir.join("many").join(format!("f{number}.luau")), "return 1\n").expect("code");
    }
    let manifest = discover_one("demo", &dir).manifest.expect("the plugin reads");
    let codes = of_plugin(&manifest, &dir);
    assert_eq!(codes.first().map(String::as_str), Some("code"));
    assert!(codes.len() <= MOST_LEFT_OUT);
}

#[test]
fn every_code_that_is_written_has_words_and_one_that_is_not_known_is_said_as_it_is() {
    for code in [
        "code", "program", "build", "chip", "line", "menu", "panels", "commands", "rail", "fences", "settings", "pane_actions", "composer_actions", "openers", "tools", "cli", "file_viewers", "messages",
        "blocks", "sidebar_lists", "board_sections", "message_actions", "draft_transforms", "checks_turns", "access", "other",
    ] {
        let said = words(code);
        assert!(!said.is_empty() && !said.contains("Something else"), "{code}: {said}");
    }
    let unknown = words("zzz:new");
    assert!(unknown.contains("zzz:new"), "{unknown}");
    assert!(heading().ends_with(':'));
}
