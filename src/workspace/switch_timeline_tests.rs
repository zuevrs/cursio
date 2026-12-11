//! The window's looks at a start on the clock (fix105 `w1`), with the time and what is seen of the pane given by the test: each look marks
//! what it sees, and the start that ends is the record that is kept.

use super::*;
use crate::switch_timeline::{Mark, Record, Stage, Way};

fn going(way: Way, pressed: Instant, local: bool) -> Going {
    Going { clock: Clock::press(way, "claude", 5_000), pressed, local, shell: ShellLook::default(), waits: WaitLook::default(), last: Seen::default() }
}

fn started(way: Way, local: bool) -> (HashMap<PaneId, Going>, Instant) {
    let pressed = Instant::now();
    let mut all = HashMap::new();
    all.insert(7, going(way, pressed, local));
    (all, pressed)
}

fn after(pressed: Instant, ms: u64) -> Instant {
    pressed + Duration::from_millis(ms)
}

fn ms_of(record: &Record, stage: Stage) -> Option<u64> {
    record.ms_of(stage)
}

#[test]
fn a_thread_is_marked_at_the_look_that_finds_its_first_row_and_ends_at_the_one_that_finds_it_ready() {
    let (mut all, pressed) = started(Way::NewThread, false);
    let nothing = Seen::default();
    assert!(advance(&mut all, 7, Some(nothing), after(pressed, 100)).is_none());
    assert!(advance(&mut all, 7, Some(Seen { rows: true, ..nothing }), after(pressed, 700)).is_none(), "a row is not yet a composer");
    assert!(advance(&mut all, 7, Some(Seen { rows: true, ..nothing }), after(pressed, 900)).is_none());
    let record = advance(&mut all, 7, Some(Seen { rows: true, ready: true, ..Seen::default() }), after(pressed, 1_500)).expect("it ends here");
    assert_eq!(ms_of(&record, Stage::FirstRow), Some(700), "the first look that found a row, and no later one");
    assert_eq!(ms_of(&record, Stage::ComposerReady), Some(1_500));
    assert!(record.done);
    assert!(all.is_empty(), "an ended start is off the clock");
}

#[test]
fn the_field_takes_words_long_before_the_agent_is_ready_and_it_is_marked_at_the_first_look_that_finds_it() {
    // build81_thread_ready_start, b2: the first thing a person can use is the field, and the table says when it came.
    let (mut all, pressed) = started(Way::NewThread, false);
    assert!(advance(&mut all, 7, Some(Seen::default()), after(pressed, 20)).is_none(), "nothing to use yet");
    assert!(advance(&mut all, 7, Some(Seen { field: true, ..Seen::default() }), after(pressed, 60)).is_none(), "a field is not yet an agent");
    assert!(advance(&mut all, 7, Some(Seen { field: true, ..Seen::default() }), after(pressed, 400)).is_none());
    let record = advance(&mut all, 7, Some(Seen { field: true, ready: true, ..Seen::default() }), after(pressed, 900)).expect("ready");
    assert_eq!(ms_of(&record, Stage::FieldReady), Some(60), "the first look that found it, and no later one");
    assert_eq!(ms_of(&record, Stage::ComposerReady), Some(900), "the agent's own readiness stays what it was");
    let steps: Vec<Stage> = record.steps().into_iter().map(|(stage, _, _)| stage).collect();
    assert_eq!(steps, [Stage::Press, Stage::FieldReady, Stage::ComposerReady], "in the order a start goes through them, from the press");
}

#[test]
fn a_start_to_the_terminal_ends_at_the_agents_first_screen_and_takes_no_notice_of_rows() {
    let (mut all, pressed) = started(Way::ToTerminal, false);
    assert!(advance(&mut all, 7, Some(Seen { rows: true, ready: true, field: true, ..Seen::default() }), after(pressed, 300)).is_none());
    let record = advance(&mut all, 7, Some(Seen { screen_up: true, ..Seen::default() }), after(pressed, 1_250)).expect("the screen is up");
    assert_eq!(ms_of(&record, Stage::TuiFirstScreen), Some(1_250));
    assert_eq!(ms_of(&record, Stage::FirstRow), None);
    assert_eq!(ms_of(&record, Stage::ComposerReady), None);
    assert_eq!(ms_of(&record, Stage::FieldReady), None, "the agent's own screen has no field of the Thread");
    assert!(record.done);
}

