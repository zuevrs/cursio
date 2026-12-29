//! The engine and the cards against what real agents say first (`fix128_recorded_wires`, w4): the answers of `initialize` and `session/new` that
//! were recorded from Claude, Codex, omp (its ACP mode) and dsh, and the answer of pi that is not signed in. Each is played by `cassette.rs`; what
//! the window was told is read, and so is what the footer of the Thread makes of it through the card of that agent (`vendors::by_binary`).
//!
//! The expectations are written by hand from the lines of the wires (`src/acp/tests/wires/*-handshake*.jsonl`): the modes, models and levels that
//! the agent said, in its order, with its names and its words, and the one it said is on now. Nothing in them was copied from what the engine
//! made of the lines. Each is a function of a played wire that returns what is wrong, so that the test that shows it red with one word of the
//! recording changed (`red_when_changed`) can say what it failed with.

use super::cassette::{first_at, need, red_when_changed, Cassette};
use super::*;
use crate::chat_options::{footer, Footer, OtherKind};

const CLAUDE: &str = "claude-0.99.0-handshake";
const CODEX: &str = "codex-2.3.0-handshake";
const OMP: &str = "omp-18.13.3-acp-handshake";
const DSH: &str = "dsh-0.0.1-handshake";
const PI: &str = "pi-0.0.34-handshake-unsigned";

// ---- reading what the window was told

/// What can be changed in the session, as the window was last told.
fn last_settings(told: &[chat::Event]) -> Result<Vec<chat::Setting>, String> {
    told.iter()
        .rev()
        .find_map(|event| match event {
            chat::Event::Settings { items } => Some(items.clone()),
            _ => None,
        })
        .ok_or_else(|| "the Thread is never told what can be changed in the session".to_string())
}

fn find<'a>(settings: &'a [chat::Setting], id: &str) -> Result<&'a chat::Setting, String> {
    settings.iter().find(|setting| setting.id == id).ok_or_else(|| format!("the Thread has no setting {id}; it has {:?}", settings.iter().map(|setting| setting.id.as_str()).collect::<Vec<_>>()))
}

fn values(setting: &chat::Setting) -> Vec<&str> {
    setting.choices.iter().map(|choice| choice.value.as_str()).collect()
}

fn names(setting: &chat::Setting) -> Vec<&str> {
    setting.choices.iter().map(|choice| choice.name.as_str()).collect()
}

fn notes(setting: &chat::Setting) -> Vec<&str> {
    setting.choices.iter().map(|choice| choice.note.as_str()).collect()
}

/// One list of what the agent said against the same list in the Thread.
fn same(what: &str, wire: &[&str], thread: &[&str]) -> Result<(), String> {
    need(wire == thread, || format!("{what}: the agent says {wire:?}; the Thread has {thread:?}"))
}

fn is_told(told: &[chat::Event], is: impl Fn(&chat::Event) -> bool, words: &str) -> Result<(), String> {
    need(first_at(told, is).is_some(), || words.to_string())
}

/// What the Thread calls the agent (the `who` of its `Hello`, which is what the footer of the Thread is given) and the card of the agent, found
/// from the program that runs it, as the Thread finds it (`vendors::by_binary`). The agent says its own name and version in `initialize` (`says`); since
/// fix176 (t6) the Thread says the name of the agent's card where no `--name` began the line, and the agent's own words are for the details: the old
/// pin here was the agent's own words (`Claude Agent 0.99.0`, `deepseek-harness-acp 0.0.1`), which the side, the footer and the questions then showed.
fn who_and_card(told: &[chat::Event], binary: &str, key: &str, says: &str) -> Result<(String, &'static crate::vendors::VendorSpec), String> {
    // The first Hello has the name of the program (it is said before the agent has answered); the one that says ready has the agent's own.
    let who = told
        .iter()
        .rev()
        .find_map(|event| match event {
            chat::Event::Hello { who, ready: true, .. } => Some(who.clone()),
            _ => None,
        })
        .ok_or("the Thread is never told who the agent is, once it is ready")?;
    let card = crate::vendors::by_binary(binary).ok_or_else(|| format!("no card is found for the program {binary}"))?.spec();
    need(card.key == key, || format!("the program {binary} is the agent {key}; its card says {}", card.key))?;
    need(who == card.display_name && who != says, || format!("the agent says it is {says}; the Thread says the name of its card, {}, and not that: it says {who:?}", card.display_name))?;
    Ok((who, card))
}

