//! The first run: which of the coding agents are on this Mac, and what each one said of itself (its version, and whether it is signed in).
//! How each stands in a word (the first screen's dots) is the model of how each agent is (`agents_health`), read through
//! `welcome::plan::Dot::of_row`; this file keeps no word of its own for it.
//!
//! Whether a program is here is a few `stat` calls. What it says of itself (`--version`, and where it has a way to say it,
//! whether it is signed in) is asked in the background, with a time limit, once for every agent in a session: a program that
//! hangs is given up on and the window never waits for it. Nothing here reads or keeps a token: signing in is the agent's own,
//! done in a terminal pane, and a file that says "signed in" is looked at for its size, never opened.
//!
//! The logic is plain functions on plain values, tested against tables; only `probe_in_background` and `run_within` touch
//! the machine, and their tests run stand-in programs of their own, never an agent. A scripted run says `CURSIO_PATH_ONLY`, and
//! then only the programs on its own `PATH` count (`agents::search_dirs`): it is only ever the stand-ins that are run.

use crate::agents;
use crate::catalogue::{self, SaidProgram};
use crate::vendors::first_hour::Reads;
use crate::welcome::{self, Agent, Standing};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

// ---- what is known of an agent -------------------------------------------------------------------------------------

/// What asking an agent's program found out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Probe {
    /// Not asked yet, or being asked.
    Pending,
    /// It answered in time: what it said its version is, and whether it is signed in where it can say (`None` where it cannot).
    Answered { version: Option<String>, signed_in: Option<bool> },
    /// It did not answer in time.
    Silent,
    /// Its program is here and cannot be run: it did not start, or it ended in a way that no program that runs does (a code of the shell for a program that cannot be run or is not
    /// found, which is what a script ends with when the Node that it asks for is not there, or the end that a signal makes). The reason, in words that go after a colon.
    Broken(String),
    /// The person said which program starts this agent (`[agent_program]`): the row says whether that file is there, and nothing of what the person wrote is run, asked or given to the
    /// person's shell while the first screen looks. The Thread that starts is what runs it.
    NotAsked,
}

/// One agent, as the first run shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub agent: Agent,
    /// Whether it is here: its program was found where programs are looked for, or the person's own shell finds it.
    pub here: bool,
    /// Where its program was found, where it was found by looking (what the person's shell finds has no path here).
    pub program: Option<PathBuf>,
    pub probe: Probe,
    /// How its hooks stand.
    pub hooks: Standing,
}

/// The rows now: where each program is (quick: a few `stat` calls) and how each one's hooks stand (a file read each). What the
/// programs say of themselves is `Pending`, or what the session already knows. An agent whose program the person said (`lines`, the table `[agent_program]` of the config) is here by that
/// program and by no other, and is never asked (`Probe::NotAsked`).
pub fn rows(lines: &BTreeMap<String, String>) -> Vec<Row> {
    rows_in(&agents::search_dirs_within(), shared(), lines)
}

/// `rows` over the folders and the session that are given: a test hands in its own.
fn rows_in(dirs: &[PathBuf], session: &Known, lines: &BTreeMap<String, String>) -> Vec<Row> {
    // What the session kept of a file that is gone from the disk is let go: it may be put back as another build, and it is asked when it is.
    if let Ok(mut known) = session.lock() {
        known.retain(|_, kept| kept.program.exists());
    }
    let known = session.lock().map(|known| known.clone()).unwrap_or_default();
    // Where the program is that the person said for each agent: the line is read as the first Thread reads it (`catalogue::said_program`), and never run.
    let said: HashMap<Agent, SaidProgram> = Agent::all().iter().map(|agent| (*agent, catalogue::said_program(lines, agent.spec().key, dirs))).collect();
    // The agents whose program is the file of a line are here, and the ones whose line names a file that is not there are not, whatever the PATH has of that name: their hooks stand by that, as
    // they stand by a program that is found or is not.
    let named = |wanted: fn(&SaidProgram) -> bool| -> Vec<&'static str> { Agent::all().iter().filter(|agent| said.get(*agent).is_some_and(wanted)).map(|agent| agent.word()).collect() };
    let (running, gone) = (named(|said| matches!(said, SaidProgram::At(_))), named(|said| matches!(said, SaidProgram::Gone)));
    let mut rows: Vec<Row> = welcome::look(&running, &gone, dirs)
        .into_iter()
        .map(|entry| match said.get(&entry.agent) {
            Some(SaidProgram::At(file)) => Row { agent: entry.agent, here: true, program: Some(file.clone()), probe: Probe::NotAsked, hooks: entry.standing },
            // The line names a file that is not there: the program of the card on the PATH is no stand-in for it, as it is none for the Thread that would start.
            Some(SaidProgram::Gone) => Row { agent: entry.agent, here: false, program: None, probe: Probe::NotAsked, hooks: entry.standing },
            _ => {
                let program = agents::find(entry.agent.word(), dirs);
                // What the session kept is the answer of the file that gave it: an agent that is at another file now is asked afresh.
                let probe = program.as_deref().and_then(|file| kept_of(&known, entry.agent, file)).unwrap_or(Probe::Pending);
                Row { agent: entry.agent, here: program.is_some(), program, probe, hooks: entry.standing }
            }
        })
        .collect();
    one_row_for_one_program(&mut rows, crate::vendors::cursor::kind::is_grok_here());
    // The agents that are here come first, as they are the ones to be done something about; each group keeps its order.
    rows.sort_by_key(|row| !row.here);
    rows
}

/// Cursor Agent and Grok are one program where Grok Build's updater has run (`one`: `vendors::cursor::kind::is_grok_here`): the first screen shows it once, as Grok, and Continue sets one agent up.
/// What Cursor's own folders hold is left as it is; the row is only not drawn.
fn one_row_for_one_program(rows: &mut Vec<Row>, one: bool) {
    if one {
        rows.retain(|row| row.agent != Agent::Cursor);
    }
}

/// What a look at the Mac made now (`now`) changes in the rows that the card has: an agent that was not here and is takes its whole row from the look, where it stands, and so does one that is
/// here at another file than the card had (a path that was mended, a copy that is first on the PATH now): its program is that file, and it is asked afresh. A row that stands on the line that the
/// person said for the program (`Probe::NotAsked`), or did, is taken from the look whichever way it moved, a file that is there no more as well, and when the line is put in or taken out though the
/// file is the same: the look at one file is exact, where a folder that did not answer is no word that a program is gone. No other row changes (an agent that was here stays, and so does one that
/// the look does not find; the order stays, as it does when the person's shell finds one).
pub fn take_in(rows: &mut [Row], now: Vec<Row>) {
    for fresh in now {
        let Some(row) = rows.iter_mut().find(|row| row.agent == fresh.agent) else { continue };
        let (was_said, is_said) = (row.probe == Probe::NotAsked, fresh.probe == Probe::NotAsked);
        let moved = row.here != fresh.here || row.program != fresh.program || was_said != is_said;
        if moved && (fresh.here || was_said || is_said) {
            *row = fresh;
        }
    }
}

// ---- how to tell that an agent is signed in ------------------------------------------------------------------------

/// What says that an agent is signed in, without reading anything it keeps secret: a slice of its card (`vendors::first_hour::SignedIn`).
pub use crate::vendors::first_hour::SignedIn as Check;

/// What says that an agent is signed in: its card says.
pub fn check_of(agent: Agent) -> Check {
    agent.spec().first_screen.signed_in
}

/// How an agent ended when it was asked something.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ran {
    Ended { code: Option<i32>, first_line: String },
    TimedOut,
    Failed,
}

/// Whether an agent is signed in, from what its check found: a file or a variable says yes; its command says yes or no; and
/// nothing else says anything, for not finding a file is not finding that it is signed out (its secrets may be in the Keychain).
pub fn signed_in_from(check: &Check, var_set: &dyn Fn(&str) -> bool, file_there: &dyn Fn(&str) -> bool, command: Option<&Ran>) -> Option<bool> {
    if check.vars.iter().any(|name| var_set(name)) || check.files.iter().any(|file| file_there(file)) {
        return Some(true);
    }
    match command {
        Some(Ran::Ended { code: Some(0), .. }) => Some(true),
        Some(Ran::Ended { code: Some(1), .. }) => Some(false),
        _ => None,
    }
}

/// `signed_in_from`, for a card that names how the WORDS of its status command are read (`Check::reads`): such a command ends 0 whether the person is signed in or
/// not, so the exit code says nothing and the words decide. `command` is how it ended and what it said, whole; a command that did not end with 0, or ran out of time,
/// says nothing. A file or a variable that says yes comes first, as it does there. A card that says nothing of the words is read by the exit code, as it always was.
pub fn signed_in_said(check: &Check, var_set: &dyn Fn(&str) -> bool, file_there: &dyn Fn(&str) -> bool, command: Option<(&Ran, &str)>) -> Option<bool> {
    if check.reads == Reads::ExitCode {
        return signed_in_from(check, var_set, file_there, command.map(|(ran, _)| ran));
    }
    if check.vars.iter().any(|name| var_set(name)) || check.files.iter().any(|file| file_there(file)) {
        return Some(true);
    }
    match command {
        Some((Ran::Ended { code: Some(0), .. }, said)) => check.reads.says(said),
        _ => None,
    }
}

/// Whether an agent's program says that it is signed in: a file or a variable of its card that says yes ends the question (the program is not run), else its own
/// status command is run, within `SIGN_IN_WITHIN`, and read as the card says. None where nothing says, where the card has no command and no file or variable, and where the
/// program says nothing it is known to mean. What it printed is read and let go: it may name an account, and nothing keeps it.
#[cfg(any(test, test_support))]
pub fn ask_signed_in(check: &Check, program: &Path, home: Option<&Path>) -> Option<bool> {
    ask_signed_in_where(check, program, &|file: &str| sign_in_file_there(home, file))
}

