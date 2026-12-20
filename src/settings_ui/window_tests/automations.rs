use super::schedule_form_order::scrolled_to_end;
use super::*;

#[gpui_kit::test]
fn a_schedule_is_made_in_the_form_once_its_time_is_one_and_a_wrong_one_is_told_and_not_saved(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &a_schedule());
    let (picked, _listening) = listen(cx, &view);
    let shut = drawn(cx, handle);
    assert!(shut.has("schedule-new") && shut.has("schedule-row-1"), "a rule has one row, and the page has the button that makes one");
    assert!(!shut.has("schedule-edit-nightly") && !shut.has("schedule-delete-nightly"), "whose Edit and Delete are not there while it is shut");
    assert!(!shut.has("schedule-form"), "the form is not there until it is asked for");
    assert!(said(cx, &view).contains("schedule form: closed"));

    click(cx, handle, "schedule-new");
    let open = drawn(cx, handle);
    for name in [
        "schedule-form",
        "schedule-form-name",
        // Mended to the NEW fact of build171 (f2), not loosened: the time is chosen by KIND from a list, and the field where it is typed is under More options.
        "select-schedule-form-when-kind",
        "schedule-form-project",
        "schedule-form-agent",
        "schedule-form-more",
        "schedule-form-save",
        "schedule-form-cancel",
    ] {
        assert!(open.has(name), "{name} is not in the form; what is: {:?}", open.0.keys().collect::<Vec<_>>());
    }
    // Mended to the NEW fact of build171 (f1), not loosened: what an agent is asked first is no option, it is under What in the first screen; the wait is an option.
    // Mended again to the NEW fact (his A1455), not loosened: the next runs are told under When and what a run would start under Where, behind no press.
    assert!(open.has("schedule-form-prompt"), "the first message is the field of What, which is not behind More options");
    for name in ["schedule-form-overlap", "schedule-form-when"] {
        assert!(!open.has(name), "{name} is under More options, which is shut");
    }
    assert!(open.has("schedule-form-next") && open.has("schedule-form-effective"), "the next runs and what would start are in the first screen of the form");
    assert!(!open.has("schedule-form-command"), "a new schedule starts an agent, so no command is asked for");
    assert!(!open.has("schedule-new"), "the form has a title of its own: the button that opened it is not drawn beside it");
    assert!(open.at("schedule-form").bottom() <= open.at("schedule-row-1").y, "and the form is over the list");

    // A time that is a time says when it comes next, on the clock of this computer.
    for (field, text) in [("name", "tidy"), ("when", "daily 09:00"), ("agent", "claude"), ("prompt", "Review it.")] {
        type_schedule(cx, handle, &view, field, text);
    }
    let told = said(cx, &view);
    assert!(told.contains("schedule form: new") && told.contains("name \"tidy\" | when \"daily 09:00\" | starts agent"), "{told}");
    // Mended to the NEW fact (his A1455: up to three upcoming runs, as many as the scheduler's own preview tells), not loosened: three times, not five, and the card under When says the same three.
    let listed = told.lines().skip_while(|line| !line.starts_with("    when comes next, ")).skip(1).take_while(|line| line.starts_with("      ")).count();
    assert!(told.contains("when comes next, 3 times:") && listed == 3, "{told}");
    let carded = told.lines().skip_while(|line| !line.starts_with("    next runs: ")).skip(1).take_while(|line| line.starts_with("      ")).count();
    assert_eq!(carded, 3, "the card under When tells three runs: {told}");
    let times = drawn(cx, handle);
    assert!(times.has("schedule-form-when-check"), "the line is under the time");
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

    // Mended to the NEW fact, not loosened: words were typed in the form that no Save kept, so Cancel asks first, and Discard puts the form away with what was typed.
    drawn(cx, handle);
    click(cx, handle, "schedule-form-cancel");
    assert!(said(cx, &view).contains("schedule form: new") && said(cx, &view).contains("asks: Discard what you typed?"));
    drawn(cx, handle);
    click(cx, handle, "schedule-form-discard");
    assert!(said(cx, &view).contains("schedule form: closed"));
    assert!(!drawn(cx, handle).has("schedule-form"));
}

