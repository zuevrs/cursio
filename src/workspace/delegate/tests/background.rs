//! The way an assistant's card of background work reaches the Thread, as a real window carries it (`workspace/delegate/wake.rs`): a try by hand on the card of the assistant is a preview over the field
//! of the Thread that made the trigger, a yes there is what begins the Thread, a later or a no leaves nothing begun, and nothing is turned on or said yes to but by a press. A trigger that is on is stepped
//! by the window itself, on a clock that the test holds: a change of files is one run that waits for a yes (or is begun by a rule that a person made), no change is no run, and a pause is the end of it.
//! The triggers, the tasks and the yes's are files of the test's own; the agent that does the work is a sample that writes down what it was asked (`Wires`), so that no agent is started.

use super::*;
use crate::assistant_triggers::make::Make;
use crate::assistant_triggers::record::{Quota, TriggerId};
use crate::assistant_triggers::store::Triggers;
use crate::workspace::assistant_notes::View;
use crate::workspace::delegate::wake::Engine;
use crate::workspace::glass_edges_window_tests::resize;
use std::cell::Cell;

mod make;
mod remove;

const BRIEF: &str = "Look at what changed and say whether it needs a person.";
/// What wakes the trigger of the scenarios: a change of the Rust files of the Project, once it has stayed as it is for a second.
const CHANGE: &str = r#"on file_changed "src/**/*.rs" debounce 1s"#;
/// The moment that the clock of a scenario begins at, in seconds.
const MOMENT: i64 = 1_800_000_000;

/// What a test holds of the card: who it is of, and the trigger that her Thread made.
struct Watch {
    mira: AssistantId,
    trigger: TriggerId,
    triggers: Triggers,
}

/// The window's own `Wake` over the triggers of this test's own, and a trigger of Mira's that her Thread made, switched off as every trigger is made.
fn watching(cx: &mut TestAppContext, world: &World) -> Watch {
    watching_when(cx, world, "every 1h")
}

/// The same for what wakes the trigger: a time has a zone, and what happens to files has none.
fn watching_when(cx: &mut TestAppContext, world: &World, when: &str) -> Watch {
    resize(cx, world.handle, (1000.0, 1700.0));
    let folder = crate::testkit::scratch::fresh(&format!("wake-{}", world.tag));
    let triggers = Triggers::at(crate::assistant_triggers::file::place_in(&folder));
    let seed = world.ws.read_with(cx, |ws, cx| ws.seed_for_script("Mira", cx)).expect("Mira has a Thread that is open and tied to her");
    let mira = seed.owner.clone();
    let ask = Make {
        assistant: seed.owner,
        folder: seed.folder,
        name: "Watch the build".into(),
        when: when.into(),
        tz: (!when.starts_with("on ")).then(|| "+03:00".to_string()),
        brief: BRIEF.into(),
        access: Access::Read,
        source: seed.source,
        quota: Quota::default(),
    };
    let trigger = triggers.make(&seed.people, &seed.tasks, ask, 1_800_000_000).expect("the trigger is made in the Thread of Mira that is open");
    cx.update(|cx| {
        world.ws.update(cx, |ws, _| {
            ws.assistants.notes.wake = Rc::new(Engine::at(world.stores.clone(), triggers.clone(), ws.assistants.notes.look.clone()));
        })
    });
    Watch { mira, trigger, triggers }
}

/// The card of Mira's background work is opened, as the menu of her row opens it.
fn open(cx: &mut TestAppContext, world: &World, watch: &Watch) {
    let mira = watch.mira.clone();
    with(cx, world.handle, &world.ws, move |ws, window, cx| ws.open_assistant_notes(mira, View::Background, window, cx));
    cx.run_until_parked();
}

/// The card is left for the Thread, as its way out leaves it.
fn leave(cx: &mut TestAppContext, world: &World) {
    with(cx, world.handle, &world.ws, |ws, window, cx| ws.leave_assistant_notes(window, cx));
    settle(cx, world.handle);
}

