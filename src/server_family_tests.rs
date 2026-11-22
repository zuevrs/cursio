//! The verbs of the control family against a server that Windows runs, one family to a test (`ps`, `spawn`, `send` and `keys`, `answer`, `wait`, `name`, `close`,
//! `restart`, `notify`, `tab`, `-e`, `run`, `read`, `whoami`, `schedule`, and `agent start`, `prompt`, `explain` and `stop` for a command that is no agent of the cards):
//! the server is the child of the test, in a home of its own, whose panes start `cmd`, and the program in a pane is a command file of the test's own that says
//! `READY`, and `GOT [LINE]` for every line it is given, and ends at `quit`. The verbs are run by the command line of
//! `verbs_tests` (the function `main` calls for each, in a program of its own, with its words, output and exit read back).
//!
//! What no server alone can show is not made to look as if it were shown. `answer` has nothing to answer where no agent asks, and its answer to a
//! pane that asks needs the screen of an agent (NEEDS AN AGENT); a banner (`notify`) and the front of a tab (`tab go`) are the window's, and the verbs say that no
//! window was told (NEEDS A WINDOW). Each test says which of its lines is the one that has the other half.

use super::verbs_tests::{Cli, Said, Started, server_of, server_with, system_shell, within};
use super::*;
use crate::testkit::scratch::Scratch;
use std::path::Path;

/// How many seconds the stand-in program of a pane lives: `ping -n` sends one a second, and it is what the agent of `Fixture::agent` waits in and what the leak tests type into a pane. It is
/// long against what a test holds a pane for (`within` gives a step 60 s), so that a PC that is busy with other builds does not find the program ended under a test. It is fifteen minutes, as the agent
/// of the hooks tests was given on its own (`caf61db16`: the two tests that run a verb dozens of times took five minutes on a PC that scans every program it starts, which two outlast no more than ten).
pub(super) const STAND_IN_LIVES: u32 = 900;

/// A server in a home of its own with a client held (it ends itself otherwise), and the verbs run against it.
pub(super) struct Fixture {
    // Dropped in this order: the client, then the server, then the folder they are in.
    _client: UnixStream,
    _server: Started,
    pub(super) key_file: PathBuf,
    scratch: Scratch,
    /// The shell that the panes of the server start (`cmd`, or `powershell`), and the one that the verbs are run for: `-e` and `run` spell what they type for the shell of
    /// the one who runs them (`SHELL`, which the PC that the tests run on may have set to any).
    shell: &'static str,
}

impl Fixture {
    pub(super) fn new(label: &str) -> Fixture {
        Fixture::in_shell(label, "cmd")
    }

    /// The same where the panes of the server start `shell`.
    pub(super) fn in_shell(label: &str, shell: &'static str) -> Fixture {
        let scratch = Scratch::new(label);
        let home = scratch.create().to_path_buf();
        let (server, key_file, client) = server_with(&home, shell);
        Fixture { _client: client, _server: server, key_file, scratch, shell }
    }

    /// The same over a config file that the test writes before the server starts, from the folder of the home (the schedules in it are the server's to keep).
    /// The file that the server and the verbs read is the one that every test here has, `no-config.toml` of the home.
    pub(super) fn with_config(label: &str, config: impl FnOnce(&Path) -> String) -> Fixture {
        let scratch = Scratch::new(label);
        let home = scratch.create().to_path_buf();
        std::fs::write(home.join("no-config.toml"), config(&home)).unwrap();
        let (server, key_file, client) = server_of(&home);
        Fixture { _client: client, _server: server, key_file, scratch, shell: "cmd" }
    }

    pub(super) fn home(&self) -> &Path {
        self.scratch.path()
    }

    pub(super) fn cursio(&self, words: &[&str]) -> Said {
        let shell = system_shell(self.shell).to_string_lossy().into_owned();
        Cli::start(self.home(), words, None, &[("SHELL", &shell)]).finish(Duration::from_secs(60))
    }

    /// The program of the test that runs in a pane.
    fn program(&self) -> String {
        let file = self.home().join("echo.cmd");
        let text = "@echo off\r\necho READY\r\n:again\r\nset \"LINE=\"\r\nset /p LINE=\r\necho GOT [%LINE%]\r\nif /i \"%LINE%\"==\"quit\" exit /b 0\r\ngoto again\r\n";
        std::fs::write(&file, text).unwrap();
        file.to_string_lossy().into_owned()
    }

    /// What the pane shows now, asked of the server as `read` asks it.
    pub(super) fn screen(&self, pane: u32) -> String {
        let mut line = Line::over(UnixStream::connect(&self.key_file).expect("the server")).expect("the greeting");
        match line.call(&Request::Read { pane, lines: 0, marked: false }).expect("an answer") {
            Reply::Text { text, .. } => text,
            other => panic!("the server answered {other:?}"),
        }
    }

    /// Waits until the pane shows `needle`.
    pub(super) fn shows(&self, pane: u32, needle: &str) {
        let mut last = String::new();
        within(Duration::from_secs(60), &format!("pane {pane} to show {needle:?}"), || {
            last = self.screen(pane);
            last.contains(needle).then_some(())
        });
        let _ = last;
    }

    /// The name of the folder that the shell of `pane` is in, as the shell itself says it (`cmd` writes the name from a `for`), under a tag of its own.
    fn folder_of(&self, pane: u32, tag: &str) -> String {
        let said = self.cursio(&["send", &pane.to_string(), &format!("for %I in (.) do @echo {tag}=%~nxI")]);
        assert_eq!((said.code, said.err.as_str()), (0, ""), "{said:?}");
        let start = format!("{tag}=");
        within(Duration::from_secs(60), &format!("pane {pane} to say its folder as {tag}"), || {
            self.screen(pane).lines().find_map(|line| line.trim_end().strip_prefix(start.as_str()).map(str::to_string))
        })
    }

    /// A pane whose program is a program of its own under the shell, as an agent's is, named `name`: the command file of the test says `AGENT READY`
    /// and then waits in `ping`, which writes nothing, so the pane is quiet and has a program in front that is none of the shell's. Ready when `ps` says so. The wait is
    /// fifteen minutes: every verb is a program of its own, and a PC that scans each program that it starts needs seconds for one, so the two tests that run one dozens of
    /// times took over two minutes and then five, which a wait of two did not outlast (the pane had its shell in front again and no state). It ends with the server that a
    /// test started (`Started`), whatever is left of the wait.
    pub(super) fn agent(&self, name: &str) -> u32 {
        let file = self.home().join("agent.cmd");
        std::fs::write(&file, agent_script()).unwrap();
        let said = self.cursio(&["spawn", "--name", name, "--cwd", &self.home().to_string_lossy(), "--run", &file.to_string_lossy()]);
        assert_eq!((said.code, said.err.as_str()), (0, ""), "{said:?}");
        let pane: u32 = said.out.trim().parse().unwrap_or_else(|_| panic!("the number of the pane: {said:?}"));
        self.shows(pane, "AGENT READY");
        within(Duration::from_secs(60), &format!("pane {pane} to have a program in front"), || {
            let listed: serde_json::Value = serde_json::from_str(&self.cursio(&["ps", "--json"]).out).ok()?;
            listed.as_array()?.iter().find(|row| row["pane"].as_u64() == Some(u64::from(pane)))?["program"].as_str().filter(|program| *program == "ping").map(drop)
        });
        pane
    }

