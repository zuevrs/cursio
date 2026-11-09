//! The picks of a Thread go with it to the agent's own screen and back (`build176_switch_keeps_the_picks`, s1; A635 and A636).
//!
//! The owner set the effort of a Claude Thread to `xhigh`, pressed `Show Terminal`, read `max` on the screen, came back, and the Thread stood at the
//! agent's default again. The Thread that comes back is a new one on the old session, and an agent says what it gives a session, not what the person
//! had picked in the Thread. A switch now keeps the Thread's options with the pane (the screen that takes its place holds them, `Terminal::carries_picks`)
//! and the Thread that takes the screen's place is asked for them once its agent is up, as a fork is (`fork_carry::carry_options_into`).
//!
//! Nothing here starts an agent: the Thread and the screen are the stand-ins of `switch_unwritten_tests`, each Thread is told what its agent would tell
//! it when it comes up, and what the window would have asked of the agent is read from `fork_carry::asked_in_test`.

use super::fork_carry::asked_in_test;
use super::limit_continue_window_tests::settle;
use super::switch_unwritten_tests::{command_of, folder, homes_in, let_card_in, scene, screen_is_up, session_of, stand_in_wrote, with};
use super::*;
use crate::chat::{Choose, Event, Setting};
use crate::sessions::{self, Product};
use gpui_kit::TestAppContext;

/// The pane of the Thread that goes to the screen and back.
const PANE: PaneId = 760;

fn choice(value: &str) -> Choose {
    Choose { value: value.to_string(), name: value.to_string(), note: String::new(), group: String::new() }
}

/// An option of the agent with the values that it takes, and the one it is at.
fn option(id: &str, category: &str, current: &str, values: &[&str]) -> Setting {
    Setting { id: id.to_string(), name: id.to_string(), category: category.to_string(), current: current.to_string(), choices: values.iter().map(|value| choice(value)).collect(), note: String::new() }
}

/// Claude Code's own levels of effort and two of its models, as its adapter lists them.
const LEVELS: [&str; 6] = ["default", "low", "medium", "high", "xhigh", "max"];
const MODELS: [&str; 2] = ["sonnet", "opus"];

/// What the person picked in the Thread: the second model, at the effort `xhigh`.
fn picked() -> Vec<Setting> {
    vec![option("model", "model", "opus", &MODELS), option("effort", "thought_level", "xhigh", &LEVELS)]
}

/// What a Thread that begins has: the agent's own defaults (the first model, and no effort of the person's).
fn defaults() -> Vec<Setting> {
    vec![option("model", "model", "sonnet", &MODELS), option("effort", "thought_level", "default", &LEVELS)]
}

/// What a trip through the screen did: the line that began the screen (as it was typed), and what it asked of the Thread that came back, in order: the option and the value.
struct Trip {
    screen: String,
    asked: Vec<(String, String)>,
}

/// The Thread of `product` in a window, with `picks` on it and `messages` written in its session. It goes to its screen (`in_front` is the agent that
/// the screen turns out to be: its own, as it should, unless the person ran another one there) and back, and the agent of the Thread that comes back
/// says `comes_back_with` when it is up.
fn there_and_back(cx: &mut TestAppContext, label: &str, product: Product, messages: usize, picks: Vec<Setting>, comes_back_with: Vec<Setting>, in_front: Option<Product>) -> Trip {
    trip_of(cx, label, product, messages, picks, comes_back_with, in_front, false)
}

