//! One word to continue them all (`continue_all.rs`, `build230`, item 4): when two or more Threads were stopped by the same limit and it has reset, the banner of
//! each says how many (`Continue all 3`), and a press, or the palette's `Continue all stopped Threads`, tells each Thread `continue` as its own button would, once, in
//! the order the Threads were stopped, two seconds apart; a Thread that went on by hand is skipped, another agent's Thread is not in the group, and a Thread whose limit
//! has not reset is not told early. A real window of GPUI's test platform; the Threads are stand-in panes whose program told what an agent tells (nothing real is started
//! and nothing is posted to the system), the time is handed to the window's look as an argument, and the two seconds are the executor's clock, moved by the test.

use super::door_tests::{quiet_workspace, tab_of};
use super::notify_actions::Declined;
use super::popover_kit;
use super::*;
use crate::chat::{Event, How, Input};
use crate::chat_ui::ChatView;
use crate::palette::Choice;
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

type Opened = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// A moment, the one at which the window reads the first stop, and the one at which the limit of the first Thread resets (two hours after it was read).
const NOW: i64 = 1_790_000_000;
const STOPPED: i64 = NOW + 10;
const RESET: i64 = STOPPED + 7200;
const CLAUDE: &str = "Claude Code";
const CODEX: &str = "Codex";

/// The end of a turn that ran into a limit that resets at `at`, in the words that name the moment.
fn limit_at(at: i64) -> String {
    format!("it failed: usage limit reached|{at}")
}

/// The conversation of the Thread of `pane`: the banner of its reset says it, and so does the press.
fn session_of(pane: PaneId) -> String {
    format!("all-test-{pane}")
}

/// Nobody is in the window while a test runs (a banner is told only then), and the process's flag is given back when the test ends, also when an assertion fails.
struct Away;

impl Away {
    fn new() -> Away {
        crate::notify::pretend_active(Some(false));
        Away
    }
}

impl Drop for Away {
    fn drop(&mut self) {
        crate::notify::pretend_active(None);
    }
}

/// What the program of a Thread tells when it is up and has been asked to run the tests.
fn told(pane: PaneId, who: &str) -> Vec<Event> {
    vec![
        Event::Reset,
        Event::Hello { who: who.into(), cwd: format!("/w/all/{pane}"), ready: true, session: Some(session_of(pane)) },
        Event::User { text: "run the tests".into(), queued: false, files: Vec::new() },
        Event::Working { doing: Some("thinking".into()), secs: 0 },
    ]
}

fn ends_well() -> Vec<Event> {
    vec![Event::Done { how: How::Fine, words: "done".into(), secs: 5 }]
}

fn stops(words: &str) -> Vec<Event> {
    vec![Event::User { text: "go on".into(), queued: false, files: Vec::new() }, Event::Done { how: How::Failed, words: words.into(), secs: 4 }]
}

/// A window of a shell in front and a tab for each Thread `(pane, agent)`, each told what an agent tells and then that its turn ended well.
fn window_of(cx: &mut TestAppContext, threads: &[(PaneId, &'static str)]) -> Opened {
    let in_window = threads.to_vec();
    let opened = popover_kit::window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[600], "shell", window, cx);
        for (pane, _) in &in_window {
            tab_of(&mut ws, &[*pane], "thread", window, cx);
        }
        ws.active = 0;
        ws
    });
    for (pane, who) in threads {
        hear(cx, &opened, *pane, told(*pane, who));
        hear(cx, &opened, *pane, ends_well());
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

/// The window looks at its Threads at the time `now`, as its tick does.
fn look(cx: &mut TestAppContext, (_, handle, ws): &Opened, now: i64) {
    handle.update(cx, |_, window, cx| ws.update(cx, |ws, cx| ws.look_at_limits_at(now, window, cx))).expect("the window is open");
    cx.run_until_parked();
}

/// Two looks with nothing new between them: what the Threads hold is read, and then they are known to be at rest.
fn settle(cx: &mut TestAppContext, opened: &Opened) {
    look(cx, opened, NOW);
    look(cx, opened, NOW + 1);
}

/// The Thread of `pane` runs into a limit that resets at `resets_at`, and the window reads it at `now`.
fn runs_into(cx: &mut TestAppContext, opened: &Opened, pane: PaneId, resets_at: i64, now: i64) {
    hear(cx, opened, pane, stops(&limit_at(resets_at)));
    look(cx, opened, now);
}

/// The person goes on in the Thread of `pane` by hand: a message of their own, which the agent begins to answer.
fn goes_on_by_hand(cx: &mut TestAppContext, opened: &Opened, pane: PaneId) {
    hear(
        cx,
        opened,
        pane,
        vec![Event::User { text: "never mind, do this".into(), queued: false, files: Vec::new() }, Event::Working { doing: Some("thinking".into()), secs: 0 }],
    );
}

type Told = Rc<RefCell<Vec<(PaneId, usize)>>>;

/// What the window told the shell of limits that reset: the pane, and how many Threads stood stopped with it (what the banner's second button says).
fn listen(cx: &mut TestAppContext, opened: &Opened) -> (Told, gpui_kit::Subscription) {
    let told: Told = Rc::new(RefCell::new(Vec::new()));
    let log = told.clone();
    let subscription = cx.update(|cx| {
        cx.subscribe(&opened.2, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::LimitReset { note, all, .. } = event {
                log.borrow_mut().push((note.pane, *all));
            }
        })
    });
    (told, subscription)
}

