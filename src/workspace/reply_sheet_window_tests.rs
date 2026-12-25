//! One reply for several Threads (`reply_sheet.rs`, `reply_group.rs`, `chat_ui/reply_say.rs`) in a window of GPUI's test platform: where the sheet opens from, who is listed and how each one
//! stands, that each Thread gets the words alone, and what the sheet says afterwards of each one apart. The Threads are stand-in panes whose program told what an agent tells; nothing real is
//! started, and what the line says of a message is said by hand.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit;
use super::reply_sheet::Seen;
use super::*;
use crate::chat::{AskKind, Event, Input};
use crate::chat_ui::ChatView;
use crate::reply_group::{Block, Delivery, Phase, Stand, Why};
use crate::session::Outcome;
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};

type Opened = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

const WORDS: &str = "use the new name from now on";

// What the sheet says of each message once the Threads show it, and what a link that drops, a Thread that gives a message back and a sheet that is left leave behind.
#[path = "reply_sheet_receipts_window_tests.rs"]
mod receipts;

// A reply that also goes to the workers that a Manager started on other Computers: who is listed and ticked, what the sheet says before anything is sent, which pane gets the words, and what becomes of a
// worker that cannot take them.
#[path = "reply_sheet_far_window_tests.rs"]
mod far_workers;

// A reply that some Threads did not get: the sheet that is opened over them again has its words and files back and ticks only those Threads, and nobody is told twice.
#[path = "reply_sheet_restore_window_tests.rs"]
mod restore;

// A reply that is an example of a format (an indent, a quote, a fence), sent from a Manager to its helpers: each is told it as it was written, and the one that refused it is told the same words again.
#[path = "reply_sheet_format_window_tests.rs"]
mod example;

// A reply that the turn at work took in and the agent gave back: the sheet says that it waits again, in its own Thread, and the Thread beside it is not moved.
#[path = "reply_sheet_given_back_window_tests.rs"]
mod given_back;

/// A Thread of a window: the tab that holds it, its pane, its agent, its folder and the name of its conversation.
#[derive(Clone, Copy)]
struct Spec {
    tab: &'static str,
    pane: PaneId,
    agent: &'static str,
    folder: &'static str,
    session: Option<&'static str>,
}

fn thread(tab: &'static str, pane: PaneId, agent: &'static str, folder: &'static str, session: &'static str) -> Spec {
    Spec { tab, pane, agent, folder, session: Some(session) }
}

fn told(spec: &Spec) -> Vec<Event> {
    vec![Event::Reset, Event::Hello { who: spec.agent.into(), cwd: format!("/w/{}", spec.folder), ready: true, session: spec.session.map(str::to_string) }]
}

/// A window with a shell in front, and a tab for each Thread of `specs` that holds its Thread.
fn open(cx: &mut TestAppContext, specs: &[Spec]) -> Opened {
    let specs = specs.to_vec();
    let opened = popover_kit::window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[600], "shell", window, cx);
        for spec in &specs {
            tab_of(&mut ws, &[spec.pane], spec.tab, window, cx);
            let terminal = ws.panes[&spec.pane].terminal.clone();
            terminal.update(cx, |terminal, cx| {
                terminal.cwd = Some(PathBuf::from(format!("/w/{}", spec.folder)));
                terminal.hears(&told(spec), cx);
            });
            let chat = cx.new(|cx| ChatView::new(terminal.clone(), ws.theme, "Menlo".into(), true, window, cx));
            ws.panes.get_mut(&spec.pane).expect("the pane").chat = Some(chat);
        }
        ws.active = 0;
        ws
    });
    ChatView::forget_told();
    opened
}

/// The pane's program tells these, and the pane says that it changed, as it does when output has come in.
fn hear(cx: &mut TestAppContext, opened: &Opened, pane: PaneId, events: Vec<Event>) {
    let terminal = cx.update(|cx| opened.2.read(cx).panes[&pane].terminal.clone());
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&events, cx);
            cx.notify();
        })
    });
    cx.run_until_parked();
}

