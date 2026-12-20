//! The window that the person chose is the window that is lent. The host notes who the window is as the person presses it in the list (`choose_window`), and the pick that follows their yes
//! (`bind`) is refused for a number that is another process's by then, of the same app or of another, for a choice that could not tell who the window was, for a list that showed another
//! process behind it and for a list that is older than the process that has the window (the pid was handed out again after it was drawn); its title is no part of who it is, and choosing
//! again is the way back. Every window, process and person in these tests is made up: nothing here reads a real window.

use super::*;

/// The person presses the window in the list, as the host notes it, with the process that the list showed behind it: a list that was made just now, which knew when that process began as the
/// made-up Mac says.
fn pressed(session: &Session, fixture: &Fixture, window: u32, listed: Option<i32>) {
    let listed = listed.map(|pid| Program { pid, started: fixture.started.get(&pid).copied() });
    choose_in(&session.choice, fixture, window, listed);
}

/// The person presses the window in a list that was made earlier: it showed this program behind the window, and when it began.
fn pressed_in_an_older_list(session: &Session, fixture: &Fixture, window: u32, listed: Program) {
    choose_in(&session.choice, fixture, window, Some(listed));
}

/// The window has the number of the made-up one and is of another process of the same app, which began later: the app was closed and another copy of it opened a window that came to have it.
fn another_process_of_the_app_has_the_number(fixture: &mut Fixture) {
    fixture.windows.iter_mut().filter(|window| window.id == FIXTURE_WINDOW).for_each(|window| window.pid = FIXTURE_PID + 1);
    fixture.started.insert(FIXTURE_PID + 1, FIXTURE_STARTED + 5_000_000);
}

/// What the person is told when the window is not the one that they chose.
fn is_the_window_replaced(refused: &Refusal) -> bool {
    matches!(refused, Refusal::Replaced) && refused.code() == "window_gone" && refused.words().contains("choose it again")
}

#[test]
fn a_window_that_was_chosen_is_bound_as_the_window_that_it_was_and_what_it_is_called_now_is_no_part_of_that() {
    let mut fixture = Fixture::new();
    let mut session = Session::new(Arc::new(Interlock::new()));
    pressed(&session, &fixture, FIXTURE_WINDOW, Some(FIXTURE_PID));
    // A document was saved while the person read the card: the window is called something else, and it is the same window.
    fixture.windows[0].title = "Another page, saved a moment ago".into();
    let bound = bind_in(&mut session, &fixture, FIXTURE_WINDOW).expect("the window that was chosen is bound");
    assert_eq!((bound.window.as_str(), bound.title.as_str()), (fixture_token().as_str(), "Another page, saved a moment ago"));
}

#[test]
fn a_number_that_another_process_of_the_same_app_has_by_the_yes_is_not_bound_and_nothing_is_made_for_it() {
    let mut fixture = Fixture::new();
    let mut session = Session::new(Arc::new(Interlock::new()));
    pressed(&session, &fixture, FIXTURE_WINDOW, Some(FIXTURE_PID));
    another_process_of_the_app_has_the_number(&mut fixture);

    let refused = bind_in(&mut session, &fixture, FIXTURE_WINDOW).expect_err("a window that was not chosen is not bound");
    assert!(is_the_window_replaced(&refused), "{refused:?}: {}", refused.words());
    assert_eq!(session.registry.last, 0, "no creation was made for the window that came to have the number, so the host has no words of it to say yes to");
    assert!(session.armed.is_none());
}