/// `ask_signed_in` for an agent of the cards, with its files looked for where that agent reads them (`sign_in_file_of`): the first run, the list of the agents and the catalogue ask this one.
pub fn ask_signed_in_of(agent: Agent, program: &Path, home: Option<&Path>) -> Option<bool> {
    ask_signed_in_where(&check_of(agent), program, &sign_in_file_of(agent, home))
}

/// The question of `ask_signed_in`, with the files of the check looked for by `file_there`.
fn ask_signed_in_where(check: &Check, program: &Path, file_there: &dyn Fn(&str) -> bool) -> Option<bool> {
    // A file or a variable that already says "signed in" is enough: the agent's own command is not asked.
    if signed_in_from(check, &env_is_set, file_there, None) == Some(true) {
        return Some(true);
    }
    ask_status(check, program, &env_is_set, file_there)
}

fn ask_status(check: &Check, program: &Path, var_set: &dyn Fn(&str) -> bool, file_there: &dyn Fn(&str) -> bool) -> Option<bool> {
    let asked = check.command.map(|args| run_said(program, args, limit(SIGN_IN_WITHIN)));
    signed_in_said(check, var_set, file_there, asked.as_ref().map(|(ran, said)| (ran, said.as_str())))
}

// ---- asking a program, with a time limit ---------------------------------------------------------------------------

/// How much of what a program says is kept: a version is a line.
const ASKED_AT_MOST: usize = 16 * 1024;

/// Runs `program args` with no input and no terminal, in a group of its own, and gives up on it after `within`: the group is
/// ended, and what is left behind by it with it. What it said first is kept. The probes ask with `run_said`, which says why a program did not start; the tests of the group and of the
/// time ask with this.
#[cfg(any(test, test_support))]
pub fn run_within(program: &Path, args: &[&str], within: Duration) -> Ran {
    run_said(program, args, within).0
}

/// `run_within`, and with it what the program said on its output, whole as far as `ASKED_AT_MOST` (nothing for a program that did not end in time; for one that did not start, why it did not).
pub fn run_said(program: &Path, args: &[&str], within: Duration) -> (Ran, String) {
    let mut command = crate::os_exec::command(program);
    command.args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).env("TERM", "dumb").env("NO_COLOR", "1");
    // An agent that is a script of Node or Bun asks `env` for it, and an app from the Dock has a PATH with neither (`catalogue::path_for_agent_at`).
    if let Some(path) = crate::catalogue::path_for_agent_at(program) {
        command.env("PATH", path);
    }
    // The agent is asked as it is in the person's own terminal: with the folders that they moved its files to, which a window that was opened from the Dock does not have (`moved_homes`), or its answer
    // is the one of its default folder (signed out, for a person who is signed in). The probes run on threads of their own and never the one that draws, so the shell is waited for where it is still being asked.
    command.envs(crate::moved_homes::moved_for(crate::moved_homes::START_PATIENCE));
    // A program with no terminal of its own cannot disturb ours, and its group can be ended whole.
    crate::os_process::lead_session(&mut command);
    let mut child = match command.spawn() {
        Ok(child) => child,
        Err(error) => return (Ran::Failed, crate::io_words::why_not_run(program.display(), &error)),
    };
    let pid = child.id() as crate::os_process::Pid;
    let reader = crate::gitops::drain(child.stdout.take(), ASKED_AT_MOST);
    let deadline = Instant::now() + within;
    let exited = loop {
        if crate::catalogue::has_exited_unreaped(pid) {
            break true;
        }
        if Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(20));
        } else {
            break false;
        }
    };
    // Whatever the group still has is ended before `child` is reaped (so `pid` cannot have been reused by the OS):
    // a program that has gone and left one holding the pipe would keep the reader.
    // `child` has not been waited on yet, so `pid` is still the number of the group that `lead_session` made of it.
    let _ = crate::os_process::kill_hard_group(pid);
    let status = if exited {
        child.wait().ok()
    } else {
        let _ = child.kill();
        let _ = child.wait();
        None
    };
    match status {
        None => (Ran::TimedOut, String::new()),
        Some(status) => {
            // A program that has gone and left a process of a session of its own on the output (a daemon): the group does not
            // reach that one, so what it said is taken after a short wait and the reader is let go.
            let said = reader.take(Instant::now() + crate::gitops::GRACE);
            let said = String::from_utf8_lossy(&said.bytes).into_owned();
            let ran = Ran::Ended {
                code: status.code(),
                first_line: said
                    .lines()
                    .map(|line| line.chars().filter(|ch| !ch.is_control()).collect::<String>())
                    .map(|line| line.trim().to_string())
                    .find(|line| !line.is_empty())
                    .unwrap_or_default()
                    .chars()
                    .take(80)
                    .collect(),
            };
            (ran, said)
        }
    }
}

/// How long the program is given to say its version, and to say whether it is signed in.
const VERSION_WITHIN: Duration = Duration::from_secs(5);
const SIGN_IN_WITHIN: Duration = Duration::from_secs(8);

/// What a person's window waits is not what a test waits: on a Mac that is building and running tests at once, starting a program
/// can take seconds (every start is looked at by the system's security software), and a program that is slow to start is not a
/// hung one. The tests ask what the program says, not how fast it starts, so they are given six times as long.
fn limit(real: Duration) -> Duration {
    if cfg!(any(test, test_support)) { real * 6 } else { real }
}

/// How long the first screen waits for `program` to say its version: `VERSION_WITHIN`, and for a script shim on Windows the longer time that the list of
/// agents gives it (`catalogue::version_within_for`), for the first start of a shim takes seconds there and a slow one was shown as silent (fix358).
/// `windows` is the system, given and not read, so that a test asks for both.
fn version_bound(program: &Path, windows: bool) -> Duration {
    crate::catalogue::version_within_for(program, windows, VERSION_WITHIN)
}

/// What an agent's program says of itself: its version, and whether it is signed in. A program that does not answer in time is
/// `Silent`, and is not asked anything else; one that cannot be run is `Broken` and is not asked either, for what a program that fell over says to a question is no answer to it.
pub fn probe(agent: Agent, program: &Path, home: Option<&Path>) -> Probe {
    probe_with(agent, program, |_| ask_signed_in_of(agent, program, home))
}

/// Setup needs an answer from the program. Keep the existing shortcut for local hints,
/// but a file or variable alone cannot confirm that a session still works.
fn setup_probe(agent: Agent, program: &Path, home: Option<&Path>) -> Probe {
    probe_with(agent, program, |runs| {
        if !runs {
            return None;
        }
        let check = check_of(agent);
        if signed_in_from(&check, &env_is_set, &sign_in_file_of(agent, home), None).is_some() {
            return None;
        }
        ask_status(&check, program, &|_| false, &|_| false)
    })
}

fn probe_with(agent: Agent, program: &Path, status: impl FnOnce(bool) -> Option<bool>) -> Probe {
    let (version, runs) = match ask_version(agent.spec().version_args, program) {
        Ok(ran) => ran,
        Err(stopped) => return stopped,
    };
    let signed_in = status(runs);
    // A program that did not end its version with 0 has not shown that it runs, and its status command that ended with 1 is as likely a program that fell over as one that is signed
    // out: it says nothing then, which is not that the person is signed out (a file or a variable that says yes, and a status that ended 0, still do).
    let signed_in = if runs { signed_in } else { signed_in.filter(|signed_in| *signed_in) };
    Probe::Answered { version, signed_in }
}

/// The first half of `probe`: the program is asked its version, with the word that the card gives for it (`version_args`: Grok's reference lists `grok version`; a card that says none is asked with
/// `--version`, as every agent was). `Ok` is a program that ran, with the version where it said one and whether it ended with 0; `Err` is `Silent` or `Broken`, the two ends that `probe` goes no further after.
fn ask_version(version_args: Option<&[&str]>, program: &Path) -> Result<(Option<String>, bool), Probe> {
    ask_version_within(version_args, program, limit(version_bound(program, cfg!(windows))))
}

/// `ask_version`, with the time it waits for the answer given.
fn ask_version_within(version_args: Option<&[&str]>, program: &Path, within: Duration) -> Result<(Option<String>, bool), Probe> {
    let words = version_args.unwrap_or(&["--version"]);
    let (ran, said) = run_said(program, words, within);
    match ran {
        Ran::TimedOut => Err(Probe::Silent),
        Ran::Failed => Err(Probe::Broken(tr_f!("it could not be run: {}", said))),
        Ran::Ended { code, .. } if could_not_run(code) => Err(Probe::Broken(how_it_ended(code))),
        Ran::Ended { code, first_line } => Ok(((code == Some(0) && !first_line.is_empty()).then_some(first_line), code == Some(0))),
    }
}

/// The reason of a program that is here and cannot be run (`Probe::Broken`) for a screen that has said already that it cannot be run: the words that begin it, `it could not be run:`, are left off, so that the
/// two lines do not say the same twice. Any other reason (it ended with a code, it did not answer in time) says what no line before it does, and is given whole, as is a reason that has nothing after those words.
pub fn broken_cause(why: &str) -> &str {
    let said_already = tr_f!("it could not be run: {}", "");
    match why.strip_prefix(said_already.as_str()) {
        Some(cause) if !cause.trim().is_empty() => cause,
        _ => why,
    }
}

/// Whether a program that was found runs, and nothing else: the page of the agents asks this of each program that it lists (`catalogue_ask_runs`) so that it says `Installed` only of one that did,
/// and says why of one that did not. `Ok` is a program that ran, with the version where it said one; `Err` is why it did not, in words that go after a colon: it could not be run (what the
/// system said of it, `io_words::why_not_run`, or how it ended), or it did not answer in the time that a program is given for its version. Nothing is asked of it but its version, within five seconds.
pub fn runs(version_args: Option<&[&str]>, program: &Path) -> Result<Option<String>, String> {
    runs_within(version_args, program, limit(version_bound(program, cfg!(windows))))
}

