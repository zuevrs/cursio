//! An Automation that runs once (R13), in the window: the pill `Once` of the form writes tomorrow at nine, the line under the field says the one time, a moment that
//! has gone by or is too far ahead is told and not saved, and the list says `Once, 6 Nov 09:00` before the run and `Ran once, 6 Nov 09:00` after it.
//! The clock is the wall clock of the test, so every date here is worked out from it (tomorrow, yesterday) and none is written down.

use super::*;
use crate::runs::{Run, Status};
use crate::schedule_words::unix_now;
use crate::zone::{DAY, Zone, civil_from_days};

/// A day on this computer's clock, `days` from today: as the language writes it (`2026-11-06`) and as a list says it at nine (`6 Nov 09:00`, with
/// the year when it is not this year's).
fn day(days: i64) -> (String, String) {
    let today = Zone::local().local_of(unix_now()).div_euclid(DAY);
    let (year, month, date) = civil_from_days(today + days);
    let this_year = civil_from_days(today).0;
    let name = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"][month as usize - 1];
    let said = if year == this_year { format!("{date} {name} 09:00") } else { format!("{date} {name} {year} 09:00") };
    (format!("{year:04}-{month:02}-{date:02}"), said)
}

fn once(when: &str, more: &str) -> Config {
    Config::parse(&format!("[[schedule]]\nname = \"remind\"\nwhen = \"{when}\"\ncommand = \"make\"\nproject = \"~/app\"\n{more}")).unwrap()
}

#[gpui_kit::test]
fn the_pill_once_writes_tomorrow_at_nine_and_the_line_under_the_field_says_the_one_time(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &a_schedule());
    let (picked, _listening) = listen(cx, &view);
    drawn(cx, handle);
    click(cx, handle, "schedule-new");
    let open = drawn(cx, handle);
    assert!(open.has("schedule-form-time-once"), "the pill is there; what is: {:?}", open.0.keys().collect::<Vec<_>>());
    let last = open.at("schedule-form-time-change");
    let pill = open.at("schedule-form-time-once");
    assert!(pill.w > 0.0 && pill.h > 0.0, "{pill:?}");
    assert!(pill.x > last.x || pill.y > last.y, "it stands after the pills that were there: {last:?} {pill:?}");
    for (field, text) in [("name", "remind"), ("agent", "claude")] {
        type_schedule(cx, handle, &view, field, text);
    }
    click(cx, handle, "schedule-form-time-once");
    let (tomorrow, _) = day(1);
    let told = said(cx, &view);
    assert!(told.contains(&format!("when \"at {tomorrow} 09:00\"")), "{told}");
    assert!(told.contains("when comes next, 1 time:"), "{told}");
    let listed = told.lines().filter(|line| line.starts_with("      ") && line.contains("(in ")).count();
    assert_eq!(listed, 1, "one moment is one line: {told}");
    assert!(!told.contains("when is wrong"), "{told}");
    drawn(cx, handle);
    click(cx, handle, "schedule-form-save");
    assert_eq!(
        *picked.borrow(),
        [Pick::AddSchedule(ScheduleFields {
            name: "remind".into(),
            when: format!("at {tomorrow} 09:00"),
            agent: Some("claude".into()),
            ..Default::default()
        })]
    );
}

#[gpui_kit::test]
fn a_moment_that_has_gone_by_or_is_too_far_ahead_is_told_under_the_field_and_is_not_saved(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &a_schedule());
    let (picked, _listening) = listen(cx, &view);
    drawn(cx, handle);
    click(cx, handle, "schedule-new");
    for (field, text) in [("name", "late"), ("agent", "claude")] {
        type_schedule(cx, handle, &view, field, text);
    }
    let (yesterday, _) = day(-1);
    type_schedule(cx, handle, &view, "when", &format!("at {yesterday} 09:00"));
    let told = said(cx, &view);
    assert!(told.contains(&format!("when is wrong: \"at {yesterday} 09:00\": ")) && told.contains("gone by."), "{told}");
    drawn(cx, handle);
    click(cx, handle, "schedule-form-save");
    assert!(picked.borrow().is_empty(), "a moment that has gone by is not written: {:?}", picked.borrow());
    assert!(said(cx, &view).contains(&format!("note: Not read: \"at {yesterday} 09:00\": ")), "{}", said(cx, &view));

    // A date that the calendar does not have is told at its own part, as the language says it.
    type_schedule(cx, handle, &view, "when", "at 2027-02-30 09:00");
    assert!(said(cx, &view).contains("when is wrong: \"at 2027-02-30 09:00\": February 2027 has no day 30."));
    // So is a moment that is more than ten years ahead.
    type_schedule(cx, handle, &view, "when", "at 2099-01-01 09:00");
    assert!(said(cx, &view).contains("when is wrong: \"at 2099-01-01 09:00\": that is more than ten years ahead."));
    drawn(cx, handle);
    click(cx, handle, "schedule-form-save");
    assert!(picked.borrow().is_empty());
    // And a minute that is not one.
    type_schedule(cx, handle, &view, "when", "at 2030-01-01 09:60");
    assert!(said(cx, &view).contains("`60` is not a minute (two digits, 00 to 59)."));
}

