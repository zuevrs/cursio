//! Continue, pressed in the moment after the window has come back to the front and before the look at the Mac has answered. The person went to a terminal to put an agent in, and the card, which
//! opened over a Mac that did not have it, looks again (`back_in_front`). A press that came in that moment found the card not asking (the programs are asked only once the Mac has been looked at) and set
//! up the agents by the rows of the look before, so that the agent just put in was left out and the card went. The look is now reserved when it begins, and the press waits for its answer as it waits
//! for the programs (`continue_asking`): it is answered once, with the rows the look found, and Esc lets it go. The look is held at a barrier of the test's own (`hold_the_look`), so that the moment
//! is there to press in and nothing is slept for; the Mac is the one the test says (`stand_in_agents`), and no program is asked.

#![cfg(unix)]

use super::*;
use crate::library::Agent as Who;
use crate::vendors::VendorId;
use gpui_kit::VisualTestContext;
use std::os::unix::fs::PermissionsExt as _;

/// A card that opened over a Mac that has Claude Code and not Codex, in a home of the test's own, old enough for the window's coming back to look again.
struct Scene {
    home: PathBuf,
    places: Places,
    handle: AnyWindowHandle,
    view: Entity<WelcomeView>,
    heard: Rc<RefCell<Vec<Heard>>>,
    _listening: gpui_kit::Subscription,
    _guard: WindowGuard,
}

/// The card, over a Mac that `now` says has the agents it lists when the window comes back.
fn scene(cx: &mut TestAppContext, name: &str, now: Vec<Row>) -> Scene {
    let (home, places) = home_of(name);
    FETCHED.with(|fetched| fetched.borrow_mut().clear());
    let (guard, handle, view) = welcome_window(cx, vec![ready(Agent::Claude), away(Agent::Codex)], Some(places.clone()), WIDE);
    let (heard, listening) = listen(cx, &view);
    stand_in_agents(now);
    long_ago(cx, &view);
    Scene { home, places, handle, view, heard, _listening: listening, _guard: guard }
}

/// What the Mac has once Codex has been put in.
fn both() -> Vec<Row> {
    vec![ready(Agent::Claude), ready(Agent::Codex)]
}

/// The card looked at the Mac long ago: the window's coming back is a reason to look again.
fn long_ago(cx: &mut TestAppContext, view: &Entity<WelcomeView>) {
    cx.update(|cx| view.update(cx, |view, _| view.asked_at = Instant::now().checked_sub(LOOK_AGAIN_AFTER * 2).unwrap_or_else(Instant::now)));
}

/// The window leaves the front and comes back to it, as it does for a person who went to a terminal and returned.
fn comes_back(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    let mut away = VisualTestContext::from_window(handle, cx);
    away.deactivate_window();
    cx.update_window(handle, |_, window, _| window.activate_window()).expect("the window is open");
    cx.run_until_parked();
}

fn asking(cx: &mut TestAppContext, scene: &Scene) -> bool {
    cx.update(|cx| scene.view.read(cx).asking)
}

/// Whether each agent of the card is here, in the order of its rows.
fn here(cx: &mut TestAppContext, scene: &Scene) -> Vec<bool> {
    cx.update(|cx| scene.view.read(cx).rows.iter().map(|row| row.here).collect())
}

/// Whether a look that is held is still waiting for its turn: the next look of this thread has not taken its barrier.
fn a_look_is_still_held() -> bool {
    LOOK_HELD.with(|barrier| barrier.borrow().is_some())
}

/// For Claude Code and for Codex: whether Cursio's skill is in the agent's own folder.
fn written(scene: &Scene) -> [bool; 2] {
    [Agent::Claude, Agent::Codex].map(|agent| agent.spec().default_home_in(&scene.home).join("skills/cursio/SKILL.md").exists())
}

/// What the card did, as the window and the disk say it.
#[derive(Debug, PartialEq)]
struct Outcome {
    heard: Vec<Heard>,
    set_up: [bool; 2],
    fetched: Vec<&'static str>,
}

fn outcome(scene: &Scene) -> Outcome {
    Outcome { heard: std::mem::take(&mut *scene.heard.borrow_mut()), set_up: written(scene), fetched: FETCHED.with(|fetched| fetched.borrow().clone()) }
}

/// A Continue that says it set up both agents, once.
fn both_were_set_up(heard: &[Heard]) -> bool {
    matches!(heard, [Heard::Continued { told: Some(told), .. }] if told.contains("Claude Code") && told.contains("Codex"))
}

