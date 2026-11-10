//! What Cursor Agent's folder says that a person did on its screen (`session_picks_cursor`), and how an option that is named by its id is laid over the held one (`Found::named`).
//!
//! The agent's files are made by the test in a folder of its own that the reader is told of (`cursor_live::bases_for_test`), never the person's `~/.cursor`: the chat's store with the
//! `sqlite3` program that the reader itself uses (a test that needs it says so and passes where there is none), its `meta.json` and the config that the screen's menu writes. No agent runs.

use super::session_picks::{self, Found, Look, Pick};
use super::session_picks_cursor::{Chat, Config, config_json_in, found_in, mode_on_footer, mode_on_opencode_footer, row_in, thread_mode, turn_in};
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
    let found = session_picks::read(&Look { product: Product::Cursor, cwd: &folder, session: ID, since: SystemTime::now(), alone: true });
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
    let found = session_picks::read(&Look { product: Product::Cursor, cwd: std::path::Path::new("/nowhere"), session: ID, since: SystemTime::now(), alone: true });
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

// ---- the foot of the screen, for a mode that no file holds yet ---------------------------------------------------------------------------

/// The screen of Cursor Agent as `Terminal::screen_text` gives it: every row of the pane with a newline after it, `rows` of them. The agent draws from the TOP of the pane while its chat is new, so
/// what lies under the last row it drew is blank (`real_screens/cursor-agent-2026.11.05_110x34_empty.txt` is 14 rows of 34). `foot` is the line over the model, which the agent draws in Plan, Debug
/// and Ask and not in its own mode.
fn cursor_screen(foot: Option<&str>, rows: usize) -> String {
    let mut lines = vec![
        "",
        "",
        "  Cursor Agent",
        "  v2026.11.05-86047df",
        "  Tip: Try Cursor Grok 4.7 via /model, frontier intelligence at a fraction of the cost.",
        "",
        "",
        "",
        "",
        "  → Plan, search, build anything",
        "",
    ];
    lines.extend(foot);
    lines.extend(["  Auto", "  /private/tmp/live/work-c103-cursor-110"]);
    lines.resize(rows, "");
    lines.iter().map(|line| format!("{line}\n")).collect()
}

#[test]
fn the_foot_line_of_cursors_screen_says_the_mode_that_no_file_holds_until_the_first_message() {
    // A chat that has sent nothing has no store (the first message makes it), so Shift+Tab leaves no trace in any file: the screen's own foot line is the only word of the mode.
    let on = |foot: Option<&str>| mode_on_footer(&cursor_screen(foot, 34));
    assert_eq!(on(Some("  Plan (shift+tab to cycle)")), Some("plan"));
    assert_eq!(on(Some("  Debug (shift+tab to cycle)")), Some("debug"));
    assert_eq!(on(Some("  Ask (shift+tab to cycle)")), Some("search"));
    // They are the words that the store's row says for a chat that has one, so the Thread names them as it does there: Debug is the agent mode with another prompt.
    let thread = |word: &str| on(Some(&format!("  {word} (shift+tab to cycle)"))).and_then(thread_mode);
    assert_eq!([thread("Plan"), thread("Debug"), thread("Ask")], [Some("plan"), Some("agent"), Some("ask")]);
    // The agent's own mode has no such line, and a taller or a shorter pane shows the same screen.
    assert_eq!(on(None), None);
    assert_eq!(mode_on_footer(&cursor_screen(Some("  Plan (shift+tab to cycle)"), 60)), Some("plan"));
    assert_eq!(mode_on_footer(&cursor_screen(Some("  Plan (shift+tab to cycle)"), 15)), Some("plan"));
    assert_eq!(mode_on_footer(""), None);
    // The same words in an answer of the Thread are text: only the last eight rows that were drawn are the foot, and the middle of a screen is not.
    let answer = |at: usize| -> String { (1..=30).map(|row| if row == at { "  Plan (shift+tab to cycle)\n".to_string() } else { format!("  row {row} of what the agent answered\n") }).collect() };
    assert_eq!(mode_on_footer(&answer(23)), Some("plan"), "the eighth row from the end is the farthest that counts");
    assert_eq!(mode_on_footer(&answer(22)), None);
    assert_eq!(mode_on_footer(&answer(12)), None, "the middle of the screen");
    // A line has to BEGIN with a mode's whole word and hold the hint, and the last such line is the one that counts.
    assert_eq!(on(Some("  Planning (shift+tab to cycle)")), None);
    assert_eq!(on(Some("  The Plan (shift+tab to cycle)")), None);
    assert_eq!(on(Some("  Plan the work")), None);
    assert_eq!(on(Some("  ⏵⏵ accept edits on (shift+tab to cycle)")), None);
    assert_eq!(mode_on_footer("  Ask (shift+tab to cycle)\n  Plan (shift+tab to cycle)\n  Auto\n"), Some("plan"));
    // The card's reader decides which agent's screen is read this way: Cursor Agent's words are no other agent's.
    let screen = cursor_screen(Some("  Plan (shift+tab to cycle)"), 34);
    assert_eq!(session_picks::mode_on_screen(Product::Cursor, &screen), pick("plan"));
    assert_eq!(session_picks::mode_on_screen(Product::Claude, &screen), None);
    assert_eq!(session_picks::mode_on_screen(Product::OpenCode, &screen), None);
}