/// The conversations that were told `continue` since the test began, in order.
fn continued() -> Vec<String> {
    ChatView::said_by_threads()
        .into_iter()
        .filter_map(|(session, said)| match said {
            Input::Say { text, .. } if text == "continue" => session,
            _ => None,
        })
        .collect()
}

/// `Continue all` pressed on the banner of the Thread of `pane`, as the shell passes it on.
fn press_all(cx: &mut TestAppContext, opened: &Opened, pane: PaneId) -> Result<(), Declined> {
    let outcome = opened.2.update(cx, |ws, cx| ws.continue_all_from_banner(pane, &session_of(pane), cx));
    cx.run_until_parked();
    outcome
}

/// The clock of the executor moves on by `by`, and what was waiting for it runs.
fn pass(cx: &mut TestAppContext, by: Duration) {
    cx.executor().advance_clock(by);
    cx.run_until_parked();
}

/// The line of the window now, if it says one.
fn notice(cx: &mut TestAppContext, opened: &Opened) -> Option<String> {
    cx.update(|cx| opened.2.read(cx).notice_text_for_test())
}

/// The title of the palette's row of the command now, if it is offered.
fn offered(cx: &mut TestAppContext, opened: &Opened) -> Option<String> {
    cx.update(|cx| {
        opened.2.read(cx).palette_entries(cx).into_iter().find(|entry| entry.choice == Choice::Command(Command::ContinueAllStopped)).map(|entry| entry.title)
    })
}

fn sessions(panes: &[PaneId]) -> Vec<String> {
    panes.iter().map(|pane| session_of(*pane)).collect()
}

#[gpui_kit::test]
fn the_banner_of_each_of_three_threads_that_one_limit_stopped_says_three_and_the_press_tells_them_in_the_order_they_stopped_two_seconds_apart(cx: &mut TestAppContext) {
    let _away = Away::new();
    let _link = crate::terminal::pretend_link_up();
    // Three Threads of Claude Code, another agent's, and one whose limit is a window of its own that is far from resetting.
    let opened = window_of(cx, &[(601, CLAUDE), (602, CLAUDE), (603, CLAUDE), (604, CODEX), (605, CLAUDE)]);
    let (told, _listening) = listen(cx, &opened);
    settle(cx, &opened);
    // They stopped in the order 603, 601, 602 (and 604 and 605 after them), and their limits reset in another order: the order of the press is the stops'.
    runs_into(cx, &opened, 603, RESET + 30, STOPPED);
    runs_into(cx, &opened, 601, RESET, STOPPED + 1);
    runs_into(cx, &opened, 602, RESET + 10, STOPPED + 2);
    runs_into(cx, &opened, 604, RESET + 5, STOPPED + 3);
    runs_into(cx, &opened, 605, RESET + 5000, STOPPED + 4);
    assert!(told.borrow().is_empty(), "no limit has reset yet, so nothing is told");

    look(cx, &opened, RESET + 30);
    let mut banners = told.borrow().clone();
    banners.sort();
    assert_eq!(
        banners,
        [(601, 3), (602, 3), (603, 3), (604, 1)],
        "each of the three Threads says three, whatever order it was told in; the other agent's stands alone; the one whose limit holds is not told of"
    );

    // The press is on the banner of 602, and it is the Thread that stopped first that is told, at once.
    ChatView::forget_told();
    assert_eq!(press_all(cx, &opened, 602), Ok(()));
    assert_eq!(continued(), sessions(&[603]), "the Thread that stopped first is told at once, and no other");
    pass(cx, Duration::from_millis(1900));
    assert_eq!(continued(), sessions(&[603]), "the next waits for its two seconds");
    pass(cx, Duration::from_millis(100));
    assert_eq!(continued(), sessions(&[603, 601]), "two seconds after the one before");
    pass(cx, Duration::from_millis(1900));
    assert_eq!(continued().len(), 2, "and the third waits for its own");
    pass(cx, Duration::from_millis(100));
    assert_eq!(continued(), sessions(&[603, 601, 602]), "in the order the Threads stopped, which is not the order of their panes or of their resets");
    pass(cx, Duration::from_secs(30));
    assert_eq!(continued().len(), 3, "once each: the other agent's Thread and the one whose limit holds were never told");
    assert_eq!(notice(cx, &opened), None, "and the window has nothing to say");
}