/// `there_and_back`, where `door` is that the adapter of the Thread that comes back says that it has the door for a level that the person's settings force
/// (`Event::LevelDoor`, `build196_claude_pick_beats_forced`): a real Claude adapter of 0.99.0 says it in `initialize`, before anything else.
#[allow(clippy::too_many_arguments)]
fn trip_of(cx: &mut TestAppContext, label: &str, product: Product, messages: usize, picks: Vec<Setting>, comes_back_with: Vec<Setting>, in_front: Option<Product>, door: bool) -> Trip {
    let came_to = in_front.unwrap_or(product);
    let dir = folder(&format!("picks-{label}"));
    let (root, session) = (dir.join("project"), session_of(product));
    stand_in_wrote(&homes_in(&dir), &root, product, &session, messages);
    let _homes = sessions::homes_for_test(homes_in(&dir));
    let (_guard, handle, workspace) = scene(cx, PANE, product, &session, &root);
    with(cx, handle, &workspace, |ws, _, cx| ws.panes[&PANE].terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Settings { items: picks }], cx)));
    // Show Terminal: the screen takes the place of the Thread, comes up, and the card goes out.
    let opening = with(cx, handle, &workspace, |ws, window, cx| {
        ws.switch_form_with(PANE, None, false, window, cx);
        ws.tabs[0].focused
    });
    assert_ne!(opening, PANE, "{label}: the pane is replaced by the one that opens the screen");
    let screen = with(cx, handle, &workspace, |ws, _, cx| command_of(ws, opening, cx));
    with(cx, handle, &workspace, |ws, _, cx| {
        screen_is_up(ws, opening, came_to.key(), &root, cx);
        let_card_in(ws, opening, Duration::from_millis(400));
        ws.watch_switch(opening, cx);
        ws.panes.get_mut(&opening).expect("the pane").switching = None;
    });
    // Show Thread on the screen: a new Thread takes its place.
    asked_in_test();
    let thread = with(cx, handle, &workspace, |ws, window, cx| {
        ws.switch_form_with(opening, None, false, window, cx);
        ws.tabs[0].focused
    });
    assert_ne!(thread, opening, "{label}: the Thread takes the place of the screen");
    // What a program that starts says: that the conversation begins, its options, and that it is ready with this session.
    let mut said = vec![Event::Reset];
    said.extend(door.then_some(Event::LevelDoor { open: true }));
    said.extend([Event::Settings { items: comes_back_with }, Event::Hello { who: came_to.name().into(), cwd: root.to_string_lossy().into_owned(), ready: true, session: Some(session) }]);
    comes_up(cx, &workspace, handle, thread, &said);
    let _ = std::fs::remove_dir_all(&dir);
    Trip { screen, asked: asked_for(thread, label) }
}

/// What the agent of the Thread in `pane` says when it is up. The window then has all the time it needs to look at the Thread (`settle`).
fn comes_up(cx: &mut TestAppContext, workspace: &Entity<Workspace>, handle: gpui_kit::AnyWindowHandle, pane: PaneId, said: &[Event]) {
    with(cx, handle, workspace, |ws, _, cx| ws.panes[&pane].terminal.update(cx, |terminal, cx| terminal.hears(said, cx)));
    for _ in 0..3 {
        settle(cx, handle);
    }
}

/// What the window asked of the Thread in `pane`; an ask of any other pane is a fault.
fn asked_for(pane: PaneId, label: &str) -> Vec<(String, String)> {
    asked_in_test()
        .into_iter()
        .map(|(asked, id, value)| {
            assert_eq!(asked, pane, "{label}: a Thread that is not the one that came back was asked for {id}");
            (id, value)
        })
        .collect()
}

fn pair(id: &str, value: &str) -> (String, String) {
    (id.to_string(), value.to_string())
}

#[gpui_kit::test]
fn the_picks_of_a_thread_are_asked_of_the_thread_that_comes_back_from_the_screen_the_model_first(cx: &mut TestAppContext) {
    // The session is written (a message was answered): the Thread goes back to it, and it is a new Thread on the old session.
    let trip = there_and_back(cx, "written", Product::Claude, 1, picked(), defaults(), None);
    assert_eq!(trip.asked, [pair("model", "opus"), pair("effort", "xhigh")], "the Thread is asked for what the person had picked, the model first");
}

#[gpui_kit::test]
fn a_thread_with_nothing_written_that_begins_anew_after_the_screen_takes_the_picks_too(cx: &mut TestAppContext) {
    // Nothing was said in the Thread, so the agent wrote no session: what comes back is a Thread that begins anew (`Back::New`), and the person's
    // picks (made before the first message) are still theirs.
    let trip = there_and_back(cx, "anew", Product::Claude, 0, picked(), defaults(), None);
    assert_eq!(trip.asked, [pair("model", "opus"), pair("effort", "xhigh")]);
}

