//! How the loop reads an agent in a Terminal pane, from the facts of the pane (build143 t3): every state, the box with words and without, a key
//! pressed a moment ago and long ago, and what the agent may do moving between the switch and the send. The facts are made up; the window that
//! gathers them is tried in `seat_window_tests`.

use super::*;
use crate::rail::Look;
use crate::vendors::power::Level;

fn rest() -> Facts {
    Facts { agent: true, up: true, dot: Some(Look::Done), menu: false, typed: false, held: Held::Nothing, power: power_of_level(Level::Edits) }
}

fn kept() -> Option<Power> {
    power_of_level(Level::Edits)
}

#[test]
fn an_agent_at_rest_with_an_empty_box_is_idle_and_nobody_is_typing() {
    assert_eq!(stand(&rest(), kept().as_ref()), (Agent::Idle, Typing::No));
    // One that has said nothing and is at its prompt is idle too.
    assert_eq!(stand(&Facts { dot: Some(Look::Idle), ..rest() }, kept().as_ref()), (Agent::Idle, Typing::No));
}

#[test]
fn an_agent_that_works_or_asks_is_busy_and_never_interrupted() {
    for dot in [Look::Working, Look::Waiting] {
        assert_eq!(stand(&Facts { dot: Some(dot), ..rest() }, kept().as_ref()).0, Agent::Busy, "{dot:?}");
    }
    // A turn that ended on an error is at its prompt, as the server's typing guard has it (`target_input_state`).
    assert_eq!(stand(&Facts { dot: Some(Look::Error), ..rest() }, kept().as_ref()).0, Agent::Idle);
}

#[test]
fn a_pane_the_rail_does_not_know_for_an_agents_has_a_state_that_cannot_be_read_and_is_busy() {
    assert_eq!(stand(&Facts { dot: None, ..rest() }, kept().as_ref()).0, Agent::Busy);
}

#[test]
fn a_menu_or_a_permission_card_on_its_screen_is_a_question_and_the_agent_is_busy() {
    assert_eq!(stand(&Facts { menu: true, ..rest() }, kept().as_ref()).0, Agent::Busy);
}

#[test]
fn a_pane_that_is_not_up_yet_is_busy_not_gone() {
    assert_eq!(stand(&Facts { up: false, ..rest() }, kept().as_ref()).0, Agent::Busy);
}

#[test]
fn no_agent_in_the_pane_is_an_agent_that_left_and_nothing_else_is_asked() {
    // Whatever else the facts say: the shell took the pane back and what is typed there would run.
    let gone = Facts { agent: false, ..rest() };
    assert_eq!(stand(&gone, kept().as_ref()), (Agent::Left, Typing::No));
    assert_eq!(stand(&Facts { dot: Some(Look::Working), menu: true, typed: true, ..gone }, None).0, Agent::Left);
}

#[test]
fn words_in_the_box_are_the_persons_and_the_loop_waits() {
    assert_eq!(stand(&Facts { held: Held::Words("half a thought".into()), ..rest() }, kept().as_ref()), (Agent::Idle, Typing::Pane));
    // A paste or a picture that the screen does not show whole is the person's too.
    assert_eq!(stand(&Facts { held: Held::Occupied, ..rest() }, kept().as_ref()), (Agent::Idle, Typing::Pane));
}

#[test]
fn a_box_that_cannot_be_read_is_told_apart_from_a_box_with_words() {
    assert_eq!(stand(&Facts { held: Held::Unknown, ..rest() }, kept().as_ref()), (Agent::Idle, Typing::BoxUnread));
}

#[test]
fn a_key_just_pressed_is_typing_whatever_the_box_says() {
    assert_eq!(stand(&Facts { typed: true, ..rest() }, kept().as_ref()), (Agent::Idle, Typing::Pane));
    // A box that cannot be read is a wait of its own, but a key says the person is here: that is what is told.
    assert_eq!(stand(&Facts { typed: true, held: Held::Unknown, ..rest() }, kept().as_ref()), (Agent::Idle, Typing::Pane));
}