    /// A pane that runs the program of the test, named `name`, in the home folder, once it says READY.
    fn pane(&self, name: &str) -> u32 {
        let program = self.program();
        let said = self.cursio(&["spawn", "--name", name, "--cwd", &self.home().to_string_lossy(), "--run", &program]);
        assert_eq!((said.code, said.err.as_str()), (0, ""), "{said:?}");
        let pane: u32 = said.out.trim().parse().unwrap_or_else(|_| panic!("the number of the pane: {said:?}"));
        self.shows(pane, "READY");
        pane
    }
}

/// The command file of `Fixture::agent`: it says `AGENT READY` and waits in `ping`, which writes nothing.
fn agent_script() -> String {
    format!("@echo off\r\necho AGENT READY\r\nping -n {STAND_IN_LIVES} 127.0.0.1 > nul\r\n")
}

#[test]
fn the_stand_in_agent_lives_as_long_as_the_program_that_the_leak_tests_type_into_a_pane() {
    // b3026: the agent waited 120 s where the leak tests wait 600 (both wait the one constant now), and a test of the family that took longer than two minutes on a PC that was busy found its agent gone.
    let waits = agent_script();
    assert!(waits.contains(&format!("ping -n {STAND_IN_LIVES} ")), "the agent of the fixture waits for as many seconds as the one constant says: {waits:?}");
}

#[test]
fn ps_says_no_panes_where_there_are_none_and_a_row_for_a_pane_and_its_json() {
    let fixture = Fixture::new("family-ps");
    let said = fixture.cursio(&["ps"]);
    assert_eq!((said.code, said.out.as_str(), said.err.as_str()), (0, "no panes\n", ""), "{said:?}");
    let said = fixture.cursio(&["ps", "--json"]);
    assert_eq!((said.code, said.out.trim(), said.err.as_str()), (0, "[]", ""), "{said:?}");

    let pane = fixture.pane("standin");
    let said = fixture.cursio(&["ps"]);
    assert_eq!((said.code, said.err.as_str()), (0, ""), "{said:?}");
    let (header, row) = (said.out.lines().next().unwrap(), said.out.lines().nth(1).expect("a row"));
    assert!(header.starts_with("PANE") && ["NAME", "PROGRAM", "STATE", "FOLDER"].iter().all(|column| header.contains(column)), "{said:?}");
    assert!(row.starts_with(&pane.to_string()) && row.contains("standin"), "{said:?}");

    assert_eq!(row.split_whitespace().take(4).collect::<Vec<_>>(), [pane.to_string().as_str(), "standin", "cmd", "-"], "{said:?}");
    let said = fixture.cursio(&["ps", "--json"]);
    assert_eq!(said.code, 0, "{said:?}");
    let panes: serde_json::Value = serde_json::from_str(&said.out).expect("ps --json is JSON");
    assert_eq!(panes.as_array().map(Vec::len), Some(1), "{said:?}");
    assert_eq!((panes[0]["pane"].as_u64(), panes[0]["name"].as_str()), (Some(u64::from(pane)), Some("standin")), "{said:?}");
    assert!(panes[0]["program"].as_str().is_some_and(|program| !program.is_empty()), "the program in front of the pane: {said:?}");
    assert_eq!(panes[0]["exited"], serde_json::Value::Null, "{said:?}");
    // Mended (this line said that `ps` tells no folder, for any pane, and it was filed as a fault): the pane was started in this folder (`--cwd`) and `ps` tells it. A Mac asks the system for the
    // folder of the program in front (`procinfo::foreground`); on Windows that tells no folder, and the server's look at the panes (`watch_panes`) used to put that nothing in place of the folder
    // that the pane began in, in less than a second. A look that finds none leaves the folder that the pane has (`folder_to_tell`, src/server.rs): the one it began in, until its shell says another
    // (`taps.cwd`, which `restart` reads). The look is made every 700 ms, so the folder is asked for over longer than that, and it is the one the pane began in each time.
    let began_in = fixture.home().to_string_lossy().into_owned();
    let until = std::time::Instant::now() + crate::testkit::slack_for(Duration::from_secs(3));
    loop {
        let asked = fixture.cursio(&["ps", "--json"]);
        let listed: serde_json::Value = serde_json::from_str(&asked.out).expect("ps --json is JSON");
        assert_eq!(listed[0]["folder"].as_str(), Some(began_in.as_str()), "the folder that the pane began in stays: {asked:?}");
        if std::time::Instant::now() >= until {
            break;
        }
    }
}

#[test]
fn spawn_starts_a_pane_that_runs_the_program_and_a_key_that_was_used_before_gives_the_same_pane() {
    let fixture = Fixture::new("family-spawn");
    let program = fixture.program();
    let home = fixture.home().to_string_lossy().into_owned();

    // A pane with nothing to run is a shell, and its number is all that is said.
    let shell = fixture.cursio(&["spawn", "--name", "plain", "--cwd", &home]);
    assert_eq!((shell.code, shell.err.as_str()), (0, ""), "{shell:?}");
    let shell_pane: u32 = shell.out.trim().parse().expect("a number");

    let key = ["spawn", "--idem", "once", "--name", "runs", "--cwd", &home, "--run", &program];
    let first = fixture.cursio(&key);
    assert_eq!((first.code, first.err.as_str()), (0, ""), "{first:?}");
    let pane: u32 = first.out.trim().parse().expect("a number");
    assert_ne!(pane, shell_pane);
    fixture.shows(pane, "READY");
    // The same key is the same pane, and no other is started.
    let second = fixture.cursio(&key);
    assert_eq!((second.code, second.out.trim(), second.err.as_str()), (0, pane.to_string().as_str(), ""), "{second:?}");
    let listed = fixture.cursio(&["ps", "--json"]);
    let panes: serde_json::Value = serde_json::from_str(&listed.out).unwrap();
    assert_eq!(panes.as_array().map(Vec::len), Some(2), "{listed:?}");

    // `--json` says the number and where it started.
    let json = fixture.cursio(&["spawn", "--json", "--cwd", &home]);
    assert_eq!((json.code, json.err.as_str()), (0, ""), "{json:?}");
    let said: serde_json::Value = serde_json::from_str(&json.out).expect("JSON");
    assert!(said["pane"].as_u64().is_some_and(|number| number > u64::from(pane)), "{json:?}");

    // A folder that is not there is said, in the words of the system's without its number, and starts nothing.
    let nowhere = fixture.cursio(&["spawn", "--cwd", &format!("{home}\\no-such-folder")]);
    assert_eq!((nowhere.code, nowhere.out.as_str()), (2, ""), "{nowhere:?}");
    assert_eq!(nowhere.err, format!("cursio: {home}\\no-such-folder is not a folder: it is not there\n"), "{nowhere:?}");
    assert_eq!(fixture.cursio(&["ps", "--json"]).out.matches("\"pane\"").count(), 3, "nothing was started for it");
}

