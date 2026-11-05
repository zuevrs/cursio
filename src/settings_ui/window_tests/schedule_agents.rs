//! The chips of the form of an Automation in the window (build140, t2): they stand over the field of the agent, a press writes the program that
//! starts the agent and the word can still be typed over, a word that no card names is told under the field in the window's words, and a form
//! that runs a command has none of it. The agents are the test's own (`catalogue_stand_in`): nothing of this Mac's is read, written or run.

use super::welcome_settings::narrow;
use super::*;
use crate::catalogue::State;
use crate::schedule_agent_word::AGENT_UNKNOWN;

fn chips_said(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> String {
    said(cx, view).lines().find(|line| line.trim_start().starts_with("agent chips:")).unwrap_or("no line of chips").trim().to_string()
}

const HERE: [(&str, State); 5] = [
    ("Claude Code", State::Ready),
    ("Codex", State::NeedsSignIn),
    ("omp", State::Found),
    ("Aider", State::Ready),
    ("OpenCode", State::NotFound),
];

#[gpui_kit::test]
fn the_agents_that_are_here_are_chips_over_the_field_of_the_agent_and_a_press_writes_the_program_that_starts_one(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &a_schedule());
    agents_are(cx, handle, &view, &HERE);
    let (picked, _listening) = listen(cx, &view);
    drawn(cx, handle);
    click(cx, handle, "schedule-new");
    let open = drawn(cx, handle);
    for word in ["claude", "codex", "omp"] {
        assert!(open.has(&format!("schedule-form-agent-chip-{word}")), "{word}: an agent that is here is a chip");
    }
    for word in ["aider", "opencode"] {
        assert!(!open.has(&format!("schedule-form-agent-chip-{word}")), "{word}: no card names Aider, and OpenCode is not here");
    }
    assert!(!open.has("schedule-form-aim-claude") && !open.has("schedule-form-aim-codex") && !open.has("schedule-form-aim-omp"), "the three words that were a guess are gone");
    // Under the choice of what starts and over the label of the field of the agent, in the card, each as tall as a pill is.
    let (starts, label, form) = (open.at("schedule-form-starts-agent"), open.at("schedule-form-label-agent"), open.at("schedule-form"));
    for word in ["claude", "codex", "omp"] {
        let chip = open.at(&format!("schedule-form-agent-chip-{word}"));
        assert!(chip.y >= starts.bottom() && chip.bottom() <= label.y, "{word} is between what starts and the field: {chip:?} {starts:?} {label:?}");
        assert!(chip.right() <= form.right() && chip.x >= form.x, "{word} is in the card");
        assert!(same(chip.h, 26.0), "{word} is as tall as a pill: {chip:?}");
    }
    // In the order of the `+` menu: ready, then waiting for a sign-in, then found.
    let (claude, codex, omp) = (open.at("schedule-form-agent-chip-claude"), open.at("schedule-form-agent-chip-codex"), open.at("schedule-form-agent-chip-omp"));
    assert!(claude.x < codex.x && codex.x < omp.x, "{claude:?} {codex:?} {omp:?}");
    assert_eq!(
        chips_said(cx, &view),
        "agent chips: Claude Code (claude, Ready) | Codex (codex, Sign in) | omp (omp, Found)",
        "the form says what it drew"
    );

    // A press writes the program that starts the agent, and the chip of what is typed is lit.
    click(cx, handle, "schedule-form-agent-chip-codex");
    let told = said(cx, &view);
    assert!(told.contains("starts agent") && told.contains("agent \"codex\""), "{told}");
    assert!(!told.contains("agent says:"), "a word that a card names has no line under it: {told}");
    assert_eq!(chips_said(cx, &view), "agent chips: Claude Code (claude, Ready) | Codex (codex, Sign in, lit) | omp (omp, Found)");
    drawn(cx, handle);
    click(cx, handle, "schedule-form-agent-chip-claude");
    assert!(said(cx, &view).contains("agent \"claude\""));
    assert_eq!(chips_said(cx, &view), "agent chips: Claude Code (claude, Ready, lit) | Codex (codex, Sign in) | omp (omp, Found)");

    // What a chip wrote is saved as it is.
    type_schedule(cx, handle, &view, "name", "tidy");
    type_schedule(cx, handle, &view, "when", "daily 09:00");
    drawn(cx, handle);
    click(cx, handle, "schedule-form-save");
    assert_eq!(
        *picked.borrow(),
        [Pick::AddSchedule(ScheduleFields { name: "tidy".into(), when: "daily 09:00".into(), agent: Some("claude".into()), ..Default::default() })]
    );
}