/// What the line says of the message that was handed to the Thread of `pane` last.
fn line_says(cx: &mut TestAppContext, opened: &Opened, pane: PaneId, outcome: Outcome) {
    let terminal = cx.update(|cx| opened.2.read(cx).panes[&pane].terminal.clone());
    let attempt = *cx.update(|cx| terminal.read(cx).sends().attempts()).last().expect("a message was followed");
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears_the_line_say(attempt, outcome, cx)));
    cx.run_until_parked();
}

fn ids_of(cx: &mut TestAppContext, opened: &Opened, panes: &[PaneId]) -> Vec<u64> {
    cx.update(|cx| {
        let ws = opened.2.read(cx);
        ws.tabs.iter().filter(|tab| panes.iter().any(|pane| ws.float.holds(tab, *pane))).map(|tab| tab.id).collect()
    })
}

/// The sheet is asked for from the menu of the tabs that hold `panes`.
fn open_for_tabs(cx: &mut TestAppContext, opened: &Opened, panes: &[PaneId]) {
    let ids = ids_of(cx, opened, panes);
    opened.1.update(cx, |_, window, cx| opened.2.update(cx, |ws, cx| ws.open_reply_for_tabs(&ids, window, cx))).expect("the window is open");
    cx.run_until_parked();
}

/// The sheet is asked for from the menu of the Manager in `manager`.
fn open_for_helpers(cx: &mut TestAppContext, opened: &Opened, manager: PaneId) {
    opened.1.update(cx, |_, window, cx| opened.2.update(cx, |ws, cx| ws.open_reply_for_helpers(manager, window, cx))).expect("the window is open");
    cx.run_until_parked();
}

fn seen(cx: &mut TestAppContext, opened: &Opened) -> Seen {
    cx.update(|cx| opened.2.read(cx).reply_seen()).expect("the sheet is open")
}

fn is_shut(cx: &mut TestAppContext, opened: &Opened) -> bool {
    cx.update(|cx| opened.2.read(cx).reply_seen().is_none())
}

/// What the person types in the text area, with the keyboard where the sheet put it.
fn write(cx: &mut TestAppContext, opened: &Opened, words: &str) {
    opened.1.update(cx, |_, window, cx| opened.2.update(cx, |ws, cx| assert!(ws.reply_type(words, window, cx), "the keyboard is in the text area of the sheet"))).expect("the window is open");
    cx.run_until_parked();
}

fn send(cx: &mut TestAppContext, opened: &Opened) {
    opened.1.update(cx, |_, window, cx| opened.2.update(cx, |ws, cx| ws.reply_send(window, cx))).expect("the window is open");
    cx.run_until_parked();
}

fn press_row(cx: &mut TestAppContext, opened: &Opened, at: usize) {
    opened.1.update(cx, |_, window, cx| opened.2.update(cx, |ws, cx| ws.reply_press_row_for_test(at, window, cx))).expect("the window is open");
    cx.run_until_parked();
}

fn press_again(cx: &mut TestAppContext, opened: &Opened) {
    opened.2.update(cx, |ws, cx| ws.reply_press_again_for_test(cx));
    cx.run_until_parked();
}

fn key(cx: &mut TestAppContext, opened: &Opened, key: &str) {
    opened.1.update(cx, |_, window, cx| opened.2.update(cx, |ws, cx| ws.reply_key_for_test(key, window, cx))).expect("the window is open");
    cx.run_until_parked();
}

/// Who was told what since the test began: the conversation and the words, for what the window said as a message.
fn said() -> Vec<(String, String)> {
    ChatView::said_by_threads()
        .into_iter()
        .filter_map(|(session, input)| match input {
            Input::Say { text, .. } => Some((session.unwrap_or_default(), text)),
            _ => None,
        })
        .collect()
}

fn rows_of(seen: &Seen) -> Vec<(&str, bool, Delivery)> {
    seen.rows.iter().map(|(label, ticked, _, delivery)| (label.as_str(), *ticked, delivery.clone())).collect()
}

fn alpha() -> Spec {
    thread("alpha", 701, "Claude Code", "alpha", "s-alpha")
}
fn beta() -> Spec {
    thread("beta", 702, "Codex", "beta", "s-beta")
}
fn gamma() -> Spec {
    thread("gamma", 703, "omp", "gamma", "s-gamma")
}