#[gpui_kit::test]
fn a_press_before_the_look_has_answered_waits_for_it_and_sets_up_the_agent_that_was_put_in_as_a_press_after_it_does(cx: &mut TestAppContext) {
    // The order that always worked: the look has answered when Enter comes.
    let calm = scene(cx, "press-before-look-calm", both());
    comes_back(cx, calm.handle);
    assert!(!asking(cx, &calm), "the look has answered and the card has found Codex: {}", describe(cx, &calm.view));
    cx.simulate_keystrokes(calm.handle, "enter");
    let after = outcome(&calm);
    assert!(both_were_set_up(&after.heard) && after.set_up == [true, true], "{after:?}");
    let mut once = after.fetched.clone();
    once.sort_unstable();
    once.dedup();
    assert!(!once.is_empty() && once.len() == after.fetched.len(), "the adapter of each agent that has a Thread is asked for once: {:?}", after.fetched);
    finish(&calm.home);
    drop(calm);

    // The order that did not: the window is back, the look has not answered, and Continue is pressed again and again, with a click and with the key.
    let early = scene(cx, "press-before-look-early", both());
    let let_go = hold_the_look();
    comes_back(cx, early.handle);
    assert!(asking(cx, &early), "the card is looking at the Mac from the moment the window is back");
    assert_eq!(here(cx, &early), [true, false], "the Mac has not answered, so the card knows what it knew");
    click(cx, early.handle, &early.view, "welcome-next");
    cx.simulate_keystrokes(early.handle, "enter");
    cx.simulate_keystrokes(early.handle, "enter");
    assert!(early.heard.borrow().is_empty(), "the press waits for the Mac and the card does not go: {:?}", early.heard.borrow());
    assert_eq!(written(&early), [false, false], "nothing is set up by the rows of the look before");
    assert!(FETCHED.with(|fetched| fetched.borrow().is_empty()), "nothing is fetched for them either");
    let said = describe(cx, &early.view);
    assert!(said.contains("  continue: waiting for the programs\n"), "{said}");
    assert!(is_drawn(cx, early.handle, "welcome-continue-spin") && is_drawn(cx, early.handle, "welcome-next"), "{:?}", drawn(cx, early.handle));

    // The Mac answers: the one press is answered once, for the agents the look found, as the press that came after it was.
    let_go.send(()).ok();
    cx.run_until_parked();
    assert_eq!(outcome(&early), after, "a press that waited does what a press after the look does, once");
    assert!(!describe(cx, &early.view).contains("continue: waiting"), "{}", describe(cx, &early.view));
    finish(&early.home);
}

#[gpui_kit::test]
fn escape_before_the_look_has_answered_lets_the_press_go_and_nothing_is_set_up_when_it_has(cx: &mut TestAppContext) {
    let early = scene(cx, "press-before-look-escape", both());
    let let_go = hold_the_look();
    comes_back(cx, early.handle);
    cx.simulate_keystrokes(early.handle, "enter");
    assert!(early.heard.borrow().is_empty(), "{:?}", early.heard.borrow());
    assert!(describe(cx, &early.view).contains("  continue: waiting for the programs\n"), "{}", describe(cx, &early.view));

    // Esc is Skip: the card goes, and the press that waited goes with it.
    cx.simulate_keystrokes(early.handle, "escape");
    assert_eq!(*early.heard.borrow(), [Heard::Done]);
    assert!(!describe(cx, &early.view).contains("continue: waiting"), "{}", describe(cx, &early.view));
    let_go.send(()).ok();
    cx.run_until_parked();
    assert_eq!(*early.heard.borrow(), [Heard::Done], "the press that was let go is not answered when the Mac has answered");
    assert_eq!(written(&early), [false, false], "nothing was written");
    assert_eq!(here(cx, &early), [true, true], "the look went on and found the agent all the same");
    finish(&early.home);
}

#[gpui_kit::test]
fn a_look_that_finds_nothing_new_answers_the_waiting_press_once_with_the_agents_the_card_had(cx: &mut TestAppContext) {
    let early = scene(cx, "press-before-look-nothing-new", vec![ready(Agent::Claude), away(Agent::Codex)]);
    let let_go = hold_the_look();
    comes_back(cx, early.handle);
    cx.simulate_keystrokes(early.handle, "enter");
    cx.simulate_keystrokes(early.handle, "enter");
    assert!(early.heard.borrow().is_empty(), "{:?}", early.heard.borrow());
    let_go.send(()).ok();
    cx.run_until_parked();
    let heard = early.heard.borrow();
    assert!(matches!(&heard[..], [Heard::Continued { told: Some(told), .. }] if told.contains("Claude Code") && !told.contains("Codex")), "{heard:?}");
    drop(heard);
    assert_eq!(written(&early), [true, false], "Codex is not here, so it is not written to");
    assert_eq!(here(cx, &early), [true, false]);
    assert!(!asking(cx, &early));
    finish(&early.home);
}