#[gpui_kit::test]
fn edit_opens_the_form_with_what_the_schedule_says_and_delete_takes_two_presses(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &a_schedule());
    let (picked, _listening) = listen(cx, &view);
    drawn(cx, handle);
    click(cx, handle, "schedule-row-1");
    click(cx, handle, "schedule-edit-nightly");
    let told = said(cx, &view);
    assert!(told.contains("schedule form: changing nightly"), "{told}");
    assert!(
        told.contains("name \"nightly\" | when \"daily 03:00\" | starts command | project \"~/app\" | agent \"\" | prompt \"\" | command \"make\" | overlap skip"),
        "{told}"
    );
    assert!(!told.contains("history shown"), "what the open row said is in the form now, and the row is put away: {told}");
    let open = drawn(cx, handle);
    assert!(open.has("schedule-form-command") && !open.has("schedule-form-agent"), "a command is what it starts");

    type_schedule(cx, handle, &view, "when", "weekdays 18:30");
    drawn(cx, handle);
    click(cx, handle, "schedule-form-more");
    // Mended for build171 (f1): the form is longer than the window with the options open, and Wait is at its end (Save is the foot of the page, which does not move).
    scrolled_to_end(cx, handle, &view);
    click(cx, handle, "schedule-form-overlap-queue");
    drawn(cx, handle);
    click(cx, handle, "schedule-form-save");
    // MENDED to the NEW fact, not loosened: a Save of a form that is open on an entry says which entry it stood on (`was`), so that the write can find out whether the file still says it.
    assert_eq!(
        *picked.borrow(),
        [Pick::UpdateScheduleFrom {
            name: "nightly".into(),
            was: ScheduleFields::of_entry(&a_schedule().schedules.list[0]),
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

    // The Delete of the open row asks, and the row says what its own Delete will do; Keep puts the question away.
    drawn(cx, handle);
    click(cx, handle, "schedule-row-1");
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
    click(cx, handle, "schedule-delete-nightly");
    drawn(cx, handle);
    click(cx, handle, "schedule-delete-sure-nightly");
    assert_eq!(picked.borrow().last(), Some(&Pick::ForgetSchedule("nightly".into())));
    assert_eq!(picked.borrow().len(), 2);
}

/// The options that a person set are shown when the rule is changed, and a new rule has them shut.
#[gpui_kit::test]
fn the_options_of_a_rule_that_has_some_are_open_when_it_is_changed_and_shut_for_a_new_one(cx: &mut TestAppContext) {
    let config = Config::parse("[[schedule]]\nname = \"ask\"\nwhen = \"every 1h\"\nagent = \"claude\"\nprompt = \"Look at it.\"\non_overlap = \"queue\"\n").unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &config);
    click(cx, handle, "schedule-row-1");
    click(cx, handle, "schedule-edit-ask");
    let open = drawn(cx, handle);
    // Mended to the NEW fact of build171 (f1), not loosened: the first message is in the form whether the options are open or not (it is under What), and the wait is the option
    // that this rule has set, so the options are open for it.
    assert!(open.has("schedule-form-prompt") && open.has("schedule-form-overlap"), "it has a first message and a wait, so they are shown");
    assert!(said(cx, &view).contains("more options: open"));
    // The form with its options open is longer than the window, but Cancel is the foot of the page: it is in sight, and it puts the form away.
    click(cx, handle, "schedule-form-cancel");
    click(cx, handle, "schedule-new");
    let new = drawn(cx, handle);
    assert!(new.has("schedule-form-prompt") && !new.has("schedule-form-overlap"), "a new rule has the defaults: its message is asked, and the options are shut");
    // Mended to the NEW fact (his A1455), not loosened: the next runs are under When, which is not behind More options.
    assert!(new.has("schedule-form-next") && new.at("schedule-form-next").bottom() <= new.at("schedule-form-more").y, "the next runs are told over the press of More options");
    assert!(said(cx, &view).contains("more options: shut"));
    // The next runs are told once there is a time to tell them from: a new automation is Daily at nine (build171, f2: it was an empty field, and a pill gave one).
    click(cx, handle, "schedule-form-more");
    let more = drawn(cx, handle);
    assert!(more.has("schedule-form-prompt") && more.has("schedule-form-overlap") && more.has("schedule-form-next"), "a press on More options opens them");
    assert!(more.at("schedule-form-prompt").bottom() <= more.at("schedule-form-more").y, "the message is over the press");
    assert!(more.at("schedule-form-next").bottom() <= more.at("schedule-form-more").y && more.at("schedule-form-more").bottom() <= more.at("schedule-form-overlap").y, "the next times are over the press and the wait is under it");
    click(cx, handle, "schedule-form-more");
    let shut = drawn(cx, handle);
    assert!(!shut.has("schedule-form-overlap") && shut.has("schedule-form-next") && shut.has("schedule-form-prompt"), "and the same press puts the wait away, and the message and the next times stay");
}

#[gpui_kit::test]
fn the_empty_automations_page_keeps_its_words_and_lists_four_templates_that_open_the_form_filled_in(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    let page = drawn(cx, handle);
    assert!(page.has("schedule-new") && page.has("schedules-empty"), "the button and the sentence are there");
    assert!(!page.has("schedule-glance-active") && !page.has("schedule-switch-1"), "no strip and no row without a schedule");
    let rows = ["triage", "tests", "health", "changelog"].map(|id| page.at(&format!("schedule-tpl-{id}")));
    assert!(rows.iter().all(|row| same(row.x, rows[0].x) && same(row.w, rows[0].w)), "one column of one width: {rows:?}");
    assert!(rows.iter().all(|row| row.h <= 48.0), "each is one line: {rows:?}");
    for pair in rows.windows(2) {
        assert!(same(pair[1].y, pair[0].bottom()), "one under the other: {pair:?}");
    }
    assert!(rows[0].y >= page.at("schedules-empty").bottom(), "the names follow the sentence");
    assert!(rows[3].bottom() <= page.at("settings-body").bottom(), "all of it in the first screen");
    let told = said(cx, &view);
    assert!(told.contains("schedules: 0, refused 0"), "{told}");
    assert!(told.contains("templates: Morning triage, Nightly test sweep, Repo health check, Weekly changelog"), "{told}");

    // A command: the form opens with the name, the time and the command, and the names are put away while it is open.
    click(cx, handle, "schedule-tpl-tests");
    let told = said(cx, &view);
    assert!(told.contains("schedule form: new") && !told.contains("templates:"), "{told}");
    assert!(
        told.contains("name \"nightly-test-sweep\" | when \"daily 02:00\" | starts command | project \"\" | agent \"\" | prompt \"\" | command \"cargo test\" | overlap skip"),
        "{told}"
    );
    let open = drawn(cx, handle);
    assert!(open.has("schedule-form-command") && !open.has("schedule-tpl-triage"));
    assert!(!open.has("schedules-empty"), "the sentence is not left under the form that makes the first one");

    // Cancel brings the names back, and an agent's row fills in the agent and what it is asked.
    click(cx, handle, "schedule-form-cancel");
    let again = drawn(cx, handle);
    assert!(again.has("schedule-tpl-triage") && !again.has("schedule-form"), "the form is put away, and the names are back");
    assert!(again.has("schedules-empty") && again.has("schedule-new"), "and what the page says of itself, and its button");
    click(cx, handle, "schedule-tpl-triage");
    let told = said(cx, &view);
    let asked = "Summarize open PRs and failing checks";
    // Mended to the NEW fact of build171 (f1), not loosened: the agent of a card is CHOSEN (its chip is lit, `agent picked`) and the start line stays empty.
    assert!(
        told.contains(&format!("name \"morning-triage\" | when \"weekdays 09:00\" | starts agent | project \"\" | agent \"\" | prompt \"{asked}\" | command \"\"")),
        "{told}"
    );
    assert!(told.contains("agent picked: \"claude\""), "{told}");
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

/// Mended to the NEW fact of build140 (t2), not loosened: the three pills under the field of the agent (`claude`, `codex`, `omp`, a guess of what a
/// person has) are the chips of the agents that ARE here, over the field (`schedule_agents`; `window_tests/schedule_agents.rs` pins them), and the
/// commands are the only pills of what starts. The three agents are stood in: this Mac's own are not read. Mended again for build171 (f2): the time has no pills,
/// it is a KIND chosen from a list (`schedule_form_when.rs` pins the kinds), and what is left of this test is the chips, the commands and the order.
#[gpui_kit::test]
fn the_form_has_a_list_for_the_time_and_pills_for_what_starts_and_a_click_on_one_fills_its_field(cx: &mut TestAppContext) {
    use crate::catalogue::State;
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &a_schedule());
    agents_are(cx, handle, &view, &[("Claude Code", State::Ready), ("Codex", State::Ready), ("omp", State::Ready)]);
    let (picked, _listening) = listen(cx, &view);
    drawn(cx, handle);
    click(cx, handle, "schedule-new");
    let open = drawn(cx, handle);
    for id in ["30m", "hourly", "daily", "weekdays", "change", "once"] {
        assert!(!open.has(&format!("schedule-form-time-{id}")), "{id}: the time is a kind in a list, not a pill");
    }
    assert!(open.has("select-schedule-form-when-kind") && open.has("schedule-form-time"), "the list of kinds, and a time of day for Daily, which a new automation is");
    for id in ["claude", "codex", "omp"] {
        assert!(open.has(&format!("schedule-form-agent-chip-{id}")), "{id}: an agent's field is offered the agents that are here");
        assert!(!open.has(&format!("schedule-form-aim-{id}")), "{id}: and no pill that guesses them");
    }
    for id in ["cargo-test", "git-status"] {
        assert!(!open.has(&format!("schedule-form-aim-{id}")), "{id}: and not the commands, which would be taken for agents");
    }
    let (kind, check, time) = (open.at("select-schedule-form-when-kind"), open.at("schedule-form-when-check"), open.at("schedule-form-time"));
    assert!(same(time.y, kind.y) || time.y >= kind.y, "the time of day is beside the list of kinds or under it: {kind:?} {time:?}");
    assert!(time.bottom() <= check.y && kind.bottom() <= check.y, "and both are over the line about the time");
    // Mended to the NEW fact of build171 (f1), not loosened: the agents are the chips UNDER the label Agent (they were over the field of the agent) and over When, the folder is
    // under When, and Save is the foot of the page, under the body that scrolls (it was the last row of the form, in the first screen).
    let (label, when_label, chip) = (open.at("schedule-form-label-agent"), open.at("schedule-form-label-when"), open.at("schedule-form-agent-chip-claude"));
    assert!(label.bottom() <= chip.y && chip.bottom() <= when_label.y, "the agents are under their label and over When");
    assert!(open.at("schedule-form-label-where").y >= check.bottom(), "and Where is under When");
    assert!(!open.has("schedule-form-agent"), "the start line is under More options, which is shut: the chips are what chooses the agent");
    assert!(open.at("select-schedule-form-when-kind").right() <= open.at("schedule-form").right(), "a row that is inside the card");
    assert!(open.at("schedule-form-save").y >= open.at("settings-body").bottom() - 0.5, "Save is the foot of the page: under the body, in sight");

    // A kind chosen from the list writes the time, and the line under it says what it comes to.
    click(cx, handle, "select-schedule-form-when-kind");
    drawn(cx, handle);
    click(cx, handle, "schedule-form-when-kind-weekdays");
    let told = said(cx, &view);
    assert!(told.contains("when \"weekdays 09:00\"") && told.contains("when comes next, 3 times:"), "{told}");
    drawn(cx, handle);
    click(cx, handle, "select-schedule-form-when-kind");
    drawn(cx, handle);
    click(cx, handle, "schedule-form-when-kind-on-file-change");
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
        assert!(!command.has(&format!("schedule-form-aim-{id}")) && !command.has(&format!("schedule-form-agent-chip-{id}")), "{id}: and no agent");
    }
    click(cx, handle, "schedule-form-aim-cargo-test");
    let told = said(cx, &view);
    assert!(told.contains("starts command") && told.contains("command \"cargo test\""), "{told}");
    drawn(cx, handle);
    click(cx, handle, "schedule-form-starts-agent");
    drawn(cx, handle);
    click(cx, handle, "schedule-form-agent-chip-codex");
    let told = said(cx, &view);
    assert!(told.contains("starts agent") && told.contains("agent picked: \"codex\"") && told.contains("command \"cargo test\""), "{told}");
    let agent = drawn(cx, handle);
    assert!(agent.has("schedule-form-prompt") && agent.has("schedule-form-agent-chip-codex") && !agent.has("schedule-form-command"), "and an agent again: its message is where the command was");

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
    // Mended to the NEW fact of build171 (f1), not loosened: the labels are those of the groups (Name, What, Agent, When, Where), so the first message is under the label What, which is
    // in the first screen with no More options, and the folder is under Where. No agent is here in this test, so the start line stands in the place of the chips, under Agent.
    let open = drawn(cx, handle);
    assert!(!open.has("schedule-new"), "one title: the button that opened the form is not drawn over its heading");
    let asked = [
        ("name", "schedule-form-name"),
        ("what", "schedule-form-prompt"),
        ("agent", "schedule-form-agent"),
        // The time is the list of kinds (the field where its words are typed is under More options, with a label of its own).
        ("when", "select-schedule-form-when-kind"),
        ("where", "schedule-form-project"),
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
    let (label, text) = (command.at("schedule-form-label-what"), command.at("schedule-form-command"));
    assert!(
        label.bottom() <= text.y && !command.has("schedule-form-label-agent") && !command.has("schedule-form-label-command"),
        "a command is typed under the label What, where the first message was, and the label of the agent is put away with its field"
    );
}

/// The line under the time was the hint of the field said again, in two lines that broke the glob in the middle, and then one line of
/// examples and five lines of times. It is one line, whatever is typed in the field: it says when the time comes next, what an event
/// is, or what is wrong. The runs that are to come are under it, and not behind More options.
#[gpui_kit::test]
fn the_time_has_one_line_under_it_and_the_next_runs_are_under_the_time(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &a_schedule());
    drawn(cx, handle);
    click(cx, handle, "schedule-new");
    let open = drawn(cx, handle);
    // That it is one line at the width of the window is read by `automations_page_gui.sh`, with the real fonts: the text of this test
    // platform has widths of its own, and wraps what the window does not.
    let check = open.at("schedule-form-when-check");
    assert!(check.right() <= open.at("schedule-form").right() && check.y >= open.at("schedule-form-time").bottom(), "under the fields of the time, inside the form");
    let empty_height = check.h;
    assert!(empty_height <= 18.0, "while nothing is typed the line has the height of one and says nothing: {empty_height}");
    let told = said(cx, &view);
    // Mended to the NEW fact of build171 (f2), not loosened: a new automation is Daily at nine, so its line says when it comes next from the start, in words.
    assert!(told.contains("when line: Next: ") && !told.contains("example:") && !told.contains("when says: nothing yet"), "{told}");
    assert!(told.contains("overlap asks: If the last run is not done: Skip | Wait"), "{told}");

    // Once something is typed, the line says what it comes to, and is as high as it was; the next runs are under it.
    // Mended to the NEW fact (his A1455: up to three upcoming runs, told under When and not behind More options), not loosened. The pin of how high the card of the runs is was a pin of a look,
    // and it is gone with the five lines it was made for.
    for text in ["daily 09:00", "on file_changed \"src/**\"", "sometimes"] {
        type_schedule(cx, handle, &view, "when", text);
        let typed = drawn(cx, handle);
        assert!(same(typed.at("schedule-form-when-check").h, empty_height), "{text:?}: the line is as high as it was, so that the form does not jump as one types");
        assert!(typed.at("schedule-form-next").y >= typed.at("schedule-form-when-check").bottom() - 1.0, "{text:?}: under the line of the time");
    }
    type_schedule(cx, handle, &view, "when", "daily 09:00");
    let times = drawn(cx, handle);
    let next = times.at("schedule-form-next");
    assert!(next.bottom() <= times.at("schedule-form-label-where").y + 1.0, "the next runs are over Where");
}

