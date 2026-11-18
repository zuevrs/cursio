//! One press for every Thread that a restart cut (`continue_all.rs`, b2414): after an update with five Threads at work the strip of each said `Continue where it stopped`, and it
//! was five presses. Where two or more Threads stand cut, the strip of each has a second button with the count, and the palette lists a row for them; a press tells each Thread what
//! the press of its own strip tells it, the Thread of the lowest pane first and two seconds after the one before, and nothing is ever told by itself. A Thread that was
//! gone on in by hand is not told again and costs no wait, one that no restart cut is not in the group, and one Thread alone has its own strip only. A real window of GPUI's
//! test platform; the Threads are stand-in panes whose program told what an agent tells after it went back to its session (nothing real is started), and the two seconds are
//! the executor's clock, moved by the test.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{self, click_at, spots};
use super::*;
use crate::chat::{Event, Input};
use crate::chat_ui::ChatView;
use crate::chat_ui::continue_where::press_words;
use crate::palette::Choice;
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};
use std::time::Duration;

type Opened = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

const CODEX: &str = "Codex";

/// The conversation of the Thread of `pane`: what its words are told under.
fn session_of(pane: PaneId) -> String {
    format!("cut-test-{pane}")
}

/// What an agent tells that went back to its session after a restart: its rows, the last turn of which has no footer, and that it is done going back.
fn back(pane: PaneId, who: &str) -> Vec<Event> {
    vec![
        Event::Reset,
        Event::Hello { who: who.into(), cwd: format!("/w/cut/{pane}"), ready: true, session: Some(session_of(pane)) },
        Event::User { text: "fix the build".into(), queued: false, files: Vec::new() },
        Event::Said { text: "I am reading the build".into(), fresh: true },
        Event::Resumed { loaded: true, told: 2 },
    ]
}

/// A window with a tab for each of the Threads `panes`, the first in front, each told what an agent tells after a restart. None of them is offered a go on yet.
fn window_of(cx: &mut TestAppContext, panes: &[PaneId]) -> Opened {
    let in_window = panes.to_vec();
    let opened = popover_kit::window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        for pane in &in_window {
            tab_of(&mut ws, &[*pane], "thread", window, cx);
        }
        ws.active = 0;
        ws
    });
    for pane in panes {
        hear(cx, &opened, *pane, back(*pane, CODEX));
    }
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

/// The restart cut the turn of the Thread of `pane`: the offer as the carry-on sets it on a pane that it brought back.
fn cut(cx: &mut TestAppContext, opened: &Opened, pane: PaneId) {
    let terminal = cx.update(|cx| opened.2.read(cx).panes[&pane].terminal.clone());
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.continue_offer = true;
            terminal.restart_cut = true;
            cx.notify();
        })
    });
    cx.run_until_parked();
}

/// The person goes on in the Thread of `pane` by hand: a message of their own, which the agent begins to answer. The Thread is not offered a go on any more.
fn goes_on_by_hand(cx: &mut TestAppContext, opened: &Opened, pane: PaneId) {
    hear(
        cx,
        opened,
        pane,
        vec![Event::User { text: "never mind, do this".into(), queued: false, files: Vec::new() }, Event::Working { doing: Some("thinking".into()), secs: 0 }],
    );
}

/// The conversations that were told the words of going on since the test began, in order.
fn went_on() -> Vec<String> {
    let words = press_words(CODEX);
    ChatView::said_by_threads()
        .into_iter()
        .filter_map(|(session, said)| match said {
            Input::Say { text, .. } if text == words => session,
            _ => None,
        })
        .collect()
}

/// The clock of the executor moves on by `by`, and what was waiting for it runs.
fn pass(cx: &mut TestAppContext, by: Duration) {
    cx.executor().advance_clock(by);
    cx.run_until_parked();
}

/// The title of the palette's row of the command now, if it is offered.
fn offered(cx: &mut TestAppContext, opened: &Opened) -> Option<String> {
    cx.update(|cx| opened.2.read(cx).palette_entries(cx).into_iter().find(|entry| entry.choice == Choice::Command(Command::ContinueAllCut)).map(|entry| entry.title))
}

fn sessions(panes: &[PaneId]) -> Vec<String> {
    panes.iter().map(|pane| session_of(*pane)).collect()
}

/// The centre of a box that a probe drew.
fn middle(at: [f32; 4]) -> (f32, f32) {
    (at[0] + at[2] / 2.0, at[1] + at[3] / 2.0)
}

