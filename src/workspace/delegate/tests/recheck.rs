//! What stands for a handoff that waits when what it was made for changes under it, as the window carries it (`delegate.rs`): the Project is taken back and allowed again in the sheet, there are fewer places
//! to work in, the agent that does the work is another, a person says no and a yes comes late, a yes is pressed twice at one moment, and a control of a card that was drawn before the yes is pressed after
//! it. Nothing that was asked before goes on, a press on a card that does not hold is made again for a person to look at, and only a yes to what stands now begins the work, once. The doors of the work
//! are stand-ins that write down what they were asked, so that no agent is started and no permission is changed.

use super::*;
use crate::assistants::lifecycle::Edit;
use crate::assistants::record::Scope;

/// Wren, a personal assistant that may work in the Project of this window and in another one, with the Thread `OTHER` tied to her in this Project. Says her and the folder of the other Project.
fn wren(world: &World) -> (AssistantId, PathBuf) {
    let there = std::fs::canonicalize(crate::testkit::scratch::fresh(&format!("delegate-{}-there", world.tag))).expect("a folder");
    let (here_text, there_text) = (world.root.to_string_lossy().into_owned(), there.to_string_lossy().into_owned());
    let allowed = |root: &str| of_project("Wren", root).allowed.remove(0);
    let wren = world
        .stores
        .people
        .create(Draft { scope: Scope::Personal, allowed: vec![allowed(&here_text), allowed(&there_text)], talks: seat("claude"), works: Some(seat("codex")), ..of_project("Wren", &here_text) })
        .expect("Wren is made");
    tie(&world.stores.people, &wren, &world.root, "claude", &format!("{}-other", world.tag));
    (wren, there)
}

/// The assistant of this name as the list keeps it now: what a change of it is asked with.
fn assistant_named(world: &World, name: &str) -> (AssistantId, u64) {
    let people = world.stores.people.read();
    let one = people.all().iter().find(|one| one.name == name).expect("the assistant is kept");
    (one.id.clone(), one.revision)
}

/// The cards over the field of the Thread in `pane`.
fn offers_of(cx: &mut TestAppContext, world: &World, pane: PaneId) -> Vec<DelegateOffer> {
    cx.update(|cx| world.ws.read(cx).delegation_of(pane, cx).offers.clone())
}

/// What a press on a control of a card over the field of the Thread in `pane` tells the window.
fn said(cx: &mut TestAppContext, world: &World, pane: PaneId, act: DelegateAct) {
    with(cx, world.handle, &world.ws, |ws, window, cx| ws.delegate_event(pane, act, window, cx));
    settle(cx, world.handle);
    settle(cx, world.handle);
}

fn approve_of(offer: &DelegateOffer) -> DelegateAct {
    DelegateAct::Approve { key: offer.key.clone(), op: offer.op.clone(), digest: offer.digest.clone() }
}

/// What Wren is asked in `OTHER` to hand over is a card over that Thread: the task that it stands for.
fn asked_in_other(cx: &mut TestAppContext, world: &World, title: &str) -> String {
    let asked = with(cx, world.handle, &world.ws, |ws, window, cx| ws.delegate_propose(OTHER, proposal(title, &[]), window, cx)).expect("the proposal is taken");
    let Proposed::Asked { op } = asked else { panic!("a card waits for a person: {asked:?}") };
    settle(cx, world.handle);
    op
}

/// The Projects in the sheet of `who` are changed by `change`, and the sheet is saved.
fn save_projects(cx: &mut TestAppContext, world: &World, who: &AssistantId, change: impl FnOnce(&mut Vec<PathBuf>)) {
    with(cx, world.handle, &world.ws, |ws, window, cx| ws.open_assistant_sheet(Some(who.clone()), window, cx));
    with(cx, world.handle, &world.ws, |ws, _, _| change(&mut ws.assistants.sheet.as_mut().expect("the sheet is open").fields.folders));
    with(cx, world.handle, &world.ws, |ws, window, cx| ws.save_assistant_sheet(window, cx));
    settle(cx, world.handle);
    assert!(cx.update(|cx| world.ws.read(cx).assistants.sheet.is_none()), "the change was saved");
}

