//! The key `[terminal] app_links` (build186, l1): how a click on a link that opens another program is answered. `ask` until the file says otherwise, three
//! words, a word that is none is `ask` (the safest answer, with a note: a link is not a reason to refuse the whole file), the template names the key at
//! its default in the table it belongs to, and the reference says what it does. And the kinds that were answered `Always open this kind` to, which are
//! the layout file's (`State::trusted_link_schemes`): written in the order they were trusted, no key when there are none, read from a layout that
//! has none, and kept by a save of another process unless this one changed them.

use super::*;
use serde_json::json;

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

#[test]
fn a_file_that_says_nothing_asks_first() {
    assert_eq!(Config::default().terminal.app_links, AppLinks::Ask);
    assert_eq!(Config::parse("").unwrap().terminal.app_links, AppLinks::Ask);
    assert_eq!(Config::parse("[terminal]\nscrollback = 500\n").unwrap().terminal.app_links, AppLinks::Ask, "the other keys of the table do not move it");
}

#[test]
fn the_three_words_are_read_in_any_case_and_written_back_by_their_own_word() {
    for (said, setting) in [("ask", AppLinks::Ask), ("ASK", AppLinks::Ask), ("always", AppLinks::Always), ("Never", AppLinks::Never), (" never ", AppLinks::Never)] {
        let config = Config::parse(&format!("[terminal]\napp_links = \"{said}\"\n")).unwrap();
        assert_eq!(config.terminal.app_links, setting, "app_links = {said:?}");
    }
    for setting in [AppLinks::Ask, AppLinks::Always, AppLinks::Never] {
        assert_eq!(AppLinks::from_word(setting.word()), Some(setting), "{setting:?} reads back from the word it is written with");
    }
    assert_eq!(AppLinks::from_word("yes"), None);
    assert_eq!(AppLinks::from_word(""), None);
}

#[test]
fn a_word_that_is_none_asks_first_and_the_rest_of_the_file_is_kept() {
    for bad in ["\"yes\"", "\"open\"", "3", "true", "\"\""] {
        let config = Config::parse(&format!("[terminal]\nscrollback = 777\napp_links = {bad}\ncopy_on_select = true\n")).unwrap();
        assert_eq!(config.terminal.app_links, AppLinks::Ask, "app_links = {bad}: the safest answer, not an open door");
        assert_eq!((config.terminal.scrollback, config.terminal.copy_on_select), (777, true), "the other keys are read");
    }
}

#[test]
fn the_template_names_the_key_at_its_default_in_the_terminal_table_and_it_reads_back() {
    let line = "# app_links = \"ask\"";
    assert_eq!(TEMPLATE.lines().filter(|template| *template == line).count(), 1, "{line}");
    let config = Config::parse(&format!("[terminal]\n{}\n", &line[2..])).unwrap();
    assert_eq!(config.terminal.app_links, AppLinks::Ask);
    let at = |key: &str| TEMPLATE.lines().position(|line| line.starts_with(key)).unwrap();
    assert!(at("# [terminal]") < at("# app_links"), "the key is in the terminal table");
    assert!(at("# app_links") < at("# [window]"), "and before the next table");
}

#[test]
fn the_reference_says_what_the_key_does_in_the_row_of_the_terminal_table() {
    let row = REFERENCE.lines().find(|line| line.starts_with("| `[terminal]` |")).expect("the table has a row for [terminal]");
    for word in ["`app_links` (`ask` unless the file says otherwise)", "`always` or `never`", "`vscode://`", "`javascript:`", "`trusted_link_schemes`"] {
        assert!(row.contains(word), "the row of [terminal] in REFERENCE.md does not say {word}");
    }
}

#[test]
fn the_kinds_that_are_trusted_are_kept_in_the_layout_file_in_their_order_and_none_writes_no_key() {
    let state = State { trusted_link_schemes: vec!["vscode".into(), "slack".into()], ..State::default() };
    let text = serde_json::to_string(&state).unwrap();
    assert!(text.contains(r#""trusted_link_schemes":["vscode","slack"]"#), "{text}");
    assert_eq!(serde_json::from_str::<State>(&text).unwrap().trusted_link_schemes, ["vscode", "slack"], "they come back as they were written");
    assert!(!serde_json::to_string(&State::default()).unwrap().contains("trusted_link_schemes"), "no kinds: no key");
    // A layout from before the key has none, and one with something else under it is no layout at all, as for every other key.
    assert!(serde_json::from_str::<State>(r#"{"server_id":7,"active":0,"tabs":[]}"#).unwrap().trusted_link_schemes.is_empty());
}

#[test]
fn a_save_keeps_the_kinds_that_another_process_wrote_unless_this_one_changed_them() {
    let kinds = |list: &[&str]| json!({ "trusted_link_schemes": list });
    // This process did not change them (known = ours): what the file has now stands, so a kind that another window of this Mac added is not lost.
    let merged = merged_layout(&kinds(&["vscode"]), &kinds(&["vscode"]), &kinds(&["vscode", "slack"])).unwrap();
    assert_eq!(merged["trusted_link_schemes"], json!(["vscode", "slack"]));
    // This process added one: its list is written.
    let merged = merged_layout(&kinds(&["vscode"]), &kinds(&["vscode", "ssh"]), &kinds(&["vscode"])).unwrap();
    assert_eq!(merged["trusted_link_schemes"], json!(["vscode", "ssh"]));
    // This process took one away: its list is written, and the kind is gone from the file.
    let merged = merged_layout(&kinds(&["vscode", "slack"]), &kinds(&["slack"]), &kinds(&["vscode", "slack"])).unwrap();
    assert_eq!(merged["trusted_link_schemes"], json!(["slack"]));
    // This process took the last one away: an empty list writes no key (the field is skipped), and that is a change too.
    let merged = merged_layout(&kinds(&["vscode"]), &json!({}), &kinds(&["vscode"])).unwrap();
    assert!(merged.get("trusted_link_schemes").is_none(), "{merged}");
}
