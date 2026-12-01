//! The ask ahead of the press (`switch_ahead`, backlog b4250): a screen that has taken a line and has been quiet is asked which conversation it has before anybody presses `Show Thread`, so the press
//! finds the answer and goes back at once. Its stand-in agents are the slow ones of `testkit::slow_list` (shell scripts, so the file is for a Unix), and time is the stand-in's own: the
//! stand-in answers `session/list` after the seconds the test gives it, and a press that waited for it would take them.

use super::switch_ahead::{ahead_for_test, asks_out, lines_asked};
use super::switch_lookup_slow_tests::{FIRST, Ground, WRITTEN_AGO, open, open_beside, outcome, press};
use super::switch_unwritten_tests::{Scene, goes_back_to, with};
use super::*;
use crate::sessions::Product;
use crate::switch_timeline::{Carried, Why};
use crate::testkit::{slack_below, slow_list};
use gpui_kit::TestAppContext;
use std::path::{Path, PathBuf};
use std::time::Instant;

/// How long the screen has been quiet when the ask is made: older than the quiet that the ask waits for.
const QUIET_FOR: Duration = Duration::from_secs(10);
/// How long the agent takes to say its conversations: longer than a press may be made to wait.
const LATE: Duration = Duration::from_secs(4);

/// The conversation that the stand-in of `product` names.
fn named_by(product: Product) -> String {
    format!("{}-asked-ahead", product.key())
}

/// A ground whose stand-in names `named_by(product)` `late` after it is asked, and where the stand-in is.
fn ground(case: &str, product: Product, late: Duration) -> (Ground, PathBuf) {
    let mut program = PathBuf::new();
    let ground = Ground::new(case, product, |dir, root| {
        program = slow_list::answers_late(dir, root, late, &[(named_by(product).as_str(), WRITTEN_AGO)]);
        program.clone()
    });
    (ground, program)
}

/// The screen `pane` has been quiet for `QUIET_FOR`: a line was sent into it that long ago and nothing came back.
fn quiet(cx: &mut TestAppContext, scene: &Scene, pane: PaneId) {
    with(cx, scene.1, &scene.2, |ws, _, cx| ws.panes[&pane].terminal.update(cx, |terminal, _| terminal.age(QUIET_FOR)));
}

/// One look that asks ahead, as the window's look for quiet panes makes it.
fn look(cx: &mut TestAppContext, scene: &Scene) {
    with(cx, scene.1, &scene.2, |ws, _, cx| ws.ask_ahead_of_the_press(cx));
}

/// The press has ended and its card is gone, as it is a moment after the Thread draws: a pane that is held for a card is one that a press is on.
fn card_gone(cx: &mut TestAppContext, scene: &Scene, pane: PaneId) {
    with(cx, scene.1, &scene.2, |ws, _, _| {
        if let Some(pane) = ws.panes.get_mut(&pane) {
            pane.switching = None;
        }
    });
}

/// The mark that the stand-in leaves when it is asked is taken away, so that a second ask would leave it again.
fn forget_the_ask(program: &Path) {
    let mut mark = program.as_os_str().to_owned();
    mark.push(".asked");
    let _ = std::fs::remove_file(PathBuf::from(mark));
}

