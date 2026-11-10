//! What Cursor Agent's folder says that a person did on its screen (`session_picks_cursor`), and how an option that is named by its id is laid over the held one (`Found::named`).
//!
//! The agent's files are made by the test in a folder of its own that the reader is told of (`cursor_live::bases_for_test`), never the person's `~/.cursor`: the chat's store with the
//! `sqlite3` program that the reader itself uses (a test that needs it says so and passes where there is none), its `meta.json` and the config that the screen's menu writes. No agent runs.

use super::session_picks::{self, Found, Look, Pick};
use super::session_picks_cursor::{Chat, Config, config_json_in, found_in, row_in, thread_mode, turn_in};
use super::session_picks_fixture::{CursorChat, cursor_base, place, seconds_ago, seconds_on};
use crate::chat::{Choose, Setting};
use crate::cursor_store::Bases;
use crate::sessions::Product;
use crate::sessions::cursor_live::bases_for_test;
use std::time::SystemTime;

const ID: &str = "7a1d9b3c-0e5f-4c2a-8d41-5b6c7d8e9f01";

/// The row that the store keeps as the screen writes it: the chat's facts, and the key that opens its blobs (which must never come out).
const FACTS: &str = r#"{"agentId":"7a1d9b3c-0e5f-4c2a-8d41-5b6c7d8e9f01","latestRootBlobId":"b1","name":"New Agent","mode":"plan","isRunEverything":false,"createdAt":1,"lastUsedModel":"gpt-5.2","blobEncryptionKey":"c2VjcmV0LWtleS1ub3QtdG8tYmUtc2Vlbg=="}"#;

/// The config after the person picked a thinking model in the screen's menu and set how much it thinks.
const PICKED: &str = r#"{"version":1,"selectedModel":{"modelId":"claude-opus-4-8","parameters":[{"id":"effort","value":"high"},{"id":"thinking","value":"true"}]},"modelParameters":{"claude-opus-4-8":[{"id":"effort","value":"high"},{"id":"thinking","value":"true"}],"gpt-5.2":[{"id":"effort","value":"low"}]}}"#;

/// What the reader finds for a screen that began a moment ago, with the chat and the config as given: none where there is no `sqlite3`.
fn read_for(name: &str, chat: CursorChat, config: Option<(&str, SystemTime)>) -> Option<Found> {
    let folder = place(&format!("{name}-project"));
    let base = cursor_base(name, &folder, ID, &chat, config)?;
    let _bases = bases_for_test(Bases::one(&base));
    let found = session_picks::read(&Look { product: Product::Cursor, cwd: &folder, session: ID, since: SystemTime::now() });
    let _ = std::fs::remove_dir_all(base.parent().unwrap());
    let _ = std::fs::remove_dir_all(&folder);
    Some(found)
}

fn pick(word: &str) -> Option<Pick> {
    Some(Pick::Is(word.to_string()))
}

fn hex(text: &str) -> String {
    text.bytes().map(|byte| format!("{byte:02x}")).collect()
}

fn choice(value: &str) -> Choose {
    Choose { value: value.to_string(), name: value.to_string(), note: String::new(), group: String::new() }
}

fn option(id: &str, category: &str, current: &str, values: &[&str]) -> Setting {
    Setting { id: id.to_string(), name: id.to_string(), category: category.to_string(), current: current.to_string(), choices: values.iter().map(|value| choice(value)).collect(), note: String::new() }
}

fn pairs(parameters: &[(&str, &str)]) -> Vec<(String, String)> {
    parameters.iter().map(|(id, value)| (id.to_string(), value.to_string())).collect()
}

// ---- the chat's store ----------------------------------------------------------------------------------------------------------------

#[test]
fn the_chats_mode_and_the_model_of_its_last_message_are_read_and_the_key_in_its_row_never_is() {
    let chat = CursorChat { facts: FACTS, store_at: seconds_on(60), turn_at: Some(seconds_on(60)) };
    let Some(found) = read_for("row", chat, None) else { return };
    assert_eq!(found, Found { model: pick("gpt-5.2"), mode: pick("plan"), ..Found::default() });
    assert!(!format!("{found:?}").contains("c2VjcmV0"), "the key that opens the store's blobs is nobody's to read");
}

