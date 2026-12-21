//! A file whose job is gone. The sheet hears the job of the file that is on its way through a channel, and a job says how it ended as the last word that it sends. A channel that closes with no end said is a job that
//! died or whose task was let go: the sheet must not say for ever that the file is on its way, must not start it again by itself, and must not let this word touch another file. These tests are the job: they send
//! what a job sends through a channel of their own, for a send and for a fetch, and close it when they choose. No ssh is run and no computer is asked.

use super::move_tests::{file_of, machine, with_view};
use super::*;
use crate::settings_ui::window_tests::settings_window;
use gpui_kit::{AnyWindowHandle, TestAppContext};

fn window(cx: &mut TestAppContext, machines: &[MachineConfig]) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<SettingsView>) {
    let (guard, handle, view) = settings_window(cx, Page::Computers, &file_of(machines));
    with_view(cx, handle, &view, |view, _, _| {
        view.computers.meters_polling = None;
        // No ssh is dialled for the listing of a folder that a door of the sheet asks for.
        if let Some(first) = machines.first() {
            view.computers.no_far_end(&first.name);
        }
    });
    (guard, handle, view)
}

/// A plan for a file that goes `direction` between this Mac and the Computer as it is reached now. It has no question to say yes to: the file is on its way.
fn plan_of(computer: &MachineConfig, direction: transfer::Direction) -> transfer::Plan {
    let (from, to) = match direction {
        transfer::Direction::Send => ("/Users/me/notes.txt", "/home/me/inbox/notes.txt"),
        transfer::Direction::Fetch => ("/home/me/inbox/notes.txt", "/Users/me/notes.txt"),
    };
    transfer::Plan {
        direction,
        from: from.into(),
        to: to.into(),
        size: 12,
        confirm: Vec::new(),
        seen: None,
        guard: transfer::Guard { who: "far|501|/home/me".into(), sum: transfer::Sum::Shasum, place: transfer::Place::Nothing, real: None },
        target: transfer::target_of(computer),
    }
}

/// A file that is on its way as the number `op`, by the plan, and the flag that tells its job to stop.
fn underway_by(computer: &MachineConfig, plan: &transfer::Plan, op: u64) -> (Moving, Arc<AtomicBool>) {
    let cancel = Arc::new(AtomicBool::new(false));
    (Moving::Underway { machine: computer.name.clone(), plan: plan.clone(), done: 0, cancel: cancel.clone(), op }, cancel)
}

/// What a test holds of a file that is on its way: the job's end of its channel, the flag that tells the job to stop, and the number of the file.
struct Job {
    says: futures::channel::mpsc::UnboundedSender<News>,
    cancel: Arc<AtomicBool>,
    op: u64,
}

/// The file is on its way as the next number, and the sheet listens to the channel of its job as `begin_moving` has it do.
fn start(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, computer: &MachineConfig, plan: &transfer::Plan) -> Job {
    with_view(cx, handle, view, |view, _, cx| {
        let op = view.computers.next_move();
        let (moving, cancel) = underway_by(computer, plan, op);
        view.computers.moving = Some(moving);
        let (says, news) = futures::channel::mpsc::unbounded::<News>();
        SettingsView::follow_job(news, op, computer.name.clone(), computer.host.clone(), plan.clone(), cx);
        Job { says, cancel, op }
    })
}

