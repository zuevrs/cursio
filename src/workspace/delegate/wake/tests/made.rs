//! What the window's own `Wake` does when the card asks for new background work (`Wake::make`): it is made SWITCHED OFF, from the Thread that the assistant itself has had in the Project and from no other,
//! and nothing is tried, said yes to, turned on or woken by making it. Where the assistant has had no Thread of its own in the Project, or what was typed cannot be kept, nothing is kept and the
//! refusal says why. The assistants, the tasks, the yes's and the triggers are files of the test's own; no agent is started and no account is read.

use super::*;
use crate::assistants::id::ProjectId;
use crate::assistant_triggers::event::{WHEN_FILES, WHEN_HOURLY, WHEN_WEEKDAYS};
use crate::assistant_triggers::{MOST_PER_ASSISTANT, record::State};

const BRIEF: &str = "Look at what changed and say whether it needs a person.";

/// What a person types on the card, for the Project of the rig.
fn typed(rig: &Rig, when: &str, brief: &str) -> Ask {
    Ask { check_in: false, project: ProjectId::of("", &rig.root), when: when.to_string(), brief: brief.to_string() }
}

/// An assistant of the same Project as Mira that has not talked yet: no Thread is tied to it.
fn nora(rig: &Rig) -> AssistantId {
    rig.stores
        .people
        .create(Draft { talks: seat("claude"), works: Some(seat("codex")), ..of_project("Nora", &rig.root.to_string_lossy()) })
        .expect("Nora is made")
}

#[test]
fn work_that_is_added_is_switched_off_from_the_assistants_own_thread_and_nothing_wakes_by_itself() {
    let rig = rig("made-off");
    let id = rig.engine.make(&rig.mira, typed(&rig, "weekdays 09:00", BRIEF), NOW).expect("it is made");

    let book = rig.triggers.read();
    let one = book.get(&id).expect("it is kept");
    assert_eq!(one.state, State::Disabled, "made switched off, and nothing turned it on");
    assert!(one.approved.is_none() && one.trial.is_none(), "it has been neither allowed nor tried");
    assert_eq!(one.source, rig.source, "it is made from the Thread that the assistant itself has had in the Project");
    assert_eq!(one.assistant, rig.mira);
    assert_eq!((one.access, one.when.as_str(), one.brief.as_str()), (Access::Read, "weekdays 09:00", BRIEF), "it only reads, and what it waits for and does is what was typed");
    assert_eq!(one.quota, Quota::default(), "with the usual limits");
    assert_eq!(PathBuf::from(&one.folder), rig.root, "in the folder of the Project");
    drop(book);

    let shown = rig.engine.shown(&rig.mira, NOW + 1);
    assert_eq!(shown.len(), 1, "it is listed at once");
    assert_eq!(shown[0].status.said, Said::Off, "as off");
    assert_eq!(shown[0].status.next, Next::Off, "with nothing armed");
    assert!(shown[0].preview.is_ok(), "and what it would do is told before it is tried");
    assert!(rig.stores.tasks.read().all().is_empty(), "no task was written down");
    assert!(rig.stores.grants.read().grants().is_empty(), "no yes was asked for");
    assert!(rig.triggers.read().receipts().is_empty(), "no run was written down");
    assert!(rig.agents.begun().is_empty(), "no agent was started");

    // Days pass: what is off is not looked at, and nothing is woken, with the clock stepped as the window steps it.
    let (clock, wheres) = (rig.engine.clock().expect("a clock"), rig.wheres());
    assert!(clock.owners().is_empty(), "nothing is on, so there is nothing to step");
    for day in 1..=3 {
        assert!(clock.step(NOW + day * 86_400, &wheres).is_empty(), "a day later it still wakes nothing (day {day})");
    }
    assert!(rig.stores.tasks.read().all().is_empty() && rig.agents.begun().is_empty());
}

#[test]
fn a_time_and_a_change_of_files_are_what_a_person_may_say_and_each_is_kept_as_it_was_said() {
    let rig = rig("made-words");
    for when in [WHEN_WEEKDAYS, WHEN_HOURLY, WHEN_FILES, "daily 18:30", "weekly mon 10:00"] {
        let id = rig.engine.make(&rig.mira, typed(&rig, when, BRIEF), NOW).unwrap_or_else(|fault| panic!("{when:?} is refused: {fault:?}"));
        let book = rig.triggers.read();
        let one = book.get(&id).expect("it is kept");
        assert_eq!(one.when, when, "what it waits for is as it was said");
        assert_eq!(one.state, State::Disabled, "{when:?} is made off");
    }
    assert_eq!(rig.triggers.read().all().len(), 5);
}

