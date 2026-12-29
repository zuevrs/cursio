//! What the readers of Droid, Devin, Grok, Gemini CLI and Hermes Agent (`session_picks_newer`) make of the shapes that their programs were SEEN to keep, and of words that no program writes.
//!
//! The files are made by the test in a home of its own, as each program writes them (the folders and keys of the recorded shapes, never a person's own file); the home and the environment are
//! pinned, and the two databases are made with the `sqlite3` program that the reader itself uses: a test that needs it says so and passes where there is none. No agent runs.

use super::session_picks::{self, Found, Look, ModeFlag, NO_PICKS, Pick, Record, SessionPicks, choice_for};
use super::session_picks_fixture::{devin_database, devin_home, hermes_database, hermes_home, place, seconds_ago, seconds_on, session_row, sql_text};
use super::session_picks_newer::{found_in_devin, found_in_droid, found_in_hermes, model_of_newest_turn, seconds_of};
use super::session_picks_read::found_in_lines;
use crate::chat::{Choose, Setting};
use crate::sessions::Product;
use crate::vendors::dsh::iso_of;
use serde_json::json;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// The session that the readers are asked for: the id of a real Droid session, which is the shape that the other agents' ids are checked against too.
const ID: &str = "da2c9897-ff98-41a3-9e25-701e97609e7b";
/// A model that Droid offers, as its Thread names it (SEEN on 1.25.0).
const DROID_MODEL: &str = "custom:Local-Flash-0";
/// The modes that the Thread of Droid offers, the words that its settings file carries too.
const DROID_MODES: [&str; 5] = ["normal", "spec", "auto-low", "auto-medium", "auto-high"];

fn pick(word: &str) -> Option<Pick> {
    Some(Pick::Is(word.to_string()))
}

fn ran(word: &str) -> Option<Pick> {
    Some(Pick::Ran(word.to_string()))
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs()
}

/// A time that is after the screen began, in the way a line of a transcript writes it.
fn later() -> String {
    iso_of(now() + 120)
}

/// A time that is before the screen began.
fn earlier() -> String {
    iso_of(now() - 7200)
}

/// A file with `text` in it at `file` (its folders made), dated `at`.
fn write(file: &Path, text: &str, at: SystemTime) {
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(file, text).unwrap();
    std::fs::File::options().write(true).open(file).unwrap().set_modified(at).unwrap();
}

/// What the reader of `product` finds for the session `id` of a screen that began a minute ago, with `home` as the person's home and `environment` as what the process has.
fn read_with(home: &Path, environment: &[(&str, &str)], product: Product, id: &str) -> Found {
    let _home = crate::procinfo::pin_home_in_test(home.to_path_buf());
    let _environment = super::forced_effort::pin_environment_in_test(environment);
    session_picks::read(&Look { product, cwd: Path::new("/work/project"), session: id, since: seconds_ago(60), alone: true })
}

fn read_in(home: &Path, product: Product, id: &str) -> Found {
    read_with(home, &[], product, id)
}

fn choose(value: &str) -> Choose {
    Choose { value: value.to_string(), name: value.to_string(), note: String::new(), group: String::new() }
}

fn option(id: &str, category: &str, current: &str, values: &[&str]) -> Setting {
    Setting { id: id.to_string(), name: id.to_string(), category: category.to_string(), current: current.to_string(), choices: values.iter().map(|value| choose(value)).collect(), note: String::new() }
}

// ---- what each program keeps ----------------------------------------------------------------------------------------------------------------------------------

/// The settings of a Droid session as it keeps them: the three that matter, with some of the keys beside them (SEEN on 1.25.0).
fn droid_settings(mode: &str, model: &str, effort: &str) -> String {
    format!(
        r#"{{"allowSubagentsInScripts":false,"autonomyLevel":"off","autonomyMode":"{mode}","interactionMode":"auto","model":"{model}","providerLock":"generic-chat-completion-api","reasoningEffort":"{effort}","toolExecutionMode":"direct_only"}}"#
    )
}

/// Where Droid keeps the file of a session below its own folder `folder`: in a folder that is the project's path with every `/` turned into `-`.
fn droid_file(folder: &Path, project: &str, name: &str) -> PathBuf {
    folder.join("sessions").join(project).join(name)
}

/// The folder of a Grok session below its own folder `folder`: the project's path is percent-encoded into the name of the folder above it.
fn grok_dir(folder: &Path, id: &str) -> PathBuf {
    folder.join("sessions/%2Fwork%2Fproject").join(id)
}

/// A `turn_started` line of Grok's `events.jsonl` as it writes it (SEEN on 1.0.89).
fn turn(at: &str, model: &str) -> String {
    format!(
        r#"{{"conversation_message_count":3,"model_id":"{model}","schema_version":"1.0","session_id":"{ID}","session_relationship":"primary","ts":"{at}","turn_number":1,"type":"turn_started","yolo_mode":false}}"#
    )
}

/// Where Gemini CLI keeps the chat of a session below its own folder `folder`: a file of a project's `chats` that ends with the first eight characters of the session's id.
fn gemini_file(folder: &Path, id: &str) -> PathBuf {
    folder.join("tmp/work/chats").join(format!("session-2026-12-04T14-56-{}.jsonl", &id[..8]))
}