#[gpui_kit::test]
fn a_thread_that_never_left_its_defaults_asks_nothing_of_the_one_that_comes_back(cx: &mut TestAppContext) {
    let trip = there_and_back(cx, "defaults", Product::Claude, 1, defaults(), defaults(), None);
    assert_eq!(trip.asked, [], "nothing was picked, so nothing is asked");
}

#[gpui_kit::test]
fn what_the_thread_that_comes_back_has_already_is_not_asked(cx: &mut TestAppContext) {
    // The agent gave the new Thread the effort the person had picked (it kept it in its own settings): only the model is left to ask.
    let kept = vec![option("model", "model", "sonnet", &MODELS), option("effort", "thought_level", "xhigh", &LEVELS)];
    let trip = there_and_back(cx, "has", Product::Claude, 1, picked(), kept, None);
    assert_eq!(trip.asked, [pair("model", "opus")], "the model was not the same, the effort was");
}

#[gpui_kit::test]
fn a_level_the_agent_does_not_offer_is_not_asked_for(cx: &mut TestAppContext) {
    // The new Thread's agent has no `xhigh` among its levels: a value it cannot take is not asked for (`fork_carry::to_repeat`).
    let fewer = vec![option("model", "model", "sonnet", &MODELS), option("effort", "thought_level", "default", &["default", "low", "high"])];
    let trip = there_and_back(cx, "fewer", Product::Claude, 1, picked(), fewer, None);
    assert_eq!(trip.asked, [pair("model", "opus")]);
}

#[gpui_kit::test]
fn the_picks_of_one_agent_are_not_given_to_the_screen_that_turned_out_to_be_another(cx: &mut TestAppContext) {
    // The pane was Claude Code's Thread; what is in front on the screen that took its place is Codex (the person ran it there). The words of the new
    // Thread are the same as the picks' ON PURPOSE: only the agent that the picks were made in keeps them apart, and Claude's `xhigh` is not Codex's.
    let trip = there_and_back(cx, "other", Product::Claude, 1, picked(), defaults(), Some(Product::Codex));
    assert_eq!(trip.asked, [], "what was picked in another agent's Thread is forgotten");
}

// ---- the line that begins the screen (s2) ---------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn the_screen_of_claude_code_begins_with_the_model_and_the_effort_of_its_thread_before_the_session(cx: &mut TestAppContext) {
    let trip = there_and_back(cx, "line-claude", Product::Claude, 1, picked(), defaults(), None);
    assert_eq!(trip.screen, format!("claude --model opus --effort xhigh --resume {}\r", session_of(Product::Claude)), "the flags of its own help, right after the program");
}

#[gpui_kit::test]
fn the_screen_of_codex_begins_with_the_model_and_the_level_of_its_thread_before_its_subcommand(cx: &mut TestAppContext) {
    // Mended to the new fact (fix255, rule 8): this said that Codex's help names `--model` and no flag for how much it thinks, and pinned `codex --model opus resume ID`. Its help names
    // `-c, --config <key=value>` and `model_reasoning_effort` is its key for the level, so the screen begins at the Thread's level (`xhigh` of `picked()`, a stop of Codex's too). Its
    // `resume` is a subcommand: the program's own flags stand before it.
    let trip = there_and_back(cx, "line-codex", Product::Codex, 1, picked(), defaults(), None);
    assert_eq!(trip.screen, format!("codex --model opus -c model_reasoning_effort=xhigh resume {}\r", session_of(Product::Codex)));
}

#[gpui_kit::test]
fn a_pick_that_is_the_agents_own_choice_is_not_on_the_line_of_the_screen(cx: &mut TestAppContext) {
    // The agent's own `default` model and effort are no flag: the screen is begun as it always was.
    let own = vec![option("model", "model", "default", &["default", "opus"]), option("effort", "thought_level", "default", &LEVELS)];
    let trip = there_and_back(cx, "line-own", Product::Claude, 1, own.clone(), own, None);
    assert_eq!(trip.screen, terminal_line(Product::Claude, &session_of(Product::Claude)));
}