/// The buttons that the block of the trigger on the card draws, as the last frame drew them.
fn buttons(cx: &mut TestAppContext, world: &World) -> Vec<String> {
    spots(cx, world.handle, "assistant-notes-wake-0-").into_keys().collect()
}

fn press_on_card(cx: &mut TestAppContext, world: &World, button: &str) {
    click(cx, world.handle, "assistant-notes", button);
    settle(cx, world.handle);
}

/// What the card says in words of what it refused, where it did.
fn said(cx: &mut TestAppContext, world: &World) -> Option<String> {
    world.ws.read_with(cx, |ws, _| ws.assistants.notes.card.as_ref().and_then(|card| card.fault.clone()))
}

/// The moment that the window tells the card and the steps of the triggers is the test's: it is `at` now, and it moves only by `tick`.
fn on_clock(cx: &mut TestAppContext, world: &World, at: i64) -> Rc<Cell<i64>> {
    let clock = Rc::new(Cell::new(at));
    let hand = clock.clone();
    cx.update(|cx| world.ws.update(cx, |ws, _| ws.assistants.notes.at = Rc::new(move || hand.get())));
    clock
}

/// Time passes for the window by `secs`: the moment that it tells the triggers and the clock of the executor move together, so that the timer of the window comes due as it does in a window that
/// stays open, and what a step wrote down is told to the window before this returns.
fn tick(cx: &mut TestAppContext, clock: &Cell<i64>, secs: u64) {
    clock.set(clock.get() + i64::try_from(secs).expect("a few seconds"));
    cx.executor().advance_clock(Duration::from_secs(secs));
    cx.run_until_parked();
}

/// Whether the window is stepping the triggers that are on now.
fn stepping(cx: &mut TestAppContext, world: &World) -> bool {
    world.ws.read_with(cx, |ws, _| ws.assistants.notes.stepping)
}

/// The window asks for its clock, as it does when it is made: it runs where a trigger is on, and is not made where none is.
fn start_clock(cx: &mut TestAppContext, world: &World) {
    with(cx, world.handle, &world.ws, |ws, window, cx| ws.keep_triggers_stepped(window, cx));
}

/// The Thread of the work in `pane` says what it found and rests, as a Thread that did its work does.
fn finish(cx: &mut TestAppContext, world: &World, pane: PaneId, found: &str) {
    hears(cx, world, pane, &[Event::User { text: "go".into(), queued: false, files: Vec::new() }, Event::Started]);
    settle(cx, world.handle);
    settle(cx, world.handle);
    hears(cx, world, pane, &[Event::Said { text: found.into(), fresh: true }, Event::Done { how: How::Fine, words: String::new(), secs: 2 }]);
    for _ in 0..4 {
        settle(cx, world.handle);
    }
}

/// The files of the Project, as a person's editor changes them: the file that the trigger looks at gets other words.
fn edit(world: &World, words: &str) {
    std::fs::write(world.root.join("src/parser.rs"), words).expect("the file changes");
}

/// What is not over of the runs of the trigger, as its receipts say: a wake that was left, or that is over, is not.
fn open_runs(watch: &Watch) -> usize {
    watch.triggers.read().receipts().iter().filter(|line| line.stage.is_open()).count()
}

#[gpui_kit::test]
fn an_ended_conversation_cannot_leave_its_approval_in_a_new_thread(cx: &mut TestAppContext) {
    use crate::workspace::assistant_notes_background::Do;
    use crate::workspace::assistant_space::source_is_current;
    let world = world(cx, "wake-closed-source");
    let watch = watching(cx, &world);
    let rule = watch.triggers.read().get(&watch.trigger).unwrap().clone();
    let people = &world.stores.people;
    assert!(source_is_current(&people.read(), &rule.assistant, &rule.project, &rule.source));
    people.close_binding(&watch.mira, rule.source.binding.as_ref().unwrap()).unwrap();
    assert!(!source_is_current(&people.read(), &rule.assistant, &rule.project, &rule.source));
    let before = world.stores.tasks.read().all().len();
    world.ws.read_with(cx, |ws, _| {
        let _ = ws.assistants.notes.wake.act(&watch.trigger, Do::Try, MOMENT + 5);
    });
    assert_eq!(world.stores.tasks.read().all().len(), before);
    assert!(world.wires.begun().is_empty());
}

