//! The registration and the permission of a plugin that draws the messages of a Thread (`plugin_host::messages`): what the table may say, the word that Cursio keeps, the switch that is off,
//! and what a plugin is given only when all of it holds.

use super::*;
use crate::plugin_message::{API, Role, SWITCH};

fn raw(extra: &str) -> String {
    format!("id = \"demo\"\nname = \"Demo\"\nversion = \"0.1.0\"\nkind = \"luau\"\nengines = {{ cursio = \"{LUAU_SINCE}\" }}\n{extra}")
}

fn parsed(extra: &str) -> PluginManifest {
    parse_manifest(&raw(extra), "demo").unwrap_or_else(|why| panic!("{extra:?}: {why}"))
}

fn refused(extra: &str) -> String {
    parse_manifest(&raw(extra), "demo").expect_err("the manifest is refused")
}

/// The word and the table, which is what a plugin that draws messages says.
const TABLE: &str = "capabilities = [\"messages\"]\n[messages]\napi = 1\n";

fn switches(manifest: &PluginManifest) -> usize {
    manifest.settings.iter().filter(|row| row.key == SWITCH).count()
}

#[test]
fn a_plugin_that_declares_the_word_and_the_table_is_read_and_gets_a_switch_that_is_off() {
    let manifest = parsed("capabilities = [\"messages\"]\n[messages]\napi = 1\nroles = [\"agent\"]\n");
    assert_eq!(manifest.messages, Some(PluginMessagesSpec { api: 1, roles: vec!["agent".to_string()] }));
    assert_eq!(switches(&manifest), 1);
    let switch = manifest.settings.last().expect("the switch is the last row");
    assert_eq!((switch.key.as_str(), switch.kind, &switch.default), (SWITCH, SettingKind::Switch, &json!(false)));
}

#[test]
fn a_plugin_with_no_table_has_no_switch_and_is_given_nothing() {
    for extra in ["", "capabilities = [\"messages\"]\n"] {
        let manifest = parsed(extra);
        assert_eq!(manifest.messages, None);
        assert_eq!(switches(&manifest), 0, "{extra:?}");
        assert_eq!(messages::grant(&manifest), None, "{extra:?}");
    }
}

#[test]
fn the_table_alone_and_the_word_alone_are_each_not_enough_to_be_given_anything() {
    let manifest = parsed(TABLE);
    assert_eq!(messages::grant(&manifest), Some(messages::Grant { api: API, roles: vec![Role::Agent, Role::User] }));

    // The manifest was read as valid, so these are the guards that the window's choice asks again of what it looks at.
    let mut no_word = manifest.clone();
    no_word.capabilities.clear();
    assert_eq!(messages::grant(&no_word), None);
    let mut program = manifest.clone();
    program.kind = PluginKind::Process;
    assert_eq!(messages::grant(&program), None);
    let mut other_api = manifest.clone();
    other_api.messages.as_mut().expect("the table").api = API + 1;
    assert_eq!(messages::grant(&other_api), None);
}

#[test]
fn the_kinds_of_message_are_the_ones_asked_for_and_both_when_none_is_said() {
    assert_eq!(messages::grant(&parsed(&format!("{TABLE}roles = [\"user\"]\n"))).map(|grant| grant.roles), Some(vec![Role::User]));
    assert_eq!(messages::grant(&parsed(&format!("{TABLE}roles = [\"user\", \"agent\"]\n"))).map(|grant| grant.roles), Some(vec![Role::User, Role::Agent]));
    assert_eq!(messages::grant(&parsed(TABLE)).map(|grant| grant.roles), Some(vec![Role::Agent, Role::User]));
}

#[test]
fn the_word_is_one_that_cursio_keeps_and_the_turn_on_says_what_it_lets_a_plugin_do() {
    assert!(needs::is_enforced(messages::PERMISSION));
    let words = ["messages".to_string(), "panes.read".to_string()];
    assert_eq!(needs::not_enforced(&words), vec!["panes.read"]);
    let manifest = parsed("capabilities = [\"messages\", \"panes.read\"]\n[messages]\napi = 1\n");
    assert_eq!(needs::declares_line(&manifest), Some("Declares: panes.read".to_string()));
    let line = needs::messages_line(&manifest).expect("a plugin that declares the word is told what it lets it do");
    assert!(line.starts_with("Messages: "), "{line}");
    assert_eq!(needs::messages_line(&parsed("")), None);
}