#[gpui_kit::test]
fn a_reused_conversation_cannot_borrow_a_preview_or_a_result_across_agents_and_projects(cx: &mut TestAppContext) {
    let world = world(cx, "recheck-address");
    propose(cx, &world, proposal("Check the parser", &[])).expect("Mira may ask");
    settle(cx, world.handle);
    let offered = card(cx, &world).expect("a preview in Mira's Thread");
    let task = task_of(&world, &offered.op);
    let job = TellJob {
        to: task.caller.clone(), task: task.id.clone(), title: task.title.clone(), key: task.id.report_key(0),
        kind: ReportKind::Result, text: "Mira's result".into(), cut: false,
        link: Link { host: String::new(), agent: "codex".into(), thread: "child-1".into() },
    };
    let other = crate::os_fs::canonical(&crate::testkit::scratch::fresh("recheck-address-second")).expect("another folder");
    let hello = |session: &str| Event::Hello { who: "Codex".into(), cwd: other.to_string_lossy().into_owned(), ready: true, session: Some(session.into()) };

    // Unknown providers are never candidates, even when visited first in the pane map.
    let unknown = Event::Hello { who: "UnknownProvider1762".into(), cwd: other.to_string_lossy().into_owned(), ready: true, session: Some(world.session()) };
    hears(cx, &world, OTHER, &[Event::Reset, unknown]);
    with(cx, world.handle, &world.ws, |ws, _, cx| {
        assert!(ws.delegate_caller(OTHER, cx).is_err());
        assert_eq!(ws.delegate_parent_of(&job.to, cx), Some(MINE));
        assert_eq!(ws.assistant_holder(&world.session(), "claude", cx), Ok(Some(MINE)));
        assert_eq!(ws.delegate_pane_of(&world.session(), "codex", cx), None);
        ws.assistant_thread_left(OTHER, cx);
        assert_eq!(ws.delegate_parent_of(&job.to, cx), Some(MINE));
    });

    // An ordinary Codex Thread in another Project repeats the id that Claude Code gave Mira.
    hears(cx, &world, OTHER, &[Event::Reset, hello(&world.session())]);
    with(cx, world.handle, &world.ws, |ws, _, cx| {
        assert!(ws.delegate_caller(OTHER, cx).is_err());
        assert_eq!(ws.delegate_parent_of(&job.to, cx), Some(MINE));
        assert_eq!(ws.delegate_pane_of(&world.session(), "codex", cx), Some(OTHER));
        assert_eq!(ws.assistant_holder(&world.session(), "codex", cx), Ok(Some(OTHER)));
        ws.assistant_thread_left(OTHER, cx);
        assert_eq!(ws.delegate_parent_of(&job.to, cx), Some(MINE));
    });
    said(cx, &world, OTHER, approve_of(&offered));
    assert!(world.wires.begun().is_empty(), "the card belongs to a different pane");

    // The second assistant actually holds the same id under another provider. The previous preview is no longer actionable.
    let bo = world.stores.people.create(Draft { talks: seat("codex"), ..of_project("Bo", &other.to_string_lossy()) }).expect("Bo");
    tie(&world.stores.people, &bo, &other, "codex", &world.session());
    with(cx, world.handle, &world.ws, |ws, _, cx| {
        ws.delegate.forget();
        assert!(ws.delegate_caller(OTHER, cx).is_err() && ws.delegate_caller(MINE, cx).is_err());
        assert!(matches!(ws.delegate_tell_here(&job, cx), Err(Failed::Nothing(_))));
    });
    assert!(offers_of(cx, &world, MINE).is_empty() && offers_of(cx, &world, OTHER).is_empty());
    said(cx, &world, MINE, approve_of(&offered));
    assert!(world.wires.begun().is_empty(), "a late press cannot start the task");

    // Bo moves to a conversation of his own. The same task belongs to Mira again, including the reply.
    let prior = world.stores.people.read().get(&bo).unwrap().bindings[0].id.clone();
    world.stores.people.close_binding(&bo, &prior).unwrap();
    tie(&world.stores.people, &bo, &other, "codex", "bo-here");
    hears(cx, &world, OTHER, &[Event::Reset, hello("bo-here")]);
    with(cx, world.handle, &world.ws, |ws, _, cx| {
        ws.delegate.forget();
        let (who, caller) = ws.delegate_caller(OTHER, cx).expect("Bo can hand work over");
        assert_eq!(who, bo);
        let wrong = Caller { binding: caller.binding, ..job.to.clone() };
        assert!(ws.delegate_parent_of(&wrong, cx).is_none());
        assert!(matches!(ws.delegate_tell_here(&job, cx), Err(Failed::Nothing(_))), "a preview has no helper result");
    });
    assert_eq!(yes(cx, &world).op, offered.op);
    assert_eq!(world.wires.begun().len(), 1);
    with(cx, world.handle, &world.ws, |ws, window, cx| ws.delegate_ended_for_test(&offered.op, &job.text, window, cx));
    for _ in 0..4 {
        settle(cx, world.handle);
    }
    // The right provider and conversation in a different project cannot
    // receive the completed task. The original project gets the same job.
    let resume = |root: &Path| Event::Hello {
        who: "Claude Code".into(), cwd: root.to_string_lossy().into_owned(), ready: true, session: Some(world.session()),
    };
    hears(cx, &world, MINE, &[Event::Reset, resume(&other)]);
    with(cx, world.handle, &world.ws, |ws, _, cx| {
        assert!(matches!(ws.delegate_tell_here(&job, cx), Err(Failed::Nothing(_))));
    });
    hears(cx, &world, MINE, &[Event::Reset, resume(&world.root)]);
    with(cx, world.handle, &world.ws, |ws, _, cx| {
        assert!(ws.delegate_tell_here(&job, cx).is_ok());
    });
    assert!(items_of(cx, &world, MINE).iter().any(|item| matches!(item, Item::Report { said, .. } if said.contains("Mira's result"))));
    assert!(!items_of(cx, &world, OTHER).iter().any(|item| matches!(item, Item::Report { .. })));

}