#[gpui_kit::test]
fn a_try_on_the_card_is_a_preview_on_the_thread_and_later_and_no_leave_nothing_begun(cx: &mut TestAppContext) {
    let world = world(cx, "wake-no");
    open_mira(cx, &world);
    let watch = watching(cx, &world);
    open(cx, &world, &watch);
    assert_eq!(buttons(cx, &world), ["assistant-notes-wake-0-try"], "not tried yet: a run by hand and nothing to turn on");
    assert_eq!(tasks_kept(&world), 0, "looking wrote nothing down");

    press_on_card(cx, &world, "assistant-notes-wake-0-try");
    assert_eq!(tasks_kept(&world), 1, "the try is a task that was written down");
    assert!(world.wires.begun().is_empty(), "and it was not begun");
    assert!(buttons(cx, &world).is_empty(), "a run that waits for a yes is not offered a second time, and there is nothing to turn on");
    assert_eq!(said(cx, &world), None, "an offer is not a refusal");

    // Try once now uncovers the question itself. Reopen to check that the pending
    // handover still cannot paint over Close or take its click.
    assert!(world.ws.read_with(cx, |ws, _| ws.assistants.notes.card.is_none()), "the trial uncovered the preview");
    assert!(drawn(cx, &world).iter().any(|one| one == "chat-delegate-go"));
    open(cx, &world, &watch);
    assert!(buttons(cx, &world).is_empty(), "the pending trial cannot be started a second time");
    press_on_card(cx, &world, "assistant-notes-close");
    assert!(world.ws.read_with(cx, |ws, _| ws.assistants.notes.card.is_none()), "Close leaves the card even with the offer underneath");
    assert!(world.wires.begun().is_empty(), "closing the card did not approve the handover");
    let offer = card(cx, &world).expect("the preview stands over the field of the Thread that made the trigger");
    assert_eq!((offer.recipient.as_str(), offer.agent.as_str()), ("Mira", "Codex"), "who answers for the work, and who does it");
    assert!(!offer.edits && !offer.spoken && offer.pieces.is_empty(), "a trial only reads, and what it is told is the brief alone");
    let seen = drawn(cx, &world);
    for name in ["chat-delegate", "chat-delegate-go", "chat-delegate-later"] {
        assert!(seen.iter().any(|one| one == name), "{name} is drawn: {seen:?}");
    }
    let task = task_of(&world, &offer.op);
    assert_eq!(task.phase, Phase::Proposed, "it waits for the person");
    assert!(matches!(task.origin, Origin::Scheduled { .. }), "it is the run of the trigger: {:?}", task.origin);

    // Later: the card is put away and the offer stands, undecided.
    click(cx, world.handle, "chat-delegate", "chat-delegate-later");
    assert!(!drawn(cx, &world).iter().any(|one| one == "chat-delegate"), "put away");
    assert_eq!(task_of(&world, &offer.op).phase, Phase::Proposed, "and nothing was decided");
    assert!(world.wires.begun().is_empty());

    open(cx, &world, &watch);
    press_on_card(cx, &world, "assistant-notes-wake-review-0");
    let restored = card(cx, &world).expect("review restores the deferred request");
    assert_eq!((&restored.key, &restored.op), (&offer.key, &offer.op));
    assert_eq!(task_of(&world, &offer.op).phase, Phase::Proposed);
    assert_eq!(tasks_kept(&world), 1);
    assert!(world.wires.begun().is_empty());
    click(cx, world.handle, "chat-delegate", "chat-delegate-later");

    // No: the task is taken back, nothing was begun, and the trigger may be tried again.
    press_chip(cx, world.handle, "chat-foot-chip-agents");
    click(cx, world.handle, "chat-delegate", "chat-delegate-show-0");
    let offer = card(cx, &world).expect("asked for again, the card stands as it did");
    press(cx, &world, DelegateAct::Decline { key: offer.key.clone(), op: offer.op.clone() });
    let task = task_of(&world, &offer.op);
    assert_eq!((task.phase, task.outcome), (Phase::Ended, Some(Outcome::Withdrawn)), "the task is taken back, and it says so");
    assert!(world.wires.begun().is_empty(), "nothing was begun");
    open(cx, &world, &watch);
    assert_eq!(buttons(cx, &world), ["assistant-notes-wake-0-try"], "the run is over and the trigger was never tried as it is: a try by hand again, and nothing to turn on");
    assert!(watch.triggers.read().get(&watch.trigger).is_some_and(|one| !one.is_enabled()), "and it is still off");
    assert_eq!(tasks_kept(&world), 1, "no other task was made by a no");
}