#[test]
fn a_table_is_refused_where_the_plugin_is_not_made_of_code_that_runs_in_the_window() {
    let program = "id = \"demo\"\nname = \"Demo\"\nversion = \"0.1.0\"\nrun = [\"sh\", \"-c\", \"true\"]\ncapabilities = [\"messages\"]\n[messages]\napi = 1\n";
    let why = parse_manifest(program, "demo").expect_err("a program does not draw messages");
    assert!(why.contains("kind `luau`"), "{why}");
}

#[test]
fn a_table_that_does_not_declare_the_word_or_names_another_contract_is_refused_at_its_line() {
    let line_of_table = |text: &str| text.lines().position(|line| line == "[messages]").expect("the table") + 1;

    let text = raw("[messages]\napi = 1\n");
    let why = parse_manifest(&text, "demo").expect_err("no word");
    assert!(why.starts_with(&format!("line {}:", line_of_table(&text))) && why.contains("capabilities = [\"messages\"]"), "{why}");

    for api in [0, 2, 99] {
        let text = raw(&format!("capabilities = [\"messages\"]\n[messages]\napi = {api}\n"));
        let why = parse_manifest(&text, "demo").expect_err("another contract");
        assert!(why.starts_with(&format!("line {}:", line_of_table(&text))) && why.contains(&format!("api = {api}")), "{why}");
    }
}

#[test]
fn the_kinds_of_message_must_be_the_two_and_each_once() {
    assert!(refused(&format!("{TABLE}roles = [\"bot\"]\n")).contains("`bot`"));
    assert!(refused(&format!("{TABLE}roles = [\"agent\", \"agent\"]\n")).contains("twice"));
    assert!(parse_manifest(&raw(&format!("{TABLE}roles = [\"agent\", \"user\"]\n")), "demo").is_ok());
}

#[test]
fn the_table_takes_the_two_keys_and_no_other_and_the_api_is_not_left_out() {
    assert!(refused("capabilities = [\"messages\"]\n[messages]\napi = 1\ncolour = 2\n").contains("colour"));
    assert!(refused("capabilities = [\"messages\"]\n[messages]\nroles = [\"agent\"]\n").contains("`api`"));
}

#[test]
fn a_plugin_cannot_write_the_switch_that_chooses_it() {
    let why = refused(&format!("{TABLE}[[settings]]\nkey = \"messages\"\nlabel = \"Mine\"\nkind = \"switch\"\ndefault = true\n"));
    assert!(why.contains("is the key of the switch"), "{why}");
    // A plugin with no table may keep a setting of that name for itself: nothing reads it as a choice.
    let manifest = parsed("[[settings]]\nkey = \"messages\"\nlabel = \"Mine\"\nkind = \"switch\"\ndefault = true\n");
    assert_eq!(switches(&manifest), 1);
    assert_eq!(messages::grant(&manifest), None);
}

#[test]
fn the_switch_is_the_last_of_the_settings_and_a_plugin_that_has_no_room_for_it_is_refused() {
    let rows = |count: usize| (0..count).map(|at| format!("[[settings]]\nkey = \"k{at}\"\nlabel = \"K{at}\"\nkind = \"switch\"\ndefault = false\n")).collect::<String>();
    let manifest = parsed(&format!("{TABLE}{}", rows(MAX_SETTINGS - 1)));
    assert_eq!(manifest.settings.len(), MAX_SETTINGS);
    assert_eq!(manifest.settings.last().map(|row| row.key.as_str()), Some(SWITCH));
    assert_eq!(switches(&manifest), 1);
    let why = refused(&format!("{TABLE}{}", rows(MAX_SETTINGS)));
    assert!(why.contains("at most 15 settings"), "{why}");
}