#[test]
fn a_start_that_does_not_end_in_ninety_seconds_is_written_as_it_is_and_is_not_done() {
    let (mut all, pressed) = started(Way::ToThread, false);
    assert!(advance(&mut all, 7, Some(Seen::default()), after(pressed, 89_000)).is_none());
    let record = advance(&mut all, 7, Some(Seen { rows: true, ..Seen::default() }), after(pressed, 90_000)).expect("given up");
    assert!(!record.done);
    assert_eq!(ms_of(&record, Stage::FirstRow), Some(90_000));
}

#[test]
fn a_pane_that_is_gone_ends_its_start_and_one_that_got_nowhere_is_not_worth_keeping() {
    let (mut all, pressed) = started(Way::NewThread, false);
    let record = advance(&mut all, 7, None, after(pressed, 120)).expect("the pane is gone");
    assert!(!record.done);
    assert!(!worth_keeping(&record), "a press and nothing more says nothing");
    let (mut all, pressed) = started(Way::NewThread, false);
    advance(&mut all, 7, Some(Seen { rows: true, ..Seen::default() }), after(pressed, 50));
    let mut record = advance(&mut all, 7, None, after(pressed, 120)).unwrap();
    assert!(!worth_keeping(&record));
    record.marks.extend([Mark { stage: Stage::ShellUp, ms: 60 }, Mark { stage: Stage::LineTyped, ms: 70 }]);
    assert!(worth_keeping(&record), "four marks say how far it got");
    assert!(advance(&mut all, 7, None, after(pressed, 130)).is_none(), "a start that is off the clock is not looked at");
}

#[test]
fn what_the_server_and_cursio_acp_noted_is_joined_to_the_marks_of_the_window_when_the_start_ends() {
    // Pane 4242 of this test's own: the notes are a file of the pane's number in the folder that the test process has.
    let pane = 4242;
    let (mut all, pressed) = started(Way::ToThread, true);
    let unix = all.get(&7).unwrap().clock.press_unix_ms();
    all.insert(pane, going(Way::ToThread, pressed, true));
    switch_timeline::notes(pane, &[(Stage::ShellUp, unix + 1_500), (Stage::LineTyped, unix + 1_510), (Stage::AcpStarted, unix + 1_700)]);
    switch_timeline::notes(pane, &[(Stage::Initialized, unix + 3_700), (Stage::AcpStarted, unix.saturating_sub(9_000))]);
    switch_timeline::note_how(pane, "npx");
    let record = advance(&mut all, pane, Some(Seen { rows: true, ready: true, ..Seen::default() }), after(pressed, 3_900)).expect("ready");
    assert_eq!(ms_of(&record, Stage::ShellUp), Some(1_500));
    assert_eq!(ms_of(&record, Stage::LineTyped), Some(1_510));
    assert_eq!(ms_of(&record, Stage::AcpStarted), Some(1_700), "the first note of a stage is its time, and one from before the press is another start's");
    assert_eq!(ms_of(&record, Stage::Initialized), Some(3_700));
    assert_eq!(record.how, "npx");
    assert_eq!(switch_timeline::take(pane), switch_timeline::Taken::default(), "the notes were taken");
    let order: Vec<Stage> = record.marks.iter().map(|mark| mark.stage).collect();
    let mut sorted = order.clone();
    sorted.sort();
    assert_eq!(order, sorted, "in the order of a start: {order:?}");
}