/// The line that begins a chat file of Gemini CLI, naming the session.
fn gemini_main(id: &str) -> String {
    format!(r#"{{"sessionId":"{id}","projectHash":"0123456789abcdef","startTime":"{}","lastUpdated":"{}","kind":"main"}}"#, earlier(), earlier())
}

/// A reply of Gemini CLI, with the model that answered.
fn gemini_reply(at: &str, model: &str) -> String {
    format!(r#"{{"id":"9f1c","timestamp":"{at}","type":"gemini","content":"an answer","thoughts":[],"tokens":{{"input":1}},"model":"{model}"}}"#)
}

/// What a person's message is in a chat file of Gemini CLI.
fn gemini_user(at: &str, text: &str) -> String {
    format!(r#"{{"id":"d049","timestamp":"{at}","type":"user","content":[{{"text":"{text}"}}]}}"#)
}

/// The text of `rows`, a line each.
fn lines_of(rows: &[String]) -> String {
    rows.iter().map(|row| format!("{row}\n")).collect()
}

/// One row of Devin's `sessions`: the id, the model, the mode and when it was last active, as numbers of seconds.
fn devin_row(id: &str, model: &str, mode: &str, at: u64) -> String {
    session_row(&sql_text(id), &sql_text(model), &sql_text(mode), &at.to_string())
}

/// One row of Hermes Agent's `sessions`: the id, the model, the provider and when it was last active.
fn hermes_row(id: &str, model: &str, provider: &str, at: u64) -> String {
    session_row(&sql_text(id), &sql_text(model), &sql_text(provider), &format!("{at}.5"))
}

/// The id of a Hermes Agent session: `local-` and sixty-four hexadecimal digits (SEEN on 0.23.2).
const HERMES_ID: &str = "local-5f0a7c3e91d24b68a0c1e7f3d9b2468ace13579bdf02468ace13579bdf024680";

/// A database with `sql` run on it, made by the `sqlite3` program: false where there is none.
fn plain_database(file: &Path, sql: &str) -> bool {
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::process::Command::new("sqlite3").arg(file).arg(sql).output().is_ok_and(|done| done.status.success())
}

// ---- cards -------------------------------------------------------------------------------------------------------------------------------------------------------------

#[test]
fn the_five_cards_name_their_readers_and_antigravitys_stays_without_one() {
    for (product, record) in [
        (Product::Droid, Record::DroidSettings),
        (Product::Devin, Record::DevinStore),
        (Product::Grok, Record::GrokSession),
        (Product::Gemini, Record::GeminiChats),
        (Product::Hermes, Record::HermesStore),
    ] {
        // No flag of their `--help` that takes the mode for the screen's start was read, so four of the five name none. Mended to the new fact: Grok's card names `--permission-mode plan`, the flag of the 2.x
        // program's help (2.0.9) that Grok's own is since 2026-11-30, for the one mode of its Thread that goes on a line.
        let mode = (product == Product::Grok).then_some(ModeFlag { flag: "--permission-mode", words: &[("plan", "plan")], any_word: false });
        assert_eq!(product.spec().session_picks, SessionPicks { record: Some(record), mode }, "{product:?}");
    }
    assert_eq!(Product::Antigravity.spec().session_picks, NO_PICKS, "its record is protobuf in BLOBs and is not decoded");
}

#[test]
fn antigravity_is_read_for_nothing_whatever_its_folder_holds() {
    let home = place("antigravity-none");
    write(&home.join(".gemini/antigravity/conversations/c1.pb"), "not decoded", seconds_on(60));
    write(&home.join(".gemini/antigravity/brain/c1/state.json"), r#"{"model":"gemini-3","mode":"plan"}"#, seconds_on(60));
    assert_eq!(read_in(&home, Product::Antigravity, ID), Found::default());
}

#[test]
fn a_home_that_holds_none_of_their_files_says_nothing_for_every_reader_and_so_does_an_id_that_is_no_session_id() {
    let home = place("none-of-them");
    for product in [Product::Droid, Product::Devin, Product::Grok, Product::Gemini, Product::Hermes] {
        assert_eq!(read_in(&home, product, ID), Found::default(), "{product:?}: no file");
    }
    // The folders of the agents are there and hold nothing of this session.
    for folder in [".factory/sessions", ".grok/sessions", ".gemini/tmp/work/chats", ".hermes", ".local/share/devin/cli"] {
        std::fs::create_dir_all(home.join(folder)).unwrap();
    }
    for product in [Product::Droid, Product::Devin, Product::Grok, Product::Gemini, Product::Hermes] {
        assert_eq!(read_in(&home, product, ID), Found::default(), "{product:?}: empty folders");
    }
    // A word that is no id never gets to a path or a query, whatever stands beside it.
    write(&droid_file(&home.join(".factory"), "-work-project", "x.settings.json"), &droid_settings("spec", "auto", "low"), seconds_on(60));
    for id in ["..", "../x", "a/b", "", "-x", "a b", "x' or '1'='1", "x;drop table sessions"] {
        for product in [Product::Droid, Product::Devin, Product::Grok, Product::Gemini, Product::Hermes] {
            assert_eq!(read_in(&home, product, id), Found::default(), "{product:?}: {id:?}");
        }
    }
}

// ---- Droid -------------------------------------------------------------------------------------------------------------------------------------------------------------

#[test]
fn droid_says_the_model_the_level_and_the_mode_that_its_settings_file_holds_when_the_screen_wrote_it() {
    let home = place("droid-says");
    write(&droid_file(&home.join(".factory"), "-work-project", &format!("{ID}.settings.json")), &droid_settings("auto-medium", DROID_MODEL, "high"), seconds_on(60));
    assert_eq!(read_in(&home, Product::Droid, ID), Found { model: pick(DROID_MODEL), effort: pick("high"), mode: pick("auto-medium"), named: Vec::new() });
}

#[test]
fn a_droid_settings_file_that_was_written_before_the_screen_began_says_nothing() {
    // What stands in the file from before is what the Thread had: the pane holds it already.
    let home = place("droid-before");
    write(&droid_file(&home.join(".factory"), "-work-project", &format!("{ID}.settings.json")), &droid_settings("auto-low", "auto", "low"), seconds_ago(3600));
    assert_eq!(read_in(&home, Product::Droid, ID), Found::default());
}

#[test]
fn a_droid_session_is_found_by_its_id_in_any_folder_and_never_by_a_copy_or_another_sessions_file() {
    let home = place("droid-by-id");
    let folder = home.join(".factory");
    let other = "0f0f0f0f-1111-4222-8333-444444444444";
    // Another project folder than the one that the window would name (the agent turns a path into a name in its own way), a backup copy beside the file, and the file of another session.
    write(&droid_file(&folder, "-private-tmp-live-work", &format!("{ID}.settings.json")), &droid_settings("spec", "auto", "max"), seconds_on(60));
    write(&droid_file(&folder, "-private-tmp-live-work", &format!("{ID}.settings.json.bak")), &droid_settings("normal", "custom:Old", "low"), seconds_on(60));
    write(&droid_file(&folder, "-work-project", &format!("{other}.settings.json")), &droid_settings("auto-high", "custom:Other", "low"), seconds_on(60));
    assert_eq!(read_in(&home, Product::Droid, ID), Found { model: pick("auto"), effort: pick("max"), mode: pick("spec"), named: Vec::new() });
    assert_eq!(read_in(&home, Product::Droid, "ffffffff-0000-4000-8000-000000000000"), Found::default(), "a session whose file is not there says nothing though the others do");
}

#[test]
fn a_droid_word_that_is_no_mode_no_level_and_no_model_is_not_a_pick() {
    // The five modes are the Thread's own ids, word for word; a sixth word, another case, a number, an object and a list are none.
    for word in [json!("yolo"), json!("Auto-High"), json!("auto_high"), json!("auto high"), json!(" "), json!(""), json!(3), json!(null), json!({"a": 1}), json!(["auto-low"])] {
        assert_eq!(found_in_droid(&json!({ "autonomyMode": word.clone() })).mode, None, "{word}");
    }
    for mode in DROID_MODES {
        assert_eq!(found_in_droid(&json!({ "autonomyMode": mode })).mode, pick(mode), "{mode}");
    }
    // A level is a plain word, and few letters of it.
    for word in [json!("max; rm -rf /"), json!("x".repeat(33)), json!("hi gh"), json!(9), json!(["high"]), json!("")] {
        assert_eq!(found_in_droid(&json!({ "reasoningEffort": word.clone() })).effort, None, "{word}");
    }
    assert_eq!(found_in_droid(&json!({ "reasoningEffort": "ultra-high" })).effort, pick("ultra-high"), "a plain word that the Thread does not offer is left to the lay-over");
    // A model is text with no control character and no more than a model's id has.
    for word in [json!("gpt\u{7}"), json!("a\nb"), json!("m".repeat(201)), json!(["auto"]), json!(7), json!(false)] {
        assert_eq!(found_in_droid(&json!({ "model": word.clone() })).model, None, "{word}");
    }
    assert_eq!(found_in_droid(&json!({ "model": DROID_MODEL })).model, pick(DROID_MODEL));
    // Every word wrong at once says nothing at all.
    assert_eq!(found_in_droid(&json!({ "model": ["x"], "reasoningEffort": 9, "autonomyMode": {"a": 1} })), Found::default());
    assert_eq!(found_in_droid(&json!([1, 2, 3])), Found::default());
    assert_eq!(found_in_droid(&json!("autonomyMode")), Found::default());
}

#[test]
fn a_word_that_no_choice_of_the_threads_list_names_asks_nothing_of_the_thread() {
    // The reader does not know the Thread's list, so it says the word it read. A choice of the list is taken as the list has it; a word that names none stays as an option with no id and no choices,
    // which `choice_for` finds no choice for, and so `fork_carry::to_repeat` asks the new Thread for nothing.
    let held = [
        option("model", "model", "auto", &["auto", DROID_MODEL]),
        option("autonomy_level", "mode", "normal", &DROID_MODES),
        option("reasoning_effort", "thought_level", "low", &["low", "high", "max"]),
    ];
    let found = found_in_droid(&json!({ "model": "custom:Gone-Model", "autonomyMode": "auto-low", "reasoningEffort": "ultra" }));
    let laid = found.over(&held);
    assert_eq!(laid[1].current, "auto-low", "a mode that the list has is taken");
    for at in [0, 2] {
        assert!(laid[at].id.is_empty() && laid[at].choices.is_empty(), "{:?}", laid[at]);
        assert!(choice_for(&laid[at].current, &held[at].choices, at == 0).is_none(), "{}: no choice of the Thread's list is named", laid[at].current);
    }
    // The same words that the list does have are the Thread's own choices, and are asked for.
    let found = found_in_droid(&json!({ "model": "auto", "autonomyMode": "spec", "reasoningEffort": "max" }));
    let laid = found.over(&held);
    assert_eq!((laid[0].current.as_str(), laid[1].current.as_str(), laid[2].current.as_str()), ("auto", "spec", "max"));
    assert!(laid.iter().all(|setting| !setting.id.is_empty()), "the held options keep their ids");
}

// ---- Devin -------------------------------------------------------------------------------------------------------------------------------------------------------------

#[test]
fn devin_says_the_model_and_the_mode_of_the_sessions_row_when_it_was_active_after_the_screen_began() {
    let rows = [devin_row("sable-starflower", "swe-1-6-fast", "smart", now() + 60), devin_row("other-session", "claude-opus", "plan", now() + 60)];
    let Some((home, _pin)) = devin_home("devin-says", &rows) else { return };
    assert_eq!(read_in(&home, Product::Devin, "sable-starflower"), Found { model: pick("swe-1-6-fast"), mode: pick("smart"), ..Found::default() });
    assert_eq!(read_in(&home, Product::Devin, "other-session"), Found { model: pick("claude-opus"), mode: pick("plan"), ..Found::default() }, "each session says its own row");
    assert_eq!(read_in(&home, Product::Devin, "no-such-session"), Found::default());
}

#[test]
fn a_devin_row_that_was_last_active_before_the_screen_began_says_nothing_in_whatever_unit_the_time_is_written() {
    let at = now();
    let (before, after) = (at - 3600, at + 60);
    for (unit, factor) in [("seconds", 1), ("milliseconds", 1_000), ("microseconds", 1_000_000), ("nanoseconds", 1_000_000_000)] {
        let rows = [devin_row("old-session", "swe-1-6-fast", "plan", before * factor), devin_row("new-session", "swe-1-6", "ask", after * factor)];
        let Some((home, _pin)) = devin_home(&format!("devin-unit-{unit}"), &rows) else { return };
        assert_eq!(read_in(&home, Product::Devin, "old-session"), Found::default(), "{unit}: before the screen began");
        assert_eq!(read_in(&home, Product::Devin, "new-session"), Found { model: pick("swe-1-6"), mode: pick("ask"), ..Found::default() }, "{unit}: after it");
    }
}

#[test]
fn a_time_that_a_database_writes_is_read_in_the_unit_that_its_size_says_and_in_none_where_it_is_no_time() {
    let near = |number: f64| seconds_of(number).is_some_and(|seconds| seconds.abs_diff(1_790_000_000) <= 1);
    assert!(near(1_790_000_000.0), "seconds");
    assert!(near(1_790_000_000.5), "seconds with a fraction");
    assert!(near(1_790_000_000_000.0), "milliseconds");
    assert!(near(1_790_000_000_000_000.0), "microseconds");
    assert!(near(1_790_000_000_000_000_000.0), "nanoseconds");
    // A number that is no time of a person's sessions (before 2001, none, negative, not a number, beyond every unit) is no time.
    for number in [0.0, 5.0, -1.0, -1.790_000_000e9, 999_999_999.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 1e21] {
        assert_eq!(seconds_of(number), None, "{number}");
    }
}

#[test]
fn a_devin_word_that_is_none_of_its_modes_is_no_mode_and_a_row_that_says_nothing_says_nothing() {
    let at = now() + 60;
    let answer = |row: serde_json::Value| serde_json::to_vec(&json!([row])).unwrap();
    let said = |mode: serde_json::Value| found_in_devin(&answer(json!({ "model": "swe-1-6-fast", "agent_mode": mode, "at": at })), now() - 60);
    // The five modes are the ones that its card names, word for word; another word, another case, a number and an object are none, and the model is still said.
    for mode in ["accept-edits", "smart", "ask", "plan", "bypass"] {
        assert_eq!(said(json!(mode)), Found { model: pick("swe-1-6-fast"), mode: pick(mode), ..Found::default() }, "{mode}");
    }
    for mode in [json!("turbo"), json!("Smart"), json!("accept_edits"), json!(""), json!(2), json!(null), json!({"a": 1})] {
        assert_eq!(said(mode.clone()), Found { model: pick("swe-1-6-fast"), ..Found::default() }, "{mode}");
    }
    // A row that is not active after the screen began, or whose time is no number, or an answer that is no row, says nothing.
    let since = now() - 60;
    for answer in [
        answer(json!({ "model": "m", "agent_mode": "plan", "at": now() - 7200 })),
        answer(json!({ "model": "m", "agent_mode": "plan", "at": "soon" })),
        answer(json!({ "model": "m", "agent_mode": "plan", "at": null })),
        answer(json!({ "model": "m", "agent_mode": "plan" })),
        answer(json!({})),
        b"[]".to_vec(),
        b"{}".to_vec(),
        b"null".to_vec(),
        b"".to_vec(),
        b"Error: no such table: sessions".to_vec(),
        b"[{\"model\":\"m\"".to_vec(),
    ] {
        assert_eq!(found_in_devin(&answer, since), Found::default(), "{}", String::from_utf8_lossy(&answer));
    }
    // A model with no text in it, or a control character, is no model.
    assert_eq!(found_in_devin(&answer(json!({ "model": null, "agent_mode": "plan", "at": at })), since), Found { mode: pick("plan"), ..Found::default() });
    assert_eq!(found_in_devin(&answer(json!({ "model": "a\u{1b}[31m", "agent_mode": "plan", "at": at })), since), Found { mode: pick("plan"), ..Found::default() });
}

#[test]
fn a_devin_database_that_has_no_table_of_sessions_or_no_such_session_says_nothing_and_a_quote_in_an_id_never_reaches_the_query() {
    // A database with another table only, as the first run of a newer Devin may leave it.
    let home = place("devin-no-table");
    if !plain_database(&home.join(".local/share/devin/cli/sessions.db"), "create table app_state (key text primary key, value text); insert into app_state values ('a', 'b');") {
        return;
    }
    assert_eq!(read_in(&home, Product::Devin, "sable-starflower"), Found::default(), "no table of sessions");
    let rows = [devin_row("x", "swe-1-6-fast", "plan", now() + 60)];
    let Some((home, _pin)) = devin_home("devin-quote", &rows) else { return };
    assert_eq!(read_in(&home, Product::Devin, "x").mode, pick("plan"), "the row that is there is read");
    assert_eq!(read_in(&home, Product::Devin, "x' or '1'='1"), Found::default(), "an id with a quote in it is no session id, so no query is made with it");
}

// ---- Hermes Agent ------------------------------------------------------------------------------------------------------------------------------------------------

#[test]
fn hermes_says_the_model_the_way_its_thread_names_it_with_the_provider_in_front() {
    let rows = [hermes_row(HERMES_ID, "glm-5.3-flash", "custom", now() + 60)];
    let Some((home, _pin)) = hermes_home("hermes-says", &rows) else { return };
    assert_eq!(read_in(&home, Product::Hermes, HERMES_ID), Found { model: pick("custom:glm-5.3-flash"), ..Found::default() }, "its mode and its level leave no trace in the row");
    // The word is the Thread's own choice, and is laid over what the pane held.
    let held = [option("model", "model", "custom:other", &["custom:other", "custom:glm-5.3-flash"])];
    let found = read_in(&home, Product::Hermes, HERMES_ID);
    assert_eq!(found.over(&held)[0].current, "custom:glm-5.3-flash");
}

#[test]
fn a_hermes_row_that_was_last_active_before_the_screen_began_says_nothing_and_a_model_is_not_given_the_provider_twice() {
    let rows = [hermes_row("local-old", "glm-5.3-flash", "custom", now() - 3600), hermes_row("local-new", "custom:glm-5.3-flash", "custom", now() + 60)];
    let Some((home, _pin)) = hermes_home("hermes-before", &rows) else { return };
    assert_eq!(read_in(&home, Product::Hermes, "local-old"), Found::default());
    assert_eq!(read_in(&home, Product::Hermes, "local-new").model, pick("custom:glm-5.3-flash"));
}

#[test]
fn a_hermes_row_with_no_provider_or_a_word_for_one_that_is_none_gives_the_model_alone_and_a_row_with_no_model_nothing() {
    let at = now() + 60;
    let since = now() - 60;
    let answer = |row: serde_json::Value| serde_json::to_vec(&json!([row])).unwrap();
    assert_eq!(found_in_hermes(&answer(json!({ "model": "glm-5.3-flash", "provider": "custom", "at": at })), since).model, pick("custom:glm-5.3-flash"));
    let fractional = at as f64 + 0.5;
    assert_eq!(found_in_hermes(&answer(json!({ "model": "glm-5.3-flash", "provider": "openrouter", "at": fractional })), since).model, pick("openrouter:glm-5.3-flash"), "a time with a fraction is a time");
    for provider in [json!(null), json!(""), json!("a b"), json!(["custom"]), json!(7), json!("p".repeat(40))] {
        assert_eq!(found_in_hermes(&answer(json!({ "model": "glm-5.3-flash", "provider": provider.clone(), "at": at })), since).model, pick("glm-5.3-flash"), "{provider}");
    }
    for model in [json!(null), json!(""), json!(3), json!(["m"]), json!("a\u{7}b"), json!("m".repeat(201))] {
        assert_eq!(found_in_hermes(&answer(json!({ "model": model.clone(), "provider": "custom", "at": at })), since), Found::default(), "{model}");
    }
    for answer in [b"[]".to_vec(), b"".to_vec(), b"not json".to_vec(), answer(json!({ "model": "m", "provider": "p", "at": now() - 7200 }))] {
        assert_eq!(found_in_hermes(&answer, since), Found::default(), "{}", String::from_utf8_lossy(&answer));
    }
}

// ---- Grok --------------------------------------------------------------------------------------------------------------------------------------------------------------

#[test]
fn grok_says_the_model_that_its_summary_names_when_the_screen_wrote_it_and_nothing_of_its_permission_state() {
    let home = place("grok-summary");
    let summary = r#"{"agent_name":"grok-build-plan","chat_format_version":1,"current_model_id":"glm-5.3-flash","sandbox_profile":"off","updated_at":"2026-12-04T14:56:00.000000Z"}"#;
    write(&grok_dir(&home.join(".grok"), ID).join("summary.json"), summary, seconds_on(60));
    // The newest turn ran in yolo mode: Grok's Thread has no mode to lay that on, so it is not read.
    write(&grok_dir(&home.join(".grok"), ID).join("events.jsonl"), &lines_of(&[turn(&later(), "glm-5.3-flash").replace(r#""yolo_mode":false"#, r#""yolo_mode":true"#)]), seconds_on(60));
    assert_eq!(read_in(&home, Product::Grok, ID), Found { model: pick("glm-5.3-flash"), ..Found::default() });
}

#[test]
fn grok_reads_the_two_small_files_of_the_2x_program_where_the_older_layout_has_no_folder_for_the_session() {
    // The 2.x program (Grok's own since 2026-11-30) keeps `agent-host/sessions/<id>/grok-session-model` and `grok-session-effort` and no folder below `sessions/`.
    let home = place("grok-2x");
    let folder = home.join(".grok/agent-host/sessions").join(ID);
    write(&folder.join("grok-session-model"), "grok-4.7", seconds_on(60));
    write(&folder.join("grok-session-effort"), "grok-4.7\nhigh", seconds_on(60));
    assert_eq!(read_in(&home, Product::Grok, ID), Found { model: pick("grok-4.7"), effort: pick("high"), ..Found::default() });
    // A session that both layouts hold is read in the older one: it was the first to say, and its summary names the model.
    write(&grok_dir(&home.join(".grok"), ID).join("summary.json"), r#"{"current_model_id":"glm-5.3-flash"}"#, seconds_on(60));
    assert_eq!(read_in(&home, Product::Grok, ID), Found { model: pick("glm-5.3-flash"), ..Found::default() });
    // Nothing the 2.x files hold counts from before the screen began, or from a session that is not this one.
    let old = place("grok-2x-old");
    write(&old.join(".grok/agent-host/sessions").join(ID).join("grok-session-model"), "grok-4.7", seconds_ago(3600));
    assert_eq!(read_in(&old, Product::Grok, ID), Found::default());
    assert_eq!(read_in(&home, Product::Grok, "00000000-0000-0000-0000-000000000000"), Found::default());
}

#[test]
fn grok_goes_to_the_newest_turn_that_began_after_the_screen_when_its_summary_is_older() {
    let home = place("grok-turns");
    let dir = grok_dir(&home.join(".grok"), ID);
    write(&dir.join("summary.json"), r#"{"current_model_id":"summary-model"}"#, seconds_ago(3600));
    write(&dir.join("events.jsonl"), &lines_of(&[turn(&earlier(), "turn-one-model"), turn(&later(), "glm-5.3-flash")]), seconds_on(60));
    assert_eq!(read_in(&home, Product::Grok, ID), Found { model: pick("glm-5.3-flash"), ..Found::default() }, "the summary is from before the screen began: the newest turn says");
}

#[test]
fn a_grok_session_that_nothing_touched_since_the_screen_began_says_nothing_and_a_plain_file_is_not_its_folder() {
    let home = place("grok-before");
    let dir = grok_dir(&home.join(".grok"), ID);
    write(&dir.join("summary.json"), r#"{"current_model_id":"glm-5.3-flash"}"#, seconds_ago(3600));
    write(&dir.join("events.jsonl"), &lines_of(&[turn(&earlier(), "glm-5.3-flash")]), seconds_ago(3600));
    assert_eq!(read_in(&home, Product::Grok, ID), Found::default());
    // A file that has the session's id for its name is not the session's folder.
    let other = place("grok-plain-file");
    write(&other.join(".grok/sessions/%2Fwork%2Fproject").join(ID), r#"{"current_model_id":"glm-5.3-flash"}"#, seconds_on(60));
    assert_eq!(read_in(&other, Product::Grok, ID), Found::default());
}

#[test]
fn the_newest_turn_of_a_grok_log_is_the_one_that_says_and_a_line_that_cannot_be_read_is_passed_over() {
    let since = now() - 60;
    let (before, after) = (earlier(), later());
    let said = |rows: &[String], whole_start: bool| model_of_newest_turn(lines_of(rows).as_bytes(), whole_start, since);
    assert_eq!(said(&[turn(&after, "first"), turn(&after, "second")], true), Some("second".to_string()), "the newest turn is the last one written");
    assert_eq!(said(&[turn(&after, "first"), turn(&before, "second")], true), None, "the newest turn began before the screen did: so did every other");
    // A line that is not a turn is passed over; so is a turn with no time, and a half-written last line.
    let other = r#"{"type":"turn_ended","outcome":"completed","ts":"2099-01-01T00:00:00Z","model_id":"not-this"}"#.to_string();
    assert_eq!(said(&[turn(&after, "first"), other.clone()], true), Some("first".to_string()));
    let timeless = turn(&after, "timeless").replace(&format!(r#""ts":"{after}","#), "");
    assert_eq!(said(&[turn(&after, "first"), timeless], true), Some("first".to_string()));
    let half = turn(&after, "half");
    let whole = lines_of(&[turn(&after, "first")]) + &half[..half.len() / 2];
    assert_eq!(model_of_newest_turn(whole.as_bytes(), true, since), Some("first".to_string()), "what lies before a half-written last line is read");
    // The first line of the end of a file that was cut in the middle of a line is let go of.
    let cut = lines_of(&[turn(&after, "cut")]);
    assert_eq!(model_of_newest_turn(cut.as_bytes(), false, since), None);
    assert_eq!(model_of_newest_turn(cut.as_bytes(), true, since), Some("cut".to_string()));
    // A Windows line end, a line of no text and a model that is none.
    let crlf = format!("{}\r\n\r\n", turn(&after, "crlf"));
    assert_eq!(model_of_newest_turn(crlf.as_bytes(), true, since), Some("crlf".to_string()));
    assert_eq!(said(&[turn(&after, "")], true), None);
    assert_eq!(said(&[turn(&after, "a\\u0007b")], true), None, "a model with a control character in it is none");
    assert_eq!(model_of_newest_turn(b"", true, since), None);
    assert_eq!(model_of_newest_turn(b"\n\n\n", true, since), None);
}

// ---- Gemini CLI -------------------------------------------------------------------------------------------------------------------------------------------------

#[test]
fn gemini_says_the_model_that_answered_last_after_the_screen_began_as_a_word_that_it_ran_with() {
    let home = place("gemini-says");
    let rows = [gemini_main(ID), gemini_user(&later(), "a question"), gemini_reply(&later(), "gemini-3-flash-preview")];
    write(&gemini_file(&home.join(".gemini"), ID), &lines_of(&rows), seconds_on(60));
    assert_eq!(read_in(&home, Product::Gemini, ID), Found { model: ran("gemini-3-flash-preview"), ..Found::default() });
}

#[test]
fn the_newest_reply_of_a_gemini_chat_wins_and_a_reply_from_before_the_screen_or_a_message_of_the_person_does_not_count() {
    let since = now() - 60;
    let said = |rows: &[String]| found_in_lines(Record::GeminiChats, lines_of(rows).as_bytes(), true, since);
    let (before, after) = (earlier(), later());
    assert_eq!(said(&[gemini_reply(&after, "first"), gemini_reply(&after, "second")]).model, ran("second"));
    assert_eq!(said(&[gemini_reply(&before, "first"), gemini_reply(&after, "second")]).model, ran("second"), "the reply from before the screen began is let go of");
    assert_eq!(said(&[gemini_reply(&after, "first"), gemini_reply(&before, "second")]).model, ran("first"));
    assert_eq!(said(&[gemini_reply(&before, "first")]), Found::default());
    // A message of the person's that holds the word `gemini` and a `model` of its own is not a reply, and neither is a `$set` line.
    let user = gemini_user(&after, "a question").replace(r#""type":"user""#, r#""type":"user","role":"gemini","model":"not-this""#);
    let set = format!(r#"{{"$set":{{"lastUpdated":"{after}","type":"gemini","model":"not-this-either"}}}}"#);
    assert_eq!(said(&[gemini_reply(&after, "reply"), user, set]).model, ran("reply"));
    // A reply with no model, or one of the wrong type, and a half-written last line.
    let nameless = format!(r#"{{"type":"gemini","timestamp":"{after}","content":"x"}}"#);
    let wrong = gemini_reply(&after, "x").replace(r#""model":"x""#, r#""model":["x"]"#);
    assert_eq!(said(&[gemini_reply(&after, "reply"), nameless, wrong]).model, ran("reply"));
    let half = gemini_reply(&after, "half");
    let bytes = lines_of(&[gemini_reply(&after, "whole")]) + &half[..half.len() / 2];
    assert_eq!(found_in_lines(Record::GeminiChats, bytes.as_bytes(), true, since).model, ran("whole"), "what lies before a half-written last line is read");
}

#[test]
fn a_gemini_chat_file_is_the_sessions_only_where_its_own_first_line_names_the_session() {
    let home = place("gemini-names");
    let folder = home.join(".gemini");
    // A file whose name ends as the session's id begins, but whose first line is another session's; and the right session's lines in a file whose name is another's.
    let other = "da2c9897-aaaa-4bbb-8ccc-dddddddddddd";
    write(&gemini_file(&folder, ID), &lines_of(&[gemini_main(other), gemini_reply(&later(), "wrong-session")]), seconds_on(60));
    write(&folder.join("tmp/work/chats/session-2026-12-04T14-57-abcdef12.jsonl"), &lines_of(&[gemini_main(ID), gemini_reply(&later(), "wrong-name")]), seconds_on(60));
    assert_eq!(read_in(&home, Product::Gemini, ID), Found::default());
    // The right file, in another project's folder, is found.
    write(&folder.join("tmp/other-project/chats").join(format!("session-2026-12-04T15-00-{}.jsonl", &ID[..8])), &lines_of(&[gemini_main(ID), gemini_reply(&later(), "gemini-3-flash-preview")]), seconds_on(60));
    assert_eq!(read_in(&home, Product::Gemini, ID).model, ran("gemini-3-flash-preview"));
}

#[test]
fn a_model_that_gemini_answered_with_changes_a_held_pick_only_where_it_names_another_choice_and_never_a_held_auto() {
    let models = ["auto", "gemini-3.1-pro-preview-customtools", "gemini-3-flash-preview", "gemini-2.5-pro"];
    let said = Found { model: ran("gemini-3-flash-preview"), ..Found::default() };
    let held = |current: &str| said.over(&[option("model", "model", current, &models)])[0].current.clone();
    // Its router answers with whichever model it chose for the turn: what answered is not another pick of the person's.
    assert_eq!(held("auto"), "auto");
    assert_eq!(held("Auto"), "Auto");
    assert_eq!(held("default"), "default");
    // The person picked another model on the screen, so that is the one.
    assert_eq!(held("gemini-2.5-pro"), "gemini-3-flash-preview");
    assert_eq!(held("gemini-3-flash-preview"), "gemini-3-flash-preview");
    // A model that no choice names changes nothing.
    let unknown = Found { model: ran("gemini-9-pro"), ..Found::default() };
    assert_eq!(unknown.over(&[option("model", "model", "gemini-2.5-pro", &models)])[0].current, "gemini-2.5-pro");
    // The exemption is for the model only: a mode that is held as `auto` is a named mode, and is changed.
    let mode = Found { mode: ran("plan"), ..Found::default() };
    assert_eq!(mode.over(&[option("mode", "mode", "auto", &["auto", "plan"])])[0].current, "plan");
}

// ---- where each one's folder is ----------------------------------------------------------------------------------------------------------------------------------

/// What the reader of `product` is to find in a record that `lay_record` made: none where that needed a `sqlite3` that is not there.
fn expected(product: Product) -> Found {
    match product {
        Product::Droid => Found { model: pick("auto"), effort: pick("high"), mode: pick("auto-low"), named: Vec::new() },
        Product::Grok => Found { model: pick("glm-5.3-flash"), ..Found::default() },
        Product::Gemini => Found { model: ran("gemini-3-flash-preview"), ..Found::default() },
        _ => Found { model: pick("custom:glm-5.3-flash"), ..Found::default() },
    }
}

/// The record of the session `id` in the agent's own folder `folder`, as that agent keeps it, dated `at`: false where that needs a `sqlite3` that is not there.
fn lay_record(product: Product, folder: &Path, id: &str, at: SystemTime) -> bool {
    match product {
        Product::Droid => write(&droid_file(folder, "-work-project", &format!("{id}.settings.json")), &droid_settings("auto-low", "auto", "high"), at),
        Product::Grok => write(&grok_dir(folder, id).join("summary.json"), r#"{"current_model_id":"glm-5.3-flash"}"#, at),
        Product::Gemini => write(&gemini_file(folder, id), &lines_of(&[gemini_main(id), gemini_reply(&later(), "gemini-3-flash-preview")]), at),
        Product::Hermes => return hermes_database(&folder.join("state.db"), &[hermes_row(id, "glm-5.3-flash", "custom", now() + 60)]),
        other => panic!("{other:?} is not one of the five"),
    }
    true
}

#[test]
fn a_variable_that_moves_an_agents_folder_is_followed_by_its_reader_and_the_persons_home_is_then_the_place_only_where_none_is_set() {
    for product in [Product::Droid, Product::Grok, Product::Gemini, Product::Hermes] {
        let spec = product.spec();
        let variable = spec.config_env_vars[0];
        let (home, moved) = (place(&format!("variable-{}-home", spec.key)), place(&format!("variable-{}-moved", spec.key)));
        let folder = spec.home_given(|name| (name == variable).then(|| moved.clone().into_os_string()), Some(home.clone()));
        assert!(folder.starts_with(&moved), "{product:?}: the variable's folder is below the folder it names: {folder:?}");
        if !lay_record(product, &folder, ID, seconds_on(60)) {
            continue;
        }
        let said = [(variable, moved.to_str().unwrap())];
        assert_eq!(read_with(&home, &said, product, ID), expected(product), "{product:?}: the folder that the variable names is read");
        assert_eq!(read_with(&home, &[], product, ID), Found::default(), "{product:?}: with no variable the person's own home is the place, and it holds none");
        // The person's home holds one, the variable names a folder that holds none: the variable wins.
        let elsewhere = place(&format!("variable-{}-empty", spec.key));
        if lay_record(product, &spec.home_given(|_| None, Some(home.clone())), ID, seconds_on(60)) {
            let none = [(variable, elsewhere.to_str().unwrap())];
            assert_eq!(read_with(&home, &none, product, ID), Found::default(), "{product:?}: a variable that names an empty folder is not overruled by the person's home");
            assert_eq!(read_with(&home, &[], product, ID), expected(product), "{product:?}: and with none set the person's home is read");
        }
    }
}

#[test]
fn a_devin_database_is_found_below_the_persons_home_and_nowhere_else() {
    let rows = [devin_row("sable-starflower", "swe-1-6-fast", "plan", now() + 60)];
    let other = place("devin-elsewhere");
    if !devin_database(&other.join("sessions.db"), &rows) {
        return;
    }
    // The file is where no card says Devin keeps it: it is not looked for there.
    assert_eq!(read_in(&other, Product::Devin, "sable-starflower"), Found::default());
    let Some((home, _pin)) = devin_home("devin-below-home", &rows) else { return };
    assert_eq!(read_in(&home, Product::Devin, "sable-starflower").mode, pick("plan"));
}
