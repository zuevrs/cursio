//! The first menu's tab of an agent that no Thread of this window ever ran (build322, the owner's A933c: "вижу что поправил форму модели. но все равно без переключения не выбрать
//! ничего"): lighting the tab asks for the agent's models once, the place of the list says `Reading the models` while they are read (with the row that goes on with the agent still
//! under it), the rows come in when they are in, and a press on one is the switch with that model. The agent is a program of the test's own that answers the handshake and the
//! session with two models, can delete and close a session, and writes down what it is told: no real agent runs, and the read is allowed for this test alone.

use super::menus_and_slash::{chip_of, close_menu, names_with, open_menu};
use super::model_agent_tabs::{click, seen, settings, watch_picks, window_of};
use super::*;
use crate::chat_ui::agent_list::{AgentList, AgentRow};
use crate::testkit::scratch::Scratch;
use std::rc::Rc;

fn ready(name: &str, in_use: bool, command: &str) -> AgentRow {
    AgentRow { id: crate::catalogue::slug(name), name: name.into(), word: String::new(), command: command.into(), note: String::new(), lacks: String::new(), in_use, open: 0 }
}

/// What `session/new` of the stand-in says: two models, `gpt-6.1-sol` the one it has.
const SESSION: &str = r#"{"sessionId":"s1","configOptions":[{"id":"model","name":"Model","category":"model","type":"select","currentValue":"gpt-6.1-sol","options":[{"value":"gpt-6.1-sol","name":"6.1 Sol"},{"value":"gpt-6.1-mini","name":"6.1 Mini"}]}]}"#;

/// The line that starts a program which stands in for Codex: it says what the real one's adapter says in the handshake (it can delete a session and close one), lists its two
/// models, and writes down every request that reaches it, one on each line of `log`.
fn stand_in_line(dir: &Path, log: &Path) -> String {
    let log = log.display();
    let body = format!(
        r#"
read -r init
printf '%s\n' "$init" >> '{log}'
printf '%s\n' '{{"jsonrpc":"2.0","id":1,"result":{{"protocolVersion":1,"agentCapabilities":{{"sessionCapabilities":{{"close":{{}},"delete":{{}}}}}}}}}}'
read -r new
printf '%s\n' "$new" >> '{log}'
printf '%s\n' '{{"jsonrpc":"2.0","id":2,"result":{SESSION}}}'
read -r first
printf '%s\n' "$first" >> '{log}'
printf '%s\n' '{{"jsonrpc":"2.0","id":3,"result":{{}}}}'
read -r second
printf '%s\n' "$second" >> '{log}'
printf '%s\n' '{{"jsonrpc":"2.0","id":4,"result":{{}}}}'
read -r rest
"#
    );
    crate::catalogue::shown_line(&crate::testkit::agent_program::staged(dir, "codex.sh", &body))
}

/// The methods that reached the stand-in, in order.
fn methods_told(log: &Path) -> Vec<String> {
    std::fs::read_to_string(log)
        .unwrap_or_default()
        .lines()
        .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
        .filter_map(|line| line["method"].as_str().map(str::to_string))
        .collect()
}

/// The window's list when Claude Code is the Thread's agent, Codex is ready with `codex_line` as the line that starts it, and Gemini CLI is ready with none.
fn agents(codex_line: &str) -> AgentList {
    AgentList { rows: vec![ready("Claude Code", true, ""), ready("Codex", false, codex_line), ready("Gemini CLI", false, "")], current: "Claude Code".into(), ..AgentList::default() }
}

fn opened(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, view: &Entity<ChatView>) -> Boxes {
    let items = settings();
    cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(760.0)));
        window.bounds_changed(cx);
        open_menu(window, cx, terminal, view, "Claude Code", &items, chip_of(&items, "model"))
    })
    .unwrap()
}

/// The rows of another agent's models that the list draws (`chat-setting-model-codex-...`).
fn rows_of(boxes: &Boxes, slug: &str) -> Vec<String> {
    names_with(boxes, &format!("chat-setting-model-{slug}-")).into_iter().filter(|name| !name.contains("-star")).collect()
}

