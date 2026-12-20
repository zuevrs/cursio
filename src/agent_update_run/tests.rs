//! The runner and the states of an update that runs in place. Every line here is a stand-in for `sh -c`, never an agent's own: no agent of the person's is started.

use super::*;

/// A time that a line that must end by itself is given, so that a busy machine does not make it a failure of the test. Only the tests of a line that a Unix shell runs give one, so a build for Windows has no use for it.
#[cfg(unix)]
const AMPLE: Duration = Duration::from_secs(60);

#[cfg(unix)]
fn sh(within: Duration) -> Way {
    Way::stand_in("/bin/sh", &["-c"], within)
}

// Read by the tests of a line that a Unix shell runs, which are for a Unix: a build for Windows has no use for it.
#[cfg(unix)]
fn exited(ended: &Ended) -> (Option<i32>, &str) {
    match ended {
        Ended::Exited { code, tail } => (*code, tail.as_str()),
        other => panic!("the line was expected to end by itself, and came to {other:?}"),
    }
}

// The runner.

#[cfg(unix)]
#[test]
fn a_line_that_ends_well_leaves_code_zero() {
    let ended = sh(AMPLE).run("exit 0");
    assert_eq!(exited(&ended).0, Some(0));
}

#[cfg(unix)]
#[test]
fn a_line_that_fails_leaves_its_code_and_what_it_said() {
    let ended = sh(AMPLE).run("echo said-out; echo said-err 1>&2; exit 3");
    let (code, tail) = exited(&ended);
    assert_eq!(code, Some(3));
    assert!(tail.contains("said-out") && tail.contains("said-err"), "both pipes are read");
}

#[cfg(unix)]
#[test]
fn only_the_end_of_what_a_line_printed_is_kept() {
    // A hundred kilobytes and more: the last words are all that a row could use, and the rest is not kept.
    let ended = sh(AMPLE).run("i=0; while [ $i -lt 3000 ]; do echo \"line number $i of a long run\"; i=$((i+1)); done; echo the-last-words");
    let (code, tail) = exited(&ended);
    assert_eq!(code, Some(0));
    assert!(tail.len() <= KEEP + 8, "kept {} bytes", tail.len());
    assert!(tail.trim_end().ends_with("the-last-words"));
}

#[test]
fn the_tail_never_holds_more_than_it_may_and_keeps_the_end() {
    let mut tail = Tail::default();
    for round in 0..500 {
        tail.push(format!("{round:0>2000}").as_bytes());
        assert!(tail.bytes.len() <= KEEP, "{} bytes after {round} pushes", tail.bytes.len());
    }
    tail.push(b"last");
    assert!(tail.text().ends_with("last"));
    assert!(tail.text().ends_with("0499last"), "what is kept is the end, in its order");
}

#[cfg(unix)]
#[test]
fn a_line_that_is_still_going_at_its_deadline_is_ended() {
    let began = Instant::now();
    let ended = sh(Duration::from_millis(300)).run("echo started; sleep 120");
    assert!(matches!(&ended, Ended::TookTooLong { tail } if tail.contains("started")), "{ended:?}");
    assert!(began.elapsed() < crate::testkit::slack_for(Duration::from_secs(30)), "the line was ended, not waited for");
}

#[cfg(unix)]
#[test]
fn what_a_line_started_goes_with_it_when_it_is_ended() {
    // The line starts a program of its own and says its number; when the deadline ends the line, that program is gone too.
    let ended = sh(Duration::from_millis(600)).run("sleep 120 & echo child:$!; wait");
    let Ended::TookTooLong { tail } = ended else { panic!("the line was to be ended at its deadline") };
    let pid: i32 = tail.split("child:").nth(1).and_then(|rest| rest.split_whitespace().next()).and_then(|number| number.parse().ok()).expect("the line said its child's number");
    let gone = || {
        // SAFETY: signal 0 only asks whether the process exists.
        let found = unsafe { libc::kill(pid, 0) };
        found != 0 && std::io::Error::last_os_error().raw_os_error() == Some(libc::ESRCH)
    };
    let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(10));
    while !gone() && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(gone(), "the program that the line started is still running");
}