#[test]
fn a_number_that_another_app_has_by_the_yes_is_not_bound_and_a_pid_that_came_round_again_is_not_the_process_that_was_chosen() {
    let mut fixture = Fixture::new();
    let mut session = Session::new(Arc::new(Interlock::new()));
    pressed(&session, &fixture, FIXTURE_WINDOW, Some(FIXTURE_PID));
    another_process_of_the_app_has_the_number(&mut fixture);
    fixture.windows[0].app = "Another App".into();
    let refused = bind_in(&mut session, &fixture, FIXTURE_WINDOW).expect_err("another app has the number");
    assert!(is_the_window_replaced(&refused), "{refused:?}");

    // The same pid, and a process that began after the one that was chosen: the pid was handed out again.
    let mut fixture = Fixture::new();
    pressed(&session, &fixture, FIXTURE_WINDOW, Some(FIXTURE_PID));
    fixture.started.insert(FIXTURE_PID, FIXTURE_STARTED + 1);
    let refused = bind_in(&mut session, &fixture, FIXTURE_WINDOW).expect_err("the pid is another process's");
    assert!(is_the_window_replaced(&refused), "{refused:?}");
    assert_eq!(session.registry.last, 0);
}

#[test]
fn a_window_that_closed_after_it_was_chosen_is_not_bound_and_the_number_it_leaves_is_not_bound_to_whatever_comes_to_have_it() {
    let mut fixture = Fixture::new();
    let mut session = Session::new(Arc::new(Interlock::new()));
    pressed(&session, &fixture, FIXTURE_WINDOW, Some(FIXTURE_PID));
    let first = fixture.windows[0].clone();
    fixture.windows.retain(|window| window.id != FIXTURE_WINDOW);
    assert!(matches!(bind_in(&mut session, &fixture, FIXTURE_WINDOW), Err(Refusal::NoWindow)), "a window that is gone is gone, as it always was");

    // Another process opens a window that has the number: it is not the one that was chosen.
    fixture.windows.push(Window { pid: 7009, ..first });
    fixture.started.insert(7009, FIXTURE_STARTED + 9);
    let refused = bind_in(&mut session, &fixture, FIXTURE_WINDOW).expect_err("a number that is reused is not the window that was chosen");
    assert!(is_the_window_replaced(&refused), "{refused:?}");
}

#[test]
fn a_choice_that_could_not_tell_who_the_window_was_is_no_yes_to_any_window() {
    // The window was not on the screen when it was pressed (the list was old), and is back by the yes.
    let mut fixture = Fixture::new();
    let mut session = Session::new(Arc::new(Interlock::new()));
    fixture.windows[0].alpha = 0.0;
    pressed(&session, &fixture, FIXTURE_WINDOW, Some(FIXTURE_PID));
    fixture.windows[0].alpha = 1.0;
    let refused = bind_in(&mut session, &fixture, FIXTURE_WINDOW).expect_err("who the window was is not known");
    assert!(is_the_window_replaced(&refused), "{refused:?}");

    // Its process could not be asked when it began.
    let mut fixture = Fixture::new();
    fixture.started.remove(&FIXTURE_PID);
    pressed(&session, &fixture, FIXTURE_WINDOW, Some(FIXTURE_PID));
    fixture.started.insert(FIXTURE_PID, FIXTURE_STARTED);
    let refused = bind_in(&mut session, &fixture, FIXTURE_WINDOW).expect_err("when its process began is not known");
    assert!(is_the_window_replaced(&refused), "{refused:?}");

    // The window was not listed at all when it was pressed (the list that the person pressed in was old), and is listed again by the yes.
    let mut fixture = Fixture::new();
    let first = fixture.windows[0].clone();
    fixture.windows.clear();
    pressed(&session, &fixture, FIXTURE_WINDOW, Some(FIXTURE_PID));
    fixture.windows.push(first);
    let refused = bind_in(&mut session, &fixture, FIXTURE_WINDOW).expect_err("the window was not seen when it was chosen");
    assert!(is_the_window_replaced(&refused), "{refused:?}");
    assert_eq!(session.registry.last, 0, "nothing was made for any of them");
}

#[test]
fn a_list_that_showed_another_process_behind_the_window_is_no_choice_of_the_window_that_has_the_number_now() {
    let fixture = Fixture::new();
    let mut session = Session::new(Arc::new(Interlock::new()));
    // The list was drawn when another process had the number, and the person pressed it after the window that is there now had taken it.
    pressed(&session, &fixture, FIXTURE_WINDOW, Some(FIXTURE_PID + 5));
    let refused = bind_in(&mut session, &fixture, FIXTURE_WINDOW).expect_err("the window that was listed is not the one that is there");
    assert!(is_the_window_replaced(&refused), "{refused:?}");
    assert_eq!(session.registry.last, 0);

    // A list that names no process leaves who it is to the number and the process that is behind it at the press.
    pressed(&session, &fixture, FIXTURE_WINDOW, None);
    assert!(bind_in(&mut session, &fixture, FIXTURE_WINDOW).is_ok());
}

