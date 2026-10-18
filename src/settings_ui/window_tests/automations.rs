use super::*;

#[gpui_kit::test]
fn a_schedule_is_made_in_the_form_once_its_time_is_one_and_a_wrong_one_is_told_and_not_saved(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &a_schedule());
    let (picked, _listening) = listen(cx, &view);
    let shut = drawn(cx, handle);
    assert!(shut.has("schedule-new") && shut.has("schedule-more-1"), "a row has one list for what can be done to it");
    assert!(!shut.has("schedule-edit-nightly") && !shut.has("schedule-delete-nightly"), "whose items are not there while it is closed");
    assert!(!shut.has("schedule-form"), "the form is not there until it is asked for");
    assert!(said(cx, &view).contains("schedule form: closed"));

    click(cx, handle, "schedule-new");
    let open = drawn(cx, handle);
    for name in [
        "schedule-form",
        "schedule-form-name",
        "schedule-form-when",
        "schedule-form-project",
        "schedule-form-agent",
        "schedule-form-prompt",
        "schedule-form-overlap",
        "schedule-form-save",
        "schedule-form-cancel",
    ] {
        assert!(open.has(name), "{name} is not in the form; what is: {:?}", open.0.keys().collect::<Vec<_>>());
    }
    assert!(!open.has("schedule-form-command"), "a new schedule starts an agent, so no command is asked for");
    assert!(!open.has("schedule-new"), "the form has a title of its own: the button that opened it is not drawn beside it");
    assert!(open.at("schedule-form").bottom() <= open.at("schedule-more-1").y, "and the form is over the list");

    // A time that is a time lists when it comes, on the clock of this computer.
    for (field, text) in [("name", "tidy"), ("when", "daily 09:00"), ("agent", "claude"), ("prompt", "Review it.")] {
        type_schedule(cx, handle, &view, field, text);
    }
    let told = said(cx, &view);
    assert!(told.contains("schedule form: new") && told.contains("name \"tidy\" | when \"daily 09:00\" | starts agent"), "{told}");
    let listed = told.lines().filter(|line| line.starts_with("      ") && line.contains("(in ")).count();
    assert!(told.contains("when comes next, 5 times:") && listed == 5, "{told}");
    let times = drawn(cx, handle);
    assert!(times.has("schedule-form-when-check"), "the lines are under the time");
    click(cx, handle, "schedule-form-save");
    assert_eq!(
        *picked.borrow(),
        [Pick::AddSchedule(ScheduleFields {
            name: "tidy".into(),
            when: "daily 09:00".into(),
            agent: Some("claude".into()),
            prompt: Some("Review it.".into()),
            ..Default::default()
        })]
    );
    assert!(said(cx, &view).contains("schedule form: closed"), "saved: the form is put away");

    // A time that is not one says where, and Save does not write it.
    click(cx, handle, "schedule-new");
    for (field, text) in [("name", "again"), ("when", "sometimes"), ("agent", "claude")] {
        type_schedule(cx, handle, &view, field, text);
    }
    assert!(said(cx, &view).contains("when is wrong: \"sometimes\" is not a time. Try every 30m or weekdays 09:00."));
    drawn(cx, handle);
    click(cx, handle, "schedule-form-save");
    assert_eq!(picked.borrow().len(), 1, "nothing more was picked");
    assert!(said(cx, &view).contains("note: Not read: \"sometimes\" is not a time. Try every 30m or weekdays 09:00."));

    // A name that is another schedule's is refused, whatever the time.
    for (field, text) in [("name", "Nightly"), ("when", "daily 09:00")] {
        type_schedule(cx, handle, &view, field, text);
    }
    drawn(cx, handle);
    click(cx, handle, "schedule-form-save");
    assert_eq!(picked.borrow().len(), 1);
    assert!(said(cx, &view).contains("note: An automation called Nightly is there already"));

    // Cancel puts the form away with what was typed.
    drawn(cx, handle);
    click(cx, handle, "schedule-form-cancel");
    assert!(said(cx, &view).contains("schedule form: closed"));
    assert!(!drawn(cx, handle).has("schedule-form"));
}