#[gpui_kit::test]
fn the_tab_of_an_agent_that_never_ran_reads_its_models_and_a_press_on_a_row_switches_with_the_model(cx: &mut TestAppContext) {
    let scratch = Scratch::new("model-tabs-read");
    let dir = scratch.create();
    let log = dir.join("told.log");
    let line = stand_in_line(dir, &log);
    let (_guard, handle, terminal, view, _clock) = window_of(cx);
    let _allowed = crate::testkit::models_probe::allow_in_test();
    let list = agents(&line);
    view.update(cx, |view, _| view.set_agents_source(Rc::new(move |_: &gpui_kit::App| Some(list.clone()))));
    let (asked, _listening) = watch_picks(&view, cx);
    opened(cx, handle, &terminal, &view);

    // Nothing has been asked of Codex while its tab is not lit.
    assert!(methods_told(&log).is_empty(), "the stand-in was not started by the menu opening: {:?}", methods_told(&log));

    // The tab is lit: the list place says that the models are being read, the row that goes on with Codex is still there, and no model is made up.
    click(cx, handle, "chat-model-tab-codex");
    let reading = seen(cx, handle);
    assert!(reading.contains_key("chat-model-reading"), "the tab says `Reading the models`: {reading:?}");
    assert!(reading.contains_key("chat-model-continue-codex"), "the row that goes on with Codex stays under it: {reading:?}");
    assert!(rows_of(&reading, "codex").is_empty(), "no model is made up while they are read: {reading:?}");

    // The read runs in the background and the list is drawn again when it is done.
    cx.run_until_parked();
    let after = seen(cx, handle);
    assert!(!after.contains_key("chat-model-reading"), "the reading line is gone: {after:?}");
    assert!(!after.contains_key("chat-model-continue-codex"), "an agent with a list has no row that goes on without a model: {after:?}");
    assert_eq!(rows_of(&after, "codex"), ["chat-setting-model-codex-gpt-6-1-sol", "chat-setting-model-codex-gpt-6-1-mini"], "what the stand-in listed: {after:?}");
    assert_eq!(methods_told(&log), ["initialize", "session/new", "session/delete", "session/close"], "the handshake, a session with no prompt, and the session let go of");

    // A press on a row is the switch with the model of the row, and the window knows the agent listed it (so that the new Thread starts with it).
    click(cx, handle, "chat-setting-model-codex-gpt-6-1-mini");
    assert_eq!(*asked.borrow(), ["agent codex model gpt-6.1-mini alt=false"]);
    let codex = crate::vendors::by_name("Codex").expect("Codex is a card").spec().key;
    let seen_by_the_window = crate::small_jobs::is_listed(codex, "gpt-6.1-mini");
    assert_eq!(seen_by_the_window, Some(true), "a model that a read listed is one the window saw the agent list in this run");
    assert!(crate::chat_ui::agent_tabs::carries(true, seen_by_the_window), "so it goes along with the switch");
    assert_eq!(crate::small_jobs::is_listed(codex, "gpt-9-unheard-of"), None, "a model that no list gave is not claimed either way: a read never says that one is gone");

    // The tab is lit again: the agent is not asked a second time in this run.
    cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
    opened(cx, handle, &terminal, &view);
    click(cx, handle, "chat-model-tab-gemini-cli");
    let gemini = seen(cx, handle);
    assert!(gemini.contains_key("chat-model-continue-gemini-cli"), "an agent whose card knows no way to list its models keeps the one row: {gemini:?}");
    assert!(!gemini.contains_key("chat-model-reading"), "and reads nothing: {gemini:?}");
    click(cx, handle, "chat-model-tab-codex");
    cx.run_until_parked();
    let again = seen(cx, handle);
    assert_eq!(rows_of(&again, "codex").len(), 2, "the list that was read is there at once: {again:?}");
    assert_eq!(methods_told(&log).iter().filter(|method| method.as_str() == "session/new").count(), 1, "one read in a run");
    cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
}

#[gpui_kit::test]
fn a_tab_reads_nothing_where_reads_are_not_allowed_and_the_row_that_goes_on_is_all_it_has(cx: &mut TestAppContext) {
    let scratch = Scratch::new("model-tabs-read-off");
    let dir = scratch.create();
    let log = dir.join("told.log");
    let line = stand_in_line(dir, &log);
    let (_guard, handle, terminal, view, _clock) = window_of(cx);
    let list = agents(&line);
    view.update(cx, |view, _| view.set_agents_source(Rc::new(move |_: &gpui_kit::App| Some(list.clone()))));
    opened(cx, handle, &terminal, &view);
    click(cx, handle, "chat-model-tab-codex");
    cx.run_until_parked();
    let boxes = seen(cx, handle);
    assert!(boxes.contains_key("chat-model-continue-codex"), "{boxes:?}");
    assert!(!boxes.contains_key("chat-model-reading"), "{boxes:?}");
    assert!(methods_told(&log).is_empty(), "no program is started by a test that did not ask for it: {:?}", methods_told(&log));
    cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
}

fn codex_key() -> &'static str {
    crate::vendors::by_name("Codex").expect("Codex is a card").spec().key
}

