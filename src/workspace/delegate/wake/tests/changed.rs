//! A run that comes by itself and is offered by the window's own door (`OfferDoor`), when the assistant is changed in the moment between the last look of the step and the offer, or when the offer cannot
//! be made at all. The offer is for the assistant as it was when its task was written, and a yes, a rule's or a person's, is bound to that task, so it is that task that is held to what the trigger was
//! switched on for: an offer for another is taken back and told to nobody, and the trigger is paused for a person to look at. An offer that fails leaves no proposal behind that nobody can say yes
//! to. A run that a rule gave its yes to is begun by the window a step later, and only while its trigger is on for what the run was written for (`Clock::held`). The assistants, the tasks, the yes's
//! and the triggers are files of the test's own; no agent is started and no account is read.

use super::*;
use crate::assistant_tasks::phase::Outcome;
use crate::assistant_triggers::record::{Pause, State, press_of};
use crate::assistants::lifecycle::Edit as AssistantEdit;
use crate::assistants::record::Seat;

/// A door that does something else once, right before it hands a run out, and is the real one for the rest: what a person does between the last look of a step at who would run and the offer.
struct Before<'a, F> {
    door: &'a dyn Door,
    then: Mutex<Option<F>>,
}

impl<F: FnOnce() + std::marker::Send> Door for Before<'_, F> {
    fn place(&self, trigger: &Trigger) -> Result<(), Barred> {
        self.door.place(trigger)
    }

    fn stand(&self, trigger: &Trigger) -> Result<Stand, Barred> {
        self.door.stand(trigger)
    }

    fn launch(&self, trigger: &Trigger, shot: &Shot<'_>) -> Launched {
        let then = lock(&self.then).take();
        if let Some(then) = then {
            then();
        }
        self.door.launch(trigger, shot)
    }
}

/// What a person does to Mira while a step is on its way: she is given another model for her work.
fn retune(people: &People, mira: &AssistantId) {
    let seen = people.read().get(mira).map(|one| one.revision).expect("Mira is kept");
    let works = Seat { agent: "codex".into(), model: Some("gpt-next".into()) };
    people.edit(mira, seen, AssistantEdit { works: Some(Some(works)), ..AssistantEdit::default() }).expect("Mira is given another model");
}