#[test]
fn a_pane_on_another_computer_does_not_read_the_notes_of_a_local_pane_with_the_same_number() {
    let pane = 4243;
    let (mut all, pressed) = started(Way::NewThread, false);
    let unix = all.get(&7).unwrap().clock.press_unix_ms();
    all.insert(pane, going(Way::NewThread, pressed, false));
    switch_timeline::note(pane, Stage::ShellUp, unix + 10);
    let record = advance(&mut all, pane, Some(Seen { rows: true, ready: true, ..Seen::default() }), after(pressed, 500)).unwrap();
    assert_eq!(ms_of(&record, Stage::ShellUp), None);
    assert_eq!(switch_timeline::take(pane).stages.len(), 1, "they are the local pane's, and are left where they are");
}

#[test]
fn a_start_that_spawn_pane_began_to_count_is_taken_over_by_the_press_of_the_switch_that_made_it() {
    let mut all = HashMap::new();
    let switch_press = Instant::now();
    let spawned = switch_press + Duration::from_millis(40);
    assert!(register(&mut all, 3, going(Way::NewThread, spawned, true), spawned), "a start nobody looks at yet is to be looked at");
    assert!(!register(&mut all, 3, going(Way::ToThread, switch_press, true), spawned + Duration::from_millis(2)), "looked at already");
    let kept = all.get(&3).unwrap();
    assert_eq!(kept.clock.way(), Way::ToThread, "the switch says what began it");
    assert_eq!(kept.pressed, switch_press, "and the earlier press is the press");
    // A start of another time, with the same number, is a start of its own.
    assert!(register(&mut all, 3, going(Way::NewThread, spawned + Duration::from_secs(30), true), spawned + Duration::from_secs(30)));
    // A later press does not take the place of the earlier.
    let mut all = HashMap::new();
    assert!(register(&mut all, 5, going(Way::ToThread, switch_press, true), switch_press));
    assert!(!register(&mut all, 5, going(Way::NewThread, spawned, true), spawned));
    assert_eq!(all.get(&5).unwrap().clock.way(), Way::ToThread);
}

#[test]
fn the_agent_of_a_line_that_starts_a_thread_is_found_by_its_program_and_a_terminal_line_is_none() {
    assert_eq!(
        Workspace::thread_agent_of("\"$CURSIO_BIN\" acp --name \"Claude\" -- npx -y @agentclientprotocol/claude-agent-acp\r").as_deref(),
        Some("claude")
    );
    assert_eq!(Workspace::thread_agent_of("cursio acp -- some-new-agent --acp").as_deref(), Some("agent"));
    assert_eq!(Workspace::thread_agent_of("claude --resume abc"), None);
    assert_eq!(Workspace::thread_agent_of(""), None);
}

/// The record of a start of `way` that the window stops looking at in `seen` after `ms`: pane `pane` is of this computer where `local`.
fn stopped_at(way: Way, local: bool, pane: PaneId, seen: Option<Seen>, ms: u64) -> Record {
    let pressed = Instant::now();
    let mut all = HashMap::new();
    all.insert(pane, going(way, pressed, local));
    advance(&mut all, pane, seen, after(pressed, ms)).expect("the look ends the start")
}

