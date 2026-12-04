//! Three switches in a row, and a fourth: Thread, screen, Thread, screen, Thread (`build221`, question 6).
//!
//! What a person picks is what the next form is given, in every direction, and the newest choice wins. The files of a session are one file for every screen that went on in it, and a
//! reading counts only what was written after THAT screen began (`Terminal::program_began`), so a model picked on the Thread after the first return must not be beaten by an older
//! one that the first screen left in the file. The agent's files are made by the test with the times that two screens and the pause between them would give them: the first
//! screen began an hour ago (`Terminal::began_at`) and its person picked a model half an hour ago, the second screen begins now. Each Thread that comes up says what its agent
//! would say of a session, its own defaults, which is the worst it can say, and the one turn of the session, which each Thread has once (the window keeps no copy of the rows of the
//! Thread before: `switch_rows_tests`). What the window would have asked of each is read from `fork_carry::asked_in_test`. No agent runs.
//!
//! The agents here keep their picks in lines of a session file or a log, each line with its time (Claude Code, Codex, omp, pi, and dsh, whose log is in the project's own `.dsh` folder);
//! the readers of the agents that keep them in a file of the whole machine, or in a store, are pinned one by one against `since` in their own tests (`session_picks_tests`,
//! `session_picks_cursor_tests`, `session_picks_dsh_tests`).

use super::fork_carry::asked_in_test;
use super::switch_picks_tests::{asked_for, comes_up, option, pair};
use super::switch_unwritten_tests::{folder, homes_in, json_in, let_card_in, scene, screen_is_up, session_of, stand_in_wrote, with};
use super::*;
use crate::chat::{Event, Item};
use crate::sessions::Product;
use crate::vendors::dsh::iso_of;
use gpui_kit::TestAppContext;
use std::time::{SystemTime, UNIX_EPOCH};

/// The pane of the Thread that goes to its screen and back and again.
const PANE: PaneId = 780;

/// An agent whose screen leaves what the person picked in lines of its session file.
struct Agent {
    product: Product,
    /// The id of the option that is the model, and of the one that is the level.
    model: &'static str,
    level: &'static str,
    /// Four models: the one the person picks on the first screen, the one the first Thread had, the one that the person picks on the second Thread, and the agent's own.
    models: [&'static str; 4],
    levels: &'static [&'static str],
    /// The level that the person picked in the first Thread, and the one the agent gives a session.
    picked_level: &'static str,
    default_level: &'static str,
    /// The line that the screen writes when the person picks `model` there at `at` (Unix seconds), at the level `level`.
    line: fn(at: u64, model: &str, level: &str) -> String,
}