/// `runs`, with the time it waits for the answer given: a test that hangs a program does not wait for the real one.
fn runs_within(version_args: Option<&[&str]>, program: &Path, within: Duration) -> Result<Option<String>, String> {
    match ask_version_within(version_args, program, within) {
        Ok((version, _)) => Ok(version),
        Err(Probe::Broken(why)) => Err(why),
        Err(_) => Err(tr_f!("it did not answer in {}", crate::elapsed::span(within.as_secs()))),
    }
}

/// Whether the way a program ended says that it could not run at all, and not that it ran and said no: the codes of the shell for a program that cannot be run (126) and for one that is not
/// found (127: a script whose `env` has no Node ends so), a program that a signal ended (no code), and on Windows the status that the system gives a program that crashed or could not be loaded.
fn could_not_run(code: Option<i32>) -> bool {
    match code {
        None | Some(126 | 127) => true,
        Some(code) => cfg!(windows) && (code as u32) >> 28 == 0xC,
    }
}

/// How a program that could not run ended, as a reason: `it ended with exit code 127: a program that it needs was not found`. The two codes of the shell say what to look for (a script of
/// Node or Bun, whose interpreter is not there, ends with 127), and any other is the number.
fn how_it_ended(code: Option<i32>) -> String {
    match code {
        Some(127) => tr!("it ended with exit code 127: a program that it needs was not found").to_string(),
        Some(126) => tr!("it ended with exit code 126: it is not allowed to run").to_string(),
        Some(code) => tr_f!("it ended with exit code {}", crate::acp::exit_words(code)),
        None => tr!("it ended").to_string(),
    }
}

fn env_is_set(name: &str) -> bool {
    std::env::var_os(name).is_some_and(|value| !value.is_empty())
}

/// The fewest bytes a file can have and still be a sign-in: `{}` and `[]` have two, an empty file none.
const FEWEST_BYTES_OF_A_SIGN_IN: u64 = 3;

/// Whether `file` under `home` is there, for what a check wants of it: a sign that the agent is signed in. This is the ONE place that
/// decides it (the first run, the agents' cards and `cursio agent list` all ask it). Only the size of the file is looked at, it is
/// never opened. Several agents (pi among them) write their `auth.json` as `{}`, or leave it empty, at their first start, before
/// anyone has signed in, so a file of fewer than three bytes says nothing, and a bigger one says what it always did. A file that is
/// not there says nothing either (it does not say "signed out": the secret may be in the Keychain, see `signed_in_from`), and neither
/// does a folder where the file should be, or no home folder at all.
pub fn sign_in_file_there(home: Option<&Path>, file: &str) -> bool {
    home.is_some_and(|home| is_a_sign_in(&crate::os_paths::below(home, file)))
}

/// Whether the file at `path` is a sign-in by what it is and how big it is (`sign_in_file_there`): a file, with at least `FEWEST_BYTES_OF_A_SIGN_IN` in it.
fn is_a_sign_in(path: &Path) -> bool {
    let found = std::fs::metadata(path).ok();
    found.is_some_and(|found| found.is_file() && found.len() >= FEWEST_BYTES_OF_A_SIGN_IN)
}

/// `sign_in_file_there` for a file of this card's check, looked for where the agent reads it. A card that says its sign-in stands in the agent's own folder (`VendorSpec::sign_in_is_in_its_folder`)
/// has the files of that folder (`default_home_rel` and a name below it) looked for in `folder`: the one the agent READS, which the person may have moved with a variable of its card. What stands in
/// the default folder is not what an agent that reads another one reads (a file that the agent left before the move says nothing of the sign-in that it has now), and a sign-in in the moved folder is
/// found. Every other file, and every other card, is looked for below `home`, as `sign_in_file_there` does. This is the one place that says so, for the first run, the agents' cards and `cursio agent list` alike.
pub fn sign_in_file_in(card: &crate::vendors::VendorSpec, folder: Option<&Path>, home: Option<&Path>, file: &str) -> bool {
    let inside = card.sign_in_is_in_its_folder().then(|| file.strip_prefix(card.default_home_rel).and_then(|rest| rest.strip_prefix('/'))).flatten();
    match (inside, folder) {
        (Some(name), Some(folder)) => is_a_sign_in(&crate::os_paths::below(folder, name)),
        _ => sign_in_file_there(home, file),
    }
}

/// What looks for the files of `agent`'s sign-in check as a person's own terminal would run the agent: `sign_in_file_in`, with the folder that the agent reads below `home` or, where the person moved it with
/// a variable of its card (the process's own, else the one that their login shell exports: `moved_homes`), the one the variable names. With no home folder and no moved folder, no file is there.
pub fn sign_in_file_of(agent: Agent, home: Option<&Path>) -> impl Fn(&str) -> bool + use<> {
    let card = agent.spec();
    let moved = card.config_env_vars.iter().any(|name| crate::moved_homes::var_os(name).is_some_and(|way| !way.is_empty()));
    let folder = (card.sign_in_is_in_its_folder() && (moved || home.is_some())).then(|| card.home_given(crate::moved_homes::var_os, home.map(Path::to_path_buf)));
    let home = home.map(Path::to_path_buf);
    move |file: &str| sign_in_file_in(card, folder.as_deref(), home.as_deref(), file)
}

// ---- asking them all, once a session -------------------------------------------------------------------------------

/// What the background looks have found, as it is found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Found {
    /// What a program said of itself.
    Probed(Agent, Probe),
    /// Its program is not where programs are looked for, but the person's own shell finds it.
    ByShell(Agent),
    /// Nothing more is coming.
    Done,
}

/// What the session has found of each agent, kept for the session (`Asking::real`).
fn shared() -> &'static Known {
    static KNOWN: std::sync::OnceLock<Known> = std::sync::OnceLock::new();
    KNOWN.get_or_init(|| Arc::new(Mutex::new(HashMap::new())))
}

#[cfg(any(test, test_support))]
fn cache() -> &'static Mutex<HashMap<Agent, Kept>> {
    shared()
}

/// What the session kept of one agent: the answer of its program and the file that gave it. The answer is that file's own, so the same agent at another file (a path that was mended, a copy that
/// is first on the PATH now, the one that the person's shell has) is asked afresh, and a success of the file that was there is never the word for the one that is.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Kept {
    program: PathBuf,
    probe: Probe,
}

/// What the session kept of `agent` when it was kept of this very `program`, and is an answer.
fn kept_of(known: &HashMap<Agent, Kept>, agent: Agent, program: &Path) -> Option<Probe> {
    known.get(&agent).filter(|kept| kept.program == program && kept.probe != Probe::Pending).map(|kept| kept.probe.clone())
}

/// Forgets what the session kept of an agent, so that it is asked again: the person may have signed in, or mended the program, outside Cursio, and a card that checks the agent again must
/// not be answered by what was true before (the first run's review, `welcome_ui::steps`). The tests of the probes ask twice too.
pub fn forget(agent: Agent) {
    forget_in(shared(), agent);
}

/// `forget` for the session that is given: the tests keep their own.
fn forget_in(session: &Known, agent: Agent) {
    if let Ok(mut known) = session.lock() {
        known.remove(&agent);
    }
}

/// Asks the programs that were found what they say of themselves, and the person's own shell for those that were not, all in
/// the background and never on the thread that draws: a few at a time (`MOST_AT_ONCE`), the agents used lately first, so that one that hangs holds up nothing but its own answer and a
/// Mac with many agents is not made to start them all at once. `tell` is called from the threads, as an answer comes; the last thing it is told is `Done`. What the session already knows is
/// told at once.
pub fn probe_in_background(rows: &[Row], tell: impl Fn(Found) + Send + Sync + 'static) {
    let asking = Asking { program: Arc::new(setup_probe), ..Asking::real() };
    probe_in_background_with(rows, crate::procinfo::home(), asking, tell);
}

/// `probe_in_background`, with the home folder that the sign-in files are looked for under given and not taken from the environment: a
/// test gives a folder of its own, so that what it finds does not depend on whose Mac it runs on (`None`: no home, so no file there).
#[cfg(any(test, test_support))]
fn probe_in_background_at(rows: &[Row], home: Option<PathBuf>, tell: impl Fn(Found) + Send + Sync + 'static) {
    probe_in_background_with(rows, home, Asking::real(), tell);
}

/// The most programs that the first look has started at once. A Mac that starts a dozen programs for the first time is slow to start each of them (the system looks at every start), and a
/// program that waits for its turn is no hung one: the time that it is given begins when it is started. The others wait for a place, in the order of `used_lately_first`.
const MOST_AT_ONCE: usize = 4;

/// What asks the person's own shell which of some programs it has, and where.
type AskShell = Arc<dyn Fn(&[String]) -> agents::ShellHas + Send + Sync>;
/// What asks a program what it says of itself (`probe`).
type AskProgram = Arc<dyn Fn(Agent, &Path, Option<&Path>) -> Probe + Send + Sync>;
/// When an agent was last used, as far as its own folder says.
type LastUsed = Arc<dyn Fn(Agent) -> Option<SystemTime> + Send + Sync>;
/// What the session has found of each agent, and of which file.
type Known = Arc<Mutex<HashMap<Agent, Kept>>>;
/// What is told of the look as it goes (`Found`).
type Tell = Arc<dyn Fn(Found) + Send + Sync>;

/// What the first look asks with, each given by the caller so that a test hands in its own: no shell, program, folder or answer of the computer that runs it is used. The person's own shell, a
/// program, when an agent was last used, and what the session already knows.
#[derive(Clone)]
struct Asking {
    shell: AskShell,
    program: AskProgram,
    used: LastUsed,
    known: Known,
}