#[gpui_kit::test]
fn edit_opens_the_form_with_what_the_schedule_says_and_delete_takes_two_presses(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &a_schedule());
    let (picked, _listening) = listen(cx, &view);
    drawn(cx, handle);
    click(cx, handle, "schedule-more-1");
    click(cx, handle, "schedule-edit-nightly");
    let told = said(cx, &view);
    assert!(told.contains("schedule form: changing nightly"), "{told}");
    assert!(
        told.contains("name \"nightly\" | when \"daily 03:00\" | starts command | project \"~/app\" | agent \"\" | prompt \"\" | command \"make\" | overlap skip"),
        "{told}"
    );
    let open = drawn(cx, handle);
    assert!(open.has("schedule-form-command") && !open.has("schedule-form-agent"), "a command is what it starts");

    type_schedule(cx, handle, &view, "when", "weekdays 18:30");
    drawn(cx, handle);
    click(cx, handle, "schedule-form-overlap-queue");
    drawn(cx, handle);
    click(cx, handle, "schedule-form-save");
    assert_eq!(
        *picked.borrow(),
        [Pick::UpdateSchedule {
            name: "nightly".into(),
            fields: ScheduleFields {
                name: "nightly".into(),
                when: "weekdays 18:30".into(),
                command: Some("make".into()),
                project: Some("~/app".into()),
                queue: true,
                ..Default::default()
            },
        }]
    );

    // The Delete of the row's list asks, and the row says what its own Delete will do; Keep puts the question away.
    drawn(cx, handle);
    click(cx, handle, "schedule-more-1");
    click(cx, handle, "schedule-delete-nightly");
    assert_eq!(picked.borrow().len(), 1, "one press is not enough");
    assert!(said(cx, &view).contains("delete asked once: nightly"));
    let asked = drawn(cx, handle);
    assert!(asked.has("schedule-delete-sure-nightly") && asked.has("schedule-keep-1"), "the row asks, and offers the way back");
    click(cx, handle, "schedule-keep-1");
    assert!(!said(cx, &view).contains("delete asked once"), "Keep takes the question back");
    assert!(!drawn(cx, handle).has("schedule-delete-sure-nightly"));
    assert_eq!(picked.borrow().len(), 1, "and nothing was deleted");

    // Asked again, the second press does it.
    click(cx, handle, "schedule-more-1");
    click(cx, handle, "schedule-delete-nightly");
    drawn(cx, handle);
    click(cx, handle, "schedule-delete-sure-nightly");
    assert_eq!(picked.borrow().last(), Some(&Pick::ForgetSchedule("nightly".into())));
    assert_eq!(picked.borrow().len(), 2);
}