#[cfg(unix)]
#[test]
fn a_line_that_reads_its_input_finds_it_closed() {
    // A line that waits for an answer must not wait for one that nobody can give: it finds the end of its input at once.
    let ended = sh(AMPLE).run("read answer; echo \"read ended with $?\"; cat; echo after-cat");
    let (code, tail) = exited(&ended);
    assert_eq!(code, Some(0));
    assert!(tail.contains("read ended with 1") && tail.contains("after-cat"), "{tail:?}");
}

#[cfg(unix)]
#[test]
fn a_line_has_no_terminal_to_ask_on() {
    // `tty` says `not a tty` and fails where the standard input is no terminal; the line is in a session of its own, with no terminal at all.
    let ended = sh(AMPLE).run("tty >/dev/null 2>&1 && exit 7; exit 0");
    assert_eq!(exited(&ended).0, Some(0));
}

#[cfg(unix)]
#[test]
fn a_shell_that_does_not_start_is_said_so() {
    let ended = Way::stand_in("/nonexistent/cursio-shell", &["-c"], AMPLE).run("exit 0");
    assert!(matches!(&ended, Ended::NotStarted { why } if why.starts_with("cannot run ")), "{ended:?}");
}

#[test]
fn nothing_is_run_but_the_line_of_the_card_as_one_argument() {
    let process = process_for(Path::new("/bin/zsh"), &["-l", "-i", "-c"], "claude update").expect("a shell that takes the line");
    assert_eq!(process.get_program(), "/bin/zsh");
    let args: Vec<_> = process.get_args().map(|arg| arg.to_string_lossy().into_owned()).collect();
    assert_eq!(args, ["-l", "-i", "-c", "claude update"]);
    // A line with more in it is still one argument for the shell to read, never words that are put together here.
    let process = process_for(Path::new("/bin/sh"), &["-c"], "a b; c").expect("a shell that takes the line");
    assert_eq!(process.get_args().count(), 2);
}

#[test]
fn no_card_asks_for_more_than_its_own_program() {
    for vendor in crate::testkit::vendors::all() {
        let Some(line) = vendor.spec().update_line else { continue };
        assert!(!line.contains("sudo"), "{}: an update never runs under sudo", vendor.spec().key);
        assert!(!line.contains([';', '&', '|', '`', '$', '>', '<', '\n']), "{}: the line is one program with its arguments", vendor.spec().key);
    }
}

#[test]
fn no_variable_of_cursio_and_none_that_an_outer_session_left_goes_on() {
    assert!(!passes("CURSIO_HOME") && !passes("CURSIO_SCRIPT") && !passes("CURSIO_PANE") && !passes("CURSIO_X"));
    assert!(!passes("CLAUDECODE"), "what a session of Claude Code leaves is not the line's");
    assert!(passes("PATH") && passes("HOME") && passes("CLAUDE_CONFIG_DIR") && passes("ANTHROPIC_API_KEY") && passes("CODEX_HOME"));
}

#[cfg(unix)]
#[test]
fn the_variables_that_do_not_pass_are_not_in_the_line_s_environment() {
    let mut process = Command::new("/bin/sh");
    process.args(["-c", "[ -z \"$CURSIO_PROBE_X\" ] && [ -z \"$CLAUDECODE\" ] && [ -n \"$PROBE_THAT_PASSES\" ] && exit 0; exit 9"]);
    process.env("CURSIO_PROBE_X", "1").env("CLAUDECODE", "1").env("PROBE_THAT_PASSES", "1");
    scrub(&mut process, ["CURSIO_PROBE_X", "CLAUDECODE", "PROBE_THAT_PASSES"].map(OsString::from));
    assert!(process.status().expect("the stand-in shell starts").success());
}

