//! Editing an Automation whose entry someone else changes while its form is open (a hand on the file, another window, an agent's card that was said yes to), in the window of the settings, and the agent that
//! is asked above all. A Save that finds the entry not what the form opened on writes nothing: the form is brought up to date, says what the other change did over what Save would change now, keeps every
//! word the person typed, and the next Save writes. Cancel and the answer to it keep or give up the person's words as they do for any form, a write that failed and was retried finds the same, an entry
//! that was taken out is told so, and a form drafted from a message keeps the agent that the person chose through a refused Save and a way out that was not taken. The window is only ever told what was
//! chosen (`Pick`); the late change is a config of the test's own handed to the window, and the agents are stand-ins: nothing here writes a file, runs a schedule or starts an agent.
//! A change that came in the second before the window had read the file is found by the write itself, which is held to the entry that the form stood on (`Pick::UpdateScheduleFrom`): the refusal of the file
//! is told to the window by hand here, as the shell tells it (`refused_by_the_file`), and the form comes back brought up to date, as it does for a change that the window had read.

use super::*;
use crate::catalogue::State;
use crate::schedule_make::sketch::{self, Origin};

/// The agents that are here, as the chips of the form offer them.
const AGENTS: [(&str, State); 3] = [("Claude Code", State::Ready), ("Codex", State::Ready), ("omp", State::Ready)];

/// An Automation that asks `agent` something in a folder, and `more` keys of the entry that the form does not write (a switch, a zone, a limit).
fn asking(agent: &str, more: &str) -> Config {
    Config::parse(&format!("[[schedule]]\nname = \"nightly\"\nwhen = \"daily 03:00\"\nagent = \"{agent}\"\nprompt = \"Look at the failing tests\"\nproject = \"~/app\"\n{more}")).unwrap()
}

/// What a Save of `nightly` writes once the time is `when` and `agent` is asked: the words stay as the entry has them. It is held to the entry that the form stood on, which asked `was_agent`
/// (MENDED to the NEW fact, not loosened: a Save of a form that is open on an entry says which entry it stood on, `Pick::UpdateScheduleFrom`).
fn update(was_agent: &str, when: &str, agent: &str) -> Pick {
    Pick::UpdateScheduleFrom {
        name: "nightly".into(),
        was: ScheduleFields::of_entry(&asking(was_agent, "").schedules.list[0]),
        fields: ScheduleFields {
            name: "nightly".into(),
            when: when.into(),
            agent: Some(agent.into()),
            prompt: Some("Look at the failing tests".into()),
            project: Some("~/app".into()),
            ..Default::default()
        },
    }
}

/// A window on the page of the Automations, told what is chosen in it.
struct Room {
    _guard: WindowGuard,
    handle: AnyWindowHandle,
    view: Entity<SettingsView>,
    picked: Rc<RefCell<Vec<Pick>>>,
    _listening: gpui_kit::Subscription,
}

fn room(cx: &mut TestAppContext, config: &Config) -> Room {
    let (guard, handle, view) = settings_window(cx, Page::Schedules, config);
    agents_are(cx, handle, &view, &AGENTS);
    let (picked, listening) = listen(cx, &view);
    drawn(cx, handle);
    Room { _guard: guard, handle, view, picked, _listening: listening }
}

impl Room {
    /// The form of an Edit of `nightly`, opened by the row's own buttons.
    fn edit(&self, cx: &mut TestAppContext) {
        click(cx, self.handle, "schedule-row-1");
        click(cx, self.handle, "schedule-edit-nightly");
        drawn(cx, self.handle);
    }

    fn said(&self, cx: &mut TestAppContext) -> String {
        said(cx, &self.view)
    }

    fn type_into(&self, cx: &mut TestAppContext, field: &str, text: &str) {
        type_schedule(cx, self.handle, &self.view, field, text);
        drawn(cx, self.handle);
    }

    fn press(&self, cx: &mut TestAppContext, name: &str) {
        click(cx, self.handle, name);
        drawn(cx, self.handle);
    }