/// The home screen of OpenCode as `Terminal::screen_text` gives it (`real_screens/opencode-1.19.0_110x34_empty.txt`): the prompt box stands in the MIDDLE of the pane while the screen is new, its last
/// line `Agent · model provider` over a bar of `▀` and the row of hints, and the folder and the version stand on the last row. `model_line` is the box's last line and `hints` the row under the bar.
fn opencode_screen(model_line: &str, hints: &str, rows: usize) -> String {
    let mut lines: Vec<String> = vec![String::new(); (rows - 8) / 2];
    lines.extend([
        "                  ┃".to_string(),
        "                  ┃  Ask anything… \"Fix a TODO in the codebase\"".to_string(),
        "                  ┃".to_string(),
        format!("                  ┃  {model_line}"),
        format!("                  ╹{}", "▀".repeat(40)),
        format!("                                                                  {hints}"),
    ]);
    lines.resize(rows - 1, String::new());
    lines.push("  /private/tmp/live/work-c103-opencode-110                                                            1.19.0".to_string());
    lines.iter().map(|line| format!("{line}\n")).collect()
}

const HINTS: &str = "tab agents  ctrl+p commands";

#[test]
fn the_prompt_box_of_opencodes_screen_says_the_agent_that_no_file_holds_until_the_first_message() {
    // OpenCode keeps what Tab chose in its memory until the first message (its database has no session before that), so the box on the screen is the only word of the agent.
    let on = |model_line: &str| mode_on_opencode_footer(&opencode_screen(model_line, HINTS, 34));
    assert_eq!(on("Build · glm-5.3-flash router"), Some("build"));
    assert_eq!(on("Plan · glm-5.3-flash router"), Some("plan"));
    assert_eq!(on("Plan · glm-5.3-flash router · high"), Some("plan"), "a variant that was chosen follows the provider");
    // The box is in the middle of the pane while the screen is new: a tall pane has it far above the last rows, and the hints under it are what tell it from any other line.
    assert_eq!(mode_on_opencode_footer(&opencode_screen("Plan · glm-5.3-flash router", HINTS, 80)), Some("plan"));
    // A person's own agents are never guessed, and neither is a box with no hints near it (a dialog over it, a pane too narrow to draw them).
    assert_eq!(on("Review · glm-5.3-flash router"), None);
    assert_eq!(on("Build the app · glm-5.3-flash router"), None, "the first words typed in the box are no agent");
    assert_eq!(mode_on_opencode_footer(&opencode_screen("Plan · glm-5.3-flash router", "ctrl+p commands", 34)), None);
    let box_and_hints = |blank_rows: usize| format!("  ┃  Plan · glm-5.3-flash router\n  ╹▀▀▀▀▀▀\n{}  {HINTS}\n", "\n".repeat(blank_rows));
    assert_eq!(mode_on_opencode_footer(&box_and_hints(1)), Some("plan"), "the hints three rows under the model line are the farthest that count");
    assert_eq!(mode_on_opencode_footer(&box_and_hints(2)), None);
    // While a turn is at work the hints stand beside its progress, and the header of the turn (`▣  Build · ...`, the agent it ran with) is no box.
    let working = "  ┃\n  ┃  Reply with the single word PONG and nothing else.\n  ┃\n\n     ▣  Build · glm-5.3-flash\n\n\n  ┃\n  ┃\n  ┃\n  ┃  Plan · glm-5.3-flash router\n  ╹▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀\n   ■■⬝⬝⬝⬝⬝⬝  esc interrupt                       tab agents  ctrl+p commands\n";
    assert_eq!(mode_on_opencode_footer(working), Some("plan"));
    // The words of an earlier message that look like the box have no hints under them, and the last box with hints is the one that counts.
    assert_eq!(mode_on_opencode_footer("  ┃  Build · glm-5.3-flash router\n  ┃\n\n     ▣  Plan · glm-5.3-flash\n"), None);
    assert_eq!(mode_on_opencode_footer(&format!("  ┃  Plan · hello\n  ┃\n\n{}", opencode_screen("Build · glm-5.3-flash router", HINTS, 34))), Some("build"));
    assert_eq!(mode_on_opencode_footer(""), None);
    // The card's reader decides which agent's screen is read this way.
    let screen = opencode_screen("Plan · glm-5.3-flash router", HINTS, 34);
    assert_eq!(session_picks::mode_on_screen(Product::OpenCode, &screen), pick("plan"));
    assert_eq!(session_picks::mode_on_screen(Product::Cursor, &screen), None);
    assert_eq!(session_picks::mode_on_screen(Product::Codex, &screen), None);
}