#[gpui_kit::test]
fn a_page_with_rules_has_the_button_over_the_list_and_the_form_over_both(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &a_few_schedules());
    let page = drawn(cx, handle);
    assert!(page.at("schedule-new").bottom() <= page.at("schedule-row-1").y, "the button is over the list");
    assert!(!page.has("schedule-glance-active") && !page.has("schedule-glance-runs") && !page.has("schedule-glance-next"), "there is no strip of figures");
    assert!(!page.has("schedule-tpl-triage"), "the templates are for a page with none");
    assert!(page.has("schedule-switch-1") && page.has("schedule-switch-2") && page.has("schedule-refused-1"));
    let told = said(cx, &view);
    assert!(told.contains("schedules: 2, refused 1") && !told.contains("templates:") && !told.contains("glance:"), "{told}");
    // The refused rule has an arrow like every row since P3-10 of the third audit: its line says that it opens (to Edit and Delete).
    assert!(told.contains("refused: bad | Not read: \"sometimes\" is not a time. Try every 30m or weekdays 09:00. | opens\n"), "{told}");
    assert!(!told.contains("column 1") && !told.contains("schedule \"bad\""), "the reader's own sentence is not what the page says: {told}");

    // The form opens above the list, which stays where it was under it.
    click(cx, handle, "schedule-new");
    let open = drawn(cx, handle);
    assert!(open.at("schedule-form").bottom() <= open.at("schedule-row-1").y, "the form is over the list");
    // Mended to the NEW fact of build171 (f1), not loosened: Save is the foot of the page, under the body that scrolls (it was the last row of the form), and the window holds it.
    assert!(open.at("schedule-form-save").y >= open.at("settings-body").bottom() - 0.5, "Save is the foot of the page: under the body, in sight");
}