#[gpui_kit::test]
fn the_sheet_lists_the_threads_of_the_chosen_tabs_with_where_they_work_and_how_they_stand_and_leaves_out_what_is_no_thread(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let opened = open(cx, &[alpha(), beta(), gamma()]);
    // The third one asks the person something: a reply is no answer to it, so it is listed and not ticked.
    hear(cx, &opened, 703, vec![Event::Started, Event::Ask { id: 5, what: AskKind::Permission, title: "Run cargo test".into(), details: Vec::new(), offers: vec!["Allow".into()], shape: Default::default() }]);
    // The tabs chosen are the three Threads and the shell.
    open_for_tabs(cx, &opened, &[600, 701, 702, 703]);
    let sheet = seen(cx, &opened);
    assert_eq!(sheet.phase, Phase::Writing);
    assert_eq!(sheet.skipped, 1, "the shell is no Thread and is said to be left out");
    assert_eq!(rows_of(&sheet), [("alpha", true, Delivery::Waiting), ("beta", true, Delivery::Waiting), ("gamma", false, Delivery::Waiting)]);
    assert_eq!(sheet.rows[0].2, Stand::Free);
    assert_eq!(sheet.rows[2].2, Stand::Blocked(Block::Asking));
    assert!(cx.update(|cx| opened.2.read(cx).reply_words(cx)).is_some_and(|words| words.is_empty()), "the text area is empty: no draft of any Thread is taken");
}

#[gpui_kit::test]
fn two_tabs_of_one_conversation_are_one_row_and_two_tabs_with_one_name_are_told_apart(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let same = thread("alpha again", 704, "Claude Code", "alpha", "s-alpha");
    let one = thread("work", 705, "Codex", "one", "s-one");
    let two = thread("work", 706, "Codex", "two", "s-two");
    let opened = open(cx, &[alpha(), same, one, two]);
    open_for_tabs(cx, &opened, &[701, 704, 705, 706]);
    let sheet = seen(cx, &opened);
    assert_eq!(sheet.merged, 1, "the second tab of the conversation is not listed twice");
    assert_eq!(rows_of(&sheet).iter().map(|(label, ..)| *label).collect::<Vec<_>>(), ["alpha", "work \u{b7} one", "work \u{b7} two"], "two tabs of one name are told apart by their folders");
    write(cx, &opened, WORDS);
    send(cx, &opened);
    let mut told: Vec<String> = said().into_iter().map(|(session, _)| session).collect();
    told.sort();
    assert_eq!(told, ["s-alpha", "s-one", "s-two"], "each conversation was told once");
}

#[gpui_kit::test]
fn the_strip_tells_twins_apart_and_renaming_a_tab_cannot_move_a_reply(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let one = thread("work", 701, "Codex", "one", "s-first");
    let two = thread("work", 702, "Codex", "one", "s-second");
    let opened = open(cx, &[one, two]);
    let titles = cx.update(|cx| {
        let ws = opened.2.read(cx);
        ws.tab_titles(&ws.agents(cx), cx)
    });
    open_for_tabs(cx, &opened, &[701, 702]);
    let sheet = seen(cx, &opened);
    assert_ne!(titles[1], titles[2]);
    assert_eq!((&sheet.rows[0].0, &sheet.rows[1].0), (&titles[1], &titles[2]));
    press_row(cx, &opened, 0);
    cx.update(|cx| opened.2.update(cx, |ws, cx| {
        ws.tabs[1].name = Some(titles[2].clone());
        ws.tabs[2].name = Some(titles[1].clone());
        ws.reply_refresh(cx);
    }));
    assert_eq!(seen(cx, &opened).rows[1].0, titles[2]);
    write(cx, &opened, WORDS);
    send(cx, &opened);
    assert_eq!(said(), [("s-second".to_string(), WORDS.to_string())]);
}