#[cfg(unix)]
#[test]
fn a_scripted_run_never_reaches_the_person_s_shell() {
    assert_eq!(login_shell(true), (PathBuf::from("/bin/sh"), vec!["-c"]));
}

// What a line came to.

fn exit_with(code: i32, tail: &str) -> Ended {
    Ended::Exited { code: Some(code), tail: tail.to_string() }
}

fn unread() -> Result<String, String> {
    panic!("the version is read again only after a line that ended well");
}

#[test]
fn a_line_that_ended_well_and_moved_the_version_is_done() {
    let came = came_to(exit_with(0, ""), Some("2.1.2"), || Ok("2.1.9".to_string()));
    assert_eq!(came, State::Done { now: "2.1.9".to_string() });
}

#[test]
fn a_row_that_did_not_know_its_version_is_never_told_that_it_did_not_take() {
    let came = came_to(exit_with(0, ""), None, || Ok("2.1.2".to_string()));
    assert_eq!(came, State::Done { now: "2.1.2".to_string() });
}

// Mended to the new fact (the OpenCode row that offered an update that could never take, again and again): a line that ended well and changed nothing is a state of its own, `Stayed`,
// for the window keeps it and does not offer that newest version again. Its words are one plain sentence of the version it is on (`still_on`, the one the Updates page says when the run is gone):
// the pin of the old words `Update failed: it is still on 2.1.2` is mended to the fact that matters, that the row names the version the agent is on.
#[test]
fn a_line_that_ended_well_and_changed_nothing_stayed_and_says_where_it_stands() {
    let came = came_to(exit_with(0, "all is up to date\n"), Some("2.1.2"), || Ok("2.1.2".to_string()));
    assert_eq!(came, State::Stayed { still: "2.1.2".to_string(), elsewhere: None });
    assert_eq!(came.sentence(), Some(still_on("2.1.2")), "the words are the page's own, so a row reads the same with the run and without it");
    assert!(came.sentence().is_some_and(|said| said.contains("2.1.2")), "and they name the version that the agent is on");
    assert!(came.is_over() && came.needs_the_person(), "the row has its Terminal, as after a failure");
    let failed = came_to(exit_with(1, "boom\n"), Some("2.1.2"), || Ok("2.1.2".to_string()));
    assert!(matches!(failed, State::Failed { .. }), "a line that failed is not one that stayed: {failed:?}");
}

#[test]
fn a_line_that_asked_and_got_no_answer_needs_the_terminal_even_when_it_ended_as_though_it_were_no() {
    let came = came_to(exit_with(0, "Replace the old version? [y/N] "), Some("2.1.2"), || Ok("2.1.2".to_string()));
    assert_eq!(came, State::NeedsTerminal(Needs::Question));
}

#[test]
fn a_version_that_cannot_be_read_after_a_good_line_is_a_failure_that_says_why() {
    let came = came_to(exit_with(0, ""), Some("2.1.2"), || Err("it did not answer".to_string()));
    assert_eq!(came, State::Failed { why: "its version could not be read: it did not answer".to_string() });
}

#[test]
fn a_failed_line_is_not_followed_by_a_reading_of_the_version() {
    let came = came_to(exit_with(1, "Error: boom\n"), Some("2.1.2"), unread);
    assert!(matches!(came, State::Failed { .. }));
}

#[test]
fn what_a_line_that_failed_needs_is_told_from_its_words() {
    let table: [(i32, &str, Needs); 9] = [
        (1, "sudo: a terminal is required to read the password; either use the -S option", Needs::Password),
        (1, "[sudo] password for me: ", Needs::Password),
        (1, "Enter passphrase for key '/home/me/.ssh/id':", Needs::Password),
        (1, "Proceed with the update? [y/N] Aborted.", Needs::Question),
        (1, "Press Enter to continue", Needs::Question),
        (243, "npm error code EACCES\nnpm error syscall rename\nnpm error Error: EACCES: permission denied, rename '/usr/local/lib/node_modules/x'", Needs::Permission),
        (1, "EPERM: operation not permitted, unlink '/usr/local/bin/x'", Needs::Permission),
        (127, "zsh:1: command not found: claude", Needs::Program),
        (127, "", Needs::Program),
    ];
    for (code, tail, needs) in table {
        assert_eq!(came_to(exit_with(code, tail), Some("1"), unread), State::NeedsTerminal(needs), "{tail:?}");
    }
}