#[gpui_kit::test]
fn a_project_taken_back_and_allowed_again_in_the_sheet_leaves_the_old_ask_withdrawn_and_a_fresh_one_hands_over_once(cx: &mut TestAppContext) {
    let world = world(cx, "recheck-reallow");
    let (wren, _there) = wren(&world);
    let here_text = world.root.to_string_lossy().into_owned();
    let first = asked_in_other(cx, &world, "Read the log");
    let drawn = offers_of(cx, &world, OTHER).pop().expect("the card stands over the Thread that asked");

    // The Project is taken back: the card goes with it, and so does the task.
    save_projects(cx, &world, &wren, |folders| folders.retain(|folder| folder.to_string_lossy() != here_text));
    assert!(offers_of(cx, &world, OTHER).is_empty(), "no card stands for the Project that was taken back");
    let task = task_of(&world, &first);
    assert_eq!((task.phase, task.outcome), (Phase::Ended, Some(Outcome::Withdrawn)));

    // It is allowed again: that gives back nothing that was asked before, and a press on the card that was drawn before begins nothing and asks nothing new.
    save_projects(cx, &world, &wren, |folders| folders.push(world.root.clone()));
    assert!(world.stores.people.read().get(&wren).is_some_and(|one| one.allowed.iter().any(|allowed| allowed.root == here_text)), "the Project is allowed again");
    assert!(offers_of(cx, &world, OTHER).is_empty(), "the old card does not come back with the Project");
    said(cx, &world, OTHER, approve_of(&drawn));
    assert!(world.wires.begun().is_empty(), "a press on a card that was drawn before hands nothing over");
    assert_eq!(tasks_kept(&world), 1, "and asks nothing new");
    assert!(world.stores.grants.read().grants().iter().all(|grant| matches!(grant.state, GrantState::Revoked { .. })), "no yes stands for the old ask");

    // A Thread that is opened and tied now asks anew. That is a card of its own: one yes, one Thread, and the old task stays taken back.
    let opened = format!("{}-other-again", world.tag);
    let hello = Event::Hello { who: "Claude Code".into(), cwd: world.root.to_string_lossy().into_owned(), ready: true, session: Some(opened.clone()) };
    hears(cx, &world, OTHER, &[Event::Reset, hello]);
    tie(&world.stores.people, &wren, &world.root, "claude", &opened);
    let second = asked_in_other(cx, &world, "Read the log again");
    assert_ne!(second, first);
    let fresh = offers_of(cx, &world, OTHER).pop().expect("a card of its own");
    said(cx, &world, OTHER, approve_of(&fresh));
    assert_eq!(world.wires.begun().len(), 1, "one Thread, for the new card");
    assert_eq!(task_of(&world, &second).phase, Phase::Running);
    assert_eq!(task_of(&world, &first).phase, Phase::Ended);
}