#[test]
fn an_assistant_that_has_had_no_thread_in_the_project_is_made_no_work_from_and_nothing_is_guessed() {
    let rig = rig("made-none");
    let nora = nora(&rig);

    let refused = rig.engine.make(&nora, typed(&rig, "every 1h", BRIEF), NOW);
    assert!(matches!(refused, Err(WakeFault::Scope(_))), "it has not talked here yet, and the refusal says so: {refused:?}");
    assert!(rig.triggers.read().all().is_empty(), "nothing was kept: Mira's Thread, in the same Project, was not taken in its place");

    // Once she has had her first Thread there, the work is made from hers, and it is not Mira's.
    tie(&rig.stores.people, &nora, &rig.root, "claude", "nora-thread");
    let id = rig.engine.make(&nora, typed(&rig, "every 1h", BRIEF), NOW + 1).expect("made once she has talked");
    let book = rig.triggers.read();
    let one = book.get(&id).expect("it is kept");
    assert_eq!((one.assistant.clone(), one.source.thread.as_str(), one.source.agent.as_str(), one.source.host.as_str()), (nora, "nora-thread", "claude", ""));
    assert_ne!(one.source.thread, rig.source.thread, "and not the Thread of the other assistant of the Project");
    assert_eq!(book.all().len(), 1);
}

#[test]
fn what_cannot_be_kept_is_refused_in_words_and_nothing_is_written() {
    let rig = rig("made-refused");

    let github = rig.engine.make(&rig.mira, typed(&rig, "on github pr_opened", BRIEF), NOW);
    assert!(matches!(github, Err(WakeFault::Unsupported(_))), "nothing in the window feeds news from GitHub, so it is not offered to wait for them: {github:?}");
    for (when, brief) in [("whenever it suits", BRIEF), ("weekdays 25:99", BRIEF), ("every 1h", "   "), ("", BRIEF)] {
        let refused = rig.engine.make(&rig.mira, typed(&rig, when, brief), NOW);
        assert!(refused.is_err(), "{when:?} with {brief:?} is refused: {refused:?}");
    }
    let elsewhere = Ask { project: ProjectId::of("", Path::new("/no/such/project")), ..typed(&rig, "every 1h", BRIEF) };
    let refused = rig.engine.make(&rig.mira, elsewhere, NOW);
    assert!(matches!(refused, Err(WakeFault::Scope(_))), "a Project that the assistant may not work in is refused: {refused:?}");

    let seen = rig.stores.people.read().get(&rig.mira).map(|one| one.revision).expect("Mira is kept");
    rig.stores.people.archive(&rig.mira, seen).expect("Mira is put away");
    let refused = rig.engine.make(&rig.mira, typed(&rig, "every 1h", BRIEF), NOW);
    assert!(matches!(refused, Err(WakeFault::Scope(_))), "an assistant that is put away is refused: {refused:?}");

    assert!(rig.triggers.read().all().is_empty(), "nothing was kept by any of them");
    assert!(rig.stores.tasks.read().all().is_empty() && rig.stores.grants.read().grants().is_empty() && rig.agents.begun().is_empty());
}

#[test]
fn the_most_that_one_assistant_keeps_is_said_and_the_next_is_refused_with_the_others_untouched() {
    let rig = rig("made-full");
    for n in 0..MOST_PER_ASSISTANT {
        rig.engine.make(&rig.mira, typed(&rig, "every 1h", &format!("{BRIEF} ({n})")), NOW).expect("made");
    }
    let refused = rig.engine.make(&rig.mira, typed(&rig, "every 1h", BRIEF), NOW);
    assert!(matches!(refused, Err(WakeFault::Full { most: MOST_PER_ASSISTANT, .. })), "{refused:?}");
    assert_eq!(rig.triggers.read().all().len(), MOST_PER_ASSISTANT, "no more was kept");
    assert_eq!(rig.engine.shown(&rig.mira, NOW + 1).len(), MOST_PER_ASSISTANT, "and all of it is listed");
}

#[test]
fn what_was_added_is_tried_by_hand_then_turned_on_paused_and_put_back_and_its_result_is_owed_to_its_own_thread() {
    let rig = rig("made-chain");
    let id = rig.engine.make(&rig.mira, typed(&rig, "every 1h", BRIEF), NOW).expect("it is made");
    assert_eq!(rig.engine.act(&id, Do::TurnOn, NOW + 1), Err(WakeFault::NotTrialled), "it cannot be turned on before it was tried as it is");
    assert_eq!(rig.status(NOW + 2).next, Next::Off, "it stays off");
    assert!(rig.stores.tasks.read().all().is_empty(), "and the refusal wrote nothing down");

    rig.turned_on(&id);
    assert_eq!(rig.task().caller, rig.source, "the result of its trial is owed to the Thread that it was made from");
    assert_eq!(rig.agents.begun().len(), 1, "one Thread was begun, by the yes");
    assert!(matches!(rig.status(NOW + 4).next, Next::At(_)), "now it waits for its time");
    rig.engine.act(&id, Do::Pause, NOW + 5).expect("a pause is taken");
    assert_eq!(rig.status(NOW + 6).said, Said::PausedByYou);
    rig.engine.act(&id, Do::Resume, NOW + 7).expect("a person puts it back");
    assert!(matches!(rig.status(NOW + 8).next, Next::At(_)));
    assert_eq!(rig.stores.tasks.read().all().len(), 1, "no task but the trial's was written down");
    assert!(rig.stores.grants.read().rules().is_empty(), "and no rule was made");
}
