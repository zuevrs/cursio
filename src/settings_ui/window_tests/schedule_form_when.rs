//! The time of an Automation chosen by its KIND (`build171_automation_form_calm`, f2): every few minutes, hourly, daily, weekdays, some days, once, on file change,
//! each with only the fields that kind needs, a line in words that says when it comes next (no date in the order of a machine), and a sentence for a part that cannot
//! be read, under the part and not beside the buttons. What is stored is still the words of the language: the kinds write them and read them back.

use super::*;

/// The kind is chosen as a person chooses it: the chip, then a row of the list.
fn pick_kind(cx: &mut TestAppContext, handle: AnyWindowHandle, row: &'static str) {
    click(cx, handle, "select-schedule-form-when-kind");
    drawn(cx, handle);
    click(cx, handle, row);
}

const DAYS: [&str; 7] = ["mon", "tue", "wed", "thu", "fri", "sat", "sun"];

#[gpui_kit::test]
fn weekdays_shows_a_time_and_no_day_chips_and_some_days_shows_seven_day_chips_and_a_time(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &a_schedule());
    drawn(cx, handle);
    click(cx, handle, "schedule-new");
    let daily = drawn(cx, handle);
    assert!(daily.has("select-schedule-form-when-kind") && daily.has("schedule-form-time"), "a new automation is Daily, at a time: {:?}", daily.0.keys().collect::<Vec<_>>());
    assert!(DAYS.iter().all(|day| !daily.has(&format!("schedule-form-day-{day}"))), "Daily has no days");
    assert!(!daily.has("schedule-form-minutes") && !daily.has("schedule-form-date") && !daily.has("schedule-form-glob"), "and none of the other kinds' fields");

    pick_kind(cx, handle, "schedule-form-when-kind-weekdays");
    let weekdays = drawn(cx, handle);
    assert!(weekdays.has("schedule-form-time"), "Weekdays asks for a time");
    assert!(DAYS.iter().all(|day| !weekdays.has(&format!("schedule-form-day-{day}"))), "and has no day chips: the days are in its name");
    let told = said(cx, &view);
    assert!(told.contains("when \"weekdays 09:00\"") && told.contains("when kind: Weekdays | time \"09:00\""), "{told}");

    pick_kind(cx, handle, "schedule-form-when-kind-some-days");
    let some = drawn(cx, handle);
    for day in DAYS {
        assert!(some.has(&format!("schedule-form-day-{day}")), "{day}: Some days has a chip for each day");
    }
    assert!(some.has("schedule-form-time"), "and a time");
    // The chips are in a row of their own that the time follows, and the first is Monday.
    assert!(some.at("schedule-form-day-mon").x < some.at("schedule-form-day-sun").x || some.at("schedule-form-day-mon").y < some.at("schedule-form-day-sun").y, "Monday first");
    click(cx, handle, "schedule-form-day-thu");
    let told = said(cx, &view);
    assert!(told.contains("when \"weekly mon,thu 09:00\"") && told.contains("days mon,thu"), "a press on a day writes it into the words: {told}");

    // The kinds that have one field or none.
    pick_kind(cx, handle, "schedule-form-when-kind-every-few-minutes");
    let often = drawn(cx, handle);
    assert!(often.has("schedule-form-minutes") && !often.has("schedule-form-time"), "every few minutes asks for a number of minutes and no time of day");
    assert!(said(cx, &view).contains("when \"every 30m\""));
    pick_kind(cx, handle, "schedule-form-when-kind-hourly");
    let hourly = drawn(cx, handle);
    assert!(!hourly.has("schedule-form-minutes") && !hourly.has("schedule-form-time") && !hourly.has("schedule-form-day-mon"), "hourly asks for nothing");
    assert!(said(cx, &view).contains("when \"every 1h\""));
    pick_kind(cx, handle, "schedule-form-when-kind-once");
    let once = drawn(cx, handle);
    assert!(once.has("schedule-form-date") && once.has("schedule-form-time"), "once asks for a date and a time");
    pick_kind(cx, handle, "schedule-form-when-kind-on-file-change");
    let change = drawn(cx, handle);
    assert!(change.has("schedule-form-glob") && !change.has("schedule-form-time") && !change.has("schedule-form-date"), "on file change asks for the files");
    assert!(said(cx, &view).contains("when \"on file_changed \\\"src/**\\\"\""), "{}", said(cx, &view));
}