/// The line that begins the agent's screen at `session` as it always was, as the window types it.
fn terminal_line(product: Product, session: &str) -> String {
    super::switch_unwritten_tests::terminal_command(product, Some(session))
}

// ---- a level that the agent's own settings force (s3) -----------------------------------------------------------------------------------

#[gpui_kit::test]
fn a_level_that_the_agents_own_settings_force_is_not_asked_of_the_thread_that_comes_back(cx: &mut TestAppContext) {
    // Claude Code's own settings say `max` for every session (`vendors::forced_effort`): the agent takes no notice of a level, so the model is the only
    // thing that the Thread that comes back is asked for. The person's home is a folder of this test, with a settings file of its own in it.
    let person = folder("picks-forced-person");
    std::fs::create_dir_all(person.join("home/.claude")).unwrap();
    std::fs::write(person.join("home/.claude/settings.json"), r#"{"env":{"CLAUDE_CODE_EFFORT_LEVEL":"max"}}"#).unwrap();
    let _home = crate::procinfo::pin_home_in_test(person.join("home"));
    let _environment = crate::vendors::forced_effort::pin_environment_in_test(&[]);
    let trip = there_and_back(cx, "forced", Product::Claude, 1, picked(), defaults(), None);
    assert_eq!(trip.asked, [pair("model", "opus")], "the level that the agent's settings force is not asked for");
    let _ = std::fs::remove_dir_all(&person);
}

/// A person's home for one test whose Claude settings file forces `max` (the folder is theirs to remove), held as the home of this test thread, and the environment of the
/// process held at nothing: where a level is forced by the file and by nothing else.
fn forced_max(name: &str) -> (std::path::PathBuf, crate::procinfo::HomePin, crate::vendors::forced_effort::EnvPin) {
    let person = folder(name);
    std::fs::create_dir_all(person.join("home/.claude")).unwrap();
    std::fs::write(person.join("home/.claude/settings.json"), r#"{"env":{"CLAUDE_CODE_EFFORT_LEVEL":"max"}}"#).unwrap();
    let home = crate::procinfo::pin_home_in_test(person.join("home"));
    (person, home, crate::vendors::forced_effort::pin_environment_in_test(&[]))
}

#[gpui_kit::test]
fn a_level_that_the_agents_settings_force_is_asked_of_the_thread_that_comes_back_where_its_adapter_has_the_door(cx: &mut TestAppContext) {
    // The same person and the same file as above, but the adapter of the Thread that comes back says it has the door: a pick outranks the file there, so the level that
    // the person picked is theirs to have and the Thread is asked for it (`build196_claude_pick_beats_forced`, e3), after the model as always.
    let (person, _home, _environment) = forced_max("picks-door-person");
    let trip = trip_of(cx, "door", Product::Claude, 1, picked(), defaults(), None, true);
    assert_eq!(trip.asked, [pair("model", "opus"), pair("effort", "xhigh")], "the level is asked for where a pick can have it");
    let _ = std::fs::remove_dir_all(&person);
}

// ---- the line of the screen where the settings force a level (`fix294_claude_forced_level_respected`) -----------------------------------------

#[gpui_kit::test]
fn where_the_agents_settings_force_a_level_the_screen_begins_with_the_model_and_no_level(cx: &mut TestAppContext) {
    // MENDED to the new fact (`fix294_claude_forced_level_respected`, rule 8): this said that the pick went in a `--settings` document that beat the file (`build196`, e4). `--effort xhigh` is
    // beaten by the file that says `max` (the screen read `max`, A635), and a document that beat the file is out: the level is the person's, so the line carries none and the screen says what the
    // file says, as it does by itself. The model is still the flag's own. A level that is not forced goes by the flag, as the test above has it.
    let (person, _home, _environment) = forced_max("picks-forced-line");
    let trip = there_and_back(cx, "line-forced", Product::Claude, 1, picked(), defaults(), None);
    assert_eq!(trip.screen, format!("claude --model opus --resume {}\r", session_of(Product::Claude)), "no level on the line where the file forces one");
    let _ = std::fs::remove_dir_all(&person);
}
