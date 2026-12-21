//! Which file the news of the far end is about. The sheet that sends and fetches holds ONE file (`Moving`), and every answer that comes back from a far computer, the plan that it made and
//! the count and the end of the job that moves the file, says the number of the file that it belongs to (`op`). A Computer that was taken off the list or is reached another way since takes its
//! sheet with it, and what is on its way to it is told to stop; whatever such a job or such a plan says later is no word about the file that stands on the sheet now. The tests put the sheet
//! in a state and give it the news: no ssh is run and no computer is asked.

use super::*;
use crate::settings_ui::window_tests::{drawn, settings_window};
use gpui_kit::{AnyWindowHandle, TestAppContext};

pub(super) fn machine(name: &str, host: &str) -> MachineConfig {
    MachineConfig { name: name.into(), host: host.into(), command: None, ssh_args: Vec::new(), watch: false }
}

pub(super) fn file_of(machines: &[MachineConfig]) -> Config {
    Config { machines: machines.to_vec(), ..Config::default() }
}

/// A plan for the Computer as it is reached now, with a question to say yes to (a plan with none is gone on with at once, and that asks ssh).
pub(super) fn asked_of(computer: &MachineConfig) -> transfer::Plan {
    transfer::Plan {
        direction: transfer::Direction::Send,
        from: "/Users/me/notes.txt".into(),
        to: "/home/me/inbox/notes.txt".into(),
        size: 12,
        confirm: vec![transfer::Confirm::Big(12)],
        seen: None,
        guard: transfer::Guard { who: "far|501|/home/me".into(), sum: transfer::Sum::Shasum, place: transfer::Place::Nothing, real: None },
        target: transfer::target_of(computer),
    }
}

/// A plan to fetch a file of the Computer into this Mac, for the Computer as it is reached now.
pub(super) fn fetch_of(computer: &MachineConfig) -> transfer::Plan {
    transfer::Plan { direction: transfer::Direction::Fetch, from: "/home/me/inbox/notes.txt".into(), to: "/Users/me/notes.txt".into(), ..asked_of(computer) }
}

/// A file that is on its way to the Computer, as the number `op`, and the flag that tells its job to stop.
pub(super) fn underway(computer: &MachineConfig, op: u64) -> (Moving, Arc<AtomicBool>) {
    let cancel = Arc::new(AtomicBool::new(false));
    (Moving::Underway { machine: computer.name.clone(), plan: asked_of(computer), done: 3, cancel: cancel.clone(), op }, cancel)
}

fn window(cx: &mut TestAppContext, machines: &[MachineConfig]) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<SettingsView>) {
    let (guard, handle, view) = settings_window(cx, Page::Computers, &file_of(machines));
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, _| {
            view.computers.meters_polling = None;
            // No ssh is dialled for the listing of a folder that a door of the sheet asks for.
            if let Some(first) = machines.first() {
                view.computers.no_far_end(&first.name);
            }
        })
    })
    .expect("the window is open");
    (guard, handle, view)
}

pub(super) fn with_view<R>(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, then: impl FnOnce(&mut SettingsView, &mut Window, &mut Context<SettingsView>) -> R) -> R {
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| then(view, window, cx))).expect("the window is open")
}

/// A file of this Mac in a folder of the test's own, and a plan to send it to `studio` that needs no yes: the job that `begin_moving` starts for it is the real one.
#[cfg(unix)]
fn plan_of_a_real_file(here: &crate::testkit::scratch::Scratch, computer: &MachineConfig) -> transfer::Plan {
    let from = here.join("notes.txt");
    std::fs::write(&from, "hello\n").unwrap();
    transfer::Plan { from: from.to_string_lossy().into_owned(), size: 6, confirm: Vec::new(), ..asked_of(computer) }
}

