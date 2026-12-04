//! What the unified `cursor-agent` leaves for a session in its own folder, and what `session_picks_unified` reads of it. The shapes are the ones that 2.0.9 wrote on 2026-12-04:
//! `grok-session-model` is the id alone, `grok-session-effort` is the id of a model, a line break and the level.
//!
//! The folders are made by the test, in a place that the reader is told of (`cursor_live::bases_for_test`), never the person's `~/.grok`. No agent runs.

use super::cursor::kind::{ProgramKind, forced};
use super::session_picks::{self, Found, Look, Pick};
use super::session_picks_fixture::{place, seconds_ago, seconds_on};
use super::session_picks_unified::read_in;
use crate::chat::{Choose, Setting};
use crate::cursor_store::Bases;
use crate::sessions::Product;
use crate::sessions::cursor_live::bases_for_test;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

const ID: &str = "54119ee1-4428-49dd-95fc-3d5e610933d1";

fn pick(word: &str) -> Option<Pick> {
    Some(Pick::Is(word.to_string()))
}

fn written(file: &Path, text: &str, at: SystemTime) {
    std::fs::write(file, text).unwrap();
    std::fs::File::options().write(true).open(file).unwrap().set_modified(at).unwrap();
}

/// A time as the reader counts it, in Unix seconds.
fn seconds(at: SystemTime) -> u64 {
    at.duration_since(UNIX_EPOCH).unwrap().as_secs()
}

