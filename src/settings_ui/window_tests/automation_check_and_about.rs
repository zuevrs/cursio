//! The two lines of the form of an Automation that are optional: the free check under More options (`only_if`) and, after it, the line of what the Automation is for (`about`). What a script
//! types into them, what the form opens with when it changes an Automation that has them, and what Save writes, a blank line being none.

use super::*;

const WITH_CHECK: &str = "[[schedule]]\nname = \"nightly\"\nwhen = \"daily 03:00\"\ncommand = \"make\"\nonly_if = \"git status --short\"\n";

#[gpui_kit::test]
fn the_check_is_an_option_that_a_script_types_into_and_save_writes_and_a_blank_one_is_not_written(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &a_schedule());
    let (picked, _listening) = listen(cx, &view);
    drawn(cx, handle);
    click(cx, handle, "schedule-new");
    let shut = drawn(cx, handle);
    assert!(!shut.has("schedule-form-check"), "the check is an option: it is under More options, which is shut");
    for (field, text) in [("name", "tidy"), ("when", "daily 09:00"), ("agent", "claude"), ("check", "git status --short")] {
        type_schedule(cx, handle, &view, field, text);
    }
    let open = drawn(cx, handle);
    assert!(open.has("schedule-form-check") && open.has("schedule-form-check-note"), "the options are opened for the check that is typed");
    assert!(said(cx, &view).contains("check first \"git status --short\""), "{}", said(cx, &view));
    click(cx, handle, "schedule-form-save");
    assert_eq!(
        *picked.borrow(),
        [Pick::AddSchedule(ScheduleFields {
            name: "tidy".into(),
            when: "daily 09:00".into(),
            agent: Some("claude".into()),
            only_if: Some("git status --short".into()),
            ..Default::default()
        })]
    );

    // A check of blanks is none, and a form that is opened again begins without the last one.
    click(cx, handle, "schedule-new");
    assert!(said(cx, &view).contains("check first \"\""), "a new form has no check: {}", said(cx, &view));
    for (field, text) in [("name", "plain"), ("when", "daily 09:00"), ("agent", "claude"), ("check", "   ")] {
        type_schedule(cx, handle, &view, field, text);
    }
    drawn(cx, handle);
    click(cx, handle, "schedule-form-save");
    assert_eq!(
        picked.borrow()[1],
        Pick::AddSchedule(ScheduleFields { name: "plain".into(), when: "daily 09:00".into(), agent: Some("claude".into()), ..Default::default() })
    );
}

#[gpui_kit::test]
fn an_automation_that_has_a_check_opens_with_it_and_with_its_options_open_and_a_change_keeps_it(cx: &mut TestAppContext) {
    let config = Config::parse(WITH_CHECK).unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &config);
    let (picked, _listening) = listen(cx, &view);
    drawn(cx, handle);
    click(cx, handle, "schedule-row-1");
    click(cx, handle, "schedule-edit-nightly");
    let open = drawn(cx, handle);
    assert!(open.has("schedule-form-check"), "the options hold something that was set, so they are open");
    assert!(said(cx, &view).contains("check first \"git status --short\""), "{}", said(cx, &view));
    type_schedule(cx, handle, &view, "when", "weekdays 18:30");
    drawn(cx, handle);
    click(cx, handle, "schedule-form-save");
    // MENDED to the NEW fact, not loosened: a Save of a form that is open on an entry says which entry it stood on (`was`), so that the write can find out whether the file still says it.
    assert_eq!(
        *picked.borrow(),
        [Pick::UpdateScheduleFrom {
            name: "nightly".into(),
            was: ScheduleFields::of_entry(&config.schedules.list[0]),
            fields: ScheduleFields {
                name: "nightly".into(),
                when: "weekdays 18:30".into(),
                command: Some("make".into()),
                only_if: Some("git status --short".into()),
                ..Default::default()
            },
        }]
    );
}

#[gpui_kit::test]
fn a_line_of_what_it_is_for_sits_under_the_name_and_save_writes_it_and_a_blank_one_is_not_written(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &a_schedule());
    let (picked, _listening) = listen(cx, &view);
    drawn(cx, handle);
    click(cx, handle, "schedule-new");
    let form = drawn(cx, handle);
    assert!(form.has("schedule-form-about"), "the line is drawn with the name, not under More options");
    for (field, text) in [("name", "tidy"), ("about", " Checks the tests each night "), ("when", "daily 09:00"), ("agent", "claude")] {
        type_schedule(cx, handle, &view, field, text);
    }
    assert!(said(cx, &view).contains("what it is for \" Checks the tests each night \""), "{}", said(cx, &view));
    click(cx, handle, "schedule-form-save");
    assert_eq!(
        *picked.borrow(),
        [Pick::AddSchedule(ScheduleFields {
            name: "tidy".into(),
            when: "daily 09:00".into(),
            agent: Some("claude".into()),
            about: Some("Checks the tests each night".into()),
            ..Default::default()
        })]
    );

    // A line of blanks is none.
    click(cx, handle, "schedule-new");
    for (field, text) in [("name", "plain"), ("about", "  "), ("when", "daily 09:00"), ("agent", "claude")] {
        type_schedule(cx, handle, &view, field, text);
    }
    drawn(cx, handle);
    click(cx, handle, "schedule-form-save");
    assert_eq!(
        picked.borrow()[1],
        Pick::AddSchedule(ScheduleFields { name: "plain".into(), when: "daily 09:00".into(), agent: Some("claude".into()), ..Default::default() })
    );
}

#[gpui_kit::test]
fn the_open_row_says_what_an_automation_is_for_in_its_owners_words_and_a_change_keeps_the_line(cx: &mut TestAppContext) {
    let config = Config::parse(
        "[[schedule]]\nname = \"nightly\"\nwhen = \"daily 03:00\"\ncommand = \"make\"\nabout = \"Builds the docs for the site\"\n[[schedule]]\nname = \"plain\"\nwhen = \"daily 04:00\"\ncommand = \"make\"\n",
    )
    .unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &config);
    let (picked, _listening) = listen(cx, &view);
    let shut = drawn(cx, handle);
    assert!(!shut.has("schedule-about-1"), "a row at rest says nothing of it");
    click(cx, handle, "schedule-row-1");
    assert!(drawn(cx, handle).has("schedule-about-1"), "the open row says what it is for");
    click(cx, handle, "schedule-row-2");
    let two = drawn(cx, handle);
    assert!(!two.has("schedule-about-2"), "an Automation with no line shows none, open or not");

    click(cx, handle, "schedule-row-1");
    click(cx, handle, "schedule-edit-nightly");
    drawn(cx, handle);
    assert!(said(cx, &view).contains("what it is for \"Builds the docs for the site\""), "the form opens with the line: {}", said(cx, &view));
    type_schedule(cx, handle, &view, "when", "weekdays 18:30");
    drawn(cx, handle);
    click(cx, handle, "schedule-form-save");
    // MENDED to the NEW fact, not loosened: a Save of a form that is open on an entry says which entry it stood on (`was`), so that the write can find out whether the file still says it.
    assert_eq!(
        *picked.borrow(),
        [Pick::UpdateScheduleFrom {
            name: "nightly".into(),
            was: ScheduleFields::of_entry(&config.schedules.list[0]),
            fields: ScheduleFields {
                name: "nightly".into(),
                when: "weekdays 18:30".into(),
                command: Some("make".into()),
                about: Some("Builds the docs for the site".into()),
                ..Default::default()
            },
        }]
    );
}
