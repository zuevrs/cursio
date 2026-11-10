//! What a session's own record says its picks are, laid over what a switch held: the policy (`session_picks`) and OpenCode's reader (`session_picks_read`).
//!
//! Nothing here runs an agent. The files are made by the test, and OpenCode's database by `sqlite3` where there is one (a test that needs it says so and passes where there is none).

use super::session_picks::{self, Found, Look, Pick, Record, choice_for};
use super::session_picks_read::{Said, Stored, found_in_store, read, said_in, stored_in};
use crate::chat::{Choose, Setting};
use crate::sessions::Product;
use super::session_picks_fixture::{opencode_database, opencode_home, place, seconds_ago, user};
use std::path::Path;
use std::time::{Duration, SystemTime};

fn choice(value: &str) -> Choose {
    Choose { value: value.to_string(), name: value.to_string(), note: String::new(), group: String::new() }
}

fn option(id: &str, category: &str, current: &str, values: &[&str]) -> Setting {
    Setting { id: id.to_string(), name: id.to_string(), category: category.to_string(), current: current.to_string(), choices: values.iter().map(|value| choice(value)).collect(), note: String::new() }
}

const SONNET: &str = "anthropic/claude-sonnet-4-5";
const GPT: &str = "openai/gpt-5.2";

/// What an OpenCode Thread had when the person went to its screen: the first model at the level `high`, in the agent `build`.
fn held() -> Vec<Setting> {
    vec![option("model", "model", SONNET, &[SONNET, GPT]), option("effort", "thought_level", "high", &["default", "high", "max"]), option("mode", "mode", "build", &["build", "plan"])]
}

fn current<'a>(settings: &'a [Setting], category: &str) -> &'a str {
    settings.iter().find(|setting| setting.category == category).map(|setting| setting.current.as_str()).unwrap_or("<none>")
}

// ---- the policy: what was found over what was held -----------------------------------------------------------------------------------

#[test]
fn what_was_found_is_laid_over_what_was_held_and_what_was_not_touched_stays() {
    let found = Found { model: Some(Pick::Is(GPT.into())), ..Found::default() };
    let over = found.over(&held());
    assert_eq!(current(&over, "model"), GPT);
    assert_eq!(current(&over, "thought_level"), "high", "the level was not touched on the screen");
    assert_eq!(current(&over, "mode"), "build");
    assert_eq!(over.len(), 3, "no option is added or lost");
    assert_eq!(Found::default().over(&held()), held(), "nothing found: what was held, as it was");
}

#[test]
fn an_option_that_the_pane_did_not_hold_is_made_from_the_reading_with_no_id() {
    // A screen that began as a screen holds nothing: what the person did on it is all there is, and the Thread that has not come up cannot say its ids yet.
    let found = Found { model: Some(Pick::Is(GPT.into())), effort: Some(Pick::Is("max".into())), mode: Some(Pick::Is("plan".into())), ..Found::default() };
    let over = found.over(&[]);
    assert_eq!(over.iter().map(|setting| (setting.id.as_str(), setting.category.as_str(), setting.current.as_str())).collect::<Vec<_>>(), [("", "model", GPT), ("", "thought_level", "max"), ("", "mode", "plan")]);
}

#[test]
fn a_word_the_agent_only_ran_with_changes_a_held_pick_only_where_it_names_another_choice() {
    let claude = vec![option("model", "model", "opus", &["default", "opus", "sonnet", "haiku"])];
    let ran = |word: &str| Found { model: Some(Pick::Ran(word.into())), ..Found::default() };
    assert_eq!(current(&ran("claude-opus-4-5-20251101").over(&claude), "model"), "opus", "the same choice by its concrete id: no change");
    assert_eq!(current(&ran("claude-sonnet-4-5").over(&claude), "model"), "sonnet", "another choice: the screen ran another model");
    assert_eq!(current(&ran("claude-unknown-9").over(&claude), "model"), "opus", "a word that names no choice says nothing");
    // The agent's own `default` is no named pick: a concrete id cannot say that the person changed what they never named. Nothing held: the answer carries it.
    let at_default = vec![option("model", "model", "default", &["default", "opus", "sonnet"])];
    assert_eq!(current(&ran("claude-opus-4-5").over(&at_default), "model"), "default");
    assert_eq!(ran("claude-opus-4-5").over(&[]), Vec::<Setting>::new());
    // A mode is always a named pick: a prompt that ran in `plan` says the person went there from the agent's own `default`, and one that ran in `default` says they left `plan`.
    let modes = |held: &str| vec![option("mode", "mode", held, &["default", "acceptEdits", "plan"])];
    let ran_in = |word: &str| Found { mode: Some(Pick::Ran(word.into())), ..Found::default() };
    assert_eq!(current(&ran_in("plan").over(&modes("default")), "mode"), "plan");
    assert_eq!(current(&ran_in("default").over(&modes("plan")), "mode"), "default");
    assert_eq!(current(&ran_in("plan").over(&modes("plan")), "mode"), "plan");
}