fn claude_line(at: u64, model: &str, _level: &str) -> String {
    let said = format!("<command-name>/model</command-name>\\n<command-message>model</command-message>\\n<command-args>{model}</command-args>");
    format!(r#"{{"type":"user","timestamp":"{}","message":{{"role":"user","content":"{said}"}}}}"#, iso_of(at))
}

fn codex_line(at: u64, model: &str, level: &str) -> String {
    format!(r#"{{"type":"turn_context","timestamp":"{}","payload":{{"model":"{model}","effort":"{level}"}}}}"#, iso_of(at))
}

fn omp_line(at: u64, model: &str, _level: &str) -> String {
    format!(r#"{{"type":"model_change","id":"m1","timestamp":"{}","model":"{model}","role":"default"}}"#, iso_of(at))
}

/// pi names the model of a `model_change` by its provider and its id, not by the one word that omp writes.
fn pi_line(at: u64, model: &str, _level: &str) -> String {
    let (provider, id) = model.split_once('/').expect("a model of pi is a provider and an id");
    format!(r#"{{"type":"model_change","id":"m1","timestamp":"{}","provider":"{provider}","modelId":"{id}"}}"#, iso_of(at))
}

/// What dsh writes when the person picks a model on its screen: a `request/header` with the provider, the model and how much it reasons. The model of a Thread of dsh is the
/// two of them as a JSON list (`["provider","model"]`).
fn dsh_line(at: u64, model: &str, level: &str) -> String {
    let [provider, model]: [String; 2] = serde_json::from_str(model).expect("a model of dsh is a provider and a model");
    format!(
        r#"{{"type":"request/header","seq":11,"time":{},"data":{{"header":{{"config":{{"provider":"{provider}","model":"{model}","maxTokens":256000,"reasoningEffort":"{level}"}},"adapterDefaults":{{"reasoningEffort":false,"maxTokens":true}}}},"reason":"initial"}}}}"#,
        at * 1000 + 327
    )
}

/// The log that dsh keeps of the session, as plain lines in the `.dsh/sessions` of the project (the place its reader looks in after dsh's own home): its header, and no more. dsh keeps no
/// file that `stand_in_wrote` could make.
fn dsh_wrote(root: &Path, session: &str) -> std::path::PathBuf {
    let file = root.join(".dsh/sessions").join(crate::asked::dsh_project_key(&root.to_string_lossy())).join(crate::asked::dsh_segment(session)).join("session.v3.jsonl");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    let cwd = json_in(&root.to_string_lossy());
    let header = format!(r#"{{"type":"session","version":3,"id":"{session}","createdAt":1790110894082,"cwd":"{cwd}","isSeeded":false,"delegationDepth":0}}"#);
    std::fs::write(&file, header + "\n").unwrap();
    file
}

fn secs_ago(by: u64) -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs() - by
}

/// The one turn of the session, as the agent of each Thread that comes up tells it.
fn the_turn() -> [Event; 2] {
    [
        Event::User { text: "what was asked".to_string(), queued: false, files: Vec::new() },
        Event::Said { text: "what was answered".to_string(), fresh: true },
    ]
}

/// The words of the rows of the Thread in `pane` that the person and the agent said, in order: the window keeps no copy of the rows of the Thread before, so each Thread has the
/// session's turn once, however many times the pane went to the screen and back.
fn turn_in(cx: &mut TestAppContext, handle: gpui_kit::AnyWindowHandle, workspace: &Entity<Workspace>, pane: PaneId) -> Vec<String> {
    with(cx, handle, workspace, |ws, _, cx| {
        let log = ws.panes[&pane].terminal.read(cx).chat();
        log.map(|log| {
            log.items
                .iter()
                .filter_map(|item| match item {
                    Item::User { text, .. } => Some(format!("user: {text}")),
                    Item::Said(text) => Some(format!("said: {text}")),
                    _ => None,
                })
                .collect()
        })
        .unwrap_or_default()
    })
}

/// The press of the switch of `pane`: the pane that takes its place.
fn press(cx: &mut TestAppContext, handle: gpui_kit::AnyWindowHandle, workspace: &Entity<Workspace>, pane: PaneId) -> PaneId {
    let now = with(cx, handle, workspace, |ws, window, cx| {
        ws.switch_form_with(pane, None, false, window, cx);
        ws.tabs[0].focused
    });
    assert_ne!(now, pane, "the press switched pane {pane}");
    now
}

/// The screen in `pane` is up and its card has gone: what is pressed next is a press of its own.
fn screen_up(cx: &mut TestAppContext, handle: gpui_kit::AnyWindowHandle, workspace: &Entity<Workspace>, pane: PaneId, product: Product, root: &Path) {
    with(cx, handle, workspace, |ws, _, cx| {
        screen_is_up(ws, pane, product.key(), root, cx);
        let_card_in(ws, pane, Duration::from_millis(400));
        ws.watch_switch(pane, cx);
        ws.panes.get_mut(&pane).expect("the pane").switching = None;
    });
}

fn three_switches(cx: &mut TestAppContext, label: &str, agent: &Agent) {
    let [screens_pick, threads_pick, then_pick, agents_own] = agent.models;
    let dir = folder(&format!("three-{label}"));
    let (root, session) = (dir.join("project"), session_of(agent.product));
    // dsh has its screen as a profile in its home, and its log is looked for under the home as well: a home made for the test, never the person's.
    let _dsh = (agent.product == Product::Dsh).then(|| {
        let home = crate::testkit::vendors::dsh::TestHome::new(label);
        home.make_the_screen();
        home
    });
    let _home = (agent.product == Product::Dsh).then(|| crate::testkit::procinfo::pin_home_in_test(dir.join("home")));
    let file = if agent.product == Product::Dsh { dsh_wrote(&root, &session) } else { stand_in_wrote(&homes_in(&dir), &root, agent.product, &session, 1).expect("the agent wrote its session") };
    // Half an hour ago the person picked another model on the first screen, which began an hour ago.
    let mut text = std::fs::read_to_string(&file).unwrap();
    text.push_str(&(agent.line)(secs_ago(1800), screens_pick, agent.picked_level));
    text.push('\n');
    std::fs::write(&file, text).unwrap();
    let _homes = crate::testkit::sessions::homes_for_test(homes_in(&dir));
    let (_guard, handle, workspace) = scene(cx, PANE, agent.product, &session, &root);
    let options = |model: &str, level: &str| vec![option(agent.model, "model", model, &agent.models), option(agent.level, "thought_level", level, agent.levels)];
    let hello = || Event::Hello { who: agent.product.name().into(), cwd: root.to_string_lossy().into_owned(), ready: true, session: Some(session.clone()) };

    // The Thread picked a model and a level.
    let picked = options(threads_pick, agent.picked_level);
    with(cx, handle, &workspace, move |ws, _, cx| ws.panes[&PANE].terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Settings { items: picked }], cx)));

    // Switch 1, to the screen: it began an hour ago as far as the window knows.
    let one = press(cx, handle, &workspace, PANE);
    with(cx, handle, &workspace, |ws, _, cx| ws.panes[&one].terminal.update(cx, |terminal, _| terminal.began_at(SystemTime::now() - Duration::from_secs(3600))));
    screen_up(cx, handle, &workspace, one, agent.product, &root);

    // Switch 2, back to a Thread: what the person picked on the screen is asked of it, over what the Thread had.
    asked_in_test();
    let two = press(cx, handle, &workspace, one);
    let mut told = vec![Event::Reset, Event::Settings { items: options(agents_own, agent.default_level) }, hello()];
    told.extend(the_turn());
    comes_up(cx, &workspace, handle, two, &told);
    assert_eq!(
        asked_for(two, label),
        [pair(agent.model, screens_pick), pair(agent.level, agent.picked_level)],
        "{label}: the Thread that comes back is asked for the model that was picked on the screen, and for the level it had"
    );
    assert_eq!(turn_in(cx, handle, &workspace, two), ["user: what was asked", "said: what was answered"], "{label}: the session's turn is in the Thread once");
    with(cx, handle, &workspace, |ws, _, _| ws.panes.get_mut(&two).expect("the pane").switching = None);

    // The person picks another model on this Thread, and the agent says it is at it.
    let again = options(then_pick, agent.picked_level);
    with(cx, handle, &workspace, move |ws, _, cx| ws.panes[&two].terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Settings { items: again }], cx)));

    // Switch 3, to a second screen: what it holds for its Thread is the last choice, and not the one the first screen left in the file.
    let three = press(cx, handle, &workspace, two);
    let held = with(cx, handle, &workspace, |ws, _, cx| {
        ws.panes[&three].terminal.read(cx).picks().map(|(key, settings)| (key.to_string(), settings.iter().map(|setting| (setting.id.clone(), setting.current.clone())).collect::<Vec<_>>()))
    });
    let last = vec![(agent.model.to_string(), then_pick.to_string()), (agent.level.to_string(), agent.picked_level.to_string())];
    assert_eq!(held, Some((agent.product.key().to_string(), last)), "{label}: the second screen holds what the person picked last");
    screen_up(cx, handle, &workspace, three, agent.product, &root);

    // Switch 4, back to a Thread: the second screen began now, the pick that the first one left is older than that, and the Thread is asked for the last choice.
    asked_in_test();
    let four = press(cx, handle, &workspace, three);
    let mut told = vec![Event::Reset, Event::Settings { items: options(agents_own, agent.default_level) }, hello()];
    told.extend(the_turn());
    comes_up(cx, &workspace, handle, four, &told);
    assert_eq!(
        asked_for(four, label),
        [pair(agent.model, then_pick), pair(agent.level, agent.picked_level)],
        "{label}: an older pick in the files of the screen that was left does not beat the one that was made on the Thread after the first return"
    );
    assert_eq!(turn_in(cx, handle, &workspace, four), ["user: what was asked", "said: what was answered"], "{label}: and after the third trip the turn is in the Thread once, not twice");
    let _ = std::fs::remove_dir_all(&dir);
}