#[test]
fn a_start_that_ends_without_its_last_stage_says_why_from_the_last_look_at_its_pane() {
    let ninety = GIVE_UP.as_millis() as u64;
    let looked = |seen: Seen| Some(seen);
    // The pane is gone: closed, or another took its place.
    assert_eq!(stopped_at(Way::NewThread, false, 7, None, 120).stopped, Some(Stopped::PaneClosed));
    assert_eq!(stopped_at(Way::ToTerminal, true, 4271, None, 120).stopped, Some(Stopped::PaneClosed), "whatever the pane is, and whether it was heard from or not");
    // The program behind it was over before the Thread was up; a Thread that is over asks nothing more, so over comes before a sign-in.
    assert_eq!(stopped_at(Way::NewThread, false, 7, looked(Seen { over: true, ..Seen::default() }), ninety).stopped, Some(Stopped::AgentEnded));
    assert_eq!(stopped_at(Way::ToThread, false, 7, looked(Seen { over: true, login: true, ..Seen::default() }), ninety).stopped, Some(Stopped::AgentEnded));
    // The Thread was waiting for the person to sign in.
    assert_eq!(stopped_at(Way::NewThread, false, 7, looked(Seen { login: true, field: true, ..Seen::default() }), ninety).stopped, Some(Stopped::SignIn));
    // Nothing of what the pane's programs say: a pane of this computer that no program noted anything for, with only the field up (a start seen in a real window's file: the press and the field, and nothing after).
    let silent = stopped_at(Way::NewThread, true, 4272, looked(Seen { field: true, ..Seen::default() }), ninety);
    assert_eq!(silent.stopped, Some(Stopped::Silent));
    let stages: Vec<Stage> = silent.marks.iter().map(|mark| mark.stage).collect();
    assert_eq!(stages, [Stage::Press, Stage::FieldReady], "the press and the field, and nothing that a program of the pane said");
    assert!(!silent.done && silent.how.is_empty());
    // A Computer that is far away has no notes at all, so that its silence is no news: it is told as a start that did not come in time.
    assert_eq!(stopped_at(Way::NewThread, false, 4273, looked(Seen { field: true, ..Seen::default() }), ninety).stopped, Some(Stopped::GaveUp));
}

#[test]
fn a_start_whose_programs_noted_something_and_did_not_end_is_a_start_that_did_not_come_in_time() {
    let pane = 4274;
    let pressed = Instant::now();
    let mut all = HashMap::new();
    all.insert(pane, going(Way::NewThread, pressed, true));
    let unix = all.get(&pane).unwrap().clock.press_unix_ms();
    switch_timeline::note(pane, Stage::ShellUp, unix + 30);
    let record = advance(&mut all, pane, Some(Seen { rows: true, ..Seen::default() }), after(pressed, GIVE_UP.as_millis() as u64)).expect("given up");
    assert_eq!(ms_of(&record, Stage::ShellUp), Some(30));
    assert_eq!(record.stopped, Some(Stopped::GaveUp), "the shell said it was up: the pane was not silent");
    assert!(!record.done);
}

#[test]
fn a_start_whose_program_is_over_ends_at_the_look_that_finds_it() {
    // Not after the minute and a half that is left: nothing more comes of a program that is over, and a pane that is looked at for nothing is looked at two hundred times when two hundred are brought back.
    for way in [Way::NewThread, Way::ToThread, Way::ToTerminal] {
        let record = stopped_at(way, false, 7, Some(Seen { over: true, ..Seen::default() }), 800);
        assert_eq!(record.stopped, Some(Stopped::AgentEnded), "{way:?}");
        assert!(!record.done, "{way:?}");
    }
    // A pane that is not over is looked at again.
    let pressed = Instant::now();
    let mut all = HashMap::new();
    all.insert(7, going(Way::NewThread, pressed, false));
    assert!(advance(&mut all, 7, Some(Seen { rows: true, ..Seen::default() }), after(pressed, 800)).is_none());
}

#[test]
fn only_the_start_of_a_terminal_reads_the_text_of_the_screen() {
    assert!(looks_at_screen(Way::ToTerminal));
    assert!(!looks_at_screen(Way::NewThread));
    assert!(!looks_at_screen(Way::ToThread));
}

#[test]
fn a_start_that_came_to_its_last_stage_has_no_cause() {
    for (way, seen) in [(Way::NewThread, Seen { ready: true, ..Seen::default() }), (Way::ToTerminal, Seen { screen_up: true, ..Seen::default() })] {
        // The look that finds the end finds the pane over or asking too, and the end is what it says.
        let record = stopped_at(way, false, 7, Some(Seen { over: true, login: true, ..seen }), 800);
        assert!(record.done, "{way:?}");
        assert_eq!(record.stopped, None, "{way:?}: it finished, and a start that finished has no cause");
    }
}