/// A row of the menu of modes as the tests read it: its value, its title, its note, and whether it is the one that is on.
type ModeRow<'a> = (&'a str, &'a str, &'a str, bool);

fn rows_of(footer: &Footer) -> Result<(Vec<ModeRow<'_>>, &crate::chat_options::ModelControl), String> {
    let mode = footer.mode.as_ref().ok_or("the footer of the Thread has no control for the mode")?;
    let model = footer.model.as_ref().ok_or("the footer of the Thread has no control for the model")?;
    Ok((mode.rows.iter().map(|row| (row.value.as_str(), row.title.as_str(), row.note.as_str(), row.current)).collect(), model))
}

fn model_tips(model: &crate::chat_options::ModelControl) -> Vec<Option<&str>> {
    model.rows.iter().map(|row| row.tip.as_deref()).collect()
}

fn level_tips(model: &crate::chat_options::ModelControl) -> Vec<Option<&str>> {
    model.levels.iter().map(|level| level.tip.as_deref()).collect()
}

fn level_values(model: &crate::chat_options::ModelControl) -> Vec<&str> {
    model.levels.iter().map(|level| level.value.as_str()).collect()
}

fn level_labels(model: &crate::chat_options::ModelControl) -> Vec<&str> {
    model.levels.iter().map(|level| level.label.as_str()).collect()
}

fn current_level(model: &crate::chat_options::ModelControl) -> Option<&str> {
    model.levels.iter().find(|level| level.current).map(|level| level.value.as_str())
}

fn current_row<'a>(rows: &[(&'a str, &str, &str, bool)]) -> Option<&'a str> {
    rows.iter().find(|row| row.3).map(|row| row.0)
}

fn commands_of(told: &[chat::Event]) -> Result<Vec<chat::Command>, String> {
    commands_told(told).ok_or_else(|| "the Thread is never told the commands of the agent".to_string())
}

// ---- Claude

