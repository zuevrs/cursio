//! What another agent would receive, looked at before the switch (`chat_ui/handoff_preview.rs`, `handoff/payload.rs`, `handoff_preview.rs` of the window). A press on an agent's row with Shift held makes the
//! payload of the switch and shows it over the field; the switch itself makes the very same payload again and goes on only with the one that was approved. Nothing here starts an agent: the catalogue is
//! the test's own (`sh` is a program that is here, the other name is one that is not) and the Thread is told what a session would tell it.

use super::limit_continue_window_tests::{LIMIT, Scene, THREE, at_its_limit_after, controls, no_accounts, settle, thread_now};
use super::popover_kit::click;
use crate::chat::{Event, How, Item};
use crate::chat_ui::handoff_preview::{PreviewAsk, Switch};
use crate::chat_ui::{ChatEvent, ChatView};
use crate::running::{Left, StopState};
use gpui_kit::{AppContext as _, Entity, TestAppContext};

pub(super) fn chat_of(cx: &mut TestAppContext, scene: &Scene) -> Entity<ChatView> {
    cx.update(|cx| {
        let ws = scene.ws.read(cx);
        ws.panes[&ws.tabs[0].focused].chat.clone().expect("the pane shows a Thread")
    })
}

/// What a session would tell the Thread of the window's one pane.
pub(super) fn tell(cx: &mut TestAppContext, scene: &Scene, events: &[Event]) {
    let terminal = cx.update(|cx| {
        let ws = scene.ws.read(cx);
        ws.panes[&ws.tabs[0].focused].terminal.clone()
    });
    // As a pane's pump tells them: the batch ends with one notice, which is what makes the Thread settle what stands on it (a card put away where a turn began).
    let frames = events.iter().map(|event| serde_json::to_string(event).expect("an event is JSON")).collect();
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears_batch(frames, cx)));
    settle(cx, scene.handle);
}

pub(super) fn asks(text: &str) -> Event {
    Event::User { text: text.to_string(), queued: false, files: Vec::new() }
}

/// A Thread of Claude Code that was asked twice, answered once and stopped at its limit on the second. `marker` is in the first message, so that what is written for another agent can be told from what
/// other tests write (the folder of hand-offs is one for the whole run).
pub(super) fn after_two_asks(cx: &mut TestAppContext, name: &str, marker: &str) -> Scene {
    let scene = at_its_limit_after(cx, name, "Claude Code", &THREE, false, Some(marker));
    tell(cx, &scene, &[asks("Then the lexer, same way"), Event::Said { text: "The lexer is next.".into(), fresh: true }, Event::Started, Event::Done { how: How::Failed, words: LIMIT.into(), secs: 1 }]);
    scene
}

/// The catalogue's own id of the agent called `name`.
pub(super) fn id_of(cx: &mut TestAppContext, scene: &Scene, name: &str) -> String {
    cx.update(|cx| {
        let merged = crate::catalogue::merged(&scene.ws.read(cx).config);
        merged.entries.iter().find(|entry| entry.name == name).map(|entry| entry.id.clone()).unwrap_or_else(|| panic!("{name} is in the catalogue"))
    })
}

/// The Thread tells the window what a press on a control of its card tells it.
pub(super) fn emit(cx: &mut TestAppContext, scene: &Scene, event: ChatEvent) {
    let chat = chat_of(cx, scene);
    cx.update(|cx| chat.update(cx, |_, cx| cx.emit(event)));
    settle(cx, scene.handle);
    settle(cx, scene.handle);
}

/// Shift was held on the row of the agent: the card is asked for.
pub(super) fn look_at(cx: &mut TestAppContext, scene: &Scene, name: &str) {
    let id = id_of(cx, scene, name);
    emit(cx, scene, ChatEvent::HandoffPreview { switch: Switch::asked(&id), ask: PreviewAsk::Open });
}