    /// The config that the entry has become while the form was open, as the window is told of it (`show`).
    fn meanwhile(&self, cx: &mut TestAppContext, config: &Config) {
        cx.update(|cx| self.view.update(cx, |view, cx| view.show(config, ThemeChoice::Auto, cx)));
        drawn(cx, self.handle);
    }

    /// What the form says the other change did: the lines under `changed meanwhile:`.
    fn told_meanwhile(&self, cx: &mut TestAppContext) -> Vec<String> {
        let told = self.said(cx);
        told.lines().skip_while(|line| line.trim() != "changed meanwhile:").skip(1).take_while(|line| line.starts_with("      ")).map(|line| line.trim().to_string()).collect()
    }

    /// What Save would change, as the form tells it.
    fn changes(&self, cx: &mut TestAppContext) -> Vec<String> {
        self.said(cx).lines().filter_map(|line| line.strip_prefix("    change: ")).map(str::to_string).collect()
    }
}

/// The lines of the form's own block in what the window says of itself (`SettingsView::describe`), without the indent that marks them. The rest of that text belongs to other pages and has words of its own
/// that a check of the form must not take for the form's: the Appearance row ends in `note: ` and the form itself has a line `overlap asks: `, in every state of the window.
fn form_block(told: &str) -> Vec<&str> {
    told.lines().skip_while(|line| !line.starts_with("  schedule form: ")).skip(1).map_while(|line| line.strip_prefix("    ")).collect()
}

/// What the form says under its fields of a Save that it refused (`note: `), if it says one.
fn form_note(told: &str) -> Option<&str> {
    form_block(told).into_iter().find_map(|line| line.strip_prefix("note: "))
}

/// The question that the form asks before a way out that would lose words (`asks: Discard what you typed?`), if it asks one.
fn form_asks(told: &str) -> Option<&str> {
    form_block(told).into_iter().find_map(|line| line.strip_prefix("asks: "))
}

/// The form of an Edit of `nightly`, a time that cannot be read that Save refuses, the entry given to another agent while the form is open, and the time put right: the Save that follows is the one
/// that finds it changed. Nothing has been written.
fn until_the_save_that_finds_it_changed(cx: &mut TestAppContext) -> Room {
    let room = room(cx, &asking("claude", ""));
    room.edit(cx);
    assert!(room.said(cx).contains("agent picked: \"claude\""), "the form opens on the agent that the entry asks: {}", room.said(cx));
    room.type_into(cx, "when", "sometimes");
    room.press(cx, "schedule-form-save");
    assert!(room.picked.borrow().is_empty(), "a time that cannot be read is refused, so nothing is written: {:?}", room.picked.borrow());
    assert!(form_note(&room.said(cx)).is_some(), "the refusal is told under the form's fields: {}", room.said(cx));
    room.meanwhile(cx, &asking("codex", ""));
    room.type_into(cx, "when", "daily 04:00");
    room.press(cx, "schedule-form-save");
    room
}

#[gpui_kit::test]
fn a_late_change_of_the_agent_after_a_refused_save_is_shown_before_it_is_confirmed_and_what_was_typed_is_kept(cx: &mut TestAppContext) {
    let room = until_the_save_that_finds_it_changed(cx);
    assert!(room.picked.borrow().is_empty(), "the form had not been read since the entry changed, so the Save wrote nothing: {:?}", room.picked.borrow());
    let told = room.said(cx);
    assert!(told.contains("schedule form: changing nightly") && form_note(&told).is_none(), "the form stays open, and the change is no refusal under a field: {told}");
    // The agent that is asked is the one that the other change chose, shown where the person reads it, and the time is the one that they typed.
    assert!(told.contains("agent picked: \"codex\"") && told.contains("when \"daily 04:00\""), "{told}");
    let lines = room.told_meanwhile(cx);
    assert_eq!(lines.len(), 1, "one thing was done to the entry: {lines:?}");
    assert!(lines[0].contains("claude") && lines[0].contains("codex"), "it says who was asked and who is asked now: {lines:?}");
    let open = drawn(cx, room.handle);
    for name in ["schedule-form-meanwhile", "schedule-form-meanwhile-0", "schedule-form-meanwhile-check"] {
        assert!(open.has(name), "{name} is not drawn");
    }
    assert!(!open.has("schedule-form-meanwhile-1") && !open.has("schedule-form-meanwhile-gone"));
    // What Save would change is the person's own change alone: the agent is not one of them, as it is what the entry has now.
    let changes = room.changes(cx);
    assert_eq!(changes.len(), 1, "{changes:?}");
    assert!(changes[0].contains("04:00") && !changes[0].contains("codex"), "{changes:?}");

    // A way out asks, as it does for any form with typed words, and keeping them leaves the form as it is.
    room.press(cx, "schedule-form-cancel");
    assert!(room.said(cx).contains("asks: Discard what you typed?"));
    room.press(cx, "schedule-form-keep");
    let told = room.said(cx);
    assert!(form_asks(&told).is_none() && told.contains("agent picked: \"codex\"") && told.contains("when \"daily 04:00\""), "{told}");
    assert!(room.picked.borrow().is_empty());

    // The Save after it writes the agent that is asked now with the time that was typed, once, and nothing else is chosen.
    room.press(cx, "schedule-form-save");
    assert_eq!(*room.picked.borrow(), [update("codex", "daily 04:00", "codex")]);
    assert!(room.said(cx).contains("schedule form: closed"));
}