impl Asking {
    /// The real ones: the person's login shell, the program itself, the agent's own folder and the answers that the session keeps.
    fn real() -> Asking {
        Asking { shell: Arc::new(agents::ask_login_shell_patiently), program: Arc::new(probe), used: Arc::new(last_used), known: shared().clone() }
    }
}

/// When an agent was last used, as far as its own folder says (what it keeps there is written as it is used): none where it has no folder, and none in a test, which does not depend on whose
/// Mac it runs on.
fn last_used(agent: Agent) -> Option<SystemTime> {
    if cfg!(any(test, test_support)) {
        return None;
    }
    agent.spec().last_used()
}

/// `asks` in the order that they are asked: the agents used most lately first, then those that nothing is known of, each of the two in the order it came (the cards').
fn used_lately_first(mut asks: Vec<(Agent, PathBuf)>, used: &dyn Fn(Agent) -> Option<SystemTime>) -> Vec<(Agent, PathBuf)> {
    asks.sort_by_cached_key(|(agent, _)| std::cmp::Reverse(used(*agent)));
    asks
}

/// `probe_in_background_at`, with what it asks with given as well (`Asking`).
fn probe_in_background_with(rows: &[Row], home: Option<PathBuf>, asking: Asking, tell: impl Fn(Found) + Send + Sync + 'static) {
    let tell: Tell = Arc::new(tell);
    let known = asking.known.lock().map(|known| known.clone()).unwrap_or_default();
    let mut to_ask: Vec<(Agent, PathBuf)> = Vec::new();
    // The program that the person said for an agent is not run while the card looks, and the person's shell is not asked for the card's own program in its place (`Probe::NotAsked`).
    let rows: Vec<&Row> = rows.iter().filter(|row| row.probe != Probe::NotAsked).collect();
    for row in &rows {
        let agent = row.agent;
        let Some(program) = row.program.clone() else { continue };
        if let Some(probe) = kept_of(&known, agent, &program) {
            tell(Found::Probed(agent, probe));
            continue;
        }
        to_ask.push((agent, program));
    }
    let missing: Vec<String> = rows.iter().filter(|row| !row.here).map(|row| row.agent.word().to_string()).collect();
    let by_shell = {
        let (tell, home, asking) = (tell.clone(), home.clone(), asking.clone());
        std::thread::spawn(move || {
            // The login shell's own PATH is the person's, not the scripted run's: it would find the agents of the Mac.
            let only_path = std::env::var_os("CURSIO_PATH_ONLY").is_some_and(|value| !value.is_empty());
            if missing.is_empty() || only_path {
                return;
            }
            let has = (asking.shell)(&missing);
            // In the order of the names, so that what is told does not depend on the order of a set.
            let mut found: Vec<&String> = has.found.iter().collect();
            found.sort();
            let named: Vec<(Agent, &String)> = found.into_iter().filter_map(|word| Some((Agent::of_program(word)?, word))).collect();
            for (agent, _) in &named {
                tell(Found::ByShell(*agent));
            }
            // A program that the shell gave a way to is asked what it says of itself, as one that the folders had is (a few at a time, the agents used lately first), with the answer kept for the
            // session; a name alone (an alias, a function) is only found, and its row says no more than that.
            let mut by_way: Vec<(Agent, PathBuf)> = Vec::new();
            for (agent, word) in named {
                let Some(way) = has.ways.get(word) else { continue };
                if let Some(kept) = asking.known.lock().ok().and_then(|known| kept_of(&known, agent, way)) {
                    tell(Found::Probed(agent, kept));
                    continue;
                }
                by_way.push((agent, way.clone()));
            }
            ask_a_few_at_a_time(used_lately_first(by_way, &*asking.used), home, &asking, &tell);
        })
    };
    let pool = {
        let (tell, home, asking) = (tell.clone(), home.clone(), asking.clone());
        std::thread::spawn(move || ask_a_few_at_a_time(used_lately_first(to_ask, &*asking.used), home, &asking, &tell))
    };
    std::thread::spawn(move || {
        let _ = pool.join();
        let _ = by_shell.join();
        tell(Found::Done);
    });
}

/// Asks the programs of `order`, `MOST_AT_ONCE` at a time: each of the workers takes the next one of the list when it is done with its own, so that a program that hangs is a place that is
/// held for its time and no more. It ends when the last answer is told.
fn ask_a_few_at_a_time(order: Vec<(Agent, PathBuf)>, home: Option<PathBuf>, asking: &Asking, tell: &Tell) {
    let places = MOST_AT_ONCE.min(order.len());
    let list = Arc::new(Mutex::new(std::collections::VecDeque::from(order)));
    let workers: Vec<std::thread::JoinHandle<()>> = (0..places)
        .map(|_| {
            let (list, home, asking, tell) = (list.clone(), home.clone(), asking.clone(), tell.clone());
            std::thread::spawn(move || {
                // The lock is let go of before the program is asked.
                while let Some((agent, program)) = list.lock().ok().and_then(|mut list| list.pop_front()) {
                    ask_and_tell(&asking, agent, &program, home.as_deref(), &*tell);
                }
            })
        })
        .collect();
    for worker in workers {
        let _ = worker.join();
    }
}

/// `ask` of each of `items`, `MOST_AT_ONCE` at a time, and the answers in the order of the items: one that hangs holds its own place for its time and not the ones behind it. The first look tells
/// each answer as it comes (`ask_a_few_at_a_time`); this is for a caller that wants them all together, the Agents page asking the status commands of the agents that are here.
pub fn asked_a_few_at_a_time<T: Send, R: Send>(items: Vec<T>, ask: impl Fn(T) -> R + Sync) -> Vec<R> {
    let places = MOST_AT_ONCE.min(items.len());
    let waiting = Mutex::new(items.into_iter().enumerate().collect::<std::collections::VecDeque<_>>());
    let answers: Mutex<Vec<(usize, R)>> = Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..places {
            scope.spawn(|| {
                // The lock is let go of before the program is asked.
                while let Some((at, item)) = waiting.lock().ok().and_then(|mut waiting| waiting.pop_front()) {
                    let answer = ask(item);
                    if let Ok(mut answers) = answers.lock() {
                        answers.push((at, answer));
                    }
                }
            });
        }
    });
    let mut answers = answers.into_inner().unwrap_or_default();
    answers.sort_by_key(|(at, _)| *at);
    answers.into_iter().map(|(_, answer)| answer).collect()
}

/// Asks the program of `agent` what it says of itself, keeps the answer for the rest of the session, with the file that gave it, and tells it. A program that could not be run is not kept: the
/// person may mend it (install the Node that it asks for) and open the screen again, and a session that remembered the failure would show it until Cursio is quit.
fn ask_and_tell(asking: &Asking, agent: Agent, program: &Path, home: Option<&Path>, tell: &dyn Fn(Found)) {
    let probe = (asking.program)(agent, program, home);
    if !matches!(probe, Probe::Broken(_))
        && let Ok(mut known) = asking.known.lock()
    {
        known.insert(agent, Kept { program: program.to_path_buf(), probe: probe.clone() });
    }
    tell(Found::Probed(agent, probe));
}

// ---- what a button does ----------------------------------------------------------------------------------------

/// The command that installs an agent, to be shown and copied: never run by Cursio. None where there is no way that is known to
/// be right. It is the first line of the agent's card (`VendorSpec::install`), the one every place that tells a person how to get the agent
/// starts with: this screen, the Thread's band of an agent that is not installed, and the Agents page. None on Windows for an agent whose card
/// says it has no native way there, or says where to look instead of giving a line (`vendors::windows::install_here`): a line that does not give a
/// working agent is not offered, and the words that stand in its place are `get_it`'s.
pub fn install_line(agent: Agent) -> Option<&'static str> {
    crate::vendors::windows::install_here(agent.spec()).first().map(|way| way.line)
}

/// What is typed into a terminal pane to sign in: the agent's own program, and the way it has to be told. The person goes through
/// it there; Cursio sees nothing of it.
pub fn sign_in_line(agent: Agent) -> String {
    // The card holds it (`VendorSpec::sign_in`): Claude Code, Codex, Cursor Agent, OpenCode and Grok have a command for it, and the others ask on their
    // first screen or have a command inside (`/login`), so what is typed for them is the program.
    agent.spec().sign_in.to_string()
}

/// What a person does on the agent's own screen when the card sends a way of the sign-in of its Thread to a terminal (`SignInRoute::AtTerminal` names the ways whose page ends in a code, and a Thread has no
/// place to paste it; the words are the card's, said under each of those ways and under no other): the instruction, in the words that the two places that offer the sign-in share, which are the sentence of Settings, Agents
/// (`settings_sign_in_words`) and the line under `Sign in` on the card of the Thread (`thread_sign_in_words`). Each adds what is its own, where the person is afterwards. None for a card whose
/// Thread signs itself in, and for one that has no line to run.
pub fn code_words(spec: &crate::vendors::VendorSpec) -> Option<&'static str> {
    use crate::vendors::VendorId;
    if !spec.sign_in_route.any_at_terminal() || spec.sign_in.is_empty() {
        return None;
    }
    Some(match spec.id {
        // Its own screen lists `Paste a token manually` among the ways to log in, which is where a one-time code goes.
        VendorId::Devin => tr!("choose \"Paste a token manually\" if the browser shows a code, paste it there"),
        // What its first screens ask, as its card SAW them on a real 0.68.0 with no sign-in (`vendors/gemini.rs`): whether to trust the folder, and then how to authenticate, with Google, a Gemini API key and Vertex AI. The card
        // does not say what to press, so the words do not either: the screen asks, and the person answers it.
        VendorId::Gemini => tr!("answer what it asks (whether to trust the folder, then how to sign in: Google, a Gemini API key or Vertex AI), paste the code from the browser if it asks"),
        // What its first screen asks with no sign-in, as its card SAW it (`vendors/antigravity.rs`, 1.5.14): `You are currently not signed in`, `Select login method` with Google OAuth and a Google Cloud project.
        VendorId::Antigravity => tr!("answer what it asks (how to sign in: Google OAuth, or a Google Cloud project), paste the code from the browser if it asks"),
        // `grok login` of 1.0.106 is a device flow, SEEN in a real run on 2026-12-08 (an empty home, nothing signed in): it prints a link and `Confirm this code in your browser: XXXX-XXXX` and waits for the page, so no
        // code is pasted anywhere; the person opens the page and confirms the code that the program printed (the card's route is the terminal because that code is printed there).
        VendorId::Grok => tr!("open the page it shows and confirm the code it prints"),
        _ => tr!("sign in there, paste the code from the browser if it asks"),
    })
}