/// A plain choice of the agent's row.
pub(super) fn pick(cx: &mut TestAppContext, scene: &Scene, name: &str) {
    let id = id_of(cx, scene, name);
    emit(cx, scene, ChatEvent::PickAgent { id, alt: false });
}

pub(super) fn shown(cx: &mut TestAppContext, scene: &Scene) -> Option<String> {
    let chat = chat_of(cx, scene);
    cx.update(|cx| chat.read(cx).handoff_card_markdown())
}

/// How the Thread of the focused pane is, in a line, for the words of an assertion.
fn mood(cx: &mut TestAppContext, scene: &Scene) -> String {
    cx.update(|cx| {
        let ws = scene.ws.read(cx);
        ws.panes[&ws.tabs[0].focused].terminal.read(cx).chat().map(|log| format!("working={} over={} rows={} asked={}", log.working.is_some(), log.over, log.items.len(), log.asked().is_some())).unwrap_or_default()
    })
}

pub(super) fn stands(cx: &mut TestAppContext, scene: &Scene) -> bool {
    let chat = chat_of(cx, scene);
    cx.update(|cx| chat.read(cx).handoff_card_stands())
}

pub(super) fn who_and_panes(cx: &mut TestAppContext, scene: &Scene) -> (String, usize) {
    cx.update(|cx| {
        let ws = scene.ws.read(cx);
        let pane = &ws.panes[&ws.tabs[0].focused];
        (pane.terminal.read(cx).chat().map(|log| log.who.clone()).unwrap_or_default(), ws.panes.len())
    })
}

/// The hand-off files that were written and that have `marker` in them: what another agent is told to read.
pub(super) fn written_with(marker: &str) -> Vec<String> {
    let dir = crate::config::data_dir().join("handoffs");
    let mut found: Vec<String> = std::fs::read_dir(dir)
        .map(|entries| entries.filter_map(|entry| std::fs::read_to_string(entry.ok()?.path()).ok()).filter(|text| text.contains(marker)).collect())
        .unwrap_or_default();
    found.sort();
    found
}

pub(super) fn continued_with(rows: &[Item], who: &str) -> bool {
    rows.iter().any(|item| matches!(item, Item::Note { text, bad: false } if text.starts_with(&format!("Continued with {who}"))))
}

pub(super) fn press_go(cx: &mut TestAppContext, scene: &Scene) {
    click(cx, scene.handle, "chat-handoff-preview", "chat-handoff-go");
    settle(cx, scene.handle);
    settle(cx, scene.handle);
}

#[gpui_kit::test]
fn a_look_shows_what_would_be_received_and_changes_nothing(cx: &mut TestAppContext) {
    let _store = no_accounts("preview-look");
    let marker = "Marker look: split the parser";
    let scene = after_two_asks(cx, "preview-look", marker);
    let (_, before) = thread_now(cx, &scene);
    look_at(cx, &scene, "Codex");

    let seen = controls(cx, &scene);
    assert!(seen.contains("chat-handoff-preview:"), "the card stands over the field:\n{seen}");
    assert!(seen.contains("chat-handoff-go:") && seen.contains("chat-handoff-cancel:"), "it has its two ways:\n{seen}");
    for key in ["goal", "asked", "last"] {
        assert!(seen.contains(&format!("chat-handoff-name-{key}:")), "the part `{key}` is a row of the card:\n{seen}");
    }
    let words = shown(cx, &scene).expect("the card has the words of the brief");
    assert!(words.contains(marker) && words.contains("Then the lexer, same way") && words.contains("The lexer is next."), "the words that would be sent are the card's:\n{words}");

    assert_eq!(who_and_panes(cx, &scene), ("Claude Code".to_string(), 1), "no agent was changed and no pane was made");
    let (_, after) = thread_now(cx, &scene);
    assert_eq!(after.len(), before.len(), "no row was added: no note, no message to any agent");
    assert!(written_with(marker).is_empty(), "nothing was written for another agent to read");
}