#[gpui_kit::test]
fn hiding_a_private_model_keeps_the_same_recipient_and_setting(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let opened = open(cx, &[alpha(), beta()]);
    let model = "custom:team";
    let item = crate::chat::Setting { id: "model".into(), name: "Model".into(), category: "model".into(), current: model.into(), choices: Vec::new(), note: String::new() };
    hear(cx, &opened, 701, vec![Event::Settings { items: vec![item] }]);
    cx.update(|cx| opened.2.update(cx, |ws, cx| {
        ws.config.hide_private = true;
        let view = ws.panes[&701].chat.as_ref().unwrap().read(cx);
        assert_eq!(view.reply_settings(true, cx), crate::privacy::custom_word());
        assert_eq!(view.reply_settings(false, cx), model);
    }));
    open_for_tabs(cx, &opened, &[701, 702]);
    press_row(cx, &opened, 1);
    write(cx, &opened, WORDS);
    send(cx, &opened);
    assert_eq!(said(), [("s-alpha".to_string(), WORDS.to_string())]);
}

#[gpui_kit::test]
fn each_ticked_thread_gets_the_words_alone_and_a_thread_that_was_left_out_gets_nothing(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let opened = open(cx, &[alpha(), beta(), gamma()]);
    open_for_tabs(cx, &opened, &[701, 702, 703]);
    write(cx, &opened, WORDS);
    press_row(cx, &opened, 1);
    assert!(!seen(cx, &opened).rows[1].1, "a press on a row leaves it out");
    send(cx, &opened);
    assert_eq!(said(), [("s-alpha".to_string(), WORDS.to_string()), ("s-gamma".to_string(), WORDS.to_string())], "the words, and no other word, to the two that were ticked");
    let sheet = seen(cx, &opened);
    assert_eq!(sheet.phase, Phase::Sent);
    assert_eq!(rows_of(&sheet), [("alpha", true, Delivery::Sending), ("beta", false, Delivery::Waiting), ("gamma", true, Delivery::Sending)]);
}

#[gpui_kit::test]
fn a_second_press_of_send_finds_the_reply_sent_and_tells_no_thread_twice(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let opened = open(cx, &[alpha(), beta()]);
    open_for_tabs(cx, &opened, &[701, 702]);
    write(cx, &opened, WORDS);
    send(cx, &opened);
    send(cx, &opened);
    send(cx, &opened);
    assert_eq!(said().len(), 2, "one message for each of the two Threads, whatever the number of presses: {:?}", said());
}

#[gpui_kit::test]
fn a_thread_that_started_to_ask_before_the_press_is_refused_alone_and_the_others_are_not_held_up(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let opened = open(cx, &[alpha(), beta(), gamma()]);
    open_for_tabs(cx, &opened, &[701, 702, 703]);
    write(cx, &opened, "yes");
    // Between the look and the press a permission is asked in the second Thread: the words are not an answer to it, and no word of them is said there.
    hear(cx, &opened, 702, vec![Event::Started, Event::Ask { id: 6, what: AskKind::Permission, title: "Run rm".into(), details: Vec::new(), offers: vec!["Allow".into()], shape: Default::default() }]);
    send(cx, &opened);
    assert_eq!(said(), [("s-alpha".to_string(), "yes".to_string()), ("s-gamma".to_string(), "yes".to_string())]);
    let sheet = seen(cx, &opened);
    assert_eq!(sheet.rows[1].3, Delivery::Refused(Why::Block(Block::Asking)), "the Thread that asked is told apart, with its reason");
    assert_eq!((sheet.rows[0].3.clone(), sheet.rows[2].3.clone()), (Delivery::Sending, Delivery::Sending));
    assert!(cx.update(|cx| opened.2.read(cx).panes[&702].terminal.read(cx).chat().is_some_and(|log| log.asked().is_some())), "and its question still waits");
}