#[gpui_kit::test]
fn a_yes_on_the_thread_is_the_trial_and_then_a_press_turns_it_on_pauses_it_and_puts_it_back(cx: &mut TestAppContext) {
    let world = world(cx, "wake-yes");
    let watch = watching(cx, &world);
    open(cx, &world, &watch);
    press_on_card(cx, &world, "assistant-notes-wake-0-try");
    leave(cx, &world);
    assert!(world.wires.begun().is_empty(), "nothing begins until the person says yes on the card");

    let offer = yes(cx, &world);
    let begun = world.wires.begun();
    assert_eq!(begun.len(), 1, "one Thread was begun, by the press");
    assert_eq!((begun[0].agent.as_str(), begun[0].access, begun[0].folder.as_path()), ("codex", Access::Read, world.root.as_path()), "as the card named it");
    assert!(begun[0].first_message.contains(BRIEF), "with the brief of the trigger: {}", begun[0].first_message);
    let task = task_of(&world, &offer.op);
    assert_eq!(task.phase, Phase::Running);
    assert!(matches!(task.origin, Origin::Scheduled { .. }));

    open(cx, &world, &watch);
    assert_eq!(buttons(cx, &world), ["assistant-notes-wake-0-on"], "a trial that began its Thread is a trial: it can be turned on, and is not offered again");
    press_on_card(cx, &world, "assistant-notes-wake-0-on");
    assert_eq!(buttons(cx, &world), ["assistant-notes-wake-0-pause"], "on: it can be paused");
    press_on_card(cx, &world, "assistant-notes-wake-0-pause");
    assert_eq!(buttons(cx, &world), ["assistant-notes-wake-0-resume"], "paused: it can be put back");
    press_on_card(cx, &world, "assistant-notes-wake-0-resume");
    assert_eq!(buttons(cx, &world), ["assistant-notes-wake-0-pause"]);
    assert_eq!(said(cx, &world), None);

    // It is on, and nothing woke: the one task is the one that was said yes to, and no other yes was asked for.
    leave(cx, &world);
    assert_eq!(tasks_kept(&world), 1, "no task was made by the clock");
    assert_eq!(world.wires.begun().len(), 1, "no other Thread was begun");
    assert_eq!(world.stores.grants.read().grants().len(), 1, "no other yes was asked for");
    assert!(world.stores.grants.read().rules().is_empty(), "and no rule was made: it is asked of apart, and nobody pressed it");
}