#[gpui_kit::test]
fn a_screen_that_was_quiet_after_its_line_is_asked_ahead_and_the_press_goes_back_to_the_conversation_at_once(cx: &mut TestAppContext) {
    let _ahead = ahead_for_test(true);
    let (ground, program) = ground("ahead", Product::Antigravity, LATE);
    let scene = open(cx, &[&ground]);
    quiet(cx, &scene, FIRST);
    look(cx, &scene);
    assert_eq!(asks_out(), 1, "the agent is asked, in the background");
    // The agent answers after its four seconds; nobody has pressed anything.
    cx.run_until_parked();
    assert!(slow_list::was_asked(&program), "the agent was asked ahead of the press");
    assert_eq!(asks_out(), 0, "the ask is over");
    forget_the_ask(&program);
    let began = Instant::now();
    let new = press(cx, &scene, FIRST);
    cx.run_until_parked();
    let took = began.elapsed();
    let ended = outcome(cx, &scene, new);
    assert_eq!(ended.session.as_deref(), Some(named_by(Product::Antigravity).as_str()), "the Thread is back in the conversation that the screen was in");
    assert!(!ended.anew && goes_back_to(&ended.command, &named_by(Product::Antigravity)), "it says nothing of a beginning, and it goes back: {}", ended.command);
    assert!(!slow_list::was_asked(&program), "the press did not ask the agent again: it found what was asked for ahead");
    assert!(took < slack_below(Duration::from_millis(300), LATE), "the press found the answer that was asked for ahead and did not wait for the agent: {took:?}");
    let carried = with(cx, scene.1, &scene.2, |_, _, _| Workspace::carry_of(new));
    assert_eq!(carried, Some((Carried::Yes, Why::Found)), "and the timeline says that it carried");
}

#[gpui_kit::test]
fn a_screen_that_is_younger_than_the_quiet_is_not_asked_and_its_press_still_waits_and_still_goes_back(cx: &mut TestAppContext) {
    let _ahead = ahead_for_test(true);
    let (ground, program) = ground("young", Product::Antigravity, LATE);
    let scene = open(cx, &[&ground]);
    look(cx, &scene);
    assert_eq!((asks_out(), lines_asked()), (0, 0), "a screen that has not been quiet is not asked");
    let began = Instant::now();
    let new = press(cx, &scene, FIRST);
    cx.run_until_parked();
    let took = began.elapsed();
    let ended = outcome(cx, &scene, new);
    assert!(slow_list::was_asked(&program), "the press asked the agent itself");
    assert_eq!(ended.session.as_deref(), Some(named_by(Product::Antigravity).as_str()), "and the Thread went back to what the agent named");
    assert!(took >= LATE, "the press waited for the agent's own time: {took:?}");
}

#[gpui_kit::test]
fn nobody_is_asked_ahead_while_a_press_is_on_its_way_and_the_screen_is_asked_when_it_is_over(cx: &mut TestAppContext) {
    let _ahead = ahead_for_test(true);
    let (pressed, _) = ground("pressed", Product::Antigravity, Duration::from_secs(1));
    let (other, program) = ground("other", Product::Grok, Duration::ZERO);
    let scene = open(cx, &[&pressed, &other]);
    quiet(cx, &scene, FIRST + 1);
    let new = press(cx, &scene, FIRST);
    look(cx, &scene);
    assert_eq!(asks_out(), 0, "a pane is held for the press, so nothing is asked ahead of another");
    assert!(!slow_list::was_asked(&program), "the other agent was not asked");
    cx.run_until_parked();
    assert!(outcome(cx, &scene, new).session.is_some(), "the press went through");
    // The press is over when the card of the pane that it made is gone.
    card_gone(cx, &scene, new);
    look(cx, &scene);
    cx.run_until_parked();
    assert!(slow_list::was_asked(&program), "once the press is over the other screen is asked");
}

#[gpui_kit::test]
fn a_screen_is_asked_once_for_each_line_and_a_folder_that_was_asked_within_the_minute_is_not_asked_again(cx: &mut TestAppContext) {
    let _ahead = ahead_for_test(true);
    let (ground, program) = ground("once", Product::Antigravity, Duration::ZERO);
    let scene = open(cx, &[&ground]);
    quiet(cx, &scene, FIRST);
    look(cx, &scene);
    look(cx, &scene);
    assert_eq!((asks_out(), lines_asked()), (1, 1), "the second look found the screen already asked for this line");
    cx.run_until_parked();
    // A new line into the screen, and quiet again: the folder was asked a moment ago, so it is not asked again before the minute is out.
    forget_the_ask(&program);
    with(cx, scene.1, &scene.2, |ws, _, cx| ws.panes[&FIRST].terminal.update(cx, |terminal, _| terminal.sent_for_test(Duration::ZERO)));
    look(cx, &scene);
    cx.run_until_parked();
    assert!(!slow_list::was_asked(&program), "an answer that is a moment old is not asked for again");
    assert_eq!(asks_out(), 0);
}