#[gpui_kit::test]
fn giving_up_a_form_that_was_brought_up_to_date_writes_nothing_and_leaves_the_entry_with_the_agent_it_has(cx: &mut TestAppContext) {
    let room = until_the_save_that_finds_it_changed(cx);
    room.press(cx, "schedule-form-cancel");
    assert!(room.said(cx).contains("asks: Discard what you typed?"), "the typed time is still there to lose: {}", room.said(cx));
    room.press(cx, "schedule-form-discard");
    assert!(room.said(cx).contains("schedule form: closed"));
    assert!(room.picked.borrow().is_empty(), "nothing was chosen, so nothing is written: {:?}", room.picked.borrow());
    // The form opened again is on the entry as it is, with the agent that it has now and nothing left over from the form that was given up.
    room.edit(cx);
    let told = room.said(cx);
    assert!(told.contains("agent picked: \"codex\"") && told.contains("when \"daily 03:00\"") && !told.contains("changed meanwhile"), "{told}");
    assert!(room.changes(cx).is_empty());
    room.press(cx, "schedule-form-cancel");
    assert!(room.said(cx).contains("schedule form: closed"), "nothing was typed, so no question is asked");
    assert!(room.picked.borrow().is_empty());
}

#[gpui_kit::test]
fn a_form_that_nothing_was_typed_in_is_brought_up_to_date_and_is_put_away_without_a_question(cx: &mut TestAppContext) {
    let room = room(cx, &asking("claude", ""));
    room.edit(cx);
    room.meanwhile(cx, &asking("codex", ""));
    room.press(cx, "schedule-form-save");
    assert!(room.picked.borrow().is_empty(), "the form was not read since the entry changed: {:?}", room.picked.borrow());
    assert_eq!(room.told_meanwhile(cx).len(), 1);
    assert!(room.said(cx).contains("agent picked: \"codex\""));
    assert!(room.changes(cx).is_empty(), "the form says what the entry says, so a Save has nothing to change");
    room.press(cx, "schedule-form-cancel");
    assert!(room.said(cx).contains("schedule form: closed") && room.picked.borrow().is_empty(), "there is nothing of the person's to lose: {}", room.said(cx));
}

#[gpui_kit::test]
fn the_agent_that_the_person_chose_is_kept_over_the_one_that_came_meanwhile_and_the_other_change_is_still_told(cx: &mut TestAppContext) {
    let room = room(cx, &asking("claude", ""));
    room.edit(cx);
    room.press(cx, "schedule-form-agent-chip-omp");
    assert!(room.said(cx).contains("agent picked: \"omp\""));
    room.meanwhile(cx, &asking("codex", ""));
    room.press(cx, "schedule-form-save");
    assert!(room.picked.borrow().is_empty(), "two agents were chosen for it, and the person has not seen the other one: {:?}", room.picked.borrow());
    let told = room.said(cx);
    assert!(told.contains("agent picked: \"omp\""), "what the person chose is theirs still: {told}");
    let lines = room.told_meanwhile(cx);
    assert!(lines.len() == 1 && lines[0].contains("claude") && lines[0].contains("codex"), "{lines:?}");
    // What Save would do now is told against the entry as it is: from the agent that is there to the one that the person chose.
    let changes = room.changes(cx);
    assert!(changes.len() == 1 && changes[0].contains("codex") && changes[0].contains("omp") && !changes[0].contains("claude"), "{changes:?}");
    room.press(cx, "schedule-form-save");
    assert_eq!(*room.picked.borrow(), [update("codex", "daily 03:00", "omp")]);
}