#[test]
fn a_line_that_went_past_its_time_needs_the_terminal() {
    assert_eq!(came_to(Ended::TookTooLong { tail: "Downloading 40%".to_string() }, Some("1"), unread), State::NeedsTerminal(Needs::Time));
}

#[test]
fn a_shell_that_did_not_start_is_a_failure_in_its_own_words() {
    let came = came_to(Ended::NotStarted { why: "cannot run /bin/zsh: it is not there".to_string() }, Some("1"), unread);
    assert_eq!(came, State::Failed { why: "cannot run /bin/zsh: it is not there".to_string() });
}

#[test]
fn a_line_that_failed_and_needs_nobody_says_why_in_the_agent_s_words() {
    let came = came_to(exit_with(1, "Downloading 10%\nError: ENOSPC: no space left on device\n"), Some("1"), unread);
    assert_eq!(came, State::Failed { why: "ENOSPC: no space left on device".to_string() });
    // What the line said nothing of is told by the code it left, or by the signal.
    assert_eq!(came_to(exit_with(7, "\n  \n"), Some("1"), unread), State::Failed { why: "exited with code 7".to_string() });
    assert_eq!(came_to(Ended::Exited { code: None, tail: String::new() }, Some("1"), unread), State::Failed { why: "it was ended by a signal".to_string() });
}

#[test]
fn the_reason_is_the_last_line_that_names_a_cause_and_not_what_points_at_a_log() {
    let tail = "npm error code E404\nnpm error 404 Not Found - GET https://registry.npmjs.org/x\nnpm error A complete log of this run can be found in: /Users/me/.npm/_logs/a-debug-0.log\n";
    assert_eq!(reason_of(Some(1), tail), "404 Not Found - GET https://registry.npmjs.org/x");
    // Where no line names a cause the last that says anything is the reason.
    assert_eq!(reason_of(Some(1), "Fetching the release\nWorking on it\n"), "Working on it");
}

#[test]
fn what_a_shell_says_of_having_no_terminal_is_no_reason() {
    let tail = "bash: cannot set terminal process group (-1): Inappropriate ioctl for device\nbash: no job control in this shell\n";
    assert_eq!(reason_of(Some(1), tail), "exited with code 1");
}

#[test]
fn the_reason_is_one_line_cut_to_a_row_and_keeps_no_key() {
    let long = format!("Error: {}", "word ".repeat(60));
    let reason = reason_of(Some(1), &long);
    assert!(reason.chars().count() <= 91 && reason.ends_with('…'), "{reason}");
    assert!(!reason.contains('\n'));
    let hex = "0123456789abcdef0123456789abcdef0123456789abcdef";
    assert_eq!(reason_of(Some(1), &format!("Error: refused with {hex} from the server")), "refused with … from the server");
    assert_eq!(reason_of(Some(1), "Error: bad api_key=abc123 given"), "bad api_key=… given");
}

#[test]
fn the_marks_of_a_terminal_are_taken_out_and_a_line_written_over_is_its_end() {
    assert_eq!(plain("\u{1b}[31mError: boom\u{1b}[0m\n"), "Error: boom");
    assert_eq!(plain("\u{1b}]0;a title\u{7}ok\n"), "ok");
    assert_eq!(plain("Downloading 10%\rDownloading 100%\nok\n"), "Downloading 100%\nok");
    assert_eq!(plain("one\r\ntwo\r\n"), "one\ntwo");
    assert_eq!(plain("a\u{0}b\u{7}c"), "abc");
}