#[test]
fn a_key_is_a_persons_within_the_quiet_time_of_the_server_and_not_after_it() {
    let quiet = crate::server::HUMAN_TYPING_COOLDOWN;
    assert!(is_person(Some(Duration::from_secs(3)), None), "3 seconds ago");
    assert!(!is_person(Some(Duration::from_secs(60)), None), "a minute ago");
    assert!(is_person(Some(quiet - Duration::from_millis(1)), None), "just inside the server's number");
    assert!(!is_person(Some(quiet), None), "the server's number itself is over");
    assert!(!is_person(None, None), "no key was ever pressed");
}

#[test]
fn the_return_that_follows_the_loops_own_paste_is_not_a_person_typing() {
    // The loop sent 2 s ago: the paste and its Return came within a moment of that, 1.9 s ago and 1.8 s ago.
    let sent = Some(Duration::from_secs(2));
    assert!(!is_person(Some(Duration::from_millis(1_900)), sent));
    assert!(!is_person(Some(Duration::from_millis(1_800)), sent));
    // A key a second after that, 0.5 s ago, is the person's.
    assert!(is_person(Some(Duration::from_millis(500)), sent));
    // A key BEFORE the send is the person's as well: the loop never sends over one, but a key that was pressed 4 s ago and a send 2 s ago are two things.
    assert!(is_person(Some(Duration::from_secs(4)), sent));
}

#[test]
fn what_the_agent_may_do_moving_between_the_switch_and_the_send_stops_it_whichever_way() {
    let at_switch = power_of_level(Level::Safe);
    let now = |level| Facts { power: power_of_level(level), ..rest() };
    assert_eq!(stand(&now(Level::Safe), at_switch.as_ref()).0, Agent::Idle, "the same");
    assert_eq!(stand(&now(Level::Full), at_switch.as_ref()).0, Agent::Changed, "from Safe to Full");
    assert_eq!(stand(&now(Level::Edits), at_switch.as_ref()).0, Agent::Changed, "from Safe to Edits");
    let at_full = power_of_level(Level::Full);
    assert_eq!(stand(&now(Level::Edits), at_full.as_ref()).0, Agent::Changed, "less is a change too, as it is for a Thread");
}

#[test]
fn what_the_agent_may_do_that_cannot_be_read_stops_it_whether_or_not_the_switch_has_fixed_it() {
    assert_eq!(stand(&Facts { power: None, ..rest() }, kept().as_ref()).0, Agent::PowerUnread);
    // Nothing was fixed (a record of an older build, or a switch that only merges): an agent whose reach is not known is still not typed over.
    assert_eq!(stand(&Facts { power: None, ..rest() }, None).0, Agent::PowerUnread);
    // And one whose reach is read and nothing was fixed is idle: it is fixed at that look.
    assert_eq!(stand(&rest(), None).0, Agent::Idle);
}

#[test]
fn a_pane_that_is_not_up_waits_before_its_power_is_judged() {
    // As a Thread that is not ready: busy first, so a start that is slow is no stop.
    assert_eq!(stand(&Facts { up: false, power: None, ..rest() }, kept().as_ref()).0, Agent::Busy);
}

#[test]
fn only_a_level_that_is_known_is_a_power_to_keep() {
    assert_eq!(power_of_level(Level::Unknown), None, "a card that says nothing of an agent cannot be guarded");
    let levels = [Level::Safe, Level::Edits, Level::Full].map(power_of_level);
    assert!(levels.iter().all(Option::is_some));
    assert_ne!(levels[0], levels[1]);
    assert_ne!(levels[1], levels[2]);
    // A Thread's power is never a Terminal agent's, whatever the settings: a Thread that was replaced by an agent in a pane is a change.
    assert_ne!(levels[1], Some(Power::of("Claude", &[])));
}

#[test]
fn the_program_of_a_process_line_is_read_as_the_server_reads_it() {
    assert_eq!(binary_of("claude"), "claude");
    assert_eq!(binary_of("/usr/local/bin/claude --resume"), "claude");
    assert_eq!(binary_of("-zsh"), "zsh");
    assert_eq!(binary_of("  "), "");
}