#[gpui_kit::test]
fn an_entry_that_was_taken_out_is_told_so_and_the_typed_words_stay_in_the_form(cx: &mut TestAppContext) {
    let room = room(cx, &asking("claude", ""));
    room.edit(cx);
    room.type_into(cx, "when", "daily 04:00");
    room.meanwhile(cx, &Config::parse("").unwrap());
    for _ in 0..2 {
        room.press(cx, "schedule-form-save");
        assert!(room.picked.borrow().is_empty(), "an entry that is not there is not written: {:?}", room.picked.borrow());
        let told = room.said(cx);
        assert!(told.contains("changed meanwhile: taken out") && told.contains("schedule form: changing nightly") && told.contains("when \"daily 04:00\""), "{told}");
        let open = drawn(cx, room.handle);
        assert!(open.has("schedule-form-meanwhile") && open.has("schedule-form-meanwhile-gone") && !open.has("schedule-form-meanwhile-check"));
    }
    room.press(cx, "schedule-form-cancel");
    assert!(room.said(cx).contains("asks: Discard what you typed?"));
    room.press(cx, "schedule-form-keep");
    assert!(room.said(cx).contains("when \"daily 04:00\""), "the words were kept: {}", room.said(cx));
    room.press(cx, "schedule-form-cancel");
    room.press(cx, "schedule-form-discard");
    assert!(room.said(cx).contains("schedule form: closed") && room.picked.borrow().is_empty());
}

#[gpui_kit::test]
fn what_the_other_change_left_to_the_file_does_not_hold_a_save_and_is_not_written(cx: &mut TestAppContext) {
    let room = room(cx, &asking("claude", ""));
    room.edit(cx);
    room.type_into(cx, "when", "daily 04:00");
    // A switch, a zone and a limit are not the form's: Save writes none of them, so it goes ahead and leaves them as the file has them.
    room.meanwhile(cx, &asking("claude", "enabled = false\nmax_minutes = 90\ntz = \"UTC\"\n"));
    room.press(cx, "schedule-form-save");
    assert_eq!(*room.picked.borrow(), [update("claude", "daily 04:00", "claude")], "no refusal, and what is written is the form's own words only");
    assert!(room.said(cx).contains("schedule form: closed") && !room.said(cx).contains("changed meanwhile"));
}

#[gpui_kit::test]
fn a_write_that_failed_and_a_change_that_came_before_the_retry_find_the_same_and_the_retry_writes_what_was_shown(cx: &mut TestAppContext) {
    let room = room(cx, &asking("claude", ""));
    room.edit(cx);
    room.type_into(cx, "when", "daily 04:00");
    room.press(cx, "schedule-form-save");
    assert_eq!(*room.picked.borrow(), [update("claude", "daily 04:00", "claude")]);
    // The file cannot be written: the form is open again as it was, and the entry is given to another agent before it is saved again.
    cx.update_window(room.handle, |_, window, cx| {
        room.view.update(cx, |view, cx| {
            view.fail("the file cannot be written to".to_string(), cx);
            view.schedule_unsaved_back(window, cx);
        })
    })
    .expect("the window is open");
    drawn(cx, room.handle);
    assert!(room.said(cx).contains("schedule form: changing nightly") && room.said(cx).contains("when \"daily 04:00\""));
    room.meanwhile(cx, &asking("codex", ""));
    room.press(cx, "schedule-form-save");
    assert_eq!(room.picked.borrow().len(), 1, "the retry found the entry changed, so it wrote nothing: {:?}", room.picked.borrow());
    let lines = room.told_meanwhile(cx);
    assert!(lines.len() == 1 && lines[0].contains("claude") && lines[0].contains("codex"), "{lines:?}");
    assert!(room.said(cx).contains("agent picked: \"codex\"") && room.said(cx).contains("when \"daily 04:00\""));
    room.press(cx, "schedule-form-save");
    assert_eq!(*room.picked.borrow(), [update("claude", "daily 04:00", "claude"), update("codex", "daily 04:00", "codex")], "the second Save is the one that carries the agent that is asked now");
}

