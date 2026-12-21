//! What Save does with the form of an Automation drafted from a message, in the window of the settings. Save puts the form away and tells the window's owner what was chosen; the write that follows may
//! not go through (a file that cannot be written), and then the form is open again as it was, under the line that says why, so that words that were read through and corrected are not lost with it; a
//! write that went through, or another choice, leaves nothing to put back. A draft is not given the name of an Automation that was taken out and left its runs in the history: the history is kept by
//! name and a new Automation of that name would be shown with those runs. Nothing here writes a file, runs a schedule or starts an agent: the failure is told by hand, as the shell tells it.

use super::*;
use crate::config::KeepAwake;
use crate::runs::{Run, Status};
use crate::schedule_make::sketch::{self, Clock, Origin, Sketch};
use crate::schedule_words::unix_now;

const MESSAGE: &str = "Every weekday at 9am Asia/Tokyo summarize the open PRs";

/// What the Thread of the message is: its folder and its agent, on this computer or on `computer`.
fn thread_on(computer: Option<&str>) -> Origin {
    Origin { folder: Some("~/app".into()), agent: Some("claude".into()), computer: computer.map(str::to_string) }
}

/// The settings are told to open the form of a new Automation drafted from `made`, as the window tells them when the line of a message's menu is pressed.
fn draft(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, made: &Sketch) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.show_schedule_sketch(made, window, cx))).expect("the window is open");
    drawn(cx, handle);
}

/// The shell tells the window that the file could not be written, as it does when the write of a choice fails.
fn write_failed(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, why: &str) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.fail(why.to_string(), cx);
            view.schedule_unsaved_back(window, cx);
        })
    })
    .expect("the window is open");
    drawn(cx, handle);
}

/// The shell tells the window the config that was written.
fn written(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, config: &Config) {
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(config, ThemeChoice::Auto, cx))).expect("the window is open");
    drawn(cx, handle);
}

/// A run of `schedule` that began `ago` seconds ago and was done a minute later.
fn run_of(id: u64, schedule: &str, ago: i64) -> Run {
    Run { id, schedule: schedule.into(), started: unix_now() - ago, finished: Some(unix_now() - ago + 60), status: Status::Done, why: "schedule".into(), seats: Vec::new(), note: None, read: true, spent: None }
}

fn history(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, runs: Vec<Run>) {
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, _| view.set_schedule_history(runs))).expect("the window is open");
    drawn(cx, handle);
}

/// What the form is told to save, once: the fields of the new Automation.
fn saved_name(picked: &Rc<RefCell<Vec<Pick>>>, ix: usize) -> String {
    match &picked.borrow()[ix] {
        Pick::AddSchedule(fields) => fields.name.clone(),
        other => panic!("a new Automation was to be written, not {other:?}"),
    }
}

#[gpui_kit::test]
fn a_save_that_cannot_be_written_puts_the_drafted_form_back_as_it_was_under_the_line_that_says_why(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &a_schedule());
    let (picked, _listening) = listen(cx, &view);
    let made = sketch::of(MESSAGE, thread_on(Some("devbox")));
    assert_eq!(made.clock, Clock::Named("Asia/Tokyo".into()), "the message names the clock");
    draft(cx, handle, &view, &made);
    // The words are read through and the name is made the person's own.
    type_schedule(cx, handle, &view, "name", "pr-digest");
    drawn(cx, handle);
    let before = said(cx, &view);
    click(cx, handle, "schedule-form-save");
    assert_eq!(picked.borrow().len(), 1, "Save tells what was chosen, once");
    assert!(said(cx, &view).contains("schedule form: closed"), "the form is put away for the write");

    write_failed(cx, handle, &view, "/tmp/config is not a file, so nothing is written to it");
    let told = said(cx, &view);
    assert!(told.contains("schedule form: new"), "the form is open again: {told}");
    // What the form holds, down to the kind of time: the lines under it count the days to the next run, which move with the clock.
    let form_of = |told: &str| told.lines().skip_while(|line| !line.starts_with("  schedule form: ")).take_while(|line| !line.starts_with("    when kind")).map(str::to_string).collect::<Vec<_>>();
    assert_eq!(form_of(&told), form_of(&before), "with the words, the time, the clock and the Computer it had, and what was drafted from");
    assert!(told.contains("name \"pr-digest\"") && told.contains(&format!("prompt {MESSAGE:?}")), "{told}");
    assert!(told.contains("drafted from a message: computer devbox | clock Asia/Tokyo"), "{told}");
    assert!(told.contains("  problem: /tmp/config is not a file, so nothing is written to it"), "the page says why: {told}");
    assert!(drawn(cx, handle).has("schedule-form-save"), "and Save is there to be pressed again");
    // What no Save has kept is still asked about before it is thrown away.
    click(cx, handle, "schedule-form-cancel");
    assert!(said(cx, &view).contains("asks: Discard what you typed?"), "{}", said(cx, &view));
    drawn(cx, handle);
    click(cx, handle, "schedule-form-keep");
    // Save again, and it tells exactly what the first one did.
    click(cx, handle, "schedule-form-save");
    assert_eq!(picked.borrow().len(), 2, "the second Save is a Save: {:?}", picked.borrow());
    assert_eq!(picked.borrow()[0], picked.borrow()[1]);
}