#[test]
fn send_types_into_a_pane_with_or_without_the_return_and_keys_presses_keys_and_says_which_is_no_key() {
    let fixture = Fixture::new("family-send");
    let pane = fixture.pane("standin");
    let number = pane.to_string();

    let said = fixture.cursio(&["send", &number, "hello", "there"]);
    assert_eq!((said.code, said.out.as_str(), said.err.as_str()), (0, "", ""), "{said:?}");
    fixture.shows(pane, "GOT [hello there]");

    // Without the Return the line is typed and waits; `keys` presses the Return, and the program gets the line.
    let said = fixture.cursio(&["send", "--no-enter", &number, "typed"]);
    assert_eq!((said.code, said.err.as_str()), (0, ""), "{said:?}");
    let said = fixture.cursio(&["keys", &number, "enter"]);
    assert_eq!((said.code, said.out.as_str(), said.err.as_str()), (0, "", ""), "{said:?}");
    fixture.shows(pane, "GOT [typed]");

    // A text from the standard input.
    let said = super::verbs_tests::Cli::start(fixture.home(), &["send", &number, "-"], Some(b"piped in\n"), &[]).finish(Duration::from_secs(60));
    assert_eq!((said.code, said.err.as_str()), (0, ""), "{said:?}");
    fixture.shows(pane, "GOT [piped in]");

    // What a Windows program pipes in ends its line with CR LF, which is one line end.
    let said = super::verbs_tests::Cli::start(fixture.home(), &["send", &number, "-"], Some(b"piped crlf\r\n"), &[]).finish(Duration::from_secs(60));
    assert_eq!((said.code, said.err.as_str()), (0, ""), "{said:?}");
    fixture.shows(pane, "GOT [piped crlf]");
    let said = fixture.cursio(&["send", &number, "after"]);
    assert_eq!(said.code, 0, "{said:?}");
    fixture.shows(pane, "GOT [after]");
    let screen = fixture.screen(pane);
    let between = screen.split("GOT [piped crlf]").nth(1).and_then(|rest| rest.split("GOT [after]").next()).expect("the lines in between");
    // `send -` takes the line end off the end of what is piped in, a line feed or a carriage return and a line feed (`control.rs`, `piped_text`, and
    // the same in `agent prompt -`), so the program is given the line once and no empty line after it. A Unix pipes a line feed alone and gives the same.
    assert_eq!(between.matches("GOT []").count(), 0, "the line that nobody typed: {screen}");

    // Letters of any alphabet are typed as they are.
    let said = fixture.cursio(&["send", &number, "Привет,", "мир"]);
    assert_eq!((said.code, said.err.as_str()), (0, ""), "{said:?}");
    fixture.shows(pane, "GOT [Привет, мир]");

    // What is no key is said, and nothing is pressed; a pane that is not there is said as well.
    let said = fixture.cursio(&["keys", &number, "enterr"]);
    assert_eq!((said.code, said.out.as_str(), said.err.as_str()), (2, "", "cursio: enterr is not a key\n"), "{said:?}");
    let said = fixture.cursio(&["send", "999", "text"]);
    assert_eq!((said.code, said.out.as_str(), said.err.as_str()), (2, "", "cursio: there is no pane 999 (`cursio ps` lists them)\n"), "{said:?}");
}

#[test]
fn answer_says_that_nothing_is_asked_of_a_pane_with_no_agent_in_it() {
    let fixture = Fixture::new("family-answer");
    let pane = fixture.pane("standin");
    let number = pane.to_string();
    // The half that needs no agent: a screen that asks nothing is said to ask nothing, with the way to read it, and nothing is pressed.
    let said = fixture.cursio(&["answer", &number]);
    assert_eq!(said.code, 1, "{said:?}");
    assert_eq!(said.out, "");
    assert_eq!(said.err, format!("cursio: nothing is being asked in pane {pane} (what it shows is in `cursio read {pane}`)\n"));
    let said = fixture.cursio(&["answer", &number, "1"]);
    assert_eq!((said.code, said.out.as_str()), (1, ""), "{said:?}");
    assert!(said.err.contains("nothing is being asked"), "{said:?}");
    // NEEDS AN AGENT: what an agent's question looks like on the screen (the options, and the one that is picked) is what `answer` reads; a program of the
    // test that drew one would be a made-up agent, and what is proved by it is the drawing.
}

#[test]
fn wait_times_out_on_a_plain_shell_is_quiet_when_the_screen_stops_and_tells_the_end_of_the_shell() {
    let fixture = Fixture::new("family-wait");
    let pane = fixture.pane("standin");
    let number = pane.to_string();

    // No agent says how it is, so there is nothing for the default wait to wait for: it runs out of time, and says why.
    let said = fixture.cursio(&["wait", &number, "--timeout", "2"]);
    assert_eq!((said.code, said.out.as_str()), (124, ""), "{said:?}");
    assert_eq!(said.err, "cursio: not in time; the pane has no agent to wait for (it is a plain shell)\n");

    // `--for quiet` watches the screen: it ends five seconds after the last change. The screen is made to change while the wait looks at it.
    let wait = super::verbs_tests::Cli::start(fixture.home(), &["wait", &number, "--for", "quiet", "--timeout", "90"], None, &[]);
    for count in 1..=5 {
        std::thread::sleep(Duration::from_secs(1));
        let said = fixture.cursio(&["send", &number, &format!("tick{count}")]);
        assert_eq!(said.code, 0, "{said:?}");
    }
    let said = wait.finish(Duration::from_secs(120));
    assert_eq!((said.code, said.out.as_str(), said.err.as_str()), (0, "quiet\n", ""), "{said:?}");
    fixture.shows(pane, "GOT [tick5]");

    // The program ends, then the shell: the pane has exited with its code, which is what `--for exit` waits for.
    fixture.cursio(&["send", &number, "quit"]);
    fixture.shows(pane, "GOT [quit]");
    let said = fixture.cursio(&["send", &number, "exit"]);
    assert_eq!(said.code, 0, "{said:?}");
    let said = fixture.cursio(&["wait", &number, "--for", "exit", "--timeout", "60"]);
    assert_eq!((said.code, said.err.as_str()), (0, ""), "{said:?}");
    let listed = fixture.cursio(&["ps"]);
    assert!(listed.out.contains("exited 0"), "the pane says how it ended: {listed:?}");
    // The default wait on a pane that has exited ends 3, whatever it says.
    let said = fixture.cursio(&["wait", &number, "--timeout", "10"]);
    assert_eq!(said.code, 3, "{said:?}");
}

#[test]
fn name_gives_a_pane_a_name_and_takes_it_away() {
    let fixture = Fixture::new("family-name");
    let pane = fixture.pane("first");
    let number = pane.to_string();
    let listed = |fixture: &Fixture| -> serde_json::Value { serde_json::from_str(&fixture.cursio(&["ps", "--json"]).out).unwrap() };

    // The words are one name, written the way a name is written: spaces become hyphens.
    let said = fixture.cursio(&["name", &number, "a", "new", "name"]);
    assert_eq!((said.code, said.out.as_str(), said.err.as_str()), (0, "", ""), "{said:?}");
    assert_eq!(listed(&fixture)[0]["name"].as_str(), Some("a-new-name"));
    // By its name as well as by its number.
    let said = fixture.cursio(&["name", "a-new-name", "again"]);
    assert_eq!((said.code, said.err.as_str()), (0, ""), "{said:?}");
    assert_eq!(listed(&fixture)[0]["name"].as_str(), Some("again"));
    // A name that another pane has is not to be had, and the pane keeps its own.
    let other = fixture.cursio(&["spawn", "--name", "other", "--cwd", &fixture.home().to_string_lossy()]);
    assert_eq!((other.code, other.err.as_str()), (0, ""), "{other:?}");
    let said = fixture.cursio(&["name", other.out.trim(), "again"]);
    assert_eq!((said.code, said.out.as_str(), said.err.as_str()), (2, "", "cursio: a pane is already called again\n"), "{said:?}");
    // No words is no name.
    let said = fixture.cursio(&["name", &number]);
    assert_eq!((said.code, said.err.as_str()), (0, ""), "{said:?}");
    assert_eq!(listed(&fixture)[0]["name"], serde_json::Value::Null);
    let said = fixture.cursio(&["name", "999", "x"]);
    assert_eq!((said.code, said.out.as_str()), (2, ""), "{said:?}");
}