#[gpui_kit::test]
fn the_list_says_once_for_a_moment_that_is_ahead(cx: &mut TestAppContext) {
    let (tomorrow, tomorrow_said) = day(1);
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &once(&format!("at {tomorrow} 09:00"), ""));
    drawn(cx, handle);
    let told = said(cx, &view);
    assert!(told.contains(&format!("| Once, {tomorrow_said} | next ")), "{told}");
    assert!(!told.contains("Ran once"), "{told}");
}

#[gpui_kit::test]
fn the_list_says_ran_once_for_an_entry_that_is_told_done(cx: &mut TestAppContext) {
    // The key is the scheduler's word that the moment has been used, and it is read whatever the history has.
    let (yesterday, yesterday_said) = day(-1);
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &once(&format!("at {yesterday} 09:00"), &format!("done = \"at {yesterday} 09:00\"\n")));
    drawn(cx, handle);
    let told = said(cx, &view);
    assert!(told.contains(&format!("| Ran once, {yesterday_said} | next Never | last Not run yet")), "{told}");
}

#[gpui_kit::test]
fn the_list_says_ran_once_for_a_moment_that_has_a_run_in_the_history(cx: &mut TestAppContext) {
    // The history is the second word, for an entry whose key was not written.
    let (yesterday, yesterday_said) = day(-1);
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &once(&format!("at {yesterday} 09:00"), ""));
    let spec = crate::schedule::Spec::parse(&format!("at {yesterday} 09:00")).unwrap();
    let at = crate::schedule::instant_of(&spec, &Zone::local()).expect("an instant");
    let run = Run { id: 1, schedule: "remind".into(), started: at, finished: Some(at + 7), status: Status::Done, why: "schedule".into(), seats: Vec::new(), note: None, read: true };
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, _| view.set_schedule_history(vec![run]))).expect("the window is open");
    drawn(cx, handle);
    let told = said(cx, &view);
    assert!(told.contains(&format!("| Ran once, {yesterday_said} | next Never | last Done ")), "{told}");
}

#[gpui_kit::test]
fn a_moment_that_has_gone_by_and_was_not_used_is_said_as_once_and_not_as_ran(cx: &mut TestAppContext) {
    // Nothing ran: the scheduler makes it up (inside twelve hours) or tells that it was missed, and the list does not say that it ran.
    let (yesterday, yesterday_said) = day(-1);
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &once(&format!("at {yesterday} 09:00"), ""));
    drawn(cx, handle);
    let told = said(cx, &view);
    assert!(told.contains(&format!("| Once, {yesterday_said} | next ")) && !told.contains("Ran once"), "{told}");
}

#[gpui_kit::test]
fn a_moment_that_is_edited_opens_the_form_with_its_words_and_the_pill_lit(cx: &mut TestAppContext) {
    let (tomorrow, _) = day(1);
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &once(&format!("at {tomorrow} 09:00"), ""));
    drawn(cx, handle);
    click(cx, handle, "schedule-row-1");
    click(cx, handle, "schedule-edit-remind");
    let told = said(cx, &view);
    assert!(told.contains(&format!("when \"at {tomorrow} 09:00\"")), "{told}");
    assert!(told.contains("when comes next, 1 time:"), "{told}");
    assert!(drawn(cx, handle).has("schedule-form-time-once"));
}

/// The form of an Automation under 520 points (b927): Name stood beside When with 190 points of its own, so at 410 what was left to the field of the
/// time was about 160, and the one moment that the pill `Once` writes (`at 2026-11-06 09:00`) was cut to `at 2026-11-06 09:0`. Under 520 the two are
/// on two lines and When is as wide as the form; from 520 they stand side by side, as they did.
#[gpui_kit::test]
fn under_520_points_name_and_when_are_on_two_lines_and_when_has_the_width_of_the_form(cx: &mut TestAppContext) {
    use super::welcome_settings::narrow;
    let (_guard, handle, _view) = settings_window(cx, Page::Schedules, &a_schedule());
    drawn(cx, handle);
    click(cx, handle, "schedule-new");
    click(cx, handle, "schedule-form-time-once");
    for width in [519.0, 410.0, 300.0] {
        let boxes = narrow(cx, handle, width, 836.0);
        let (name, when, form) = (boxes.at("schedule-form-name"), boxes.at("schedule-form-when"), boxes.at("schedule-form"));
        assert!(when.y >= name.bottom(), "at {width} When is under Name: {name:?} {when:?}");
        assert!(when.x >= form.x - 0.5 && when.right() <= form.right() + 0.5 && when.w >= form.w - 1.0, "at {width} When has the width of the form: {when:?} in {form:?}");
    }
    for width in [520.0, 860.0] {
        let boxes = narrow(cx, handle, width, 836.0);
        let (name, when) = (boxes.at("schedule-form-name"), boxes.at("schedule-form-when"));
        assert!(same(name.y, when.y) && when.x >= name.right(), "at {width} they stand side by side: {name:?} {when:?}");
    }
}