#[gpui_kit::test]
fn a_second_change_while_the_form_is_open_is_told_again_and_each_save_that_finds_one_writes_nothing(cx: &mut TestAppContext) {
    let room = room(cx, &asking("claude", ""));
    room.edit(cx);
    room.type_into(cx, "when", "daily 04:00");
    room.meanwhile(cx, &asking("codex", ""));
    room.press(cx, "schedule-form-save");
    room.meanwhile(cx, &asking("omp", ""));
    room.press(cx, "schedule-form-save");
    assert!(room.picked.borrow().is_empty(), "{:?}", room.picked.borrow());
    let lines = room.told_meanwhile(cx);
    assert!(lines.len() == 1 && lines[0].contains("codex") && lines[0].contains("omp"), "the change that was found last is the one that is told: {lines:?}");
    assert!(room.said(cx).contains("agent picked: \"omp\""));
    room.press(cx, "schedule-form-save");
    assert_eq!(*room.picked.borrow(), [update("omp", "daily 04:00", "omp")]);
}

#[gpui_kit::test]
fn the_group_that_tells_what_changed_is_taken_into_sight_in_a_small_window(cx: &mut TestAppContext) {
    let room = room(cx, &asking("claude", ""));
    room.edit(cx);
    room.type_into(cx, "when", "daily 04:00");
    super::welcome_settings::narrow(cx, room.handle, 640.0, 420.0);
    room.meanwhile(cx, &asking("codex", ""));
    room.press(cx, "schedule-form-save");
    let open = drawn(cx, room.handle);
    let (body, group) = (open.at("settings-body"), open.at("schedule-form-meanwhile"));
    let scrolled = cx.update(|cx| -f32::from(room.view.read(cx).scroll.offset().y));
    assert!(group.y - body.y + scrolled + group.h > body.h, "the group is under the first screen of the page, so the window does not show it where the page rests: {group:?} {body:?} {scrolled}");
    assert!(scrolled > 0.0 && group.y >= body.y - 1.0 && group.bottom() <= body.bottom() + 1.0, "the page was taken to what it says: {group:?} {body:?} {scrolled}");
}

/// What the Thread of the message is: its folder and its agent.
fn thread() -> Origin {
    Origin { folder: Some("~/app".into()), agent: Some("claude".into()), computer: None }
}

#[gpui_kit::test]
fn the_agent_that_the_person_chose_for_a_draft_from_a_message_survives_a_refused_save_and_a_way_out_that_is_not_taken(cx: &mut TestAppContext) {
    let room = room(cx, &asking("claude", ""));
    let made = sketch::of("Look through the open PRs and tell me which ones need a review", thread());
    assert!(made.asks_time(), "the message says no time, so Save is refused until one is chosen");
    cx.update_window(room.handle, |_, window, cx| room.view.update(cx, |view, cx| view.show_schedule_sketch(&made, window, cx))).expect("the window is open");
    drawn(cx, room.handle);
    assert!(room.said(cx).contains("agent picked: \"claude\""), "the draft begins with the agent of the Thread: {}", room.said(cx));
    room.press(cx, "schedule-form-agent-chip-codex");
    room.press(cx, "schedule-form-save");
    assert!(room.picked.borrow().is_empty() && form_note(&room.said(cx)).is_some(), "a time is still to be chosen: {}", room.said(cx));
    assert!(room.said(cx).contains("agent picked: \"codex\""), "the refusal leaves the agent that was chosen");
    // The way out asks, and keeping the form leaves the choice where it was.
    room.press(cx, "schedule-form-cancel");
    assert!(room.said(cx).contains("asks: Discard what you typed?"));
    room.press(cx, "schedule-form-keep");
    assert!(room.said(cx).contains("agent picked: \"codex\"") && room.picked.borrow().is_empty());
    click(cx, room.handle, "select-schedule-form-when-kind");
    drawn(cx, room.handle);
    room.press(cx, "schedule-form-when-kind-weekdays");
    room.press(cx, "schedule-form-save");
    assert_eq!(
        *room.picked.borrow(),
        [Pick::AddSchedule(ScheduleFields {
            name: made.name.clone(),
            when: "weekdays 09:00".into(),
            project: Some("~/app".into()),
            agent: Some("codex".into()),
            prompt: Some(made.prompt.clone()),
            ..Default::default()
        })],
        "the agent that is written is the one that the person chose, not the Thread's"
    );
}