/// What `@agentclientprotocol/claude-agent-acp` 0.99.0 says: five modes (`default` is the one that is on), `opus` is the model, six levels of
/// effort that begin with `default`, a boolean `ultracode` that is off, and 44 commands; it can fork a session and takes pictures.
fn claude_played(cassette: &Cassette) -> Result<(), String> {
    let told = cassette.heard();
    let settings = last_settings(&told)?;
    let mode = find(&settings, "mode")?;
    same("the modes", &["default", "acceptEdits", "plan", "auto", "bypassPermissions"], &values(mode))?;
    same("the names of the modes", &["Manual", "Accept edits", "Plan", "Auto", "Bypass permissions"], &names(mode))?;
    same(
        "the words of the modes",
        &["Always ask before making changes", "Automatically accept all file edits", "Create a plan before making changes", "Claude handles permission decisions", "Accepts all permissions"],
        &notes(mode),
    )?;
    need(mode.current == "default", || format!("the mode that is on is default; the Thread says {}", mode.current))?;
    let model = find(&settings, "model")?;
    same("the models", &["default", "opus", "fable", "sonnet", "haiku"], &values(model))?;
    need(model.current == "opus" && model.current_name() == "model-a", || format!("the model that is on is opus, named model-a; the Thread says {} named {}", model.current, model.current_name()))?;
    let effort = find(&settings, "effort")?;
    same("the levels of effort", &["default", "low", "medium", "high", "xhigh", "max"], &values(effort))?;
    same("the names of the levels of effort", &["Default", "Low", "Medium", "High", "Xhigh", "Max"], &names(effort))?;
    need(effort.current == "default", || format!("the level that is on is default; the Thread says {}", effort.current))?;
    let ultracode = find(&settings, "ultracode")?;
    need(
        ultracode.category == "model_config" && ultracode.current == "false" && ultracode.note == "Dynamic workflows on every task, at any effort level",
        || format!("ultracode is a switch of the category model_config that is off, for dynamic workflows on every task, at any effort level; the Thread has {ultracode:?}"),
    )?;
    is_told(&told, |event| matches!(event, chat::Event::Forkable { can: true }), "the agent says it can fork a session (sessionCapabilities.fork); the Thread is not told")?;
    is_told(&told, |event| matches!(event, chat::Event::Takes { image: true }), "the agent says it takes pictures (promptCapabilities.image); the Thread is not told")?;
    let commands = commands_of(&told)?;
    need(commands.len() == 44, || format!("the agent says it has 44 commands; the Thread has {}", commands.len()))?;
    for name in ["compact", "context", "model", "mcp"] {
        need(commands.iter().any(|command| command.name == name), || format!("the agent has the command {name}; the Thread has {:?}", commands.iter().map(|command| command.name.as_str()).collect::<Vec<_>>()))?;
    }
    let research = commands.iter().find(|command| command.name == "deep-research").ok_or("the agent has the command deep-research; the Thread has not")?;
    need(research.about.starts_with("Deep research harness"), || format!("the words of deep-research are the agent's; the Thread has {:?}", research.about))?;
    // The card of the agent, and what the footer of the Thread makes of the same words.
    let (who, _card) = who_and_card(&told, "claude-agent-acp", "claude", "Claude Agent 0.99.0")?;
    let footer = footer(&who, &settings);
    let (rows, model_control) = rows_of(&footer)?;
    same("the rows of the mode menu", &["default", "acceptEdits", "plan", "auto", "bypassPermissions"], &rows.iter().map(|row| row.0).collect::<Vec<_>>())?;
    same("the names on the rows of the mode menu", &["Manual", "Accept edits", "Plan", "Auto", "Bypass permissions"], &rows.iter().map(|row| row.1).collect::<Vec<_>>())?;
    same(
        "the words under the rows of the mode menu",
        &["Always ask before making changes", "Automatically accept all file edits", "Create a plan before making changes", "Claude handles permission decisions", "Accepts all permissions"],
        &rows.iter().map(|row| row.2).collect::<Vec<_>>(),
    )?;
    need(current_row(&rows) == Some("default"), || format!("the row that is on is default; the footer says {:?}", current_row(&rows)))?;
    need(model_control.chip == "model-a", || format!("the chip of the model says what the agent calls opus, model-a; it says {:?}", model_control.chip))?;
    same("the models in the menu", &["Default (recommended)", "model-a", "Fable 5.1", "model-b (sonnet)", "model-b (haiku)"], &model_control.rows.iter().map(|row| row.title.as_str()).collect::<Vec<_>>())?;
    let tips = model_tips(model_control);
    need(
        tips == [Some("model-a[1m]"), Some("Custom Opus model"), Some("Fable 5.1 \u{b7} Most capable for your hardest and longest-running tasks \u{b7} $10/$50 per Mtok"), Some("Custom Sonnet model"), Some("Custom Haiku model")],
        || format!("the words under the models are the agent's own; the menu has {tips:?}"),
    )?;
    same("the levels of effort in the menu of the model", &["default", "low", "medium", "high", "xhigh", "max"], &level_values(model_control))?;
    same("the names of the levels of effort in the menu of the model", &["Default", "Low", "Medium", "High", "Xhigh", "Max"], &level_labels(model_control))?;
    need(current_level(model_control) == Some("default"), || format!("the level that is on is default; the menu says {:?}", current_level(model_control)))?;
    need(model_control.levels_id.as_deref() == Some("effort") && model_control.levels_title == "Effort", || format!("the levels are the agent's option effort, called Effort; the menu has {:?} called {:?}", model_control.levels_id, model_control.levels_title))?;
    let other = footer.others.iter().find(|other| other.id == "ultracode").ok_or("the footer has no control for ultracode")?;
    need(
        other.name == "Ultracode" && matches!(other.kind, OtherKind::Switch { on: false, .. }) && other.note.as_deref() == Some("Dynamic workflows on every task, at any effort level"),
        || format!("ultracode is a switch that is off, called Ultracode, for dynamic workflows on every task, at any effort level; the footer has {other:?}"),
    )
}

#[test]
fn the_thread_shows_what_a_real_claude_agent_says_of_its_modes_models_effort_and_ultracode() {
    claude_played(&Cassette::load(CLAUDE)).unwrap_or_else(|why| panic!("{CLAUDE}: {why}"));
}

#[test]
fn the_claude_expectation_is_red_when_the_recorded_mode_or_effort_or_model_says_another_word() {
    let why = red_when_changed(CLAUDE, "Accept edits", "Accept every edit", claude_played);
    assert!(why.contains("Accept every edit"), "{why}");
    let why = red_when_changed(CLAUDE, "\"xhigh\"", "\"extreme\"", claude_played);
    assert!(why.contains("extreme"), "{why}");
    let why = red_when_changed(CLAUDE, "\"currentValue\":\"opus\"", "\"currentValue\":\"sonnet\"", claude_played);
    assert!(why.contains("sonnet"), "{why}");
}