// The two tests that run the real job put a program of their own in the place of ssh, and the one they use is a unix program: they are for a Mac and a Linux box.
#[cfg(unix)]
#[gpui_kit::test]
fn a_transfer_that_is_told_to_stop_ends_on_the_sheet_as_stopped_and_sends_nothing(cx: &mut TestAppContext) {
    let studio = machine("studio", "me@studio");
    let here = crate::testkit::scratch::Scratch::new("move-stopped");
    here.create();
    let plan = plan_of_a_real_file(&here, &studio);
    let (_guard, handle, view) = window(cx, &[studio.clone()]);
    // No ssh is run: a program that is not one stands in, and a job that asked it anything would fail with words of its own, not with the end that is looked for.
    let _no_ssh = crate::testkit::remote::program_in_test("/usr/bin/false");
    with_view(cx, handle, &view, |view, _, cx| {
        let op = view.computers.next_move();
        view.begin_moving(op, "studio", plan.clone(), cx);
        assert!(matches!(&view.computers.moving, Some(Moving::Underway { .. })));
        // `Cancel` is pressed before the job has read a byte.
        view.cancel_moving(cx);
    });
    cx.run_until_parked();
    let ended = cx.update(|cx| match &view.read(cx).computers.moving {
        Some(Moving::Finished { failed, .. }) => Some(*failed),
        _ => None,
    });
    assert_eq!(ended, Some(false), "the end is told once, as a transfer that was stopped and not as one that failed");
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_late_end_of_a_job_that_was_let_go_does_not_touch_the_file_that_is_asked_about_next(cx: &mut TestAppContext) {
    let studio = machine("studio", "me@studio");
    let here = crate::testkit::scratch::Scratch::new("move-let-go");
    here.create();
    let plan = plan_of_a_real_file(&here, &studio);
    let (_guard, handle, view) = window(cx, &[studio.clone()]);
    let _no_ssh = crate::testkit::remote::program_in_test("/usr/bin/false");
    with_view(cx, handle, &view, |view, _, cx| {
        let first = view.computers.next_move();
        view.begin_moving(first, "studio", plan.clone(), cx);
        // The Computer is taken off the list: the job is told to stop and the sheet lets it go, while the job has not yet said a word.
        view.forget_machine("studio".into(), cx);
        assert!(view.computers.moving.is_none());
        // The next file is being asked about when the first job ends.
        let second = view.computers.next_move();
        view.computers.moving = Some(Moving::Preparing { machine: "studio".into(), op: second });
    });
    cx.run_until_parked();
    let standing = cx.update(|cx| matches!(&view.read(cx).computers.moving, Some(Moving::Preparing { .. })));
    assert!(standing, "what the first job said when it ended is not said of the file that stands on the sheet now");
}

#[gpui_kit::test]
fn the_end_of_an_older_transfer_does_not_end_a_newer_one(cx: &mut TestAppContext) {
    let studio = machine("studio", "me@studio");
    let (_guard, handle, view) = window(cx, &[studio.clone()]);
    with_view(cx, handle, &view, |view, _, cx| {
        let plan = asked_of(&studio);
        // The second transfer (2) is on the sheet; the first (1) was told to stop and is still saying what it did.
        view.computers.moving = Some(underway(&studio, 2).0);
        view.moved(1, "studio", "me@studio", &plan, Ok(99), cx);
        assert!(matches!(&view.computers.moving, Some(Moving::Underway { done: 3, op: 2, .. })), "the count of the first is not the count of the second");
        for end in [Ok(()), Err(transfer::Failure::Cancelled), Err(transfer::Failure::Said("it broke".into()))] {
            view.moved(1, "studio", "me@studio", &plan, Err(end), cx);
            assert!(matches!(&view.computers.moving, Some(Moving::Underway { op: 2, .. })), "the end of the first does not end the second");
        }
        // The second one's own news is taken.
        view.moved(2, "studio", "me@studio", &plan, Ok(7), cx);
        assert!(matches!(&view.computers.moving, Some(Moving::Underway { done: 7, op: 2, .. })));
        view.moved(2, "studio", "me@studio", &plan, Err(Ok(())), cx);
        assert!(matches!(&view.computers.moving, Some(Moving::Finished { failed: false, .. })), "its own end is told");
        // And once it has ended nothing that comes later changes what the sheet says.
        view.moved(2, "studio", "me@studio", &plan, Err(Err(transfer::Failure::Said("late".into()))), cx);
        assert!(matches!(&view.computers.moving, Some(Moving::Finished { failed: false, .. })));
    });
}

#[gpui_kit::test]
fn an_answer_that_comes_after_the_sheet_moved_on_is_not_put_on_it(cx: &mut TestAppContext) {
    let studio = machine("studio", "me@studio");
    let (_guard, handle, view) = window(cx, &[studio.clone()]);
    with_view(cx, handle, &view, |view, _, cx| {
        // The sheet holds nothing (the question was put away, or the Computer was taken off the list while the far end was asked): a plan that comes now makes no question.
        view.computers.moving = None;
        view.planned(1, "studio", Ok(asked_of(&studio)), cx);
        assert!(view.computers.moving.is_none(), "an answer for a file that nobody waits for is dropped");
        // The sheet asks about another file (2): the answer for the first is not the answer for it, a plan or a failure alike.
        view.computers.moving = Some(Moving::Preparing { machine: "studio".into(), op: 2 });
        view.planned(1, "studio", Ok(asked_of(&studio)), cx);
        view.planned(1, "studio", Err("the first could not be asked".into()), cx);
        assert!(matches!(&view.computers.moving, Some(Moving::Preparing { op: 2, .. })));
        // The answer for the second is taken.
        view.planned(2, "studio", Ok(asked_of(&studio)), cx);
        assert!(matches!(&view.computers.moving, Some(Moving::Confirming { op: 2, .. })), "it waits for a yes");
        // A question that stands is not replaced by an answer that comes late either.
        view.planned(1, "studio", Err("late".into()), cx);
        assert!(matches!(&view.computers.moving, Some(Moving::Confirming { op: 2, .. })));
    });
}

#[gpui_kit::test]
fn a_computer_that_is_pointed_elsewhere_has_its_question_refused_and_its_transfer_told_to_stop(cx: &mut TestAppContext) {
    let studio = machine("studio", "me@studio");
    let (_guard, handle, view) = window(cx, &[studio.clone()]);
    let as_it_was = file_of(&[studio.clone()]);
    let elsewhere = file_of(&[machine("studio", "me@other")]);
    // The question that waits, and the far end that is being asked: both are refused, and the sheet says so.
    for waiting in [Moving::Confirming { machine: "studio".into(), plan: asked_of(&studio), op: 1 }, Moving::Preparing { machine: "studio".into(), op: 1 }] {
        with_view(cx, handle, &view, |view, _, cx| {
            view.show(&as_it_was, ThemeChoice::Auto, cx);
            view.computers.moving = Some(waiting);
            view.show(&elsewhere, ThemeChoice::Auto, cx);
            assert!(matches!(&view.computers.moving, Some(Moving::Finished { failed: true, .. })), "the sheet says that nothing was moved");
            view.computers.moving = None;
        });
    }
    // What is on its way is told to stop and stays on the sheet until it has ended.
    let (moving, cancel) = underway(&studio, 1);
    with_view(cx, handle, &view, |view, _, cx| {
        view.show(&as_it_was, ThemeChoice::Auto, cx);
        view.computers.moving = Some(moving);
        view.show(&elsewhere, ThemeChoice::Auto, cx);
        assert!(cancel.load(Ordering::SeqCst), "the transfer was told to stop");
        assert!(matches!(&view.computers.moving, Some(Moving::Underway { op: 1, .. })), "and the sheet goes on to say what comes of it");
    });
    // A Computer that is reached the same way is no other Computer: nothing of its sheet is touched when only something else of it was edited.
    let (moving, cancel) = underway(&studio, 2);
    let watched = MachineConfig { watch: true, ..studio.clone() };
    with_view(cx, handle, &view, |view, _, cx| {
        view.show(&as_it_was, ThemeChoice::Auto, cx);
        view.computers.moving = Some(moving);
        view.show(&file_of(&[watched]), ThemeChoice::Auto, cx);
        assert!(!cancel.load(Ordering::SeqCst), "a Computer that was only told to be watched is the same Computer");
        assert!(matches!(&view.computers.moving, Some(Moving::Underway { op: 2, .. })));
    });
    // What was told of a file that moved is not told under a Computer that took the name.
    with_view(cx, handle, &view, |view, _, cx| {
        view.show(&as_it_was, ThemeChoice::Auto, cx);
        view.computers.moving = Some(Moving::Finished { machine: "studio".into(), words: "Sent notes.txt".into(), failed: false });
        view.show(&file_of(&[machine("studio", "me@third")]), ThemeChoice::Auto, cx);
        assert!(view.computers.moving.is_none(), "the words of what was done to the old Computer are not said of the new one");
    });
}

#[gpui_kit::test]
fn a_computer_that_is_gone_takes_its_sheet_and_its_transfer_with_it_and_frees_the_sheet_for_the_others(cx: &mut TestAppContext) {
    let (studio, other) = (machine("studio", "me@studio"), machine("other", "me@other"));
    let (_guard, handle, view) = window(cx, &[studio.clone(), other.clone()]);
    // The far end was being asked about a file for it, and the Computer is taken off the list: the sheet must not stay asking for ever (it would turn every other Computer's press away).
    with_view(cx, handle, &view, |view, _, cx| {
        view.computers.moving = Some(Moving::Preparing { machine: "studio".into(), op: 1 });
        view.forget_machine("studio".into(), cx);
        assert!(view.computers.moving.is_none(), "nothing is asked for a Computer that is not on the list");
        assert!(!is_live(view.computers.moving.as_ref()), "and a file may be asked about for another Computer");
        // The answer that comes later is for nobody.
        view.planned(1, "studio", Ok(asked_of(&studio)), cx);
        assert!(view.computers.moving.is_none());
    });
    // A transfer is told to stop and is let go whole: its news is for no sheet.
    let (moving, cancel) = underway(&studio, 2);
    with_view(cx, handle, &view, |view, _, cx| {
        view.computers.moving = Some(moving);
        view.forget_machine("studio".into(), cx);
        assert!(cancel.load(Ordering::SeqCst));
        assert!(view.computers.moving.is_none());
    });
    // The file lost the Computer without the window's own `Remove` (it was edited by hand): the same.
    let (moving, cancel) = underway(&other, 3);
    with_view(cx, handle, &view, |view, _, cx| {
        view.computers.moving = Some(moving);
        view.show(&file_of(&[studio.clone()]), ThemeChoice::Auto, cx);
        assert!(cancel.load(Ordering::SeqCst));
        assert!(view.computers.moving.is_none());
    });
}

#[gpui_kit::test]
fn a_door_that_fills_the_boxes_leaves_a_transfer_that_is_on_its_way_alone(cx: &mut TestAppContext) {
    let studio = machine("studio", "me@studio");
    let (_guard, handle, view) = window(cx, &[studio.clone()]);
    for door in [Computing::Upload { file: "/Users/me/other.txt".to_string(), folder: "/srv/in".to_string() }, Computing::Download("/srv/in/x.log".to_string())] {
        // What waits for a yes, and what has ended, is put away for the new boxes.
        for stale in [Moving::Confirming { machine: "studio".into(), plan: asked_of(&studio), op: 1 }, Moving::Finished { machine: "studio".into(), words: "Sent".into(), failed: false }] {
            with_view(cx, handle, &view, |view, window, cx| {
                view.computers.moving = Some(stale);
                view.show_computer("studio", door.clone(), window, cx);
                assert!(view.computers.moving.is_none());
            });
        }
        // What is being asked or is on its way is not: its news would be told over the file of the next press.
        for live in [Moving::Preparing { machine: "studio".into(), op: 1 }, underway(&studio, 1).0] {
            with_view(cx, handle, &view, |view, window, cx| {
                view.computers.moving = Some(live);
                view.show_computer("studio", door.clone(), window, cx);
                assert!(matches!(&view.computers.moving, Some(Moving::Preparing { op: 1, .. } | Moving::Underway { op: 1, .. })), "a file that moves is left to end");
                view.computers.moving = None;
            });
        }
    }
}

/// What the sheet has learned of the folders of a Computer: the connection that asked it, the home that it said and the folder that it listed.
fn knows_folders_of(extras: &mut Extras, name: &str) {
    extras.far = Some((name.to_string(), no_far(name)));
    extras.home.insert(name.to_string(), "/home/me".to_string());
    extras.listing = Some(Listing { machine: name.to_string(), folder: "~/inbox/".to_string(), items: vec![("notes.txt".to_string(), false)] });
}

fn knows_no_folders(extras: &Extras) -> bool {
    extras.far.is_none() && extras.home.is_empty() && extras.listing.is_none()
}

#[gpui_kit::test]
fn a_name_that_is_given_again_does_not_inherit_the_folders_of_the_computer_that_had_it(cx: &mut TestAppContext) {
    let studio = machine("studio", "me@studio");
    let (_guard, handle, view) = window(cx, &[studio.clone()]);
    // `Remove` on its line: what the far end said of its folders goes with it.
    with_view(cx, handle, &view, |view, _, cx| {
        knows_folders_of(&mut view.computers, "studio");
        view.forget_machine("studio".into(), cx);
        assert!(knows_no_folders(&view.computers), "the folder that was listed is of the Computer that was removed");
    });
    // The file lost it by hand: the same.
    with_view(cx, handle, &view, |view, _, cx| {
        view.show(&file_of(&[studio.clone()]), ThemeChoice::Auto, cx);
        knows_folders_of(&mut view.computers, "studio");
        view.show(&file_of(&[]), ThemeChoice::Auto, cx);
        assert!(knows_no_folders(&view.computers), "and so is what was listed of one that the file does not list any more");
    });
}

#[gpui_kit::test]
fn a_computer_that_is_reached_another_way_does_not_keep_the_folders_of_the_old_one(cx: &mut TestAppContext) {
    let (studio, other) = (machine("studio", "me@studio"), machine("other", "me@other"));
    let (_guard, handle, view) = window(cx, &[studio.clone(), other.clone()]);
    with_view(cx, handle, &view, |view, _, cx| {
        // Something else of it was edited: it is the same Computer, and what its far end said of its folders stays.
        knows_folders_of(&mut view.computers, "studio");
        view.show(&file_of(&[MachineConfig { watch: true, ..studio.clone() }, other.clone()]), ThemeChoice::Auto, cx);
        assert!(!knows_no_folders(&view.computers), "a Computer that was only told to be watched is the same Computer");
        // Another Computer is pointed elsewhere: what was listed of `studio` is not touched.
        view.show(&file_of(&[MachineConfig { watch: true, ..studio.clone() }, machine("other", "me@third")]), ThemeChoice::Auto, cx);
        assert!(!knows_no_folders(&view.computers), "the folders of `studio` are not the folders of the Computer that was pointed elsewhere");
        // `studio` itself is: its folders are asked of what is there now.
        view.show(&file_of(&[machine("studio", "me@another"), machine("other", "me@third")]), ThemeChoice::Auto, cx);
        assert!(knows_no_folders(&view.computers), "the folder that was listed is of the host that was asked");
    });
}

#[gpui_kit::test]
fn what_a_far_end_says_of_a_folder_after_its_computer_was_changed_is_not_taken(cx: &mut TestAppContext) {
    let studio = machine("studio", "me@studio");
    let (_guard, handle, view) = window(cx, &[studio.clone()]);
    with_view(cx, handle, &view, |view, _, _| {
        let extras = &mut view.computers;
        let ask = ("studio".to_string(), "~/inbox/".to_string());
        let listed_of = |name: &str| Listing { machine: "studio".to_string(), folder: "~/inbox/".to_string(), items: vec![(name.to_string(), false)] };
        // The connection that asked is the Computer's still: what it says is taken.
        let first = no_far("studio");
        extras.far = Some(("studio".to_string(), first.clone()));
        extras.listing = Some(Listing { items: Vec::new(), ..listed_of("") });
        assert!(extras.listed(&first, &ask, Some("/home/old".to_string()), Some(vec![("old.txt".to_string(), false)])));
        assert_eq!(extras.listing.as_ref().map(|listing| listing.items.clone()), Some(listed_of("old.txt").items));
        assert_eq!(extras.home.get("studio").map(String::as_str), Some("/home/old"));
        // The Computer is reached another way: the connection is let go, and the folder is asked again through a connection of the new one.
        extras.let_go_far("studio");
        let second = no_far("studio");
        extras.far = Some(("studio".to_string(), second.clone()));
        extras.listing = Some(Listing { items: Vec::new(), ..listed_of("") });
        // What the first connection says now is of the old host, and is put on no sheet.
        assert!(!extras.listed(&first, &ask, Some("/home/old".to_string()), Some(vec![("old.txt".to_string(), false)])));
        assert!(extras.listing.as_ref().is_some_and(|listing| listing.items.is_empty()), "no file of the old host is offered");
        assert!(extras.home.is_empty(), "and the home of the old host is not the home of the new one");
        // What the second one says is taken.
        assert!(extras.listed(&second, &ask, Some("/home/new".to_string()), Some(vec![("new.txt".to_string(), false)])));
        assert_eq!(extras.listing.as_ref().map(|listing| listing.items.clone()), Some(listed_of("new.txt").items));
        assert_eq!(extras.home.get("studio").map(String::as_str), Some("/home/new"));
        // A connection that was let go for good (the Computer is gone) is told nothing either.
        extras.let_go_far("studio");
        assert!(!extras.listed(&second, &ask, Some("/home/new".to_string()), None));
        assert!(knows_no_folders(extras));
    });
}

#[gpui_kit::test]
fn a_file_that_went_to_the_host_that_was_asked_says_so_when_its_name_means_another_host_now(cx: &mut TestAppContext) {
    let studio = machine("studio", "me@studio");
    let (_guard, handle, view) = window(cx, &[studio.clone()]);
    let plan = asked_of(&studio);
    let said = |view: &SettingsView| match &view.computers.moving {
        Some(Moving::Finished { words, failed, .. }) => Some((words.clone(), *failed)),
        _ => None,
    };
    // Reached as it was when the far end was asked: the Computer is named.
    with_view(cx, handle, &view, |view, _, cx| {
        view.computers.moving = Some(underway(&studio, 1).0);
        view.moved(1, "studio", "me@studio", &plan, Err(Ok(())), cx);
        let (words, failed) = said(&*view).expect("the end is told");
        assert!(!failed);
        assert!(words.contains("studio:/home/me/inbox/notes.txt") && !words.contains("me@studio"), "{words}");
    });
    // The Computer is pointed at another host while the last of the file goes: the job is told to stop, cannot be stopped, and the file is at the host that was asked. The sheet does not say that
    // the Computer that the name means now has it.
    with_view(cx, handle, &view, |view, _, cx| {
        view.computers.moving = Some(underway(&studio, 2).0);
        view.show(&file_of(&[machine("studio", "me@other")]), ThemeChoice::Auto, cx);
        view.moved(2, "studio", "me@studio", &plan, Err(Ok(())), cx);
        let (words, failed) = said(&*view).expect("the end is told");
        assert!(!failed, "the file did go: it is not told as a failure");
        assert!(words.contains("me@studio:/home/me/inbox/notes.txt"), "the host that has the file is named: {words}");
        assert!(!words.contains("me@other"), "{words}");
    });
}

#[gpui_kit::test]
fn a_file_that_came_from_the_host_that_was_asked_says_so_when_its_name_means_another_host_now(cx: &mut TestAppContext) {
    let studio = machine("studio", "me@studio");
    let (_guard, handle, view) = window(cx, &[studio.clone()]);
    let plan = fetch_of(&studio);
    let fetching = |op: u64| Moving::Underway { machine: "studio".into(), plan: plan.clone(), done: 3, cancel: Arc::new(AtomicBool::new(false)), op };
    let said = |view: &SettingsView| match &view.computers.moving {
        Some(Moving::Finished { words, failed, .. }) => Some((words.clone(), *failed)),
        _ => None,
    };
    // Reached as it was when the far end was asked: the file is said to be here, and no host is named.
    with_view(cx, handle, &view, |view, _, cx| {
        view.computers.moving = Some(fetching(1));
        view.moved(1, "studio", "me@studio", &plan, Err(Ok(())), cx);
        let (words, failed) = said(&*view).expect("the end is told");
        assert!(!failed);
        assert!(words.contains("/Users/me/notes.txt") && !words.contains("me@studio"), "{words}");
    });
    // The Computer is pointed at another host while the last of the file comes: the job is told to stop, cannot be stopped, and the file that is here is of the host that was asked. The sheet does not
    // leave it to be read as a file of the Computer that the name means now.
    with_view(cx, handle, &view, |view, _, cx| {
        view.computers.moving = Some(fetching(2));
        view.show(&file_of(&[machine("studio", "me@other")]), ThemeChoice::Auto, cx);
        view.moved(2, "studio", "me@studio", &plan, Err(Ok(())), cx);
        let (words, failed) = said(&*view).expect("the end is told");
        assert!(!failed, "the file did come: it is not told as a failure");
        assert!(words.contains("me@studio:/home/me/inbox/notes.txt"), "the host that it came from is named: {words}");
        assert!(words.contains("/Users/me/notes.txt"), "and where it is: {words}");
        assert!(!words.contains("me@other"), "{words}");
    });
}

#[gpui_kit::test]
fn the_files_of_the_computer_that_had_the_name_are_not_offered_under_the_one_that_took_it(cx: &mut TestAppContext) {
    let studio = machine("studio", "me@studio");
    let (_guard, handle, view) = window(cx, &[studio.clone()]);
    // The folder of `studio` was listed, and its file is offered under the box of the place there.
    with_view(cx, handle, &view, |view, window, cx| {
        view.show_computer("studio", Computing::Send, window, cx);
        view.type_field("path-there", "~/inbox/", window, cx);
        knows_folders_of(&mut view.computers, "studio");
    });
    cx.run_until_parked();
    assert!(drawn(cx, handle).has("far-offer-0"), "the file of the listed folder is offered");
    // `Remove`, and the name is given to a Computer at another host: what its folder holds is not what the old one held.
    with_view(cx, handle, &view, |view, window, cx| {
        view.forget_machine("studio".into(), cx);
        view.show(&file_of(&[]), ThemeChoice::Auto, cx);
        view.show(&file_of(&[machine("studio", "me@other")]), ThemeChoice::Auto, cx);
        view.show_computer("studio", Computing::Send, window, cx);
        view.type_field("path-there", "~/inbox/", window, cx);
    });
    cx.run_until_parked();
    assert!(!drawn(cx, handle).has("far-offer-0"), "no file of the old Computer is offered under the new one");
}