/// The folder of a session as the program fills it: the two files that are read, and two that are not (what `meta.json` and the sandbox's file hold here is made up).
fn session(folder: &Path, model: &str, effort: &str, at: SystemTime) {
    written(&folder.join("grok-session-model"), model, at);
    written(&folder.join("grok-session-effort"), effort, at);
    written(&folder.join("meta.json"), r#"{"schemaVersion":1,"isArchived":false,"latestRootBlobIdHex":"not-read"}"#, at);
    written(&folder.join("grok-sandbox-profile"), "off", at);
}

fn option(id: &str, category: &str, current: &str, values: &[&str]) -> Setting {
    let choice = |value: &&str| Choose { value: value.to_string(), name: value.to_string(), note: String::new(), group: String::new() };
    Setting { id: id.to_string(), name: id.to_string(), category: category.to_string(), current: current.to_string(), choices: values.iter().map(choice).collect(), note: String::new() }
}

#[test]
fn the_model_and_the_level_that_the_screen_wrote_after_it_began_are_read() {
    let folder = place("unified-read");
    let since = seconds(SystemTime::now());
    session(&folder, "grok-4.7", "grok-4.7\nhigh", seconds_on(60));
    assert_eq!(read_in(&folder, since), Found { model: pick("grok-4.7"), effort: pick("high"), ..Found::default() });
    // A line break at the end of either file, or a carriage return before it, is no part of the word.
    session(&folder, "grok-4.6\n", "grok-4.6\r\nxhigh\r\n", seconds_on(60));
    assert_eq!(read_in(&folder, since), Found { model: pick("grok-4.6"), effort: pick("xhigh"), ..Found::default() });
}

#[test]
fn files_written_in_the_first_seconds_after_the_screen_began_are_the_program_starting_and_say_nothing() {
    let folder = place("unified-grace");
    let since = seconds(SystemTime::now());
    session(&folder, "grok-4.7", "grok-4.7\nhigh", SystemTime::now());
    assert_eq!(read_in(&folder, since), Found::default(), "the program writing its own picks back as it opens the session");
    session(&folder, "grok-4.7", "grok-4.7\nhigh", seconds_ago(600));
    assert_eq!(read_in(&folder, since), Found::default(), "what the session was made with, from before the screen began");
}

#[test]
fn a_level_is_laid_over_the_model_it_is_the_level_of_and_over_no_other() {
    let folder = place("unified-level");
    let since = seconds(SystemTime::now());
    session(&folder, "grok-4.7", "grok-4.6\nlow", seconds_on(60));
    assert_eq!(read_in(&folder, since), Found { model: pick("grok-4.7"), ..Found::default() }, "a level of another model than the one picked");
    // Only the level was changed: the model's file is from before the screen began and names the model that the level's file does.
    written(&folder.join("grok-session-model"), "grok-4.7", seconds_ago(600));
    written(&folder.join("grok-session-effort"), "grok-4.7\nxhigh", seconds_on(60));
    assert_eq!(read_in(&folder, since), Found { effort: pick("xhigh"), ..Found::default() });
    // The level of a model that nothing names is the level of none.
    std::fs::remove_file(folder.join("grok-session-model")).unwrap();
    assert_eq!(read_in(&folder, since), Found::default());
}

#[test]
fn a_word_that_is_not_one_of_the_programs_is_not_taken_for_a_pick() {
    let since = seconds(SystemTime::now());
    let model = Found { model: pick("grok-4.7"), ..Found::default() };
    let cases = [
        ("empty files", "", "", Found::default()),
        ("a model of two words", "grok 4.7", "grok 4.7\nhigh", Found::default()),
        ("a control character in the model", "grok-4.7\u{7}", "grok-4.7\u{7}\nhigh", Found::default()),
        ("a control character in the level", "grok-4.7", "grok-4.7\nhi\u{1b}gh", model.clone()),
        ("no line for the level", "grok-4.7", "grok-4.7", model.clone()),
        ("a level of blanks", "grok-4.7", "grok-4.7\n   \n", model.clone()),
        ("a level of two words", "grok-4.7", "grok-4.7\nvery high", model.clone()),
    ];
    for (name, model_text, effort_text, expected) in cases {
        let folder = place(&format!("unified-word-{}", name.replace(' ', "-")));
        written(&folder.join("grok-session-model"), model_text, seconds_on(60));
        written(&folder.join("grok-session-effort"), effort_text, seconds_on(60));
        assert_eq!(read_in(&folder, since), expected, "{name}");
    }
}

#[test]
fn a_file_that_is_too_long_or_is_no_file_or_is_not_there_says_nothing() {
    let folder = place("unified-odd");
    let since = seconds(SystemTime::now());
    assert_eq!(read_in(&folder.join("no-such-session"), since), Found::default(), "a session that has no folder");
    written(&folder.join("grok-session-model"), &"g".repeat(4096), seconds_on(60));
    std::fs::create_dir(folder.join("grok-session-effort")).unwrap();
    assert_eq!(read_in(&folder, since), Found::default(), "a model's file too long to be one, and a folder where the level's file is");
}

#[test]
fn a_session_of_the_unified_program_gives_its_picks_to_the_thread_that_goes_back_to_it_and_the_other_program_gives_none() {
    let base = place("unified-whole").join(".cursor");
    let cwd = place("unified-whole-project");
    let session_folder = base.join("grok-home").join("agent-host").join("sessions").join(ID);
    std::fs::create_dir_all(&session_folder).unwrap();
    session(&session_folder, "grok-4.6", "grok-4.6\nxhigh", seconds_on(60));
    let _places = bases_for_test(Bases::one(&base));
    let look = Look { product: Product::Cursor, cwd: &cwd, session: ID, since: SystemTime::now(), alone: true };
    // Cursor's own program (and one that is not known yet) keeps its chats elsewhere, and none of them is this session.
    assert_eq!(session_picks::read(&look), Found::default());
    let _kind = forced(ProgramKind::Unified);
    let found = session_picks::read(&look);
    assert_eq!(found, Found { model: pick("grok-4.6"), effort: pick("xhigh"), ..Found::default() }, "the mode is not in either file and is not guessed");
    let held = [
        option("model", "model", "grok-4.7", &["default", "grok-4.7", "grok-4.6"]),
        option("reasoning_effort", "thought_level", "high", &["low", "medium", "high", "xhigh"]),
        option("mode", "mode", "plan", &["default", "plan", "ask"]),
    ];
    let over = found.over(&held);
    let words: Vec<(&str, &str)> = over.iter().map(|setting| (setting.id.as_str(), setting.current.as_str())).collect();
    assert_eq!(words, [("model", "grok-4.6"), ("reasoning_effort", "xhigh"), ("mode", "plan")], "the model and the level are what the screen has, the mode is what the Thread held");
}
