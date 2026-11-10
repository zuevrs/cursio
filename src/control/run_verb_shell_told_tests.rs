//! Which shell the line of `cursio run` is spelt for. This command takes the pane to have the shell that `pty::user_shell` names here, and the server works
//! that out in its own environment (`SHELL` may be set in the one and not in the other), so on a Windows the pane is asked what its program is once it is
//! started, and a pane whose program reads another dialect is started again with the line of that one. A line typed into a shell that does not read it runs
//! nothing and is waited for to the end of `--timeout`.
//!
//! A stand-in for the session that says what the program of the pane is; no session server, no pane and no agent, and nothing here depends on the system.

use super::*;

/// A session that records what it is asked to start and to close, and says what the program of every pane is.
struct Told {
    program: Option<&'static str>,
    launched: Vec<Launch>,
    closed: Vec<u32>,
    asked: usize,
}

impl Told {
    fn saying(program: Option<&'static str>) -> Told {
        Told { program, launched: Vec::new(), closed: Vec::new(), asked: 0 }
    }
}

impl Panes for Told {
    fn launch(&mut self, launch: Launch) -> Result<u32, String> {
        self.launched.push(launch);
        Ok(self.launched.len() as u32)
    }

    fn wait_for_end(&mut self, _: u32, _: Option<Duration>) -> Result<Option<i32>, String> {
        Ok(None)
    }

    fn text(&mut self, _: u32, _: usize) -> Result<String, String> {
        Ok(String::new())
    }

    fn close(&mut self, pane: u32) {
        self.closed.push(pane);
    }

    fn program(&mut self, _: u32) -> Option<String> {
        self.asked += 1;
        self.program.map(String::from)
    }
}

fn marks() -> Marks {
    Marks::new("c0ffee1")
}

fn said(words: &[&str]) -> Vec<String> {
    words.iter().map(|word| word.to_string()).collect()
}

/// The request of a run of `words` that was typed for `guessed`, as `run_command` makes it.
fn request_for(guessed: Dialect, words: &[String]) -> Launch {
    let (_, typed) = line_for_dialect(guessed, words, &marks()).expect("a line that can be typed");
    Launch { input: Some(typed), ..Launch::default() }
}

/// What a pane is asked to be typed, for a dialect.
fn typed_for_dialect(dialect: Dialect, words: &[String]) -> Option<String> {
    line_for_dialect(dialect, words, &marks()).ok().map(|(_, typed)| typed)
}

#[test]
fn a_pane_whose_program_reads_the_dialect_it_was_typed_for_is_started_once_and_left_as_it_is() {
    let words = said(&["cmd", "/c", "echo", "hello"]);
    for (guessed, program) in [
        (Dialect::PowerShell, "powershell"),
        (Dialect::PowerShell, "pwsh"),
        (Dialect::Cmd, "cmd"),
        (Dialect::Posix, "bash"),
        (Dialect::Posix, "zsh"),
        (Dialect::Posix, "sh"),
    ] {
        let request = request_for(guessed, &words);
        let mut server = Told::saying(Some(program));
        assert_eq!(started(&mut server, request.clone(), &words, &marks(), guessed), Ok(1), "{program}");
        assert_eq!(server.launched, vec![request], "{program}");
        assert!(server.closed.is_empty(), "{program}");
        assert_eq!(server.asked, 1, "{program}");
    }
}

#[test]
fn a_pane_whose_program_reads_another_dialect_is_closed_and_started_again_with_the_line_of_that_one() {
    let words = said(&["cmd", "/c", "echo", "a b"]);
    for (guessed, program, told) in [
        (Dialect::PowerShell, "cmd", Dialect::Cmd),
        (Dialect::PowerShell, "bash", Dialect::Posix),
        (Dialect::Cmd, "pwsh", Dialect::PowerShell),
        (Dialect::Cmd, "powershell", Dialect::PowerShell),
        (Dialect::Posix, "powershell", Dialect::PowerShell),
        (Dialect::Posix, "cmd", Dialect::Cmd),
    ] {
        let request = request_for(guessed, &words);
        let mut server = Told::saying(Some(program));
        assert_eq!(started(&mut server, request.clone(), &words, &marks(), guessed), Ok(2), "{guessed:?} -> {program}");
        // The first pane has the line that was guessed, and is closed; the second is the same request with the line spelt for the program that the pane has.
        assert_eq!(server.launched.len(), 2, "{program}");
        assert_eq!(server.launched[0], request, "{program}");
        assert_eq!(server.launched[1], Launch { input: typed_for_dialect(told, &words), ..request }, "{program}");
        assert_ne!(server.launched[0].input, server.launched[1].input, "{program}");
        assert_eq!(server.closed, vec![1], "{program}");
        // The second pane is not asked about again: one correction, and the run goes on.
        assert_eq!(server.asked, 1, "{program}");
    }
}

#[test]
fn a_program_that_the_server_does_not_say_or_that_is_no_shell_leaves_the_pane_as_it_was_started() {
    let words = said(&["echo", "hello"]);
    for program in [None, Some(""), Some("node"), Some("claude"), Some("conhost"), Some("cursio")] {
        let request = request_for(Dialect::PowerShell, &words);
        let mut server = Told::saying(program);
        assert_eq!(started(&mut server, request.clone(), &words, &marks(), Dialect::PowerShell), Ok(1), "{program:?}");
        assert_eq!(server.launched, vec![request], "{program:?}");
        assert!(server.closed.is_empty(), "{program:?}");
    }
}

#[test]
fn a_command_that_has_no_spelling_in_the_dialect_the_server_names_is_refused_and_its_pane_is_closed() {
    // A `"` in a word is written twice for `cmd`, and has no spelling for PowerShell, which hands it over in two ways.
    let words = said(&["echo", "say \"hi\""]);
    let request = request_for(Dialect::Cmd, &words);
    let mut server = Told::saying(Some("pwsh"));
    let Err(message) = started(&mut server, request, &words, &marks(), Dialect::Cmd) else { panic!("the command was started") };
    assert!(message.contains("PowerShell"), "{message}");
    assert_eq!(server.launched.len(), 1);
    assert_eq!(server.closed, vec![1]);
}

#[test]
fn the_dialect_that_a_program_name_tells() {
    for (program, told) in [
        ("pwsh", Some(Dialect::PowerShell)),
        ("powershell", Some(Dialect::PowerShell)),
        ("PowerShell.exe", Some(Dialect::PowerShell)),
        ("cmd", Some(Dialect::Cmd)),
        ("CMD.EXE", Some(Dialect::Cmd)),
        ("bash", Some(Dialect::Posix)),
        ("zsh", Some(Dialect::Posix)),
        ("-zsh", Some(Dialect::Posix)),
        ("sh", Some(Dialect::Posix)),
        ("node", None),
        ("claude", None),
        ("", None),
    ] {
        assert_eq!(dialect_told_by(program), told, "{program:?}");
    }
}

#[cfg(not(windows))]
#[test]
fn off_windows_a_pane_is_started_once_as_it_is_and_the_server_is_not_asked_what_it_runs() {
    let words = said(&["echo", "hello"]);
    let request = request_for(Dialect::Posix, &words);
    let mut server = Told::saying(Some("pwsh"));
    assert_eq!(launched(&mut server, request.clone(), &words, &marks()), Ok(1));
    assert_eq!(server.launched, vec![request]);
    assert!(server.closed.is_empty());
    assert_eq!(server.asked, 0);
}
