//! How a person takes background work away on the card of an assistant, as a real window carries it: `Remove` stands beside the buttons of work that is off, paused or over and has no run going or waiting;
//! a press takes it away, writes nothing else and leaves what it ran in the history; a try that waits for a yes holds it (no button, and a press that comes anyway is refused in words); and where an assistant
//! has as much as it may, `Add` is refused and `Remove` makes room. The triggers, the tasks and the yes's are files of the test's own; the agent that does the work is a sample that writes down what it was
//! asked (`Wires`), so that no agent is started.

use super::make::{drawn_under, kept, lines, type_lines};
use super::*;
use crate::assistant_triggers::record::State;
use crate::assistant_triggers::{Fault, MOST_PER_ASSISTANT};
use crate::workspace::assistant_notes_background::wake_fault_words;

/// The work of Mira that her Thread made, up to the most that one assistant may have: the one that `watching` made, and the others.
fn fill(cx: &mut TestAppContext, world: &World, watch: &Watch) {
    let seed = world.ws.read_with(cx, |ws, cx| ws.seed_for_script("Mira", cx)).expect("Mira has a Thread that is open and tied to her");
    for n in 1..MOST_PER_ASSISTANT {
        let ask = Make {
            assistant: seed.owner.clone(),
            folder: seed.folder.clone(),
            name: format!("More work {n}"),
            when: "every 1h".into(),
            tz: Some("+03:00".to_string()),
            brief: format!("{BRIEF} ({n})"),
            access: Access::Read,
            source: seed.source.clone(),
            quota: Quota::default(),
        };
        watch.triggers.make(&seed.people, &seed.tasks, ask, MOMENT).expect("made");
    }
}

#[gpui_kit::test]
fn work_that_is_off_has_remove_beside_its_buttons_and_a_press_takes_it_away_and_nothing_else(cx: &mut TestAppContext) {
    let world = world(cx, "remove-off");
    let watch = watching(cx, &world);
    open(cx, &world, &watch);
    assert_eq!(buttons(cx, &world), ["assistant-notes-wake-0-try"], "the buttons of what a person does with work are what they were: not tried yet, so a run by hand");
    assert_eq!(drawn_under(cx, &world, "assistant-notes-wake-remove-"), ["assistant-notes-wake-remove-0"], "and work that is off can be taken away");

    press_on_card(cx, &world, "assistant-notes-wake-remove-0");
    // A changed row can move under the pointer. The first click never deletes a rule.
    assert!(!watch.triggers.read().all().is_empty());
    press_on_card(cx, &world, "assistant-notes-wake-keep-0");
    assert!(!watch.triggers.read().all().is_empty());
    press_on_card(cx, &world, "assistant-notes-wake-remove-0");
    press_on_card(cx, &world, "assistant-notes-wake-confirm-0");
    assert_eq!(said(cx, &world), None, "nothing was refused");
    assert!(watch.triggers.read().all().is_empty(), "it is not kept any more");
    assert!(drawn_under(cx, &world, "assistant-notes-wake-0").is_empty() && drawn_under(cx, &world, "assistant-notes-wake-remove-").is_empty(), "and nothing of it is drawn");
    assert_eq!((tasks_kept(&world), world.wires.begun().len()), (0, 0), "no task was written and no Thread was begun");
    assert!(!stepping(cx, &world), "and no clock runs for it");
    assert_eq!(drawn_under(cx, &world, "assistant-notes-wake-add"), ["assistant-notes-wake-add"], "the way to add work again stands where it did");

    // A window that comes up later reads the same files: it was written, not only hidden.
    open(cx, &world, &watch);
    assert!(drawn_under(cx, &world, "assistant-notes-wake-0").is_empty(), "the card opened again lists nothing");
}