#[test]
fn a_value_that_is_in_force_is_named_as_the_held_options_own_choice() {
    let claude = vec![option("model", "model", "opus", &["default", "opus", "sonnet"])];
    let found = Found { model: Some(Pick::Is("claude-sonnet-4-5-20250929".into())), ..Found::default() };
    assert_eq!(current(&found.over(&claude), "model"), "sonnet");
    let unknown = Found { model: Some(Pick::Is("claude-fable-1".into())), ..Found::default() };
    assert_eq!(current(&unknown.over(&claude), "model"), "claude-fable-1", "a word that names no choice goes on as it stands, to be asked only where the new Thread offers it");
}

#[test]
fn a_concrete_id_names_the_choice_that_covers_the_most_of_it_and_none_where_two_cover_the_same() {
    let choices: Vec<Choose> = ["default", "opus", "sonnet", "haiku", "opus-fast"].iter().map(|value| choice(value)).collect();
    let named = |word: &str, choices: &[Choose], model: bool| choice_for(word, choices, model).map(|choice| choice.value.clone());
    assert_eq!(named("opus", &choices, false).as_deref(), Some("opus"));
    assert_eq!(named("OPUS", &choices, false).as_deref(), Some("opus"), "case does not matter");
    assert_eq!(named("claude-opus-4-5", &choices, true).as_deref(), Some("opus"));
    assert_eq!(named("claude-opus-4-5", &choices, false), None, "only a model is named by its concrete id");
    assert_eq!(named("claude-opus-fast-4", &choices, true).as_deref(), Some("opus-fast"), "the choice that covers more of the id wins over the one that covers less");
    let apart: Vec<Choose> = ["default", "opus", "fast"].iter().map(|value| choice(value)).collect();
    assert_eq!(named("claude-opus-fast-4", &apart, true), None, "two choices cover one part each: neither");
    assert_eq!(named("default-model", &choices, true), None, "the agent's own default is no part of a name");
    assert_eq!(named("  ", &choices, true), None);
    let providers: Vec<Choose> = ["sol", "sol-ultra"].iter().map(|value| choice(value)).collect();
    assert_eq!(named("lab/sol-ultra", &providers, true).as_deref(), Some("sol-ultra"), "a provider in front does not turn a long name into its short one");
    assert_eq!(named("lab/sol", &providers, true).as_deref(), Some("sol"));
    let pieces: Vec<Choose> = ["gpt-5.2", "gpt-5"].iter().map(|value| choice(value)).collect();
    assert_eq!(named("openai/gpt-5.2-codex", &pieces, true).as_deref(), Some("gpt-5.2"), "the version stays whole: 5.2 is not 5");
}

// ---- OpenCode: the message and the stored picks -----------------------------------------------------------------------------------------