// ---- Codex

/// What `@agentclientprotocol/codex-acp` 2.3.0 says: four modes (`agent` is on, named Auto review), a collaboration mode, eight models (`gpt-6.1-sol`
/// is on) and six levels of effort that end with `ultra` (on), and a boolean `fast-mode` that is off. The older list of the same answer has
/// 44 models written NAME[effort]; the Thread reads the options that the agent gave of the model and of the effort, as it does for every agent
/// that gives them.
fn codex_played(cassette: &Cassette) -> Result<(), String> {
    let told = cassette.heard();
    let settings = last_settings(&told)?;
    let mode = find(&settings, "mode")?;
    same("the modes", &["read-only", "workspace-write", "agent", "agent-full-access"], &values(mode))?;
    same("the names of the modes", &["Read-only", "Workspace access", "Auto review", "Full access"], &names(mode))?;
    need(mode.current == "agent", || format!("the mode that is on is agent; the Thread says {}", mode.current))?;
    need(mode.note == "Approval and sandboxing preset for the session", || format!("the mode setting is for the approval and sandboxing preset; the Thread has {:?}", mode.note))?;
    let collaboration = find(&settings, "collaboration_mode")?;
    same("the collaboration modes", &["default", "plan"], &values(collaboration))?;
    same("the words of the collaboration modes", &["", "Plan before making changes"], &notes(collaboration))?;
    need(collaboration.current == "default" && collaboration.note == "How Codex collaborates for subsequent turns", || format!("the collaboration mode that is on is default, for how Codex collaborates for subsequent turns; the Thread has {collaboration:?}"))?;
    let model = find(&settings, "model")?;
    same("the models", &["gpt-6.1-sol", "gpt-6-astra", "gpt-6-sol", "gpt-6-luna", "gpt-5.6-sol", "gpt-5.6-terra", "gpt-5.6-luna", "gpt-5.5"], &values(model))?;
    same("the names of the models", &["6.1 Sol", "6 Astra", "6 Sol", "6 Luna", "5.6 Sol", "5.6 Terra", "5.6 Luna", "5.5"], &names(model))?;
    need(model.current == "gpt-6.1-sol", || format!("the model that is on is gpt-6.1-sol; the Thread says {}", model.current))?;
    let effort = find(&settings, "reasoning_effort")?;
    same("the levels of reasoning effort", &["low", "medium", "high", "xhigh", "max", "ultra"], &values(effort))?;
    same("the names of the levels of reasoning effort", &["Low", "Medium", "High", "Xhigh", "Max", "Ultra"], &names(effort))?;
    need(effort.current == "ultra", || format!("the level that is on is ultra; the Thread says {}", effort.current))?;
    let fast = find(&settings, "fast-mode")?;
    need(fast.category == "model_config" && fast.current == "false" && fast.note == "1.5x speed, increased usage", || format!("fast-mode is a switch of the category model_config that is off, 1.5x speed, increased usage; the Thread has {fast:?}"))?;
    is_told(&told, |event| matches!(event, chat::Event::Forkable { can: true }), "the agent says it can fork a session; the Thread is not told")?;
    is_told(&told, |event| matches!(event, chat::Event::Takes { image: true }), "the agent says it takes pictures; the Thread is not told")?;
    let (who, _card) = who_and_card(&told, "codex-acp", "codex", "Codex 2.3.0")?;
    let footer = footer(&who, &settings);
    let (rows, model_control) = rows_of(&footer)?;
    same("the names on the rows of the mode menu", &["Read-only", "Workspace access", "Auto review", "Full access"], &rows.iter().map(|row| row.1).collect::<Vec<_>>())?;
    need(current_row(&rows) == Some("agent"), || format!("the row that is on is agent; the footer says {:?}", current_row(&rows)))?;
    need(model_control.chip == "6.1 Sol", || format!("the chip of the model says 6.1 Sol; it says {:?}", model_control.chip))?;
    same("the models in the menu", &["6.1 Sol", "6 Astra", "6 Sol", "6 Luna", "5.6 Sol", "5.6 Terra", "5.6 Luna", "5.5"], &model_control.rows.iter().map(|row| row.title.as_str()).collect::<Vec<_>>())?;
    let tips = model_tips(model_control);
    need(
        tips
            == [
                Some("Latest workhorse model for coding and everyday work."),
                Some("Frontier intelligence for the most demanding work."),
                Some("Previous generation workhorse model."),
                Some("Fast and affordable model for easier tasks."),
                Some("Older generation workhorse model."),
                Some("Older balanced model for straightforward work."),
                Some("Older fast and efficient model."),
                Some("Legacy coding model."),
            ],
        || format!("the words under the models are the agent's own; the menu has {tips:?}"),
    )?;
    let tips = level_tips(model_control);
    need(
        tips
            == [
                Some("Fast responses with lighter reasoning"),
                Some("Balances speed and reasoning depth for everyday tasks"),
                Some("Greater reasoning depth for complex problems"),
                Some("Extra high reasoning depth for complex problems"),
                Some("Maximum reasoning depth for the hardest problems"),
                Some("Maximum reasoning with automatic task delegation"),
            ],
        || format!("the words under the levels are the agent's own; the menu has {tips:?}"),
    )?;
    same("the levels of effort in the menu of the model", &["low", "medium", "high", "xhigh", "max", "ultra"], &level_values(model_control))?;
    same("the names of the levels in the menu of the model", &["Low", "Medium", "High", "Xhigh", "Max", "Ultra"], &level_labels(model_control))?;
    need(current_level(model_control) == Some("ultra"), || format!("the level that is on is ultra; the menu says {:?}", current_level(model_control)))?;
    let in_menu = model_control.fast.as_ref().ok_or("the menu of the model has no switch for Fast mode, and the agent has one (fast-mode)")?;
    need(in_menu.id == "fast-mode" && in_menu.note.as_deref() == Some("1.5x speed, increased usage") && matches!(in_menu.kind, OtherKind::Switch { on: false, .. }), || format!("fast-mode is a switch that is off, 1.5x speed, increased usage; the menu has {in_menu:?}"))?;
    let collaboration_control = footer.others.iter().find(|other| other.id == "collaboration_mode").ok_or("the footer has no control for the collaboration mode")?;
    same("the rows of the collaboration mode", &["default", "plan"], &collaboration_control.rows.iter().map(|row| row.value.as_str()).collect::<Vec<_>>())?;
    need(collaboration_control.rows.iter().any(|row| row.value == "plan" && row.note.as_deref() == Some("Plan before making changes")), || format!("the row plan says Plan before making changes; the footer has {collaboration_control:?}"))
}