/// The shell tells the window that the write of a Save found the entry moved since the form opened on it, as it does when `config_edit::save_telling` refuses: the page is told why (`fail`), and the form that was
/// put away for the write comes back (`schedule_refused_back`). `now` is the config that the file says then, none where the entry is not in it. The window itself is not told the config, as it is not in the second
/// before the shell reads the file.
fn refused_by_the_file(cx: &mut TestAppContext, room: &Room, now: Option<&Config>) {
    let moved = crate::config_edit::Moved { now: now.and_then(|config| config.schedules.list.first().cloned()) };
    cx.update_window(room.handle, |_, window, cx| {
        room.view.update(cx, |view, cx| {
            view.fail("the file says something else of the entry".to_string(), cx);
            view.schedule_refused_back(&moved, window, cx);
        })
    })
    .expect("the window is open");
    drawn(cx, room.handle);
}

#[gpui_kit::test]
fn a_save_that_the_file_refuses_because_the_entry_moved_before_the_window_read_it_brings_the_form_up_to_date_and_keeps_what_was_typed(cx: &mut TestAppContext) {
    let room = room(cx, &asking("claude", ""));
    room.edit(cx);
    room.type_into(cx, "when", "daily 04:00");
    // The window has not been told of the file (the shell reads it a second after it changes), so the Save goes through the window and says which entry the form stood on.
    room.press(cx, "schedule-form-save");
    assert_eq!(*room.picked.borrow(), [update("claude", "daily 04:00", "claude")]);
    assert!(room.said(cx).contains("schedule form: closed"), "{}", room.said(cx));
    // The write reads the file as it is: another hand gave the entry to another agent. It writes nothing and says where the entry stands.
    refused_by_the_file(cx, &room, Some(&asking("codex", "")));
    let told = room.said(cx);
    assert!(
        told.contains("schedule form: changing nightly") && told.contains("agent picked: \"codex\"") && told.contains("when \"daily 04:00\""),
        "the form is open on the entry as the file has it, with the time that was typed: {told}"
    );
    let lines = room.told_meanwhile(cx);
    assert!(lines.len() == 1 && lines[0].contains("claude") && lines[0].contains("codex"), "it says who was asked and who is asked now: {lines:?}");
    assert!(!told.contains("problem:"), "the form says what happened, so the page does not say it a second time: {told}");
    assert!(drawn(cx, room.handle).has("schedule-form-meanwhile-check"), "the person is asked to check it");
    // What Save would change is the person's own change alone: the agent is what the file has now.
    let changes = room.changes(cx);
    assert!(changes.len() == 1 && changes[0].contains("04:00") && !changes[0].contains("codex"), "{changes:?}");
    // The window has still not read the file. The Save that follows is held to what the write found, not asked against the window's older copy (which would turn the agent back), and writes.
    room.press(cx, "schedule-form-save");
    assert_eq!(*room.picked.borrow(), [update("claude", "daily 04:00", "claude"), update("codex", "daily 04:00", "codex")]);
    let told = room.said(cx);
    assert!(told.contains("schedule form: closed") && !told.contains("changed meanwhile"), "{told}");
}

