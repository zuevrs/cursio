//! What the page says of how an automation's runs went: the newest six runs and the name of the agent that it starts (what a script reads of a row), and the one line under a row
//! whose last run failed: why, and the way into the Thread of that run (`Open Thread`). MENDED to the new fact (the calm line): the mark of the agent and the chart of dots, with the
//! pins of where each stood on the line (their place, their width, the room kept for them), are deleted with the two things; what a row says of its runs is read from `describe`.

use super::*;
use crate::runs::{Run, Seat, Status};

fn ran(id: u64, schedule: &str, status: Status) -> Run {
    Run { id, schedule: schedule.to_string(), started: 1, finished: Some(2), status, why: "manual".into(), seats: Vec::new(), note: None, read: false, finding: None, spent: None }
}

/// One rule that starts an agent, and one that runs a command.
fn two_rules() -> Config {
    Config::parse(concat!(
        "[[schedule]]\nname = \"ask\"\nwhen = \"every 1h\"\nagent = \"claude\"\nprompt = \"Look at it.\"\n",
        "[[schedule]]\nname = \"build\"\nwhen = \"daily 03:00\"\ncommand = \"make\"\n",
    ))
    .unwrap()
}

/// Eight runs of `ask`, the newest the highest number, and one of `build`.
fn history() -> Vec<Run> {
    let ended = [Status::Failed, Status::Done, Status::Skipped, Status::Done, Status::NeedsYou, Status::Done, Status::TimedOut, Status::Done];
    let mut runs: Vec<Run> = ended.into_iter().enumerate().map(|(n, status)| ran(n as u64 + 1, "ask", status)).collect();
    runs.push(ran(20, "build", Status::Done));
    runs
}

fn with_history(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, history: Vec<Run>) {
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, _| view.set_schedule_history(history))).expect("the window is open");
}

/// The runs that a press on `Open Thread` asked the window to open.
fn listen_for_runs(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> (Rc<RefCell<Vec<u64>>>, gpui_kit::Subscription) {
    let asked: Rc<RefCell<Vec<u64>>> = Rc::new(RefCell::new(Vec::new()));
    let sink = asked.clone();
    let listening = cx.update(|cx| {
        cx.subscribe(view, move |_, event: &SettingsEvent, _| {
            if let SettingsEvent::OpenRun(run) = event {
                sink.borrow_mut().push(*run);
            }
        })
    });
    (asked, listening)
}

#[gpui_kit::test]
fn a_row_tells_its_newest_six_runs_oldest_first_and_the_agent_it_starts_and_a_command_has_none(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &two_rules());
    with_history(cx, handle, &view, history());
    drawn(cx, handle);
    let told = said(cx, &view);
    assert!(told.contains("| runs skipped,done,needs you,done,timed out,done"), "the newest six of eight, the oldest first: {told}");
    assert!(told.contains("1: ask | on") && told.contains("| agent Claude Code"), "the mark is the card's own name for the agent: {told}");
    assert!(told.contains("2: build | on") && told.contains("| runs done") && told.matches("| agent ").count() == 1, "a command is no agent, and one run is one dot: {told}");
}

#[gpui_kit::test]
fn a_rule_that_has_not_run_says_nothing_of_runs_and_a_word_that_no_card_names_is_a_command(cx: &mut TestAppContext) {
    let config = Config::parse("[[schedule]]\nname = \"odd\"\nwhen = \"every 1h\"\nagent = \"aider-ish\"\nprompt = \"Look at it.\"\n").unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &config);
    with_history(cx, handle, &view, Vec::new());
    drawn(cx, handle);
    let told = said(cx, &view);
    assert!(!told.contains("| runs") && !told.contains("| agent") && !told.contains("| failed"), "nothing is said of runs that were not made: {told}");
}

#[gpui_kit::test]
fn a_run_that_failed_says_why_under_its_row_and_its_thread_opens_from_there(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &two_rules());
    let seat = Seat { pane: 3, name: "ask".into(), machine: None, watch: true };
    let failed = Run { seats: vec![seat], note: Some("\n  the model said no: key refused\nand a second line\n".into()), ..ran(7, "ask", Status::Failed) };
    with_history(cx, handle, &view, vec![ran(6, "ask", Status::Done), failed, ran(20, "build", Status::Done)]);
    let (asked, _listening) = listen_for_runs(cx, &view);
    let boxes = drawn(cx, handle);
    assert!(boxes.has("schedule-why-1") && boxes.has("schedule-thread-1"), "the row that failed says why and has its Thread: {:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(!boxes.has("schedule-why-2") && !boxes.has("schedule-thread-2"), "the row that did not fail has neither");
    let told = said(cx, &view);
    assert!(told.contains("| failed: the model said no: key refused (Open Thread)"), "the first line of the note, cut to a line: {told}");
    assert!(!told.contains("and a second line"), "{told}");

    click(cx, handle, "schedule-thread-1");
    assert_eq!(*asked.borrow(), vec![7], "the press asks for the run that failed");
    assert!(!said(cx, &view).contains("| history shown"), "and does not open the row: the line under it is not a press on the row");
}

#[gpui_kit::test]
fn a_run_that_failed_and_said_nothing_gives_the_word_for_how_it_ended_and_has_no_thread_when_it_made_none(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &two_rules());
    with_history(cx, handle, &view, vec![ran(8, "ask", Status::TimedOut)]);
    let boxes = drawn(cx, handle);
    assert!(boxes.has("schedule-why-1"), "a row whose run timed out says so under itself: {:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(!boxes.has("schedule-thread-1"), "a run that started no pane has no Thread to open");
    let told = said(cx, &view);
    assert!(told.contains("| failed: ") && !told.contains("(Open Thread)"), "{told}");
}
