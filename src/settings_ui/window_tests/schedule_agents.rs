//! The chips of the form of an Automation in the window (build140, t2): they stand under the label Agent (build171, f1: they stood over the field of the agent), a press
//! CHOOSES the agent and writes no field, the start line is typed over for flags (under More options where chips are), a word that no card names is told under the
//! line in the window's words, and a form that runs a command has none of it. The agents are the test's own (`catalogue_stand_in`): nothing of this Mac's is read,
//! written or run.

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
fn the_agents_that_are_here_are_chips_under_the_label_agent_and_a_press_chooses_one_and_writes_no_field(cx: &mut TestAppContext) {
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
    // Mended to the NEW fact of build171 (f1), not loosened: under the label Agent, which is under what an agent is asked, and over When, in the card, each as tall as a pill is
    // (they stood between the choice of what starts and the field of the agent, which is under More options now).
    let (prompt, label, when, form) = (open.at("schedule-form-prompt"), open.at("schedule-form-label-agent"), open.at("schedule-form-label-when"), open.at("schedule-form"));
    assert!(!open.has("schedule-form-agent"), "the start line is under More options, which is shut: a chip is what chooses the agent");
    assert!(label.y >= prompt.bottom(), "the label Agent is under what an agent is asked: {label:?} {prompt:?}");
    for word in ["claude", "codex", "omp"] {
        let chip = open.at(&format!("schedule-form-agent-chip-{word}"));
        assert!(chip.y >= label.bottom() && chip.bottom() <= when.y, "{word} is between the label Agent and When: {chip:?} {label:?} {when:?}");
        assert!(chip.right() <= form.right() && chip.x >= form.x, "{word} is in the card");
        assert!(same(chip.h, 26.0), "{word} is as tall as a pill: {chip:?}");
    }
    // In the order of the `+` menu: ready, then waiting for a sign-in, then installed. MENDED to the new fact: a program that was only found says `Installed` on its chip (the word that the Agents list says).
    let (claude, codex, omp) = (open.at("schedule-form-agent-chip-claude"), open.at("schedule-form-agent-chip-codex"), open.at("schedule-form-agent-chip-omp"));
    assert!(claude.x < codex.x && codex.x < omp.x, "{claude:?} {codex:?} {omp:?}");
    assert_eq!(
        chips_said(cx, &view),
        "agent chips: Claude Code (claude, Ready) | Codex (codex, Sign in) | omp (omp, Installed)",
        "the form says what it drew"
    );

    // A press CHOOSES the agent and writes no field (the start line stays as it was, empty), and the chip of the agent that runs is lit.
    click(cx, handle, "schedule-form-agent-chip-codex");
    let told = said(cx, &view);
    assert!(told.contains("starts agent") && told.contains("agent \"\"") && told.contains("agent picked: \"codex\""), "{told}");
    assert!(!told.contains("agent says:"), "a word that a card names has no line under it: {told}");
    assert_eq!(chips_said(cx, &view), "agent chips: Claude Code (claude, Ready) | Codex (codex, Sign in, lit) | omp (omp, Installed)");
    drawn(cx, handle);
    click(cx, handle, "schedule-form-agent-chip-claude");
    assert!(said(cx, &view).contains("agent picked: \"claude\""));
    assert_eq!(chips_said(cx, &view), "agent chips: Claude Code (claude, Ready, lit) | Codex (codex, Sign in) | omp (omp, Installed)");

    // What a chip chose is saved as the program that starts it.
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
    // Mended to the NEW fact of build171 (f1), not loosened: the start line is under More options, under Where, so the line is under the field and the folder is over both.
    assert!(note.y >= field.bottom() && field.y >= project.bottom(), "the line is under the field, which is under the folder: {note:?} {field:?} {project:?}");
    assert!(same(unknown.at("schedule-form").h, form_before) && same(unknown.at("schedule-form-project").y, project_before), "the line has its room before it has a word, so that the form does not jump as one types");
    assert_eq!(chips_said(cx, &view), "agent chips: Claude Code (claude, Ready) | Codex (codex, Sign in) | omp (omp, Installed)", "no chip is lit by a word that names none");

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
    // Mended to the NEW fact of build171 (f1), not loosened: the label Agent is under what an agent is asked (the first message is under What now), with the gap of the form
    // and no row of chips between, and the field is right under its label.
    let (prompt, label, field) = (open.at("schedule-form-prompt"), open.at("schedule-form-label-agent"), open.at("schedule-form-agent"));
    assert!(label.y >= prompt.bottom() && label.y - prompt.bottom() <= 14.0, "the Agent is right under what an agent is asked, with the gap of the form and nothing for chips: {prompt:?} {label:?}");
    assert!(field.y >= label.bottom() && field.y - label.bottom() <= 6.0, "and the field is under its label: {label:?} {field:?}");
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
        let (form, label, when, note) = (boxes.at("schedule-form"), boxes.at("schedule-form-label-agent"), boxes.at("schedule-form-label-when"), boxes.at("schedule-form-agent-note"));
        let mut lowest = 0.0_f32;
        for word in ["claude", "codex", "omp", "pi", "cursor-agent", "opencode", "gemini"] {
            let chip = boxes.at(&format!("schedule-form-agent-chip-{word}"));
            assert!(chip.x >= form.x - 0.5 && chip.right() <= form.right() + 0.5, "at {width}: {word} is inside the card: {chip:?} {form:?}");
            // Mended to the NEW fact of build171 (f1), not loosened: the chips are under the label Agent and over When; the start line, with its line, is under More options.
            assert!(chip.y >= label.bottom() - 0.5 && chip.bottom() <= when.y + 0.5, "at {width}: {word} is under the label Agent and over When: {chip:?} {label:?} {when:?}");
            lowest = lowest.max(chip.bottom());
        }
        assert!(lowest <= when.y, "at {width}: When is under the last row of chips");
        assert!(note.y >= boxes.at("schedule-form-agent").bottom() - 0.5, "at {width}: the line is under the field: {note:?}");
        assert!(boxes.at("schedule-form-agent").y >= boxes.at("schedule-form-project").bottom() - 0.5, "at {width}: and the field is under Where, in More options");
    }
}