#[gpui_kit::test]
fn the_typed_word_stays_and_a_word_that_no_card_names_is_told_under_the_field_and_still_saved_as_typed(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &a_schedule());
    agents_are(cx, handle, &view, &HERE);
    let (picked, _listening) = listen(cx, &view);
    drawn(cx, handle);
    click(cx, handle, "schedule-new");
    for (field, text) in [("name", "tidy"), ("when", "daily 09:00"), ("agent", "claude")] {
        type_schedule(cx, handle, &view, field, text);
    }
    let known = drawn(cx, handle);
    assert!(!known.has("schedule-form-agent-note"), "a word that a card names has no line");
    assert!(!said(cx, &view).contains("agent says:"));
    let (field, project) = (known.at("schedule-form-agent"), known.at("schedule-form-project"));
    let (form_before, project_before) = (known.at("schedule-form").h, project.y);

    // A word that is no agent's is typed in the same field, as it was: what the line says is what is true, in the window's words.
    type_schedule(cx, handle, &view, "agent", "make test");
    let told = said(cx, &view);
    assert!(told.contains("agent \"make test\"") && told.contains(&format!("agent says: {AGENT_UNKNOWN}")), "{told}");
    let unknown = drawn(cx, handle);
    let note = unknown.at("schedule-form-agent-note");
    assert!(note.y >= field.bottom() && note.bottom() <= project.y + 0.5, "the line is under the field and over the folder: {note:?} {field:?} {project:?}");
    assert!(same(unknown.at("schedule-form").h, form_before) && same(unknown.at("schedule-form-project").y, project_before), "the line has its room before it has a word, so that the form does not jump as one types");
    assert_eq!(chips_said(cx, &view), "agent chips: Claude Code (claude, Ready) | Codex (codex, Sign in) | omp (omp, Found)", "no chip is lit by a word that names none");

    // It is saved as it was typed: an Automation may name any command.
    click(cx, handle, "schedule-form-save");
    assert_eq!(
        *picked.borrow(),
        [Pick::AddSchedule(ScheduleFields { name: "tidy".into(), when: "daily 09:00".into(), agent: Some("make test".into()), ..Default::default() })]
    );

    // A misspelled name is told as one that is not known, and a name that a card has by another spelling is not.
    click(cx, handle, "schedule-new");
    for (word, line) in [("claudee", true), ("Claude Code", false), ("claude --model opus", false), ("/usr/local/bin/codex", false), ("codx", true)] {
        type_schedule(cx, handle, &view, "agent", word);
        let told = said(cx, &view);
        assert_eq!(told.contains("agent says:"), line, "{word}: {told}");
        assert_eq!(drawn(cx, handle).has("schedule-form-agent-note"), line, "{word}");
    }
    // Nothing typed is not an unknown word: the form asks for one in its own words when it is saved.
    type_schedule(cx, handle, &view, "agent", "");
    assert!(!said(cx, &view).contains("agent says:") && !drawn(cx, handle).has("schedule-form-agent-note"));
}