#[gpui_kit::test]
fn a_try_that_is_refused_says_so_on_the_card_and_writes_nothing(cx: &mut TestAppContext) {
    let world = world(cx, "wake-refused");
    let watch = watching(cx, &world);
    open(cx, &world, &watch);
    assert_eq!(buttons(cx, &world), ["assistant-notes-wake-0-try"]);

    // Mira is put away between the look and the press: what was drawn is no longer so.
    let seen = world.stores.people.read().get(&watch.mira).map(|one| one.revision).expect("Mira is kept");
    world.stores.people.archive(&watch.mira, seen).expect("Mira is put away");
    press_on_card(cx, &world, "assistant-notes-wake-0-try");
    assert!(said(cx, &world).is_some(), "what was refused is said, in words, on the card");
    assert!(buttons(cx, &world).is_empty(), "and the card, read again, offers nothing for what cannot run now");
    assert_eq!(tasks_kept(&world), 0, "no task was written down");
    assert_eq!(world.stores.grants.read().grants().len(), 0, "no yes was asked for");
    assert!(world.wires.begun().is_empty(), "and nothing was begun");
    leave(cx, &world);
    assert!(card(cx, &world).is_none(), "no preview stands for a run that did not happen");
}

#[gpui_kit::test]
fn a_trigger_is_tried_allowed_and_turned_on_and_then_a_change_is_one_run_no_change_none_and_a_pause_the_end_of_it(cx: &mut TestAppContext) {
    let world = world(cx, "wake-day");
    let watch = watching_when(cx, &world, CHANGE);
    let clock = on_clock(cx, &world, MOMENT + 1);

    // The way in. Nothing is on, so the window waits for nothing, and the card offers a try and nothing else.
    start_clock(cx, &world);
    assert!(!stepping(cx, &world), "no timer is made for a trigger that is off");
    open(cx, &world, &watch);
    assert_eq!(buttons(cx, &world), ["assistant-notes-wake-0-try"]);

    // The probe, and the person's explicit yes on the Thread that made the trigger: only that yes begins the trial, and what it found comes back to that Thread.
    press_on_card(cx, &world, "assistant-notes-wake-0-try");
    leave(cx, &world);
    assert!(world.wires.begun().is_empty(), "a try begins nothing");
    let trial = yes(cx, &world);
    assert_eq!(world.wires.begun().len(), 1, "the yes begins the trial, once");
    finish(cx, &world, CHILD, "The build is quiet.");
    let told = world.wires.told();
    assert_eq!(told.len(), 1, "the result of the trial came back: {told:?}");
    assert_eq!(told[0].kind, ReportKind::Result);
    assert!(told[0].text.contains("The build is quiet."), "{}", told[0].text);
    assert_eq!(task_of(&world, &trial.op).phase, Phase::Ended);

    // Turned on, it is stepped by the window itself from then on, and the press made no run.
    open(cx, &world, &watch);
    assert_eq!(buttons(cx, &world), ["assistant-notes-wake-0-on"]);
    press_on_card(cx, &world, "assistant-notes-wake-0-on");
    assert_eq!(buttons(cx, &world), ["assistant-notes-wake-0-pause"]);
    leave(cx, &world);
    assert!(stepping(cx, &world), "a trigger is on, so the window steps it");
    assert_eq!(tasks_kept(&world), 1, "turning it on made no run");

    // An edit before the first timer tick used to become the baseline and disappear.
    cx.run_until_parked();
    assert!(watch.triggers.read().get(&watch.trigger).is_some_and(|one| one.cursor.baseline.is_some()), "the first look starts when enabled");

    // No change after that first look makes no run.
    for _ in 0..3 {
        tick(cx, &clock, 10);
    }
    assert_eq!(tasks_kept(&world), 1, "files that did not change are no run");
    assert!(watch.triggers.read().get(&watch.trigger).is_some_and(|one| one.cursor.baseline.is_some()), "they were looked at, and the files as they are were noted");

    // A change is waited on until it has stayed as it is, and then it is ONE run, which waits for a yes on the Thread that made the trigger.
    edit(&world, "fn parse() { todo!() }\n");
    tick(cx, &clock, 10);
    assert_eq!(tasks_kept(&world), 1, "a change is waited on until it has stayed as it is");
    tick(cx, &clock, 10);
    assert_eq!(tasks_kept(&world), 2, "then it is one run");
    for _ in 0..3 {
        tick(cx, &clock, 10);
    }
    assert_eq!(tasks_kept(&world), 2, "and the same change is not a second");
    settle(cx, world.handle);
    let offer = card(cx, &world).expect("the run waits for a yes, over the field of the Thread that made the trigger");
    assert_ne!(offer.op, trial.op, "it is a run of its own");
    let task = task_of(&world, &offer.op);
    assert_eq!(task.phase, Phase::Proposed, "it waits for the person");
    assert!(matches!(task.origin, Origin::Scheduled { .. }), "it is a run of the trigger: {:?}", task.origin);
    assert_eq!(world.wires.begun().len(), 1, "nothing was begun by the clock");
    assert_eq!(world.stores.grants.read().grants().len(), 2, "a yes was asked for each of the two runs");
    assert!(world.stores.grants.read().rules().is_empty(), "no rule was made, and none gave a yes");

    // The person's yes begins it, told what woke it, and its result comes back, once.
    let allowed = yes(cx, &world);
    assert_eq!(allowed.op, offer.op);
    let begun = world.wires.begun();
    assert_eq!(begun.len(), 2, "the yes begins the Thread of the run");
    assert!(begun[1].first_message.contains(BRIEF) && begun[1].first_message.contains("changed in this project"), "{}", begun[1].first_message);
    // Keep the card open as the run ends. There is no new offer to refresh it.
    open(cx, &world, &watch);
    let shown_stage = |cx: &mut TestAppContext| {
        world.ws.read_with(cx, |ws, _| ws.assistants.notes.card.as_ref()?.wakes.first()?.status.last.as_ref().map(|line| line.stage))
    };
    assert!(shown_stage(cx).is_some_and(|stage| stage.is_open()));
    finish(cx, &world, SECOND, "One file now stops with a todo.");
    let told = world.wires.told();
    assert_eq!(told.len(), 2, "the result of the run came back, once: {told:?}");
    assert!(told[1].text.contains("stops with a todo"), "{}", told[1].text);
    tick(cx, &clock, 10);
    assert_eq!(watch.triggers.read().receipts().len(), 2, "the history is the trial and the run of the change");
    assert_eq!(open_runs(&watch), 0, "and both are over");
    assert_eq!(shown_stage(cx), Some(crate::assistant_triggers::record::Stage::Finished));

    // A pause is the end of it: the window stops waiting for the trigger, and a change after it wakes nothing.
    assert_eq!(buttons(cx, &world), ["assistant-notes-wake-0-pause"]);
    press_on_card(cx, &world, "assistant-notes-wake-0-pause");
    leave(cx, &world);
    edit(&world, "fn parse() { todo!(); todo!() }\n");
    for _ in 0..4 {
        tick(cx, &clock, 10);
    }
    assert_eq!(tasks_kept(&world), 2, "a paused trigger wakes nothing");
    assert_eq!(world.wires.begun().len(), 2, "and nothing was begun");
    assert!(!stepping(cx, &world), "the window does not wait for it any more");

    // Put back, it is stepped again.
    open(cx, &world, &watch);
    assert_eq!(buttons(cx, &world), ["assistant-notes-wake-0-resume"]);
    press_on_card(cx, &world, "assistant-notes-wake-0-resume");
    assert!(stepping(cx, &world), "put back, it is stepped again");
    assert_eq!(said(cx, &world), None);
}