#[gpui_kit::test]
fn the_agent_that_the_person_chose_is_kept_through_a_refusal_of_the_file_and_the_save_after_it_writes_it_over_the_one_that_came_meanwhile(cx: &mut TestAppContext) {
    let room = room(cx, &asking("claude", ""));
    room.edit(cx);
    room.press(cx, "schedule-form-agent-chip-omp");
    assert!(room.said(cx).contains("agent picked: \"omp\""));
    room.press(cx, "schedule-form-save");
    assert_eq!(*room.picked.borrow(), [update("claude", "daily 03:00", "omp")]);
    refused_by_the_file(cx, &room, Some(&asking("codex", "")));
    let told = room.said(cx);
    assert!(told.contains("agent picked: \"omp\""), "what the person chose is theirs still: {told}");
    let lines = room.told_meanwhile(cx);
    assert!(lines.len() == 1 && lines[0].contains("claude") && lines[0].contains("codex"), "{lines:?}");
    // What Save would do now is told against the entry as the file has it: from the agent that is there to the one that the person chose.
    let changes = room.changes(cx);
    assert!(changes.len() == 1 && changes[0].contains("codex") && changes[0].contains("omp") && !changes[0].contains("claude"), "{changes:?}");
    // A way out asks, as it does for any form with words that no Save has kept, and keeping them leaves the form as it is.
    room.press(cx, "schedule-form-cancel");
    assert!(room.said(cx).contains("asks: Discard what you typed?"), "{}", room.said(cx));
    room.press(cx, "schedule-form-keep");
    room.press(cx, "schedule-form-save");
    assert_eq!(room.picked.borrow()[1], update("codex", "daily 03:00", "omp"));
}

#[gpui_kit::test]
fn a_save_that_the_file_refuses_because_the_entry_is_gone_tells_so_and_keeps_every_typed_word_and_each_save_asks_the_file_again(cx: &mut TestAppContext) {
    let room = room(cx, &asking("claude", ""));
    room.edit(cx);
    room.type_into(cx, "when", "daily 04:00");
    room.press(cx, "schedule-form-save");
    refused_by_the_file(cx, &room, None);
    for round in 1..=2 {
        let told = room.said(cx);
        assert!(
            told.contains("changed meanwhile: taken out") && told.contains("schedule form: changing nightly") && told.contains("when \"daily 04:00\""),
            "round {round}: the entry is told as taken out and the words stay: {told}"
        );
        assert!(!told.contains("problem:"), "{told}");
        let open = drawn(cx, room.handle);
        assert!(open.has("schedule-form-meanwhile") && open.has("schedule-form-meanwhile-gone") && !open.has("schedule-form-meanwhile-check"));
        // The window cannot say whether the entry came back, so the Save asks the file, and is refused again.
        room.press(cx, "schedule-form-save");
        assert_eq!(room.picked.borrow().len(), round + 1, "{:?}", room.picked.borrow());
        refused_by_the_file(cx, &room, None);
    }
    room.press(cx, "schedule-form-cancel");
    assert!(room.said(cx).contains("asks: Discard what you typed?"));
    room.press(cx, "schedule-form-discard");
    assert!(room.said(cx).contains("schedule form: closed"));
}

#[gpui_kit::test]
fn a_refusal_that_the_form_has_nothing_to_tell_of_leaves_the_form_open_under_the_words_of_the_writer_and_the_next_save_goes_ahead(cx: &mut TestAppContext) {
    let room = room(cx, &asking("claude", ""));
    room.edit(cx);
    room.type_into(cx, "when", "daily 04:00");
    room.press(cx, "schedule-form-save");
    // What the file says now differs from what the form stood on in a thing that the form does not show (a switch), so there are no lines of what changed to tell.
    refused_by_the_file(cx, &room, Some(&asking("claude", "enabled = false\n")));
    let told = room.said(cx);
    assert!(told.contains("schedule form: changing nightly") && told.contains("when \"daily 04:00\"") && !told.contains("changed meanwhile"), "{told}");
    assert!(told.contains("  problem: the file says something else of the entry"), "the page says what the writer said, as there is nothing else to say: {told}");
    room.press(cx, "schedule-form-save");
    assert_eq!(*room.picked.borrow(), [update("claude", "daily 04:00", "claude"), update("claude", "daily 04:00", "claude")], "the form is not stuck: the same Save is made again");
}