#[gpui_kit::test]
fn what_the_line_says_of_each_message_is_told_apart_and_only_a_known_failure_picked_by_the_person_is_tried_again(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let opened = open(cx, &[alpha(), beta(), gamma()]);
    open_for_tabs(cx, &opened, &[701, 702, 703]);
    write(cx, &opened, WORDS);
    send(cx, &opened);
    // The first was read by the server, the second never left, and the third has no answer before the line ended.
    line_says(cx, &opened, 701, Outcome::Heard);
    line_says(cx, &opened, 702, Outcome::NotSent);
    line_says(cx, &opened, 703, Outcome::Unsure);
    let sheet = seen(cx, &opened);
    assert_eq!(sheet.rows[0].3, Delivery::Acknowledged);
    assert_eq!(sheet.rows[1].3, Delivery::Refused(Why::NeverLeft));
    assert_eq!(sheet.rows[2].3, Delivery::Unknown);
    // Nothing is picked: pressing again tells no one.
    ChatView::forget_told();
    press_again(cx, &opened);
    assert!(said().is_empty(), "no Thread is tried again that the person did not pick: {:?}", said());
    // The one that never left is picked: it alone is told, with the same words (a row that may have arrived, or did, is never in the pick: `reply_group_tests`).
    press_row(cx, &opened, 1);
    press_again(cx, &opened);
    assert_eq!(said(), [("s-beta".to_string(), WORDS.to_string())], "only the picked failure is tried again, with the words as they were");
    assert_eq!(seen(cx, &opened).rows[1].3, Delivery::Sending);
    // A second press while that is on its way tells it no more.
    press_again(cx, &opened);
    assert_eq!(said().len(), 1);
    // A press on a row whose message arrived goes to its Thread and leaves the sheet: what became of the message is read there.
    press_row(cx, &opened, 0);
    assert!(is_shut(cx, &opened), "the sheet is left for the Thread");
}

#[gpui_kit::test]
fn a_thread_that_is_closed_after_the_reply_went_is_never_said_to_have_received_it(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let opened = open(cx, &[alpha(), beta()]);
    open_for_tabs(cx, &opened, &[701, 702]);
    write(cx, &opened, WORDS);
    send(cx, &opened);
    line_says(cx, &opened, 701, Outcome::Heard);
    // The tab of the second Thread is closed before its line said anything.
    let at = cx.update(|cx| opened.2.read(cx).tabs.iter().position(|tab| opened.2.read(cx).float.holds(tab, 702))).expect("its tab");
    opened.1.update(cx, |_, window, cx| opened.2.update(cx, |ws, cx| ws.close_tab_at(at, window, cx))).expect("the window is open");
    cx.run_until_parked();
    let sheet = seen(cx, &opened);
    assert_eq!(sheet.rows[0].3, Delivery::Acknowledged, "what was told stays told");
    assert_eq!(sheet.rows[1].3, Delivery::Unknown, "what was not heard of is not known, and is not called received");
}

#[gpui_kit::test]
fn a_thread_closed_before_the_press_is_refused_with_its_reason_and_the_others_still_get_the_reply(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let opened = open(cx, &[alpha(), beta()]);
    open_for_tabs(cx, &opened, &[701, 702]);
    write(cx, &opened, WORDS);
    let at = cx.update(|cx| opened.2.read(cx).tabs.iter().position(|tab| opened.2.read(cx).float.holds(tab, 702))).expect("its tab");
    opened.1.update(cx, |_, window, cx| opened.2.update(cx, |ws, cx| ws.close_tab_at(at, window, cx))).expect("the window is open");
    cx.run_until_parked();
    send(cx, &opened);
    assert_eq!(said(), [("s-alpha".to_string(), WORDS.to_string())]);
    let sheet = seen(cx, &opened);
    assert_eq!(sheet.rows[1].3, Delivery::Refused(Why::Block(Block::Gone)));
    assert!(!matches!(&sheet.rows[1].3, Delivery::Refused(why) if why.may_try_again()), "a Thread that is gone cannot be picked for another try");
}

#[gpui_kit::test]
fn the_helpers_of_a_manager_are_the_other_way_in_and_the_manager_itself_is_not_one_of_them(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let lead = thread("lead", 710, "Claude Code", "lead", "s-lead");
    let opened = open(cx, &[lead, alpha(), beta(), gamma()]);
    cx.update(|cx| {
        let ws = opened.2.read(cx);
        ws.session.set_manager_for_test(710, true);
        for helper in [701, 702] {
            ws.session.set_parent_for_test(helper, Some(710));
        }
    });
    assert_eq!(cx.update(|cx| opened.2.read(cx).reply_helper_count(710, cx)), 2, "the Manager has two helpers that hold a Thread");
    assert_eq!(cx.update(|cx| opened.2.read(cx).reply_helper_count(701, cx)), 0, "a pane that is no Manager has none");
    open_for_helpers(cx, &opened, 710);
    let sheet = seen(cx, &opened);
    assert_eq!(rows_of(&sheet).iter().map(|(label, ..)| *label).collect::<Vec<_>>(), ["alpha", "beta"], "its two helpers, and neither the Manager nor the Thread that is no helper of it");
    write(cx, &opened, WORDS);
    send(cx, &opened);
    assert_eq!(said(), [("s-alpha".to_string(), WORDS.to_string()), ("s-beta".to_string(), WORDS.to_string())]);
}

