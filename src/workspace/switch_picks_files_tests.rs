//! What a person sets on the screen of an agent that keeps its session as a file is what the Thread that comes back is asked for (`vendors::session_picks`, item 3 of the
//! switch that carries the picks). The files are made by the test as the agents write them (the lines that a `/model` or a change of level leaves, with the time they carry),
//! in a home of the test's own, and what the window would have asked of the Thread is read from `fork_carry::asked_in_test`. The lines themselves are read by
//! `vendors::session_picks_lines_tests`; here is the way from them to the Thread. No agent runs.

use super::switch_picks_tests::{option, pair, there_and_back_after};
use super::switch_unwritten_tests::folder;
use crate::chat::Setting;
use crate::sessions::Product;
use crate::vendors::dsh::iso_of;
use gpui_kit::TestAppContext;
use std::time::{SystemTime, UNIX_EPOCH};

/// A time after the screen began (and after the seconds in which a program that starts writes its own state), as a line of a transcript names it.
fn later() -> String {
    iso_of(SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs() + 120)
}

const LEVELS: [&str; 6] = ["default", "low", "medium", "high", "xhigh", "max"];
const MODES: [&str; 3] = ["default", "acceptEdits", "plan"];

/// A Claude Thread's own options: the first model and the level `high` that the person picked in it, in the agent's own mode.
fn claude_thread() -> Vec<Setting> {
    vec![option("model", "model", "sonnet", &["sonnet", "opus"]), option("effort", "thought_level", "high", &LEVELS), option("mode", "mode", "default", &MODES)]
}

/// What the agent of the Thread that comes back says of the session (its own defaults: the worst it can say).
fn claude_defaults() -> Vec<Setting> {
    vec![option("model", "model", "sonnet", &["sonnet", "opus"]), option("effort", "thought_level", "default", &LEVELS), option("mode", "mode", "default", &MODES)]
}