#[gpui_kit::test]
fn a_look_of_another_window_does_not_make_a_window_ask_again_for_a_line_that_it_asked_ahead_of(cx: &mut TestAppContext) {
    let _ahead = ahead_for_test(true);
    let (mine, program) = ground("beside", Product::Antigravity, Duration::ZERO);
    let (other, _) = ground("beside-other", Product::Grok, Duration::ZERO);
    let scene = open(cx, &[&mine]);
    let (beside, beside_ws) = open_beside(cx, &other, FIRST + 1);
    quiet(cx, &scene, FIRST);
    look(cx, &scene);
    cx.run_until_parked();
    assert!(slow_list::was_asked(&program), "the first window asked its screen ahead");
    // The second window looks, as each window does every second: its own screen is young, so it asks nobody, and the first window's screen is none of its panes.
    with(cx, beside, &beside_ws, |ws, _, cx| ws.ask_ahead_of_the_press(cx));
    assert_eq!(lines_asked(), 1, "what the first window asked is not forgotten by the look of a window that does not hold that screen");
    // A minute on, the folder is due again; the screen has taken no line since, so it is not asked for the line that it was asked for already.
    mine.minute_passed();
    forget_the_ask(&program);
    look(cx, &scene);
    cx.run_until_parked();
    assert!(!slow_list::was_asked(&program), "the screen was asked ahead of this line already, and the look of the other window did not make it new");
}

#[gpui_kit::test]
fn at_most_three_agents_are_asked_at_once_and_the_others_when_they_are_over(cx: &mut TestAppContext) {
    let _ahead = ahead_for_test(true);
    let products = [Product::Antigravity, Product::Grok, Product::Droid, Product::Devin, Product::Hermes];
    let made: Vec<(Ground, PathBuf)> = products.iter().map(|&product| ground("some", product, Duration::from_secs(1))).collect();
    let scene = open(cx, &made.iter().map(|(ground, _)| ground).collect::<Vec<_>>());
    for n in 0..products.len() {
        quiet(cx, &scene, FIRST + n as PaneId);
    }
    look(cx, &scene);
    assert_eq!(asks_out(), crate::asked::AT_ONCE, "no more than the number that may be asked together");
    cx.run_until_parked();
    look(cx, &scene);
    cx.run_until_parked();
    let done = made.iter().filter(|(_, program)| slow_list::was_asked(program)).count();
    assert_eq!(done, products.len(), "the ones that waited were asked when the first three were over");
}

#[gpui_kit::test]
fn a_screen_that_knows_its_conversation_and_two_screens_of_one_agent_in_one_folder_are_not_asked(cx: &mut TestAppContext) {
    let _ahead = ahead_for_test(true);
    // A screen that knows its conversation goes back to it by its id: nothing is asked.
    let (known, known_program) = ground("known", Product::Antigravity, Duration::ZERO);
    // Two screens of one agent in one folder cannot be told apart by what the agent lists.
    let (twin, twin_program) = ground("twin", Product::Grok, Duration::ZERO);
    let scene = open(cx, &[&known, &twin, &twin]);
    for n in 0..3 {
        quiet(cx, &scene, FIRST + n);
    }
    with(cx, scene.1, &scene.2, |ws, _, cx| ws.panes[&FIRST].terminal.update(cx, |terminal, _| terminal.resumes("antigravity-known".to_string())));
    look(cx, &scene);
    cx.run_until_parked();
    assert!(!slow_list::was_asked(&known_program), "a screen that knows its conversation is not asked");
    assert!(!slow_list::was_asked(&twin_program), "two screens of one agent in one folder are not asked");
    assert_eq!((asks_out(), lines_asked()), (0, 0));
}