#[gpui_kit::test]
fn fewer_places_to_work_in_leave_the_card_and_a_press_on_it_asks_again_before_it_hands_anything_over(cx: &mut TestAppContext) {
    let world = world(cx, "recheck-narrower");
    let (wren, there) = wren(&world);
    let there_text = there.to_string_lossy().into_owned();
    let first = asked_in_other(cx, &world, "Read the log");
    let drawn = offers_of(cx, &world, OTHER).pop().expect("the card stands");

    // Another Project is taken back: nothing of this one is lost, so its card stands.
    save_projects(cx, &world, &wren, |folders| folders.retain(|folder| folder.to_string_lossy() != there_text));
    assert_eq!(offers_of(cx, &world, OTHER).iter().map(|one| one.op.clone()).collect::<Vec<_>>(), [first.clone()], "the card of the Project that is still allowed stands");

    // A yes to it is no yes to what the assistant is now: nothing is handed over, and the card is made again from what stands, with the reason on it.
    said(cx, &world, OTHER, approve_of(&drawn));
    assert!(world.wires.begun().is_empty(), "nothing was handed over for a yes that was given to something else");
    let now = offers_of(cx, &world, OTHER).pop().expect("the card stands again");
    assert_ne!(now.op, first, "it is another preview");
    assert!(now.notice.as_deref().is_some_and(|notice| notice.contains("changed")), "and it says why: {:?}", now.notice);
    let old = task_of(&world, &first);
    assert_eq!((old.phase, old.outcome), (Phase::Ended, Some(Outcome::Withdrawn)), "the task that was asked first is taken back");

    // The same press on the card that was drawn before is no second start and no second card.
    said(cx, &world, OTHER, approve_of(&drawn));
    assert!(world.wires.begun().is_empty());
    assert_eq!(offers_of(cx, &world, OTHER).len(), 1);

    said(cx, &world, OTHER, approve_of(&now));
    assert_eq!(world.wires.begun().len(), 1, "a person who says yes to what stands now hands it over, once");
}

#[gpui_kit::test]
fn another_agent_for_the_work_leaves_the_card_and_a_press_on_it_asks_again_naming_the_new_agent(cx: &mut TestAppContext) {
    let world = world(cx, "recheck-executor");
    propose(cx, &world, proposal("Check the parser", &[])).expect("the proposal is taken");
    settle(cx, world.handle);
    let first = card(cx, &world).expect("a card");
    assert_eq!(first.agent, "Codex", "the card names the agent that does the work");

    // The work is given to Claude Code: the card that was drawn before still names Codex until it is pressed.
    let (mira, revision) = assistant_named(&world, "Mira");
    world.stores.people.edit(&mira, revision, Edit { role: None, talks: None, works: Some(Some(seat("claude"))) }).expect("the agent is changed");
    cx.update(|cx| world.ws.update(cx, |ws, _| ws.delegate.health = Some(health("claude", signed_in()))));
    press(cx, &world, approve_of(&first));
    assert!(world.wires.begun().is_empty(), "no yes that was given for Codex hands anything to Claude Code");

    let now = card(cx, &world).expect("the card stands again, from what is true now");
    assert_ne!(now.op, first.op, "it is another preview");
    assert_ne!(now.agent, first.agent, "it names the agent that does the work now: {now:?}");
    assert!(now.notice.as_deref().is_some_and(|notice| notice.contains("changed")), "and says why: {:?}", now.notice);
    assert_eq!(task_of(&world, &first.op).outcome, Some(Outcome::Withdrawn), "what was asked first is taken back");

    press(cx, &world, approve_of(&now));
    let begun = world.wires.begun();
    assert_eq!(begun.len(), 1, "a yes to what stands now hands it over, once");
    assert_eq!(begun[0].agent, "claude", "to the agent that the card named");
}

