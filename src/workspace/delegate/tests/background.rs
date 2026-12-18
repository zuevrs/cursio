//! The way an assistant's card of background work reaches the Thread, as a real window carries it (`workspace/delegate/wake.rs`): a try by hand on the card of the assistant is a preview over the field
//! of the Thread that made the trigger, a yes there is what begins the Thread, a later or a no leaves nothing begun, and nothing is turned on, said yes to or woken by the clock but by a press. The
//! triggers, the tasks and the yes's are files of the test's own; the agent that does the work is a sample that writes down what it was asked (`Wires`), so that no agent is started.

use super::*;
use crate::assistant_triggers::make::Make;
use crate::assistant_triggers::record::{Quota, TriggerId};
use crate::assistant_triggers::store::Triggers;
use crate::workspace::assistant_notes::View;
use crate::workspace::delegate::wake::Engine;
use crate::workspace::glass_edges_window_tests::resize;

const BRIEF: &str = "Look at what changed and say whether it needs a person.";

/// What a test holds of the card: who it is of, and the trigger that her Thread made.
struct Watch {
    mira: AssistantId,
    trigger: TriggerId,
    triggers: Triggers,
}

/// The window's own `Wake` over the triggers of this test's own, and a trigger of Mira's that her Thread made, switched off as every trigger is made.
fn watching(cx: &mut TestAppContext, world: &World) -> Watch {
    resize(cx, world.handle, (1000.0, 1700.0));
    let folder = crate::testkit::scratch::fresh(&format!("wake-{}", world.tag));
    let triggers = Triggers::at(crate::assistant_triggers::file::place_in(&folder));
    let seed = world.ws.read_with(cx, |ws, cx| ws.seed_for_script("Mira", cx)).expect("Mira has a Thread that is open and tied to her");
    let mira = seed.owner.clone();
    let ask = Make {
        assistant: seed.owner,
        folder: seed.folder,
        name: "Watch the build".into(),
        when: "every 1h".into(),
        tz: Some("+03:00".into()),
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

#[gpui_kit::test]
fn a_try_on_the_card_is_a_preview_on_the_thread_and_later_and_no_leave_nothing_begun(cx: &mut TestAppContext) {
    let world = world(cx, "wake-no");
    let watch = watching(cx, &world);
    open(cx, &world, &watch);
    assert_eq!(buttons(cx, &world), ["assistant-notes-wake-0-try"], "not tried yet: a run by hand and nothing to turn on");
    assert_eq!(tasks_kept(&world), 0, "looking wrote nothing down");

    press_on_card(cx, &world, "assistant-notes-wake-0-try");
    assert_eq!(tasks_kept(&world), 1, "the try is a task that was written down");
    assert!(world.wires.begun().is_empty(), "and it was not begun");
    assert!(buttons(cx, &world).is_empty(), "a run that waits for a yes is not offered a second time, and there is nothing to turn on");
    assert_eq!(said(cx, &world), None, "an offer is not a refusal");

    leave(cx, &world);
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
