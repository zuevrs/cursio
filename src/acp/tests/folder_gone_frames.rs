//! A Thread whose folder is no folder says so in the Thread. `cursio acp` quit at the check of its folder before it said a word (`folder_gone`), so the Thread of a window that ran it
//! had no Hello and no note, and was told by the number alone that its program had stopped (`stopped (exit code 2)`). It is told as a start that ends before its agent is up is
//! (`failed_start_screen`): who the Thread is with and where, a note of what is the matter and what to do, and the end, as frames on the screen of a pane that has a key; the
//! line stays on the error output, for the pane's own screen and for `agent start`, and a pane that has no key (a person typed the line) has that line alone, as it had.

use super::*;

/// The options of a line that names a folder that is not there, and the line that `command` finds for it.
fn gone() -> (Options, String) {
    let gone = crate::testkit::whole("/nonexistent/cursio-folder-gone/work");
    let options = parse_args(&["--cwd".to_string(), gone, "--".to_string(), "agent".to_string(), "--acp".to_string()], false, false, 80).expect("the line is right");
    let line = folder_line(&options.cwd).expect("a folder that is not there is something to say");
    (options, line)
}

#[test]
fn a_folder_that_is_gone_is_told_to_the_thread_as_frames_and_to_the_pane_as_the_line() {
    let (options, line) = gone();
    let (code, technical, events) = cli::folder_failure_events(&options, &line);
    assert_eq!(code, 2, "the end code is what it was");
    assert_eq!(technical, line, "and the line of the screen is the one that every start in a folder says (`agent start` waits for it)");

    let (mut out, mut err) = (Vec::new(), Vec::new());
    cli::say_failed_start(&mut out, &mut err, Some(&key()), &events, &technical);
    let frames: String = events.iter().map(|event| chat::event_command(&key(), event)).collect();
    assert_eq!(String::from_utf8(out).unwrap(), frames, "a pane that has a key is told in frames");
    assert_eq!(String::from_utf8(err).unwrap(), format!("{technical}\n"), "and has the line on its error output, once, whole");

    let (mut out, mut err) = (Vec::new(), Vec::new());
    cli::say_failed_start(&mut out, &mut err, None, &events, &technical);
    assert!(out.is_empty(), "a pane that was typed into has no conversation: {out:?}");
    assert_eq!(String::from_utf8(err).unwrap(), format!("{technical}\n"));
}

#[test]
fn the_thread_that_never_spoke_has_who_it_is_with_a_note_that_names_the_folder_and_says_what_to_do_and_an_end() {
    let (options, line) = gone();
    let (_, _, events) = cli::folder_failure_events(&options, &line);

    assert!(matches!(&events[0], chat::Event::Hello { ready: false, cwd, .. } if cwd.as_str() == options.cwd.to_string_lossy()), "{:?}", events[0]);
    let chat::Event::Note { text, bad: true } = &events[1] else { panic!("a note of the trouble comes next: {:?}", events[1]) };
    let (first, rest) = text.split_once('\n').expect("the sentence stands alone on the first line, and what is under it is behind `Details`");
    assert!(first.contains("Thread") && first.ends_with('.') && !first.contains("exit code"), "what is the matter and what to do, in a sentence and not in a number: {first}");
    assert!(rest.contains(&options.cwd.to_string_lossy().into_owned()), "the folder is named: {rest}");
    assert!(matches!(events.last(), Some(chat::Event::Over)), "{:?}", events.last());
    assert_eq!(events.len(), 3);
}

#[test]
fn a_command_that_has_no_folder_at_all_is_told_in_the_same_shape() {
    let line = folder_line(Path::new("")).expect("an empty folder is something to say");
    let (code, technical, events) = cli::folder_failure_events(&parse_args(&["--".to_string(), "agent".to_string(), "--acp".to_string()], false, false, 80).unwrap(), &line);
    assert_eq!((code, technical.as_str()), (2, line.as_str()));
    assert!(matches!(&events[1], chat::Event::Note { bad: true, .. }) && matches!(events[2], chat::Event::Over), "{events:?}");
}