#[gpui_kit::test]
fn a_card_that_has_every_agent_does_not_look_again_and_enter_goes_on_at_once(cx: &mut TestAppContext) {
    let (home, places) = home_of("press-before-look-all-here");
    FETCHED.with(|fetched| fetched.borrow_mut().clear());
    let (_guard, handle, view) = welcome_window(cx, both(), Some(places), WIDE);
    let (heard, _listening) = listen(cx, &view);
    stand_in_agents(both());
    long_ago(cx, &view);
    let _let_go = hold_the_look();
    comes_back(cx, handle);
    assert!(!cx.update(|cx| view.read(cx).asking), "nothing can have come, so nothing is looked for");
    assert!(a_look_is_still_held(), "no look began, so none took the barrier");
    cx.simulate_keystrokes(handle, "enter");
    assert!(both_were_set_up(&heard.borrow()), "{:?}", heard.borrow());
    finish(&home);
}

#[gpui_kit::test]
fn the_window_coming_back_again_while_the_look_waits_begins_no_second_look(cx: &mut TestAppContext) {
    let early = scene(cx, "press-before-look-again", both());
    let first = hold_the_look();
    comes_back(cx, early.handle);
    assert!(asking(cx, &early));
    assert!(!a_look_is_still_held(), "the first look took its barrier");

    // The second barrier would hold a second look, if one began.
    let _second = hold_the_look();
    comes_back(cx, early.handle);
    comes_back(cx, early.handle);
    assert!(a_look_is_still_held(), "the window that came back while the card was looking did not look again");
    assert_eq!(here(cx, &early), [true, false], "the first look has not answered yet");

    first.send(()).ok();
    cx.run_until_parked();
    assert!(!asking(cx, &early), "the one look has answered");
    assert_eq!(here(cx, &early), [true, true]);
    comes_back(cx, early.handle);
    assert!(a_look_is_still_held() && !asking(cx, &early), "and a window that comes back a moment after the answer is not looked at again either");
    finish(&early.home);
}

#[gpui_kit::test]
fn a_failure_after_the_wait_is_said_once_with_the_agent_that_came_set_up_and_the_next_press_goes_on(cx: &mut TestAppContext) {
    let early = scene(cx, "press-before-look-failure", both());
    // Claude Code's skills folder cannot be written into, as a folder of the person's own that is read only.
    let who = Who::try_from(VendorId::from(Agent::Claude)).expect("Claude Code reads skills");
    let skills = early.places.folders.skills_dir(who).expect("a folder for its skills");
    folder_of(&early.home, Agent::Claude);
    std::fs::create_dir_all(&skills).unwrap();
    std::fs::set_permissions(&skills, std::fs::Permissions::from_mode(0o555)).unwrap();
    // A user that may write anywhere (a build that runs as root) cannot be refused by a mode: the test is for the others.
    if std::fs::write(skills.join("probe"), "x").is_ok() {
        finish(&early.home);
        return;
    }
    let let_go = hold_the_look();
    comes_back(cx, early.handle);
    cx.simulate_keystrokes(early.handle, "enter");
    cx.simulate_keystrokes(early.handle, "enter");
    assert!(early.heard.borrow().is_empty(), "{:?}", early.heard.borrow());
    let_go.send(()).ok();
    cx.run_until_parked();

    // The one press ran once, after the answer: the card stays and says which agent and why, and Codex, which the look found, is set up in the same press.
    assert!(early.heard.borrow().is_empty(), "the card stays on a failure that is a failure: {:?}", early.heard.borrow());
    let said = describe(cx, &early.view);
    assert!(said.contains("  Claude Code: could not be set up\n") && said.contains("  Codex: ready\n"), "{said}");
    assert_eq!(said.lines().filter(|line| line.starts_with("  failed: ")).count(), 1, "the failure is said once: {said}");
    assert_eq!(written(&early), [false, true], "Codex was set up by the press that waited, and Claude Code could not be");

    // The next press tries the agent that failed again and goes on, whatever it finds, as it does after a press that did not wait.
    let_the_failure_be_read(cx, &early.view);
    cx.simulate_keystrokes(early.handle, "enter");
    assert!(matches!(&early.heard.borrow()[..], [Heard::Continued { .. }]), "{:?}", early.heard.borrow());
    finish(&early.home);
}