// How a row stands.

#[test]
fn a_second_press_while_it_runs_does_nothing() {
    let mut state = State::Idle;
    assert!(state.begin());
    assert!(state.is_running());
    assert!(!state.begin(), "a run is going");
    assert!(state.is_running());
}

#[test]
fn a_run_ends_in_one_state_and_a_word_that_comes_late_changes_nothing() {
    let mut state = State::Idle;
    assert!(!state.ended(State::Done { now: "2".into() }), "no run was going");
    assert_eq!(state, State::Idle);
    state.begin();
    assert!(!state.ended(State::Running) && !state.ended(State::Idle), "a run does not end in a beginning");
    assert!(state.ended(State::Done { now: "2".into() }));
    assert!(!state.ended(State::Failed { why: "late".into() }), "the run was over");
    assert_eq!(state, State::Done { now: "2".into() });
}

#[test]
fn a_row_that_failed_or_needs_the_person_can_be_run_again() {
    for over in [State::Failed { why: "x".into() }, State::Stayed { still: "2".into(), elsewhere: None }, State::NeedsTerminal(Needs::Password), State::Done { now: "3".into() }] {
        let mut state = over;
        assert!(state.begin());
        assert!(state.is_running());
    }
}

#[test]
fn only_a_failure_and_a_need_send_the_person_to_a_terminal() {
    assert!(State::Failed { why: "x".into() }.needs_the_person());
    assert!(State::Stayed { still: "2".into(), elsewhere: None }.needs_the_person());
    assert!(State::NeedsTerminal(Needs::Question).needs_the_person());
    for state in [State::Idle, State::Running, State::Done { now: "3".into() }] {
        assert!(!state.needs_the_person(), "{state:?}");
    }
}

#[test]
fn every_state_but_idle_has_its_sentence() {
    assert_eq!(State::Idle.sentence(), None);
    assert_eq!(State::Running.sentence().as_deref(), Some("Updating\u{2026}"));
    assert_eq!(State::Done { now: "2.1.333".into() }.sentence().as_deref(), Some("Updated to 2.1.333"));
    // DELETED (b5345, rule 8: a pin of a word of the window): the two lines that held the words `Update failed: it is still on 2.1.2` for a `Failed` state and said that a `Stayed` one reads the same. A
    // failure that has a reason of its own (`Failed`) says one clause now, and its reason stays in the state for the detail of the notice, which the tests of `came_to` above pin (`it is still on 2.1.2`,
    // `its version could not be read`); a `Stayed` says the version it is on (`still_on`), which `came_to` above and the row of `agent_update_in_place_tests` pin.
    assert!(State::Failed { why: "it is still on 2.1.2".into() }.sentence().is_some(), "a failure has its sentence");
    assert!(State::Stayed { still: "2.1.2".into(), elsewhere: None }.sentence().is_some(), "and so has a version that stayed");
    for needs in [Needs::Password, Needs::Question, Needs::Permission, Needs::Time, Needs::Program, Needs::Way] {
        let words = State::NeedsTerminal(needs).sentence().expect("a need has its words");
        assert!(words.starts_with("Update "), "{words}");
    }
}

// Update all.

#[test]
fn a_batch_goes_one_agent_after_the_other_in_its_order() {
    let mut batch = Batch::of(vec!["claude", "codex", "omp"]).expect("three agents make a batch");
    assert_eq!((batch.current(), batch.place()), ("claude", (1, 3)));
    assert!(!batch.is_waiting("claude") && batch.is_waiting("codex") && batch.is_waiting("omp"));
    assert_eq!(batch.next(), Some("codex"));
    assert_eq!((batch.current(), batch.place()), ("codex", (2, 3)));
    assert!(!batch.is_waiting("claude") && !batch.is_waiting("codex") && batch.is_waiting("omp"));
    assert_eq!(batch.next(), Some("omp"));
    assert_eq!(batch.place(), (3, 3));
    assert_eq!(batch.next(), None, "the last agent was the end");
}

