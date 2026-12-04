//! A read of another agent's models that failed (the owner's A1196: the tab of Codex said `No list until a Thread of it opens.` and nothing more): the window asks once more after a pause, and the
//! tab says `Reading the models` until then, not why the first try failed; when the second try fails too the tab says why and has `Try again`, which asks at once; and the row that goes on with
//! the agent is there all the while. The agent is a program of the test's own that refuses its first starts and answers from the one after, counting its starts in a file: no real agent runs.

use super::menus_and_slash::{chip_of, close_menu, names_with, open_menu};
use super::model_agent_tabs::{click, seen, settings, window_of};
use super::*;
use crate::chat_ui::agent_list::{AgentList, AgentRow};
use crate::testkit::scratch::Scratch;
use std::rc::Rc;

fn ready(name: &str, in_use: bool, command: &str) -> AgentRow {
    AgentRow { id: crate::catalogue::slug(name), name: name.into(), word: String::new(), command: command.into(), note: String::new(), lacks: String::new(), in_use, open: 0 }
}

/// What `session/new` of the stand-in says: two models.
const SESSION: &str = r#"{"sessionId":"s1","configOptions":[{"id":"model","name":"Model","category":"model","type":"select","currentValue":"gpt-6.1-sol","options":[{"value":"gpt-6.1-sol","name":"6.1 Sol"},{"value":"gpt-6.1-mini","name":"6.1 Mini"}]}]}"#;

/// The line that starts a program which stands in for Codex: it counts its starts in a file, refuses the first `refuses` of them (it says it is not signed in and ends), and from the next on
/// answers the handshake and the session with two models, as the real one's adapter does.
fn stand_in_line(dir: &Path, refuses: u32) -> (String, PathBuf) {
    let count = dir.join("starts");
    let body = format!(
        r#"
n=$(cat '{count}' 2>/dev/null || echo 0)
n=$((n + 1))
echo $n > '{count}'
read -r init
if [ "$n" -le {refuses} ]; then
  echo 'not signed in' >&2
  exit 1
fi
printf '%s\n' '{{"jsonrpc":"2.0","id":1,"result":{{"protocolVersion":1,"agentCapabilities":{{"sessionCapabilities":{{"close":{{}},"delete":{{}}}}}}}}}}'
read -r new
printf '%s\n' '{{"jsonrpc":"2.0","id":2,"result":{SESSION}}}'
read -r first
printf '%s\n' '{{"jsonrpc":"2.0","id":3,"result":{{}}}}'
read -r second
printf '%s\n' '{{"jsonrpc":"2.0","id":4,"result":{{}}}}'
read -r rest
"#,
        count = count.display()
    );
    (crate::catalogue::shown_line(&crate::testkit::agent_program::staged(dir, "codex.sh", &body)), count)
}

/// How many times the stand-in was started.
fn starts(count: &Path) -> u32 {
    std::fs::read_to_string(count).ok().and_then(|text| text.trim().parse().ok()).unwrap_or(0)
}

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

fn rows_of_codex(boxes: &Boxes) -> Vec<String> {
    names_with(boxes, "chat-setting-model-codex-").into_iter().filter(|name| !name.contains("-star")).collect()
}

#[gpui_kit::test]
fn a_read_that_failed_is_asked_once_more_after_its_pause_and_the_tab_says_reading_not_why_until_then(cx: &mut TestAppContext) {
    let scratch = Scratch::new("model-tabs-retry-pause");
    let dir = scratch.create();
    let (line, count) = stand_in_line(dir, 1_000);
    let (_guard, handle, terminal, view, _clock) = window_of(cx);
    let _allowed = crate::testkit::models_probe::allow_in_test();
    let list = agents(&line);
    view.update(cx, |view, _| view.set_agents_source(Rc::new(move |_: &gpui_kit::App| Some(list.clone()))));
    opened(cx, handle, &terminal, &view);
    click(cx, handle, "chat-model-tab-codex");
    cx.run_until_parked();
    let waiting = seen(cx, handle);
    assert_eq!(starts(&count), 1, "the agent was started once: the second try waits its pause");
    assert!(waiting.contains_key("chat-model-reading"), "the tab says that the models are being read, for another try is to come: {waiting:?}");
    assert!(!waiting.contains_key("chat-model-failed") && !waiting.contains_key("chat-model-try-again"), "and not why the first try failed: {waiting:?}");
    assert!(waiting.contains_key("chat-model-continue-codex"), "the row that goes on with Codex stays under the line: {waiting:?}");
    cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
}

#[gpui_kit::test]
fn a_second_failure_says_why_with_try_again_and_a_press_asks_at_once_and_the_list_comes_in(cx: &mut TestAppContext) {
    let scratch = Scratch::new("model-tabs-retry-again");
    let dir = scratch.create();
    let (line, count) = stand_in_line(dir, 2);
    let (_guard, handle, terminal, view, _clock) = window_of(cx);
    let _allowed = crate::testkit::models_probe::allow_in_test();
    // The pause before the second try is not waited for here (the timetable's own tests say how long it is).
    let _pause = crate::testkit::models_probe::retry_after_in_test(std::time::Duration::ZERO);
    let list = agents(&line);
    view.update(cx, |view, _| view.set_agents_source(Rc::new(move |_: &gpui_kit::App| Some(list.clone()))));
    let (asked, _listening) = super::model_agent_tabs::watch_picks(&view, cx);
    opened(cx, handle, &terminal, &view);
    click(cx, handle, "chat-model-tab-codex");
    assert!(seen(cx, handle).contains_key("chat-model-reading"), "the line stands while the read goes on");
    cx.run_until_parked();
    let failed = seen(cx, handle);
    assert_eq!(starts(&count), 2, "two tries and no third by itself");
    assert!(failed.contains_key("chat-model-failed"), "the tab says why: {failed:?}");
    assert!(failed.contains_key("chat-model-try-again"), "and has `Try again`: {failed:?}");
    assert!(failed.contains_key("chat-model-continue-codex"), "a read that failed never takes the row that goes on with the agent: {failed:?}");
    assert!(!failed.contains_key("chat-model-reading") && !failed.contains_key("chat-model-search"), "no reading line and no field over a row: {failed:?}");
    assert!(rows_of_codex(&failed).is_empty(), "no model is made up: {failed:?}");

    // The row that goes on is a press that works while the tab says why.
    click(cx, handle, "chat-model-continue-codex");
    assert_eq!(*asked.borrow(), ["agent codex alt=false"]);
    opened(cx, handle, &terminal, &view);
    click(cx, handle, "chat-model-tab-codex");

    // `Try again` asks at once: the tab says that the models are read, and the list comes in when the third start answers.
    click(cx, handle, "chat-model-try-again");
    let again = seen(cx, handle);
    assert!(again.contains_key("chat-model-reading") && !again.contains_key("chat-model-try-again"), "the press is answered at once: {again:?}");
    cx.run_until_parked();
    let after = seen(cx, handle);
    assert_eq!(starts(&count), 3, "the press asked once");
    assert_eq!(rows_of_codex(&after), ["chat-setting-model-codex-gpt-6-1-sol", "chat-setting-model-codex-gpt-6-1-mini"], "what the stand-in listed: {after:?}");
    assert!(!after.contains_key("chat-model-failed") && !after.contains_key("chat-model-try-again"), "{after:?}");
    cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
}