#[gpui_kit::test]
fn a_form_that_runs_a_command_has_no_chips_and_no_line_about_an_agent_and_the_agent_comes_back_with_both(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &a_schedule());
    agents_are(cx, handle, &view, &HERE);
    drawn(cx, handle);
    click(cx, handle, "schedule-new");
    type_schedule(cx, handle, &view, "agent", "claudee");
    assert!(drawn(cx, handle).has("schedule-form-agent-note") && drawn(cx, handle).has("schedule-form-agent-chip-claude"));
    click(cx, handle, "schedule-form-starts-command");
    let command = drawn(cx, handle);
    for gone in ["schedule-form-agent-chip-claude", "schedule-form-agent-chip-codex", "schedule-form-agent-note", "schedule-form-agent"] {
        assert!(!command.has(gone), "{gone}: a command's form has none");
    }
    assert!(command.has("schedule-form-command") && command.has("schedule-form-aim-cargo-test"), "its field and its pills are there");
    let told = said(cx, &view);
    assert!(!told.contains("agent says:") && !told.contains("agent chips:"), "{told}");
    // The word that was typed for the agent is still there when the agent is asked for again.
    click(cx, handle, "schedule-form-starts-agent");
    let back = drawn(cx, handle);
    assert!(back.has("schedule-form-agent-note") && back.has("schedule-form-agent-chip-claude"));
    assert!(said(cx, &view).contains("agent \"claudee\""));
}

#[gpui_kit::test]
fn with_no_agent_here_there_are_no_chips_and_no_gap_for_them_and_the_field_and_its_line_work_as_ever(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &a_schedule());
    agents_are(cx, handle, &view, &[("Claude Code", State::NotFound), ("Aider", State::Ready)]);
    drawn(cx, handle);
    click(cx, handle, "schedule-new");
    let open = drawn(cx, handle);
    assert!(open.0.keys().all(|name| !name.starts_with("schedule-form-agent-chip-")), "no chip: {:?}", open.0.keys().collect::<Vec<_>>());
    assert!(!said(cx, &view).contains("agent chips:"));
    let (starts, label) = (open.at("schedule-form-starts-agent"), open.at("schedule-form-label-agent"));
    assert!(label.y - starts.bottom() <= 12.0, "the field is right under what starts, with the gap of the form and nothing for chips: {starts:?} {label:?}");
    type_schedule(cx, handle, &view, "agent", "aider");
    assert!(said(cx, &view).contains(&format!("agent says: {AGENT_UNKNOWN}")), "a program that no card names runs as a command");
}

#[gpui_kit::test]
fn in_a_narrow_window_the_chips_wrap_inside_the_card_and_the_field_and_its_line_stay_under_them(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &a_schedule());
    let all = [
        ("Claude Code", State::Ready),
        ("Codex", State::Ready),
        ("omp", State::Ready),
        ("pi", State::Found),
        ("Cursor Agent", State::Found),
        ("OpenCode", State::NeedsSignIn),
        ("Gemini CLI", State::Found),
    ];
    agents_are(cx, handle, &view, &all);
    drawn(cx, handle);
    click(cx, handle, "schedule-new");
    type_schedule(cx, handle, &view, "agent", "claudee");
    for width in [860.0, 520.0, 410.0, 300.0] {
        let boxes = narrow(cx, handle, width, 900.0);
        let (form, label, note) = (boxes.at("schedule-form"), boxes.at("schedule-form-label-agent"), boxes.at("schedule-form-agent-note"));
        let mut lowest = 0.0_f32;
        for word in ["claude", "codex", "omp", "pi", "cursor-agent", "opencode", "gemini"] {
            let chip = boxes.at(&format!("schedule-form-agent-chip-{word}"));
            assert!(chip.x >= form.x - 0.5 && chip.right() <= form.right() + 0.5, "at {width}: {word} is inside the card: {chip:?} {form:?}");
            assert!(chip.bottom() <= label.y + 0.5, "at {width}: {word} is over the field of the agent: {chip:?} {label:?}");
            lowest = lowest.max(chip.bottom());
        }
        assert!(lowest <= label.y, "at {width}: the label of the field is under the last row of chips");
        assert!(note.y >= boxes.at("schedule-form-agent").bottom() - 0.5, "at {width}: the line is under the field: {note:?}");
    }
}
