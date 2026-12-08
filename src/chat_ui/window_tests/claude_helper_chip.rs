//! The chip `Transcript` on the card of a finished helper of Claude Code (b2854). The card of such a helper is the `Task` call itself, no roster says that
//! the helper is over, and the chip is there only where the agent said that it keeps a file of its helpers that its program can read (`Event::ReadsHelpers`); what the
//! chip reads goes in the card as rows of the helper's words, as omp's do (`helper_card_facts`). The Thread is told to the window by hand; no agent runs here.

use super::*;
use crate::chat::Detail;

const CALL: &str = "toolu_task";

fn chip() -> String {
    format!("chat-subagent-transcript-{CALL}")
}

/// A turn in which the agent's `Task` call began a helper, which is the second item; the call has ended where the helper is over.
fn task(over: bool) -> Vec<Event> {
    let mut said = vec![
        Event::User { text: "look at the tests".into(), queued: false, files: Vec::new() },
        Event::ToolBegan { id: CALL.into(), title: "Read the tests".into(), kind: "subagent".into(), parent: None, agent: Some("general-purpose".into()), args: None },
    ];
    if over {
        said.push(Event::ToolEnded { id: CALL.into(), title: "Read the tests".into(), ok: true, details: vec![Detail::Output("Three loaders are tested.".into())], stopped: false });
    }
    said
}

/// A row in the helper's card (its words, or a line about the reading of its file): it began and ended, holding `lines`, as the program tells such a row.
fn row(id: &str, kind: &str, lines: &[&str], ok: bool) -> Vec<Event> {
    vec![
        Event::ToolBegan { id: id.into(), title: String::new(), kind: kind.into(), parent: Some(CALL.into()), agent: None, args: None },
        Event::ToolEnded { id: id.into(), title: String::new(), ok, details: lines.iter().map(|line| Detail::Output((*line).to_string())).collect(), stopped: false },
    ]
}

/// A read of the helper's file that was asked for and has not been answered: a row that began.
fn reading() -> Vec<Event> {
    vec![Event::ToolBegan { id: format!("{CALL}:read-1"), title: String::new(), kind: "helper_read".into(), parent: Some(CALL.into()), agent: None, args: None }]
}

/// The window over the Thread, for an agent that `reads` the files of its helpers or does not, with the card opened and the rows after it that `rows` are.
fn window(cx: &mut TestAppContext, reads: bool, over: bool, rows: Vec<Event>) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let mut said = task(over);
    said.push(Event::ReadsHelpers { can: reads });
    said.extend(rows);
    let (guard, handle, terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(900.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
        view.update(cx, |view, cx| view.toggle("tool-1", 1, cx));
        window.render_frame(cx);
        // The card eases open on the clock of the window (about 200 ms): a press is aimed at where the chip stands when it has settled.
        crate::widgets::advance_clock(std::time::Duration::from_millis(400));
        let _ = frames_of(window, cx);
    })
    .unwrap();
    (guard, handle, terminal, view)
}

fn has_the_chip(cx: &mut TestAppContext, reads: bool, over: bool, rows: Vec<Event>) -> bool {
    let (_guard, handle, _terminal, _view) = window(cx, reads, over, rows);
    cx.update_window(handle, |_, window, cx| frames_of(window, cx).contains_key(&chip())).unwrap()
}

#[gpui_kit::test]
fn a_finished_helper_of_claude_code_has_the_chip_and_a_press_asks_for_its_file_once_by_its_call(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = window(cx, true, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        forget_told();
        let boxes = frames_of(window, cx);
        assert!(boxes.contains_key(&chip()), "{:?}", boxes.keys().collect::<Vec<_>>());
        click_named(window, cx, &chip());
        assert_eq!(
            said_so(),
            vec![crate::chat::Input::ReadHelper { id: CALL.into(), card: CALL.into() }],
            "one ask, by the call that began the helper, which is the card too, and nothing said to the agent beside it"
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_chip_is_not_offered_while_the_helper_runs_nor_where_its_words_are_nor_while_a_read_is_out_nor_to_an_agent_that_keeps_no_such_file(cx: &mut TestAppContext) {
    assert!(has_the_chip(cx, true, true, Vec::new()), "a helper that is over and has said nothing here");
    assert!(!has_the_chip(cx, true, false, Vec::new()), "a helper at work: its call has not ended");
    assert!(!has_the_chip(cx, false, true, Vec::new()), "an agent that did not say it keeps the files of its helpers has none");
    assert!(!has_the_chip(cx, true, true, row(&format!("{CALL}:words-1"), "helper_text", &["Done."], true)), "its words are in its card");
    assert!(!has_the_chip(cx, true, true, reading()), "the read is out, and a second press would ask twice");
    let failed = row(&format!("{CALL}:read-1"), "helper_read", &["Could not read this subagent here: it is a folder, not a file. Press Transcript to try again"], false);
    assert!(has_the_chip(cx, true, true, failed), "a read that failed leaves the chip, to ask again");
    let found_none = row(&format!("{CALL}:read-1"), "helper_read", &["No words of this subagent to show: no file of it was found here. Ask the agent what the subagent found"], true);
    assert!(!has_the_chip(cx, true, true, found_none), "a read that found nothing is the last word on the file: a second press would find the same");
}

#[gpui_kit::test]
fn the_words_that_were_read_stand_in_the_card_of_the_helper_and_the_row_that_read_is_not_drawn(cx: &mut TestAppContext) {
    let mut rows = row(&format!("{CALL}:read-1"), "helper_read", &[], true);
    rows.extend(row(&format!("{CALL}:words-1"), "helper_thought", &["Let me look at the tests folder."], true));
    rows.extend(row(&format!("{CALL}:words-2"), "helper_text", &["Three loaders are tested."], true));
    let (_guard, handle, _terminal, _view) = window(cx, true, true, rows);
    cx.update_window(handle, |_, window, cx| {
        let boxes = frames_of(window, cx);
        let names: Vec<&String> = boxes.keys().collect();
        assert!(!boxes.contains_key(&chip()), "its words are in its card: {names:?}");
        assert!(!boxes.contains_key("chat-helper-words-2"), "the row that read has nothing to say: {names:?}");
        assert!(boxes.contains_key("chat-helper-words-3") && boxes.contains_key("chat-helper-words-4"), "{names:?}");
        let (thought, said) = (boxes["chat-helper-words-3"].1, boxes["chat-helper-words-4"].1);
        assert!(thought < said, "the words are in the order that they were read: {thought} {said}");
    })
    .unwrap();
}

#[test]
fn what_the_agent_said_of_the_files_of_its_helpers_is_kept_when_the_thread_is_told_again() {
    let mut log = crate::chat::ChatLog::default();
    assert!(!log.reads_helpers, "a window takes it as no until it hears");
    log.apply(Event::ReadsHelpers { can: true });
    log.apply(Event::Reset);
    assert!(log.reads_helpers);
    log.apply(Event::ReadsHelpers { can: false });
    assert!(!log.reads_helpers);
}