#[gpui_kit::test]
fn three_switches_of_claude_code_keep_the_last_choice_in_every_direction(cx: &mut TestAppContext) {
    let agent = Agent {
        product: Product::Claude,
        model: "model",
        level: "effort",
        models: ["haiku", "sonnet", "opus", "default"],
        levels: &["default", "low", "medium", "high", "xhigh", "max"],
        picked_level: "high",
        default_level: "default",
        line: claude_line,
    };
    three_switches(cx, "three-claude", &agent);
}

#[gpui_kit::test]
fn three_switches_of_codex_keep_the_last_choice_in_every_direction(cx: &mut TestAppContext) {
    let agent = Agent {
        product: Product::Codex,
        model: "model",
        level: "effort",
        models: ["gpt-5.1", "gpt-5.2", "gpt-5.2-codex", "gpt-5"],
        levels: &["low", "medium", "high"],
        picked_level: "high",
        default_level: "medium",
        line: codex_line,
    };
    three_switches(cx, "three-codex", &agent);
}

#[gpui_kit::test]
fn three_switches_of_omp_keep_the_last_choice_in_every_direction(cx: &mut TestAppContext) {
    let agent = Agent {
        product: Product::Omp,
        model: "model",
        level: "thinking",
        models: ["anthropic/claude-haiku-4-5", "anthropic/claude-sonnet-4-5", "anthropic/claude-opus-4-5", "anthropic/claude-fable-1"],
        levels: &["off", "low", "medium", "high", "auto"],
        picked_level: "low",
        default_level: "auto",
        line: omp_line,
    };
    three_switches(cx, "three-omp", &agent);
}