#[gpui_kit::test]
fn a_thread_that_the_person_went_on_in_by_hand_is_skipped_before_the_press_and_while_it_runs_and_nothing_waits_on_its_account(cx: &mut TestAppContext) {
    let _away = Away::new();
    let _link = crate::terminal::pretend_link_up();
    let opened = window_of(cx, &[(611, CLAUDE), (612, CLAUDE), (613, CLAUDE), (614, CLAUDE)]);
    let (told, _listening) = listen(cx, &opened);
    settle(cx, &opened);
    for (n, pane) in [611, 612, 613, 614].into_iter().enumerate() {
        runs_into(cx, &opened, pane, RESET + n as i64, STOPPED + n as i64);
    }
    look(cx, &opened, RESET + 10);
    assert!(told.borrow().iter().all(|(_, all)| *all == 4), "four Threads stand stopped: {:?}", told.borrow());

    // 611 stopped first and the person has gone on in it already: it is no part of the press, and it is not waited for.
    goes_on_by_hand(cx, &opened, 611);
    ChatView::forget_told();
    assert_eq!(press_all(cx, &opened, 614), Ok(()));
    assert_eq!(continued(), sessions(&[612]), "the first that still stands is told at once");
    // The person goes on in 613 while 612 has been told and before its turn comes.
    goes_on_by_hand(cx, &opened, 613);
    pass(cx, Duration::from_millis(100));
    assert_eq!(continued(), sessions(&[612]), "nothing before the two seconds that follow the word to 612");
    pass(cx, Duration::from_millis(1900));
    assert_eq!(continued(), sessions(&[612, 614]), "613 went on by hand: it is skipped, and 614 is told two seconds after 612 and not four");
    pass(cx, Duration::from_secs(30));
    assert_eq!(continued().len(), 2, "no Thread was told twice, and the two that went on by hand were never told");
}

#[gpui_kit::test]
fn a_second_press_while_the_first_has_threads_still_to_tell_tells_none_of_them_twice(cx: &mut TestAppContext) {
    let _away = Away::new();
    let _link = crate::terminal::pretend_link_up();
    let opened = window_of(cx, &[(621, CLAUDE), (622, CLAUDE), (623, CLAUDE)]);
    settle(cx, &opened);
    for (n, pane) in [621, 622, 623].into_iter().enumerate() {
        runs_into(cx, &opened, pane, RESET + n as i64, STOPPED + n as i64);
    }
    look(cx, &opened, RESET + 10);
    ChatView::forget_told();
    assert_eq!(press_all(cx, &opened, 621), Ok(()));
    assert_eq!(continued(), sessions(&[621]));
    // The Thread that was told begins its turn, as the agent does; the other two are still to be told.
    goes_on_by_hand(cx, &opened, 621);
    assert_eq!(press_all(cx, &opened, 623), Err(Declined::Going), "a run is on, and 622 and 623 are what it has still to tell");
    assert_eq!(notice(cx, &opened).as_deref(), Some("Already going on"));
    assert_eq!(continued(), sessions(&[621]), "the second press told nobody");
    pass(cx, Duration::from_secs(2));
    pass(cx, Duration::from_secs(2));
    assert_eq!(continued(), sessions(&[621, 622, 623]), "the first run went on to the end, once for each");
    // Once it is over a press is a press again, and a Thread that stands is told: here none does.
    assert_eq!(press_all(cx, &opened, 623), Ok(()), "the Threads that were told but have not begun their turn (the stand-in program does not) stand at their limit still");
    assert_eq!(continued().len(), 4, "so a person who presses again tells them again, and the first of them goes at once");
    assert_eq!(continued()[3], session_of(622));
    pass(cx, Duration::from_secs(30));
    assert_eq!(continued().len(), 5);
}

