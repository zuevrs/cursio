//! `cursio run` (build137, t2): what the marks find on a pane's screen, what a run says for a command that ends, writes a lot, is cut by its
//! time or is given a hostile word, and that the line typed into the pane is read by the cap on helpers as the command's own line would be.
//!
//! There is no terminal here: the stand-in of the session server runs the line that `run` types into a pane's shell by `sh`, with the
//! output on a pipe, and shows what a pane would show of it (the echo of the typed line first, rows of 110 columns, no space at the end of a
//! row). The programs are `sh -c` scripts and `printf`, never an agent.

use super::*;
#[cfg(unix)]
use std::io::Read as _;
#[cfg(unix)]
use std::os::unix::process::CommandExt as _;
#[cfg(unix)]
use std::process::Child;
#[cfg(unix)]
use std::process::{Command, Stdio};
#[cfg(unix)]
use std::sync::{Arc, Mutex};

/// The width of a pane that no window has looked at (`server::UNSEEN_SIZE`).
const COLUMNS: usize = 110;

/// One pane of the stand-in: the program that the typed line made, what it has written, and whether it has ended.
#[cfg(unix)]
struct StandPane {
    child: Child,
    written: Arc<Mutex<Vec<u8>>>,
    typed: String,
    ended_at: Option<Instant>,
    closed: bool,
}

/// The session server as far as `run` asks of it. `lag` is how long after a program ends the last rows it wrote stay off the screen, as they
/// do while the pane's terminal is still taking in what a program wrote just before it ended.
#[derive(Default)]
#[cfg(unix)]
struct StandIn {
    panes: Vec<StandPane>,
    lag: Duration,
}

/// The rows of a pane as `snapshot::text` gives them: wrapped at `COLUMNS`, with no space at the end of a row, nothing after the last row
/// that has anything in it, and a newline after each.
fn screen_of(text: &str) -> String {
    let mut rows: Vec<String> = Vec::new();
    for line in text.replace('\r', "").split('\n') {
        let chars: Vec<char> = line.chars().collect();
        if chars.is_empty() {
            rows.push(String::new());
        }
        for piece in chars.chunks(COLUMNS) {
            rows.push(piece.iter().collect::<String>().trim_end().to_string());
        }
    }
    while rows.last().is_some_and(String::is_empty) {
        rows.pop();
    }
    rows.iter().map(|row| format!("{row}\n")).collect()
}

#[cfg(unix)]
impl StandIn {
    fn pane(&mut self, pane: u32) -> Result<&mut StandPane, String> {
        self.panes.get_mut(pane as usize).filter(|pane| !pane.closed).ok_or_else(|| format!("pane {pane} is gone"))
    }
}