#[gpui_kit::test]
fn a_change_that_cannot_be_written_puts_the_form_of_that_entry_back_with_its_words(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &a_schedule());
    let (picked, _listening) = listen(cx, &view);
    drawn(cx, handle);
    click(cx, handle, "schedule-row-1");
    click(cx, handle, "schedule-edit-nightly");
    type_schedule(cx, handle, &view, "when", "weekdays 18:30");
    drawn(cx, handle);
    click(cx, handle, "schedule-form-save");
    // MENDED to the NEW fact, not loosened: the Save of a form that is open on an entry is held to the entry it stood on (`Pick::UpdateScheduleFrom`).
    assert!(matches!(picked.borrow().as_slice(), [Pick::UpdateScheduleFrom { name, .. }] if name == "nightly"), "{:?}", picked.borrow());

    write_failed(cx, handle, &view, "the disk is full");
    let told = said(cx, &view);
    assert!(told.contains("schedule form: changing nightly") && told.contains("when \"weekdays 18:30\""), "{told}");
    assert!(told.contains("  problem: the disk is full"), "{told}");
    // What the file says is what it said, so the change is still not written over a different entry.
    click(cx, handle, "schedule-form-save");
    assert_eq!(picked.borrow().len(), 2, "the change can be saved again: {:?}", picked.borrow());
}

#[gpui_kit::test]
fn a_save_that_was_written_or_another_choice_leaves_nothing_for_a_later_failure_to_put_back(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &a_schedule());
    let (picked, _listening) = listen(cx, &view);
    let made = sketch::of(MESSAGE, thread_on(None));
    draft(cx, handle, &view, &made);
    click(cx, handle, "schedule-form-save");
    assert_eq!(picked.borrow().len(), 1);
    // The file is written with the entry in it: the window is told the config. Mended to the new fact: the entry has the zone that the message named, as that Save wrote it, because the same words over an
    // Automation on another clock now ask for the time before a second Save (`TimeLeft`) and this test is about what a Save leaves, not about that.
    let with = Config::parse(&format!(
        "[[schedule]]\nname = \"nightly\"\nwhen = \"daily 03:00\"\ncommand = \"make\"\n[[schedule]]\nname = {:?}\nwhen = \"weekdays 09:00\"\ncommand = \"make\"\ntz = \"Asia/Tokyo\"\n",
        made.name
    ))
    .unwrap();
    written(cx, handle, &view, &with);
    // A failure of some other write, later, is no failure of that Save.
    write_failed(cx, handle, &view, "the disk is full");
    let told = said(cx, &view);
    assert!(told.contains("schedule form: closed") && told.contains("  problem: the disk is full"), "{told}");

    // Another choice made between a Save and a failure is not that Save's failure either.
    draft(cx, handle, &view, &made);
    click(cx, handle, "schedule-form-save");
    assert_eq!(picked.borrow().len(), 2);
    cx.update(|cx| view.update(cx, |view, cx| view.pick(Pick::KeepAwake(KeepAwake::WhileWorking), cx)));
    write_failed(cx, handle, &view, "the disk is full");
    assert!(said(cx, &view).contains("schedule form: closed"), "{}", said(cx, &view));

    // And a form that was opened since is the person's: it is not put over.
    draft(cx, handle, &view, &made);
    click(cx, handle, "schedule-form-save");
    draft(cx, handle, &view, &sketch::of("Every day at 7am check the build", thread_on(None)));
    write_failed(cx, handle, &view, "the disk is full");
    let told = said(cx, &view);
    assert!(told.contains("schedule form: new") && told.contains("check the build") && !told.contains("open PRs"), "{told}");
}

