//! b4949: Continue pressed while the programs are still being asked (`asking`: the rows say `looking`, and nothing is known of who is ready) is kept, with the ring that turns beside Continue and no new
//! control, and is answered when they have answered (`Found::Done`). It used to plan for nobody, set nothing up, close the card with no word and mark the welcome seen, so a person who pressed it in the first
//! second had no agent set up and was never told.

// Every test of this file runs where a shell script does (`cfg(unix)`), and so does what they share.
#[cfg(unix)]
use super::*;

/// The card as it is while its programs are asked: a window test that gave its own rows asks nothing, so a test says it.
#[cfg(unix)]
fn being_asked(cx: &mut TestAppContext, view: &Entity<WelcomeView>) {
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            view.asking = true;
            cx.notify();
        })
    });
}

/// The programs have answered.
#[cfg(unix)]
fn have_answered(cx: &mut TestAppContext, view: &Entity<WelcomeView>) {
    cx.update(|cx| view.update(cx, |view, cx| view.heard(Found::Done, cx)));
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_continue_pressed_while_the_programs_are_asked_waits_with_a_ring_and_sets_the_agents_up_when_they_have_answered(cx: &mut TestAppContext) {
    let (home, places) = home_of("continue-asking");
    let rows = vec![ready(Agent::Claude), ready(Agent::Codex), away(Agent::Cursor)];
    let (_guard, handle, view) = welcome_window(cx, rows, Some(places), WIDE);
    let (heard, _listening) = listen(cx, &view);
    being_asked(cx, &view);
    assert!(!is_drawn(cx, handle, "welcome-continue-spin"), "no press yet, so no ring beside Continue: {:?}", drawn(cx, handle));

    click(cx, handle, &view, "welcome-next");
    // The press is kept: nothing was set up and nothing was said, the card did not go, and the person is told by the ring beside Continue (the button is the same one).
    assert!(heard.borrow().is_empty(), "the card did not close: {:?}", heard.borrow());
    assert!(!home.join(".claude").exists() && !home.join(".codex").exists(), "nothing is written before the programs have said who is ready");
    let said = describe(cx, &view);
    assert!(said.contains("  continue: waiting for the programs\n") && said.contains("  still asking the programs\n"), "{said}");
    assert!(is_drawn(cx, handle, "welcome-continue-spin") && is_drawn(cx, handle, "welcome-next"), "{:?}", drawn(cx, handle));

    // A second press is the same press: it is not answered twice, and it does not close the card.
    click(cx, handle, &view, "welcome-next");
    assert!(heard.borrow().is_empty(), "{:?}", heard.borrow());

    // The programs have answered: the press is answered, once, for the agents that are ready (the same words as a Continue that was pressed after the answer).
    have_answered(cx, &view);
    let heard_now = heard.borrow();
    assert!(
        matches!(&heard_now[..], [Heard::Continued { told: Some(told), note: true }] if told.contains("Claude Code") && told.contains("Codex") && !told.contains("Cursor")),
        "{heard_now:?}"
    );
    for folder in [".claude", ".codex"] {
        assert!(home.join(folder).join("skills/cursio/SKILL.md").exists(), "{folder}: the skill is linked in its own folder");
    }
    assert!(!home.join(".cursor").exists(), "an agent that is not here is never written to");
    drop(heard_now);
    assert!(!describe(cx, &view).contains("continue: waiting"), "{}", describe(cx, &view));
    finish(&home);
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_press_that_waited_does_what_the_switch_says_when_the_answer_comes(cx: &mut TestAppContext) {
    // The switch is read when the answer comes, as for a Continue that is pressed after it: off, the press closes the card with nothing written and nothing said.
    let (home, places) = home_of("continue-asking-off");
    let (_guard, handle, view) = welcome_window(cx, vec![ready(Agent::Claude), ready(Agent::Codex)], Some(places), WIDE);
    let (heard, _listening) = listen(cx, &view);
    being_asked(cx, &view);
    click(cx, handle, &view, "welcome-next");
    cx.update(|cx| view.update(cx, |view, cx| view.turn(false, cx)));
    have_answered(cx, &view);
    assert_eq!(*heard.borrow(), [Heard::Continued { told: None, note: false }]);
    let left: Vec<String> = std::fs::read_dir(&home).unwrap().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
    assert_eq!(left, ["library"], "nothing was written: {left:?}");
    finish(&home);
}

#[cfg(unix)]
#[gpui_kit::test]
fn enter_is_kept_like_a_click_and_escape_lets_a_waiting_continue_go(cx: &mut TestAppContext) {
    let (home, places) = home_of("continue-asking-keys");
    let (_guard, handle, view) = welcome_window(cx, vec![ready(Agent::Claude)], Some(places), WIDE);
    let (heard, _listening) = listen(cx, &view);
    being_asked(cx, &view);
    cx.simulate_keystrokes(handle, "enter");
    assert!(heard.borrow().is_empty(), "{:?}", heard.borrow());
    assert!(describe(cx, &view).contains("  continue: waiting for the programs\n"), "{}", describe(cx, &view));

    // Esc is Skip: the card goes, and the press that waited goes with it.
    cx.simulate_keystrokes(handle, "escape");
    assert_eq!(*heard.borrow(), [Heard::Done]);
    assert!(!describe(cx, &view).contains("continue: waiting"), "{}", describe(cx, &view));
    have_answered(cx, &view);
    assert_eq!(*heard.borrow(), [Heard::Done], "the press that was let go is not answered");
    assert!(!home.join(".claude").exists(), "nothing was written");
    finish(&home);
}