fn allow_runs(cx: &mut TestAppContext, world: &World, watch: &Watch) {
    // The trial, and the yes that the person kept apart from giving it: a rule for a few runs of this trigger.
    open(cx, world, watch);
    press_on_card(cx, world, "assistant-notes-wake-0-try");
    leave(cx, world);
    yes(cx, world);
    let keep = cx.update(|cx| world.ws.read(cx).delegation_of(MINE, cx)).keep.clone().expect("the question of a rule stands apart");
    press(cx, world, DelegateAct::Keep { grant: keep.grant.clone() });
    assert_eq!(world.stores.grants.read().rules().len(), 1, "one rule, made by that press");
    finish(cx, world, CHILD, "The build is quiet.");
    open(cx, world, watch);
    press_on_card(cx, world, "assistant-notes-wake-0-on");
    leave(cx, world);
}

#[gpui_kit::test]
fn a_single_due_time_dispatches_once_and_the_window_follows_it_until_it_finishes(cx: &mut TestAppContext) {
    let world = world(cx, "wake-once");
    let watch = watching_when(cx, &world, "at 2027-01-15 11:01");
    let clock = on_clock(cx, &world, MOMENT + 1);

    allow_runs(cx, &world, &watch);
    tick(cx, &clock, 40);
    assert_eq!(world.wires.begun().len(), 1);
    // The window slept through the due minute, but came back inside the grace period.
    tick(cx, &clock, 90);
    assert_eq!(world.wires.begun().len(), 2);
    assert_eq!(open_runs(&watch), 1);
    tick(cx, &clock, 10);
    assert!(stepping(cx, &world));
    finish(cx, &world, SECOND, "The build passed.");
    for _ in 0..3 {
        tick(cx, &clock, 10);
    }
    assert_eq!(open_runs(&watch), 0);
    assert!(!stepping(cx, &world));
    assert_eq!((tasks_kept(&world), world.wires.begun().len()), (2, 2));
}