#[gpui_kit::test]
fn the_switch_sends_exactly_the_words_that_were_shown(cx: &mut TestAppContext) {
    let _store = no_accounts("preview-same");
    let marker = "Marker same: split the parser";
    let scene = after_two_asks(cx, "preview-same", marker);
    look_at(cx, &scene, "Codex");
    let approved = shown(cx, &scene).expect("the card has words");
    press_go(cx, &scene);

    let (_, rows) = thread_now(cx, &scene);
    assert!(continued_with(&rows, "Codex"), "the Thread went on with Codex: {rows:?}");
    assert!(!stands(cx, &scene), "the card is gone");
    assert_eq!(written_with(marker), vec![approved], "the file that Codex is told to read holds the approved words, and no others");
    assert_eq!(who_and_panes(cx, &scene).1, 1, "in the pane it was in");
}

#[gpui_kit::test]
fn a_part_that_is_left_out_is_not_sent_and_the_brief_says_so(cx: &mut TestAppContext) {
    let _store = no_accounts("preview-leave");
    let marker = "Marker leave: split the parser";
    let scene = after_two_asks(cx, "preview-leave", marker);
    look_at(cx, &scene, "Codex");
    assert!(shown(cx, &scene).is_some_and(|words| words.contains("The lexer is next.")), "what it said last is in the brief to begin with");

    click(cx, scene.handle, "chat-handoff-preview", "chat-handoff-leave-last");
    settle(cx, scene.handle);
    settle(cx, scene.handle);
    let chat = chat_of(cx, &scene);
    assert_eq!(cx.update(|cx| chat.read(cx).handoff_card_standing("last")).as_deref(), Some("left out"), "the row says that it is left out");
    let words = shown(cx, &scene).expect("the card has words");
    assert!(!words.contains("The lexer is next."), "what it said last is not in what would be sent:\n{words}");
    assert!(words.contains("Left out at the person's request") && words.contains("where it stopped"), "the brief says what was left out, so that the agent does not guess:\n{words}");

    press_go(cx, &scene);
    assert_eq!(written_with(marker), vec![words], "what was written is what the card showed after the choice");
    let (_, rows) = thread_now(cx, &scene);
    assert!(continued_with(&rows, "Codex"));
}

#[gpui_kit::test]
fn a_pin_that_cannot_fit_blocks_the_switch_and_nothing_is_dropped_in_its_place(cx: &mut TestAppContext) {
    let _store = no_accounts("preview-pin");
    let marker = "Marker pin: split the parser";
    let scene = at_its_limit_after(cx, "preview-pin", "Claude Code", &THREE, false, Some(marker));
    // Five long messages: whole, they are far more than the brief has room for; cut, they fit.
    let long = "word ".repeat(600);
    let said: Vec<Event> = (0..5).flat_map(|n| [asks(&format!("{long} {n}")), Event::Said { text: "Noted.".into(), fresh: true }, Event::Started, Event::Done { how: How::Fine, words: "Done".into(), secs: 1 }]).collect();
    tell(cx, &scene, &said);
    look_at(cx, &scene, "Codex");
    let chat = chat_of(cx, &scene);
    assert!(!cx.update(|cx| chat.read(cx).handoff_card_blocked()), "nothing pinned: it is cut to fit and may be sent");
    assert!(controls(cx, &scene).contains("chat-handoff-go:"));

    click(cx, scene.handle, "chat-handoff-preview", "chat-handoff-pin-asked");
    settle(cx, scene.handle);
    settle(cx, scene.handle);
    assert!(cx.update(|cx| chat.read(cx).handoff_card_blocked()), "what was pinned does not fit, so the switch is blocked");
    let seen = controls(cx, &scene);
    assert!(!seen.contains("chat-handoff-go:") && seen.contains("chat-handoff-cancel:"), "there is no way to switch with it, and nothing was dropped to make room:\n{seen}");
    assert_eq!(who_and_panes(cx, &scene), ("Claude Code".to_string(), 1));
    assert!(written_with(marker).is_empty());

    // Unpinned, it may go again.
    click(cx, scene.handle, "chat-handoff-preview", "chat-handoff-pin-asked");
    settle(cx, scene.handle);
    settle(cx, scene.handle);
    assert!(!cx.update(|cx| chat.read(cx).handoff_card_blocked()));
    assert!(controls(cx, &scene).contains("chat-handoff-go:"));
}