/// The row that Claude Code keeps for a slash command typed with a word after it.
fn typed(command: &str, word: &str) -> String {
    let said = format!("<command-name>{command}</command-name>\\n<command-message>{}</command-message>\\n<command-args>{word}</command-args>", command.trim_start_matches('/'));
    format!(r#"{{"type":"user","timestamp":"{}","message":{{"role":"user","content":"{said}"}}}}"#, later())
}

#[gpui_kit::test]
fn a_model_and_a_level_typed_on_the_screen_of_claude_code_are_asked_of_the_thread_that_comes_back(cx: &mut TestAppContext) {
    // The Thread had the first model at `high`. On the screen the person typed `/model opus` and `/effort max`: what comes back is asked for them, the model first,
    // and not for the `high` that the Thread had (which is what the Thread that came back showed before).
    let screen = [typed("/model", "opus"), typed("/effort", "max")];
    let trip = there_and_back_after(cx, "claude-typed", Product::Claude, 1, claude_thread(), claude_defaults(), None, &screen);
    assert_eq!(trip.asked, [pair("model", "opus"), pair("effort", "max")]);
}

#[gpui_kit::test]
fn a_screen_of_claude_code_that_changed_nothing_leaves_the_thread_what_it_had(cx: &mut TestAppContext) {
    // No line after the screen began: the Thread's own picks are asked for as they were (the level; the model is the agent's own already).
    let trip = there_and_back_after(cx, "claude-quiet", Product::Claude, 1, claude_thread(), claude_defaults(), None, &[]);
    assert_eq!(trip.asked, [pair("effort", "high")]);
}

#[gpui_kit::test]
fn the_mode_a_prompt_ran_in_on_the_screen_of_claude_code_is_asked_of_the_thread(cx: &mut TestAppContext) {
    // The person pressed Shift+Tab to plan mode on the screen and sent a prompt: the record of the prompt says the mode it ran in.
    let prompt = format!(r#"{{"type":"user","timestamp":"{}","permissionMode":"plan","message":{{"role":"user","content":"look at the tests"}}}}"#, later());
    let trip = there_and_back_after(cx, "claude-mode", Product::Claude, 1, claude_thread(), claude_defaults(), None, &[prompt]);
    assert_eq!(trip.asked, [pair("effort", "high"), pair("mode", "plan")], "the mode the screen ran in, over the level that the Thread had and the screen did not touch");
}

#[gpui_kit::test]
fn a_level_that_the_agents_settings_force_is_not_asked_whatever_was_typed_on_the_screen(cx: &mut TestAppContext) {
    // Claude Code's own settings say `max` for every session: a `/effort low` on the screen is beaten by them, the agent takes no notice of a level, and the chip of the Thread
    // says the level that is in force (`chat_options::footer_in`), so the level is not asked for.
    let person = folder("picks-files-forced");
    std::fs::create_dir_all(person.join("home/.claude")).unwrap();
    std::fs::write(person.join("home/.claude/settings.json"), r#"{"env":{"CLAUDE_CODE_EFFORT_LEVEL":"max"}}"#).unwrap();
    let _home = crate::procinfo::pin_home_in_test(person.join("home"));
    let _environment = crate::vendors::forced_effort::pin_environment_in_test(&[]);
    let screen = [typed("/model", "opus"), typed("/effort", "low")];
    let trip = there_and_back_after(cx, "claude-forced", Product::Claude, 1, claude_thread(), claude_defaults(), None, &screen);
    assert_eq!(trip.asked, [pair("model", "opus")], "the level in force is not asked for");
    let _ = std::fs::remove_dir_all(&person);
}

#[gpui_kit::test]
fn a_model_and_a_level_changed_on_the_screen_of_omp_are_asked_of_the_thread(cx: &mut TestAppContext) {
    // omp writes a `model_change` line (one word, `provider/id`, with the role it is for) and a `thinking_level_change` line (with what was configured). The model that
    // another role keeps is no pick of the Thread.
    let models = ["anthropic/claude-sonnet-4-5", "anthropic/claude-opus-4-5"];
    let levels = ["off", "low", "medium", "high", "auto"];
    let thread = vec![option("model", "model", models[0], &models), option("thinking", "thought_level", "low", &levels)];
    let answer = vec![option("model", "model", models[0], &models), option("thinking", "thought_level", "auto", &levels)];
    let screen = [
        format!(r#"{{"type":"model_change","id":"m1","timestamp":"{}","model":"anthropic/claude-opus-4-5","role":"default"}}"#, later()),
        format!(r#"{{"type":"model_change","id":"m2","timestamp":"{}","model":"anthropic/claude-sonnet-4-5","role":"smol"}}"#, later()),
        format!(r#"{{"type":"thinking_level_change","id":"t1","timestamp":"{}","thinkingLevel":"high","configured":"high"}}"#, later()),
    ];
    let trip = there_and_back_after(cx, "omp-changed", Product::Omp, 1, thread, answer, None, &screen);
    assert_eq!(trip.asked, [pair("model", models[1]), pair("thinking", "high")]);
}

#[gpui_kit::test]
fn a_turn_on_the_screen_of_codex_is_asked_of_the_thread_as_the_model_and_the_level_it_ran_with(cx: &mut TestAppContext) {
    // Codex keeps the model and the level of each turn in the rollout (`turn_context`).
    let models = ["gpt-5.2", "gpt-5.2-codex"];
    let levels = ["low", "medium", "high"];
    let thread = vec![option("model", "model", models[0], &models), option("effort", "thought_level", "medium", &levels)];
    let answer = vec![option("model", "model", models[0], &models), option("effort", "thought_level", "medium", &levels)];
    let screen = [format!(r#"{{"type":"turn_context","timestamp":"{}","payload":{{"model":"gpt-5.2-codex","effort":"high"}}}}"#, later())];
    let trip = there_and_back_after(cx, "codex-turn", Product::Codex, 1, thread, answer, None, &screen);
    assert_eq!(trip.asked, [pair("model", "gpt-5.2-codex"), pair("effort", "high")]);
}

#[gpui_kit::test]
fn the_screen_of_claude_code_begins_in_the_mode_of_its_thread_between_the_model_and_the_session(cx: &mut TestAppContext) {
    let mut thread = claude_thread();
    thread[0].current = "opus".into();
    thread[2].current = "plan".into();
    let trip = there_and_back_after(cx, "claude-line-mode", Product::Claude, 1, thread, claude_defaults(), None, &[]);
    assert!(trip.screen.starts_with("claude --model opus "), "{}", trip.screen);
    assert!(trip.screen.contains(" --permission-mode plan --resume claude-session-1"), "the mode stands after the model and the level and before the session: {}", trip.screen);
}
