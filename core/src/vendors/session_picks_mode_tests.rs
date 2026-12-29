//! The flag that starts an agent's screen in the mode that its Thread is in (`vendors::session_picks::ModeFlag`; `Product::terminal_with_in`).
//!
//! The model and the level of a Thread already went on the line of the screen (`terminal_picks`); the mode did not, so a Thread in plan mode opened a screen that
//! asked for edits. A card names a flag only where the agent's own help does (Claude Code `--permission-mode`, Cursor Agent `--mode`, OpenCode `--agent`) and the
//! words of the Thread that it takes; a mode that is the agent's own first choice is no flag, a mode that would lift what the agent asks before it acts never goes on a line
//! that a Thread begins, and no card has a flag for what its help does not name (omp, Codex, pi, Gemini, dsh).

use crate::chat::{Choose, Setting};
use crate::sessions::Product;

const SESSION: &str = "ses_mode_1";

fn setting(id: &str, category: &str, current: &str, values: &[&str]) -> Setting {
    let choices = values.iter().map(|value| Choose { value: value.to_string(), name: value.to_string(), note: String::new(), group: String::new() }).collect();
    Setting { id: id.into(), name: id.into(), category: category.into(), current: current.into(), choices, note: String::new() }
}

/// The Thread of an agent at `current` of its own modes `all`.
fn in_mode(current: &str, all: &[&str]) -> Vec<Setting> {
    vec![setting("mode", "mode", current, all)]
}

/// The line that `terminal` gives for the session with `flags` after the program: what the person is given when the Thread has something to say.
fn with(product: Product, flags: &str) -> String {
    let plain = product.terminal(Some(SESSION)).expect("a screen");
    match plain.split_once(' ') {
        Some((program, rest)) => format!("{program} {flags} {rest}"),
        None => format!("{plain} {flags}"),
    }
}

fn line(product: Product, picks: &[Setting]) -> String {
    product.terminal_with(Some(SESSION), picks).expect("a screen")
}

fn plain(product: Product) -> String {
    product.terminal(Some(SESSION)).expect("a screen")
}

/// The line of a screen of OpenCode begun on this computer whose program is read as the 1 line: the only line whose screen takes `--agent` (`vendors::opencode::here`).
fn opencode_line(picks: &[Setting]) -> String {
    let _one = crate::vendors::opencode::forced(crate::vendors::opencode::Line::One);
    Product::OpenCode.terminal_with_in(Some(SESSION), picks, Some("/work/app")).expect("a screen")
}

const CLAUDE: [&str; 6] = ["default", "acceptEdits", "plan", "bypassPermissions", "dontAsk", "auto"];

#[test]
fn the_screen_of_claude_code_begins_in_the_permission_mode_of_its_thread() {
    assert_eq!(line(Product::Claude, &in_mode("plan", &CLAUDE)), with(Product::Claude, "--permission-mode plan"));
    assert_eq!(line(Product::Claude, &in_mode("acceptEdits", &CLAUDE)), with(Product::Claude, "--permission-mode acceptEdits"));
    // `auto` is a newer mode than the flag: a CLI that does not know it would refuse the screen, so the screen begins as its own default does.
    assert_eq!(line(Product::Claude, &in_mode("auto", &CLAUDE)), plain(Product::Claude));
    // The agent's own mode is no flag: the screen begins as it always did.
    assert_eq!(line(Product::Claude, &in_mode("default", &CLAUDE)), plain(Product::Claude));
}

#[test]
fn a_mode_that_lifts_what_the_agent_asks_before_it_acts_is_never_put_on_the_line_of_a_screen() {
    for risky in ["bypassPermissions", "dontAsk", "yolo", "BypassPermissions", "bypass"] {
        assert_eq!(line(Product::Claude, &in_mode(risky, &CLAUDE)), plain(Product::Claude), "{risky}");
    }
}

#[test]
fn the_mode_comes_after_the_model_and_the_level_and_before_the_session() {
    let picks = vec![
        setting("model", "model", "opus", &["sonnet", "opus"]),
        setting("effort", "thought_level", "xhigh", &["default", "low", "medium", "high", "xhigh", "max"]),
        setting("mode", "mode", "plan", &CLAUDE),
    ];
    assert_eq!(line(Product::Claude, &picks), format!("claude --model opus --effort xhigh --permission-mode plan --resume {SESSION}"));
}

#[test]
fn the_screen_of_cursor_agent_begins_in_plan_or_ask_and_its_own_agent_mode_is_no_flag() {
    let modes = ["agent", "plan", "ask"];
    assert_eq!(line(Product::Cursor, &in_mode("plan", &modes)), with(Product::Cursor, "--mode plan"));
    assert_eq!(line(Product::Cursor, &in_mode("ask", &modes)), with(Product::Cursor, "--mode ask"));
    assert_eq!(line(Product::Cursor, &in_mode("agent", &modes)), plain(Product::Cursor));
}

#[test]
fn the_screen_of_opencode_begins_with_the_agent_of_its_thread_by_name_unless_it_is_its_first() {
    let modes = ["build", "plan", "my-reviewer"];
    // Mended to the new fact: `line` begins a screen on another computer, whose program is not read, and OpenCode's `--agent` goes only on the line of a program read as the 1 line.
    assert_eq!(opencode_line(&in_mode("plan", &modes)), with(Product::OpenCode, "--agent plan"));
    assert_eq!(opencode_line(&in_mode("my-reviewer", &modes)), with(Product::OpenCode, "--agent my-reviewer"), "its modes are the names of its agents, a person's own too");
    assert_eq!(opencode_line(&in_mode("build", &modes)), plain(Product::OpenCode), "the first of its agents is the one that it begins with");
    assert_eq!(line(Product::OpenCode, &in_mode("plan", &modes)), plain(Product::OpenCode), "a program that is not read is given the session's line");
}

#[test]
fn a_name_that_is_not_a_plain_word_never_reaches_the_line() {
    let hostile = ["-p", "--dangerously-skip-permissions", "a b", "plan; rm -rf ~", "$(id)", "`id`", "plan\nbuild", "x'y", "", "default"];
    for name in hostile {
        let modes = ["build", name];
        assert_eq!(opencode_line(&in_mode(name, &modes)), plain(Product::OpenCode), "{name:?}");
    }
}

#[test]
fn an_agent_whose_help_names_no_flag_for_the_mode_begins_as_it_always_did() {
    for product in [Product::Omp, Product::Pi, Product::Codex, Product::Gemini, Product::Dsh] {
        let picks = in_mode("plan", &["default", "plan"]);
        assert_eq!(product.terminal_with(Some(SESSION), &picks), product.terminal(Some(SESSION)), "{product:?}");
    }
}

#[test]
fn a_thread_with_no_mode_option_or_with_another_kind_of_option_called_mode_adds_nothing() {
    // The option that has the id `mode` but is no mode of the protocol's (its category says what it is) is not read as one.
    let other = vec![setting("mode", "approval", "plan", &["default", "plan"])];
    assert_eq!(line(Product::Claude, &other), plain(Product::Claude));
    assert_eq!(line(Product::Claude, &[]), plain(Product::Claude));
}