#[gpui_kit::test]
fn the_strip_of_a_cut_thread_has_a_second_button_and_the_palette_a_row_only_while_two_or_more_stand_cut(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let opened = window_of(cx, &[701, 702, 703]);
    let before = spots(cx, opened.1, "chat-continue");
    assert!(before.is_empty(), "a Thread that nothing cut has nothing over its field: {before:?}");

    // One Thread alone has its own strip and its own press, and no more.
    cut(cx, &opened, 701);
    let alone = spots(cx, opened.1, "chat-continue");
    assert!(alone.contains_key("chat-continue"), "the Thread that a restart cut offers its strip: {alone:?}");
    assert!(!alone.contains_key("chat-continue-all"), "one Thread alone has no `Continue all`: {alone:?}");
    assert_eq!(offered(cx, &opened), None, "and the palette lists no row for one");

    // A second Thread that the restart cut: the strip of the one in front says how many, beside its own button, and the palette lists the row.
    cut(cx, &opened, 702);
    let two = spots(cx, opened.1, "chat-continue");
    let (strip, own, all) = (two["chat-continue-strip"], two["chat-continue"], two["chat-continue-all"]);
    assert!(all[0] >= own[0] + own[2] - 0.5, "`Continue all` stands after the button of the Thread's own press: {own:?} {all:?}");
    assert!(all[0] + all[2] <= strip[0] + strip[2] + 0.5, "and inside the strip: {all:?} {strip:?}");
    assert_eq!(offered(cx, &opened).as_deref(), Some("Continue all Threads that a restart cut"));
    assert_eq!(cx.update(|cx| opened.2.read(cx).cut_by_restart(cx)), [701, 702], "the Threads of the group, the lowest pane first");

    // A Thread that the person went on in by hand is out of the group again, and the one left stands alone.
    goes_on_by_hand(cx, &opened, 702);
    let left = spots(cx, opened.1, "chat-continue");
    assert!(left.contains_key("chat-continue") && !left.contains_key("chat-continue-all"), "one is left: its own press, no more: {left:?}");
    assert_eq!(offered(cx, &opened), None);
    assert!(went_on().is_empty(), "nothing was told by itself at any step: {:?}", went_on());
}

#[gpui_kit::test]
fn the_press_of_the_second_button_tells_each_cut_thread_in_the_order_of_the_panes_two_seconds_apart_and_never_twice(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let opened = window_of(cx, &[701, 702, 703, 704]);
    // 703 was cut first and 701 last: the order of the press is the panes', not the order that they were cut in. 704 is a Thread that no restart cut.
    cut(cx, &opened, 703);
    cut(cx, &opened, 702);
    cut(cx, &opened, 701);
    assert!(went_on().is_empty(), "the offer waits for a press: nothing is told yet");

    let strip = spots(cx, opened.1, "chat-continue");
    let (x, y) = middle(strip["chat-continue-all"]);
    click_at(cx, opened.1, x, y);
    assert_eq!(went_on(), sessions(&[701]), "the first goes at once: {:?}", went_on());
    pass(cx, Duration::from_millis(1900));
    assert_eq!(went_on(), sessions(&[701]), "the next waits its two seconds");
    // A second press while the rest of the first is awaited tells nobody twice.
    cx.update(|cx| opened.2.update(cx, |ws, cx| ws.continue_all_cut(cx)));
    cx.run_until_parked();
    assert_eq!(went_on(), sessions(&[701]), "a press while the rest is awaited leaves them to the run that has them: {:?}", went_on());
    pass(cx, Duration::from_millis(100));
    assert_eq!(went_on(), sessions(&[701, 702]), "two seconds after the first: the second");
    pass(cx, Duration::from_millis(1900));
    assert_eq!(went_on(), sessions(&[701, 702]), "and the third waits its own two seconds");
    pass(cx, Duration::from_millis(100));
    assert_eq!(went_on(), sessions(&[701, 702, 703]), "in the order of the panes, each once: {:?}", went_on());
    pass(cx, Duration::from_secs(30));
    assert_eq!(went_on(), sessions(&[701, 702, 703]), "and nobody after that, nor the Thread that no restart cut: {:?}", went_on());
    // Each was told as the press of its own strip tells it: the offer went with the words, so no strip is left.
    assert!(spots(cx, opened.1, "chat-continue").is_empty(), "the strip of the Thread in front went with its words");
    assert_eq!(offered(cx, &opened), None, "and so did the row of the palette");
}

#[gpui_kit::test]
fn a_thread_that_was_gone_on_in_by_hand_while_the_rest_was_awaited_is_skipped_and_costs_no_wait(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let opened = window_of(cx, &[701, 702, 703]);
    cut(cx, &opened, 701);
    cut(cx, &opened, 702);
    cut(cx, &opened, 703);
    cx.update(|cx| opened.2.update(cx, |ws, cx| ws.continue_all_cut(cx)));
    cx.run_until_parked();
    assert_eq!(went_on(), sessions(&[701]));
    // The person goes on by hand in the second while its turn is awaited: it has had its two seconds, and the third does not wait for them again.
    goes_on_by_hand(cx, &opened, 702);
    pass(cx, Duration::from_millis(2100));
    assert_eq!(went_on(), sessions(&[701, 703]), "the second is skipped and the third goes with the same wait: {:?}", went_on());
    pass(cx, Duration::from_secs(30));
    assert_eq!(went_on(), sessions(&[701, 703]), "and nobody is told twice, nor the one that was gone on in by hand");
}

#[gpui_kit::test]
fn the_command_of_the_palette_says_so_where_no_thread_stands_cut_and_tells_nothing(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let opened = window_of(cx, &[701, 702]);
    // Not listed with none cut; run by a key or a script all the same, it says that nothing waits.
    assert_eq!(offered(cx, &opened), None);
    opened.1.update(cx, |_, window, cx| opened.2.update(cx, |ws, cx| ws.run_command(Command::ContinueAllCut, window, cx))).expect("the window is open");
    cx.run_until_parked();
    assert!(went_on().is_empty(), "no Thread was told anything: {:?}", went_on());
    let said = cx.update(|cx| opened.2.read(cx).notice_text_for_test());
    assert_eq!(said.as_deref(), Some("No Thread is waiting to go on after the restart"), "the window says that none waits");
}