/// Run now, Edit and Delete are buttons of the open row, and the row that is shut has none of them.
///
/// The pin of the widths of the line (`name, when it runs, result, switch` in that order, the line of the time under 28 points) is DELETED (rule 8: a size and an order of the window are looks, and
/// the calm row has no `schedule-when-N` any more: its line is the dot, the name, the next run and the switch).
#[gpui_kit::test]
fn the_open_row_has_run_now_edit_and_delete_and_a_shut_row_has_none(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &a_few_schedules());
    let page = drawn(cx, handle);
    for inside in ["schedule-run-1", "schedule-edit-nightly", "schedule-delete-nightly"] {
        assert!(!page.has(inside), "{inside} is under the row, which is shut");
    }
    click(cx, handle, "schedule-row-1");
    let open = drawn(cx, handle);
    for inside in ["schedule-run-1", "schedule-edit-nightly", "schedule-delete-nightly"] {
        assert!(open.has(inside), "{inside} is under the row when it is open; what is: {:?}", open.0.keys().collect::<Vec<_>>());
    }
    let told = said(cx, &view);
    assert!(told.contains("1: nightly | on | Every day at 03:00"), "{told}");
}

/// Two edges that are one to the eye: within a point (the controls are read to the whole point).
fn one_edge(a: f32, b: f32) -> bool {
    (a - b).abs() <= 1.0
}