#[test]
fn choosing_again_is_the_way_back_after_a_window_was_refused() {
    let mut fixture = Fixture::new();
    let mut session = Session::new(Arc::new(Interlock::new()));
    pressed(&session, &fixture, FIXTURE_WINDOW, Some(FIXTURE_PID));
    another_process_of_the_app_has_the_number(&mut fixture);
    assert!(matches!(bind_in(&mut session, &fixture, FIXTURE_WINDOW), Err(Refusal::Replaced)));

    // The person looks at the list again and chooses the window that has the number now: that window, and no other, is the one that their next yes is to.
    pressed(&session, &fixture, FIXTURE_WINDOW, Some(FIXTURE_PID + 1));
    let bound = bind_in(&mut session, &fixture, FIXTURE_WINDOW).expect("the window that was chosen again is bound");
    assert_eq!(bound.window, format!("w1.{FIXTURE_WINDOW}.{}.{}", FIXTURE_PID + 1, FIXTURE_STARTED + 5_000_000));
    assert_eq!(bound.generation, "g1.1", "the first window that the host was given words for");
}

#[test]
fn only_the_window_that_was_chosen_is_held_to_it_and_a_number_that_nothing_was_chosen_for_is_bound_as_it_always_was() {
    let mut fixture = Fixture::new();
    fixture.add_window(42, 7002, FIXTURE_STARTED + 10);
    let mut session = Session::new(Arc::new(Interlock::new()));
    assert!(bind_in(&mut session, &fixture, FIXTURE_WINDOW).is_ok(), "nothing was chosen: bound as before");

    pressed(&session, &fixture, FIXTURE_WINDOW, Some(FIXTURE_PID));
    assert!(bind_in(&mut session, &fixture, 42).is_ok(), "the window that was not the one that was chosen is not held to it");
    assert!(bind_in(&mut session, &fixture, FIXTURE_WINDOW).is_ok(), "and the one that was chosen, unchanged, is bound");
}

#[test]
fn the_choice_is_held_through_the_yes_to_look_and_the_yes_to_work_that_comes_after_it() {
    let mut fixture = Fixture::new();
    let mut session = Session::new(Arc::new(Interlock::new()));
    pressed(&session, &fixture, FIXTURE_WINDOW, Some(FIXTURE_PID));
    let bound = bind_in(&mut session, &fixture, FIXTURE_WINDOW).expect("the first yes is to the window that was chosen");
    arm_in(&mut session, &mut fixture, grant(&bound, false)).expect("a look is armed");

    // The yes to work lets go of the look and picks the window again: the window that has the number is another process's by then.
    let _ = stop_in(&mut session, &mut fixture);
    another_process_of_the_app_has_the_number(&mut fixture);
    let refused = bind_in(&mut session, &fixture, FIXTURE_WINDOW).expect_err("the right to work is not for a window that was not chosen");
    assert!(is_the_window_replaced(&refused), "{refused:?}");
    assert_eq!(session.state(), State::Idle, "and nothing was armed to act");
}

#[test]
fn a_press_in_the_list_while_a_lease_runs_changes_nothing_of_the_lease() {
    let mut rig = Rig::armed(true);
    rig.fixture.add_window(42, 7002, FIXTURE_STARTED + 10);
    pressed(&rig.session, &rig.fixture, 42, Some(7002));
    assert_eq!(rig.session.state(), State::Running);
    let reply = rig.ask(rig.request("preview", json!({})));
    assert_eq!(reply["ok"], true, "the lease is served as before: {reply}");
    assert_eq!(reply["evidence"]["window"], json!(rig.bound.window));
}

