//! The room that a list at the side leaves for other plugins (`slots` of `[[sidebar_lists]]`) and the person's choice of who fills it (`sidebar_add_on` in `[plugin.ID]`): what a manifest may say,
//! what refuses it, how the room travels to a window of another Computer, and how the file's choice is read and written. Nothing runs: these are plain texts and values.

use super::*;
use crate::config::Config;
use crate::config_edit::Pick;

fn luau(extra: &str) -> String {
    format!(
        "id = \"demo\"\nname = \"Demo\"\nversion = \"0.1.0\"\nkind = \"luau\"\nengines = {{ cursio = \"{SINCE}\" }}\ncapabilities = [\"sidebar.list\"]\n[[sidebar_lists]]\nid = \"waiting-first\"\ntitle = \"Waiting first\"\napi = 1\n{extra}"
    )
}

fn config(text: &str) -> Config {
    Config::parse(text).unwrap_or_else(|why| panic!("{text:?}: {why}"))
}

#[test]
fn a_list_names_the_room_it_leaves_in_its_own_entry_and_a_list_that_names_none_has_none() {
    let manifest = crate::plugin_host::parse_manifest(&luau("slots = [\"icon\", \"menu\"]\n"), "demo").expect("a list that leaves room");
    let spec = &offered(&manifest)[0];
    assert_eq!(spec.slots, ["icon", "menu"]);
    assert!(spec.has_slot(SLOT_ICON) && spec.has_slot(SLOT_MENU));

    let plain = crate::plugin_host::parse_manifest(&luau(""), "demo").expect("a list as lists were before the room");
    let spec = &offered(&plain)[0];
    assert!(spec.slots.is_empty() && !spec.has_slot(SLOT_ICON) && !spec.has_slot(SLOT_MENU));

    let icon_only = crate::plugin_host::parse_manifest(&luau("slots = [\"icon\"]\n"), "demo").expect("one room");
    assert!(offered(&icon_only)[0].has_slot(SLOT_ICON) && !offered(&icon_only)[0].has_slot(SLOT_MENU));
}

#[test]
fn a_word_that_is_not_a_room_and_a_room_named_twice_are_refused_in_words_that_say_where() {
    let unknown = crate::plugin_host::parse_manifest(&luau("slots = [\"badge\"]\n"), "demo").expect_err("not a room");
    assert!(unknown.contains("line ") && unknown.contains("`badge`") && unknown.contains("`icon`") && unknown.contains("`menu`"), "{unknown}");
    let twice = crate::plugin_host::parse_manifest(&luau("slots = [\"icon\", \"menu\", \"icon\"]\n"), "demo").expect_err("a room twice");
    assert!(twice.contains("line ") && twice.contains("`icon`") && twice.contains("twice"), "{twice}");
    let not_words = crate::plugin_host::parse_manifest(&luau("slots = [\"\"]\n"), "demo").expect_err("an empty word is not a room");
    assert!(not_words.contains("line "), "{not_words}");
}

#[test]
fn the_room_travels_with_the_list_and_a_server_that_says_nothing_of_it_is_read_as_no_room() {
    let spec = Spec { id: "a".into(), title: "A".into(), api: 1, slots: vec!["icon".into()], ..Spec::default() };
    assert_eq!(serde_json::to_value(&spec).expect("a list as a value")["slots"], serde_json::json!(["icon"]));
    assert!(serde_json::to_value(Spec::default()).expect("a list as a value").get("slots").is_none(), "a list with no room does not write the key");
    let older = serde_json::json!({ "id": "a", "title": "A", "api": 1 });
    assert!(serde_json::from_value::<Spec>(older).expect("a list of an older server").slots.is_empty());
}

#[test]
fn only_a_plugin_whose_table_says_true_is_an_add_on_and_the_file_reads_in_the_order_of_the_ids() {
    let file = config(
        "[plugin.zed]\nsidebar_add_on = true\n[plugin.beta]\nsidebar_add_on = true\n[plugin.off]\nsidebar_add_on = false\n[plugin.word]\nsidebar_add_on = \"true\"\n[plugin.none]\nsidebar_list = \"mine\"\n",
    );
    assert_eq!(add_ons(&file), ["beta", "zed"], "a word, a false and a table with no key are not a choice");
    assert!(add_ons(&Config::default()).is_empty(), "nothing is an add-on until a person says so");
}

#[test]
fn the_switch_writes_the_key_that_the_window_reads_and_leaves_the_rest_of_the_plugins_table_alone() {
    let scratch = crate::testkit::scratch::Scratch::new("add-on-switch");
    let path = scratch.create().join("config.toml");
    std::fs::write(&path, "[plugin.demo]\nsidebar_list = \"mine\"\n").expect("a file to begin with");

    let on = Pick::SidebarAddOn { plugin: "demo".into(), on: true }.changes();
    crate::config_edit::save_in(&path, &on).expect("written");
    let file = config(&std::fs::read_to_string(&path).expect("the file"));
    assert_eq!(add_ons(&file), ["demo"]);
    assert_eq!(chosen(&file).len(), 1, "the list that the person chose is as it was");

    let off = Pick::SidebarAddOn { plugin: "demo".into(), on: false }.changes();
    crate::config_edit::save_in(&path, &off).expect("written");
    let file = config(&std::fs::read_to_string(&path).expect("the file"));
    assert!(add_ons(&file).is_empty(), "the switch turns it off again");
    assert_eq!(chosen(&file).len(), 1, "the list that the person chose is as it was");
}
