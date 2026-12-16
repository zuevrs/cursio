//! Whether a plugin is on is the person's word in the settings file, and the file may say nothing of it, say yes or say no. For a plugin of the person's own folder saying nothing is the same as no: it is off.
//! For a plugin that comes with the app saying nothing is yes, so a no is written down and kept. Either way the last word of the person is what holds: a turn-on is never outweighed by a no that stood from before
//! (an id that both lists name is off: `plugin_included::on_ids`), and a no that was given is not lost by any other edit.

use super::*;
use crate::plugin_included::on_ids;

fn own(text: &str, id: &str, on: bool) -> String {
    let mut doc: DocumentMut = text.parse().expect("a file that reads");
    set_own_plugin_in_doc(&mut doc, id, on).expect("a plugin that can be turned on and off");
    doc.to_string()
}

fn app(text: &str, id: &str, on: bool) -> String {
    let mut doc: DocumentMut = text.parse().expect("a file that reads");
    set_included_plugin_in_doc(&mut doc, id, on).expect("a plugin that can be turned on and off");
    doc.to_string()
}

/// The plugins that the file turns on, where `by_default` are the ones that come with the app and are on of themselves.
fn on(text: &str, by_default: &[&str]) -> Vec<String> {
    let config = Config::parse(text).unwrap_or_else(|why| panic!("{text:?}: {why}"));
    let by_default: Vec<String> = by_default.iter().map(|id| id.to_string()).collect();
    on_ids(&config.plugins.enabled, &config.plugins.disabled, &by_default)
}

#[test]
fn a_plugin_of_the_persons_own_folder_is_off_until_the_file_says_yes_and_a_no_is_the_same_as_nothing() {
    assert!(on("", &[]).is_empty(), "a file that says nothing turns nothing on");
    let yes = own("", "mine", true);
    assert_eq!(on(&yes, &[]), ["mine"], "{yes}");
    let no = own(&yes, "mine", false);
    assert!(on(&no, &[]).is_empty(), "{no}");
    assert!(!no.contains("disabled"), "a no about the person's own plugin is the absence of a yes, and nothing more is written: {no}");
}

#[test]
fn a_yes_for_a_plugin_that_a_no_stood_against_is_a_yes_that_holds() {
    // The no may be from a plugin of the app's of that name that the person turned off, or a line that they wrote.
    let before = "[plugins]\ndisabled = [\"mine\", \"other\"]\n";
    assert!(on(before, &[]).is_empty());
    let after = own(before, "mine", true);
    assert_eq!(on(&after, &[]), ["mine"], "the plugin that was turned on is on: {after}");
    assert_eq!(Config::parse(&after).unwrap().plugins.disabled, ["other"], "only its own no is taken out: {after}");

    // A turn-off asks nothing of the other list, and a turn-on that finds no no changes nothing but `enabled`.
    let off = own(&after, "mine", false);
    assert!(on(&off, &[]).is_empty() && Config::parse(&off).unwrap().plugins.disabled == ["other"], "{off}");
    assert_eq!(own("theme = \"dark\"\n[plugins]\nenabled = [\"mine\"]\n", "mine", true), "theme = \"dark\"\n[plugins]\nenabled = [\"mine\"]\n");
}

#[test]
fn for_a_plugin_of_the_app_nothing_is_yes_and_a_no_is_kept_through_the_edits_of_other_plugins() {
    let none: [&str; 0] = [];
    assert_eq!(on("", &["scenes"]), ["scenes"], "a file that says nothing of it: on");
    let no = app("", "scenes", false);
    assert_eq!(on(&no, &["scenes"]), none, "the person's no: off, and it is written: {no}");

    // Other plugins are turned on and off, and one more of the app's: the no is still there.
    let mut text = no.clone();
    text = own(&text, "mine", true);
    text = app(&text, "more", false);
    text = app(&text, "more", true);
    text = own(&text, "mine", false);
    text = own(&text, "mine", true);
    assert_eq!(on(&text, &["scenes", "more"]), ["mine", "more"], "scenes stays off, as the person said: {text}");

    let yes = app(&text, "scenes", true);
    assert_eq!(on(&yes, &["scenes", "more"]), ["mine", "scenes", "more"], "{yes}");
    assert!(!Config::parse(&yes).unwrap().plugins.disabled.iter().any(|id| id == "scenes"), "a yes after a no leaves no no behind: {yes}");
}

#[test]
fn the_turn_on_that_the_window_and_the_command_write_is_the_one_that_holds() {
    // `apply` is where `Change::SetPluginEnabled` goes: a plugin of the person's own folder (the app's folder is not there in a test) is turned on as `set_own_plugin_in_doc` does it.
    let before = "[plugins]\nenabled = [\"first\"]\ndisabled = [\"mine\"]\n";
    let after = apply(before, &[Change::SetPluginEnabled { id: "mine".to_string(), enabled: true }]).unwrap();
    assert_eq!(on(&after, &[]), ["first", "mine"], "{after}");
    let again = apply(&after, &[Change::SetPluginEnabled { id: "mine".to_string(), enabled: true }]).unwrap();
    assert_eq!(again, after, "a second yes is no change");
    let off = apply(&after, &[Change::SetPluginEnabled { id: "mine".to_string(), enabled: false }]).unwrap();
    assert_eq!(on(&off, &[]), ["first"], "{off}");
}

#[test]
fn a_turn_on_or_a_turn_off_gives_a_plugin_nothing_and_takes_nothing_from_it() {
    // What a plugin is given beyond its own folder (the names in `env`, and `watch`) is the person's own line in `[plugin.ID]`: the turn-on that the window and the command write adds none, changes none and takes none away.
    let granted = "[plugin.mine]\nenv = [\"GITHUB_TOKEN\"]\nwatch = true\n\n[plugin.other]\nenv = [\"LINEAR_API_KEY\"]\n";
    for text in ["", granted] {
        let given = Config::parse(text).unwrap().plugin;
        let turned_on = apply(text, &[Change::SetPluginEnabled { id: "mine".to_string(), enabled: true }]).unwrap();
        assert_eq!(Config::parse(&turned_on).unwrap().plugin, given, "a turn-on gives and takes nothing: {turned_on}");
        let turned_off = apply(&turned_on, &[Change::SetPluginEnabled { id: "mine".to_string(), enabled: false }]).unwrap();
        assert_eq!(Config::parse(&turned_off).unwrap().plugin, given, "nor does a turn-off: {turned_off}");
    }
}