#[test]
fn the_chats_own_modes_are_the_modes_of_its_thread() {
    // The agent's `search` mode is the question mode of the Thread, and its `debug` mode is the agent mode with another prompt.
    let said = ["default", "plan", "search", "debug", " Plan ", "ask", "agent", ""].map(thread_mode);
    assert_eq!(said, [Some("agent"), Some("plan"), Some("ask"), Some("agent"), Some("plan"), None, None, None]);
}

#[test]
fn a_chat_that_was_written_before_the_screen_began_says_nothing() {
    // What stands in the store from before is what the Thread had: the pane holds it already.
    let chat = CursorChat { facts: FACTS, store_at: seconds_ago(3600), turn_at: Some(seconds_ago(3600)) };
    let Some(found) = read_for("before", chat, Some((PICKED, seconds_ago(3600)))) else { return };
    assert_eq!(found, Found::default());
    assert!(found.is_empty());
}

#[test]
fn a_chat_written_in_the_first_seconds_is_the_screen_starting_up_and_not_a_pick() {
    let chat = CursorChat { facts: FACTS, store_at: seconds_on(2), turn_at: None };
    let Some(found) = read_for("grace", chat, Some((PICKED, seconds_on(2)))) else { return };
    assert_eq!(found, Found::default());
}

#[test]
fn the_model_of_the_last_message_counts_only_for_a_turn_after_the_screen_began() {
    // The mode was chosen after the screen began (the store was written); the last message was sent before it, so its model is the Thread's own.
    let chat = CursorChat { facts: FACTS, store_at: seconds_on(60), turn_at: Some(seconds_ago(3600)) };
    let Some(found) = read_for("old-turn", chat, None) else { return };
    assert_eq!(found, Found { mode: pick("plan"), ..Found::default() });
}

// ---- the config the screen's menu writes ---------------------------------------------------------------------------------------------

#[test]
fn a_model_picked_in_the_menu_is_read_from_the_config_with_its_parameters_by_their_ids() {
    // Nothing was sent and the chat's store is as it was: the pick is in the config only.
    let chat = CursorChat { facts: FACTS, store_at: seconds_ago(3600), turn_at: Some(seconds_ago(3600)) };
    let Some(found) = read_for("menu", chat, Some((PICKED, seconds_on(60)))) else { return };
    assert_eq!(found, Found { model: pick("claude-opus-4-8"), named: pairs(&[("effort", "high"), ("thinking", "true")]), ..Found::default() });
}

#[test]
fn the_newer_of_the_chat_and_the_config_says_the_model_and_its_parameters_are_that_models() {
    let chat = |at: u64| Chat { at, turn_at: Some(at), mode: None, model: Some("gpt-5.2".into()) };
    let config = |at: u64| Config { at, model: Some("claude-opus-4-8".into()), parameters: vec![("claude-opus-4-8".into(), pairs(&[("effort", "high")])), ("gpt-5.2".into(), pairs(&[("effort", "low")]))] };
    // Picked in the menu after the last message was sent.
    let later = found_in(Some(chat(1000)), Some(config(2000)), 500);
    assert_eq!((later.model, later.named), (pick("claude-opus-4-8"), pairs(&[("effort", "high")])));
    // A message sent after the pick: its model is in force, with the parameters that the config keeps for it.
    let sent = found_in(Some(chat(3000)), Some(config(2000)), 500);
    assert_eq!((sent.model, sent.named), (pick("gpt-5.2"), pairs(&[("effort", "low")])));
    // A config that is not newer than the screen's first seconds is no pick, and the message stands alone.
    let startup = found_in(Some(chat(3000)), Some(config(502)), 500);
    assert_eq!((startup.model, startup.named), (pick("gpt-5.2"), Vec::new()));
    // A turn in the screen's first seconds is the screen opening the chat again, and the model of it is nobody's pick.
    assert_eq!(found_in(Some(chat(502)), None, 500).model, None);
}