#[gpui_kit::test]
fn an_agent_that_keeps_files_is_not_asked_ahead_because_its_press_is_read_from_them(cx: &mut TestAppContext) {
    let _ahead = ahead_for_test(true);
    let (claude, program) = ground("files", Product::Claude, Duration::ZERO);
    let scene = open(cx, &[&claude]);
    quiet(cx, &scene, FIRST);
    look(cx, &scene);
    cx.run_until_parked();
    assert!(!slow_list::was_asked(&program), "a screen of an agent that keeps files is not asked");
    assert_eq!((asks_out(), lines_asked()), (0, 0));
}

#[gpui_kit::test]
fn a_run_that_a_test_drives_asks_nobody_ahead_unless_the_test_says_so(cx: &mut TestAppContext) {
    let (grok, program) = ground("driven", Product::Grok, Duration::ZERO);
    let scene = open(cx, &[&grok]);
    quiet(cx, &scene, FIRST);
    look(cx, &scene);
    cx.run_until_parked();
    assert!(!slow_list::was_asked(&program), "a run that a test drives does not ask ahead");
    assert_eq!((asks_out(), lines_asked()), (0, 0));
}

#[gpui_kit::test]
fn an_agent_that_ends_at_once_costs_the_screen_nothing_and_the_press_asks_it_itself(cx: &mut TestAppContext) {
    let _ahead = ahead_for_test(true);
    let ground = Ground::new("dies", Product::Antigravity, |dir, _| slow_list::ends_at_once(dir, 1));
    let scene = open(cx, &[&ground]);
    quiet(cx, &scene, FIRST);
    look(cx, &scene);
    cx.run_until_parked();
    assert_eq!(asks_out(), 0, "the ask is over");
    let (panes, tabs, still_there) = with(cx, scene.1, &scene.2, |ws, _, _| (ws.panes.len(), ws.tabs.len(), ws.panes.contains_key(&FIRST)));
    assert_eq!((panes, tabs, still_there), (1, 1, true), "nothing opened, and the screen is the pane it was");
    // The press that comes asks the agent itself, and the agent that ends at once ends its wait.
    let new = press(cx, &scene, FIRST);
    cx.run_until_parked();
    let ended = outcome(cx, &scene, new);
    assert!(ended.anew && ended.unanswered && ended.session.is_none(), "the press found an agent that did not answer, as it always did");
}

#[test]
fn an_answer_that_is_a_minute_old_is_asked_for_again_and_one_that_is_younger_or_from_the_future_is_not_believed_to_be_enough() {
    let home = crate::testkit::scratch::Scratch::new("ahead_due");
    let dir = home.create().to_path_buf();
    let root = dir.join("project");
    let said = |when: u64| crate::asked::Cache {
        agent: "Grok".to_string(),
        root: root.to_string_lossy().into_owned(),
        machine: None,
        when,
        sessions: Vec::new(),
    };
    let every = crate::asked::AHEAD_EVERY.as_secs();
    assert!(crate::asked::ahead_is_due(&dir, "Grok", &root, 5_000), "an agent that never answered for the folder is asked");
    crate::asked::save(&dir, &said(5_000)).expect("the answer is kept");
    assert!(!crate::asked::ahead_is_due(&dir, "Grok", &root, 5_000), "an answer of this very moment is enough");
    assert!(!crate::asked::ahead_is_due(&dir, "Grok", &root, 5_000 + every - 1), "so is one that is a second short of the minute");
    assert!(crate::asked::ahead_is_due(&dir, "Grok", &root, 5_000 + every), "at the minute the agent is asked again");
    assert!(crate::asked::ahead_is_due(&dir, "Grok", &root, 5_000 - every - 1), "an answer that is dated in the future is not believed");
}