#[gpui_kit::test]
fn opening_the_sheet_touches_no_draft_queue_or_selection_of_any_thread_and_leaving_it_changes_nothing(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let opened = open(cx, &[alpha(), beta()]);
    let drafts = |cx: &mut TestAppContext| -> Vec<(String, usize, usize)> {
        cx.update(|cx| {
            [701, 702]
                .iter()
                .map(|pane| {
                    let chat = opened.2.read(cx).panes[pane].chat.clone().expect("a Thread");
                    let view = chat.read(cx);
                    (view.draft(cx), view.attached().len(), view.held_words().len())
                })
                .collect()
        })
    };
    let own = crate::testkit::scratch::dir("reply-sheet-drafts").join("own.txt");
    std::fs::write(&own, "the Thread's own file").unwrap();
    opened.1.update(cx, |_, window, cx| {
        for pane in [701, 702] {
            let chat = opened.2.read(cx).panes[&pane].chat.clone().expect("a Thread");
            chat.update(cx, |view, cx| {
                view.composer.update(cx, |input, cx| input.set_value(format!("draft of {pane}"), window, cx));
                view.attach(std::slice::from_ref(&own), cx);
            });
        }
    })
    .expect("the window is open");
    let before = drafts(cx);
    open_for_tabs(cx, &opened, &[701, 702]);
    write(cx, &opened, WORDS);
    assert_eq!(drafts(cx), before, "the words of the sheet are nobody's draft");
    key(cx, &opened, "escape");
    assert!(is_shut(cx, &opened), "Escape leaves the sheet");
    assert_eq!(drafts(cx), before, "and leaves every field as it was");
    assert!(said().is_empty(), "nothing was told to any agent: {:?}", said());
}

#[gpui_kit::test]
fn words_that_are_no_reply_are_not_sent_and_say_why_in_the_sheet(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let opened = open(cx, &[alpha(), beta()]);
    open_for_tabs(cx, &opened, &[701, 702]);
    send(cx, &opened);
    assert_eq!(seen(cx, &opened).phase, Phase::Writing, "nothing is written yet: nothing is sent");
    assert!(seen(cx, &opened).note.is_some());
    write(cx, &opened, "/compact");
    send(cx, &opened);
    let sheet = seen(cx, &opened);
    assert_eq!(sheet.phase, Phase::Writing, "a command of the agent's own screen is no reply");
    assert!(sheet.note.is_some());
    assert!(said().is_empty(), "{:?}", said());
}

#[gpui_kit::test]
fn the_keys_walk_the_sheet_tick_and_untick_and_send(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let opened = open(cx, &[alpha(), beta()]);
    open_for_tabs(cx, &opened, &[701, 702]);
    write(cx, &opened, WORDS);
    // Tab goes from the words to `Add files`, then to the rows.
    key(cx, &opened, "tab");
    key(cx, &opened, "tab");
    assert_eq!(cx.update(|cx| opened.2.read(cx).reply_stop_for_test()), Some(super::reply_sheet::Stop::Row(0)));
    key(cx, &opened, "space");
    assert!(!seen(cx, &opened).rows[0].1, "the space bar leaves the Thread under the keyboard out");
    key(cx, &opened, "down");
    key(cx, &opened, "space");
    assert!(!seen(cx, &opened).rows[1].1);
    key(cx, &opened, "space");
    assert!(seen(cx, &opened).rows[1].1, "and ticks it again");
    // Tab on from the last row to the buttons: Cancel, then Send.
    key(cx, &opened, "tab");
    key(cx, &opened, "tab");
    assert_eq!(cx.update(|cx| opened.2.read(cx).reply_stop_for_test()), Some(super::reply_sheet::Stop::Go));
    key(cx, &opened, "enter");
    assert_eq!(said(), [("s-beta".to_string(), WORDS.to_string())], "Return on the button sent the reply to the one Thread that was ticked");
    assert_eq!(seen(cx, &opened).phase, Phase::Sent);
}