#[test]
fn the_config_is_read_by_its_keys_and_a_switch_kept_as_a_boolean_is_the_word_a_thread_lists() {
    let config = config_json_in(r#"{"selectedModel":{"modelId":"m1","parameters":[{"id":"fast","value":false},{"id":"effort","value":" max "},{"id":"mode","value":"x"},{"id":"n","value":3},{"id":"odd","value":[1]},{"value":"no id"}]},"hasChangedDefaultModel":true}"#, 9).unwrap();
    assert_eq!(config.model.as_deref(), Some("m1"));
    let found = found_in(None, Some(config), 1);
    assert_eq!(found.model, pick("m1"));
    // `mode` is the Thread's own option and a model's parameter never sets it; a value that is no word, and a parameter with no id, are let go of.
    assert_eq!(found.named, pairs(&[("fast", "false"), ("effort", "max"), ("n", "3")]));
}

// ---- what is not the agent's, or not whole -------------------------------------------------------------------------------------------

#[test]
fn a_row_or_a_config_that_is_not_the_agents_finds_nothing() {
    assert_eq!(row_in(b"not json"), None);
    assert_eq!(row_in(b"[]"), None);
    assert_eq!(row_in(br#"[{"value":"7b2"}]"#), None, "half a byte");
    assert_eq!(row_in(br#"[{"value":"zz"}]"#), None, "not hex");
    assert_eq!(row_in(format!(r#"[{{"value":"{}"}}]"#, hex(r#"{"mode":"plan","lastUsedModel":" "}"#)).as_bytes()), Some((Some("plan".into()), None)));
    assert_eq!(row_in(br#"[{"value":"{\"mode\":\"search\"}"}]"#), Some((Some("search".into()), None)), "a version that writes the JSON itself is read too");
    assert_eq!(config_json_in("{", 9), None);
    assert_eq!(found_in(None, config_json_in("[1,2]", 9), 1), Found::default());
    assert_eq!(turn_in(r#"{"updatedAtMs":1700000123456}"#), Some(1_700_000_123));
    assert_eq!(turn_in("{}"), None);
}

#[test]
fn a_screen_with_no_folder_to_look_in_finds_nothing() {
    // No place is named, so no test reads the files of the person who runs it.
    let found = session_picks::read(&Look { product: Product::Cursor, cwd: std::path::Path::new("/nowhere"), session: ID, since: SystemTime::now() });
    assert_eq!(found, Found::default());
}

// ---- options named by their ids over the held ones -------------------------------------------------------------------------------------

#[test]
fn an_option_that_is_named_by_its_id_is_laid_over_the_held_option_of_that_id_and_no_other_of_its_kind() {
    // A model can have two options that say how much it thinks: the reading names the one it means.
    let held = vec![
        option("model", "model", "claude-opus-4-8", &["claude-opus-4-8", "gpt-5.2"]),
        option("thinking", "thought_level", "false", &["true", "false"]),
        option("effort", "thought_level", "low", &["low", "high", "max"]),
    ];
    let found = Found { named: pairs(&[("effort", "high")]), ..Found::default() };
    let over = found.over(&held);
    let current = |id: &str| over.iter().find(|setting| setting.id == id).map(|setting| setting.current.clone());
    assert_eq!((current("effort"), current("thinking")), (Some("high".into()), Some("false".into())));
    assert_eq!(over.len(), 3, "no option is added where one of the id was held");
    // A value that is not one of the option's choices leaves what the person had; an id the pane did not hold is made, with its id.
    let odd = Found { named: pairs(&[("effort", "extreme"), ("fast", "true")]), ..Found::default() }.over(&held);
    assert_eq!(odd.iter().find(|setting| setting.id == "effort").map(|setting| setting.current.as_str()), Some("low"));
    assert_eq!(odd.last().map(|setting| (setting.id.as_str(), setting.current.as_str(), setting.category.as_str())), Some(("fast", "true", "")));
    assert!(!Found { named: pairs(&[("effort", "high")]), ..Found::default() }.is_empty());
}