#[gpui_kit::test]
fn a_try_that_waits_for_a_yes_holds_the_work_and_a_press_that_comes_anyway_is_refused_in_words(cx: &mut TestAppContext) {
    let world = world(cx, "remove-held");
    let watch = watching(cx, &world);
    open(cx, &world, &watch);
    press_on_card(cx, &world, "assistant-notes-wake-0-try");
    // Try once now returns to the preview. Exercise removal from the reopened card.
    open(cx, &world, &watch);
    assert!(drawn_under(cx, &world, "assistant-notes-wake-remove-").is_empty(), "work that has a try waiting for the person's yes is not offered Remove");

    // A card that was drawn before the try and pressed after it: the files say no, in words, and keep the work as it was.
    let id = watch.trigger.clone();
    with(cx, world.handle, &world.ws, move |ws, _, cx| ws.notes_wake_remove(id.clone(), cx));
    settle(cx, world.handle);
    assert_eq!(said(cx, &world), Some(wake_fault_words(&Fault::Busy)), "it says that a run of it waits");
    assert!(watch.triggers.read().get(&watch.trigger).is_some(), "the work is still kept");
    assert_eq!((open_runs(&watch), tasks_kept(&world)), (1, 1), "and its try still waits");
    assert!(world.wires.begun().is_empty(), "nothing was begun");

    // The no ends the wait: `Remove` is there again and takes the work away, and what the try asked stays written down.
    leave(cx, &world);
    let offer = card(cx, &world).expect("the preview stands over the field of the Thread that made the work");
    press(cx, &world, DelegateAct::Decline { key: offer.key.clone(), op: offer.op.clone() });
    open(cx, &world, &watch);
    assert_eq!(drawn_under(cx, &world, "assistant-notes-wake-remove-"), ["assistant-notes-wake-remove-0"], "the wait is over, so it can go");
    press_on_card(cx, &world, "assistant-notes-wake-remove-0");
    // A changed row can move under the pointer. The first click never deletes a rule.
    assert!(!watch.triggers.read().all().is_empty());
    press_on_card(cx, &world, "assistant-notes-wake-keep-0");
    assert!(!watch.triggers.read().all().is_empty());
    press_on_card(cx, &world, "assistant-notes-wake-remove-0");
    press_on_card(cx, &world, "assistant-notes-wake-confirm-0");
    assert_eq!(said(cx, &world), None);
    assert!(watch.triggers.read().all().is_empty(), "it is gone");
    assert_eq!(watch.triggers.read().receipts().len(), 1, "and the receipt of the try is still written down");
    assert!(world.wires.begun().is_empty(), "nothing was ever begun");
}

#[gpui_kit::test]
fn at_the_most_that_one_assistant_may_have_add_is_refused_in_words_and_remove_makes_room_for_it(cx: &mut TestAppContext) {
    let world = world(cx, "remove-room");
    let watch = watching(cx, &world);
    fill(cx, &world, &watch);
    assert_eq!(watch.triggers.read().all().len(), MOST_PER_ASSISTANT, "the assistant has as much as it may");
    open(cx, &world, &watch);
    type_lines(cx, &world, "every 2h", BRIEF);

    // The presses are the card's own methods: with this many blocks the lines are far below what the window shows, and a click is for the one block of the scenarios above.
    with(cx, world.handle, &world.ws, |ws, window, cx| ws.notes_make_wake(window, cx));
    settle(cx, world.handle);
    assert_eq!(watch.triggers.read().all().len(), MOST_PER_ASSISTANT, "no more was kept");
    assert_eq!(
        said(cx, &world),
        Some(wake_fault_words(&Fault::Full { what: "triggers for one assistant", most: MOST_PER_ASSISTANT })),
        "the card says why, and says what it can do about it"
    );
    assert_eq!(lines(cx, &world), ("every 2h".to_string(), BRIEF.to_string()), "and keeps what was typed");

    // The first of them goes, and what was typed is added in its place, still switched off.
    let first = watch.trigger.clone();
    with(cx, world.handle, &world.ws, move |ws, _, cx| ws.notes_wake_remove(first.clone(), cx));
    settle(cx, world.handle);
    assert_eq!(said(cx, &world), None);
    assert_eq!(watch.triggers.read().all().len(), MOST_PER_ASSISTANT - 1, "one was taken away");
    assert!(!watch.triggers.read().all().iter().any(|one| one.name == "Watch the build"), "and it was the first one");
    with(cx, world.handle, &world.ws, |ws, window, cx| ws.notes_make_wake(window, cx));
    settle(cx, world.handle);
    assert_eq!(said(cx, &world), None, "now there is room");
    assert_eq!(watch.triggers.read().all().len(), MOST_PER_ASSISTANT);
    assert_eq!(lines(cx, &world), (String::new(), String::new()), "and the lines are empty again");
    let last = kept(&watch.triggers).pop().expect("it was added at the end");
    assert_eq!(last, (State::Disabled, "every 2h".to_string(), BRIEF.to_string()), "as typed, and switched off");
}