#[gpui_kit::test]
fn the_next_run_is_said_as_a_day_and_a_time_with_the_clock_and_has_no_date_in_the_order_of_a_machine(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &a_schedule());
    drawn(cx, handle);
    click(cx, handle, "schedule-new");
    type_schedule(cx, handle, &view, "when", "at 2031-06-15 09:00");
    let open = drawn(cx, handle);
    let told = said(cx, &view);
    let line = told.lines().find_map(|line| line.trim().strip_prefix("when line: ")).unwrap_or_else(|| panic!("the form says its line: {told}"));
    assert!(line.starts_with("Next: Sun 15 Jun 2031, 09:00 (") && line.ends_with(')'), "a day, a date, a time and the clock it is on: {line}");
    assert!(!line.contains("2031-06-15") && !line.contains("+0"), "no date of a machine, no offset of one: {line}");
    assert!(told.contains("when kind: Once | date \"2031-06-15\" | time \"09:00\""), "the moment is read back into Once: {told}");
    assert!(open.has("schedule-form-date") && open.at("schedule-form-when-check").y >= open.at("schedule-form-date").bottom(), "the line is under the fields of the time");
    // Mended to the NEW fact (his A1455: the runs to come are told under When, behind no press), not loosened: a moment that is ahead has the one run, under the line of the time.
    let next = open.at("schedule-form-next");
    assert!(next.y >= open.at("schedule-form-when-check").bottom() - 1.0 && next.bottom() <= open.at("schedule-form-more").y, "the runs to come are under the line of the time and over More options");
    assert!(told.contains("    next runs: Next runs, on the clock of "), "the clock that they are told on is named: {told}");
}

#[gpui_kit::test]
fn a_time_that_is_refused_puts_its_sentence_under_the_when_field_and_not_beside_the_buttons(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &a_schedule());
    let (picked, _listening) = listen(cx, &view);
    drawn(cx, handle);
    click(cx, handle, "schedule-new");
    type_schedule(cx, handle, &view, "name", "tidy");
    type_schedule(cx, handle, &view, "agent", "claude");
    type_schedule(cx, handle, &view, "time", "25:00");
    let open = drawn(cx, handle);
    let told = said(cx, &view);
    assert!(told.contains("when line: A time like 09:00."), "the sentence is the line of the part that is wrong: {told}");
    let (time, line, save) = (open.at("schedule-form-time"), open.at("schedule-form-when-check"), open.at("schedule-form-save"));
    assert!(line.y >= time.bottom() && line.bottom() <= save.y, "it is under the field of the time and over the foot: {time:?} {line:?} {save:?}");
    // A press on Save writes nothing, and says it in the same place.
    click(cx, handle, "schedule-form-save");
    assert!(picked.borrow().is_empty(), "a time that cannot be read is not saved: {:?}", picked.borrow());
    let told = said(cx, &view);
    assert!(told.contains("when line: A time like 09:00.") && told.contains("note: A time like 09:00."), "{told}");
    // The minutes are told as Muxin tells them, under their own field.
    pick_kind(cx, handle, "schedule-form-when-kind-every-few-minutes");
    type_schedule(cx, handle, &view, "minutes", "75");
    let told = said(cx, &view);
    assert!(told.contains("when line: Every 1 to 59 minutes."), "{told}");
    let again = drawn(cx, handle);
    assert!(again.at("schedule-form-when-check").y >= again.at("schedule-form-minutes").bottom(), "under the minutes");
    // Mended, the line says when it comes next again and Save writes the words.
    type_schedule(cx, handle, &view, "minutes", "15");
    drawn(cx, handle);
    click(cx, handle, "schedule-form-save");
    assert_eq!(
        *picked.borrow(),
        [Pick::AddSchedule(ScheduleFields { name: "tidy".into(), when: "every 15m".into(), agent: Some("claude".into()), ..Default::default() })],
        "what the kind says is what is saved"
    );
}

#[gpui_kit::test]
fn a_time_that_is_typed_is_read_back_into_its_kind_and_one_that_no_kind_says_stays_as_typed_under_more_options(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &a_schedule());
    drawn(cx, handle);
    click(cx, handle, "schedule-new");
    for (typed, kind) in [
        ("weekly mon,thu 10:00", "when kind: Some days | days mon,thu | time \"10:00\""),
        ("every 20m", "when kind: Every few minutes | minutes \"20\""),
        ("Daily 9:30", "when kind: Daily | time \"9:30\""),
        ("on file_changed \"docs/**\"", "when kind: On file change | files \"docs/**\""),
    ] {
        type_schedule(cx, handle, &view, "when", typed);
        let told = said(cx, &view);
        assert!(told.contains(kind) && told.contains("more options: shut"), "{typed}: {told}");
    }
    // What was typed is what stays: it is not rewritten into the kind's own words while it is typed.
    assert!(said(cx, &view).contains("when \"on file_changed \\\"docs/**\\\"\""));
    // Words that no kind says are the eighth kind, and are shown where they are typed.
    for typed in ["every 2h", "daily 09:00,18:00", "0 9 * * 1-5", "on file_changed \"src/**\" debounce 10s"] {
        type_schedule(cx, handle, &view, "when", typed);
        let open = drawn(cx, handle);
        let told = said(cx, &view);
        assert!(told.contains("when kind: Type it yourself") && told.contains("more options: open"), "{typed}: {told}");
        assert!(open.has("schedule-form-when") && open.has("schedule-form-label-typed-when"), "{typed}: the words are typed under More options");
        assert!(!open.has("schedule-form-time") && !open.has("schedule-form-minutes"), "{typed}: and no part fields that would say less than they do");
    }
}