#[test]
fn an_assistant_changed_between_the_last_look_of_a_step_and_the_offer_is_not_offered_as_what_it_is_then_and_goes_on_by_a_yes() {
    for (tag, by_rule) in [("offer-changed", false), ("offer-changed-rule", true)] {
        let rig = rig(tag);
        let file = rig.source_file("fn parse() {}\n");
        let id = rig.make_for(r#"on file_changed "src/**/*.rs" debounce 1s"#, Quota { at_once: 2, ..Quota::default() });
        let grant = rig.turned_on(&id);
        if by_rule {
            // The person keeps the yes that they gave, apart from giving it: a rule for a few times.
            rig.doors(|handoffs| handoffs.remember(&grant, Bounds { uses: 5, seconds: 7 * 24 * 60 * 60 })).expect("a rule is made");
        }
        let wheres = rig.wheres();
        let door = OfferDoor { stores: &rig.stores, run: "run-test", wheres: &wheres, fresh: Mutex::new(Vec::new()) };
        let (people, mira) = (&rig.stores.people, &rig.mira);
        let hooked = Before { door: &door, then: Mutex::new(Some(|| retune(people, mira))) };
        let driver = Driver::new(&rig.triggers, &rig.stores.tasks, &hooked, &Disk, &Unreported, Caps::default());

        driver.step(NOW + 10);
        std::fs::write(&file, "fn parse() { todo!() }\n").expect("the file changes");
        assert!(driver.step(NOW + 20).woke.is_empty(), "{tag}: the change is seen first");
        let step = driver.step(NOW + 30);
        let [(_, Woke::Refused { n: Some(2), barred: Barred::Changed(words) })] = step.woke.as_slice() else { panic!("{tag}: {step:?}") };
        assert!(words.contains(Stand::AGENT), "{tag}: it says what changed: {words}");

        // The task was written for the assistant as it was then, which is not what the trigger was switched on for: it is taken back, nothing waits for a yes to it and nothing is begun.
        let task = rig.stores.tasks.read().by_press(&press_of(&id, 2)).cloned().expect("the offer was written down as a task");
        assert_eq!((task.phase, task.outcome), (Phase::Ended, Some(Outcome::Withdrawn)), "{tag}: taken back");
        assert_eq!(task.executor.model.as_deref(), Some("gpt-next"), "{tag}: it was written as the assistant is then, and is not offered");
        assert!(rig.stores.grants.read().pending().next().is_none(), "{tag}: no card waits for a yes to it");
        assert!(lock(&door.fresh).is_empty(), "{tag}: the window is told of no run, so it begins nothing");
        assert_eq!(rig.agents.begun().len(), 1, "{tag}: no Thread was begun but the trial's");
        if by_rule {
            let rules = rig.stores.grants.read().rules().to_vec();
            assert_eq!((rules[0].uses, rules[0].used), (5, 0), "{tag}: the rule was not used for it, or the use went back to it");
        }
        let state = rig.triggers.read().get(&id).map(|one| one.state.clone()).expect("the trigger is kept");
        assert!(matches!(state, State::Paused { why: Pause::Changed, .. }), "{tag}: paused for a person to look at: {state:?}");

        // A person puts it back for what the assistant is now. The next change is offered once, as that assistant, and the one that was taken back is not made again.
        rig.engine.act(&id, Do::Resume, NOW + 31).expect("a person puts it back");
        // Resume clears the file cursor. First read the baseline, then change the file.
        // The last scan was at +30. A step at +32 is inside the five-second read interval.
        let baseline = driver.step(NOW + 35);
        assert_eq!(baseline.looks, 1, "{tag}: the driver read the resumed folder");
        assert!(baseline.woke.is_empty(), "{tag}: no replay at resume");
        std::fs::write(&file, "fn parse() { todo!(); todo!() }\n").expect("the file changes again");
        assert!(driver.step(NOW + 40).woke.is_empty(), "{tag}: the change is seen first");
        let again = driver.step(NOW + 50);
        assert!(matches!(again.woke.as_slice(), [(_, Woke::Waiting { n: 3, .. })]), "{tag}: {again:?}");
        assert_eq!(lock(&door.fresh).len(), 1, "{tag}: the window is told of the one run");
        let next = rig.stores.tasks.read().by_press(&press_of(&id, 3)).cloned().expect("the next moment was written down");
        assert_eq!(next.executor.model.as_deref(), Some("gpt-next"), "{tag}: as the assistant is now");
        assert_eq!(rig.stores.tasks.read().all().len(), 3, "{tag}: the trial, the moment that was taken back and the next one: no task twice");
        assert_eq!(rig.stores.tasks.read().by_press(&press_of(&id, 2)).map(|task| task.phase), Some(Phase::Ended), "{tag}: and the one that was taken back stays so");
    }
}

/// What a person does to the trigger between the step that offered a run and the moment the window would begin it.
#[derive(Clone, Copy)]
enum Since {
    Nothing,
    Closed,
    Paused,
    SwitchedOff,
    PutBackForAnotherModel,
    PutBackUnchanged,
}

#[test]
fn a_run_that_a_rule_gave_its_yes_to_is_begun_only_while_its_trigger_is_on_for_what_it_was_written_for() {
    for (tag, since) in [
        ("held-nothing", Since::Nothing),
        ("held-paused", Since::Paused),
        ("held-closed", Since::Closed),
        ("held-off", Since::SwitchedOff),
        ("held-other", Since::PutBackForAnotherModel),
        ("held-resumed", Since::PutBackUnchanged),
    ] {
        let rig = rig(tag);
        let file = rig.source_file("fn parse() {}\n");
        let id = rig.make_for(r#"on file_changed "src/**/*.rs" debounce 1s"#, Quota { at_once: 2, ..Quota::default() });
        let grant = rig.turned_on(&id);
        rig.doors(|handoffs| handoffs.remember(&grant, Bounds { uses: 5, seconds: 7 * 24 * 60 * 60 })).expect("a rule is made");
        let (clock, wheres) = (rig.engine.clock().expect("a clock"), rig.wheres());
        clock.step(NOW + 10, &wheres);
        std::fs::write(&file, "fn parse() { todo!() }\n").expect("the file changes");
        assert!(clock.step(NOW + 20, &wheres).is_empty(), "{tag}: the change is seen first");
        let woke = clock.step(NOW + 30, &wheres);
        assert!(woke.len() == 1 && woke[0].by_rule, "{tag}: one run, and the rule gave its yes");

        // What a person does after the step and before the window begins the run.
        match since {
            Since::Nothing => {}
            Since::Closed => rig.stores.people.close_binding(&rig.mira, rig.source.binding.as_ref().unwrap()).unwrap(),
            Since::Paused => rig.engine.act(&id, Do::Pause, NOW + 31).expect("a pause is taken"),
            Since::SwitchedOff => rig.triggers.change(|book| book.disable(&id, NOW + 31)).expect("it is switched off"),
            Since::PutBackUnchanged => {
                rig.engine.act(&id, Do::Pause, NOW + 31).unwrap();
                rig.engine.act(&id, Do::Resume, NOW + 32).unwrap();
            }
            Since::PutBackForAnotherModel => {
                rig.engine.act(&id, Do::Pause, NOW + 31).expect("a pause is taken");
                retune(&rig.stores.people, &rig.mira);
                rig.engine.act(&id, Do::Resume, NOW + 32).expect("a person puts it back");
            }
        }
        let held = matches!(since, Since::Nothing);
        assert_eq!(clock.held(&woke[0]), held, "{tag}: begun only while the trigger is on for what the run was written for");
        let operation = OperationId::try_from(woke[0].operation.clone()).expect("the id of a task");
        let task = rig.stores.tasks.read().get(&operation).cloned().expect("the task is kept");
        let rules = rig.stores.grants.read().rules().to_vec();
        if held {
            assert!(!task.phase.is_ended(), "{tag}: the run is left as it was, for the window to begin");
            assert_eq!((rules[0].uses, rules[0].used), (5, 1), "{tag}: the rule was used for it");
        } else {
            assert_eq!((task.phase, task.outcome), (Phase::Ended, Some(Outcome::Withdrawn)), "{tag}: the offer is taken back");
            assert_eq!((rules[0].uses, rules[0].used), (5, 0), "{tag}: the use of the rule went back to it");
        }
        assert_eq!(rig.agents.begun().len(), 1, "{tag}: nothing was begun here: no Thread but the trial's");
    }
}

#[test]
fn an_offer_that_could_not_be_made_leaves_no_task_that_waits_for_a_yes_that_nobody_can_give() {
    let rig = rig("offer-failed");
    let file = rig.source_file("fn parse() {}\n");
    let id = rig.make_for(r#"on file_changed "src/**/*.rs" debounce 1s"#, Quota { at_once: 2, ..Quota::default() });
    rig.turned_on(&id);
    // The file of the yes's cannot be written over: the task is written down, and then the offer cannot be.
    let blocked = crate::testkit::scratch::fresh("wake-offer-failed-grants");
    std::fs::write(blocked.join("a-file"), "not a folder").expect("a file");
    let broken = Stores { people: rig.stores.people.clone(), tasks: rig.stores.tasks.clone(), grants: Grants::at(blocked.join("a-file").join("grants.json")) };
    let wheres = rig.wheres();
    let door = OfferDoor { stores: &broken, run: "run-test", wheres: &wheres, fresh: Mutex::new(Vec::new()) };
    let driver = Driver::new(&rig.triggers, &rig.stores.tasks, &door, &Disk, &Unreported, Caps::default());

    driver.step(NOW + 10);
    std::fs::write(&file, "fn parse() { todo!() }\n").expect("the file changes");
    assert!(driver.step(NOW + 20).woke.is_empty(), "the change is seen first");
    let step = driver.step(NOW + 30);
    let [(_, Woke::Refused { n: Some(2), barred: Barred::Trouble(_) })] = step.woke.as_slice() else { panic!("{step:?}") };
    let task = rig.stores.tasks.read().by_press(&press_of(&id, 2)).cloned().expect("the task was written down before the offer failed");
    assert_eq!((task.phase, task.outcome), (Phase::Ended, Some(Outcome::Withdrawn)), "it is taken back: it is no proposal for anyone to say yes to");
    assert!(lock(&door.fresh).is_empty(), "the window is told of no run");
    assert!(rig.triggers.read().get(&id).is_some_and(|one| one.is_enabled()), "a trouble with the offer is no change of the assistant: the trigger stays on");
    assert_eq!(rig.agents.begun().len(), 1, "no Thread was begun but the trial's");
}