#[gpui_kit::test]
fn a_long_history_says_what_it_leaves_out(cx: &mut TestAppContext) {
    let _store = no_accounts("preview-long");
    let scene = at_its_limit_after(cx, "preview-long", "Claude Code", &THREE, false, Some("Marker long: the first ask"));
    let said: Vec<Event> = (0..30).flat_map(|n| [asks(&format!("Ask number {n}")), Event::Said { text: format!("Answer {n}"), fresh: true }, Event::Started, Event::Done { how: How::Fine, words: "Done".into(), secs: 1 }]).collect();
    tell(cx, &scene, &said);
    look_at(cx, &scene, "Codex");
    let chat = chat_of(cx, &scene);
    let asked = cx.update(|cx| chat.read(cx).handoff_card_standing("asked")).expect("the part is a row");
    assert!(asked.starts_with("cut: ") && asked.contains(" of "), "the row says that it is cut, and of how many: {asked}");
    let words = shown(cx, &scene).expect("words");
    assert!(words.contains("Ask number 29") && !words.contains("Ask number 7"), "the last ones are in, the early ones are not:\n{words}");
}

#[gpui_kit::test]
fn cancel_and_escape_put_the_card_away_and_keep_the_draft(cx: &mut TestAppContext) {
    let _store = no_accounts("preview-cancel");
    let marker = "Marker cancel: split the parser";
    let scene = after_two_asks(cx, "preview-cancel", marker);
    let ws = scene.ws.clone();
    let handle = scene.handle;
    cx.update_window(handle, |_, window, cx| {
        let chat = ws.read(cx).panes[&ws.read(cx).tabs[0].focused].chat.clone().expect("a Thread");
        chat.update(cx, |chat, cx| chat.composer.update(cx, |input, cx| input.set_value("a half-written message", window, cx)));
    })
    .unwrap();
    settle(cx, handle);
    let draft = |cx: &mut TestAppContext| {
        let chat = chat_of(cx, &scene);
        cx.update(|cx| chat.read(cx).draft(cx))
    };

    look_at(cx, &scene, "Codex");
    assert!(stands(cx, &scene));
    click(cx, handle, "chat-handoff-preview", "chat-handoff-cancel");
    settle(cx, handle);
    assert!(!stands(cx, &scene), "Cancel puts the card away");
    assert_eq!(draft(cx), "a half-written message", "and the words in the field are as they were");

    look_at(cx, &scene, "Codex");
    assert!(stands(cx, &scene));
    crate::testkit::steps::press_keys(cx, handle, "escape");
    assert!(!stands(cx, &scene), "Escape puts it away too");
    assert_eq!(draft(cx), "a half-written message");
    assert_eq!(who_and_panes(cx, &scene), ("Claude Code".to_string(), 1), "the agent stayed");
    assert!(written_with(marker).is_empty(), "nothing was written");
}

#[gpui_kit::test]
fn what_was_chosen_on_a_card_that_was_put_away_is_not_in_a_plain_switch(cx: &mut TestAppContext) {
    let _store = no_accounts("preview-stale");
    let marker = "Marker stale: split the parser";
    let scene = after_two_asks(cx, "preview-stale", marker);
    look_at(cx, &scene, "Codex");
    click(cx, scene.handle, "chat-handoff-preview", "chat-handoff-leave-last");
    settle(cx, scene.handle);
    assert!(shown(cx, &scene).is_some_and(|words| !words.contains("The lexer is next.")));
    click(cx, scene.handle, "chat-handoff-preview", "chat-handoff-cancel");
    settle(cx, scene.handle);

    pick(cx, &scene, "Codex");
    let (_, rows) = thread_now(cx, &scene);
    assert!(continued_with(&rows, "Codex"), "a plain choice switches: {rows:?}");
    let written = written_with(marker);
    assert_eq!(written.len(), 1);
    assert!(written[0].contains("The lexer is next.") && !written[0].contains("Left out at the person's request"), "nothing that was chosen on the card that went away is in it:\n{}", written[0]);
}