#[gpui_kit::test]
fn the_empty_schedules_page_keeps_its_words_and_offers_four_templates_that_open_the_form_filled_in(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    let page = drawn(cx, handle);
    assert!(page.has("schedules-open-config") && page.has("schedule-new") && page.has("schedules-empty"), "what the page said before is still there");
    assert!(!page.has("schedule-glance-active") && !page.has("schedule-switch-1"), "no strip and no row without a schedule");
    let (triage, tests) = (page.at("schedule-tpl-triage"), page.at("schedule-tpl-tests"));
    let (health, changelog) = (page.at("schedule-tpl-health"), page.at("schedule-tpl-changelog"));
    assert!(triage.y >= page.at("schedules-open-config").bottom(), "the templates follow the words and the button to the file");
    assert!(same(triage.y, tests.y) && same(health.y, changelog.y) && health.y >= triage.bottom(), "two rows");
    assert!(triage.right() <= tests.x && health.right() <= changelog.x && same(triage.x, health.x) && same(tests.x, changelog.x), "of two columns");
    assert!(same(triage.w, tests.w) && same(health.w, changelog.w) && same(triage.w, health.w), "of one width");
    assert!(changelog.bottom() <= page.at("settings-body").bottom(), "all of it in the first screen");
    let told = said(cx, &view);
    assert!(told.contains("schedules: 0, refused 0"), "{told}");
    assert!(told.contains("templates: Morning triage, Nightly test sweep, Repo health check, Weekly changelog"), "{told}");

    // A command: the form opens with the name, the time and the command, and the cards are put away while it is open.
    click(cx, handle, "schedule-tpl-tests");
    let told = said(cx, &view);
    assert!(told.contains("schedule form: new") && !told.contains("templates:"), "{told}");
    assert!(
        told.contains("name \"nightly-test-sweep\" | when \"daily 02:00\" | starts command | project \"\" | agent \"\" | prompt \"\" | command \"cargo test\" | overlap skip"),
        "{told}"
    );
    let open = drawn(cx, handle);
    assert!(open.has("schedule-form-command") && !open.has("schedule-tpl-triage") && open.has("schedules-open-config"));
    assert!(!open.has("schedules-empty"), "No automations yet is not left under the form that makes the first one");

    // Cancel brings the cards back, and an agent's card fills in the agent and what it is asked.
    click(cx, handle, "schedule-form-cancel");
    let again = drawn(cx, handle);
    assert!(again.has("schedule-tpl-triage") && !again.has("schedule-form"), "the form is put away, and the cards are back");
    assert!(again.has("schedules-empty") && again.has("schedule-new"), "and what the page says of itself, and its button");
    click(cx, handle, "schedule-tpl-triage");
    let told = said(cx, &view);
    let asked = "Summarize open PRs and failing checks";
    assert!(
        told.contains(&format!("name \"morning-triage\" | when \"weekdays 09:00\" | starts agent | project \"\" | agent \"claude\" | prompt \"{asked}\" | command \"\"")),
        "{told}"
    );
    drawn(cx, handle);
    click(cx, handle, "schedule-form-save");
    assert_eq!(
        *picked.borrow(),
        [Pick::AddSchedule(ScheduleFields {
            name: "morning-triage".into(),
            when: "weekdays 09:00".into(),
            agent: Some("claude".into()),
            prompt: Some(asked.into()),
            ..Default::default()
        })]
    );
}

#[gpui_kit::test]
fn the_form_has_pills_for_the_time_and_for_what_starts_and_a_click_on_one_fills_its_field(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &a_schedule());
    let (picked, _listening) = listen(cx, &view);
    drawn(cx, handle);
    click(cx, handle, "schedule-new");
    let open = drawn(cx, handle);
    for id in ["30m", "hourly", "daily", "weekdays", "change"] {
        assert!(open.has(&format!("schedule-form-time-{id}")), "{id}");
    }
    for id in ["claude", "codex", "omp"] {
        assert!(open.has(&format!("schedule-form-aim-{id}")), "{id}: an agent's field is offered agents");
    }
    for id in ["cargo-test", "git-status"] {
        assert!(!open.has(&format!("schedule-form-aim-{id}")), "{id}: and not the commands, which would be taken for agents");
    }
    let (when, check, time) = (open.at("schedule-form-when"), open.at("schedule-form-when-check"), open.at("schedule-form-time-30m"));
    assert!(time.y >= when.bottom() && time.bottom() <= check.y, "the times are under the field for the time and over the lines about it");
    let (prompt, project, aim) = (open.at("schedule-form-prompt"), open.at("schedule-form-project"), open.at("schedule-form-aim-claude"));
    assert!(aim.y >= prompt.bottom() && aim.bottom() <= project.y, "what starts is under the field for it and over the folder");
    assert!(open.at("schedule-form-time-change").right() <= open.at("schedule-form").right(), "a row that is inside the card");
    assert!(open.at("schedule-form-save").bottom() <= open.at("settings-body").bottom(), "Save is in the first screen");

    // One click writes the time, and the lines under it say what it comes to.
    click(cx, handle, "schedule-form-time-weekdays");
    let told = said(cx, &view);
    assert!(told.contains("when \"weekdays 09:00\"") && told.contains("when comes next, 5 times:"), "{told}");
    drawn(cx, handle);
    click(cx, handle, "schedule-form-time-change");
    let told = said(cx, &view);
    assert!(told.contains("when is an event: When files that match src/** change"), "{told}");

    // The kind is chosen first, and the pills are the ones of that kind: commands under a command's field, and no agent among them.
    drawn(cx, handle);
    click(cx, handle, "schedule-form-starts-command");
    let command = drawn(cx, handle);
    assert!(command.has("schedule-form-command") && !command.has("schedule-form-agent"), "a command is what it starts now");
    for id in ["cargo-test", "git-status"] {
        assert!(command.has(&format!("schedule-form-aim-{id}")), "{id}: a command's field is offered commands");
    }
    for id in ["claude", "codex", "omp"] {
        assert!(!command.has(&format!("schedule-form-aim-{id}")), "{id}: and no agent");
    }
    click(cx, handle, "schedule-form-aim-cargo-test");
    let told = said(cx, &view);
    assert!(told.contains("starts command") && told.contains("command \"cargo test\""), "{told}");
    drawn(cx, handle);
    click(cx, handle, "schedule-form-starts-agent");
    drawn(cx, handle);
    click(cx, handle, "schedule-form-aim-codex");
    let told = said(cx, &view);
    assert!(told.contains("starts agent") && told.contains("agent \"codex\"") && told.contains("command \"cargo test\""), "{told}");
    let agent = drawn(cx, handle);
    assert!(agent.has("schedule-form-agent") && !agent.has("schedule-form-command"), "and an agent again");

    // What the pills wrote is saved as it is.
    type_schedule(cx, handle, &view, "name", "tidy");
    drawn(cx, handle);
    click(cx, handle, "schedule-form-save");
    assert_eq!(
        *picked.borrow(),
        [Pick::AddSchedule(ScheduleFields {
            name: "tidy".into(),
            when: "on file_changed \"src/**\"".into(),
            agent: Some("codex".into()),
            ..Default::default()
        })]
    );
}