#[test]
fn close_ends_a_pane_and_says_when_there_is_none_of_that_number() {
    let fixture = Fixture::new("family-close");
    let pane = fixture.pane("standin");
    let number = pane.to_string();
    let said = fixture.cursio(&["close", &number]);
    assert_eq!((said.code, said.out.as_str(), said.err.as_str()), (0, "", ""), "{said:?}");
    let listed = fixture.cursio(&["ps"]);
    assert_eq!(listed.out, "no panes\n", "{listed:?}");
    let again = fixture.cursio(&["close", &number]);
    assert_eq!((again.code, again.out.as_str()), (2, ""), "{again:?}");
    assert_eq!(again.err, format!("cursio: there is no pane {number} (`cursio ps` lists them)\n"), "{again:?}");
}

#[test]
fn restart_gives_a_fresh_shell_in_the_place_of_a_shell_and_says_no_to_a_pane_that_was_started_with_a_program() {
    let fixture = Fixture::new("family-restart");
    let work = fixture.home().join("wk-restart");
    std::fs::create_dir(&work).unwrap();

    // A pane that was started with a program is that program's and not a shell's: it is said so, and the program goes on.
    let started = fixture.pane("program");
    let said = fixture.cursio(&["restart", &started.to_string()]);
    assert_eq!((said.code, said.out.as_str()), (2, ""), "{said:?}");
    assert_eq!(said.err, "cursio: that pane runs an agent or a program that was started for it, not a shell\n", "{said:?}");
    assert!(fixture.screen(started).contains("READY"));

    // A shell is ended and another begins, which has the number that the pane is given, its name and the folder.
    let spawned = fixture.cursio(&["spawn", "--name", "keeps", "--cwd", &work.to_string_lossy()]);
    assert_eq!((spawned.code, spawned.err.as_str()), (0, ""), "{spawned:?}");
    let pane: u32 = spawned.out.trim().parse().expect("a number");
    assert_eq!(fixture.folder_of(pane, "BEFORE"), "wk-restart");
    let said = fixture.cursio(&["restart", &pane.to_string()]);
    assert_eq!((said.code, said.err.as_str()), (0, ""), "{said:?}");
    let new: u32 = said.out.trim().parse().unwrap_or_else(|_| panic!("the number of the new pane: {said:?}"));
    assert_ne!(new, pane);
    let listed: serde_json::Value = serde_json::from_str(&fixture.cursio(&["ps", "--json"]).out).unwrap();
    assert_eq!(listed.as_array().map(Vec::len), Some(2), "the old pane is gone and the program's is not: {listed}");
    let kept = listed.as_array().unwrap().iter().find(|row| row["pane"].as_u64() == Some(u64::from(new))).expect("the new pane");
    assert_eq!(kept["name"].as_str(), Some("keeps"), "{listed}");
    assert!(!listed.as_array().unwrap().iter().any(|row| row["pane"].as_u64() == Some(u64::from(pane))), "{listed}");
    assert_eq!(fixture.folder_of(new, "AFTER"), "wk-restart", "the shell that begins is in the folder of the one that ended");

    // The words that say it as data.
    let again = fixture.cursio(&["restart", "--json", &new.to_string()]);
    assert_eq!((again.code, again.err.as_str()), (0, ""), "{again:?}");
    let said: serde_json::Value = serde_json::from_str(&again.out).expect("JSON");
    assert_eq!(said["restarted"].as_u64(), Some(u64::from(new)), "{again:?}");
}

#[test]
fn notify_with_no_window_says_so_and_ends_3_and_says_the_same_as_data() {
    let fixture = Fixture::new("family-notify");
    fixture.pane("standin");
    let said = fixture.cursio(&["notify", "build", "is", "done"]);
    assert_eq!((said.code, said.out.as_str()), (3, ""), "{said:?}");
    assert!(said.err.starts_with("cursio: no window is open to show it"), "{said:?}");
    let said = fixture.cursio(&["notify", "--json", "--title", "Build", "done"]);
    assert_eq!(said.code, 3, "{said:?}");
    let told: serde_json::Value = serde_json::from_str(&said.out).expect("JSON");
    assert_eq!((told["told"].as_bool(), told["windows"].as_u64(), told["title"].as_str(), told["text"].as_str()), (Some(false), Some(0), Some("Build"), Some("done")), "{said:?}");
    // No words, and a pane that is not there, are misuse.
    let said = fixture.cursio(&["notify"]);
    assert_eq!((said.code, said.out.as_str()), (2, ""), "{said:?}");
    assert!(said.err.contains("notify what?"), "{said:?}");
    let said = fixture.cursio(&["notify", "--pane", "999", "words"]);
    assert_eq!((said.code, said.out.as_str(), said.err.as_str()), (2, "", "cursio: there is no pane 999 (`cursio ps` lists them)\n"), "{said:?}");
    // NEEDS A WINDOW: the banner that a window shows, and the `told 1 window` that ends 0, are the window's half.
}

#[test]
fn tab_opens_a_tab_of_panes_lists_it_and_ends_it_and_says_that_no_window_was_told_to_show_it() {
    let fixture = Fixture::new("family-tab");
    let program = fixture.program();
    let home = fixture.home().to_string_lossy().into_owned();
    let said = fixture.cursio(&["tab", "ls"]);
    assert_eq!((said.code, said.out.as_str(), said.err.as_str()), (0, "no tabs\n", ""), "{said:?}");

    let said = fixture.cursio(&["tab", "new", "--name", "pair", "--cwd", &home, "--", &program, "--", &program]);
    assert_eq!((said.code, said.err.as_str()), (0, ""), "{said:?}");
    let (head, panes) = said.out.trim().split_once(": panes ").unwrap_or_else(|| panic!("tab N (name): panes A B: {said:?}"));
    let (tab, panes): (u32, Vec<u32>) = (
        head.strip_prefix("tab ").and_then(|rest| rest.split(' ').next()).and_then(|number| number.parse().ok()).expect("the number of the tab"),
        panes.split(' ').map(|pane| pane.parse().expect("a number")).collect(),
    );
    assert!(head.ends_with("(pair)") && panes.len() == 2, "{said:?}");
    for pane in &panes {
        fixture.shows(*pane, "READY");
    }
    let listed = fixture.cursio(&["tab", "ls"]);
    assert_eq!((listed.code, listed.err.as_str()), (0, ""), "{listed:?}");
    assert!(listed.out.starts_with(&format!("tab {tab} (pair): panes {} {}", panes[0], panes[1])), "{listed:?}");
    let json = fixture.cursio(&["tab", "ls", "--json"]);
    let tabs: serde_json::Value = serde_json::from_str(&json.out).expect("JSON");
    assert_eq!((tabs[0]["tab"].as_u64(), tabs[0]["panes"].as_array().map(Vec::len)), (Some(u64::from(tab)), Some(2)), "{json:?}");
    // The tab says the folder that its panes began in, as `ps` does for a pane: the look at the panes finds none on Windows and leaves the one they have (`folder_to_tell`, src/server.rs).
    assert_eq!(tabs[0]["folder"].as_str(), Some(home.as_str()), "{json:?}");

    // NEEDS A WINDOW: the tab comes to the front in a window; with none open the verb says that none was told, and nothing moves.
    let go = fixture.cursio(&["tab", "go", &tab.to_string()]);
    assert_eq!((go.code, go.out.as_str()), (2, ""), "{go:?}");
    assert!(go.err.starts_with(&format!("cursio: tab {tab}: no window was told")), "{go:?}");

    let said = fixture.cursio(&["tab", "close", &tab.to_string()]);
    assert_eq!((said.code, said.err.as_str()), (0, ""), "{said:?}");
    assert_eq!(fixture.cursio(&["ps"]).out, "no panes\n");
    assert_eq!(fixture.cursio(&["tab", "ls"]).out, "no tabs\n");
}

