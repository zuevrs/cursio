//! `waitfile PATH [MS]`: a step that waits until a file is THERE and has something in it, and not until a clock says that it should be.
//!
//! A script that has the app start a program (a project's setup that says its process number, a program that writes its trace) used to say `wait 3000` and then read what the program
//! left. Three seconds is how long a quiet machine takes to start the shell and have it write; a busy one takes longer, the read found no file, and the run failed for a guess. This step looks at
//! the path every 50 ms, draws a frame between the looks (as `wait_for` does), and goes on in the look that finds the file, so a quiet machine loses no time and a busy one loses no check. A file
//! that is there and empty is not found yet: the program that makes it opens it before it writes into it (`echo $$ > .setup-pid` makes the file and then says the number). When the time is out it
//! says so on stderr in a line that holds `gave up` (what the runners count), adds a line to the census of `CURSIO_SCRIPT_WAITS_LOG` as a `wait_for` that gave up does, and the script goes on
//! (`CURSIO_SCRIPT_STRICT` ends the run there).

use super::Waited;
use std::time::Duration;

/// How long the step waits when the script gives no time: a program that the app starts is up and has written its first line in a few seconds on a quiet machine, and in well under ten on a
/// busy one.
pub(super) const DEFAULT_LIMIT: Duration = Duration::from_millis(10_000);

/// How often the path is looked at: the pace of `wait_for`'s looks.
pub(super) const LOOK_EVERY: Duration = Duration::from_millis(50);

/// `PATH [MILLISECONDS]`: the file to wait for and, when the script says it, how long to wait.
pub(super) fn parse(rest: &str) -> Result<(String, Duration), String> {
    let mut words = rest.split_whitespace();
    let path = words.next().ok_or("there is no file to wait for")?;
    let limit = match words.next() {
        None => DEFAULT_LIMIT,
        Some(ms) => Duration::from_millis(ms.parse::<u64>().map_err(|_| format!("the time to wait is a number of milliseconds, not {ms:?}"))?),
    };
    if let Some(extra) = words.next() {
        return Err(format!("it takes a path and the time to wait, and {extra:?} is a third word (a path with a space in it cannot be waited for)"));
    }
    Ok((path.to_string(), limit))
}

/// Why the file is not ready, in words, or `None` when it is: a file with something in it. A file that is there and empty is a program that has opened it and not yet written.
pub(super) fn lacking(path: &str) -> Option<String> {
    match std::fs::metadata(path) {
        Ok(found) if found.is_dir() => Some("it is a folder, not a file".to_string()),
        Ok(found) if found.len() == 0 => Some("it is there and empty".to_string()),
        Ok(_) => None,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Some("no such file".to_string()),
        Err(error) => Some(crate::io_words::why(&error)),
    }
}

/// Where the step stands after a look: found, to be looked at again, or out of time. A file that is ready when the time is out is found.
pub(super) fn verdict(ready: bool, waited: Duration, limit: Duration) -> Waited {
    if ready {
        Waited::Found
    } else if waited >= limit {
        Waited::Out
    } else {
        Waited::Keep
    }
}