/// The fields had a hint for a label, which went as soon as something was typed, and the button that opened the form stood over a
/// heading of the same words. A label over each field stays, and the form has one title.
#[gpui_kit::test]
fn the_form_has_one_title_and_a_label_over_each_field_that_stays_when_the_field_is_filled(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &a_schedule());
    drawn(cx, handle);
    click(cx, handle, "schedule-new");
    let open = drawn(cx, handle);
    assert!(!open.has("schedule-new"), "one title: the button that opened the form is not drawn over its heading");
    let asked = [
        ("name", "schedule-form-name"),
        ("when", "schedule-form-when"),
        ("agent", "schedule-form-agent"),
        ("prompt", "schedule-form-prompt"),
        ("project", "schedule-form-project"),
    ];
    for (key, field) in asked {
        let (label, text) = (open.at(&format!("schedule-form-label-{key}")), open.at(field));
        assert!(label.bottom() <= text.y && label.y >= open.at("schedule-form").y, "{key}: the label is over its field, in the form");
        assert!(same(label.x, text.x) && label.h <= 18.0, "{key}: on the left edge of the field, in one line");
    }
    // A kind that has another field asks for that one under its own label.
    assert!(!open.has("schedule-form-label-command"), "an agent's form has no label for a command");

    for (field, text) in [("name", "tidy"), ("when", "daily 09:00"), ("agent", "claude"), ("prompt", "Review it."), ("project", "~/app")] {
        type_schedule(cx, handle, &view, field, text);
    }
    let filled = drawn(cx, handle);
    for (key, field) in asked {
        let (before, after, text) = (open.at(&format!("schedule-form-label-{key}")), filled.at(&format!("schedule-form-label-{key}")), filled.at(field));
        assert!(same(before.x, after.x) && same(before.w, after.w), "{key}: the label is still there, where it was");
        assert!(after.bottom() <= text.y, "{key}: and over its field, which has its words in it now");
    }
    click(cx, handle, "schedule-form-starts-command");
    let command = drawn(cx, handle);
    let (label, text) = (command.at("schedule-form-label-command"), command.at("schedule-form-command"));
    assert!(label.bottom() <= text.y && !command.has("schedule-form-label-agent"), "a command has its label, and the agent's is put away with its field");
}