#[test]
fn the_thread_shows_what_a_real_codex_says_of_its_modes_models_effort_and_fast_mode() {
    codex_played(&Cassette::load(CODEX)).unwrap_or_else(|why| panic!("{CODEX}: {why}"));
}

#[test]
fn the_codex_expectation_is_red_when_the_recorded_mode_or_level_or_note_says_another_word() {
    let why = red_when_changed(CODEX, "Auto review", "Auto approve", codex_played);
    assert!(why.contains("Auto approve"), "{why}");
    let why = red_when_changed(CODEX, "\"currentValue\":\"ultra\"", "\"currentValue\":\"max\"", codex_played);
    assert!(why.contains("max"), "{why}");
    let why = red_when_changed(CODEX, "1.5x speed, increased usage", "2x speed", codex_played);
    assert!(why.contains("2x speed"), "{why}");
    let why = red_when_changed(CODEX, "Legacy coding model.", "Old coding model.", codex_played);
    assert!(why.contains("Old coding model."), "{why}");
    let why = red_when_changed(CODEX, "Maximum reasoning with automatic task delegation", "Maximum reasoning", codex_played);
    assert!(why.contains("Some(\"Maximum reasoning\")"), "{why}");
}

// ---- omp, in its ACP mode

/// What `omp acp` 18.13.3 says: two modes (`default` is on), four models (the first is on; two of them have the same name), and five levels of
/// thinking of which `high` is on, `Off` and `Auto` begin with a capital and the others do not. The card of omp words its default mode as a person
/// reads it (the agent says only "Standard ACP headless mode"), and the other mode in the agent's own words.
fn omp_played(cassette: &Cassette) -> Result<(), String> {
    let told = cassette.heard();
    let settings = last_settings(&told)?;
    let mode = find(&settings, "mode")?;
    same("the modes", &["default", "plan"], &values(mode))?;
    same("the names of the modes", &["Default", "Plan"], &names(mode))?;
    same(
        "the words of the modes",
        &["Standard ACP headless mode", "Read-only planning mode that drafts a plan to a markdown file before any code changes"],
        &notes(mode),
    )?;
    need(mode.current == "default", || format!("the mode that is on is default; the Thread says {}", mode.current))?;
    let model = find(&settings, "model")?;
    same("the models", &["provider-a/model-a", "provider-a/model-c", "provider-a/model-e", "provider-a/model-g"], &values(model))?;
    same("the names of the models", &["model-b", "model-d", "model-f", "model-f"], &names(model))?;
    need(model.current == "provider-a/model-a", || format!("the model that is on is provider-a/model-a; the Thread says {}", model.current))?;
    let thinking = find(&settings, "thinking")?;
    same("the levels of thinking", &["off", "auto", "low", "medium", "high"], &values(thinking))?;
    same("the names of the levels of thinking", &["Off", "Auto", "low", "medium", "high"], &names(thinking))?;
    need(thinking.current == "high", || format!("the level that is on is high; the Thread says {}", thinking.current))?;
    need(thinking.choices.iter().any(|choice| choice.value == "auto" && choice.note == "Auto-detect per prompt"), || format!("the agent says of auto: Auto-detect per prompt; the Thread has {:?}", notes(thinking)))?;
    is_told(&told, |event| matches!(event, chat::Event::Forkable { can: true }), "the agent says it can fork a session; the Thread is not told")?;
    let (who, _card) = who_and_card(&told, "omp", "omp", "omp 18.13.3")?;
    let footer = footer(&who, &settings);
    let (rows, model_control) = rows_of(&footer)?;
    same("the names on the rows of the mode menu", &["Default", "Plan"], &rows.iter().map(|row| row.1).collect::<Vec<_>>())?;
    need(
        rows[1].2 == "Read-only planning mode that drafts a plan to a markdown file before any code changes",
        || format!("the words of plan are the agent's own; the footer has {:?}", rows[1].2),
    )?;
    // The agent says "Standard ACP headless mode" of its default mode, which says nothing to a person; the card says what that mode lets it do.
    need(
        rows[0].2 == "Full tool access to edit files and run commands",
        || format!("the card of omp says of its default mode that it has full tool access to edit files and run commands; the footer has {:?}", rows[0].2),
    )?;
    need(model_control.chip == "model-b", || format!("the chip of the model says model-b; it says {:?}", model_control.chip))?;
    same("the levels of thinking in the menu of the model", &["off", "auto", "low", "medium", "high"], &level_values(model_control))?;
    same("the names of the levels in the menu of the model", &["Off", "Auto", "Low", "Medium", "High"], &level_labels(model_control))?;
    need(current_level(model_control) == Some("high"), || format!("the level that is on is high; the menu says {:?}", current_level(model_control)))
}

