//! The end of a command that Droid or Gemini CLI put in the background, which no frame of theirs says. Droid says the number of the process that the command runs in (`Background process started (PID: 56165)`) and nothing after it, and Gemini CLI says it too (`Command moved to background (PID: 79292)`), so
//! the row that the Thread keeps for the command, which keeps the Thread awake, stood for ever unless a look at the processes happened to list the command's program by its name. A look at the processes under the agent
//! that no longer has that process is the command's end. The frames are the ones that `background_commands.rs` has typed from the recording; the looks are the stand-ins of the program's own thread. No agent runs.

use super::*;

/// The number that Droid says in the words of its call (`droid`).
const PID: i32 = 56165;

/// The number that Gemini CLI says in the words of its call (`gemini`).
const GEMINI_PID: i32 = 79292;

/// Droid's Thread with the command in the background: the row is at work, and the log of the window that watches it.
fn with_the_command() -> (Talk, chat::ChatLog, &'static str) {
    let wire = droid("s1");
    let (mut talk, mut log) = begun(wire.vendor);
    for line in wire.lines.iter().cloned() {
        talk.hears(line);
    }
    told_to(&mut log, &mut talk);
    assert_eq!(rows(&log), [(wire.row.to_string(), AgentStatus::Running)]);
    (talk, log, wire.row)
}

/// A look at the processes `after` seconds on, which finds `seen`, and what the window was told by it.
fn look_after(talk: &mut Talk, log: &mut chat::ChatLog, after: u64, seen: Vec<Seen>) -> Vec<chat::Event> {
    talk.later(secs(after));
    looks(talk, seen);
    told_to(log, talk)
}

/// What a look finds while the command runs: its process, under a name that is no word of the command (so the tray's listing of a program by name has nothing to do with the row).
fn running() -> Vec<Seen> {
    vec![server(PID, 0, "worker")]
}

#[test]
fn the_row_goes_when_a_look_no_longer_finds_the_process_that_droid_named() {
    let (mut talk, mut log, row) = with_the_command();
    // The command runs: every look has its process, and the row stands, however long it takes.
    for after in [2, 5, 20] {
        look_after(&mut talk, &mut log, after, running());
        assert_eq!(rows(&log), [(row.to_string(), AgentStatus::Running)], "{after} s on");
    }
    // It ends. The first look that has not the process is its end, and the window is told the roster.
    let told = look_after(&mut talk, &mut log, 2, Vec::new());
    assert_eq!(rows(&log), [(row.to_string(), AgentStatus::Completed)], "{told:?}");
    assert!(rows_told(&told), "{told:?}");
    // The number comes again (another program was given it): the command that ended is not brought back.
    look_after(&mut talk, &mut log, 2, running());
    assert_eq!(rows(&log), [(row.to_string(), AgentStatus::Completed)]);
}

#[test]
fn the_row_goes_when_a_look_no_longer_finds_the_process_that_gemini_named() {
    let wire = gemini("s1");
    let (mut talk, mut log) = begun(wire.vendor);
    for line in wire.lines.iter().cloned() {
        talk.hears(line);
    }
    told_to(&mut log, &mut talk);
    assert_eq!(rows(&log), [(wire.row.to_string(), AgentStatus::Running)]);
    // The command runs: every look has its process (under a name that is no word of the command), and the row stands, however long it takes.
    for after in [2, 5, 20] {
        look_after(&mut talk, &mut log, after, vec![server(GEMINI_PID, 0, "worker")]);
        assert_eq!(rows(&log), [(wire.row.to_string(), AgentStatus::Running)], "{after} s on");
    }
    // The first look that has other programs and not that one is its end (a number that Droid said is no sign of this command).
    let told = look_after(&mut talk, &mut log, 2, vec![server(PID, 0, "worker")]);
    assert_eq!(rows(&log), [(wire.row.to_string(), AgentStatus::Completed)], "{told:?}");
    assert!(rows_told(&told), "{told:?}");
    // The number comes again (another program was given it): the command that ended is not brought back.
    look_after(&mut talk, &mut log, 2, vec![server(GEMINI_PID, 0, "worker")]);
    assert_eq!(rows(&log), [(wire.row.to_string(), AgentStatus::Completed)]);
}

#[test]
fn a_look_taken_as_the_row_was_made_is_no_word_of_the_end() {
    let (mut talk, mut log, row) = with_the_command();
    // The first look may have been taken before the process began: it ends nothing, and neither does a look that has it.
    look_after(&mut talk, &mut log, 1, Vec::new());
    assert_eq!(rows(&log), [(row.to_string(), AgentStatus::Running)]);
    look_after(&mut talk, &mut log, 1, running());
    assert_eq!(rows(&log), [(row.to_string(), AgentStatus::Running)]);
    // A look that has not the process a few seconds after the row was made is the end.
    look_after(&mut talk, &mut log, 3, Vec::new());
    assert_eq!(rows(&log), [(row.to_string(), AgentStatus::Completed)]);
}

#[test]
fn a_look_that_had_no_room_for_the_process_ends_nothing() {
    let (mut talk, mut log, row) = with_the_command();
    // A tree of as many programs as one look reads is cut: that the process is not in the list says nothing of it.
    let crowd: Vec<Seen> = (0..crate::running::MOST_SEEN as i32).map(|at| server(100 + at, 0, "worker")).collect();
    look_after(&mut talk, &mut log, 10, crowd);
    assert_eq!(rows(&log), [(row.to_string(), AgentStatus::Running)]);
}

#[test]
fn a_command_of_an_agent_that_names_no_process_is_never_ended_by_a_look() {
    let wire = hermes("s1");
    let (mut talk, mut log) = begun(wire.vendor);
    for line in wire.lines.iter().cloned() {
        talk.hears(line);
    }
    told_to(&mut log, &mut talk);
    assert_eq!(rows(&log), [(wire.row.to_string(), AgentStatus::Running)]);
    // Hermes Agent starts its commands where no look reaches them, and says its own id and not a process: a look that finds nothing of the command is no word of its end.
    look_after(&mut talk, &mut log, 10, running());
    look_after(&mut talk, &mut log, 30, Vec::new());
    assert_eq!(rows(&log), [(wire.row.to_string(), AgentStatus::Running)]);
}