#[gpui_kit::test]
fn a_draft_is_not_given_the_name_of_an_automation_that_was_taken_out_and_left_its_runs_in_the_history(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &a_schedule());
    let (picked, _listening) = listen(cx, &view);
    let made = sketch::of(MESSAGE, thread_on(None));
    // One that was taken out, one that is there, and the runs of a third that did not clash with the draft.
    history(cx, handle, &view, vec![run_of(1, &made.name, 3 * 86_400), run_of(2, "nightly", 3_600), run_of(3, "something-else", 7_200)]);
    draft(cx, handle, &view, &made);
    let told = said(cx, &view);
    assert!(told.contains(&format!("name \"{}-2\" |", made.name)), "the form opens on a name that has no runs: {told}");
    click(cx, handle, "schedule-form-save");
    assert_eq!(saved_name(&picked, 0), format!("{}-2", made.name));

    // Nothing is in the way of a name that nothing left runs under.
    history(cx, handle, &view, vec![run_of(2, "nightly", 3_600)]);
    draft(cx, handle, &view, &made);
    assert!(said(cx, &view).contains(&format!("name {:?} |", made.name)), "{}", said(cx, &view));
}

#[gpui_kit::test]
fn a_history_that_is_read_after_the_draft_moves_a_name_the_form_made_and_leaves_one_that_was_typed(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &a_schedule());
    let (picked, _listening) = listen(cx, &view);
    let made = sketch::of(MESSAGE, thread_on(None));
    // The form opens before the history is read: it has no name to keep clear of yet.
    draft(cx, handle, &view, &made);
    assert!(said(cx, &view).contains(&format!("name {:?} |", made.name)), "{}", said(cx, &view));
    history(cx, handle, &view, vec![run_of(1, &made.name, 3 * 86_400)]);
    click(cx, handle, "schedule-form-save");
    assert_eq!(saved_name(&picked, 0), format!("{}-2", made.name), "Save moves the form's own first name clear of the runs that were read since");

    // A name that a person typed is theirs, even where the history holds it.
    draft(cx, handle, &view, &made);
    type_schedule(cx, handle, &view, "name", &made.name);
    drawn(cx, handle);
    click(cx, handle, "schedule-form-save");
    assert_eq!(saved_name(&picked, 1), made.name);
}

#[gpui_kit::test]
fn a_draft_on_a_named_clock_tells_its_next_runs_on_that_clock_before_anything_is_saved(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &a_schedule());
    let (picked, _listening) = listen(cx, &view);
    let made = sketch::of(MESSAGE, thread_on(None));
    // Runs under the name that the message makes are in the history: the card asks as the Automation that is not saved yet, which has none.
    history(cx, handle, &view, vec![run_of(1, &made.name, 90_000)]);
    draft(cx, handle, &view, &made);
    let told = said(cx, &view);
    let lines: Vec<&str> = told.lines().skip_while(|line| !line.starts_with("    next runs: ")).skip(1).take_while(|line| line.starts_with("      ")).collect();
    assert!(told.contains("    next runs: Next runs, on the clock of Asia/Tokyo:"), "{told}");
    assert_eq!(lines.len(), 3, "{told}");
    assert!(lines.iter().all(|line| line.contains("09:00 +09:00")), "each is a time of the clock the message named: {lines:?}");
    assert!(picked.borrow().is_empty(), "the card is an answer, not a write");
}