/// The line under the time was the hint of the field said again, in two lines that broke the glob in the middle. It is one line of
/// examples, and it says what `file_changed` is for.
#[gpui_kit::test]
fn one_line_of_examples_is_under_the_time_until_something_is_typed_and_it_says_what_file_changed_is_for(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &a_schedule());
    drawn(cx, handle);
    click(cx, handle, "schedule-new");
    let open = drawn(cx, handle);
    // That it is one line at the width of the window is read by `automations_page_gui.sh`, with the real fonts: the text of this test
    // platform has widths of its own, and wraps what the window does not.
    let check = open.at("schedule-form-when-check");
    assert!(check.right() <= open.at("schedule-form").right() && check.y >= open.at("schedule-form-time-30m").bottom(), "under the pills, inside the form");
    let told = said(cx, &view);
    assert!(
        told.contains("example: Examples: every 30m, weekdays 09:00, or on file_changed \"src/**\" (when files change)"),
        "what file_changed is for is said where it is shown: {told}"
    );
    assert!(told.contains("overlap asks: If the last run is not done: Skip | Wait"), "{told}");

    // Once something is typed, the lines say what it comes to and the examples are gone.
    type_schedule(cx, handle, &view, "when", "daily 09:00");
    assert!(!said(cx, &view).contains("example:"));
}

#[gpui_kit::test]
fn a_page_with_schedules_has_a_strip_of_three_figures_between_the_form_and_the_list(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &a_few_schedules());
    let page = drawn(cx, handle);
    let cards = ["active", "runs", "next"].map(|id| page.at(&format!("schedule-glance-{id}")));
    assert!(same(cards[0].y, cards[1].y) && same(cards[1].y, cards[2].y) && same(cards[0].h, cards[2].h), "side by side, as high as one another");
    assert!(cards[0].right() <= cards[1].x && cards[1].right() <= cards[2].x, "from left to right");
    assert!(same(cards[0].w, cards[1].w) && same(cards[1].w, cards[2].w), "of one width");
    assert!(cards[0].y >= page.at("schedule-new").bottom() && cards[0].bottom() <= page.at("schedule-more-1").y, "between the button and the list");
    assert!(!page.has("schedule-tpl-triage"), "the templates are for a page with none");
    assert!(page.has("schedule-switch-1") && page.has("schedule-switch-2") && page.has("schedule-refused-1") && page.has("schedules-open-config"));
    let told = said(cx, &view);
    assert!(told.contains("schedules: 2, refused 1") && !told.contains("templates:"), "{told}");
    assert!(told.contains("glance: Active automations 1 of 2 (1 off, 1 refused) | Runs "), "{told}");
    assert!(told.contains("refused: bad | Not read: \"sometimes\" is not a time. Try every 30m or weekdays 09:00.\n"), "{told}");
    assert!(!told.contains("column 1") && !told.contains("schedule \"bad\""), "the reader's own sentence is not what the page says: {told}");

    // The form opens above the strip, which stays where it was under it.
    click(cx, handle, "schedule-new");
    let open = drawn(cx, handle);
    assert!(open.at("schedule-form").bottom() <= open.at("schedule-glance-active").y, "the form is over the strip");
    assert!(open.at("schedule-form-save").bottom() <= open.at("settings-body").bottom(), "Save is in the first screen");
}

