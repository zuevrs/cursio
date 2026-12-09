//! The end of a command that Hermes Agent put in the background, which nothing says: it runs outside the agent's own tree, its result says that the process runs silently, and no frame and no look at the processes
//! ever ends its row, so the row stood in the tray for the rest of the session (the real runs of 2026-12-09). The Thread gives it up when the next turn begins: the row is stopped and never completed, and the Thread says
//! that the command is not known to run. The frames are the ones that `background_commands.rs` has typed from the recording; no agent runs.

use super::*;

/// What a window was told in notes, in the order told.
fn notes(told: &[chat::Event]) -> Vec<&str> {
    told.iter().filter_map(|event| match event { chat::Event::Note { text, bad: false } => Some(text.as_str()), _ => None }).collect()
}

#[test]
fn a_command_that_hermes_put_in_the_background_is_stopped_when_the_next_turn_begins_and_is_not_said_to_run() {
    let wire = hermes("s1");
    let (mut talk, mut log) = begun(wire.vendor);
    for line in wire.lines.iter().cloned() {
        talk.hears(line);
    }
    ends_turn(&mut talk, "end_turn");
    told_to(&mut log, &mut talk);
    assert_eq!(rows(&log), [(wire.row.to_string(), AgentStatus::Running)], "the command is a row of the roster");
    // A long quiet takes nothing away: nothing says that it ended.
    talk.later(secs(120));
    talk.ev(Ev::Tick);
    told_to(&mut log, &mut talk);
    assert_eq!(rows(&log), [(wire.row.to_string(), AgentStatus::Running)]);
    // The person writes again: the row is over, stopped and not completed, and the Thread says what is known of the command.
    say(&mut talk, "is it still running?");
    let told = told_to(&mut log, &mut talk);
    assert_eq!(rows(&log), [(wire.row.to_string(), AgentStatus::Aborted)], "{told:?}");
    assert_eq!(notes(&told), [format!("Hermes Agent put `{SLEEP}` in the background and said nothing of its end: it is not known to run.")], "{told:?}");
}

#[test]
fn no_other_agent_gives_up_its_command_in_the_background_when_the_next_turn_begins() {
    for wire in wires("s1").into_iter().filter(|wire| wire.vendor != VendorId::Hermes) {
        let key = wire.vendor.spec().key;
        let (mut talk, mut log) = begun(wire.vendor);
        for line in wire.lines.iter().cloned() {
            talk.hears(line);
        }
        ends_turn(&mut talk, "end_turn");
        say(&mut talk, "is it still running?");
        let told = told_to(&mut log, &mut talk);
        assert_eq!(rows(&log), [(wire.row.to_string(), AgentStatus::Running)], "{key}: its own word, a look at the processes or the end of the program ends the row, and not the next turn: {told:?}");
        assert!(notes(&told).is_empty(), "{key}: {told:?}");
    }
}