#[test]
fn no_agents_make_no_batch_and_one_makes_a_batch_of_one() {
    assert_eq!(Batch::of(Vec::new()), None);
    let mut batch = Batch::of(vec!["claude"]).expect("one agent");
    assert_eq!(batch.place(), (1, 1));
    assert_eq!(batch.next(), None);
}

#[cfg(unix)]
#[test]
fn the_way_a_test_has_by_default_reaches_no_program_of_the_machine() {
    // The agents of the person's machine are on its PATH, and the system's way of a test has none: no test can start one, whatever line the card gives.
    let way = Way::system();
    for line in ["claude update", "codex update", "omp update", "opencode upgrade"] {
        let ended = way.run(line);
        assert!(matches!(&ended, Ended::Exited { code: Some(127), .. }), "`{line}` must not be found by a test's way, and came to {ended:?}");
    }
    assert_eq!(update(&way, "claude update", Some("1"), unread), State::NeedsTerminal(Needs::Program));
}

// A copy that Homebrew put on the computer is not given the card's npm line.

#[test]
fn only_an_npm_install_line_is_told_from_the_agents_own_update() {
    assert!(is_npm_line("npm install -g @google/gemini-cli") && is_npm_line("  npm install -g @deepseek-ai/dsh"));
    assert!(!is_npm_line("claude update") && !is_npm_line("brew upgrade gemini-cli") && !is_npm_line("npm view @google/gemini-cli version"));
    for vendor in crate::testkit::vendors::all() {
        let Some(line) = vendor.spec().update_line else { continue };
        assert_eq!(is_npm_line(line), line.starts_with("npm "), "{}: only a line of npm is held back for a copy of brew's", vendor.spec().key);
    }
}

/// The places of a throw-away computer: a Cellar with a program, an npm folder with one, a folder `bin` that links the one of the Cellar (as brew does), and a folder of stand-ins first on the PATH.
#[cfg(unix)]
struct Places {
    _scratch: crate::testkit::scratch::Scratch,
    root: PathBuf,
}

#[cfg(unix)]
impl Places {
    fn new(name: &str) -> Places {
        use std::os::unix::fs::{PermissionsExt, symlink};
        let scratch = crate::testkit::scratch::Scratch::new(name);
        let root = scratch.create().to_path_buf();
        let (cellar, npm) = (root.join("Cellar/gemini-cli/0.72.1/bin"), root.join("nvm/node/lib/node_modules/@google/gemini-cli/bin"));
        for dir in [cellar.clone(), npm.clone(), root.join("bin"), root.join("standins")] {
            std::fs::create_dir_all(dir).expect("a folder of the throw-away computer");
        }
        std::fs::write(cellar.join("gemini"), "#!/bin/sh\n").expect("a program of the Cellar");
        std::fs::write(npm.join("gemini"), "#!/bin/sh\n").expect("a program of npm");
        symlink(cellar.join("gemini"), root.join("bin/gemini")).expect("brew's link");
        // The stand-ins leave a mark when they are run: `npm` and an agent's own `agent-update`.
        for name in ["npm", "agent-update"] {
            let program = root.join("standins").join(name);
            std::fs::write(&program, format!("#!/bin/sh\ntouch \"{}/ran-{name}\"\n", root.display())).expect("a stand-in");
            std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).expect("made to run");
        }
        Places { _scratch: scratch, root }
    }

    fn way(&self) -> Way {
        sh(AMPLE).with_path(&self.root.join("standins"))
    }

    fn ran(&self, name: &str) -> bool {
        self.root.join(format!("ran-{name}")).exists()
    }
}