#[gpui_kit::test]
fn three_switches_of_pi_keep_the_last_choice_in_every_direction(cx: &mut TestAppContext) {
    let agent = Agent {
        product: Product::Pi,
        model: "model",
        level: "thinking",
        models: ["anthropic/claude-haiku-4-5", "anthropic/claude-sonnet-4-5", "anthropic/claude-opus-4-5", "openai/gpt-5.2"],
        levels: &["off", "minimal", "low", "medium", "high", "xhigh"],
        picked_level: "low",
        default_level: "medium",
        line: pi_line,
    };
    three_switches(cx, "three-pi", &agent);
}

#[gpui_kit::test]
fn three_switches_of_dsh_keep_the_last_choice_in_every_direction(cx: &mut TestAppContext) {
    let agent = Agent {
        product: Product::Dsh,
        model: "model",
        level: "reasoning",
        models: [r#"["deepseek-official","glm-5.1"]"#, r#"["deepseek-official","glm-5.2"]"#, r#"["deepseek-official","glm-5.3"]"#, r#"["deepseek-official","glm-5"]"#],
        levels: &["off", "low", "medium", "high", "max"],
        picked_level: "max",
        default_level: "high",
        line: dsh_line,
    };
    three_switches(cx, "three-dsh", &agent);
}