/// "Show history" became the wider "Hide history", which moved what is beside it by a few points, so two rows no longer lined up.
#[gpui_kit::test]
fn the_button_for_the_history_has_one_width_and_nothing_in_the_row_moves_when_the_history_opens(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &a_few_schedules());
    let shut = drawn(cx, handle);
    click(cx, handle, "schedule-history-1");
    assert!(said(cx, &view).contains("history shown"), "the history is open");
    let open = drawn(cx, handle);
    for what in ["text", "history", "more", "switch"] {
        let name = format!("schedule-{what}-1");
        let (before, after) = (shut.at(&name), open.at(&name));
        assert!(
            same(before.x, after.x) && same(before.y, after.y) && same(before.w, after.w) && same(before.h, after.h),
            "{name} was {before:?} and is {after:?} with the history open"
        );
    }
    // The second row is under the history now, and its own controls are where they were across, since the button has one width.
    for what in ["history", "more", "switch"] {
        let name = format!("schedule-{what}-2");
        assert!(same(shut.at(&name).x, open.at(&name).x) && same(shut.at(&name).w, open.at(&name).w), "{name} moved across");
    }
    assert!(same(open.at("schedule-history-1").x, open.at("schedule-history-2").x), "the buttons of two rows line up, whichever word each has");
    click(cx, handle, "schedule-history-1");
    assert!(!said(cx, &view).contains("history shown"));
    assert!(same(drawn(cx, handle).at("schedule-history-1").w, shut.at("schedule-history-1").w), "and the same width when it is shut again");
}

/// A row used to hold Run now, Show history, Edit, Delete and the switch, which left its own words 130 points and cut the ones that say
/// when it runs. Run now, Edit and Delete are one list now, and the words have the room.
#[gpui_kit::test]
fn a_row_keeps_run_now_edit_and_delete_in_one_list_and_gives_its_own_words_the_width(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &a_few_schedules());
    let page = drawn(cx, handle);
    for n in 1..=2 {
        let at = |what: &str| page.at(&format!("schedule-{what}-{n}"));
        let (text, when, history, more, switch) = (at("text"), at("when"), at("history"), at("more"), at("switch"));
        assert!(text.right() <= history.x && history.right() <= more.x && more.right() <= switch.x, "row {n}: words, history, list, switch");
        assert!(text.w >= 280.0, "row {n}: its words have {} points, and had 130 beside five controls", text.w);
        assert!(when.h <= 18.0, "row {n}: when it runs is one line, not cut and not broken: {} high", when.h);
    }
    for inside in ["schedule-run-1", "schedule-edit-nightly", "schedule-delete-nightly"] {
        assert!(!page.has(inside), "{inside} is in the list, which is shut");
    }
    click(cx, handle, "schedule-more-1");
    let open = drawn(cx, handle);
    for inside in ["schedule-run-1", "schedule-edit-nightly", "schedule-delete-nightly"] {
        assert!(open.has(inside), "{inside} is in the list when it is open; what is: {:?}", open.0.keys().collect::<Vec<_>>());
    }
    assert!(open.at("schedule-run-1").y < open.at("schedule-edit-nightly").y && open.at("schedule-edit-nightly").y < open.at("schedule-delete-nightly").y);
    let told = said(cx, &view);
    assert!(told.contains("1: nightly | on | Every day at 03:00"), "{told}");
}


/// Two edges that are one to the eye: within a point (the controls are read to the whole point).
fn one_edge(a: f32, b: f32) -> bool {
    (a - b).abs() <= 1.0
}

#[gpui_kit::test]
fn the_file_link_of_an_empty_automations_page_stands_on_the_column_and_the_cards_bleed_for_their_fill(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = settings_window(cx, Page::Schedules, &Config::default());
    let boxes = drawn(cx, handle);
    // The link has the room of one row at its left, and the cards are the room of one row wider than the words they hold: the
    // fill bleeds, the column does not. (A library button's probe is inside its padding, so the link is the one to measure.)
    let (link, card) = (boxes.at("schedules-open-config"), boxes.at("schedule-tpl-triage"));
    assert!(one_edge(link.x, card.x + controls::MD), "the link starts at {}, the card at {}", link.x, card.x);
}

#[gpui_kit::test]
fn the_line_under_the_automations_ends_where_the_switches_of_their_rows_do(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = settings_window(cx, Page::Schedules, &a_few_schedules());
    let boxes = drawn(cx, handle);
    let (link, switch) = (boxes.at("schedules-open-config"), boxes.at("schedule-switch-1"));
    assert!(one_edge(link.right(), switch.right()), "the link ends at {}, the switch at {}", link.right(), switch.right());
}
