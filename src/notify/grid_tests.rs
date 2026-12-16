//! The notification grid's side of `notify` (`build106`): which row of the grid each kind of note is told under, and what a tone does.

use super::*;
use crate::config::grid::{STATES, State};

fn note(pane: u32, kind: Kind) -> Note {
    Note { machine: None, pane, kind, title: "Claude Code".to_string(), body: "it needs you".to_string(), anchor: None }
}

#[test]
fn a_kind_that_is_a_state_is_told_under_its_row_and_the_others_under_none() {
    assert_eq!(Kind::Waiting.grid_state(), Some(State::Needs));
    assert_eq!(Kind::Failed.grid_state(), Some(State::Error));
    assert_eq!(Kind::Finished.grid_state(), Some(State::Done), "an agent that is done and a command that ended are both Done");
    assert_eq!(Kind::Working.grid_state(), Some(State::Working));
    for kind in [Kind::Bell, Kind::Message, Kind::Reset] {
        assert_eq!(kind.grid_state(), None, "{kind:?} keeps the switch it had");
    }
    // Each row has exactly one kind, so that a cell is asked of one thing.
    for state in STATES {
        let kinds = [Kind::Bell, Kind::Message, Kind::Finished, Kind::Waiting, Kind::Failed, Kind::Reset, Kind::Working];
        assert_eq!(kinds.into_iter().filter(|kind| kind.grid_state() == Some(state)).count(), 1, "{state:?}");
    }
}

#[test]
fn what_an_agent_says_of_work_that_began_asks_for_nothing_and_never_bounces_the_dock() {
    assert_eq!(agent_kind(crate::wire::AgentState::Working), None, "work that goes on asks for nothing");
    assert!(!should_bounce_dock(Some(Kind::Working), true, false, false));
    assert!(!Notifier::new(true).bounce_if_needed(Kind::Working));
    assert_eq!(Actions::for_note(Kind::Working, None, true), Actions::default(), "no buttons on it");
    assert_eq!(Kind::Working.word(), "working");
}

#[test]
fn a_tone_is_played_once_for_a_pane_and_agents_that_stop_together_make_one_tone() {
    let mut notifier = Notifier::new(false);
    assert_eq!(notifier.tones(), (0, None));
    assert!(notifier.tone(State::Needs, &note(1, Kind::Waiting)));
    assert_eq!(notifier.tones(), (1, Some(State::Needs)));
    assert!(!notifier.tone(State::Needs, &note(1, Kind::Waiting)), "the same pane again at once is not a second tone");
    assert!(!notifier.tone(State::Error, &note(2, Kind::Failed)), "another pane a moment later joins the first tone, it is no chord");
    assert_eq!(notifier.tones(), (1, Some(State::Needs)));
}

#[test]
fn a_tone_that_a_script_cannot_hear_is_in_the_record_with_the_state_it_was_made_for() {
    let dir = std::env::temp_dir().join(format!("cursio-grid-tone-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let log = dir.join("notify.log");
    let _ = std::fs::remove_file(&log);
    let mut notifier = Notifier::new(false);
    notifier.log = Some(log.clone());
    assert!(notifier.tone(State::Done, &note(7, Kind::Finished)));
    let text = std::fs::read_to_string(&log).unwrap();
    assert_eq!(text, "tone-done\t-\t7\tClaude Code\tit needs you\n");
    // No banner was told for it: a tone and a banner are each their own cell.
    assert_eq!(notifier.count(), 0);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The system is not told anything: the tests read what the notifier kept.
struct Nobody;

impl Poster for Nobody {
    fn post(&mut self, _: SystemNotification) {}

    fn dismiss(&mut self, _: &str) {}
}

#[test]
fn the_states_are_ordered_by_how_much_they_want_the_person() {
    let order: Vec<State> = {
        let mut states = STATES.to_vec();
        states.sort_by_key(|state| state.urgency());
        states
    };
    assert_eq!(order, [State::Needs, State::Error, State::Done, State::Working], "what asks, what failed, what finished, what carries on");
}

#[test]
fn a_banner_for_work_that_began_does_not_use_up_the_gap_of_what_asks_a_moment_later() {
    let mut notifier = Notifier::new(false);
    assert!(notifier.deliver(note(1, Kind::Working), &mut Nobody));
    assert!(notifier.deliver(note(1, Kind::Waiting), &mut Nobody), "the ask of the same pane in the same second is the news, and is told");
    assert!(!notifier.deliver(note(1, Kind::Waiting), &mut Nobody), "and an ask has the gap it always had");
    assert!(!notifier.deliver(note(1, Kind::Working), &mut Nobody), "so has the beginning of work, a gap of its own");
    assert!(notifier.deliver(note(2, Kind::Working), &mut Nobody), "and another pane is another pane");
    assert_eq!(notifier.count(), 3);
}

#[test]
fn a_tone_for_what_asks_is_not_lost_to_the_quieter_tone_that_came_before_it_and_the_other_way_round_it_is() {
    let mut notifier = Notifier::new(false);
    assert!(notifier.tone(State::Working, &note(1, Kind::Working)));
    assert!(notifier.tone(State::Needs, &note(1, Kind::Waiting)), "an ask after work that began, in the same moment, has its tone");
    assert!(!notifier.tone(State::Working, &note(2, Kind::Working)), "work that begins a moment after an ask makes no second tone");
    assert!(!notifier.tone(State::Done, &note(3, Kind::Finished)), "nor does a finish: it is no more than the ask was");
    assert_eq!(notifier.tones(), (2, Some(State::Needs)));
    // A failure after a finish, in the same moment, is more and is played; the same pane's finish had its gap by tone and not by pane.
    let mut notifier = Notifier::new(false);
    assert!(notifier.tone(State::Done, &note(4, Kind::Finished)));
    assert!(notifier.tone(State::Error, &note(5, Kind::Failed)));
    assert_eq!(notifier.tones(), (2, Some(State::Error)));
}