#[test]
fn run_runs_a_command_in_a_pane_of_its_own_and_says_what_it_wrote_and_the_code_it_ended_with_and_leaves_no_pane_behind() {
    let fixture = Fixture::new("family-run");
    let home = fixture.home().to_string_lossy().into_owned();

    // What the command wrote, and the code 0; the pane the run used is closed again.
    let said = fixture.cursio(&["run", "--timeout", "60", "--cwd", &home, "--", "cmd", "/c", "echo", "hello"]);
    assert_eq!((said.code, said.out.as_str(), said.err.as_str()), (0, "hello\n", ""), "{said:?}");
    assert_eq!(fixture.cursio(&["ps"]).out, "no panes\n", "the pane of a run is closed when it ends");

    // The code of the command is the code of the run, and a command that writes nothing gives nothing.
    let said = fixture.cursio(&["run", "--timeout", "60", "--cwd", &home, "--", "cmd", "/c", "exit", "3"]);
    assert_eq!((said.code, said.out.as_str(), said.err.as_str()), (3, "", ""), "{said:?}");

    // `--json` says the same in a line of its own.
    let said = fixture.cursio(&["run", "--json", "--timeout", "60", "--cwd", &home, "--", "cmd", "/c", "echo", "hello"]);
    assert_eq!((said.code, said.err.as_str()), (0, ""), "{said:?}");
    let ran: serde_json::Value = serde_json::from_str(&said.out).expect("JSON");
    assert_eq!(ran, serde_json::json!({"exit": 0, "output": "hello\n", "truncated": false, "timed_out": false}), "{said:?}");

    // The folder that is given is the folder the command runs in.
    let said = fixture.cursio(&["run", "--timeout", "60", "--cwd", &home, "--", "cmd", "/c", "cd"]);
    assert_eq!((said.code, said.err.as_str()), (0, ""), "{said:?}");
    let folder = fixture.home().file_name().unwrap().to_string_lossy().into_owned();
    assert!(said.out.trim_end().ends_with(&folder), "the folder the command ran in: {said:?}");

    // A command that is still at it when the time is up is cut off, and the code is 124; what it had written is given, and its pane is closed.
    let said = fixture.cursio(&["run", "--timeout", "5", "--cwd", &home, "--", "ping", "-n", "60", "127.0.0.1"]);
    assert_eq!(said.code, 124, "{said:?}");
    // (`ping` writes its first line in the language of the system, so the one thing in it that is the same in all of them is looked for.)
    assert!(said.out.contains("127.0.0.1"), "what it wrote before it was cut off: {said:?}");
    assert_eq!(said.err, "cursio: the command was still running after 5 seconds; its pane was closed\n", "{said:?}");
    within(Duration::from_secs(30), "the pane of the cut-off run to be gone", || (fixture.cursio(&["ps"]).out == "no panes\n").then_some(()));

    // No command is said, and starts nothing.
    let said = fixture.cursio(&["run"]);
    assert_eq!((said.code, said.out.as_str()), (2, ""), "{said:?}");
    assert_eq!(said.err, "cursio: run wants a command: cursio run [--timeout SECONDS] [--json] -- COMMAND [ARGUMENT...]\n", "{said:?}");
}

#[test]
fn read_gives_what_a_pane_shows_also_after_the_program_ended_whoami_says_who_it_is_and_list_and_kill_are_ps_and_close() {
    let fixture = Fixture::new("family-read");
    let pane = fixture.pane("looked-at");
    let number = pane.to_string();

    let said = fixture.cursio(&["read", &number]);
    assert_eq!((said.code, said.err.as_str()), (0, ""), "{said:?}");
    assert!(said.out.lines().any(|line| line.trim_end() == "READY"), "{said:?}");
    let said = fixture.cursio(&["send", &number, "one"]);
    assert_eq!(said.code, 0, "{said:?}");
    fixture.shows(pane, "GOT [one]");
    // A row has no spaces at its end, and `-n` asks for the last rows only.
    let said = fixture.cursio(&["read", &number]);
    assert!(said.out.lines().all(|line| line == line.trim_end()), "{said:?}");
    let last = fixture.cursio(&["read", "-n", "1", &number]);
    assert_eq!((last.code, last.err.as_str()), (0, ""), "{last:?}");
    assert!(last.out.lines().count() <= 1, "{last:?}");

    // The pane is told by its number, in words and as JSON.
    let said = fixture.cursio(&["whoami", &number]);
    assert_eq!((said.code, said.err.as_str()), (0, ""), "{said:?}");
    assert_eq!(said.out.lines().next(), Some(format!("pane:     {number} (looked-at)").as_str()), "{said:?}");
    let said = fixture.cursio(&["whoami", "--json", &number]);
    assert_eq!((said.code, said.err.as_str()), (0, ""), "{said:?}");
    let who: serde_json::Value = serde_json::from_str(&said.out).expect("JSON");
    assert_eq!((who["pane"].as_u64(), who["name"].as_str()), (Some(u64::from(pane)), Some("looked-at")), "{said:?}");

    // `list` is `ps`.
    let listed = fixture.cursio(&["list", "--json"]);
    assert_eq!(listed.out, fixture.cursio(&["ps", "--json"]).out, "{listed:?}");

    // What the program wrote last is on the screen after it has ended, and after its shell has too: `run` reads a pane that has ended.
    fixture.cursio(&["send", &number, "quit"]);
    fixture.shows(pane, "GOT [quit]");
    let said = fixture.cursio(&["send", &number, "exit"]);
    assert_eq!(said.code, 0, "{said:?}");
    let said = fixture.cursio(&["wait", &number, "--for", "exit", "--timeout", "60"]);
    assert_eq!((said.code, said.err.as_str()), (0, ""), "{said:?}");
    let said = fixture.cursio(&["read", &number]);
    assert_eq!((said.code, said.err.as_str()), (0, ""), "{said:?}");
    assert!(said.out.contains("GOT [quit]"), "the screen of a pane that has ended: {said:?}");

    // `kill` is `close`.
    let said = fixture.cursio(&["kill", &number]);
    assert_eq!((said.code, said.out.as_str(), said.err.as_str()), (0, "", ""), "{said:?}");
    assert_eq!(fixture.cursio(&["ps"]).out, "no panes\n");
}