#[gpui_kit::test]
fn a_rule_that_a_person_made_has_the_run_of_a_change_begin_by_itself_once_and_a_rule_taken_back_covers_nothing(cx: &mut TestAppContext) {
    let world = world(cx, "wake-rule");
    let watch = watching_when(cx, &world, CHANGE);
    let clock = on_clock(cx, &world, MOMENT + 1);

    allow_runs(cx, &world, &watch);

    // A change is one run, and the rule that the person made gave its yes: it is begun, once, with no card and no press.
    for _ in 0..3 {
        tick(cx, &clock, 10);
    }
    edit(&world, "fn parse() { todo!() }\n");
    for _ in 0..2 {
        tick(cx, &clock, 10);
    }
    assert_eq!(tasks_kept(&world), 2, "one run for the change");
    assert_eq!(world.wires.begun().len(), 2, "begun by the rule of the person's");
    assert!(card(cx, &world).is_none(), "no card asks for a yes that a rule gave");
    for _ in 0..3 {
        tick(cx, &clock, 10);
    }
    assert_eq!((tasks_kept(&world), world.wires.begun().len()), (2, 2), "the same change is not a second run");
    let rules = world.stores.grants.read().rules().to_vec();
    assert_eq!((rules[0].uses, rules[0].used), (5, 1), "the rule was used once");
    finish(cx, &world, SECOND, "One file now stops with a todo.");
    assert_eq!(world.wires.told().len(), 2, "its result came back");

    // The rule is taken back: the next change is a run again, and it waits for a yes.
    let listed = cx.update(|cx| world.ws.read(cx).delegation_of(MINE, cx)).rules.clone();
    assert_eq!(listed.len(), 1, "the card of the agents lists the rule");
    press(cx, &world, DelegateAct::Revoke { rule: listed[0].id.clone() });
    edit(&world, "fn parse() { todo!(); todo!() }\n");
    for _ in 0..3 {
        tick(cx, &clock, 10);
    }
    settle(cx, world.handle);
    assert_eq!(tasks_kept(&world), 3, "the change is a run");
    assert_eq!(world.wires.begun().len(), 2, "and nothing begins it by itself now");
    assert!(card(cx, &world).is_some(), "it waits for a yes");
}

mod sweep_recovery;