#[gpui_kit::test]
fn a_banner_whose_threads_are_all_gone_on_says_so_and_a_word_that_cannot_go_ends_the_run_and_says_why(cx: &mut TestAppContext) {
    let _away = Away::new();
    let opened = window_of(cx, &[(631, CLAUDE), (632, CLAUDE)]);
    let (told, _listening) = listen(cx, &opened);
    settle(cx, &opened);
    runs_into(cx, &opened, 631, RESET, STOPPED);
    runs_into(cx, &opened, 632, RESET + 1, STOPPED + 1);
    look(cx, &opened, RESET + 5);
    assert_eq!(told.borrow().len(), 2);

    // The link to the session server is down: no word goes, the first that fails ends it and the window says why; none is asked a second time.
    ChatView::forget_told();
    assert_eq!(press_all(cx, &opened, 632), Err(Declined::NotSent("Not sent: reconnecting")));
    assert_eq!(notice(cx, &opened).as_deref(), Some("Not sent: reconnecting"));
    assert_eq!(continued(), sessions(&[631]), "only the first was offered the word");
    pass(cx, Duration::from_secs(30));
    assert_eq!(continued(), sessions(&[631]), "and the second was never asked: the run ended at the first");

    // Both are gone on by hand: there is nothing to tell, and the window says that the Thread has gone on.
    goes_on_by_hand(cx, &opened, 631);
    goes_on_by_hand(cx, &opened, 632);
    assert_eq!(press_all(cx, &opened, 632), Err(Declined::Moved));
    assert_eq!(notice(cx, &opened).as_deref(), Some("That Thread has gone on since"));
    // A pane that is gone has nothing to say it to, and says nothing.
    assert_eq!(press_all(cx, &opened, 699), Err(Declined::Gone));
}

#[gpui_kit::test]
fn the_palette_lists_continue_all_stopped_threads_from_two_threads_on_and_it_goes_through_every_agents_in_the_order_they_stopped(cx: &mut TestAppContext) {
    let _away = Away::new();
    let _link = crate::terminal::pretend_link_up();
    let opened = window_of(cx, &[(641, CLAUDE), (642, CODEX), (643, CLAUDE)]);
    settle(cx, &opened);
    assert_eq!(offered(cx, &opened), None, "no Thread has stopped");
    // Two agents' limits and a third that is hours away from both: the palette's command is for every Thread that a limit stopped, whatever its agent.
    runs_into(cx, &opened, 642, RESET, STOPPED);
    runs_into(cx, &opened, 641, RESET + 3000, STOPPED + 1);
    runs_into(cx, &opened, 643, RESET + 50_000, STOPPED + 2);
    assert_eq!(offered(cx, &opened), None, "no limit has reset yet, so nothing is stopped by one that has");
    look(cx, &opened, RESET);
    assert_eq!(offered(cx, &opened), None, "one Thread alone has its own banner and its Retry");
    look(cx, &opened, RESET + 3000);
    assert_eq!(offered(cx, &opened).as_deref(), Some("Continue all stopped Threads"), "two have come, of two agents, and that is enough");
    look(cx, &opened, RESET + 50_000);
    assert_eq!(offered(cx, &opened).as_deref(), Some("Continue all stopped Threads"), "and with the third, a limit of its own, it is for all three");

    ChatView::forget_told();
    let handle = opened.1;
    handle.update(cx, |_, window, cx| opened.2.update(cx, |ws, cx| ws.run_command(Command::ContinueAllStopped, window, cx))).expect("the window is open");
    cx.run_until_parked();
    assert_eq!(continued(), sessions(&[642]), "the Thread that stopped first, at once");
    pass(cx, Duration::from_secs(2));
    assert_eq!(continued(), sessions(&[642, 641]));
    pass(cx, Duration::from_secs(2));
    assert_eq!(continued(), sessions(&[642, 641, 643]), "every agent's, two seconds apart, in the order they stopped");
    // Once the Threads have begun their turns nothing is stopped, and the row is gone.
    for pane in [641, 642, 643] {
        goes_on_by_hand(cx, &opened, pane);
    }
    assert_eq!(offered(cx, &opened), None);
}

#[gpui_kit::test]
fn threads_of_one_agent_whose_limits_reset_hours_apart_are_not_one_limit_and_a_thread_that_came_alone_has_no_second_button(cx: &mut TestAppContext) {
    let _away = Away::new();
    let _link = crate::terminal::pretend_link_up();
    let opened = window_of(cx, &[(651, CLAUDE), (652, CLAUDE)]);
    let (told, _listening) = listen(cx, &opened);
    settle(cx, &opened);
    runs_into(cx, &opened, 651, RESET, STOPPED);
    runs_into(cx, &opened, 652, RESET + 3 * 3600, STOPPED + 1);
    look(cx, &opened, RESET);
    look(cx, &opened, RESET + 3 * 3600);
    let mut banners = told.borrow().clone();
    banners.sort();
    assert_eq!(banners, [(651, 1), (652, 1)], "each stands alone: three hours is another window of the agent, though 651 stands there still when 652 comes");
    // The press on the second banner is for its own limit: 651 is not told by it.
    ChatView::forget_told();
    assert_eq!(press_all(cx, &opened, 652), Ok(()));
    pass(cx, Duration::from_secs(30));
    assert_eq!(continued(), sessions(&[652]), "the limit of 651 was hours before: it is not the same limit, and it is not told by this press");
}