#[test]
fn schedule_lists_runs_one_now_keeps_the_history_and_switches_one_off_in_a_file_with_the_line_ends_of_windows() {
    let config = |home: &Path| {
        format!(
            "# Settings of the test.\r\ntheme = \"dark\"\r\n\r\n# The tick.\r\n[[schedule]]\r\nname = \"tick\"\r\nwhen = \"every 30m\"\r\ncommand = \"echo ran> marker.txt\"\r\nproject = '{home}'\r\n\r\n[[schedule]]\r\nname = \"later\"\r\nwhen = \"daily 09:00\"\r\ncommand = \"echo later\"\r\nproject = '{home}'\r\n",
            home = home.display()
        )
    };
    let fixture = Fixture::with_config("family-schedule", config);
    let file = fixture.home().join("no-config.toml");
    let before = std::fs::read(&file).unwrap();

    // The list: a row for each, with when it runs next and how it last went (not yet).
    let said = fixture.cursio(&["schedule", "list"]);
    assert_eq!((said.code, said.err.as_str()), (0, ""), "{said:?}");
    let rows: Vec<&str> = said.out.lines().collect();
    assert_eq!(rows.len(), 3, "{said:?}");
    assert!(rows[0].starts_with("NAME") && rows[0].contains("WHEN") && rows[0].contains("NEXT") && rows[0].contains("LAST"), "{said:?}");
    assert!(rows[1].starts_with("tick") && rows[1].contains("every 30m") && rows[1].contains("(in ") && rows[1].ends_with('-'), "{said:?}");
    assert!(rows[2].starts_with("later") && rows[2].contains("daily 09:00") && rows[2].ends_with('-'), "{said:?}");
    let said = fixture.cursio(&["schedule", "list", "--json"]);
    assert_eq!((said.code, said.err.as_str()), (0, ""), "{said:?}");
    let listed: serde_json::Value = serde_json::from_str(&said.out).expect("JSON");
    assert_eq!(listed.as_array().map(Vec::len), Some(2), "{said:?}");
    assert_eq!((listed[0]["name"].as_str(), listed[0]["enabled"].as_bool(), listed[1]["name"].as_str()), (Some("tick"), Some(true), Some("later")), "{said:?}");
    assert!(listed[0]["next"].as_i64().is_some(), "{said:?}");

    // What a `when` says it is, five times, and one that is no schedule.
    let said = fixture.cursio(&["schedule", "check", "every 30m"]);
    assert_eq!((said.code, said.err.as_str()), (0, ""), "{said:?}");
    assert!(said.out.starts_with("every 30m, in "), "{said:?}");
    assert_eq!(said.out.lines().count(), 6, "the heading and the next five times: {said:?}");
    let said = fixture.cursio(&["schedule", "check", "whenever it suits"]);
    assert_eq!((said.code, said.out.as_str()), (1, ""), "{said:?}");
    assert!(said.err.starts_with("cursio: that is not a schedule:\n"), "{said:?}");

    // A run now: the command is typed into a pane of its own, in the folder of the schedule, and the pane ends with it.
    let said = fixture.cursio(&["schedule", "run", "tick"]);
    assert_eq!((said.code, said.out.as_str(), said.err.as_str()), (0, "run 1 of tick started\n", ""), "{said:?}");
    let marker = fixture.home().join("marker.txt");
    within(Duration::from_secs(60), "the command of the schedule to have written its file", || std::fs::read_to_string(&marker).ok().filter(|text| text.contains("ran")));
    // The history says that it is over, and how it went.
    let said = within(Duration::from_secs(60), "the run to be over", || {
        let said = fixture.cursio(&["schedule", "history", "tick"]);
        let over = said.out.lines().next().is_some_and(|line| line.contains("tick") && !line.contains("so far"));
        over.then_some(said)
    });
    assert_eq!((said.code, said.err.as_str(), said.out.lines().count()), (0, "", 1), "{said:?}");
    let words: Vec<&str> = said.out.split_whitespace().collect();
    assert_eq!((words[0], words[1], words[2], words.last().copied()), ("1", "tick", "done", Some("manual")), "{said:?}");
    let said = fixture.cursio(&["schedule", "history", "--json", "tick"]);
    let runs: serde_json::Value = serde_json::from_str(&said.out).expect("JSON");
    assert_eq!(runs.as_array().map(Vec::len), Some(1), "{said:?}");
    assert_eq!((runs[0]["id"].as_u64(), runs[0]["status"].as_str(), runs[0]["why"].as_str()), (Some(1), Some("done"), Some("manual")), "{said:?}");
    assert_eq!(runs[0]["seats"][0]["name"].as_str(), Some("tick-1/run"), "{said:?}");
    // The list tells how it last went; the schedule that has not run has no history.
    let said = fixture.cursio(&["schedule", "list"]);
    assert!(said.out.lines().nth(1).is_some_and(|row| row.starts_with("tick") && row.contains("done, ") && row.ends_with(" long)")), "{said:?}");
    assert_eq!(fixture.cursio(&["schedule", "history", "later"]).out, "no runs yet\n");

    // Off, in the file, and the rest of the file as it was: its comments, its other words, and the line ends of Windows.
    let said = fixture.cursio(&["schedule", "disable", "later"]);
    assert_eq!((said.code, said.err.as_str()), (0, ""), "{said:?}");
    assert!(said.out.starts_with("later: off"), "{said:?}");
    let off = std::fs::read(&file).unwrap();
    assert_eq!(String::from_utf8_lossy(&off), format!("{}enabled = false\r\n", String::from_utf8_lossy(&before)), "the file as it was and the one new line, with a CR LF");
    let said = fixture.cursio(&["schedule", "list"]);
    assert!(said.out.lines().find(|row| row.starts_with("later")).is_some_and(|row| row.contains("off")), "{said:?}");

    // On again.
    let said = fixture.cursio(&["schedule", "enable", "later"]);
    assert_eq!((said.code, said.err.as_str()), (0, ""), "{said:?}");
    assert!(said.out.starts_with("later: on"), "{said:?}");
    let on = std::fs::read(&file).unwrap();
    assert_eq!(String::from_utf8_lossy(&on), format!("{}enabled = true\r\n", String::from_utf8_lossy(&before)), "{:?}", String::from_utf8_lossy(&on));

    // A name that no schedule has is said, and the file is not touched.
    let said = fixture.cursio(&["schedule", "disable", "nobody"]);
    assert_eq!((said.code, said.out.as_str()), (1, ""), "{said:?}");
    assert!(said.err.contains("no [[schedule]] in the config is called nobody"), "{said:?}");
    assert_eq!(std::fs::read(&file).unwrap(), on);
}

