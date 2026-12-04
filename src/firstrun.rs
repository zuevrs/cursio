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
use crate::vendors::first_hour::Reads;
use crate::welcome::{self, Agent, Standing};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Mutex;
use std::time::{Duration, Instant};

// ---- what is known of an agent -------------------------------------------------------------------------------------

/// What asking an agent's program found out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Probe {
    /// Not asked yet, or being asked.
    Pending,
    /// It answered in time: what it said its version is, and whether it is signed in where it can say (`None` where it cannot).
    Answered { version: Option<String>, signed_in: Option<bool> },
    /// It did not answer in time, or could not be run.
    Silent,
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
    /// The file the hooks change, as it is shown.
    pub place: String,
}

/// The rows now: where each program is (quick: a few `stat` calls) and how each one's hooks stand (a file read each). What the
/// programs say of themselves is `Pending`, or what the session already knows.
pub fn rows() -> Vec<Row> {
    let dirs = agents::search_dirs();
    let known = cache().lock().map(|known| known.clone()).unwrap_or_default();
    let mut rows: Vec<Row> = welcome::look()
        .into_iter()
        .map(|entry| {
            let program = agents::find(entry.agent.word(), &dirs);
            Row {
                agent: entry.agent,
                here: program.is_some(),
                program,
                probe: known.get(&entry.agent).cloned().unwrap_or(Probe::Pending),
                hooks: entry.standing,
                place: entry.place,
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
pub fn ask_signed_in(check: &Check, program: &Path, home: Option<&Path>) -> Option<bool> {
    let file_there = |file: &str| sign_in_file_there(home, file);
    // A file or a variable that already says "signed in" is enough: the agent's own command is not asked.
    if signed_in_from(check, &env_is_set, &file_there, None) == Some(true) {
        return Some(true);
    }
    let asked = check.command.map(|args| run_said(program, args, limit(SIGN_IN_WITHIN)));
    signed_in_said(check, &env_is_set, &file_there, asked.as_ref().map(|(ran, said)| (ran, said.as_str())))
}

// ---- asking a program, with a time limit ---------------------------------------------------------------------------

/// How much of what a program says is kept: a version is a line.
const ASKED_AT_MOST: usize = 16 * 1024;

/// Runs `program args` with no input and no terminal, in a group of its own, and gives up on it after `within`: the group is
/// ended, and what is left behind by it with it. What it said first is kept.
pub fn run_within(program: &Path, args: &[&str], within: Duration) -> Ran {
    run_said(program, args, within).0
}

/// `run_within`, and with it what the program said on its output, whole as far as `ASKED_AT_MOST` (nothing for a program that did not end in time).
pub fn run_said(program: &Path, args: &[&str], within: Duration) -> (Ran, String) {
    let mut command = crate::os_exec::command(program);
    command.args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).env("TERM", "dumb").env("NO_COLOR", "1");
    // A program with no terminal of its own cannot disturb ours, and its group can be ended whole.
    crate::os_process::lead_session(&mut command);
    let Ok(mut child) = command.spawn() else {
        return (Ran::Failed, String::new());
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
    if cfg!(test) { real * 6 } else { real }
}

/// How long the first screen waits for `program` to say its version: `VERSION_WITHIN`, and for a script shim on Windows the longer time that the list of
/// agents gives it (`catalogue::version_within_for`), for the first start of a shim takes seconds there and a slow one was shown as silent (fix358).
/// `windows` is the system, given and not read, so that a test asks for both.
fn version_bound(program: &Path, windows: bool) -> Duration {
    crate::catalogue::version_within_for(program, windows, VERSION_WITHIN)
}

/// What an agent's program says of itself: its version, and whether it is signed in. A program that does not answer in time is
/// `Silent`, and is not asked anything else.
pub fn probe(agent: Agent, program: &Path, home: Option<&Path>) -> Probe {
    // The word that asks for the version is the card's (`version_args`: Grok's reference lists `grok version`); a card that says none is asked with `--version`, as every agent was.
    let words = agent.spec().version_args.unwrap_or(&["--version"]);
    let version = match run_within(program, words, limit(version_bound(program, cfg!(windows)))) {
        Ran::Ended { code, first_line } => (code == Some(0) && !first_line.is_empty()).then_some(first_line),
        Ran::TimedOut | Ran::Failed => return Probe::Silent,
    };
    let signed_in = ask_signed_in(&check_of(agent), program, home);
    Probe::Answered { version, signed_in }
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
    let found = home.and_then(|home| std::fs::metadata(crate::os_paths::below(home, file)).ok());
    found.is_some_and(|found| found.is_file() && found.len() >= FEWEST_BYTES_OF_A_SIGN_IN)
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

fn cache() -> &'static Mutex<HashMap<Agent, Probe>> {
    static KNOWN: std::sync::OnceLock<Mutex<HashMap<Agent, Probe>>> = std::sync::OnceLock::new();
    KNOWN.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Forgets what was found of an agent, so that it is asked again (it was signed in to, or installed, since).
pub fn forget(agent: Agent) {
    if let Ok(mut known) = cache().lock() {
        known.remove(&agent);
    }
}

/// Asks the programs that were found what they say of themselves, and the person's own shell for those that were not, all in
/// the background and each by itself, so that one that hangs holds up nothing but its own answer. `tell` is called from the
/// threads, as an answer comes; the last thing it is told is `Done`. What the session already knows is told at once.
pub fn probe_in_background(rows: &[Row], tell: impl Fn(Found) + Send + Sync + 'static) {
    probe_in_background_at(rows, crate::procinfo::home(), tell);
}

/// `probe_in_background`, with the home folder that the sign-in files are looked for under given and not taken from the environment: a
/// test gives a folder of its own, so that what it finds does not depend on whose Mac it runs on (`None`: no home, so no file there).
fn probe_in_background_at(rows: &[Row], home: Option<PathBuf>, tell: impl Fn(Found) + Send + Sync + 'static) {
    let tell = std::sync::Arc::new(tell);
    let known = cache().lock().map(|known| known.clone()).unwrap_or_default();
    let mut workers: Vec<std::thread::JoinHandle<()>> = Vec::new();
    for row in rows {
        let agent = row.agent;
        let Some(program) = row.program.clone() else { continue };
        if let Some(probe) = known.get(&agent).filter(|probe| **probe != Probe::Pending) {
            tell(Found::Probed(agent, probe.clone()));
            continue;
        }
        let (tell, home) = (tell.clone(), home.clone());
        workers.push(std::thread::spawn(move || {
            let probe = probe(agent, &program, home.as_deref());
            if let Ok(mut known) = cache().lock() {
                known.insert(agent, probe.clone());
            }
            tell(Found::Probed(agent, probe));
        }));
    }
    let missing: Vec<String> = rows.iter().filter(|row| !row.here).map(|row| row.agent.word().to_string()).collect();
    let by_shell = {
        let tell = tell.clone();
        std::thread::spawn(move || {
            // The login shell's own PATH is the person's, not the scripted run's: it would find the agents of the Mac.
            let only_path = std::env::var_os("CURSIO_PATH_ONLY").is_some_and(|value| !value.is_empty());
            if missing.is_empty() || only_path {
                return;
            }
            for word in agents::ask_login_shell(&missing) {
                if let Some(agent) = Agent::of_program(&word) {
                    tell(Found::ByShell(agent));
                }
            }
        })
    };
    std::thread::spawn(move || {
        for worker in workers {
            let _ = worker.join();
        }
        let _ = by_shell.join();
        tell(Found::Done);
    });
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

/// What to tell the person once the sign-in is in a pane. The first screen comes back by itself when the program of that pane ends
/// (`shell::sign_in_back`), and this says so. For the agents with no command to sign in the program is the agent itself, which goes on
/// after the person has signed in, so it is when they leave it that the screen comes back.
pub fn sign_in_note(agent: Agent) -> std::borrow::Cow<'static, str> {
    own_sign_in_note(agent).unwrap_or_else(|| std::borrow::Cow::Borrowed(tr!("Go through it there: this card comes back when it is done.")))
}

/// What a person does on the agent's own screen when the card sends a way of the sign-in of its Thread to a terminal (`SignInRoute::AtTerminal` names the ways whose page ends in a code, and a Thread has no
/// place to paste it; the words are the card's, said under each of those ways and under no other): the instruction, in the words that the three places that offer the sign-in share, which are the note that Welcome announces (`sign_in_note`), the sentence of Settings, Agents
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
        _ => tr!("sign in there, paste the code from the browser if it asks"),
    })
}

/// What Welcome announces once the sign-in of an agent whose card sends it to a terminal is in a tab: what to do there (`code_words`), and that the card comes back, when the command ends by itself or
/// when the person leaves the agent's first screen.
fn at_terminal_note(spec: &crate::vendors::VendorSpec) -> Option<String> {
    let (name, what) = (spec.display_name, code_words(spec)?);
    Some(if spec.sign_in_is_first_screen() {
        tr_f!("Opens {name}\u{2019}s own screen: {what}, then quit it. This card comes back when it ends.", name = name, what = what)
    } else {
        tr_f!("Opens {name}\u{2019}s own screen: {what}. This card comes back when it is done.", name = name, what = what)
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
/// to do, in the words that both places share. Empty for a card that has no refusal to tell. Google's sentence is the agent's own screen's and stays as it printed it.
pub fn refused_words(spec: &crate::vendors::VendorSpec) -> Vec<String> {
    match spec.id {
        crate::vendors::VendorId::Gemini => vec![
            tr_f!("Google says: \u{201c}{said}\u{201d}", said = crate::vendors::gemini::INDIVIDUALS_REFUSED_SAYS),
            tr!("A Gemini API key or Vertex AI still works, and so does Antigravity, the agent Google names: Settings, Agents has it, with its install line where it is not installed.").to_string(),
        ],
        _ => Vec::new(),
    }
}

/// The line that a card has of its own for `sign_in_note`: what its card or a saved page says its sign-in does where a person goes through it in a pane, and, where nobody has seen how it
/// goes, that. None for a card that has no line yet, which `sign_in_note` then gives the general words that are true of any command that ends and say nothing of this one. Every card
/// of `VendorId::ALL` has one (`a_card_has_a_sign_in_note_of_its_own_or_a_reason_in_no_note`). The match has no catch-all arm, so a card that is added does not compile until it is told here, and
/// one that is told `None` is found by that test unless `NO_NOTE` gives a reason: it does not fall into the general words unseen (until 2026-11-20 seven cards were told by the general words and
/// four by a rule that read their `sign_in` line, and nothing said that their way had not been looked at).
fn own_sign_in_note(agent: Agent) -> Option<std::borrow::Cow<'static, str>> {
    use crate::vendors::VendorId;
    use std::borrow::Cow;
    Some(Cow::Borrowed(match agent.id() {
        // pi and omp sign in inside the program: `/login` lists the providers (pi 1.5.2's own source, omp's own screen). The program goes on after the sign-in, so the person quits it (as Gemini CLI's note says).
        VendorId::Pi | VendorId::Omp => tr!("Type /login in it, then quit it. This card comes back when it ends."),
        // dsh and Droid are typed as their program alone, and the program asks on its first screen. SEEN on a real screen with no sign-in (2026-11-21): Droid 1.17.0 (a login wall: `Login`, `Sign in to a
        // Factory Custom Deployment`, `Exit`); the first screen of dsh was not looked at. The program goes on after the sign-in, so the person quits it, and the card comes back when they leave it.
        VendorId::Dsh | VendorId::Droid => tr!("It asks how to sign in on its first screen: answer it, then quit it. This card comes back when it ends."),
        // Gemini CLI, Antigravity, Grok and Devin send the way of their Thread's sign-in whose page may end in a code to paste to a terminal (`SignInRoute::AtTerminal`; a key has no page): the note says
        // what to do on the agent's own screen in the words that Settings and the Thread's card use (`code_words`). Grok's and Devin's commands end by themselves, which brings the card back; Gemini CLI and Antigravity
        // are typed as their program alone, which goes on after the sign-in, so the card comes back when the person leaves it (Antigravity says so in its own words: "Authenticate once with an interactive
        // `agy` session first"). SEEN on a real screen with no sign-in (2026-11-21): Gemini CLI 0.68.0 (after the trust of the folder, `How would you like to authenticate for this project?`, Google or an API key),
        // Antigravity 1.5.11 (`You are currently not signed in. Select login method`: Google OAuth, or a Google Cloud project), Grok 1.0.89 (`A browser window will open for authentication.`, and a tab opened) and
        // Devin 3000.14.30821 (`How would you like to log in?`, the browser first). Neither `grok login` nor `devin auth login` was run: a real run of each is owed.
        VendorId::Gemini | VendorId::Antigravity | VendorId::Grok | VendorId::Devin => return at_terminal_note(agent.spec()).map(Cow::Owned),
        // `hermes acp --setup` is the terminal way that Hermes Agent's own handshake names: it sets up the provider, and a person whose model comes through a router gives the router's address in it.
        VendorId::Hermes => tr!("It sets up its provider there: answer what it asks. This card comes back when it is done."),
        // Claude Code, Codex, Cursor Agent and OpenCode have a command that ends, and nothing says how it asks: no login of them was ever seen in a Thread, only their handshakes (`acp/auth.rs`).
        VendorId::Claude | VendorId::Codex | VendorId::Cursor | VendorId::OpenCode => {
            tr!("Go through what it asks there; Cursio has not seen this sign-in yet. This card comes back when it is done.")
        }
        // The stand-in card of a test build (`vendors::tenth`) has no line, which is how the test that a card without one is found has a card to find.
        #[cfg(test)]
        VendorId::Tenth => return None,
    }))
}

// ---- when no agent is here ----------------------------------------------------------------------------------------------

/// The word on the action that goes with the line that says no agent was found: it shows how to get one, and runs nothing.
pub const SHOW_HOW_TO_INSTALL: &str = tr_const!("Show how to install");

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

/// How each agent that has a known way is installed, in the order the rows are in: the lines that `SHOW_HOW_TO_INSTALL` shows, each with the control that
/// types it. These lines are only ever shown; the person runs one, in a terminal of their own. What the first screen draws is `get_its`, which has
/// the words of an agent that has none beside them; this is the lines of it, for the tests that press the controls.
#[cfg(test)]
pub fn install_lines() -> Vec<(Agent, &'static str)> {
    Agent::all().iter().copied().filter_map(|agent| install_line(agent).map(|line| (agent, line))).collect()
}

/// What an agent that is not installed is shown in the place of its install line, on the first screen and in the band of its Thread: a line to
/// copy, or, where its card has no line that is known to be right for the system and says where to look instead, those words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GetIt {
    /// A command: shown whole, and typed into a terminal by a button when the person asks (never run).
    Line(&'static str),
    /// A sentence that says where to look: nothing is typed from it. It may quote the line that an agent's own page gives for a system whose shell Cursio does not know (Droid's `irm ... | iex` is
    /// PowerShell's, and the tab that a button opens on a PC is not known to be PowerShell's); a card that has no such line names an address and holds no command.
    Words(&'static str),
}

impl GetIt {
    /// What the box shows.
    pub fn text(self) -> &'static str {
        match self {
            GetIt::Line(text) | GetIt::Words(text) => text,
        }
    }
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

/// What the first screen shows to get each agent that has a way, or words in the place of one, in the order the rows are in.
pub fn get_its() -> Vec<(Agent, GetIt)> {
    Agent::all().iter().copied().filter_map(|agent| get_it(agent).map(|how| (agent, how))).collect()
}

/// Whether `node` is among the programs that Cursio looks for, by the search that `cursio doctor` uses too (`agents::search_dirs`): the adapters of the Threads
/// of Claude Code, Codex and pi are started with it (`adapters`), and nothing in the app puts Node.js on a computer.
pub fn node_is_here() -> bool {
    agents::find("node", &agents::search_dirs()).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(windows)]
    mod on_windows;

    // The words of a status command that ends 0 either way, and the stand-ins that are asked it.
    mod sign_in_words;

    #[test]
    fn one_program_that_has_two_names_has_one_row_on_the_first_screen() {
        let row = |agent: Agent| Row { agent, here: true, program: None, probe: Probe::Pending, hooks: Standing::Done, place: String::new() };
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

    /// `node` is found as any program is, by the search of the doctor: a stand-in that the test puts first (`testkit::programs_first`) is found.
    #[test]
    fn node_is_here_where_a_program_of_that_name_is_found_by_the_search_of_the_doctor() {
        let _node = crate::testkit::programs_first::with(&["node"]);
        assert!(node_is_here());
    }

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
            assert!(!sign_in_note(agent).is_empty());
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

    /// The cards that are left with the general words of `sign_in_note` on purpose, each with its reason: none is. A card that is added is told in `own_sign_in_note` (the match there has no catch-all
    /// arm); told `None` it gets the general words, which are true of any command that ends and say nothing of how this one signs in, and `a_card_has_a_sign_in_note_of_its_own_or_a_reason_in_no_note`
    /// fails for it until it has a line in `own_sign_in_note` or a line here.
    const NO_NOTE: &[(crate::vendors::VendorId, &str)] = &[];

    /// The cards among `cards` that would be told the general words and have no reason to be.
    fn left_with_the_general_words(cards: &[crate::vendors::VendorId]) -> Vec<crate::vendors::VendorId> {
        cards.iter().copied().filter(|&card| own_sign_in_note(Agent::from(card)).is_none() && !NO_NOTE.iter().any(|(listed, _)| *listed == card)).collect()
    }

    #[test]
    fn a_card_has_a_sign_in_note_of_its_own_or_a_reason_in_no_note() {
        let without = left_with_the_general_words(&crate::vendors::VendorId::ALL);
        assert!(
            without.is_empty(),
            "{without:?} fall into the general words of `sign_in_note`: give each a line of its own in `own_sign_in_note` (what its card or a saved page says its sign-in does, or that nobody has seen it), or list it in NO_NOTE with the reason"
        );
        for (card, why) in NO_NOTE {
            assert!(own_sign_in_note(Agent::from(*card)).is_none(), "{card:?} has a line of its own now: take it out of NO_NOTE");
            assert!(why.trim().len() > 20, "{card:?}: a card that keeps the general words says why in words");
        }
        // Every card's note says that the card comes back, and none of them sends the person to the palette.
        for card in crate::vendors::VendorId::ALL {
            let note = sign_in_note(Agent::from(card));
            assert!(note.contains("comes back") && !note.contains("palette"), "{card:?}: {note}");
        }
    }

    #[test]
    fn a_card_that_is_added_without_a_note_of_its_own_is_found() {
        crate::vendors::with_tenth(|| {
            assert_eq!(left_with_the_general_words(crate::vendors::all()), [crate::vendors::VendorId::Tenth], "the stand-in card has no line of its own, and no other card is without one");
        });
    }

    #[test]
    fn the_three_places_that_offer_a_sign_in_at_the_terminal_say_the_same_words_and_name_the_same_line() {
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
            let (note, settings, thread) = (sign_in_note(agent), settings_sign_in_words(spec).expect("Settings says it"), thread_sign_in_words(spec).expect("the Thread's card says it"));
            let own = format!("{}\u{2019}s own screen", spec.display_name);
            for (place, words) in [("Welcome's note", &*note), ("Settings' sentence", settings.as_str()), ("the Thread's card", thread.as_str())] {
                assert!(words.contains(what) && words.contains(&own), "{card:?}: {place} says what to do on the agent's own screen, as the others do: {words}");
            }
            // The line that Welcome types into a tab, that Settings shows and runs there, and that the Thread runs at the terminal of its pane (`acp/tests/sign_in_route.rs` reads it from `Out::Login`) is the
            // card's one `sign_in`.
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
            // Mended to the new fact: the card of Grok is called Grok Build since it is one program with Cursor Agent (`vendors/grok.rs`).
            Some("Opens Grok Build\u{2019}s own screen: sign in there, paste the code from the browser if it asks, and you are back here.")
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
    fn what_each_way_of_signing_in_says_is_what_the_card_and_its_pages_say() {
        use crate::vendors::VendorId;
        let note = |card: VendorId| sign_in_note(Agent::from(card));
        // A command that ends brings the first screen back by itself, so its card says `done`; a program that goes on after the sign-in says `ends`, for it is when the person leaves it.
        for card in VendorId::ALL {
            let ends_by_itself = card.spec().sign_in != card.spec().tui_binary;
            assert_eq!(note(card).ends_with("when it is done."), ends_by_itself, "{card:?}: {}", note(card));
            assert_eq!(note(card).ends_with("when it ends."), !ends_by_itself, "{card:?}: {}", note(card));
        }
        // MENDED to the new fact: the four whose card sends the sign-in of a Thread to a terminal (`SignInRoute::AtTerminal`, because a page of theirs may end in a code to paste) say what to do on the
        // agent's own screen, in the words that Settings and the Thread's card use for it (`code_words`). Grok and Devin said what a page says their command does (it opens the browser), and
        // Gemini CLI and Antigravity that the first screen asks; none of them said where a code goes. Devin's own screen lists a token that is pasted by hand, so its words are its own.
        // Mended to the new fact: the card of Grok is called Grok Build since it is one program with Cursor Agent (`vendors/grok.rs`).
        assert_eq!(note(VendorId::Grok), "Opens Grok Build\u{2019}s own screen: sign in there, paste the code from the browser if it asks. This card comes back when it is done.");
        assert_eq!(
            note(VendorId::Devin),
            "Opens Devin\u{2019}s own screen: choose \"Paste a token manually\" if the browser shows a code, paste it there. This card comes back when it is done."
        );
        // The exact notes of Gemini CLI and Antigravity are no longer pinned (a pin of words, deleted when their first screens' questions were put into `code_words`, b4746): that the note says what the card's
        // `code_words` says is `the_three_places_that_offer_a_sign_in_at_the_terminal_say_the_same_words_and_name_the_same_line`, and that a program that goes on after the sign-in says so is the loop below.
        for card in VendorId::ALL {
            assert_eq!(note(card).contains("then quit it"), card.spec().sign_in == card.spec().tui_binary, "{card:?}: a program that goes on after the sign-in says that it is quit, and no other does: {}", note(card));
        }
        // The four whose sign-in nobody has seen say so, in words, and are not given the general words.
        for card in [VendorId::Claude, VendorId::Codex, VendorId::Cursor, VendorId::OpenCode] {
            assert!(note(card).contains("has not seen this sign-in yet"), "{card:?}: {}", note(card));
        }
        // Hermes Agent's terminal way sets up a provider; it is no browser page and no first screen.
        assert!(note(VendorId::Hermes).starts_with("It sets up its provider there"), "{}", note(VendorId::Hermes));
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
        // One that hangs is silent, and nothing more is asked of it; one that cannot be run is too.
        let hangs = stand_in_for(&dir, "hung", "sleep 30", WAITS_WINDOWS);
        assert_eq!(probe_with_limit(Agent::Pi, &hangs, Duration::from_millis(300)), Probe::Silent);
        assert_eq!(probe(Agent::Pi, &dir.join("not-there"), None), Probe::Silent);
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
        let rows = rows();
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
        let row = Row { agent: Agent::Pi, here: true, program: Some(pi), probe: Probe::Pending, hooks: Standing::Open, place: String::new() };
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
        let row = Row { agent: Agent::OpenCode, here: true, program: Some(opencode), probe: Probe::Pending, hooks: Standing::Open, place: String::new() };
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
    fn show_how_to_install_shows_a_line_for_each_agent_that_has_a_known_way_and_for_no_other() {
        let lines = install_lines();
        let known: Vec<Agent> = Agent::all().iter().copied().filter(|agent| install_line(*agent).is_some()).collect();
        assert_eq!(lines.iter().map(|(agent, _)| *agent).collect::<Vec<_>>(), known);
        // Mended to the new fact (`build263b`): on Windows Claude's card names its npm line, for the first line is `curl ... | bash`, which a PowerShell cannot run.
        let claude_line = if cfg!(windows) { "@anthropic-ai/claude-code" } else { "claude.ai/install.sh" };
        assert!(lines.iter().any(|(agent, line)| *agent == Agent::Claude && line.contains(claude_line)), "{lines:?}");
        // An agent that has no known way is not given a line made up for it (Grok left this list when its card named the package of the registry's entry, 2026-11-19). Mended to the new fact (the real look of
        // 2026-11-21, item 4): the last two that were on it have a line, dsh the npm line of its package everywhere and Hermes Agent the installer of its own address where a Unix shell runs it.
        let hermes = Agent::from(crate::vendors::VendorId::Hermes);
        assert!(lines.iter().any(|(agent, line)| *agent == Agent::Dsh && *line == "npm install -g @deepseek-ai/dsh"), "{lines:?}");
        assert_eq!(lines.iter().any(|(agent, _)| *agent == hermes), !cfg!(windows), "{lines:?}");
        // What the first screen draws is `get_its`: those lines, and, beside them in the order of the rows, the words of an agent whose card says where to look in the place of a line
        // (Cursor Agent, Droid, Hermes Agent, Antigravity and Devin CLI, on Windows, with no control to type anything); never a line for it.
        let its = get_its();
        let with_a_line: Vec<Agent> = its.iter().filter(|(_, how)| matches!(how, GetIt::Line(_))).map(|(agent, _)| *agent).collect();
        assert_eq!(with_a_line, known);
        let with_words: Vec<Agent> = its.iter().filter(|(_, how)| matches!(how, GetIt::Words(_))).map(|(agent, _)| *agent).collect();
        // Mended to the new fact (the card of Droid): its card says where to look on Windows too, as Cursor Agent's does.
        // Mended to the new fact (the Antigravity pack, item 4): on Windows the twelfth card has words in the place of its line too, and stands after Cursor Agent and Droid in the order of the rows.
        // Mended to the new fact (the card of Devin CLI): the installer of its page and its cask are for a Unix shell, so on Windows its card has words in the place of its line too, and stands after Antigravity's.
        // Mended to the new fact (the real look of 2026-11-21, item 4): Hermes Agent's installer refuses Windows, so its card has words there too; the five are told by their cards, in the order of the rows.
        let words_on_windows: Vec<Agent> = Agent::all().iter().copied().filter(|agent| agent.spec().windows.install_words.is_some()).collect();
        let named: Vec<crate::vendors::VendorId> = words_on_windows.iter().map(|agent| agent.id()).collect();
        assert_eq!(
            named,
            [crate::vendors::VendorId::Cursor, crate::vendors::VendorId::Droid, crate::vendors::VendorId::Hermes, crate::vendors::VendorId::Antigravity, crate::vendors::VendorId::Devin],
            "the cards that say where to look, in the order of the rows"
        );
        assert_eq!(with_words, if cfg!(windows) { words_on_windows } else { Vec::new() });
        assert!(its.iter().any(|(agent, how)| *agent == Agent::Dsh && matches!(how, GetIt::Line(_))), "dsh is shown its npm line on every system: {its:?}");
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