/// A list that was drawn an hour before the process behind the window began: the process that it showed ended, and its pid was handed out again to the one that has the window now. The number of
/// the window and the pid are what the list drew; the process is not.
fn a_list_from_before_the_pid_was_handed_out_again() -> Program {
    Program { pid: FIXTURE_PID, started: Some(FIXTURE_STARTED - 3_600_000_000) }
}

#[test]
fn a_list_from_before_the_pid_was_handed_out_again_is_no_choice_of_the_window_though_the_pid_and_the_number_are_the_same() {
    let fixture = Fixture::new();
    let mut session = Session::new(Arc::new(Interlock::new()));
    pressed_in_an_older_list(&session, &fixture, FIXTURE_WINDOW, a_list_from_before_the_pid_was_handed_out_again());

    let refused = bind_in(&mut session, &fixture, FIXTURE_WINDOW).expect_err("the process that has the window is not the one that the list showed");
    assert!(is_the_window_replaced(&refused), "{refused:?}: {}", refused.words());
    assert_eq!(session.registry.last, 0, "nothing was made for it, so the host has no words of it to say yes to");
    assert!(session.armed.is_none());
}

#[test]
fn a_list_that_showed_the_program_as_one_that_began_at_another_time_or_could_not_say_when_is_no_choice_of_the_window() {
    let fixture = Fixture::new();
    let mut session = Session::new(Arc::new(Interlock::new()));
    // An hour before the process that has the window, a moment after it, and a list that could not tell when its program began: none of them showed this process.
    for started in [Some(FIXTURE_STARTED - 3_600_000_000), Some(FIXTURE_STARTED + 1), None] {
        pressed_in_an_older_list(&session, &fixture, FIXTURE_WINDOW, Program { pid: FIXTURE_PID, started });
        let refused = bind_in(&mut session, &fixture, FIXTURE_WINDOW).expect_err("the list did not show the process that has the window");
        assert!(is_the_window_replaced(&refused), "{started:?}: {refused:?}");
        assert_eq!(session.registry.last, 0, "{started:?}: nothing was made for it");
    }
    assert!(session.armed.is_none());
}

#[test]
fn a_list_that_is_as_old_as_the_program_is_a_choice_and_the_title_of_the_window_is_no_part_of_it() {
    let mut fixture = Fixture::new();
    let mut session = Session::new(Arc::new(Interlock::new()));
    // The list was drawn a long while ago, when the program that has the window was already there, and it knew when that program began.
    pressed_in_an_older_list(&session, &fixture, FIXTURE_WINDOW, Program { pid: FIXTURE_PID, started: Some(FIXTURE_STARTED) });
    fixture.windows[0].title = "Another page, saved since the list was drawn".into();
    let bound = bind_in(&mut session, &fixture, FIXTURE_WINDOW).expect("the window that the list showed is bound");
    assert_eq!((bound.window.as_str(), bound.title.as_str()), (fixture_token().as_str(), "Another page, saved since the list was drawn"));
}

#[test]
fn choosing_again_from_a_list_that_is_made_now_is_the_way_back_from_an_older_list_and_the_window_is_bound_once() {
    let fixture = Fixture::new();
    let mut session = Session::new(Arc::new(Interlock::new()));
    pressed_in_an_older_list(&session, &fixture, FIXTURE_WINDOW, a_list_from_before_the_pid_was_handed_out_again());
    assert!(matches!(bind_in(&mut session, &fixture, FIXTURE_WINDOW), Err(Refusal::Replaced)));
    assert_eq!(session.registry.last, 0);

    // The person opens the list again, which shows the process that has the window now and when it began, and presses the window: that window, and no other, is the one that their next yes is to.
    pressed(&session, &fixture, FIXTURE_WINDOW, Some(FIXTURE_PID));
    let bound = bind_in(&mut session, &fixture, FIXTURE_WINDOW).expect("the window that was chosen again is bound");
    assert_eq!(bound.window, fixture_token());
    assert_eq!(bound.generation, "g1.1", "the first window that the host was given words for: the press in the older list made none");
    assert_eq!(session.registry.last, 1);
}