#[test]
fn the_newest_user_message_is_read_as_its_model_its_variant_and_its_agent() {
    let answer = br#"[{"at":1731112345678,"data":"{\"role\":\"user\",\"agent\":\"plan\",\"model\":{\"providerID\":\"openai\",\"modelID\":\"gpt-5.2\"},\"variant\":\"max\"}"}]"#;
    assert_eq!(said_in(answer), Some(Said { at: 1731112345, model: Some(GPT.into()), variant: Some("max".into()), agent: Some("plan".into()) }));
    // The variant may stand inside the model; a message with none says none.
    let inside = br#"[{"at":5000,"data":"{\"role\":\"user\",\"agent\":\"build\",\"model\":{\"providerID\":\"openai\",\"modelID\":\"gpt-5.2\",\"variant\":\"high\"}}"}]"#;
    assert_eq!(said_in(inside).and_then(|said| said.variant), Some("high".into()));
    let bare = br#"[{"at":5000,"data":"{\"role\":\"user\",\"agent\":\"build\",\"model\":{\"providerID\":\"openai\",\"modelID\":\"gpt-5.2\"}}"}]"#;
    assert_eq!(said_in(bare).and_then(|said| said.variant), None);
    // Anything else is no message: no rows, an answer that is not JSON, a row that is no user's.
    assert_eq!(said_in(b"[]"), None);
    assert_eq!(said_in(b"not json"), None);
    assert_eq!(said_in(br#"[{"at":1,"data":"{\"role\":\"assistant\"}"}]"#), None);
}

#[test]
fn the_stored_picks_are_the_model_picked_last_and_the_variant_of_that_model() {
    let json = r#"{"recent":[{"providerID":"openai","modelID":"gpt-5.2"},{"providerID":"anthropic","modelID":"claude-sonnet-4-5"}],"favorite":[],"variant":{"openai/gpt-5.2":"max","anthropic/claude-sonnet-4-5":"high"}}"#;
    assert_eq!(stored_in(json, 7), Some(Stored { at: 7, model: Some(GPT.into()), variant: Some("max".into()) }));
    assert_eq!(stored_in(r#"{"recent":[],"favorite":[],"variant":{}}"#, 7), Some(Stored { at: 7, model: None, variant: None }));
    assert_eq!(stored_in("{", 7), None);
}

#[test]
fn the_newer_of_the_message_and_the_stored_pick_says_the_model_and_the_level() {
    let said = |at: u64| Said { at, model: Some(SONNET.into()), variant: Some("high".into()), agent: Some("plan".into()) };
    let stored = |at: u64| Stored { at, model: Some(GPT.into()), variant: None };
    // A pick made on the screen after the last message is in the stored file only: it is the model, and a model with no stored variant is at `default`.
    let found = found_in_store(Some(said(100)), Some(stored(200)));
    assert_eq!((found.model, found.effort, found.mode), (Some(Pick::Is(GPT.into())), Some(Pick::Is("default".into())), Some(Pick::Is("plan".into()))), "the mode is the message's agent");
    // A message sent after the pick says the same and more.
    let found = found_in_store(Some(said(300)), Some(stored(200)));
    assert_eq!((found.model, found.effort), (Some(Pick::Is(SONNET.into())), Some(Pick::Is("high".into()))));
    // Only one of them: it speaks alone; a Tab on the screen is in no file until a message is sent, so a stored pick alone says no mode.
    assert_eq!(found_in_store(None, Some(stored(200))).mode, None);
    assert_eq!(found_in_store(Some(said(100)), None).model, Some(Pick::Is(SONNET.into())));
    assert_eq!(found_in_store(None, None), Found::default());
}

// ---- OpenCode: its files, as they lie ---------------------------------------------------------------------------------------------------

const SESSION: &str = "ses_picks1";

fn look(since: SystemTime) -> Look<'static> {
    Look { product: Product::OpenCode, cwd: Path::new("/work/app"), session: SESSION, since, alone: true }
}

#[test]
fn a_message_sent_on_the_screen_says_the_model_the_variant_and_the_agent_it_ran_with() {
    let _environment = crate::vendors::forced_effort::pin_environment_in_test(&[]);
    let messages = [
        // Before the screen began (the Thread's own last message), after it, and a message of another session after it.
        (SESSION, seconds_ago(7200), user("build", SONNET, Some("high"))),
        (SESSION, seconds_ago(60), user("plan", GPT, Some("max"))),
        ("ses_other", seconds_ago(30), user("build", SONNET, None)),
    ];
    let Some((home, _pin)) = opencode_home("message", &messages, None) else { return };
    let found = read(Record::OpenCodeStore, &look(seconds_ago(3600)));
    assert_eq!((found.model, found.effort, found.mode), (Some(Pick::Is(GPT.into())), Some(Pick::Is("max".into())), Some(Pick::Is("plan".into()))));
    // A screen that began after the last message did nothing: nothing is found, and the Thread's picks stand.
    assert_eq!(read(Record::OpenCodeStore, &look(seconds_ago(10))), Found::default());
    let _ = std::fs::remove_dir_all(&home);
}

#[test]
fn a_pick_made_on_the_screen_with_no_message_after_it_is_read_from_the_stored_file() {
    let _environment = crate::vendors::forced_effort::pin_environment_in_test(&[]);
    let messages = [(SESSION, seconds_ago(7200), user("build", SONNET, Some("high")))];
    let stored = r#"{"recent":[{"providerID":"openai","modelID":"gpt-5.2"}],"favorite":[],"variant":{"openai/gpt-5.2":"max"}}"#;
    let Some((home, _pin)) = opencode_home("stored", &messages, Some(stored)) else { return };
    let found = read(Record::OpenCodeStore, &look(seconds_ago(3600)));
    assert_eq!((found.model, found.effort, found.mode), (Some(Pick::Is(GPT.into())), Some(Pick::Is("max".into())), None), "the old message is before the screen: no mode of it");
    // The stored file was written before this screen began: it is what the Thread had, not what the person did.
    let later = SystemTime::now() + Duration::from_secs(3600);
    assert_eq!(read(Record::OpenCodeStore, &look(later)), Found::default());
    let _ = std::fs::remove_dir_all(&home);
}

#[test]
fn a_stored_file_written_in_the_first_seconds_of_the_screen_is_the_agent_starting_up_and_not_a_pick() {
    let _environment = crate::vendors::forced_effort::pin_environment_in_test(&[]);
    let messages = [(SESSION, seconds_ago(7200), user("build", SONNET, Some("high")))];
    let stored = r#"{"recent":[{"providerID":"openai","modelID":"gpt-5.2"}],"favorite":[],"variant":{"openai/gpt-5.2":"max"}}"#;
    let Some((home, _pin)) = opencode_home("stored-grace", &messages, Some(stored)) else { return };
    // The file was written a moment ago. OpenCode writes `model.json` itself as it starts up, so for a screen that began 2 s ago it is not a pick of the person's (`STORED_GRACE`, 5 s).
    assert_eq!(read(Record::OpenCodeStore, &look(seconds_ago(2))), Found::default(), "within the grace the file is the screen starting up");
    // For a screen that began a minute ago the same file was written well after it began: it is a pick.
    assert_eq!(read(Record::OpenCodeStore, &look(seconds_ago(60))).model, Some(Pick::Is(GPT.into())), "after the grace the file is what the person picked");
    let _ = std::fs::remove_dir_all(&home);
}

#[test]
fn the_folders_that_xdg_moves_are_the_ones_that_are_read() {
    let moved = place("xdg");
    let person = place("xdg-person");
    let data = moved.join("data/opencode");
    std::fs::create_dir_all(&data).unwrap();
    let messages = [(SESSION, seconds_ago(60), user("plan", GPT, None))];
    let borrowed: Vec<(&str, SystemTime, &str)> = messages.iter().map(|(session, at, data)| (*session, *at, data.as_str())).collect();
    if opencode_database(&data.join("opencode.db"), &borrowed) {
        let _pin = crate::procinfo::pin_home_in_test(person.clone());
        let base = moved.join("data").to_string_lossy().into_owned();
        let _environment = crate::vendors::forced_effort::pin_environment_in_test(&[("XDG_DATA_HOME", &base)]);
        let found = read(Record::OpenCodeStore, &look(seconds_ago(3600)));
        assert_eq!(found.mode, Some(Pick::Is("plan".into())), "the database under XDG_DATA_HOME is the one that is read, not one under the home");
    }
    let _ = std::fs::remove_dir_all(&moved);
    let _ = std::fs::remove_dir_all(&person);
}

#[test]
fn the_card_of_opencode_is_what_says_how_its_files_are_read_and_a_card_with_no_reader_finds_nothing() {
    let _environment = crate::vendors::forced_effort::pin_environment_in_test(&[]);
    let messages = [(SESSION, seconds_ago(60), user("plan", GPT, Some("max")))];
    let Some((home, _pin)) = opencode_home("card", &messages, None) else { return };
    let found = session_picks::read(&look(seconds_ago(3600)));
    assert_eq!(found.model, Some(Pick::Is(GPT.into())));
    // An agent whose card names no reader is not looked into, whatever its session id: the pane's held picks stand. Cursor Agent and dsh were in this list until their cards named a
    // reader (`session_picks_cursor_tests`, `session_picks_dsh_tests`); Gemini CLI has none, since it was never seen on a real machine.
    let product = Product::Gemini;
    assert_eq!(session_picks::read(&Look { product, ..look(seconds_ago(3600)) }), Found::default(), "{product:?}");
    let _ = std::fs::remove_dir_all(&home);
}

#[test]
fn a_session_id_that_is_no_word_never_reaches_the_query() {
    let _environment = crate::vendors::forced_effort::pin_environment_in_test(&[]);
    let messages = [(SESSION, seconds_ago(60), user("plan", GPT, None))];
    let Some((home, _pin)) = opencode_home("injection", &messages, None) else { return };
    for session in ["x' or '1'='1", "ses_picks1; drop table message", "", "-s", "a b"] {
        assert_eq!(read(Record::OpenCodeStore, &Look { product: Product::OpenCode, cwd: Path::new("/work/app"), session, since: seconds_ago(3600), alone: true }), Found::default(), "{session:?}");
    }
    let _ = std::fs::remove_dir_all(&home);
}

#[test]
fn a_home_with_no_database_and_no_stored_file_finds_nothing() {
    let _environment = crate::vendors::forced_effort::pin_environment_in_test(&[]);
    let home = place("empty");
    let _pin = crate::procinfo::pin_home_in_test(home.clone());
    assert_eq!(read(Record::OpenCodeStore, &look(seconds_ago(3600))), Found::default());
    let _ = std::fs::remove_dir_all(&home);
}