#[test]
fn the_thread_shows_what_a_real_omp_says_of_its_modes_models_and_thinking() {
    omp_played(&Cassette::load(OMP)).unwrap_or_else(|why| panic!("{OMP}: {why}"));
}

#[test]
fn the_omp_expectation_is_red_when_the_recorded_plan_or_level_or_model_says_another_word() {
    let why = red_when_changed(OMP, "Read-only planning mode", "Planning mode", omp_played);
    assert!(why.contains("Planning mode"), "{why}");
    let why = red_when_changed(OMP, "\"currentValue\":\"high\"", "\"currentValue\":\"low\"", omp_played);
    assert!(why.contains("low"), "{why}");
}

// ---- dsh

/// What `deepseek-harness-acp` 0.0.1 says: no modes at all, six models of one group (the first is on, and the value of each is a list of two names
/// in a string), and four levels of `reasoning_effort` of which `high` is on. It cannot fork a session and takes no pictures.
fn dsh_played(cassette: &Cassette) -> Result<(), String> {
    let told = cassette.heard();
    let settings = last_settings(&told)?;
    same("the settings", &["model", "reasoning_effort"], &settings.iter().map(|setting| setting.id.as_str()).collect::<Vec<_>>())?;
    let model = find(&settings, "model")?;
    same(
        "the models",
        &[
            "[\"model-a\",\"model-b\"]",
            "[\"model-a\",\"model-c\"]",
            "[\"model-a\",\"model-f\"]",
            "[\"model-a\",\"model-a\"]",
            "[\"model-a\",\"model-g\"]",
            "[\"model-a\",\"model-k\"]",
        ],
        &values(model),
    )?;
    same("the names of the models", &["model-b", "model-d", "model-d", "model-d", "model-h", "model-l"], &names(model))?;
    need(model.current == "[\"model-a\",\"model-b\"]", || format!("the model that is on is the first; the Thread says {}", model.current))?;
    need(model.choices.iter().all(|choice| choice.group == "model-c"), || format!("the agent puts the six models in the group model-c; the Thread has {:?}", model.choices.iter().map(|choice| choice.group.as_str()).collect::<Vec<_>>()))?;
    let effort = find(&settings, "reasoning_effort")?;
    same("the levels of reasoning effort", &["off", "low", "high", "max"], &values(effort))?;
    same("the names of the levels", &["Off", "Low", "High", "Max"], &names(effort))?;
    same(
        "the words of the levels",
        &["Use for simple tasks that do not need reasoning.", "Prefer for routine or latency-sensitive tasks.", "The default balance for most tasks.", "Reserve for the hardest quality-first tasks."],
        &notes(effort),
    )?;
    need(effort.current == "high" && effort.category == "thought_level", || format!("the level that is on is high, of the category thought_level; the Thread has {effort:?}"))?;
    is_told(&told, |event| matches!(event, chat::Event::Forkable { can: false }), "the agent does not say it can fork a session; the Thread must not offer to")?;
    is_told(&told, |event| matches!(event, chat::Event::Takes { image: false }), "the agent does not take pictures; the Thread must not offer them")?;
    let (who, _card) = who_and_card(&told, "dsh", "dsh", "deepseek-harness-acp 0.0.1")?;
    let footer = footer(&who, &settings);
    need(footer.mode.is_none(), || format!("the agent has no modes, and the footer made one up: {:?}", footer.mode))?;
    need(footer.others.is_empty(), || format!("the agent has nothing besides its model and its levels; the footer has {:?}", footer.others))?;
    let model_control = footer.model.as_ref().ok_or("the footer of the Thread has no control for the model")?;
    need(model_control.chip == "model-b", || format!("the chip of the model says model-b; it says {:?}", model_control.chip))?;
    same("the models in the menu", &["model-b", "model-d", "model-d", "model-d", "model-h", "model-l"], &model_control.rows.iter().map(|row| row.title.as_str()).collect::<Vec<_>>())?;
    // The agent says nothing of the first model and a sentence of each of the five others; each is under its row, whole.
    let tips = model_tips(model_control);
    need(
        tips.len() == 6 && tips[0].is_none() && tips[1..].iter().all(Option::is_some),
        || format!("the agent words five of its six models and not the first; the menu has {tips:?}"),
    )?;
    need(
        tips[2] == Some("Same route as `model-c`; spelling kept for existing configs.") && tips[3] == Some("Pinned to the official model-c API through provider-a."),
        || format!("the words under the third and the fourth model are the agent's own; the menu has {tips:?}"),
    )?;
    same("the levels in the menu of the model", &["off", "low", "high", "max"], &level_values(model_control))?;
    same("the names of the levels in the menu", &["Off", "Low", "High", "Max"], &level_labels(model_control))?;
    need(current_level(model_control) == Some("high"), || format!("the level that is on is high; the menu says {:?}", current_level(model_control)))?;
    need(
        model_control.levels_id.as_deref() == Some("reasoning_effort") && model_control.levels_title == "Reasoning effort",
        || format!("the levels are the agent's option reasoning_effort, called Reasoning effort; the menu has {:?} called {:?}", model_control.levels_id, model_control.levels_title),
    )?;
    let tips: Vec<Option<&str>> = model_control.levels.iter().map(|level| level.tip.as_deref()).collect();
    need(
        tips == [Some("Use for simple tasks that do not need reasoning."), Some("Prefer for routine or latency-sensitive tasks."), Some("The default balance for most tasks."), Some("Reserve for the hardest quality-first tasks.")],
        || format!("the words of the levels are the agent's; the menu has {tips:?}"),
    )
}