#[test]
fn agent_start_runs_a_command_in_a_pane_of_its_own_prompt_types_into_it_and_explain_and_stop_tell_what_a_pane_with_no_agent_has() {
    let fixture = Fixture::new("family-agent");
    let program = fixture.program();
    let home = fixture.home().to_string_lossy().into_owned();

    // A command that is no agent of the cards runs in a pane of its own, and the number of the pane is what is said.
    let said = fixture.cursio(&["agent", "start", "--name", "builder", "--cwd", &home, "--", &program]);
    assert_eq!((said.code, said.err.as_str()), (0, ""), "{said:?}");
    let pane: u32 = said.out.trim().parse().unwrap_or_else(|_| panic!("the number of the pane: {said:?}"));
    fixture.shows(pane, "READY");

    // The prompt is typed into the pane, with its Return, by the name of the pane as well as by its number.
    let said = fixture.cursio(&["agent", "prompt", "builder", "hello", "there"]);
    assert_eq!((said.code, said.out.as_str(), said.err.as_str()), (0, "", ""), "{said:?}");
    fixture.shows(pane, "GOT [hello there]");

    // What is known of a pane in which no agent has said anything: no state, no hook, nothing asked.
    let said = fixture.cursio(&["agent", "explain", "builder"]);
    assert_eq!((said.code, said.err.as_str()), (0, ""), "{said:?}");
    let lines: Vec<&str> = said.out.lines().collect();
    assert_eq!((lines[0], lines[1]), (format!("pane: {pane}").as_str(), "name: builder"), "{said:?}");
    assert!(said.out.contains("\nstate: - (wait_state: none)\n") && said.out.contains("\nprocess: cmd (pid "), "{said:?}");
    assert!(said.out.contains("\nlast_hook_event: none\n") && said.out.contains("\nactive_turn: none\n") && said.out.contains("\nactive_ask: none\n"), "{said:?}");
    let said = fixture.cursio(&["agent", "explain", "--json", "builder"]);
    assert_eq!((said.code, said.err.as_str()), (0, ""), "{said:?}");
    let explained: serde_json::Value = serde_json::from_str(&said.out).expect("JSON");
    assert_eq!((explained["pane"].as_u64(), explained["name"].as_str(), explained["process"].as_str()), (Some(u64::from(pane)), Some("builder"), Some("cmd")), "{said:?}");
    assert!(explained["state"].is_null() && explained["last_hook_event"].is_null() && explained["exited"].is_null(), "{said:?}");

    // There is no turn to stop, which is said as stopped, and the pane is where it was.
    let said = fixture.cursio(&["agent", "stop", "builder"]);
    assert_eq!((said.code, said.out.as_str(), said.err.as_str()), (0, "stopped\n", ""), "{said:?}");
    assert_eq!(fixture.cursio(&["ps", "--json"]).out.matches("\"pane\"").count(), 1);

    // A pane that is not there is said, in the words of the other verbs.
    let said = fixture.cursio(&["agent", "prompt", "999", "nobody"]);
    assert_eq!((said.code, said.out.as_str()), (2, ""), "{said:?}");
    assert_eq!(said.err, "cursio: there is no pane 999 (`cursio ps` lists them)\n", "{said:?}");

    // `--json` says the pane and where it is, and that it shares the folder, since no Worktree was wanted for it.
    let said = fixture.cursio(&["agent", "start", "--json", "--name", "other", "--cwd", &home, "--", &program]);
    assert_eq!((said.code, said.err.as_str()), (0, ""), "{said:?}");
    let started: serde_json::Value = serde_json::from_str(&said.out).expect("JSON");
    assert!(started["pane"].as_u64().is_some_and(|number| number > u64::from(pane)), "{said:?}");
    assert_eq!((started["folder"].as_str(), started["shares_folder"].as_bool(), started["worktree"].is_null()), (Some(home.as_str()), Some(true), true), "{said:?}");
}

/// How the program in each pane that `ps` lists ended, by the number of the pane (none while it runs).
fn exits(fixture: &Fixture) -> Vec<(u32, Option<i64>)> {
    let listed: serde_json::Value = serde_json::from_str(&fixture.cursio(&["ps", "--json"]).out).expect("ps --json is JSON");
    listed.as_array().expect("a list").iter().map(|row| (u32::try_from(row["pane"].as_u64().expect("a pane")).expect("a number"), row["exited"].as_i64())).collect()
}

/// How the program in `pane` ended, if it has.
fn exited(fixture: &Fixture, pane: u32) -> Option<i64> {
    exits(fixture).into_iter().find(|(number, _)| *number == pane).expect("the pane is listed").1
}

/// Waits until the program in `pane` has ended, and gives the code.
fn ends(fixture: &Fixture, pane: u32) -> i64 {
    within(Duration::from_secs(60), &format!("the program in pane {pane} to end"), || exited(fixture, pane))
}

/// `cursio -e WORDS`: what it said, and the number of the pane that it made.
fn opened(fixture: &Fixture, words: &[&str]) -> (Said, u32) {
    let before: Vec<u32> = exits(fixture).into_iter().map(|(number, _)| number).collect();
    let mut all = vec!["-e"];
    all.extend_from_slice(words);
    let said = fixture.cursio(&all);
    let made = exits(fixture).into_iter().map(|(number, _)| number).find(|number| !before.contains(number));
    (said, made.expect("the pane that -e made"))
}

#[test]
fn e_opens_a_tab_that_runs_a_command_and_with_wait_ends_with_its_code_and_with_close_leaves_a_failed_one_until_return_is_pressed() {
    let fixture = Fixture::new("family-e-cmd");

    // Without a flag the tab is opened and the verb ends at once; the tab is named after the command, or by --name.
    let said = fixture.cursio(&["-e", "--name", "mine", "cmd", "--", "/c", "echo", "plain"]);
    assert_eq!((said.code, said.out.as_str(), said.err.as_str()), (0, "", ""), "{said:?}");
    let listed = fixture.cursio(&["tab", "ls"]);
    assert!(listed.out.starts_with("tab ") && listed.out.contains(" (mine): panes "), "{listed:?}");
    let tab = listed.out.split_whitespace().nth(1).expect("the number of the tab").to_string();
    assert_eq!(fixture.cursio(&["tab", "close", &tab]).code, 0);

    // With --wait the pane ends with the program, and the verb with the code of the program; the pane stays listed, ended, with what it wrote.
    let (said, pane) = opened(&fixture, &["--wait", "--timeout", "60", "cmd", "--", "/c", "exit", "3"]);
    assert_eq!((said.code, said.out.as_str(), said.err.as_str()), (3, "", ""), "{said:?}");
    assert_eq!(exited(&fixture, pane), Some(3));
    let (said, pane) = opened(&fixture, &["--wait", "--timeout", "60", "cmd", "--", "/c", "echo", "hi"]);
    assert_eq!((said.code, said.out.as_str(), said.err.as_str()), (0, "", ""), "{said:?}");
    assert_eq!(exited(&fixture, pane), Some(0));
    assert!(fixture.screen(pane).lines().any(|row| row.trim_end() == "hi"), "what the program wrote: {}", fixture.screen(pane));

    // A program that is still at it when the time is up: 124, and the pane runs on until it is closed.
    let (said, pane) = opened(&fixture, &["--wait", "--timeout", "2", "ping", "--", "-n", "60", "127.0.0.1"]);
    assert_eq!((said.code, said.out.as_str()), (124, ""), "{said:?}");
    assert_eq!(said.err, format!("cursio: the program in pane {pane} is still running\n"), "{said:?}");
    assert_eq!(exited(&fixture, pane), None);
    assert_eq!(fixture.cursio(&["close", &pane.to_string()]).code, 0);

    // What cannot be asked is said, and opens nothing.
    let before = fixture.cursio(&["ps"]).out;
    let said = fixture.cursio(&["-e", "--timeout", "5", "cmd"]);
    assert_eq!((said.code, said.out.as_str(), said.err.as_str()), (2, "", "cursio: --timeout goes with --wait\n"), "{said:?}");
    let said = fixture.cursio(&["-e", "--close", "--wait", "cmd"]);
    assert_eq!((said.code, said.out.as_str()), (2, ""), "{said:?}");
    assert_eq!(said.err, "cursio: --close does not go with --wait: --wait ends the tab with the program, whatever its code\n", "{said:?}");
    let said = fixture.cursio(&["-e"]);
    assert_eq!((said.code, said.out.as_str()), (2, ""), "{said:?}");
    assert_eq!(said.err, "cursio: -e wants a command to run (cursio -e COMMAND, with its arguments after --)\n", "{said:?}");
    let said = fixture.cursio(&["-e", "--nope", "cmd"]);
    assert_eq!((said.code, said.out.as_str()), (2, ""), "{said:?}");
    assert!(said.err.contains("is not an option of this command (the arguments of the command go after --: cursio -e ls -- -la)"), "{said:?}");
    assert_eq!(fixture.cursio(&["ps"]).out, before, "nothing was opened");

    // With --close a program that failed says how, and the tab stays until Return is pressed; then the pane ends with the code of the program.
    let (said, pane) = opened(&fixture, &["--close", "cmd", "--", "/c", "exit", "4"]);
    assert_eq!((said.code, said.out.as_str(), said.err.as_str()), (0, "", ""), "{said:?}");
    fixture.shows(pane, "[ended with code 4: press Return to close this tab]");
    assert_eq!(exited(&fixture, pane), None, "it waits for Return");
    let said = fixture.cursio(&["keys", &pane.to_string(), "enter"]);
    assert_eq!((said.code, said.out.as_str(), said.err.as_str()), (0, "", ""), "{said:?}");
    assert_eq!(ends(&fixture, pane), 4);

    // A program that went well is to end the pane at once (and a window closes the tab with it: NEEDS A WINDOW).
    let (said, pane) = opened(&fixture, &["--close", "cmd", "--", "/c", "echo", "fine"]);
    assert_eq!((said.code, said.out.as_str(), said.err.as_str()), (0, "", ""), "{said:?}");
    within(Duration::from_secs(60), "the program to write fine", || fixture.screen(pane).lines().any(|row| row.trim_end() == "fine").then_some(()));
    // The line that `-e --close` types ends in `) else exit` (`CMD_CLOSE`, src/control/open.rs): `cmd` reads an `& exit` after the block as a part of the `if`, so a good
    // run was skipped past it and the shell was at its prompt again, in a tab that stayed. The test of that line (`end_tests`) runs it with `cmd /c`, which ends by itself, and cannot see it.
    assert_eq!(ends(&fixture, pane), 0, "the pane of a program that went well ends with its 0");
}