#[cfg(unix)]
#[test]
fn a_program_is_from_brew_when_its_place_with_every_link_followed_is_in_a_cellar() {
    let places = Places::new("brewed-place");
    assert!(is_from_brew(&places.root.join("bin/gemini")), "the link in `bin` leads into the Cellar");
    assert!(is_from_brew(&places.root.join("Cellar/gemini-cli/0.72.1/bin/gemini")));
    assert!(!is_from_brew(&places.root.join("nvm/node/lib/node_modules/@google/gemini-cli/bin/gemini")), "a copy that npm put somewhere is not one of brew's");
    assert!(!is_from_brew(&places.root.join("bin/not-there")), "a program that cannot be looked at is not taken for one");
}

#[cfg(unix)]
#[test]
fn an_npm_line_is_not_run_for_a_copy_that_came_with_brew_and_the_row_names_the_line_that_updates_it() {
    let places = Places::new("brewed-update");
    let line = "npm install -g @google/gemini-cli";
    let install = crate::vendors::VendorId::Gemini.spec().install;
    let came = update_of(&places.way(), line, Some(&places.root.join("bin/gemini")), install, Some("0.72.1"), || panic!("no version is read after a line that was not run"));
    let State::Failed { why } = came else { panic!("a copy of brew's is no update by npm: {came:?}") };
    assert!(why.contains("brew upgrade gemini-cli"), "the card's own brew way gives the line that updates it: {why}");
    assert!(!places.ran("npm"), "nothing was run: a second copy under npm is what the row would have come to");
}

#[cfg(unix)]
#[test]
fn an_npm_line_is_run_for_any_other_copy_and_a_line_that_is_not_npm_is_run_for_every_copy() {
    let places = Places::new("npm-update");
    let line = "npm install -g @google/gemini-cli";
    let install = crate::vendors::VendorId::Gemini.spec().install;
    // A copy that npm put there, and a program that the shell does not find: the line runs and the version read again says what it came to.
    for program in [Some(places.root.join("nvm/node/lib/node_modules/@google/gemini-cli/bin/gemini")), None] {
        let came = update_of(&places.way(), line, program.as_deref(), install, Some("0.72.1"), || Ok("0.73.0".to_string()));
        assert_eq!(came, State::Done { now: "0.73.0".to_string() }, "{program:?}");
        assert!(places.ran("npm"), "{program:?}: the line ran");
        std::fs::remove_file(places.root.join("ran-npm")).expect("the mark of the run");
    }
    // The agent's own update changes the copy that runs, whichever way it came: it is never held back.
    let came = update_of(&places.way(), "agent-update", Some(&places.root.join("bin/gemini")), install, Some("0.72.1"), || Ok("0.73.0".to_string()));
    assert_eq!(came, State::Done { now: "0.73.0".to_string() });
    assert!(places.ran("agent-update") && !places.ran("npm"));
}

#[test]
fn the_row_of_a_brewed_copy_names_the_line_of_the_cards_own_brew_way_and_says_brew_where_the_way_is_not_that_line() {
    assert!(brewed_words("brew install gemini-cli").contains("brew upgrade gemini-cli"));
    assert!(brewed_words("brew install --cask some-cli").contains("brew upgrade --cask some-cli"));
    let said = brewed_words("some other way of brew's");
    assert!(said.contains("brew") && !said.contains("upgrade"), "no line is made up where the card's way is not `brew install NAME`: {said}");
}

#[cfg(unix)]
#[test]
fn a_card_with_no_way_of_its_own_with_brew_keeps_its_npm_line_for_a_copy_in_a_cellar() {
    let places = Places::new("no-brew-way");
    // dsh's card has an npm line and no way with brew, and the dsh of Homebrew is another program: its line is run as it was.
    let came = update_of(&places.way(), "npm install -g @deepseek-ai/dsh", Some(&places.root.join("bin/gemini")), &[], Some("0.1.5"), || Ok("0.2.0".to_string()));
    assert_eq!(came, State::Done { now: "0.2.0".to_string() });
    assert!(places.ran("npm"), "the line ran: nothing can be said of how to update a program of that name from Homebrew");
}