/// How the sheet says that the file ended, when it does: its words, and whether they are told as a failure.
fn ended(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> Option<(String, bool)> {
    cx.update(|cx| match &view.read(cx).computers.moving {
        Some(Moving::Finished { words, failed, .. }) => Some((words.clone(), *failed)),
        _ => None,
    })
}

/// Whether a file is being asked about or is on its way: the next press is turned away while one is.
fn holds_a_live_file(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> bool {
    cx.update(|cx| is_live(view.read(cx).computers.moving.as_ref()))
}

/// What the sheet holds of a file, as one line to compare.
fn held(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> String {
    cx.update(|cx| match &view.read(cx).computers.moving {
        None => "nothing".to_string(),
        Some(Moving::Preparing { machine, op }) => format!("{machine} is asked about as {op}"),
        Some(Moving::Confirming { machine, op, .. }) => format!("a yes is waited for on {machine} as {op}"),
        Some(Moving::Underway { machine, done, op, .. }) => format!("{machine} is on its way as {op}, {done} gone"),
        Some(Moving::Finished { machine, words, failed }) => format!("{machine} ended, failed {failed}: {words}"),
    })
}

/// What the person has in front of them at the sheet of `studio`: the two boxes, and whether its files are open.
fn in_front(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> ((String, String), bool) {
    cx.update(|cx| {
        let sheet = view.read(cx);
        (sheet.transfer_fields(cx), matches!(&sheet.computers.open, Some((name, Block::Files)) if name == "studio"))
    })
}

/// A file goes `direction` between this Mac and `studio`, its job says that some of it has gone, and then its channel closes with no end said. What the sheet says and keeps after it is checked.
fn is_cut_off_in(cx: &mut TestAppContext, direction: transfer::Direction) {
    let studio = machine("studio", "me@studio");
    let (_guard, handle, view) = window(cx, &[studio.clone()]);
    let plan = plan_of(&studio, direction);
    // The files of the Computer are open, with what the person typed in the two boxes.
    with_view(cx, handle, &view, |view, window, cx| {
        let typed = Computing::Upload { file: "/Users/me/notes.txt".to_string(), folder: "/home/me/inbox".to_string() };
        view.show_computer("studio", typed, window, cx);
    });
    let before = in_front(cx, &view);
    let job = start(cx, handle, &view, &studio, &plan);
    assert!(job.says.unbounded_send(Ok(5)).is_ok(), "the sheet listens to the channel");
    cx.run_until_parked();
    assert_eq!(held(cx, &view), format!("studio is on its way as {}, 5 gone", job.op), "the count is taken while the channel is open");
    // The job is gone before it says how it ended.
    drop(job.says);
    cx.run_until_parked();
    let (words, failed) = ended(cx, &view).expect("the sheet does not say for ever that the file is on its way");
    assert!(failed, "a file that was cut off is not told as one that went");
    assert!(words.contains("notes.txt") && words.contains("studio") && !words.contains("me@studio"), "the file and the Computer are named: {words}");
    assert!(job.cancel.load(Ordering::SeqCst), "whatever may still run for the file is told to stop");
    assert!(!holds_a_live_file(cx, &view), "the next press is taken, and it is the person's to make");
    assert_eq!(cx.update(|cx| view.read(cx).computers.moves), job.op, "nothing was asked or sent again by itself");
    assert_eq!(in_front(cx, &view), before, "the boxes and the open Computer are as the person left them");
    // Nothing comes later of its own.
    cx.run_until_parked();
    assert_eq!(ended(cx, &view).map(|(said, _)| said), Some(words));
}

#[gpui_kit::test]
fn a_send_whose_channel_closes_before_its_end_is_told_as_cut_off_and_is_not_started_again(cx: &mut TestAppContext) {
    is_cut_off_in(cx, transfer::Direction::Send);
}

#[gpui_kit::test]
fn a_fetch_whose_channel_closes_before_its_end_is_told_as_cut_off_and_is_not_started_again(cx: &mut TestAppContext) {
    is_cut_off_in(cx, transfer::Direction::Fetch);
}

#[gpui_kit::test]
fn a_channel_that_closes_after_its_file_was_let_go_changes_nothing_of_what_stands_on_the_sheet(cx: &mut TestAppContext) {
    let studio = machine("studio", "me@studio");
    let (_guard, handle, view) = window(cx, &[studio.clone()]);
    let plan = plan_of(&studio, transfer::Direction::Send);
    // The file that was on its way as 1 was let go. What stands on the sheet instead is of the next press (2), or is nothing, and the old channel closes with no end said.
    let (next, next_cancel) = underway_by(&studio, &plan, 2);
    let standing = [
        Some(next),
        Some(Moving::Preparing { machine: "studio".into(), op: 2 }),
        Some(Moving::Confirming { machine: "studio".into(), plan: plan.clone(), op: 2 }),
        Some(Moving::Finished { machine: "studio".into(), words: "Sent notes.txt".into(), failed: false }),
        Some(Moving::Finished { machine: "studio".into(), words: "It broke".into(), failed: true }),
        None,
    ];
    for sheet in standing {
        with_view(cx, handle, &view, |view, _, _| view.computers.moving = sheet);
        let before = held(cx, &view);
        with_view(cx, handle, &view, |_, _, cx| {
            let (says, news) = futures::channel::mpsc::unbounded::<News>();
            drop(says);
            SettingsView::follow_job(news, 1, "studio".to_string(), "me@studio".to_string(), plan.clone(), cx);
        });
        cx.run_until_parked();
        assert_eq!(held(cx, &view), before, "the end of a channel that is not the sheet's file says nothing of the file that is");
    }
    assert!(!next_cancel.load(Ordering::SeqCst), "and the file that is on its way is not told to stop");
}

#[gpui_kit::test]
fn a_cut_off_file_names_the_host_that_was_asked_when_its_name_means_another_host_now(cx: &mut TestAppContext) {
    let studio = machine("studio", "me@studio");
    let (_guard, handle, view) = window(cx, &[studio.clone()]);
    for direction in [transfer::Direction::Send, transfer::Direction::Fetch] {
        let plan = plan_of(&studio, direction);
        let job = start(cx, handle, &view, &studio, &plan);
        // The Computer is given another host while the file is on its way: the job is told to stop, and the sheet goes on to say what comes of it.
        with_view(cx, handle, &view, |view, _, cx| view.show(&file_of(&[machine("studio", "me@other")]), ThemeChoice::Auto, cx));
        assert!(job.cancel.load(Ordering::SeqCst), "{direction:?}: the job was told to stop");
        drop(job.says);
        cx.run_until_parked();
        let (words, failed) = ended(cx, &view).expect("the cut is told");
        assert!(failed, "{direction:?}");
        assert!(words.contains("me@studio"), "{direction:?}: the host that was asked is named: {words}");
        assert!(!words.contains("me@other"), "{direction:?}: and the host that the name means now is not: {words}");
        // The Computer is as it was for the next one, and what was told of the file that moved is put away with the change.
        with_view(cx, handle, &view, |view, _, cx| view.show(&file_of(&[studio.clone()]), ThemeChoice::Auto, cx));
        assert!(ended(cx, &view).is_none(), "{direction:?}: the words of what was done to the other host are not kept");
    }
}

/// A file goes to `computer`: its job says that some of it has gone, then how it ended, and its channel closes. What the sheet says of it is returned.
fn says_end(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, computer: &MachineConfig, end: Result<(), transfer::Failure>) -> Option<(String, bool)> {
    let plan = plan_of(computer, transfer::Direction::Send);
    let job = start(cx, handle, view, computer, &plan);
    assert!(job.says.unbounded_send(Ok(3)).is_ok(), "the sheet listens to the channel");
    assert!(job.says.unbounded_send(Err(end)).is_ok(), "and to its end");
    drop(job.says);
    cx.run_until_parked();
    ended(cx, view)
}

#[gpui_kit::test]
fn a_job_that_says_how_it_ended_is_told_in_its_own_words_and_not_as_cut_off(cx: &mut TestAppContext) {
    let studio = machine("studio", "me@studio");
    let (_guard, handle, view) = window(cx, &[studio.clone()]);
    let (words, failed) = says_end(cx, handle, &view, &studio, Ok(())).expect("the end is told");
    assert!(!failed, "a file that went is not told as one that failed");
    assert!(words.contains("notes.txt"), "{words}");
    let (words, failed) = says_end(cx, handle, &view, &studio, Err(transfer::Failure::Said("it broke".to_string()))).expect("the end is told");
    assert!(failed);
    assert_eq!(words, "it broke", "a failure is told in the words that it came with");
    let (_, failed) = says_end(cx, handle, &view, &studio, Err(transfer::Failure::Cancelled)).expect("the end is told");
    assert!(!failed, "a file that the person stopped is not told as one that failed");
}

#[gpui_kit::test]
fn a_cut_off_file_is_tried_again_by_a_press_of_the_person_and_by_nothing_else(cx: &mut TestAppContext) {
    let studio = machine("studio", "me@studio");
    let (_guard, handle, view) = window(cx, &[studio.clone()]);
    let plan = plan_of(&studio, transfer::Direction::Send);
    let job = start(cx, handle, &view, &studio, &plan);
    let on_its_way = held(cx, &view);
    // A press while the file is on its way is turned away, whichever way it goes.
    for direction in [transfer::Direction::Send, transfer::Direction::Fetch] {
        with_view(cx, handle, &view, |view, _, cx| view.start_moving("studio", direction, cx));
        assert_eq!(held(cx, &view), on_its_way, "{direction:?}: the press was turned away");
    }
    drop(job.says);
    cx.run_until_parked();
    assert!(ended(cx, &view).is_some_and(|(_, failed)| failed), "the cut is told");
    assert_eq!(cx.update(|cx| view.read(cx).computers.moves), job.op, "and it started nothing");
    // The press that comes after it is taken as the next file. The box of the file is empty, so the sheet answers at once and no ssh is asked.
    with_view(cx, handle, &view, |view, _, cx| view.start_moving("studio", transfer::Direction::Send, cx));
    assert_eq!(held(cx, &view), format!("studio is asked about as {}", job.op + 1), "the press was taken");
    cx.run_until_parked();
    let (words, failed) = ended(cx, &view).expect("the press was answered");
    assert!(failed && words.contains("Say which file"), "{words}");
    assert_eq!(cx.update(|cx| view.read(cx).computers.moves), job.op + 1, "the press took one number, and the cut took none");
}