#[cfg(unix)]
impl Panes for StandIn {
    fn launch(&mut self, launch: Launch) -> Result<u32, String> {
        let typed = launch.input.ok_or("nothing was typed")?;
        // The login shell reads the typed line: a line of `exec sh -c '...'` is the program, and its errors go where its output goes.
        let mut child = Command::new("sh")
            .arg("-c")
            .arg(format!("{} 2>&1", typed.trim_end_matches('\r')))
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            // A pane's program has the pane's terminal for a session of its own, and closing the pane ends all that it started.
            .process_group(0)
            .spawn()
            .map_err(|error| error.to_string())?;
        let written = Arc::new(Mutex::new(Vec::new()));
        let mut stdout = child.stdout.take().ok_or("no output")?;
        let into = written.clone();
        std::thread::spawn(move || {
            let mut chunk = [0u8; 8192];
            while let Ok(taken) = stdout.read(&mut chunk) {
                if taken == 0 {
                    break;
                }
                into.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).extend_from_slice(&chunk[..taken]);
            }
        });
        self.panes.push(StandPane { child, written, typed, ended_at: None, closed: false });
        Ok(self.panes.len() as u32 - 1)
    }

    fn wait_for_end(&mut self, pane: u32, within: Option<Duration>) -> Result<Option<i32>, String> {
        let started = Instant::now();
        let pane = self.pane(pane)?;
        loop {
            if let Some(status) = pane.child.try_wait().map_err(|error| error.to_string())? {
                pane.ended_at.get_or_insert_with(Instant::now);
                return Ok(Some(status.code().unwrap_or(-1)));
            }
            if within.is_some_and(|limit| started.elapsed() >= limit) {
                return Ok(None);
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    fn text(&mut self, pane: u32, rows: usize) -> Result<String, String> {
        let lag = self.lag;
        let pane = self.pane(pane)?;
        let written = String::from_utf8_lossy(&pane.written.lock().unwrap_or_else(|poisoned| poisoned.into_inner())).into_owned();
        // What the shell showed before the script took its place: a prompt and the typed line, which the shell echoes.
        let mut shown = format!("% {}\n{written}", pane.typed.trim_end_matches('\r'));
        if pane.ended_at.is_some_and(|at| at.elapsed() < lag)
            && let Some(at) = shown.rfind("<<cursio-end:")
        {
            shown.truncate(at);
        }
        let screen = screen_of(&shown);
        let all: Vec<&str> = screen.lines().collect();
        let from = all.len().saturating_sub(rows);
        Ok(all[from..].iter().map(|row| format!("{row}\n")).collect())
    }

    fn close(&mut self, pane: u32) {
        if let Ok(pane) = self.pane(pane) {
            let _ = crate::os_process::kill_hard_group(pane.child.id() as i32);
            let _ = pane.child.wait();
            pane.closed = true;
        }
    }
}

/// The marks that every run of these tests has.
fn marks() -> Marks {
    Marks::new("c0ffee1")
}

/// Runs `words` as `cursio run -- WORDS` would, against `stand`, and says what it came to.
#[cfg(unix)]
fn ran_in(stand: &mut StandIn, words: &[&str], timeout: Option<Duration>) -> Ran {
    let words: Vec<String> = words.iter().map(|word| word.to_string()).collect();
    let marks = marks();
    let launch = Launch { input: Some(typed_for(&crate::agents::command_line(&words), &marks)), ..Launch::default() };
    let pane = stand.launch(launch).expect("the pane starts");
    finish(stand, pane, &marks, timeout).expect("the run ends")
}

#[cfg(unix)]
fn ran(words: &[&str]) -> Ran {
    ran_in(&mut StandIn::default(), words, Some(Duration::from_secs(30)))
}

// ---- what the marks find -----------------------------------------------------------------------------------------------------------------

/// The text of a pane that ran a command, as the marks leave it: a prompt, the echo of the typed line, the first mark, what was written, a
/// newline of the script's own, and the second mark with the code.
fn pane_text(written: &str, code: i32) -> String {
    let marks = marks();
    format!("% exec sh -c '...'\n{}\n{written}\n{} {code}\n", marks.begin, marks.end)
}

#[test]
fn what_stands_between_the_marks_is_what_the_command_wrote() {
    let found = extract(&pane_text("one\ntwo\n", 0), &marks());
    assert_eq!(found, Found { output: "one\ntwo\n".into(), truncated: false, code: Some(0) });
    // No newline at the end of what was written: none is made up.
    assert_eq!(extract(&pane_text("one", 3), &marks()), Found { output: "one".into(), truncated: false, code: Some(3) });
    // Nothing was written.
    assert_eq!(extract(&pane_text("", 0), &marks()), Found { output: String::new(), truncated: false, code: Some(0) });
}

#[test]
fn the_echo_of_the_typed_line_holds_neither_mark() {
    let marks = marks();
    let typed = typed_for("echo one; echo two", &marks);
    assert!(!typed.contains(marks.begin.as_str()), "the first mark is typed in two pieces: {typed}");
    assert!(!typed.contains(marks.end.as_str()), "the second mark is typed in two pieces: {typed}");
    // The echo is on the screen before the marks, and it is not taken for what the command wrote.
    let screen = format!("% {}\n{}\none\ntwo\n\n{} 0\n", typed.trim_end(), marks.begin, marks.end);
    assert_eq!(extract(&screen, &marks).output, "one\ntwo\n");
}

#[test]
fn a_command_that_has_not_ended_gives_what_it_has_written() {
    let marks = marks();
    let text = format!("% exec sh -c '...'\n{}\nfirst\nsecond\n", marks.begin);
    let found = extract(&text, &marks);
    assert_eq!(found, Found { output: "first\nsecond\n".into(), truncated: false, code: None });
}

#[test]
fn a_shell_that_has_not_got_to_the_script_has_written_nothing() {
    let found = extract("% exec sh -c '...'\n", &marks());
    assert_eq!(found, Found { output: String::new(), truncated: false, code: None });
}

#[test]
fn a_pane_that_let_go_of_the_first_mark_says_so() {
    let marks = marks();
    // The second mark is there and the first is not: the start is left out.
    let ended = format!("row 9998\nrow 9999\n\n{} 0\n", marks.end);
    assert_eq!(extract(&ended, &marks), Found { output: "row 9998\nrow 9999\n".into(), truncated: true, code: Some(0) });
    // A flood that is still going and has pushed the first mark out, and no second one yet: what is on the screen is the end of it.
    let flood: String = (0..GREETING_ROWS + 10).map(|n| format!("row {n}\n")).collect();
    let found = extract(&flood, &marks);
    assert!(found.truncated && found.code.is_none() && found.output == flood);
}

#[test]
fn what_the_second_mark_holds_that_is_no_number_gives_no_code() {
    let marks = marks();
    let text = format!("{}\nx\n\n{} not-a-number\n", marks.begin, marks.end);
    assert_eq!(extract(&text, &marks).code, None);
    assert_eq!(extract(&text, &marks).output, "x\n");
}

#[test]
fn the_output_is_the_last_64_kb_cut_at_a_whole_cluster() {
    let marks = marks();
    // A family of emoji is one cluster of 25 bytes: it stands over the place of the cut, and none of it is left half.
    let family = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}\u{200D}\u{1F466}";
    let body = format!("{}{}", family.repeat(MOST_OUTPUT / family.len() + 3), "end\n");
    let found = extract(&format!("{}\n{body}\n{} 0\n", marks.begin, marks.end), &marks);
    assert!(found.truncated);
    assert!(found.output.len() <= MOST_OUTPUT, "{} bytes", found.output.len());
    assert!(found.output.ends_with("end\n"));
    assert!(found.output.starts_with(family), "the cut is at the edge of a cluster, not inside one");
}

#[test]
fn the_json_has_four_keys_in_the_order_of_the_words() {
    let ran = Ran { exit: 7, output: "x\n".into(), truncated: false, timed_out: false };
    assert_eq!(ran.json().to_string(), r#"{"exit":7,"output":"x\n","truncated":false,"timed_out":false}"#);
    let cut = Ran { exit: 124, output: String::new(), truncated: true, timed_out: true };
    assert_eq!(cut.json().to_string(), r#"{"exit":124,"output":"","truncated":true,"timed_out":true}"#);
}

#[test]
fn the_json_is_held_to_its_shape_file_whatever_the_run() {
    let shape: Value = serde_json::from_str(include_str!("../cli_contract_tests/shapes/run.json")).expect("shapes/run.json");
    let runs = [
        Ran { exit: 0, output: String::new(), truncated: false, timed_out: false },
        Ran { exit: 7, output: "a\nb".into(), truncated: true, timed_out: false },
        Ran { exit: EXIT_TIMEOUT, output: "late".into(), truncated: false, timed_out: true },
    ];
    for ran in runs {
        let faults = crate::cli_contract_tests::shapes_tests::conforms(&shape, &ran.json());
        assert!(faults.is_empty(), "cursio run --json against shapes/run.json: {faults:#?}");
    }
}

#[test]
fn two_runs_do_not_share_their_marks() {
    assert_ne!(nonce(), nonce());
}

// ---- a run against the stand-in -----------------------------------------------------------------------------------------------------------

#[cfg(unix)]
#[test]
fn a_command_that_ends_with_0_gives_what_it_wrote() {
    let ran = ran(&["sh", "-c", "echo hello; echo there"]);
    assert_eq!(ran, Ran { exit: 0, output: "hello\nthere\n".into(), truncated: false, timed_out: false });
}

#[cfg(unix)]
#[test]
fn a_command_that_ends_with_7_gives_7_and_what_it_wrote() {
    let ran = ran(&["sh", "-c", "echo failing; echo and more >&2; exit 7"]);
    assert_eq!(ran, Ran { exit: 7, output: "failing\nand more\n".into(), truncated: false, timed_out: false });
}

#[cfg(unix)]
#[test]
fn a_command_that_wrote_nothing_gives_nothing() {
    assert_eq!(ran(&["true"]), Ran { exit: 0, output: String::new(), truncated: false, timed_out: false });
    assert_eq!(ran(&["false"]).exit, 1);
}

#[cfg(unix)]
#[test]
fn what_a_command_wrote_without_a_newline_is_given_as_it_is() {
    assert_eq!(ran(&["printf", "abc"]).output, "abc");
    assert_eq!(ran(&["printf", "abc\\n"]).output, "abc\n");
}

#[cfg(unix)]
#[test]
fn a_command_that_wrote_200_kb_gives_the_last_64_and_says_it_cut() {
    // 20,000 rows of 10 bytes: 200,000 bytes. The stand-in keeps all of it, as a pane that keeps 100,000 rows would.
    let ran = ran(&["sh", "-c", "i=0; while [ $i -lt 20000 ]; do printf '%09d\\n' $i; i=$((i+1)); done"]);
    assert_eq!(ran.exit, 0);
    assert!(ran.truncated);
    assert!(!ran.timed_out);
    assert!(ran.output.len() <= MOST_OUTPUT && ran.output.len() > MOST_OUTPUT - 20, "{} bytes", ran.output.len());
    assert!(ran.output.ends_with("000019999\n"), "it is the end of the output that is kept");
    // The rows that are kept are the last rows, one after another.
    let numbers: Vec<u32> = ran.output.lines().skip(1).map(|row| row.parse().expect("a row of digits")).collect();
    assert!(numbers.windows(2).all(|pair| pair[1] == pair[0] + 1));
}

#[cfg(unix)]
#[test]
fn a_command_that_never_ends_is_cut_by_the_time_given_and_its_pane_is_closed() {
    let mut stand = StandIn::default();
    let started = Instant::now();
    let ran = ran_in(&mut stand, &["sh", "-c", "echo started; while :; do sleep 1; done"], Some(Duration::from_millis(600)));
    assert_eq!(ran.exit, EXIT_TIMEOUT);
    assert!(ran.timed_out);
    assert_eq!(ran.output, "started\n", "what it had written so far is given");
    assert!(started.elapsed() < crate::testkit::slack_for(Duration::from_secs(20)), "it was not waited for");
    let pane = &mut stand.panes[0];
    assert!(pane.closed, "the pane is closed after a timeout");
    assert!(pane.child.try_wait().expect("the program can be asked").is_some(), "and the program in it is gone");
}

// Stays on Unix: the hostile word is one of `sh` (`$HOME`, backticks); the words of `cmd` and PowerShell are in `run_verb_cmd_tests.rs` and `run_verb_powershell_tests.rs`.
#[cfg(unix)]
#[test]
fn a_word_with_a_space_and_a_quote_reaches_the_command_as_it_was_given() {
    let hostile = "it's a \"test\" with $HOME, `date`, $(date), a; semicolon && more | pipes > files and a \\ backslash";
    assert_eq!(ran(&["printf", "%s|", hostile]).output, format!("{hostile}|"));
    // A line that is one word is a command line, as `agent start` takes it.
    assert_eq!(ran(&["echo one; echo two"]).output, "one\ntwo\n");
    // A word of no letters, an empty word and one that begins with a dash are words of the command and no option of ours.
    assert_eq!(ran(&["printf", "[%s][%s]", "", "-n"]).output, "[][-n]");
}

#[cfg(unix)]
#[test]
fn a_command_may_end_the_line_it_runs_with_exit() {
    // `exit 3` in the line ends the line, and the script goes on to say that it did.
    let ran = ran(&["exit 3"]);
    assert_eq!(ran.exit, 3);
    assert!(!ran.timed_out);
}

// Stays on Unix: an unclosed quote is a line that `sh` cannot parse; `cmd` has no such line (a `'` is a letter to it).
#[cfg(unix)]
#[test]
fn a_line_that_does_not_parse_says_so_and_does_not_end_with_0() {
    let ran = ran(&["echo 'unclosed"]);
    assert_ne!(ran.exit, 0, "{ran:?}");
    assert!(!ran.timed_out);
    assert!(!ran.output.is_empty(), "the shell's own words are what the command wrote");
}

#[cfg(unix)]
#[test]
fn the_end_of_what_a_program_wrote_that_comes_a_moment_after_it_ended_is_waited_for() {
    let mut stand = StandIn { lag: Duration::from_millis(400), ..StandIn::default() };
    let ran = ran_in(&mut stand, &["sh", "-c", "echo late; exit 4"], Some(Duration::from_secs(30)));
    assert_eq!(ran, Ran { exit: 4, output: "late\n".into(), truncated: false, timed_out: false });
}

#[cfg(unix)]
#[test]
fn a_long_line_comes_back_as_the_rows_the_pane_showed() {
    // A pane shows a line of 250 letters as three rows, and a read gives the rows: the verb's words say that what comes back is what the
    // pane showed. The wrap here is the stand-in's, which follows `snapshot::text`.
    let ran = ran(&["sh", "-c", "printf 'x%.0s' $(seq 1 250); echo"]);
    let rows: Vec<usize> = ran.output.lines().map(str::len).collect();
    assert_eq!(rows, vec![COLUMNS, COLUMNS, 30]);
}

#[cfg(unix)]
#[test]
fn a_pane_that_is_gone_is_an_error_and_not_a_run() {
    let mut stand = StandIn::default();
    assert!(finish(&mut stand, 9, &marks(), None).is_err());
}

// ---- a run against the stand-in, on Windows -------------------------------------------------------------------------------------------------

/// The same runs against `cmd`: the stand-in of the session server runs the line that `run` types into a pane of `cmd` by the real `cmd` (`/d /s /c`, as `cmd_pane` of
/// `run_verb_cmd_tests.rs` does) with the output and the errors on one pipe, and shows what a pane would show of it (the prompt and the echo of the typed line first, rows
/// of 110 columns, no space at the end of a row). The programs are lines of `cmd` and a copy of `ping` with a long count, never an agent.
#[cfg(windows)]
mod on_cmd {
    use super::*;
    use std::sync::{Arc, Mutex};

    /// One pane of the stand-in: the `cmd` that the typed line made, what it has written, and whether it has ended.
    struct CmdPane {
        child: std::process::Child,
        written: Arc<Mutex<Vec<u8>>>,
        typed: String,
        ended_at: Option<Instant>,
        closed: bool,
    }

    /// The session server as far as `run` asks of it. `lag` is how long after a program ends the last rows it wrote stay off the screen.
    #[derive(Default)]
    struct CmdStandIn {
        panes: Vec<CmdPane>,
        lag: Duration,
    }

    impl CmdStandIn {
        fn pane(&mut self, pane: u32) -> Result<&mut CmdPane, String> {
            self.panes.get_mut(pane as usize).filter(|pane| !pane.closed).ok_or_else(|| format!("pane {pane} is gone"))
        }
    }

    impl Panes for CmdStandIn {
        fn launch(&mut self, launch: Launch) -> Result<u32, String> {
            use std::io::Read as _;
            use std::os::windows::process::CommandExt as _;
            let typed = launch.input.ok_or("nothing was typed")?;
            let (mut reader, writer) = std::io::pipe().map_err(|error| error.to_string())?;
            let mut command = crate::os_exec::command(crate::os_shell::cmd_program());
            command
                .args(["/d", "/s", "/c"])
                .raw_arg(format!("\"{}\"", typed.trim_end_matches('\r')))
                .stdin(std::process::Stdio::null())
                .stdout(writer.try_clone().map_err(|error| error.to_string())?)
                .stderr(writer);
            // A pane's program has the pane's terminal for a group of its own, and closing the pane ends all that it started.
            crate::os_process::lead_session(&mut command);
            let child = command.spawn().map_err(|error| error.to_string())?;
            // The command holds the writing ends of the pipe until it is dropped: the reading ends when all that was started has gone and they are all closed.
            drop(command);
            let written = Arc::new(Mutex::new(Vec::new()));
            let into = written.clone();
            std::thread::spawn(move || {
                let mut chunk = [0u8; 8192];
                while let Ok(taken) = reader.read(&mut chunk) {
                    if taken == 0 {
                        break;
                    }
                    into.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).extend_from_slice(&chunk[..taken]);
                }
            });
            self.panes.push(CmdPane { child, written, typed, ended_at: None, closed: false });
            Ok(self.panes.len() as u32 - 1)
        }

        fn wait_for_end(&mut self, pane: u32, within: Option<Duration>) -> Result<Option<i32>, String> {
            let started = Instant::now();
            let pane = self.pane(pane)?;
            loop {
                if let Some(status) = pane.child.try_wait().map_err(|error| error.to_string())? {
                    pane.ended_at.get_or_insert_with(Instant::now);
                    return Ok(Some(status.code().unwrap_or(-1)));
                }
                if within.is_some_and(|limit| started.elapsed() >= limit) {
                    return Ok(None);
                }
                std::thread::sleep(Duration::from_millis(10));
            }
        }

        fn text(&mut self, pane: u32, rows: usize) -> Result<String, String> {
            let lag = self.lag;
            let pane = self.pane(pane)?;
            let written = String::from_utf8_lossy(&pane.written.lock().unwrap_or_else(|poisoned| poisoned.into_inner())).into_owned();
            // What the console showed before the line took its place: the prompt and the typed line, which it echoes.
            let mut shown = format!("C:\\work>{}\n{written}", pane.typed.trim_end_matches('\r'));
            if pane.ended_at.is_some_and(|at| at.elapsed() < lag)
                && let Some(at) = shown.rfind("<<cursio-end:")
            {
                shown.truncate(at);
            }
            let screen = screen_of(&shown);
            let all: Vec<&str> = screen.lines().collect();
            let from = all.len().saturating_sub(rows);
            Ok(all[from..].iter().map(|row| format!("{row}\n")).collect())
        }

        fn close(&mut self, pane: u32) {
            if let Ok(pane) = self.pane(pane) {
                let _ = crate::os_process::kill_hard_group(pane.child.id() as crate::os_process::Pid);
                let _ = pane.child.wait();
                pane.closed = true;
            }
        }
    }

    /// Runs `words` as `cursio run -- WORDS` would in a pane of `cmd`, against `stand`, and says what it came to.
    fn ran_in(stand: &mut CmdStandIn, words: &[&str], timeout: Option<Duration>) -> Ran {
        let words: Vec<String> = words.iter().map(|word| word.to_string()).collect();
        let marks = marks();
        let typed = typed_for_cmd(&cmd_command_line(&words), &marks).expect("a line that can be typed");
        let pane = stand.launch(Launch { input: Some(typed), ..Launch::default() }).expect("the pane starts");
        finish(stand, pane, &marks, timeout).expect("the run ends")
    }

    /// A run that is given two minutes: what the tests run ends in moments on a quiet machine, and a machine that is held still by a scanner and by other builds takes a minute for a loop of `cmd`.
    fn ran(words: &[&str]) -> Ran {
        ran_in(&mut CmdStandIn::default(), words, Some(Duration::from_secs(120)))
    }

    #[test]
    fn a_command_that_ends_with_0_gives_what_it_wrote_in_a_pane_of_cmd() {
        let ran = ran(&["echo hello & echo there"]);
        assert_eq!(ran, Ran { exit: 0, output: "hello\nthere\n".into(), truncated: false, timed_out: false });
    }

    #[test]
    fn a_command_that_ends_with_7_gives_7_and_what_it_wrote_in_a_pane_of_cmd() {
        let ran = ran(&["cmd", "/c", "echo failing & echo and more 1>&2 & exit 7"]);
        assert_eq!(ran, Ran { exit: 7, output: "failing\nand more\n".into(), truncated: false, timed_out: false });
    }

    #[test]
    fn a_command_that_wrote_nothing_gives_nothing_in_a_pane_of_cmd() {
        assert_eq!(ran(&["cmd", "/c", "rem"]), Ran { exit: 0, output: String::new(), truncated: false, timed_out: false });
        assert_eq!(ran(&["cmd", "/c", "exit 1"]).exit, 1);
    }

    #[test]
    fn what_a_command_wrote_without_a_newline_is_given_as_it_is_in_a_pane_of_cmd() {
        assert_eq!(ran(&["cmd", "/c", "<nul set /p =abc"]).output, "abc");
        assert_eq!(ran(&["cmd", "/c", "echo abc"]).output, "abc\n");
    }

    #[test]
    fn a_command_that_wrote_more_than_64_kb_gives_the_last_64_and_says_it_cut_in_a_pane_of_cmd() {
        // The numbers from 1 to 20,000, a row each: more than 64 KB. The stand-in keeps all of it, as a pane that keeps 100,000 rows would.
        let ran = ran(&["(for /L %i in (1,1,20000) do @echo %i)"]);
        assert_eq!(ran.exit, 0);
        assert!(ran.truncated);
        assert!(!ran.timed_out);
        assert!(ran.output.len() <= MOST_OUTPUT && ran.output.len() > MOST_OUTPUT - 20, "{} bytes", ran.output.len());
        assert!(ran.output.ends_with("\n20000\n"), "it is the end of the output that is kept");
        // The rows that are kept are the last rows, one after another (the first may be a part of a row).
        let numbers: Vec<u32> = ran.output.lines().skip(1).map(|row| row.parse().expect("a row of digits")).collect();
        assert!(numbers.windows(2).all(|pair| pair[1] == pair[0] + 1));
    }

    #[test]
    fn a_command_that_never_ends_is_cut_by_the_time_given_and_its_pane_is_closed_in_a_pane_of_cmd() {
        let scratch = crate::testkit::scratch::Scratch::new("run-never-ends");
        let sleeper = crate::testkit::stage_windows::copy_of_system_program(scratch.create(), "sleeper.exe", "PING.EXE");
        let line = format!("echo started & \"{}\" -n 60 127.0.0.1 > nul", sleeper.display());
        let mut stand = CmdStandIn::default();
        let started = Instant::now();
        // A `cmd` that a busy machine held back for the whole time it was given has written nothing when it is cut: that run says nothing of what is written before a cut, and it is run again.
        let mut ran = ran_in(&mut stand, &[line.as_str()], Some(crate::testkit::slack_for(Duration::from_secs(3))));
        for _round in 1..=2 {
            if !ran.output.is_empty() {
                break;
            }
            ran = ran_in(&mut stand, &[line.as_str()], Some(crate::testkit::slack_for(Duration::from_secs(3))));
        }
        assert_eq!(ran.exit, EXIT_TIMEOUT);
        assert!(ran.timed_out);
        assert_eq!(ran.output, "started\n", "what it had written so far is given");
        assert!(started.elapsed() < crate::testkit::slack_below(Duration::from_secs(25), Duration::from_secs(59)), "it was not waited for");
        let pane = stand.panes.last_mut().expect("the run began a pane");
        assert!(pane.closed, "the pane is closed after a timeout");
        assert!(pane.child.try_wait().expect("the program can be asked").is_some(), "and the program in it is gone");
        // What it started goes with it: the system does not let a file be written while a program runs from it, and that is how a program that is gone is told.
        let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(3));
        while crate::testkit::stage_windows::runs(&sleeper) && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(!crate::testkit::stage_windows::runs(&sleeper), "what the pane's program started is still running");
    }

    #[test]
    fn a_command_may_end_the_line_it_runs_with_exit_in_a_pane_of_cmd() {
        // `exit 3` in the line ends `cmd` there: the marks that follow it are never written, and the run says the code all the same, after the grace.
        let ran = ran(&["exit 3"]);
        assert_eq!(ran.exit, 3);
        assert!(!ran.timed_out);
    }

    #[test]
    fn the_end_of_what_a_program_wrote_that_comes_a_moment_after_it_ended_is_waited_for_in_a_pane_of_cmd() {
        let mut stand = CmdStandIn { lag: Duration::from_millis(400), ..CmdStandIn::default() };
        let ran = ran_in(&mut stand, &["cmd", "/c", "echo late & exit 4"], Some(Duration::from_secs(30)));
        assert_eq!(ran, Ran { exit: 4, output: "late\n".into(), truncated: false, timed_out: false });
    }

    #[test]
    fn a_long_line_comes_back_as_the_rows_the_pane_showed_in_a_pane_of_cmd() {
        // A pane shows a line of 250 letters as three rows, and a read gives the rows: the verb's words say that what comes back is what the pane showed.
        let ran = ran(&["(for /L %i in (1,1,250) do @<nul set /p =x)"]);
        let rows: Vec<usize> = ran.output.lines().map(str::len).collect();
        assert_eq!(rows, vec![COLUMNS, COLUMNS, 30]);
    }

    #[test]
    fn a_pane_that_is_gone_is_an_error_and_not_a_run_in_a_pane_of_cmd() {
        let mut stand = CmdStandIn::default();
        assert!(finish(&mut stand, 9, &marks(), None).is_err());
    }
}

// ---- the line that is typed ----------------------------------------------------------------------------------------------------------------

#[test]
fn the_cap_on_helpers_reads_the_command_through_what_is_typed() {
    let typed = |line: &str| typed_for(line, &marks());
    // The power of a start is read from the words of the line, also where the line is inside a script: a helper that asks for full access
    // asks for it through `cursio run` as it does through `spawn --run`.
    for line in ["claude --dangerously-skip-permissions", "codex --full-auto", "cd src && claude --dangerously-skip-permissions"] {
        assert_eq!(power::asked_by_all([typed(line).as_str()]), power::asked_by_all([line]), "{line}");
        assert_ne!(power::asked_by_all([line]), power::asked_by_all(["ls"]), "{line} asks for something");
    }
    for line in ["ls -l", "cargo test", "claude", "echo '--dangerously-skip-permissions'"] {
        assert_eq!(power::asked_by_all([typed(line).as_str()]), power::asked_by_all([line]), "{line}");
    }
}

#[test]
fn what_is_typed_is_one_line_that_ends_with_return() {
    let typed = typed_for("echo one", &marks());
    assert!(typed.starts_with("exec sh -c "));
    assert!(typed.ends_with('\r') && typed.matches('\r').count() == 1);
    assert!(typed.matches('\n').count() == 0, "a newline in the typed text would be a Return of its own: {typed:?}");
}

// ---- the verb ------------------------------------------------------------------------------------------------------------------------------

fn said(words: &[&str]) -> Vec<String> {
    words.iter().map(|word| word.to_string()).collect()
}

#[test]
fn run_is_one_of_the_verbs_that_work_panes() {
    assert!(run_known("run"));
    assert!(USAGE.contains("cursio run "), "the verb is in the list that `cursio --help` gives");
}

#[test]
fn a_run_with_no_command_is_a_fault_in_the_words_of_the_verb_and_starts_nothing() {
    let Err(message) = run_command(&[]) else { panic!("a run of nothing was not refused") };
    assert!(message.starts_with("run wants a command"), "{message}");
    let Err(message) = run_command(&said(&["--json", "--timeout", "5"])) else { panic!("options are no command") };
    assert!(message.starts_with("run wants a command"), "{message}");
}

#[test]
fn a_time_that_is_no_number_is_a_fault_before_anything_starts() {
    for bad in ["soon", "-3", "1e30", "NaN"] {
        let Err(message) = run_command(&said(&["--timeout", bad, "--", "true"])) else { panic!("{bad} was taken for a time") };
        assert!(message.starts_with("--timeout wants a number"), "{message}");
    }
    let Err(message) = run_command(&said(&["--bogus", "--", "true"])) else { panic!("an option nobody has was taken") };
    assert!(message.contains("is not an option of this command"), "{message}");
}

#[test]
fn run_ends_with_the_code_of_a_fault_when_it_has_no_command() {
    assert_eq!(run("run", &[]), Some(2));
}
