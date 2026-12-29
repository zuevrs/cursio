//! A Thread that went back to an agent that was in it is begun by a line that says `--resume SESSION --held` (`workspace::return_trip::line_back`): the window holds every row of that session, so
//! the agent is not to tell them again. That is a word of THAT start, as the session is. The line that the Thread is kept by for every later start of it (`Terminal::chat_command`, which is
//! `fresh_chat_command` of what was typed) has neither. With no `--resume` the program refuses the line, which a holder of an adapter for the agent's next Thread (`--warm`) met as a holder that
//! never came up; and with a `--resume` put on it later (`Resume thread`, the way back from the agent's own screen) it would say of a session that a new pane has no rows of that they were held,
//! and the Thread would come back empty.

use super::*;

/// The line of a return as the window writes it (`return_trip::line_back`), with the other words that a Thread's line has.
const BACK: &str = "\"$CURSIO_BIN\" acp --name \"Claude Code\" --tools all --resume 5c1b2f7e-30d4-4a8e-9b61-0f2e7d3a9c44 --held -- npx adapter";
/// What the Thread is kept by: the line of its agent, as it began before it went back.
const KEPT: &str = "\"$CURSIO_BIN\" acp --name \"Claude Code\" --tools all -- npx adapter";

#[test]
fn the_line_that_a_thread_that_went_back_is_kept_by_has_neither_the_session_nor_the_hold() {
    assert_eq!(fresh_chat_command(BACK).as_deref(), Some(KEPT));
    // What a shell was given ends with a return, which is no part of the line.
    assert_eq!(fresh_chat_command(&format!("{BACK}\r")).as_deref(), Some(KEPT));
}

#[test]
fn the_hold_takes_no_word_with_it_wherever_it_stands_among_cursios_own() {
    let line = |own: &str| format!("\"$CURSIO_BIN\" acp{own} -- omp acp");
    for (own, kept) in [
        (" --held", ""),
        (" --held --name omp", " --name omp"),
        (" --name omp --held", " --name omp"),
        (" --name omp --held --tools read", " --name omp --tools read"),
        (" --held --held --name omp", " --name omp"),
        (" --resume s1 --held --name omp", " --name omp"),
        (" --name omp --held --resume s1", " --name omp"),
        (" --name omp --held --warm-take /tmp/w.sock --tools read", " --name omp --tools read"),
    ] {
        assert_eq!(fresh_chat_command(&line(own)), Some(line(kept)), "{own}");
    }
    // A shell variable before the program is no word of Cursio's.
    assert_eq!(
        fresh_chat_command("CURSIO_X=1 \"$CURSIO_BIN\" acp --name omp --held -- omp acp").as_deref(),
        Some("CURSIO_X=1 \"$CURSIO_BIN\" acp --name omp -- omp acp")
    );
}

#[test]
fn what_only_looks_like_the_hold_is_left_where_it_stands() {
    for line in [
        // A quoted value with the word in it, double or single.
        "\"$CURSIO_BIN\" acp --name \"Notes --held later\" --tools read -- omp acp",
        "\"$CURSIO_BIN\" acp --name 'a --held' -- omp acp",
        // A word that only begins as it does, or ends as it does.
        "\"$CURSIO_BIN\" acp --name omp --held-over --tools read -- omp acp",
        "\"$CURSIO_BIN\" acp --name omp --unheld -- omp acp",
        // The value that another option takes: `cursio acp` reads the word after `--name` as the name, whatever it is.
        "\"$CURSIO_BIN\" acp --name --held --tools read -- omp acp",
        // The agent's own words come after the `--` and are the agent's.
        "\"$CURSIO_BIN\" acp --name omp -- omp acp --held",
        "\"$CURSIO_BIN\" acp --name omp -- omp --resume s1 --held acp",
    ] {
        assert_eq!(fresh_chat_command(line).as_deref(), Some(line), "{line}");
    }
}

#[test]
fn the_words_of_one_start_still_go_with_the_hold_and_the_folder_of_the_thread_stays() {
    // The session, the fork and its point, the folders that were added, the first message in a file and the adapter that was held are of one start; where the Thread works is of the Thread.
    let line = "\"$CURSIO_BIN\" acp --name omp --cwd /work/one --tools read --add-dir /work/two --resume s1 --held --prompt-file /tmp/first.txt --warm-take /tmp/w.sock -- omp acp --resume keep-agent-flag";
    assert_eq!(
        fresh_chat_command(line).as_deref(),
        Some("\"$CURSIO_BIN\" acp --name omp --cwd /work/one --tools read -- omp acp --resume keep-agent-flag")
    );
    // A line that went back with no hold, and one that began with nothing of the kind, are as they were.
    assert_eq!(fresh_chat_command("\"$CURSIO_BIN\" acp --name omp --resume s1 -- omp acp").as_deref(), Some("\"$CURSIO_BIN\" acp --name omp -- omp acp"));
    assert_eq!(fresh_chat_command(KEPT).as_deref(), Some(KEPT));
    // A line that starts no Thread of Cursio's is none, hold or not.
    assert_eq!(fresh_chat_command("claude --resume s1 --held"), None);
}

/// The words that follow `acp` in a plain line, as `cursio acp` is given them.
fn after_acp(line: &str) -> Vec<String> {
    line.split_whitespace().skip_while(|word| *word != "acp").skip(1).map(str::to_string).collect()
}

#[test]
fn the_line_kept_for_a_fresh_start_is_one_that_cursio_acp_takes_for_a_holder_and_for_another_session() {
    use crate::acp::parse_args;
    let kept = fresh_chat_command("\"$CURSIO_BIN\" acp --name omp --resume sess-1 --held -- /opt/fake/agent --acp").expect("a line of Cursio's");
    // The holder of an adapter for the agent's next Thread is started from it (`acp --warm --cwd FOLDER` and the words that follow `acp`).
    let holder: Vec<String> = ["--warm", "--cwd", "/work/project"].iter().map(|word| word.to_string()).chain(after_acp(&kept)).collect();
    parse_args(&holder, false, false, 80).map(|_| ()).expect("the program takes the line of a holder");
    // A session that is put on it later is one that the window holds no row of: the agent is to tell them.
    let later = crate::asked::resume_command(&kept, "sess-2").expect("an id that can be typed");
    let options = parse_args(&after_acp(&later), true, false, 80).expect("a start that goes back to a session");
    assert_eq!(options.resume.as_deref(), Some("sess-2"));
    assert!(!later.contains("--held"), "the line says nothing of rows that were held for another start: {later}");
}