#[gpui_kit::test]
fn a_change_between_the_look_and_the_switch_shows_the_card_again_and_switches_nothing(cx: &mut TestAppContext) {
    let _store = no_accounts("preview-changed");
    let marker = "Marker changed: split the parser";
    let scene = after_two_asks(cx, "preview-changed", marker);
    look_at(cx, &scene, "Codex");
    let before = shown(cx, &scene).expect("words");
    // The folder that the Thread works in is another one by the time the person presses `Switch`.
    let other = crate::testkit::scratch::fresh("preview-changed-folder");
    let terminal = cx.update(|cx| {
        let ws = scene.ws.read(cx);
        ws.panes[&ws.tabs[0].focused].terminal.clone()
    });
    cx.update(|cx| terminal.update(cx, |terminal, _| terminal.cwd = Some(other)));
    press_go(cx, &scene);

    let (_, rows) = thread_now(cx, &scene);
    assert!(!continued_with(&rows, "Codex"), "what was approved is not what would be sent now, so nothing was switched: {rows:?}");
    assert_eq!(who_and_panes(cx, &scene), ("Claude Code".to_string(), 1));
    assert!(written_with(marker).is_empty(), "and nothing was written");
    assert!(stands(cx, &scene), "the card stands again, with what it is now");
    let chat = chat_of(cx, &scene);
    assert!(cx.update(|cx| chat.read(cx).handoff_card_notice()).is_some_and(|notice| notice.contains("Something changed")), "and says that something changed");
    let _ = before;
    // Looked at again, it may be switched by.
    press_go(cx, &scene);
    let (_, rows) = thread_now(cx, &scene);
    assert!(continued_with(&rows, "Codex"), "{rows:?}");
}

#[gpui_kit::test]
fn a_turn_that_begins_under_the_card_puts_it_away_and_a_look_at_an_agent_at_work_is_refused(cx: &mut TestAppContext) {
    let _store = no_accounts("preview-busy");
    let marker = "Marker busy: split the parser";
    let scene = after_two_asks(cx, "preview-busy", marker);
    look_at(cx, &scene, "Codex");
    assert!(stands(cx, &scene));
    tell(cx, &scene, &[asks("And the tests"), Event::Started, Event::Working { doing: Some("Writing".to_string()), secs: 2 }]);
    settle(cx, scene.handle);
    let thread = mood(cx, &scene);
    assert!(!stands(cx, &scene), "the agent is at work: the card has no ground and goes ({thread})");

    look_at(cx, &scene, "Codex");
    assert!(!stands(cx, &scene), "no card is made for an agent that is at work");
    let note = cx.update(|cx| scene.ws.read(cx).panes[&scene.ws.read(cx).tabs[0].focused].note.as_ref().map(|note| note.text.clone()));
    assert!(note.is_some_and(|text| text.contains("is at work")), "it is said in the words that the plain choice says");
    assert!(written_with(marker).is_empty());
}

#[gpui_kit::test]
fn a_thread_that_changes_under_the_card_has_the_card_made_again_with_what_it_is_now(cx: &mut TestAppContext) {
    let _store = no_accounts("preview-grown");
    let marker = "Marker grown: split the parser";
    let scene = after_two_asks(cx, "preview-grown", marker);
    look_at(cx, &scene, "Codex");
    let before = shown(cx, &scene).expect("the card is up");
    assert!(!before.contains("A third thing that was asked under the card"));
    tell(cx, &scene, &[asks("A third thing that was asked under the card"), Event::Said { text: "Noted.".into(), fresh: true }]);
    assert!(stands(cx, &scene), "no turn runs, so the card stays");
    let after = shown(cx, &scene).expect("and it is made again");
    assert!(after.contains("A third thing that was asked under the card"), "with what the Thread says now: {after}");
    let chat = chat_of(cx, &scene);
    assert!(cx.update(|cx| chat.read(cx).handoff_card_notice()).is_some_and(|notice| notice.contains("The Thread changed")), "and it says why");
    assert_eq!(who_and_panes(cx, &scene), ("Claude Code".to_string(), 1), "nothing was switched");
    assert!(written_with(marker).is_empty(), "and nothing was written");
}