#[gpui_kit::test]
fn a_control_of_a_card_that_was_drawn_before_the_yes_makes_no_second_card_of_work_that_was_begun(cx: &mut TestAppContext) {
    let world = world(cx, "recheck-begun");
    propose(cx, &world, proposal("Check the parser", &[])).expect("the proposal is taken");
    settle(cx, world.handle);
    let offer = yes(cx, &world);
    assert_eq!(world.wires.begun().len(), 1, "the work was begun");

    // A part of the card is let go of by a press that was drawn before the yes and that arrives after it.
    press(cx, &world, DelegateAct::Choose { key: offer.key.clone(), piece: "f0".to_string(), out: true });
    assert_eq!(tasks_kept(&world), 1, "no second task is made of work that is begun");
    assert!(card(cx, &world).is_none(), "and no card stands to hand it over again");
    assert_eq!(world.wires.begun().len(), 1);
    assert_eq!(task_of(&world, &offer.op).phase, Phase::Running);
}

#[gpui_kit::test]
fn a_yes_that_comes_after_not_handing_over_starts_nothing_and_a_new_ask_is_a_card_of_its_own(cx: &mut TestAppContext) {
    let world = world(cx, "recheck-no");
    propose(cx, &world, proposal("Check the parser", &[])).expect("the proposal is taken");
    settle(cx, world.handle);
    let offer = card(cx, &world).expect("a card");
    press(cx, &world, DelegateAct::Decline { key: offer.key.clone(), op: offer.op.clone() });
    assert!(card(cx, &world).is_none(), "the card is gone");

    // What arrives late from the card that was drawn before is no yes, and makes nothing.
    press(cx, &world, approve_of(&offer));
    press(cx, &world, DelegateAct::Choose { key: offer.key.clone(), piece: "f0".to_string(), out: true });
    assert!(world.wires.begun().is_empty(), "nothing was handed over");
    assert_eq!(tasks_kept(&world), 1, "and nothing was asked again");
    assert!(card(cx, &world).is_none());
    let task = task_of(&world, &offer.op);
    assert_eq!((task.phase, task.outcome), (Phase::Ended, Some(Outcome::Withdrawn)));

    // Asked again, it is a card of its own, and its yes begins it once.
    propose(cx, &world, proposal("Check the parser once more", &[])).expect("the proposal is taken");
    settle(cx, world.handle);
    let again = yes(cx, &world);
    assert_ne!(again.op, offer.op);
    assert_eq!(world.wires.begun().len(), 1);
}

#[gpui_kit::test]
fn a_yes_pressed_twice_at_one_moment_begins_the_work_once(cx: &mut TestAppContext) {
    let world = world(cx, "recheck-twice");
    propose(cx, &world, proposal("Check the parser", &[])).expect("the proposal is taken");
    settle(cx, world.handle);
    let offer = card(cx, &world).expect("a card");

    with(cx, world.handle, &world.ws, |ws, window, cx| {
        for _ in 0..2 {
            ws.delegate_event(MINE, approve_of(&offer), window, cx);
        }
    });
    settle(cx, world.handle);
    settle(cx, world.handle);

    assert_eq!(world.wires.begun().len(), 1, "one Thread for two presses");
    assert_eq!(tasks_kept(&world), 1, "and one task");
    assert_eq!(task_of(&world, &offer.op).phase, Phase::Running);
}