#[test]
fn e_in_powershell_ends_with_the_code_of_the_program_and_with_close_ends_the_pane_of_a_good_run_at_once_and_a_failed_one_when_return_is_pressed() {
    let fixture = Fixture::in_shell("family-e-powershell", "powershell");

    let (said, pane) = opened(&fixture, &["--wait", "--timeout", "90", "cmd", "--", "/c", "exit", "3"]);
    assert_eq!((said.code, said.out.as_str(), said.err.as_str()), (3, "", ""), "{said:?}");
    assert_eq!(exited(&fixture, pane), Some(3));

    // A program that went well ends the pane with 0 (a window closes the tab with it: NEEDS A WINDOW).
    let (said, pane) = opened(&fixture, &["--close", "cmd", "--", "/c", "echo", "fine"]);
    assert_eq!((said.code, said.out.as_str(), said.err.as_str()), (0, "", ""), "{said:?}");
    assert_eq!(ends(&fixture, pane), 0);

    // One that failed says how and waits for Return, and the pane ends with its code.
    let (said, pane) = opened(&fixture, &["--close", "cmd", "--", "/c", "exit", "4"]);
    assert_eq!((said.code, said.out.as_str(), said.err.as_str()), (0, "", ""), "{said:?}");
    fixture.shows(pane, "[ended with code 4: press Return to close this tab]");
    assert_eq!(exited(&fixture, pane), None, "it waits for Return");
    let said = fixture.cursio(&["keys", &pane.to_string(), "enter"]);
    assert_eq!((said.code, said.out.as_str(), said.err.as_str()), (0, "", ""), "{said:?}");
    assert_eq!(ends(&fixture, pane), 4);
}

#[test]
fn e_asks_the_server_what_the_tab_runs_and_types_the_line_for_it_where_the_shell_of_the_one_who_runs_it_is_another() {
    // The tabs of the server are PowerShell's; the one who runs the verb has `SHELL` set to another, as a person in Git Bash (which sets it) or in `cmd` has it.
    let fixture = Fixture::in_shell("family-e-mismatch", "powershell");
    let bash = r"C:\Program Files\Git\bin\bash.exe";
    let cmd = system_shell("cmd").to_string_lossy().into_owned();
    for shell in [bash.to_string(), cmd] {
        let before = exits(&fixture).len();
        let words = ["-e", "--wait", "--timeout", "90", "cmd", "--", "/c", "exit", "3"];
        let said = Cli::start(fixture.home(), &words, None, &[("SHELL", &shell)]).finish(Duration::from_secs(120));
        // Mended (this line said that the line of the other shell was typed into the PowerShell tab, which does not run it, so that `-e --wait` was at its end only when the time was up, and it was
        // filed as a fault): `-e --wait` spells what it types for the shell that `pty::user_shell` names in its own environment, asks the server what the tab runs, as `run` does (`started`,
        // src/control/run_verb.rs), and where that is another shell it closes the tab and opens it again with the line spelt for that one (`opened_for_its_shell`, src/control/open.rs).
        // The program runs, and `-e --wait` ends with its code.
        assert_eq!((said.code, said.out.as_str(), said.err.as_str()), (3, "", ""), "{shell}: {said:?}");
        let panes = exits(&fixture);
        assert_eq!(panes.len(), before + 1, "{shell}: the tab that was opened for the other shell is closed, and one is left");
        assert_eq!(panes.last().expect("the pane that -e made").1, Some(3), "{shell}: the program ran");
    }
}

#[test]
fn run_asks_the_server_what_the_pane_runs_and_types_the_line_for_it_where_the_shell_of_the_one_who_runs_it_is_another() {
    // The same mismatch as for -e: the pane is PowerShell's and the command line has `SHELL` of Git Bash or of `cmd`. A run sets it right and says what the command wrote.
    let fixture = Fixture::in_shell("family-run-mismatch", "powershell");
    let bash = r"C:\Program Files\Git\bin\bash.exe";
    let cmd = system_shell("cmd").to_string_lossy().into_owned();
    for shell in [bash.to_string(), cmd] {
        let words = ["run", "--timeout", "90", "--", "cmd", "/c", "echo", "hello"];
        let said = Cli::start(fixture.home(), &words, None, &[("SHELL", &shell)]).finish(Duration::from_secs(120));
        assert_eq!((said.code, said.out.as_str(), said.err.as_str()), (0, "hello\n", ""), "{shell}: {said:?}");
        let words = ["run", "--timeout", "90", "--", "cmd", "/c", "exit", "3"];
        let said = Cli::start(fixture.home(), &words, None, &[("SHELL", &shell)]).finish(Duration::from_secs(120));
        assert_eq!((said.code, said.out.as_str(), said.err.as_str()), (3, "", ""), "{shell}: {said:?}");
        assert_eq!(fixture.cursio(&["ps"]).out, "no panes\n", "{shell}: the pane of a run is closed when it ends");
    }
}