/// What the step says when its time is out: the file, the time, and what the last look found.
pub(super) fn gave_up(path: &str, limit: Duration, lacking: &str) -> String {
    format!("cursio: gave up waiting for the file {path} after {} ms: {lacking}", limit.as_millis())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::harness::strict;
    use crate::harness::Wait;
    use crate::testkit::scratch::Scratch;

    #[test]
    fn the_step_takes_a_path_and_a_time_and_ten_seconds_when_the_time_is_left_out() {
        assert_eq!(parse("/tmp/w/.setup-pid"), Ok(("/tmp/w/.setup-pid".to_string(), Duration::from_millis(10_000))));
        assert_eq!(parse("  /tmp/w/.setup-pid   30000 "), Ok(("/tmp/w/.setup-pid".to_string(), Duration::from_millis(30_000))));
        assert_eq!(parse("x 0"), Ok(("x".to_string(), Duration::ZERO)), "zero is one look and no waiting");
        assert!(parse("").unwrap_err().contains("no file"));
        assert!(parse("   ").unwrap_err().contains("no file"));
        assert!(parse("x soon").unwrap_err().contains("milliseconds"));
        assert!(parse("x -5").unwrap_err().contains("milliseconds"), "a time before now is not a time");
        assert!(parse("/tmp/a 100 b").unwrap_err().contains("third word"), "a third word is said not to be taken, and is not dropped without a word");
        assert!(parse("/tmp/my dir/f").unwrap_err().contains("milliseconds"), "a path with a space in it is not cut at the space: the word after the space is read as the time");
    }

    #[test]
    fn a_file_is_ready_when_it_has_something_in_it_and_otherwise_the_words_say_what_it_lacks() {
        let scratch = Scratch::new("waitfile");
        let folder = scratch.create().to_path_buf();
        let at = |name: &str| folder.join(name).display().to_string();
        assert_eq!(lacking(&at("never")).as_deref(), Some("no such file"));
        std::fs::write(at("started"), "").unwrap();
        assert_eq!(lacking(&at("started")).as_deref(), Some("it is there and empty"), "a program that opened it and has not written: not yet");
        std::fs::write(at("started"), "48213\n").unwrap();
        assert_eq!(lacking(&at("started")), None, "the number is in it");
        std::fs::create_dir(at("folder")).unwrap();
        assert_eq!(lacking(&at("folder")).as_deref(), Some("it is a folder, not a file"));
    }

    #[test]
    fn a_found_file_ends_the_wait_at_any_time_and_a_missing_one_waits_for_its_time_and_not_a_look_more() {
        let limit = Duration::from_millis(500);
        assert_eq!(verdict(true, Duration::ZERO, limit), Waited::Found);
        assert_eq!(verdict(true, limit * 3, limit), Waited::Found, "a look that finds it at the end of the time has it");
        assert_eq!(verdict(false, Duration::ZERO, limit), Waited::Keep);
        assert_eq!(verdict(false, Duration::from_millis(499), limit), Waited::Keep);
        assert_eq!(verdict(false, limit, limit), Waited::Out);
        assert_eq!(verdict(false, Duration::ZERO, Duration::ZERO), Waited::Out, "no time at all is one look");
    }

    /// What the step does for a program that makes its file on the fourth look and writes into it on the sixth: the loop of the step, with the clock that it counts by (each `Keep` is one
    /// `LOOK_EVERY`), against a real file.
    fn looks_until(path: &str, limit: Duration, makes_at_look: Option<u32>, writes_at_look: Option<u32>) -> (Waited, Duration, u32) {
        let (mut waited, mut looks) = (Duration::ZERO, 0);
        loop {
            looks += 1;
            if makes_at_look == Some(looks) {
                std::fs::write(path, "").unwrap();
            }
            if writes_at_look == Some(looks) {
                std::fs::write(path, "48213\n").unwrap();
            }
            match verdict(lacking(path).is_none(), waited, limit) {
                Waited::Keep => waited += LOOK_EVERY,
                done => return (done, waited, looks),
            }
        }
    }

    #[test]
    fn a_file_that_a_program_writes_late_is_found_in_the_look_that_has_it_and_one_never_written_gives_up_at_its_time() {
        let scratch = Scratch::new("waitfile-late");
        let folder = scratch.create().to_path_buf();
        let at = |name: &str| folder.join(name).display().to_string();
        // Made at the fourth look and filled at the sixth: the empty file is not the one that was waited for.
        let (done, waited, looks) = looks_until(&at("late"), DEFAULT_LIMIT, Some(4), Some(6));
        assert_eq!((done, looks), (Waited::Found, 6));
        assert_eq!(waited, LOOK_EVERY * 5, "five looks found nothing ready, the sixth did");
        // It is ready already: found in the first look, with no time spent.
        assert_eq!(looks_until(&at("late"), DEFAULT_LIMIT, None, None), (Waited::Found, Duration::ZERO, 1));
        // One that is made and never written, and one never made, are looked for until the time is out, and not a look longer.
        assert_eq!(looks_until(&at("empty"), Duration::from_millis(200), Some(1), None), (Waited::Out, Duration::from_millis(200), 5));
        assert_eq!(looks_until(&at("never"), Duration::from_millis(100), None, None), (Waited::Out, Duration::from_millis(100), 3));
        // A program that writes after the time is a give-up: the step has gone on by then, and that is what the time is for.
        assert_eq!(looks_until(&at("slow"), Duration::from_millis(100), Some(2), Some(9)), (Waited::Out, Duration::from_millis(100), 3));
    }

    #[test]
    fn the_give_up_line_says_what_was_waited_for_for_how_long_and_what_the_last_look_found() {
        let said = gave_up("/tmp/proj-worktrees/stop-me/.setup-pid", Duration::from_millis(30_000), "it is there and empty");
        assert_eq!(said, "cursio: gave up waiting for the file /tmp/proj-worktrees/stop-me/.setup-pid after 30000 ms: it is there and empty");
        assert!(said.contains("gave up"), "the words that the runners count: {said}");
        assert!(!said.contains('\n'), "one line: {said}");
        // The census has a line for it, as for a `wait_for`, with the kind `file`.
        let wait = Wait { kind: "file".to_string(), limit: Duration::from_millis(30_000), text: "/tmp/w/.setup-pid".to_string() };
        assert_eq!(strict::census_line("scene.txt", &wait, Duration::from_millis(30_021)), "scene.txt\tfile\t30000\t30021\t/tmp/w/.setup-pid\n");
    }

    #[test]
    fn the_step_is_in_the_doc_of_the_file_and_in_its_match() {
        let source = include_str!("../harness.rs");
        assert!(source.contains("//! waitfile PATH [MS]"), "the doc at the top names the step, as it names `waitctl`");
        assert!(source.contains("\"waitfile\" =>"), "the step has its arm");
        assert!(source.contains("mod waitfile;"), "and its module is declared");
    }
}