/// What Settings, Agents says that `Sign in` does for an agent whose card sends it to a terminal: the same instruction (`code_words`), and the line that is run.
pub fn settings_sign_in_words(spec: &crate::vendors::VendorSpec) -> Option<String> {
    let what = code_words(spec)?;
    Some(tr_f!("Sign in opens {name}\u{2019}s own screen in a tab: {what} ({command}).", name = spec.display_name, what = what, command = spec.sign_in))
}

/// What the card of a sign-in in a Thread says under `Sign in` for an agent whose card sends it to a terminal: the same instruction (`code_words`), and that the person is back in the Thread once
/// they are done (a first screen goes on after the sign-in, so they quit it).
pub fn thread_sign_in_words(spec: &crate::vendors::VendorSpec) -> Option<String> {
    let (name, what) = (spec.display_name, code_words(spec)?);
    Some(if spec.sign_in_is_first_screen() {
        tr_f!("Opens {name}\u{2019}s own screen: {what}, quit it, and you are back here.", name = name, what = what)
    } else {
        tr_f!("Opens {name}\u{2019}s own screen: {what}, and you are back here.", name = name, what = what)
    })
}

/// What the card of a sign-in in a Thread says under the way that opens the agent's own screen, BEFORE the person goes there, where the agent is known to refuse some accounts there (his A1273: Gemini CLI's
/// `Log in with Google` ends for a personal Google account in Google's refusal, while the browser says that the sign-in went well). The way stays: Google's own sentence is about `Gemini Code Assist for individuals`,
/// and an account of a company or of Google Cloud may still pass. None for every other card.
pub fn thread_sign_in_warning(spec: &crate::vendors::VendorSpec) -> Option<String> {
    (spec.id == crate::vendors::VendorId::Gemini).then(|| {
        tr!("Google says Gemini CLI is no longer supported for Gemini Code Assist for individuals (a personal Google account). A Google Workspace or Google Cloud account may still sign in.").to_string()
    })
}

/// What a card of a sign-in, and the page of the agent in Settings, say once the agent's own screen refused the account (`sign_in_refused`): Google's sentence as Google's, with its address, and what is left
/// to do, in the words that both places share. Empty for a card that has no refusal to tell. Google's sentence is the agent's own screen's and stays as it printed it. Where the screen failed the sign-in
/// for another reason (a network that was down, an account that needs a project), the agent's own words of it stand in place of Google's, with the ways that do not go through the sign-in on its screen.
pub fn refused_words(spec: &crate::vendors::VendorSpec) -> Vec<String> {
    match spec.id {
        crate::vendors::VendorId::Gemini => match crate::sign_in_refused::said(spec.id) {
            // Another failure of the sign-in, printed on the agent's own screen: its own words, and the ways that do not go through that sign-in.
            Some(said) => vec![
                tr_f!("{name} says: \u{201c}{said}\u{201d}", name = spec.display_name, said = said),
                tr!("Try signing in again, or use a Gemini API key or Vertex AI.").to_string(),
            ],
            None => {
                let said = tr_f!("Google says: \u{201c}{said}\u{201d}", said = crate::vendors::gemini::INDIVIDUALS_REFUSED_SAYS);
                std::iter::once(said).chain(refused_ways(spec)).collect()
            }
        },
        _ => Vec::new(),
    }
}

/// What is left to do once the agent's provider has refused the account (`refused_words`), in the one sentence that every place says: the other ways in for the same agent, and the agent that Google
/// names. None for a card that has no refusal to tell. The words of a Thread whose start ended in the refusal (`Engine::account_refused`) carry it under Google's sentence.
pub fn refused_ways(spec: &crate::vendors::VendorSpec) -> Option<String> {
    (spec.id == crate::vendors::VendorId::Gemini).then(|| {
        tr!("A Gemini API key or Vertex AI still works, and so does Antigravity, the agent Google names: Settings, Agents has it, with its install line where it is not installed.").to_string()
    })
}

// ---- when no agent is here ----------------------------------------------------------------------------------------------

/// The word on the control beside each of those lines, the one that the Agents page and the card of a Thread that is not installed have for the
/// same lines (`fix164`, t8): it types the line into a new Terminal tab and leaves its Return to the person. Cursio runs nothing. Its name for a
/// script is `agent-install-terminal-ID` in all three places, and it is drawn only where the agent's card has a line.
pub const INSTALL_IN_A_TERMINAL: &str = tr_const!("Install in a terminal");

/// Names in a sentence: `A`, `A and B`, `A, B and C`, with the `and` of the window's language (`A и B`).
pub fn and_list(names: &[&str]) -> String {
    match names {
        [] => String::new(),
        [only] => (*only).to_string(),
        [first @ .., last] => tr_f!("{first} and {last}", first = first.join(", "), last = last),
    }
}

/// How each agent that has a known way is installed, in the order the rows are in. These lines are only ever shown; the person runs one, in a terminal of their own.
/// The Thread's band of an agent that is not installed shows them with `get_it`, which has the words of an agent that has none beside them; this is the lines of it, for the tests.
#[cfg(any(test, test_support))]
pub fn install_lines() -> Vec<(Agent, &'static str)> {
    Agent::all().iter().copied().filter_map(|agent| install_line(agent).map(|line| (agent, line))).collect()
}

/// What an agent that is not installed is shown in the place of its install line, in the band of its Thread: a line to
/// copy, or, where its card has no line that is known to be right for the system and says where to look instead, those words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GetIt {
    /// A command: shown whole, and typed into a terminal by a button when the person asks (never run).
    Line(&'static str),
    /// A sentence that says where to look: nothing is typed from it. It may quote the line that an agent's own page gives for a system whose shell Cursio does not know (Droid's `irm ... | iex` is
    /// PowerShell's, and the tab that a button opens on a PC is not known to be PowerShell's); a card that has no such line names an address and holds no command.
    Words(&'static str),
}

/// What an agent is shown to get it on the system `windows` says: its first line, else the words its card has for the system, else nothing.
/// `windows` is the system, given and not read, so that a test asks for both.
pub fn get_it_for(agent: Agent, windows: bool) -> Option<GetIt> {
    let spec = agent.spec();
    match crate::vendors::windows::install_for(spec, windows).first() {
        Some(way) => Some(GetIt::Line(way.line)),
        None => spec.windows.words().filter(|_| windows).map(GetIt::Words),
    }
}

/// What an agent is shown to get it on this system (`get_it_for`).
pub fn get_it(agent: Agent) -> Option<GetIt> {
    get_it_for(agent, cfg!(windows))
}

/// The one sentence that stands beside the line that gets `agent` (`InstallWay::note`: the Node that dsh's npm line needs), on the system `windows` says: the note of its FIRST way there, which is
/// the one line the first screen and the band of a Thread show. None where that way has nothing to add, and where no line is shown for that system (words stand there, or nothing), for the sentence
/// is about the line. The text is English, as a card keeps it, and the place that draws it asks `tr!` for it. `windows` is given and not read, so that a test asks for both.
pub fn install_note_for(agent: Agent, windows: bool) -> Option<&'static str> {
    crate::vendors::windows::install_for(agent.spec(), windows).first().map(|way| way.note).filter(|note| !note.is_empty())
}

/// The sentence beside the install line on this system (`install_note_for`).
pub fn install_note(agent: Agent) -> Option<&'static str> {
    install_note_for(agent, cfg!(windows))
}

