//! The form of an Automation in the order a person thinks it (`build171_automation_form_calm`, f1): Name, What (an agent or a command, and what it is
//! asked), Agent, When, Where, and then More options. The agent is chosen from chips ONCE: a chip no longer writes a typed field (the start line, for
//! flags, is its own field under More options), the folder is a pick of the known projects with the typed path under it, and the foot (Save and
//! Cancel) does not scroll away, with More options open or at 410 points. The agents are the test's own (`catalogue_stand_in`).

use super::welcome_settings::narrow;
use super::*;
use crate::catalogue::State;

const SIX: [(&str, State); 6] = [
    ("Claude Code", State::Ready),
    ("Codex", State::Ready),
    ("omp", State::Ready),
    ("pi", State::Found),
    ("Cursor Agent", State::Found),
    ("OpenCode", State::NeedsSignIn),
];

#[gpui_kit::test]
fn the_prompt_comes_before_when_and_the_form_asks_name_what_agent_when_where_and_then_the_options(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &a_schedule());
    agents_are(cx, handle, &view, &SIX);
    drawn(cx, handle);
    click(cx, handle, "schedule-new");
    let open = drawn(cx, handle);
    for drawn_name in ["schedule-form-label-name", "schedule-form-label-what", "schedule-form-prompt", "schedule-form-label-agent", "schedule-form-label-when", "schedule-form-label-where", "schedule-form-more"] {
        assert!(open.has(drawn_name), "{drawn_name} is on the form with More options shut: {:?}", open.0.keys().collect::<Vec<_>>());
    }
    let order: Vec<f32> = ["schedule-form-label-name", "schedule-form-label-what", "schedule-form-prompt", "schedule-form-label-agent", "schedule-form-label-when", "schedule-form-label-where", "schedule-form-more"]
        .iter()
        .map(|name| open.at(name).y)
        .collect();
    assert!(order.windows(2).all(|pair| pair[0] < pair[1]), "Name, What with its prompt, Agent, When, Where, More options: {order:?}");
    // What an agent is asked is the field under the choice of what starts, and it is not behind More options.
    let (starts, prompt) = (open.at("schedule-form-starts-agent"), open.at("schedule-form-prompt"));
    assert!(prompt.y >= starts.bottom(), "the prompt is under the choice of what starts: {prompt:?} {starts:?}");
    // A command has its own field in the same place, and no prompt.
    click(cx, handle, "schedule-form-starts-command");
    let command = drawn(cx, handle);
    assert!(command.has("schedule-form-command") && !command.has("schedule-form-prompt"), "a command is typed where an agent's prompt is");
    assert!(command.at("schedule-form-command").y < command.at("schedule-form-label-when").y, "and it comes before When too");
}

#[gpui_kit::test]
fn choosing_an_agent_chip_does_not_fill_a_typed_field_and_is_what_is_saved(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &a_schedule());
    agents_are(cx, handle, &view, &SIX);
    let (picked, _listening) = listen(cx, &view);
    drawn(cx, handle);
    click(cx, handle, "schedule-new");
    click(cx, handle, "schedule-form-agent-chip-codex");
    let told = said(cx, &view);
    assert!(told.contains("agent \"\""), "the typed start line is still empty after a chip: {told}");
    assert!(told.contains("agent picked: \"codex\""), "the form says which chip it holds: {told}");
    assert!(told.contains("Codex (codex, Ready, lit)"), "and the chip is lit: {told}");
    // The start line of the options says what runs, as its hint, until something is typed.
    type_schedule(cx, handle, &view, "name", "tidy");
    type_schedule(cx, handle, &view, "when", "daily 09:00");
    drawn(cx, handle);
    click(cx, handle, "schedule-form-save");
    assert_eq!(
        *picked.borrow(),
        [Pick::AddSchedule(ScheduleFields { name: "tidy".into(), when: "daily 09:00".into(), agent: Some("codex".into()), ..Default::default() })],
        "the chip is what is saved"
    );
}

