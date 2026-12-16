//! `source.json` of a plugin is a file in the data folder, so what it says may be anything: a revision that is not hex.

use super::*;
use crate::testkit::hostile;

fn source(rev: &str) -> PluginSource {
    PluginSource { url: "https://github.com/acme/tool.git".to_string(), rev: rev.to_string(), ..PluginSource::default() }
}

#[test]
fn a_revision_of_a_source_is_shown_by_its_first_seven_letters_whatever_they_are() {
    assert_eq!(source("0123456789abcdef").summary_label(), "acme/tool @ 0123456");
    for rev in ["ééééé", "日本語日本語日本語", "abcdef日", "abcdé", "abcdef\u{301}x", "👨\u{200d}👩\u{200d}👧\u{200d}👦abc", "ёёёёёёёёё"] {
        let label = source(rev).summary_label();
        let shown = label.strip_prefix("acme/tool @ ").unwrap_or_else(|| panic!("{label}"));
        assert!(shown.chars().count() <= 7 && rev.starts_with(shown) && !shown.is_empty(), "{rev:?} -> {shown:?}");
    }
}

/// The short label of where a plugin came from is drawn before the plugin is turned on, so a password or a token that a person typed into the address never reaches it.
#[test]
fn the_short_label_of_a_source_carries_no_password_and_no_token() {
    for url in [
        "https://me:hunter2@github.com/acme/tool.git",
        "https://github.com/acme/tool.git?token=hunter2",
        "https://github.com/acme/tool.git#hunter2",
        "ssh://git:hunter2@github.com/acme/tool.git",
        "https://me:hunter2@github.com/acme/tool.git?token=hunter2#hunter2",
    ] {
        let label = PluginSource { url: url.to_string(), rev: "0123456789".to_string(), ..PluginSource::default() }.summary_label();
        assert_eq!(label, "acme/tool @ 0123456", "{url}");
    }
    // A folder keeps every letter of its name, a `?` or a `#` among them.
    let folder = PluginSource { url: "/Users/me/plugins/what?-is#this".to_string(), rev: "folder".to_string(), ..PluginSource::default() };
    assert_eq!(folder.summary_label(), "what?-is#this");
}

/// b2735: the action of a toast is read as the plugin's own words, without the characters that turn a line round (`wire::is_turning`): the label of its button is read without them, and is none when
/// nothing is left of it; a command is a name of the plugin's, and a name that has one of them is no command of it.
#[test]
fn the_action_of_a_toast_is_read_without_the_characters_that_turn_the_text_round_in_its_label_and_has_none_in_its_command() {
    let turning: Vec<char> = ('\u{2000}'..='\u{2fff}').filter(|ch| crate::wire::is_turning(*ch)).collect();
    assert_eq!(turning.len(), 9);
    for ch in turning {
        let action = ToastAction::read(&serde_json::json!({"label": format!("Un{ch}do"), "command": "undo"})).expect("a label with one of them is read");
        assert_eq!((action.label.as_str(), action.command.as_str()), ("Undo", "undo"), "{ch:?} in the label");
        assert_eq!(ToastAction::read(&serde_json::json!({"label": "Undo", "command": format!("un{ch}do")})), None, "{ch:?} in the command");
        assert_eq!(ToastAction::read(&serde_json::json!({"label": format!("{ch}"), "command": "undo"})), None, "a label of {ch:?} alone is no label");
    }
    let plain = ToastAction::read(&serde_json::json!({"label": "  Undo \u{41f}\u{440}\u{438}\u{432}\u{435}\u{442}  ", "command": " undo "})).expect("a plain action");
    assert_eq!((plain.label.as_str(), plain.command.as_str()), ("Undo \u{41f}\u{440}\u{438}\u{432}\u{435}\u{442}", "undo"), "as it was read before");
}

#[test]
fn a_source_url_in_any_script_is_shortened_whole_and_never_cut() {
    assert_eq!(short_source_url("https://example.com/Иван/репо.git", None), "Иван/репо");
    assert_eq!(short_source_url("git@host:команда/инструмент.git", None), "команда/инструмент");
    hostile::each_cut(0, |text, _| {
        for url in [text.to_string(), format!("https://{text}/{text}.git"), format!("git@{text}:{text}"), format!("file:///{text}/{text}/")] {
            let short = short_source_url(&url, None);
            assert_eq!(short.is_empty(), url.trim().is_empty(), "{url:?} -> {short:?}");
            let _ = short_source_url(&url, Some(text));
        }
    });
}