#[gpui_kit::test]
fn a_read_that_fails_leaves_the_row_that_goes_on_says_why_and_is_not_asked_a_third_time_by_itself(cx: &mut TestAppContext) {
    let scratch = Scratch::new("model-tabs-read-fails");
    let dir = scratch.create();
    let line = crate::catalogue::shown_line(&crate::testkit::agent_program::staged(dir, "codex.sh", "read -r init\necho 'not signed in' >&2\nexit 1\n"));
    let (_guard, handle, terminal, view, _clock) = window_of(cx);
    let _allowed = crate::testkit::models_probe::allow_in_test();
    // MENDED to the new fact (the owner's A1196: a read that failed is asked once more after a pause, and the tab says why and has `Try again`): the pause is not waited for here, so both tries are over
    // when the test looks. It was `no reading line, no second ask, and the row that goes on is all there is`; the row stays, and the quiet line says why where it said nothing.
    let _pause = crate::testkit::models_probe::retry_after_in_test(std::time::Duration::ZERO);
    let list = agents(&line);
    view.update(cx, |view, _| view.set_agents_source(Rc::new(move |_: &gpui_kit::App| Some(list.clone()))));
    let (asked, _listening) = watch_picks(&view, cx);
    opened(cx, handle, &terminal, &view);
    click(cx, handle, "chat-model-tab-codex");
    assert!(seen(cx, handle).contains_key("chat-model-reading"), "the line stands while the read goes on");
    cx.run_until_parked();
    let after = seen(cx, handle);
    assert!(!after.contains_key("chat-model-reading"), "the line is gone: {after:?}");
    assert!(after.contains_key("chat-model-failed"), "the tab says why the read gave no list: {after:?}");
    assert!(after.contains_key("chat-model-continue-codex"), "the row that goes on with Codex is there: {after:?}");
    assert!(rows_of(&after, "codex").is_empty(), "no model is made up: {after:?}");
    assert!(crate::testkit::models_probe::failed("codex").is_some_and(|why| why.contains("not signed in")), "{:?}", crate::testkit::models_probe::failed("codex"));
    assert!(crate::small_jobs::listed(codex_key()).is_empty(), "a read that found nothing leaves no list");
    // The row is a press that switches with no model, and the tab lit again asks nothing more by itself in this run.
    click(cx, handle, "chat-model-continue-codex");
    assert_eq!(*asked.borrow(), ["agent codex alt=false"]);
    cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
    opened(cx, handle, &terminal, &view);
    click(cx, handle, "chat-model-tab-gemini-cli");
    click(cx, handle, "chat-model-tab-codex");
    assert!(!seen(cx, handle).contains_key("chat-model-reading"), "a read that failed twice is not asked again in the run but by a press on `Try again`");
    cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
}

#[gpui_kit::test]
fn a_list_that_is_a_week_old_is_shown_at_once_and_asked_again_behind_it(cx: &mut TestAppContext) {
    let scratch = Scratch::new("model-tabs-read-stale");
    let dir = scratch.create();
    let (data, log) = (dir.join("data"), dir.join("told.log"));
    std::fs::create_dir_all(&data).unwrap();
    let line = stand_in_line(dir, &log);
    let _disk = crate::testkit::small_jobs::keep_in(&data);
    // An earlier run saw Codex list one model, long ago.
    crate::testkit::small_jobs::keep_for_test(codex_key(), &[("old-model".to_string(), "Old model".to_string())], 1_700_000_000);
    let (_guard, handle, terminal, view, _clock) = window_of(cx);
    let _allowed = crate::testkit::models_probe::allow_in_test();
    let list = agents(&line);
    view.update(cx, |view, _| view.set_agents_source(Rc::new(move |_: &gpui_kit::App| Some(list.clone()))));
    opened(cx, handle, &terminal, &view);
    click(cx, handle, "chat-model-tab-codex");
    let at_once = seen(cx, handle);
    assert_eq!(rows_of(&at_once, "codex"), ["chat-setting-model-codex-old-model"], "the old list is on the screen at once: {at_once:?}");
    assert!(at_once.contains_key("chat-model-dated"), "with the date of when it was seen: {at_once:?}");
    assert!(!at_once.contains_key("chat-model-reading"), "and no line that makes the person wait: {at_once:?}");
    cx.run_until_parked();
    let after = seen(cx, handle);
    assert_eq!(rows_of(&after, "codex"), ["chat-setting-model-codex-gpt-6-1-sol", "chat-setting-model-codex-gpt-6-1-mini"], "what the read gave replaced it: {after:?}");
    assert!(!after.contains_key("chat-model-dated"), "a list of this run has no date: {after:?}");
    assert_eq!(methods_told(&log).iter().filter(|method| method.as_str() == "session/new").count(), 1);
    cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
}