#[gpui_kit::test]
fn an_agent_that_cannot_be_started_here_gets_no_card(cx: &mut TestAppContext) {
    let _store = no_accounts("preview-nowhere");
    let marker = "Marker nowhere: split the parser";
    let scene = after_two_asks(cx, "preview-nowhere", marker);
    look_at(cx, &scene, "Gemini CLI");
    assert!(!stands(cx, &scene), "an agent that is not on this computer is refused as it is for a plain choice, and shows no card");
    assert_eq!(who_and_panes(cx, &scene), ("Claude Code".to_string(), 1));
    assert!(written_with(marker).is_empty());
}

#[gpui_kit::test]
fn a_busy_switch_is_not_begun_twice(cx: &mut TestAppContext) {
    let _store = no_accounts("preview-twice");
    let marker = "Marker twice: split the parser";
    let scene = after_two_asks(cx, "preview-twice", marker);
    let chat = chat_of(cx, &scene);
    // A switch that was begun and has not ended: a second choice, or a second `Switch to ...`, is none.
    assert!(cx.update(|cx| chat.update(cx, |chat, _| chat.begin_handoff_switch())));
    pick(cx, &scene, "Codex");
    let (_, rows) = thread_now(cx, &scene);
    assert!(!continued_with(&rows, "Codex") && written_with(marker).is_empty(), "a switch that is under way is not begun again: {rows:?}");
    cx.update(|cx| chat.update(cx, |chat, _| chat.end_handoff_switch()));
    pick(cx, &scene, "Codex");
    let (_, rows) = thread_now(cx, &scene);
    assert!(continued_with(&rows, "Codex"), "once it has ended the next may begin: {rows:?}");
    assert_eq!(written_with(marker).len(), 1, "and one brief was written");
}

#[gpui_kit::test]
fn what_was_chosen_goes_through_the_card_that_asks_about_programs_left_running(cx: &mut TestAppContext) {
    let _store = no_accounts("preview-leaving");
    let marker = "Marker leaving: split the parser";
    let scene = after_two_asks(cx, "preview-leaving", marker);
    let left = vec![
        Left { pid: 4101, name: "npm run dev".into(), folder: Some("/work/web".into()), since: 0, tail: Vec::new(), stop: StopState::Running },
        Left { pid: 4102, name: "tsc --watch".into(), folder: None, since: 0, tail: Vec::new(), stop: StopState::Running },
    ];
    tell(cx, &scene, &[Event::Running { items: left }]);
    look_at(cx, &scene, "Codex");
    click(cx, scene.handle, "chat-handoff-preview", "chat-handoff-leave-last");
    settle(cx, scene.handle);
    let approved = shown(cx, &scene).expect("words");
    assert!(!approved.contains("The lexer is next."));
    click(cx, scene.handle, "chat-handoff-preview", "chat-handoff-go");
    settle(cx, scene.handle);
    settle(cx, scene.handle);
    assert!(controls(cx, &scene).contains("chat-leaving-switch:"), "the programs are asked about first, as for any switch");
    assert!(written_with(marker).is_empty(), "nothing is written while the person decides");

    click(cx, scene.handle, "chat-leaving", "chat-leaving-switch");
    settle(cx, scene.handle);
    settle(cx, scene.handle);
    let (_, rows) = thread_now(cx, &scene);
    assert!(continued_with(&rows, "Codex"), "{rows:?}");
    assert_eq!(written_with(marker), vec![approved], "what was left out stays left out, after the card of the programs too");
}