#[gpui_kit::test]
fn the_sentence_of_an_empty_automations_page_stands_on_the_column_of_the_names_under_it(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = settings_window(cx, Page::Schedules, &Config::default());
    let boxes = drawn(cx, handle);
    // The sentence has the room of one row at its left, as the title of a list has, so its words stand where the names of the
    // rows under it do (a row's own probe is inside its room).
    let (words, row) = (boxes.at("schedules-empty"), boxes.at("schedule-tpl-triage"));
    assert!(one_edge(words.x + controls::MD, row.x), "the sentence starts at {}, the row at {}", words.x, row.x);
}

#[gpui_kit::test]
fn the_button_over_the_automations_ends_where_the_switches_of_their_rows_do(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = settings_window(cx, Page::Schedules, &a_few_schedules());
    let boxes = drawn(cx, handle);
    // The probe of a button is the box inside its own padding, so the button is measured by the room that holds it (`schedule-head-end`):
    // the room of one row at its right, as the rows have it, and the button ends where that room begins.
    let (head, end, button, switch) = (boxes.at("schedule-head"), boxes.at("schedule-head-end"), boxes.at("schedule-new"), boxes.at("schedule-switch-1"));
    let (list, row) = (boxes.at("schedule-list"), boxes.at("schedule-row-1"));
    assert!(one_edge(head.x, list.x) && one_edge(head.right(), list.right()), "the line of the button is as wide as the list: {head:?} {list:?}");
    assert!(
        one_edge(end.right() - controls::MD, switch.right()),
        "the button ends at {}, the switch at {} (room {end:?}, button {button:?}, switch {switch:?}, row {row:?}, list {list:?})",
        end.right() - controls::MD,
        switch.right()
    );
    assert!(button.right() <= end.right() - controls::MD && button.x >= end.x, "the button is inside its room: {button:?} {end:?}");
}