#[test]
fn the_thread_shows_what_a_real_dsh_says_of_its_models_and_levels_and_makes_up_no_mode() {
    dsh_played(&Cassette::load(DSH)).unwrap_or_else(|why| panic!("{DSH}: {why}"));
}

#[test]
fn the_dsh_expectation_is_red_when_the_recorded_level_or_note_says_another_word() {
    let why = red_when_changed(DSH, "\"currentValue\":\"high\"", "\"currentValue\":\"max\"", dsh_played);
    assert!(why.contains("max"), "{why}");
    let why = red_when_changed(DSH, "Reserve for the hardest", "Keep for the hardest", dsh_played);
    assert!(why.contains("Keep for the hardest"), "{why}");
}

// ---- pi, which is not signed in

/// What `pi-acp` 0.0.34 says when nobody is signed in to it: it answers `initialize` and offers one way to sign in, a terminal one that runs
/// `pi-acp --terminal-login` ("Launch pi in the terminal"); `session/new` ends in the error -32000 with the words "Authentication required:
/// Configure an API key or log in with an OAuth provider." The Thread is not left empty: it asks, in the agent's own words, to sign in by that way,
/// and when the person says yes the agent's own screen is what runs, with the arguments that the agent gave.
fn pi_played(cassette: &Cassette) -> Result<(), String> {
    let mut talk = cassette.talk();
    let told = cassette.play(&mut talk);
    need(!told.iter().any(|event| matches!(event, chat::Event::Hello { ready: true, .. })), || "the agent has no session, and the Thread says it is ready".to_string())?;
    let ask = told.iter().find_map(|event| match event {
        chat::Event::Ask { id, title, details, offers, shape, .. } => Some((*id, title.clone(), details.clone(), offers.clone(), shape.clone())),
        _ => None,
    });
    let (id, title, details, offers, shape) = ask.ok_or_else(|| format!("the Thread is left with no question of how to sign in: {told:?}"))?;
    // fix176 (t6), the new fact: the card says the name of pi's card. It said the adapter's own words, `Sign in to pi ACP adapter 0.0.34?`. Turned to the new fact
    // by build240 (his A712, «смущают сообщения как у pi»): it is said as the fact it is, `pi is not signed in`, with no question mark, still in the name of pi's card.
    need(title == "pi is not signed in", || format!("the card says pi is not signed in, in the name of pi's card and not of the adapter (pi ACP adapter 0.0.34); the Thread says {title:?}"))?;
    need(
        details == [chat::Detail::Output("Authentication required: Configure an API key or log in with an OAuth provider.".to_string())],
        || format!("the Thread says why in the agent's words, Authentication required: Configure an API key or log in with an OAuth provider.; it says {details:?}"),
    )?;
    // The one way is a command that the adapter names (`Launch pi in the terminal`): the Thread offers what the person does, `Sign in in a terminal` (build240).
    need(offers == ["Sign in in a terminal"], || format!("the one way is Sign in in a terminal (the adapter's Launch pi in the terminal); the Thread offers {offers:?}"))?;
    need(shape.notes == ["Start pi in an interactive terminal to configure API keys or login"], || format!("the agent says of the way: Start pi in an interactive terminal to configure API keys or login; the Thread has {:?}", shape.notes))?;
    // The person says yes: the agent's own screen is run, with the arguments the agent gave, and the Thread says so.
    talk.says(chat::Input::Answer { ask: id, choice: Some(0) });
    need(talk.logins == [(vec!["--terminal-login".to_string()], Vec::new())], || format!("the agent's own screen is run with --terminal-login and nothing set; the Thread runs {:?}", talk.logins))?;
    let after = talk.heard();
    is_told(&after, |event| matches!(event, chat::Event::Login { on: true }), "the Thread is not told that the agent's own screen is on")
}

#[test]
fn the_thread_of_a_pi_that_is_not_signed_in_says_why_in_the_agents_words_and_runs_its_own_screen() {
    pi_played(&Cassette::load(PI)).unwrap_or_else(|why| panic!("{PI}: {why}"));
}

#[test]
fn the_pi_expectation_is_red_when_the_recorded_words_or_the_way_say_another_word() {
    // The agent writes the same words on its error output a moment before it answers: the change is in the answer, which is what the Thread reads.
    let why = red_when_changed(PI, "\"message\":\"Authentication required", "\"message\":\"Login needed", pi_played);
    assert!(why.contains("Login needed") || why.contains("no question"), "{why}");
    let why = red_when_changed(PI, "--terminal-login", "--login", pi_played);
    assert!(why.contains("--login"), "{why}");
}