#[gpui_kit::test]
fn a_file_goes_with_the_reply_to_every_thread_as_it_was_added_and_a_file_that_is_no_file_is_not_added(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let dir = crate::testkit::scratch::dir("reply-sheet-files");
    let path = dir.join("notes.txt");
    std::fs::write(&path, "the notes").unwrap();
    let opened = open(cx, &[alpha(), beta()]);
    open_for_tabs(cx, &opened, &[701, 702]);
    opened.2.update(cx, |ws, cx| ws.reply_add_for_test(&[path.clone(), dir.clone()], cx));
    let sheet = seen(cx, &opened);
    assert_eq!(sheet.files, ["notes.txt"], "the folder is not a file and says so, and the file is added once");
    assert!(sheet.note.is_some(), "{:?}", sheet.note);
    opened.2.update(cx, |ws, cx| ws.reply_add_for_test(std::slice::from_ref(&path), cx));
    assert_eq!(seen(cx, &opened).files.len(), 1, "a file added twice is one file");
    write(cx, &opened, WORDS);
    send(cx, &opened);
    let files: Vec<Vec<String>> = ChatView::said_by_threads()
        .into_iter()
        .filter_map(|(_, input)| match input {
            Input::Say { files, .. } => Some(files),
            _ => None,
        })
        .collect();
    assert_eq!(files, vec![vec![path.to_string_lossy().into_owned()]; 2], "each Thread gets the file that the sheet holds");
}

#[gpui_kit::test]
fn a_picker_belongs_to_one_reply_and_only_the_remaining_threads_get_its_file_once(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let dir = crate::testkit::scratch::dir("reply-sheet-late-picker");
    let old = dir.join("private.txt");
    let file = dir.join("notes.txt");
    std::fs::write(&old, "for the first group only").unwrap();
    std::fs::write(&file, "the notes").unwrap();
    let opened = open(cx, &[alpha(), beta(), gamma()]);
    open_for_tabs(cx, &opened, &[701, 702]);
    key(cx, &opened, "tab");
    key(cx, &opened, "space");
    assert!(cx.did_prompt_for_paths());
    key(cx, &opened, "escape");
    open_for_tabs(cx, &opened, &[701, 702, 703]);
    write(cx, &opened, WORDS);
    cx.simulate_path_prompt_response(|_| Some(vec![old]));
    cx.run_until_parked();
    assert!(seen(cx, &opened).files.is_empty(), "the next group must not inherit the previous file");

    key(cx, &opened, "tab");
    key(cx, &opened, "space");
    assert!(cx.did_prompt_for_paths());
    let at = cx.update(|cx| opened.2.read(cx).tabs.iter().position(|tab| opened.2.read(cx).float.holds(tab, 703))).unwrap();
    opened.1.update(cx, |_, window, cx| opened.2.update(cx, |ws, cx| ws.close_tab_at(at, window, cx))).unwrap();
    cx.simulate_path_prompt_response(|_| Some(vec![file.clone()]));
    cx.run_until_parked();
    assert_eq!(seen(cx, &opened).files, ["notes.txt"]);
    send(cx, &opened);
    line_says(cx, &opened, 701, Outcome::Heard);
    line_says(cx, &opened, 702, Outcome::Heard);
    assert_eq!(seen(cx, &opened).rows[2].3, Delivery::Refused(Why::Block(Block::Gone)));
    press_again(cx, &opened);
    assert_eq!(said(), [("s-alpha".to_string(), WORDS.to_string()), ("s-beta".to_string(), WORDS.to_string())]);
    let files: Vec<_> = ChatView::said_by_threads()
        .into_iter()
        .filter_map(|(_, input)| match input {
            Input::Say { files, .. } => Some(files),
            _ => None,
        })
        .collect();
    assert_eq!(files, vec![vec![file.to_string_lossy().into_owned()]; 2]);
}