#[gpui_kit::test]
fn a_start_line_that_is_typed_wins_and_a_chip_of_another_agent_takes_it_away(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &a_schedule());
    agents_are(cx, handle, &view, &SIX);
    let (picked, _listening) = listen(cx, &view);
    drawn(cx, handle);
    click(cx, handle, "schedule-new");
    click(cx, handle, "schedule-form-agent-chip-codex");
    type_schedule(cx, handle, &view, "agent", "codex --profile fast");
    let told = said(cx, &view);
    assert!(told.contains("more options: open"), "a script that types a start line has it in sight: {told}");
    assert!(told.contains("agent \"codex --profile fast\"") && told.contains("Codex (codex, Ready, lit)"), "{told}");
    // The chip of the agent that the line starts changes nothing, and the flags are kept.
    drawn(cx, handle);
    click(cx, handle, "schedule-form-agent-chip-codex");
    assert!(said(cx, &view).contains("agent \"codex --profile fast\""), "the same agent keeps its flags");
    // Another agent's chip is the person's new choice: the line was for the first agent and is emptied.
    click(cx, handle, "schedule-form-agent-chip-claude");
    let told = said(cx, &view);
    assert!(told.contains("agent \"\"") && told.contains("agent picked: \"claude\"") && told.contains("Claude Code (claude, Ready, lit)"), "{told}");
    type_schedule(cx, handle, &view, "agent", "claude --model opus");
    type_schedule(cx, handle, &view, "name", "tidy");
    type_schedule(cx, handle, &view, "when", "daily 09:00");
    drawn(cx, handle);
    click(cx, handle, "schedule-form-save");
    assert_eq!(
        *picked.borrow(),
        [Pick::AddSchedule(ScheduleFields { name: "tidy".into(), when: "daily 09:00".into(), agent: Some("claude --model opus".into()), ..Default::default() })],
        "what is typed is saved as typed"
    );
}

/// The page drawn after it is scrolled to its end: what stands under More options is there, which the first screen of the form may not hold (the page knows its length
/// one frame late, so it is drawn once before the offset is set).
pub(super) fn scrolled_to_end(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) -> Drawn {
    drawn(cx, handle);
    cx.update(|cx| view.update(cx, |view, _| view.scroll.set_offset(gpui_kit::point(px(0.0), -view.scroll.max_offset().y))));
    drawn(cx, handle)
}

/// Where the foot stands with the page scrolled to its top and to its end.
fn foot_at_both_ends(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) -> (Spot, Spot, Spot) {
    cx.update(|cx| view.update(cx, |view, _| view.scroll.set_offset(gpui_kit::point(px(0.0), px(0.0)))));
    let top = drawn(cx, handle);
    cx.update(|cx| view.update(cx, |view, _| view.scroll.set_offset(gpui_kit::point(px(0.0), -view.scroll.max_offset().y))));
    let end = drawn(cx, handle);
    (top.at("schedule-form-save"), end.at("schedule-form-save"), end.at("settings-body"))
}

#[gpui_kit::test]
fn save_is_inside_the_visible_page_at_410_by_700_with_more_options_open_and_six_chips(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &a_schedule());
    agents_are(cx, handle, &view, &SIX);
    drawn(cx, handle);
    click(cx, handle, "schedule-new");
    click(cx, handle, "schedule-form-more");
    for (width, height) in [(860.0, 700.0), (410.0, 700.0)] {
        narrow(cx, handle, width, height);
        let (at_top, at_end, body) = foot_at_both_ends(cx, handle, &view);
        assert!(at_top.bottom() <= height, "at {width} x {height}: Save is inside the window with the page at its top: {at_top:?}");
        assert!(same(at_top.y, at_end.y), "at {width} x {height}: Save does not scroll with the page: {at_top:?} {at_end:?}");
        assert!(at_end.y >= body.y, "at {width} x {height}: and it is under the head of the page: {at_end:?} {body:?}");
        assert!(body.h >= 120.0, "at {width} x {height}: the foot leaves the page room to be read: {body:?}");
    }
    // Cancel is beside it, in the same place.
    let both = drawn(cx, handle);
    let (save, cancel) = (both.at("schedule-form-save"), both.at("schedule-form-cancel"));
    assert!(same(save.y, cancel.y) && cancel.x > save.x, "{save:?} {cancel:?}");
}