/// The sentence beside the way of `agent` whose line is `line`, wherever that way stands in its list: the Agents page shows every way, and each says what IT needs (Claude Code's second way on a
/// Mac is npm's, which needs a Node.js that its first line, `curl`, does not). None for a line the card does not have, and for a way with nothing to add.
pub fn install_note_of_line(agent: Agent, line: &str) -> Option<&'static str> {
    agent.spec().install.iter().find(|way| way.line == line).map(|way| way.note).filter(|note| !note.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(windows)]
    mod on_windows;

    // The words of a status command that ends 0 either way, and the stand-ins that are asked it.
    mod sign_in_words;
    mod script_agents;
    // An agent that only the person's own shell finds, asked by the way the shell gave.
    mod by_shell;
    // A program that is here and cannot be run, and the sign-in that nothing can be said of then.
    mod broken;
    // The reason that the first screen says under the line that says a program cannot be run.
    mod broken_cause;
    // A Mac with many agents: a few programs are asked at a time, the agents used lately first.
    mod many_agents;
    // A program that is asked its version and nothing else, for the page of the agents: it ran, or why it did not.
    mod runs;
    // The folders that the person moved an agent's files to are given to the agent when it is asked.
    mod moved_folders;
    // An agent that the person signed in to, or mended, outside Cursio: what the session kept of it is let go and its program is asked again.
    mod forgotten;
    // What the session kept of an agent is the answer of the file that gave it: another file is asked afresh.
    mod program_changed;
    // An agent whose program the person said (`[agent_program]`) is here by that file and by no other, and nothing the line says is run while the screen looks.
    mod program_said;

    #[test]
    fn one_program_that_has_two_names_has_one_row_on_the_first_screen() {
        let row = |agent: Agent| Row { agent, here: true, program: None, probe: Probe::Pending, hooks: Standing::Done };
        let mut rows = vec![row(Agent::Claude), row(Agent::Cursor), row(Agent::Grok)];
        one_row_for_one_program(&mut rows, false);
        assert_eq!(rows.len(), 3, "two files, two agents");
        one_row_for_one_program(&mut rows, true);
        assert_eq!(rows.iter().map(|row| row.agent).collect::<Vec<_>>(), [Agent::Claude, Agent::Grok], "one file: Cursor Agent is Grok");
    }

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("cursio-firstrun-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// A program of this test's own: a shell script, never an agent. Staged by `testkit::stage`, which says how it is whole
    /// under its name and why no other thread's `fork` holds it open for writing when this returns.
    #[cfg(unix)]
    fn stand_in(dir: &Path, name: &str, body: &str) -> PathBuf {
        crate::testkit::stage::executable(&dir.join(name), format!("#!/bin/sh\n{body}\n"))
    }

    /// `stand_in` for a test that runs on both systems: the script `body` on a Unix (the text that `stand_in` stages, staged as it stages it), and on Windows the lines `windows` of a batch file
    /// `NAME.cmd` (`stage_windows::program`). The path that comes back is the program's: `dir/name` on a Unix, `dir/name.cmd` on Windows.
    fn stand_in_for(dir: &Path, name: &str, body: &str, windows: &str) -> PathBuf {
        crate::testkit::stage_windows::program(dir, name, &format!("#!/bin/sh\n{body}\n"), windows)
    }

    /// The lines of the batch file that stands in for Codex on Windows: `--version` says its version, `login` says that nobody is signed in and ends with 1, and any other word is no answer.
    const CODEX_WINDOWS: &str = "if \"%~1\"==\"--version\" goto version\nif \"%~1\"==\"login\" goto login\nexit /b 0\n:version\necho codex-cli 9.9.9\nexit /b 0\n:login\necho Not logged in\nexit /b 1";

    /// The lines of a batch file that waits for half a minute and says nothing, as `sleep 30` does.
    const WAITS_WINDOWS: &str = "ping -n 31 127.0.0.1 >nul";

    #[test]
    fn a_file_or_a_variable_says_signed_in_and_only_the_agents_own_command_says_not() {
        let check = Check { files: &["a/auth.json"], vars: &["AGENT_KEY"], command: Some(&["status"]), ..Check::NOTHING };
        let (none_set, none_there) = (|_: &str| false, |_: &str| false);
        let ended = |code: Option<i32>| Ran::Ended { code, first_line: String::new() };
        assert_eq!(signed_in_from(&check, &|name| name == "AGENT_KEY", &none_there, None), Some(true));
        assert_eq!(signed_in_from(&check, &none_set, &|file| file == "a/auth.json", None), Some(true));
        // They win over a command that says no (an API key is a way to be signed in, whatever `status` says).
        assert_eq!(signed_in_from(&check, &|_| true, &none_there, Some(&ended(Some(1)))), Some(true));
        assert_eq!(signed_in_from(&check, &none_set, &none_there, Some(&ended(Some(0)))), Some(true));
        assert_eq!(signed_in_from(&check, &none_set, &none_there, Some(&ended(Some(1)))), Some(false));
        // Not finding a file says nothing, and neither does a command that failed, was not understood or hung.
        assert_eq!(signed_in_from(&check, &none_set, &none_there, None), None);
        for said in [ended(Some(2)), ended(Some(127)), ended(None), Ran::TimedOut, Ran::Failed] {
            assert_eq!(signed_in_from(&check, &none_set, &none_there, Some(&said)), None, "{said:?}");
        }
        let nothing = Check::NOTHING;
        assert_eq!(signed_in_from(&nothing, &|_| true, &|_| true, Some(&ended(Some(0)))), Some(true));
    }

    #[test]
    fn every_agent_has_a_check_a_sign_in_that_starts_with_its_program_and_an_install_that_is_only_shown() {
        for &agent in Agent::all() {
            let check = check_of(agent);
            // Nothing that is looked for is a path out of the home folder, and no file is a folder of the agent's secrets.
            assert!(check.files.iter().all(|file| !file.starts_with('/') && !file.contains("..")), "{agent:?}");
            assert!(sign_in_line(agent).starts_with(agent.word()), "{agent:?}: {}", sign_in_line(agent));
            if let Some(line) = install_line(agent) {
                assert!(line.starts_with("curl ") || line.starts_with("npm ") || line.starts_with("bun "), "{line}");
            }
        }
        // Where there is a command for the state of the sign-in it is only a question.
        assert_eq!(check_of(Agent::Claude).command, Some(&["auth", "status"][..]));
        assert_eq!(check_of(Agent::Codex).command, Some(&["login", "status"][..]));
        // No agent has no line on any system now (dsh and Hermes Agent were the last two: Grok had none until its card named the npm package of the registry's entry, mended to that deliberate change on 2026-11-19;
        // dsh and Hermes Agent have one since the real look of 2026-11-21, the npm line of the package and the installer of the agent's own address);
        // on Windows an agent whose card says it has no native way has none either (`vendors::windows`,
        // `build180` t1; no card says it since `build228` t1b: Codex and OpenCode are native there), nor has one whose card says where to look in the place of a line
        // (mended to the new fact, `build264` item 1: Cursor Agent, for which `get_it` has those words), so there the count is those, if any, and no one else.
        let no_line_there = if cfg!(windows) {
            Agent::all().iter().filter(|agent| agent.spec().windows.way == crate::vendors::windows::Way::NeedsWsl || agent.spec().windows.install_words.is_some()).count()
        } else {
            0
        };
        // Mended to the new fact (the Antigravity card, item 4): the twelfth card holds the installer line that its program was put on a Mac with; on Windows Antigravity is counted in `no_line_there` with Cursor Agent,
        // for it says where to look in the place of a line. Mended again (the real look of 2026-11-21, item 4): dsh and Hermes Agent hold a line, so the two that were counted before are no more; on Windows
        // Hermes Agent joins the cards that say where to look.
        assert_eq!(Agent::all().iter().filter(|agent| install_line(**agent).is_none()).count(), no_line_there);
    }

    #[test]
    fn the_two_places_that_offer_a_sign_in_at_the_terminal_say_the_same_words_and_name_the_same_line() {
        use crate::vendors::VendorId;
        for card in VendorId::ALL {
            let spec = card.spec();
            let agent = Agent::from(card);
            if !spec.sign_in_route.any_at_terminal() {
                assert!(
                    code_words(spec).is_none() && settings_sign_in_words(spec).is_none() && thread_sign_in_words(spec).is_none(),
                    "{card:?}: an agent whose Thread signs itself in has no words of an own screen to paste a code on"
                );
                continue;
            }
            let what = code_words(spec).expect("a card that signs in at the terminal says what to do there");
            let (settings, thread) = (settings_sign_in_words(spec).expect("Settings says it"), thread_sign_in_words(spec).expect("the Thread's card says it"));
            let own = format!("{}\u{2019}s own screen", spec.display_name);
            for (place, words) in [("Settings' sentence", settings.as_str()), ("the Thread's card", thread.as_str())] {
                assert!(words.contains(what) && words.contains(&own), "{card:?}: {place} says what to do on the agent's own screen, as the other does: {words}");
            }
            // The line that Settings shows and runs there, and that the Thread runs at the terminal of its pane (`acp/tests/sign_in_route.rs` reads it from `Out::Login`) is the card's one `sign_in`.
            assert_eq!(sign_in_line(agent), spec.sign_in, "{card:?}");
            assert!(settings.contains(&format!("({})", spec.sign_in)), "{card:?}: {settings}");
        }
    }

    #[test]
    fn the_card_of_a_thread_says_under_sign_in_what_the_agents_own_screen_is_for_and_how_the_person_is_back() {
        use crate::vendors::VendorId;
        let words = |card: VendorId| thread_sign_in_words(card.spec());
        assert_eq!(
            words(VendorId::Grok).as_deref(),
            // Mended to the new fact: the card of Grok is called Grok Build since it is one program with Cursor Agent (`vendors/grok.rs`). And mended to the new fact again: `grok login` of 1.0.106 is a device flow (a real run of
            // 2026-12-08), so the line says to open the page and confirm the code that is printed, and not to paste one.
            Some("Opens Grok Build\u{2019}s own screen: open the page it shows and confirm the code it prints, and you are back here.")
        );
        // Devin's own screen takes a one-time code as a token that is pasted.
        assert_eq!(
            words(VendorId::Devin).as_deref(),
            Some("Opens Devin\u{2019}s own screen: choose \"Paste a token manually\" if the browser shows a code, paste it there, and you are back here.")
        );
        // A first screen goes on after the sign-in: the person quits it to come back.
        for card in [VendorId::Gemini, VendorId::Antigravity] {
            let line = words(card).expect("a card that signs in at the terminal");
            assert!(line.ends_with(", quit it, and you are back here."), "{card:?}: {line}");
        }
        for card in [VendorId::Codex, VendorId::Droid, VendorId::Claude, VendorId::Cursor, VendorId::OpenCode, VendorId::Pi, VendorId::Omp, VendorId::Dsh, VendorId::Hermes] {
            assert_eq!(words(card), None, "{card:?} signs in as it did");
        }
    }

    #[test]
    fn the_first_screen_gives_a_script_shim_on_windows_the_time_of_the_list_for_its_version_and_any_other_program_its_own() {
        use crate::catalogue::SHIM_VERSION_WITHIN;
        for shim in ["bin/agent.cmd", "bin/AGENT.BAT", "bin/cursor-agent.ps1"] {
            assert_eq!(version_bound(Path::new(shim), true), SHIM_VERSION_WITHIN, "{shim} on Windows");
        }
        for program in ["bin/agent.exe", "bin/agent", "bin/agent.cmd.exe"] {
            assert_eq!(version_bound(Path::new(program), true), VERSION_WITHIN, "{program} on Windows");
        }
        // A Mac and a Linux give those endings no meaning: every program there, a script too, is given the first screen's own time.
        for program in ["bin/agent.cmd", "bin/agent.bat", "bin/agent.ps1", "bin/agent.exe", "bin/agent"] {
            assert_eq!(version_bound(Path::new(program), false), VERSION_WITHIN, "{program} on a Mac");
        }
    }

    #[test]
    fn what_a_program_says_is_its_first_line_and_how_it_ended() {
        let dir = temp("run");
        let says = stand_in_for(&dir, "says", "printf '\\n  agent 1.2.3 (build 9)  \\nsecond line\\n'", "echo.\necho   agent 1.2.3 (build 9)  \necho second line");
        assert_eq!(run_within(&says, &[], limit(VERSION_WITHIN)), Ran::Ended { code: Some(0), first_line: "agent 1.2.3 (build 9)".into() });
        let no = stand_in_for(&dir, "no", "echo not logged in; exit 1", "echo not logged in\nexit /b 1");
        assert_eq!(run_within(&no, &[], limit(VERSION_WITHIN)), Ran::Ended { code: Some(1), first_line: "not logged in".into() });
        let args = stand_in_for(&dir, "args", "echo \"$1 $2\"", "echo %~1 %~2");
        assert_eq!(run_within(&args, &["auth", "status"], limit(VERSION_WITHIN)), Ran::Ended { code: Some(0), first_line: "auth status".into() });
        assert_eq!(run_within(&dir.join("not-there"), &[], Duration::from_secs(1)), Ran::Failed);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[cfg(unix)]
    #[test]
    fn a_program_that_hangs_is_given_up_on_with_what_it_left_behind() {
        let dir = temp("hang");
        let hangs = stand_in(&dir, "hangs", "sleep 30");
        // One that leaves a child holding its output open is not waited for either, when it is gone.
        let leaves = stand_in(&dir, "leaves", "sleep 30 &\necho hello");
        // One that says nothing and waits for input is given none.
        let reads = stand_in(&dir, "reads", "read line; echo got-$line");
        // The system holds the first run of a program back, one at a time over the whole Mac, and what a probe waits for comes after that: in
        // a queue of fresh programs these three took 25.7 s, with nothing wrong in the probe. The two that end by themselves are run once
        // first (nothing to read, their output shut, so that what `leaves` leaves behind holds nothing open) and the clock starts after that.
        // `hangs` is given up on in 300 ms whenever it starts, which is the answer the test wants, so it is not run first.
        crate::testkit::stage::first_run(&leaves);
        crate::testkit::stage::first_run(&reads);
        let started = Instant::now();
        assert_eq!(run_within(&hangs, &[], Duration::from_millis(300)), Ran::TimedOut);
        assert_eq!(run_within(&leaves, &[], limit(VERSION_WITHIN)), Ran::Ended { code: Some(0), first_line: "hello".into() });
        assert_eq!(run_within(&reads, &[], limit(VERSION_WITHIN)), Ran::Ended { code: Some(0), first_line: "got-".into() });
        // The two that leave a sleep of thirty seconds behind: not waiting for them is being well under that.
        assert!(started.elapsed() < crate::testkit::slack_below(Duration::from_secs(25), Duration::from_secs(30)), "{:?}", started.elapsed());
        let _ = std::fs::remove_dir_all(dir);
    }

    // Stays on Unix: what the program leaves behind made a session of its own with `setsid`, as a daemon does, and that is what the test is of; a Windows has no session to make.
    #[cfg(unix)]
    #[test]
    fn a_program_that_leaves_a_process_of_its_own_on_its_output_is_not_waited_for() {
        use std::process::Command;
        // The one above leaves its child in its own group, which is ended with it. This one leaves one that made a session of its
        // own (as a daemon does), which the group does not reach, and that keeps the output open.
        if Command::new("perl").args(["-e", "1"]).status().is_err() {
            println!("SKIPPED: there is no perl here");
            return;
        }
        let dir = temp("daemon");
        let leaves = stand_in(&dir, "daemon", "echo hello\nperl -MPOSIX -e 'exit 0 if fork(); POSIX::setsid(); sleep 12'");
        // Never run yet, and the system holds the first run of a program back, one at a time over the whole Mac: its 10 s and the 9 s
        // below are for what the probe waits for, not for that queue. It is run once here, with its output shut (so that what it leaves
        // holds nothing open), and the run that is timed is not its first.
        crate::testkit::stage::first_run(&leaves);
        let began = Instant::now();
        assert_eq!(run_within(&leaves, &[], Duration::from_secs(10)), Ran::Ended { code: Some(0), first_line: "hello".into() });
        assert!(began.elapsed() < crate::testkit::slack_below(Duration::from_secs(9), Duration::from_secs(12)), "the probe waited for what the program left running: {:?}", began.elapsed());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_probe_asks_the_version_and_for_the_agents_that_can_say_it_whether_they_are_signed_in() {
        let dir = temp("probe");
        let home = temp("probe-home");
        // Stands in for Codex: `login status` says no, with exit 1.
        let codex = stand_in_for(&dir, "codex", "case \"$1\" in --version) echo 'codex-cli 9.9.9';; login) echo 'Not logged in'; exit 1;; esac", CODEX_WINDOWS);
        // A person who has OPENAI_API_KEY in the environment is signed in whatever the command says.
        let signed_in = Some(env_is_set("OPENAI_API_KEY"));
        assert_eq!(probe(Agent::Codex, &codex, Some(&home)), Probe::Answered { version: Some("codex-cli 9.9.9".into()), signed_in });
        // Its auth file is there, with something in it (`{}` says nothing): signed in, and the command is not even asked.
        put(&home, ".codex/auth.json", A_SIGN_IN);
        let asked_file = dir.join("asked");
        let logs = stand_in_for(&dir, "codex2", &format!("echo \"$1\" >> {}; echo v1", asked_file.display()), &format!(">> \"{}\" echo %~1\necho v1", asked_file.display()));
        assert_eq!(probe(Agent::Codex, &logs, Some(&home)), Probe::Answered { version: Some("v1".into()), signed_in: Some(true) });
        assert_eq!(std::fs::read_to_string(&asked_file).unwrap().trim(), "--version", "only the version was asked");
        // An agent with no way to say it is found, and its version known.
        let pi = stand_in_for(&dir, "pi", "echo 'pi 0.5'", "echo pi 0.5");
        assert_eq!(probe(Agent::Pi, &pi, Some(&home)), Probe::Answered { version: Some("pi 0.5".into()), signed_in: None });
        // One that hangs is silent, and nothing more is asked of it; one that cannot be run is broken, and says why (mended to the new fact: it was `Silent` and the row showed it as installed).
        let hangs = stand_in_for(&dir, "hung", "sleep 30", WAITS_WINDOWS);
        assert_eq!(probe_with_limit(Agent::Pi, &hangs, Duration::from_millis(300)), Probe::Silent);
        assert!(matches!(probe(Agent::Pi, &dir.join("not-there"), None), Probe::Broken(why) if !why.is_empty()));
        let _ = std::fs::remove_dir_all(dir);
        let _ = std::fs::remove_dir_all(home);
    }

    /// What an agent that has been signed in to keeps in its file: forty bytes, and never a real token.
    const A_SIGN_IN: &str = r#"{"stand_in":"0123456789012345678901234"}"#;

    /// Puts `bytes` in `file` under `home`, and the folders on the way.
    fn put(home: &Path, file: &str, bytes: &str) {
        let path = home.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, bytes).unwrap();
    }

    #[test]
    fn a_file_of_fewer_than_three_bytes_is_not_a_sign_in() {
        assert_eq!(A_SIGN_IN.len(), 40);
        let dir = temp("empty-file");
        let home = temp("empty-file-home");
        let pi = stand_in_for(&dir, "pi", "echo 'pi 0.5'", "echo pi 0.5");
        let says = |signed_in| Probe::Answered { version: Some("pi 0.5".into()), signed_in };
        // pi writes its `auth.json` as `{}` when it first starts, before anyone has signed in: that says nothing, and neither does a
        // file with nothing in it, or `[]`.
        for empty in ["", "{}", "[]"] {
            put(&home, ".pi/agent/auth.json", empty);
            assert_eq!(probe(Agent::Pi, &pi, Some(&home)), says(None), "{empty:?}");
        }
        // A file with something in it says it, and it is not opened to find out.
        put(&home, ".pi/agent/auth.json", A_SIGN_IN);
        assert_eq!(probe(Agent::Pi, &pi, Some(&home)), says(Some(true)));
        // Codex has a command for it, and an empty file does not keep it from being asked, as no file at all does not (this one says no).
        let asked_file = dir.join("asked");
        let codex = stand_in_for(
            &dir,
            "codex",
            &format!("echo \"$1\" >> '{}'; case \"$1\" in --version) echo 'codex-cli 9.9.9';; login) echo 'Not logged in'; exit 1;; esac", asked_file.display()),
            &format!(">> \"{}\" echo %~1\n{CODEX_WINDOWS}", asked_file.display()),
        );
        put(&home, ".codex/auth.json", "");
        // A person who has OPENAI_API_KEY in the environment is signed in whatever the file and the command say.
        let key = env_is_set("OPENAI_API_KEY");
        let codex_says = Probe::Answered { version: Some("codex-cli 9.9.9".into()), signed_in: Some(key) };
        assert_eq!(probe(Agent::Codex, &codex, Some(&home)), codex_says);
        let asked = std::fs::read_to_string(&asked_file).unwrap();
        assert_eq!(asked.lines().collect::<Vec<_>>(), if key { vec!["--version"] } else { vec!["--version", "login"] });
        let _ = std::fs::remove_dir_all(dir);
        let _ = std::fs::remove_dir_all(home);
    }

    /// `probe`, with a shorter time to say the version, for a test that does not want to wait for the real one.
    fn probe_with_limit(agent: Agent, program: &Path, within: Duration) -> Probe {
        match run_within(program, &["--version"], within) {
            Ran::TimedOut | Ran::Failed => Probe::Silent,
            Ran::Ended { .. } => probe(agent, program, None),
        }
    }

    #[test]
    fn the_rows_say_what_is_here_first_and_what_the_session_knows() {
        let rows = rows(&BTreeMap::new());
        assert_eq!(rows.len(), Agent::all().len());
        // The ones that are here come first.
        let flags: Vec<bool> = rows.iter().map(|row| row.here).collect();
        assert!(flags.windows(2).all(|pair| pair[0] || !pair[1]), "{flags:?}");
        forget(Agent::Pi);
        assert!(cache().lock().unwrap().get(&Agent::Pi).is_none());
    }

    /// Everything that `probe_in_background_at` tells of `row`, in the order it is told, up to `Done`. The sign-in files are looked for
    /// under `home`, a folder of the test's own: under the real home of whoever runs the test the answer would be that person's.
    fn asked_in_the_background(row: &Row, home: &Path) -> Vec<Found> {
        let (tx, rx) = std::sync::mpsc::channel();
        let sender = Mutex::new(tx);
        probe_in_background_at(std::slice::from_ref(row), Some(home.to_path_buf()), move |found| {
            let _ = sender.lock().unwrap().send(found);
        });
        let mut told = Vec::new();
        loop {
            let found = rx.recv_timeout(Duration::from_secs(60)).expect("the last thing told is Done");
            if found == Found::Done {
                return told;
            }
            told.push(found);
        }
    }

    #[test]
    fn what_is_asked_in_the_background_is_told_as_it_comes_and_ends_with_done() {
        let dir = temp("background");
        let home = temp("background-home");
        let pi = stand_in_for(&dir, "pi", "echo 'pi 0.5'", "echo pi 0.5");
        let row = Row { agent: Agent::Pi, here: true, program: Some(pi), probe: Probe::Pending, hooks: Standing::Open };
        forget(Agent::Pi);
        let told = asked_in_the_background(&row, &home);
        assert!(told.contains(&Found::Probed(Agent::Pi, Probe::Answered { version: Some("pi 0.5".into()), signed_in: None })), "{told:?}");
        // The session knows it now: a second look tells it at once.
        let told = asked_in_the_background(&row, &home);
        assert!(matches!(told.first(), Some(Found::Probed(Agent::Pi, _))), "{told:?}");
        forget(Agent::Pi);
        let _ = std::fs::remove_dir_all(dir);
        let _ = std::fs::remove_dir_all(home);
    }

    #[test]
    fn the_background_looks_for_a_sign_in_file_under_the_home_it_is_given_and_nowhere_else() {
        let dir = temp("background-given");
        let home = temp("background-given-home");
        let opencode = stand_in_for(&dir, "opencode", "echo 'opencode 0.5'", "echo opencode 0.5");
        let row = Row { agent: Agent::OpenCode, here: true, program: Some(opencode), probe: Probe::Pending, hooks: Standing::Open };
        let says = |signed_in| Found::Probed(Agent::OpenCode, Probe::Answered { version: Some("opencode 0.5".into()), signed_in });
        // Its file as it is at its first start, `{}`: nobody has signed in.
        put(&home, ".local/share/opencode/auth.json", "{}");
        forget(Agent::OpenCode);
        let told = asked_in_the_background(&row, &home);
        assert!(told.contains(&says(None)), "{told:?}");
        // With something in it, as it is once somebody has: it was this home that was looked in.
        put(&home, ".local/share/opencode/auth.json", A_SIGN_IN);
        forget(Agent::OpenCode);
        let told = asked_in_the_background(&row, &home);
        assert!(told.contains(&says(Some(true))), "{told:?}");
        forget(Agent::OpenCode);
        let _ = std::fs::remove_dir_all(dir);
        let _ = std::fs::remove_dir_all(home);
    }

    #[test]
    fn only_a_file_of_three_bytes_or_more_is_there_for_a_sign_in() {
        let home = temp("file-there");
        let there = |file: &str| sign_in_file_there(Some(&home), file);
        assert!(!there("agent/auth.json"), "a file that is not there says nothing");
        // `{}` and `[]` are what an agent writes before anyone has signed in; the size is all that is looked at.
        for (bytes, is_there) in [("", false), ("{}", false), ("[]", false), ("x", false), ("xx", false), ("xxx", true), (A_SIGN_IN, true)] {
            put(&home, "agent/auth.json", bytes);
            assert_eq!(there("agent/auth.json"), is_there, "{bytes:?}");
        }
        // A folder where the file should be is not a file, whatever size it has.
        std::fs::create_dir_all(home.join("agent/folder.json")).unwrap();
        assert!(!there("agent/folder.json"));
        // With no home folder there is no file.
        assert!(!sign_in_file_there(None, "agent/auth.json"));
        // Every agent that is looked for by a file: what it writes before anyone has signed in is no sign of it, and what it keeps after is.
        let none_set = |_: &str| false;
        for &agent in Agent::all() {
            let check = check_of(agent);
            for file in check.files {
                put(&home, file, "{}");
            }
            assert_eq!(signed_in_from(&check, &none_set, &there, None), None, "{agent:?} with `{{}}`");
            for file in check.files {
                put(&home, file, A_SIGN_IN);
            }
            assert_eq!(signed_in_from(&check, &none_set, &there, None), (!check.files.is_empty()).then_some(true), "{agent:?} with a sign-in");
        }
        let _ = std::fs::remove_dir_all(home);
    }

    #[test]
    fn a_line_to_install_is_known_for_each_agent_that_has_a_way_and_for_no_other() {
        let lines = install_lines();
        let known: Vec<Agent> = Agent::all().iter().copied().filter(|agent| install_line(*agent).is_some()).collect();
        assert_eq!(lines.iter().map(|(agent, _)| *agent).collect::<Vec<_>>(), known);
        // Mended to the new fact (`build263b`): on Windows Claude's card names its npm line, for the first line is `curl ... | bash`, which a PowerShell cannot run.
        let claude_line = if cfg!(windows) { "@anthropic-ai/claude-code" } else { "claude.ai/install.sh" };
        assert!(lines.iter().any(|(agent, line)| *agent == Agent::Claude && line.contains(claude_line)), "{lines:?}");
        // An agent that has no known way is not given a line made up for it: dsh has the npm line of its package everywhere and Hermes Agent the installer of its own address where a Unix shell runs it.
        let hermes = Agent::from(crate::vendors::VendorId::Hermes);
        assert!(lines.iter().any(|(agent, line)| *agent == Agent::Dsh && *line == "npm install -g @deepseek-ai/dsh"), "{lines:?}");
        assert_eq!(lines.iter().any(|(agent, _)| *agent == hermes), !cfg!(windows), "{lines:?}");
        // An agent whose card says where to look in the place of a line (Cursor Agent, Droid, Hermes Agent, Antigravity and Devin CLI, on Windows) has words and no line, in the order of the rows.
        let words_on_windows: Vec<Agent> = Agent::all().iter().copied().filter(|agent| agent.spec().windows.install_words.is_some()).collect();
        let named: Vec<crate::vendors::VendorId> = words_on_windows.iter().map(|agent| agent.id()).collect();
        assert_eq!(
            named,
            [crate::vendors::VendorId::Cursor, crate::vendors::VendorId::Droid, crate::vendors::VendorId::Hermes, crate::vendors::VendorId::Antigravity, crate::vendors::VendorId::Devin],
            "the cards that say where to look, in the order of the rows"
        );
        let shown: Vec<Agent> = Agent::all().iter().copied().filter(|agent| matches!(get_it(*agent), Some(GetIt::Words(_)))).collect();
        assert_eq!(shown, if cfg!(windows) { words_on_windows } else { Vec::new() });
        assert!(matches!(get_it(Agent::Dsh), Some(GetIt::Line(_))), "dsh is shown its npm line on every system");
    }

    #[cfg(unix)]
    #[test]
    fn a_grandchild_that_outlives_a_firstrun_probe_is_ended_before_reap() {
        let dir = temp("grandchild");
        let pid_file = dir.join("sleep.pid");
        let script = stand_in(&dir, "leaves-child", &format!("sleep 30 & echo $! > '{}'; exit 0", pid_file.display()));
        let within = limit(VERSION_WITHIN);
        let deadline = Instant::now() + within;
        let ran = loop {
            let ran = run_within(&script, &[], within);
            if ran != Ran::Failed || Instant::now() >= deadline {
                break ran;
            }
            std::thread::sleep(Duration::from_millis(20));
        };
        assert!(matches!(ran, Ran::Ended { code: Some(0), .. }), "{ran:?}");
        let pid: libc::pid_t = std::fs::read_to_string(&pid_file).unwrap().trim().parse().unwrap();
        let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(10));
        let gone = loop {
            if unsafe { libc::kill(pid, 0) } != 0 {
                break true;
            }
            if Instant::now() >= until {
                break false;
            }
            std::thread::sleep(Duration::from_millis(20));
        };
        unsafe {
            libc::kill(pid, libc::SIGKILL);
        }
        let _ = std::fs::remove_dir_all(dir);
        assert!(gone, "grandchild {pid} outlived run_within");
    }
}
