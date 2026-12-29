//! `cursio doctor`: what is set up for Cursio, and what is not, in the order that
//! someone who has just installed it needs it. It looks and changes nothing:
//! what it finds missing it says how to put right.

use crate::agents;
use crate::browser_protocol as browser;
use crate::command_link::{self, COMMAND};
use crate::config::{self, Config, MachineConfig};
use crate::install::{self, Hooked};
use crate::mcp::Options;
use crate::mcp_setup::{self, Agent, Standing};
use crate::plugins;
use crate::remote;
use crate::server::{self, Probe};
use std::path::{Path, PathBuf};

/// How a line stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    /// As it should be.
    Ok,
    /// Something to do for Cursio to be of use.
    Fix,
    /// Not set up, and nothing is wrong with that.
    Off,
}

impl Mark {
    fn word(self) -> &'static str {
        match self {
            Mark::Ok => "ok",
            Mark::Fix => "!!",
            Mark::Off => "--",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    pub mark: Mark,
    pub what: String,
    pub says: String,
    /// What to run to put it right.
    pub fix: Option<String>,
}

fn line(mark: Mark, what: &str, says: impl Into<String>, fix: Option<&str>) -> Line {
    Line { mark, what: what.to_string(), says: says.into(), fix: fix.map(str::to_string) }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfigFacts {
    Missing,
    Broken(String),
    Fine { agents: usize, machines: usize, legacy_rigs: usize },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MachineFacts {
    pub name: String,
    pub host: String,
    /// Whether it was tried, and how that went.
    pub reached: Option<Result<(), String>>,
}

/// What was found out, before it is put in words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Facts {
    /// The session server.
    pub server: Probe,
    pub config_path: String,
    pub config: ConfigFacts,
    /// The coding agents that were found, by the name of their program.
    pub found: Vec<String>,
    pub claude: (Hooked, String),
    pub codex: (Hooked, String),
    /// Gemini CLI, Cursor Agent and Grok, whichever of them were found: what they
    /// are called, their program, the word `cursio hooks install` knows them by,
    /// and how they stand.
    pub others: Vec<(&'static str, &'static str, &'static str, (Hooked, String))>,
    /// Where the file of hooks that an organisation sets for the whole machine is, when Cursor has one (Windows only; a Mac and Linux keep it in another place and are not asked):
    /// its place as `cursor_managed_hooks` writes it. That it is there is all that is known of it.
    pub cursor_managed: Option<String>,
    /// pi and OpenCode, which have extensions of Cursio's rather than hooks.
    pub extensions: Vec<(plugins::Which, (Hooked, String))>,
    /// How the browser that `cursio browser` runs stands: which one, or what is to be done where there is none.
    pub browser: browser::Standing,
    /// How each agent has Cursio's tools (`cursio mcp`).
    pub tools: Vec<(Agent, Standing)>,
    /// What macOS lets the screen tools do: read the screen, and work the
    /// mouse and keyboard. None where it is not asked.
    pub screen: Option<(bool, bool)>,
    pub machines: Vec<MachineFacts>,
    pub schedules: ScheduleFacts,
    /// What is wrong with the `[prompts]` of the config (a key that is none of the asks, words that are not text).
    pub prompts: Vec<String>,
    pub shell: ShellFacts,
    /// How the `cursio` command stands on the PATH (`command_link`).
    pub command: CommandFacts,
    /// The window's own log (`window_log`): where it is, and how much it holds.
    pub window_log: WindowLogFacts,
    /// The adapters that a window holds ahead of a switch to a Thread (`acp::warm`): the agent's card key and the process number of each holder.
    pub warm: Vec<(String, u32)>,
    /// What only Windows has to say (the places that Cursio reads and writes, the shell of a pane, whether a pseudo-console can be made, what does not
    /// work there yet). None on a Mac and on Linux, where the lines are the ones they always were.
    pub windows: Option<windows::Facts>,
}

/// The window's own log: its place, with the home folder written as `~`, and its size where the file is there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowLogFacts {
    pub path: String,
    pub bytes: Option<u64>,
}

/// Where the `cursio` command stands, with what the words of it need: this app's program (when a link to it can last) and the home
/// folder, which places are named from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandFacts {
    pub state: command_link::State,
    pub binary: Option<PathBuf>,
    pub home: Option<PathBuf>,
    /// What the first run did about the link (the mark in Cursio's data folder), when it did anything.
    pub first_run: Option<command_link::first_run::Marker>,
    /// Where this copy stands when it is not in Applications: which kind of place, and the line to link it by hand where a link to it would last.
    pub outside: Option<(command_link::Outside, Option<String>)>,
    /// The link of the panes: the folder of Cursio's own that every pane has first on its PATH, and how the link in it stands for this program. None
    /// where there is no home to say it in.
    pub panes: Option<(PathBuf, command_link::panes::Standing)>,
}

/// Whether the shells of the panes are made to say where their prompts are (see `shellint`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShellFacts {
    /// `terminal.shell_integration` of the config.
    pub on: bool,
    /// The shell that a pane starts: its name.
    pub name: String,
}

/// The `[[schedule]]` entries of the config.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ScheduleFacts {
    pub count: usize,
    pub enabled: usize,
    /// What is wrong with entries that were left out, and with time zones that are not known, a line each.
    pub problems: Vec<String>,
}

/// The adapters that are held ahead of a switch to a Thread, counted: none is the usual state (a window starts one only while an agent's own screen has been quiet
/// for a moment, and lets it go in three minutes), and none is wrong.
fn warm_line(held: &[(String, u32)]) -> Line {
    if held.is_empty() {
        return line(Mark::Off, "warm adapters", "0 (one is started for an agent that is slow to answer, only while a pane of that agent has been quiet)", None);
    }
    let each: Vec<String> = held.iter().map(|(agent, pid)| format!("{agent} {pid}")).collect();
    line(Mark::Ok, "warm adapters", format!("{} ({})", held.len(), each.join(", ")), None)
}

fn plural(count: usize, one: &str, many: &str) -> String {
    format!("{count} {}", if count == 1 { one } else { many })
}

/// The session server, in the one line that `cursio doctor` opens with and that the Diagnostics page of the settings says in the same words.
pub fn server_line(probe: &Probe) -> Line {
    match probe {
        Probe::Running(panes) => {
            line(Mark::Ok, "session server", format!("running, with {}", plural(*panes, "pane", "panes")), None)
        }
        Probe::NotRunning => line(
            Mark::Off,
            "session server",
            "not running (it starts with the window, or with `cursio spawn`)",
            None,
        ),
        Probe::Troubled(problem) => line(
            Mark::Fix,
            "session server",
            format!("there is one, and {problem}; ending it ends what it runs, and a new one starts by itself"),
            Some("cursio --kill-server"),
        ),
    }
}

/// The facts, in words.
pub fn lines(facts: &Facts) -> Vec<Line> {
    let mut lines = Vec::new();
    lines.push(server_line(&facts.server));
    lines.push(warm_line(&facts.warm));
    lines.push(match &facts.config {
        ConfigFacts::Missing => line(
            Mark::Off,
            "config",
            format!("no {} yet: the defaults are used (Open settings, in the palette, makes one)", facts.config_path),
            None,
        ),
        // A file with a value left out is read with the rest (`Config::load`), and its line says so; one that is not read at all says nothing of it.
        ConfigFacts::Broken(problem) if problem.ends_with(config::REST_IS_USED) => line(Mark::Fix, "config", problem.clone(), None),
        ConfigFacts::Broken(problem) => line(
            Mark::Fix,
            "config",
            format!("{problem}; the defaults are used until it is put right"),
            None,
        ),
        ConfigFacts::Fine { agents, machines, .. } => line(
            Mark::Ok,
            "config",
            format!(
                "{}: {} of your own, {}",
                facts.config_path,
                plural(*agents, "agent", "agents"),
                plural(*machines, "machine", "machines"),
            ),
            None,
        ),
    });
    if let ConfigFacts::Fine { legacy_rigs, .. } = &facts.config
        && *legacy_rigs > 0
    {
        lines.push(line(
            Mark::Off,
            "rigs",
            format!(
                "{} in {}: rigs are gone and these tables can be deleted",
                plural(*legacy_rigs, "[[rig]] table", "[[rig]] tables"),
                facts.config_path
            ),
            None,
        ));
    }
    match &facts.windows {
        // Windows has no `/usr/local/bin` to link into and no Applications folder: the lines say where things are there instead.
        Some(windows) => lines.extend(windows::places(windows)),
        None => {
            lines.push(command_line(&facts.command));
            lines.extend(pane_command(&facts.command));
        }
    }
    if facts.schedules.count > 0 {
        let schedules = &facts.schedules;
        let keeper = match facts.server {
            Probe::Running(_) => "the session server is running",
            _ => "they run while the session server does, and it is not running now",
        };
        lines.push(line(
            if matches!(facts.server, Probe::Running(_)) { Mark::Ok } else { Mark::Off },
            "schedules",
            format!("{}, {} on; {keeper} (`cursio schedule list`)", plural(schedules.count, "schedule", "schedules"), schedules.enabled),
            None,
        ));
    }
    for problem in &facts.schedules.problems {
        lines.push(line(Mark::Fix, "schedule", format!("{problem}; it does not run"), None));
    }
    for problem in &facts.prompts {
        lines.push(line(Mark::Fix, "prompts", problem.clone(), None));
    }
    lines.push(if facts.found.is_empty() {
        line(
            Mark::Off,
            "coding agents",
            "none of the usual ones is installed here (claude, codex, gemini, ...)",
            None,
        )
    } else {
        // On Windows each one is told with the file that was found for it (`claude.exe`, `cursor-agent.cmd`), as a program has more than one name there.
        let says = match &facts.windows {
            Some(windows) => windows::agents_found(&facts.found, windows),
            None => facts.found.join(", "),
        };
        line(Mark::Ok, "coding agents", says, None)
    });
    let mut hooked_agents: Vec<(&str, &str, String, &(Hooked, String))> = vec![
        ("Claude Code", "claude", "cursio hooks install claude".to_string(), &facts.claude),
        ("Codex", "codex", "cursio hooks install codex".to_string(), &facts.codex),
    ];
    for (name, program, word, hooked) in &facts.others {
        hooked_agents.push((name, program, format!("cursio hooks install {word}"), hooked));
    }
    for (which, hooked) in &facts.extensions {
        hooked_agents.push((which.title(), which.word(), format!("cursio hooks install {}", which.word()), hooked));
    }
    for (name, program, command, (hooked, place)) in hooked_agents {
        let command = Some(command.as_str());
        let here = facts.found.iter().any(|found| found == program);
        let what = format!("{program} hooks");
        match hooked {
            Hooked::Yes => lines.push(line(
                Mark::Ok,
                &what,
                format!(
                    "in {place}: Cursio hears when {name} works, waits and is done{}",
                    // Codex keeps its sessions in one shared server, which runs a hook
                    // as the first terminal that started it was, not as the pane is.
                    match program {
                        "codex" => {
                            " (Cursio starts it with --no-daemon so that its hooks find their pane; by hand, say so too)"
                        }
                        "cursor-agent" => " (it has no hook for asking you: Cursio reads that off its screen)",
                        _ => "",
                    }
                ),
                None,
            )),
            Hooked::NotHere if !here => {}
            Hooked::NotHere => lines.push(line(
                Mark::Off,
                &what,
                format!("{name} has not been run here yet: its hooks can wait for that, or go in now"),
                command,
            )),
            Hooked::No => lines.push(line(
                Mark::Fix,
                &what,
                format!("not in {place}: Cursio cannot tell what {name} is doing until it says so"),
                command,
            )),
            // A list that is shorter than the card's is an install from an older Cursio (it knew fewer events). The command is the person's to run: it adds
            // the events that are missing and brings Cursio's own hooks up to date, and a hook that is not Cursio's is left as it is. Nothing is written here.
            Hooked::Partly(have, all) => lines.push(line(
                Mark::Fix,
                &what,
                format!("only {have} of {all} in {place}, an older install: the command below brings it up to date (hooks that are not Cursio's are left alone)"),
                command,
            )),
            Hooked::Untrusted(count) => lines.push(line(
                Mark::Fix,
                &what,
                format!("in {place}, but {name} skips {count} of Cursio's hooks until it is told to trust them"),
                command,
            )),
            Hooked::Old => lines.push(line(
                Mark::Fix,
                &what,
                format!("{place} is from an older Cursio: {name} is told with words that this one may not hear"),
                command,
            )),
            Hooked::Unreadable(problem) => lines.push(line(Mark::Fix, &what, problem.clone(), None)),
        }
    }
    // Cursor reads one more file of hooks where an organisation has set one for the whole machine, and ranks it above the person's own (`~/.cursor/hooks.json`, where Cursio's are).
    // It is said in one line that the file is there, and never what is in it.
    if let Some(at) = &facts.cursor_managed {
        lines.push(line(
            Mark::Ok,
            "cursor managed hooks",
            format!("{at} is there: hooks that your organisation set for Cursor, which it ranks above yours; Cursio sees only that the file is there, and does not read or change it"),
            None,
        ));
    }
    // omp and dsh have nothing to put in, and say so.
    let here = |program: &str| facts.found.iter().any(|found| found == program);
    if here("omp") {
        lines.push(line(
            Mark::Ok,
            "omp hooks",
            "none to put in: in a pane of Cursio, omp tells it when it works, waits and is done by itself",
            None,
        ));
    }
    if here("dsh") {
        lines.push(line(
            Mark::Ok,
            "dsh",
            "has no screen of its own: Cursio talks with it over ACP (start it from the palette, or `cursio acp -- dsh --profile acp`)",
            None,
        ));
    }
    // `cursio browser` runs on Windows too (`browser::win`): the line says which browser it would run, and where a person names another, in the words of
    // Windows on a Windows (its browsers and its paths).
    lines.push(browser_line(&facts.browser, facts.windows.is_some()));
    for (agent, standing) in &facts.tools {
        let here = facts.found.iter().any(|found| found == agent.word());
        let what = format!("{} tools", agent.word());
        let command = format!("cursio mcp install {}", agent.word());
        match standing {
            Standing::Current(serve) => {
                let can = Options::parse(serve).map(|options| options.can()).unwrap_or_else(|_| "use Cursio's tools".to_string());
                lines.push(line(
                    Mark::Ok,
                    &what,
                    format!(
                        "on {}'s list: it can {can}{}",
                        agent.title(),
                        if serve.is_empty() { String::new() } else { format!(" (cursio mcp {})", serve.join(" ")) }
                    ),
                    None,
                ))
            }
            Standing::Absent if !here => {}
            Standing::Absent => lines.push(line(
                Mark::Off,
                &what,
                format!("{} cannot yet start agents in Cursio's panes, or use its browser (`cursio mcp`)", agent.title()),
                Some(&command),
            )),
            Standing::Elsewhere { command: starts, gone } => lines.push(line(
                Mark::Fix,
                &what,
                format!(
                    "{} starts {starts} for Cursio's tools, {}",
                    agent.title(),
                    if *gone { "which is not there any more" } else { "and that is not this cursio" }
                ),
                Some(&command),
            )),
            Standing::Broken(why) => {
                lines.push(line(Mark::Fix, &what, format!("{}: {why}", mcp_setup::list_of(*agent).display()), None))
            }
        }
    }
    // On Windows no shell has the marks yet, whatever the setting says: the line of what is not there yet tells it, and this one would name three shells
    // that Windows does not run them for.
    if facts.windows.is_none() {
        lines.push(shell_line(&facts.shell));
    }
    if let Some((record, control)) = facts.screen {
        lines.push(match (record, control) {
            (true, true) => line(
                Mark::Ok,
                "screen",
                "macOS lets this app see windows and work the mouse and keyboard (`cursio screen`, `cursio mcp --screen`)",
                None,
            ),
            _ => {
                let missing = match (record, control) {
                    (false, false) => "see windows, or work the mouse and keyboard",
                    (false, true) => "see windows",
                    _ => "work the mouse and keyboard",
                };
                line(
                    Mark::Off,
                    "screen",
                    format!("macOS has not let this app {missing}; only `cursio screen` and `cursio mcp --screen` need it"),
                    Some("cursio screen check --ask"),
                )
            }
        });
    }
    lines.push(window_log_line(&facts.window_log));
    if facts.windows.is_some() {
        lines.extend(windows::not_yet());
    }
    for machine in &facts.machines {
        // The name and the host are the config's text: a terminal reads what is in them as it reads the line they stand in, and a line break in them would end it.
        let one_line = |text: &str| crate::remote::without_marks(text).replace('\n', " ");
        let (name, host) = (one_line(&machine.name), one_line(&machine.host));
        let what = format!("machine {name}");
        lines.push(match &machine.reached {
            None => line(Mark::Off, &what, format!("{host} (`cursio doctor --machines` tries to reach it)"), None),
            Some(Ok(())) => line(Mark::Ok, &what, format!("{host}: reached, and Cursio answers there"), None),
            Some(Err(problem)) => line(Mark::Fix, &what, format!("{host}: {}", first_lines(problem, 3)), None),
        });
    }
    lines
}

/// Where the window's own log is and how much it holds now: what `gather` puts in `Facts::window_log`, and what the Diagnostics page of the settings reads for its row of logs.
pub fn window_log_now() -> WindowLogFacts {
    let at = crate::window_log::path();
    WindowLogFacts { bytes: std::fs::metadata(&at).ok().filter(|meta| meta.is_file()).map(|meta| meta.len()), path: tilde(&at) }
}

/// Where the window's own log is, in one line: the place, and what it holds, or that the window has not written one yet.
pub fn window_log_line(log: &WindowLogFacts) -> Line {
    match log.bytes {
        Some(bytes) => line(
            Mark::Ok,
            "window log",
            format!("{} ({} KB)", log.path, bytes.div_ceil(1024)),
            None,
        ),
        None => line(Mark::Off, "window log", format!("{}: none yet", log.path), None),
    }
}

/// Whether the `cursio` command is on the PATH, where it goes, and what to run when it is not or goes elsewhere. Only a link that is
/// Cursio's own is ever called wrong: a `cursio` that is somebody else's is no fault of Cursio's and is left as it is.
fn command_line(facts: &CommandFacts) -> Line {
    use command_link::State;
    let home = facts.home.as_deref();
    let shown = |path: &Path| command_link::shown(path, home);
    let by_hand = |dir: &Path, password: bool| facts.binary.as_deref().map(|binary| command_link::by_hand(binary, dir, password));
    let what = "cursio command";
    match &facts.state {
        State::Linked { at } => {
            let to = facts.binary.as_deref().map(|binary| format!(" and goes to {}", binary.display())).unwrap_or_default();
            // A link that Cursio made by itself at its first run says so, so that it is not a surprise (Settings, Terminal, Command line removes it).
            let how = if facts.first_run == Some(command_link::first_run::Marker::Linked) { ", which Cursio linked when it first ran" } else { "" };
            line(Mark::Ok, what, format!("{} is on your PATH{to}{how}: type cursio in any terminal", shown(at)), None)
        }
        State::Stale { at, to, another } => {
            let fix = by_hand(at.parent().unwrap_or(Path::new("/")), false);
            // A link to an app that is there is another install's: it is said so, and that taking this Cursio away leaves it as it is, where a link to an app that is gone is said to be mended.
            let words = if *another {
                format!(
                    "{} goes to {}, which is another install of Cursio, not this one: taking this Cursio away leaves it as it is, and Settings, Terminal, Command line makes it go to this one",
                    shown(at),
                    shown(to)
                )
            } else {
                format!("{} goes to {}, which is not this Cursio (the app was moved or replaced): Settings, Terminal, Command line mends it", shown(at), shown(to))
            };
            line(Mark::Fix, what, words, fix.as_deref())
        }
        State::Elsewhere { at } => line(
            Mark::Off,
            what,
            format!("{} is not a link of Cursio's: the cursio that a terminal runs is that one, and Cursio leaves it as it is", shown(at)),
            None,
        ),
        State::Missing { place } => {
            let dir = place.clone().unwrap_or_else(|| command_link::usual_place(home.unwrap_or(Path::new(""))));
            let where_to = match place {
                Some(place) => format!("Settings, Terminal, Command line links it into {}", shown(place)),
                None => format!("none of {} is searched by your shell and open to Cursio without a password", command_link::PLACES_WORDS),
            };
            let removed = if facts.first_run == Some(command_link::first_run::Marker::Removed) { " (you removed the link, so Cursio does not put it back by itself)" } else { "" };
            line(Mark::Off, what, format!("no `{COMMAND}` is on your PATH, so a terminal outside Cursio finds nothing to type{removed}; {where_to}"), by_hand(&dir, place.is_none()).as_deref())
        }
        // A copy that is not in Applications says why in one line, and gives the line to link it by hand where a link to it would last.
        State::NotInApplications if facts.outside.is_some() => {
            let (kind, command) = facts.outside.as_ref().expect("checked");
            line(Mark::Off, what, command_link::outside_words(*kind, None), command.as_deref())
        }
        State::NotInApplications => line(
            Mark::Off,
            what,
            "this cursio is not in an Applications folder, so it makes no link (the app in Applications does, from Settings, Terminal, Command line)",
            None,
        ),
        State::Unknown => line(Mark::Off, what, "the PATH of this shell is not known, so the command is not looked for", None),
    }
}

/// Whether the panes of this Cursio find `cursio`: the link in the folder of Cursio's own that every pane has first on its PATH (`command_link::panes`).
/// It is made when a pane starts, so before the first one it is not there yet, which is no fault.
fn pane_command(facts: &CommandFacts) -> Option<Line> {
    use command_link::panes::Standing;
    let (bin, standing) = facts.panes.as_ref()?;
    let home = facts.home.as_deref();
    let shown = |path: &Path| command_link::shown(path, home);
    let what = "cursio in panes";
    let at = bin.join(COMMAND);
    Some(match standing {
        Standing::Here(to) => line(Mark::Ok, what, format!("{} goes to {}: every pane of this Cursio finds it first on its PATH", shown(&at), shown(to)), None),
        Standing::NotYet => line(Mark::Off, what, format!("{} is made when the first pane starts", shown(&at)), None),
        Standing::Elsewhere(to) => line(
            Mark::Off,
            what,
            format!("{} goes to {}, which is not this program (another Cursio, or the app was moved): the next pane that starts puts it right", shown(&at), shown(to)),
            None,
        ),
        Standing::Stranger => line(
            Mark::Off,
            what,
            format!("{} is not a link of Cursio's, so Cursio leaves it as it is and puts no folder on the PATH of a pane", shown(&at)),
            None,
        ),
    })
}

/// Whether a pane's shell says where its prompts and commands are, and for which shells.
fn shell_line(shell: &ShellFacts) -> Line {
    let covered: Vec<&str> = crate::shellint::Kind::ALL.iter().map(|kind| kind.name()).collect();
    let covered = format!("{} and {}", covered[..covered.len() - 1].join(", "), covered[covered.len() - 1]);
    let mine = crate::shellint::Kind::of(&shell.name).is_some();
    match (shell.on, mine) {
        (true, true) => line(
            Mark::Ok,
            "shell integration",
            format!("on for {covered}, so that {} says where its prompts and commands are (command blocks, {})", shell.name, crate::os_words::prompt_keys()),
            None,
        ),
        (true, false) => line(
            Mark::Off,
            "shell integration",
            format!("on for {covered}, and {} is none of them: its panes have no command blocks unless it marks its own prompts", shell.name),
            None,
        ),
        (false, _) => line(
            Mark::Off,
            "shell integration",
            format!("off (terminal.shell_integration = false): command blocks, {} need a shell that says where its prompts are", crate::os_words::prompt_keys()),
            None,
        ),
    }
}

fn first_lines(text: &str, count: usize) -> String {
    text.lines().map(str::trim).filter(|line| !line.is_empty()).take(count).collect::<Vec<_>>().join(" / ")
}

/// The lines as they are printed, and whether anything is left to do.
pub fn render(lines: &[Line]) -> (String, bool) {
    let width = lines.iter().map(|line| line.what.chars().count()).max().unwrap_or(0);
    let mut text = String::new();
    for line in lines {
        text.push_str(&format!("{:>3}  {:<width$}  {}\n", line.mark.word(), line.what, line.says));
        if let Some(fix) = &line.fix {
            text.push_str(&format!("{:>3}  {:<width$}  -> {fix}\n", "", ""));
        }
    }
    let todo = lines.iter().filter(|line| line.mark == Mark::Fix).count();
    text.push('\n');
    if todo == 0 {
        text.push_str("Nothing is left to do.\n");
    } else {
        text.push_str(&format!("{} to put right (the !! lines).\n", plural(todo, "thing", "things")));
    }
    (text, todo == 0)
}

// ---- finding out --------------------------------------------------------------------------

/// A path as a person reads it: the home folder written as `~` on a Mac or Linux, and a place on Windows named by its folder (`%APPDATA%`).
fn tilde(path: &Path) -> String {
    crate::os_paths::shown(path)
}

/// The line of the browser, which every system has: which one `cursio browser` runs, or what is to be done where none does (the words of the card in
/// Settings, and on Windows the browsers that are looked for there and a path as Windows writes it), and where the browser is not turned on yet (Windows,
/// until it is) that it comes in a later build.
fn browser_line(standing: &browser::Standing, on_windows: bool) -> Line {
    let place = |path: &Path| tilde(Path::new(&browser::place_of(path)));
    match standing {
        browser::Standing::Ready { path, .. } => {
            line(Mark::Ok, "browser", format!("{}, for `cursio browser` (agents get a profile of its own: nothing of yours is in it)", place(path)), None)
        }
        browser::Standing::Chosen { path } => line(
            Mark::Ok,
            "browser",
            format!("{}, the one you chose, for `cursio browser` (agents get a profile of its own: nothing of yours is in it)", place(path)),
            None,
        ),
        browser::Standing::NotFound => line(
            Mark::Off,
            "browser",
            if on_windows {
                r"no Chromium-based browser found (Chrome, Edge, Brave, Chromium, Vivaldi); only `cursio browser` needs one (choose one in Settings, Tools, Browser, or CURSIO_BROWSER=C:\path\to\msedge.exe says which)"
            } else {
                "no Chromium-based browser found; only `cursio browser` needs one (choose one in Settings, Tools, Browser, or CURSIO_BROWSER=/path says which)"
            },
            None,
        ),
        browser::Standing::ChosenMissing { path } => {
            line(Mark::Off, "browser", format!("the browser you chose is not there: {}; choose another in Settings, Tools, Browser", place(path)), None)
        }
        browser::Standing::NotOnThisSystemYet => line(Mark::Off, "browser", "not on Windows yet: it comes in a later build", None),
    }
}

/// How a machine answers: an ssh connection to it, and Cursio there saying it
/// is ready.
fn reach(machine: &MachineConfig) -> Result<(), String> {
    remote::reach(machine)
}

/// Where Cursor keeps the hooks that an organisation sets for every user of a Windows machine, under the folder `program_data` (what Windows calls ProgramData: `C:\ProgramData`).
/// It is the "Enterprise" level of Cursor's hooks, which it ranks above a person's own; Cursor does not write the file, the organisation does. The place is a function of that
/// folder and nothing else, with `\` between the names whatever system this is (so that a test says it on every one), and no more is known of the file than that.
fn cursor_managed_hooks(program_data: &str) -> String {
    format!(r"{}\Cursor\hooks.json", program_data.trim_end_matches(['\\', '/']))
}

/// The place of Cursor's managed hooks file under `program_data`, when `is_file` says that a file is there: it is asked of the place alone, so the file is never opened.
fn managed_hooks_in(program_data: &str, is_file: impl Fn(&str) -> bool) -> Option<String> {
    let at = cursor_managed_hooks(program_data);
    is_file(&at).then_some(at)
}

pub fn gather(try_machines: bool) -> Facts {
    let server = server::probe();
    let path = config::config_path();
    let (config, problem) = Config::load();
    let facts = match problem {
        Some(problem) => ConfigFacts::Broken(problem),
        None if !path.exists() => ConfigFacts::Missing,
        None => ConfigFacts::Fine {
            agents: config.agents.len(),
            machines: config.machines.len(),
            legacy_rigs: config.legacy_rig_tables,
        },
    };
    // What a terminal here would find: the usual places, and what the user's
    // own shell adds to its PATH.
    let candidates = agents::candidates(&Config::default());
    let programs: Vec<&str> = candidates.iter().flat_map(|agent| agent.programs()).collect();
    let mut found = agents::installed(&programs, &agents::search_dirs());
    let rest: Vec<String> = programs.iter().filter(|program| !found.contains(**program)).map(|program| program.to_string()).collect();
    if !rest.is_empty() {
        found.extend(agents::ask_login_shell(&rest));
    }
    // Each once, though an agent may be offered in more than one way.
    let mut seen = std::collections::HashSet::new();
    let found: Vec<String> = programs
        .iter()
        .filter(|program| found.contains(**program) && seen.insert(**program))
        .map(|program| program.to_string())
        .collect();
    // All at once: a machine that does not answer takes its time, and the
    // others should not wait behind it.
    if try_machines && !config.machines.is_empty() {
        eprintln!("Reaching {} (this takes a while for one that does not answer)...", plural(config.machines.len(), "machine", "machines"));
    }
    let reached: Vec<Option<Result<(), String>>> = std::thread::scope(|scope| {
        let tries: Vec<_> = config
            .machines
            .iter()
            .map(|machine| scope.spawn(move || try_machines.then(|| reach(machine))))
            .collect();
        tries
            .into_iter()
            .map(|tried| tried.join().unwrap_or_else(|_| Some(Err("it could not be tried".to_string()))))
            .collect()
    });
    let machines = config
        .machines
        .iter()
        .zip(reached)
        .map(|(machine, reached)| MachineFacts {
            name: machine.name.clone(),
            host: machine.host.clone(),
            reached,
        })
        .collect();
    let others = [("Gemini CLI", "gemini", "gemini"), ("Cursor Agent", "cursor-agent", "cursor"), ("Grok", "grok", "grok")]
        .into_iter()
        .filter(|(_, program, _)| found.iter().any(|found| found == program))
        .map(|(name, program, word)| (name, program, word, install::hooked(word)))
        .collect();
    let windows = windows::gather(&found);
    Facts {
        server,
        config_path: tilde(&path),
        config: facts,
        found,
        // Claude Code takes the events it knows by its version (`claude_events_for`): the doctor is asked for, so it reads the version from the program, as `cursio hooks status` does.
        claude: crate::vendors::claude::claude_standing_now(),
        codex: install::hooked("codex"),
        others,
        cursor_managed: if cfg!(windows) {
            let folder = std::env::var("ProgramData").ok().filter(|folder| !folder.is_empty()).unwrap_or_else(|| r"C:\ProgramData".to_string());
            managed_hooks_in(&folder, |at| Path::new(at).is_file())
        } else {
            None
        },
        extensions: plugins::Which::all().iter().copied().map(|which| (which, plugins::hooked(which))).collect(),
        browser: browser::standing(),
        tools: {
            let exe = std::env::current_exe().unwrap_or_default();
            Agent::all().iter().copied().map(|agent| (agent, mcp_setup::standing(mcp_setup::listed(agent), &exe))).collect()
        },
        screen: crate::screen::permissions(),
        machines,
        schedules: schedule_facts(&config),
        prompts: config.prompts.problems.clone(),
        shell: ShellFacts { on: config.terminal.shell_integration, name: crate::pty::shell_name() },
        window_log: window_log_now(),
        warm: crate::acp::warm::held_now(),
        command: {
            // The PATH this shell has is the person's own, as `doctor` runs in it: no second shell is started to ask.
            let gathered = command_link::Gathered::of_this_app().with_own_path();
            let running = std::env::current_exe().ok();
            let outside = running
                .as_deref()
                .filter(|_| gathered.binary.is_none())
                .map(|running| {
                    let kind = command_link::outside_of(running);
                    let by_hand = (kind == command_link::Outside::Elsewhere).then(|| command_link::by_hand_outside(running, &gathered.know(), &command_link::RealDisk));
                    (kind, by_hand)
                });
            let panes = command_link::panes::bin_in(std::env::var_os("CURSIO_HOME").as_deref(), crate::procinfo::home().as_deref())
                .zip(running.as_deref())
                .map(|(bin, exe)| {
                    let standing = command_link::panes::standing(&bin, exe, &command_link::RealDisk);
                    (bin, standing)
                });
            CommandFacts {
                state: command_link::state(&gathered.know(), &command_link::RealDisk),
                home: crate::procinfo::home(),
                binary: gathered.binary,
                first_run: command_link::first_run::read(&crate::config::data_dir()),
                outside,
                panes,
            }
        },
        windows,
    }
}

/// What the config says of schedules, and the time zones that it names and this computer does not know.
fn schedule_facts(config: &Config) -> ScheduleFacts {
    let mut problems = config.schedules.problems.clone();
    for schedule in &config.schedules.list {
        if let Err(problem) = schedule.zone() {
            problems.push(format!("schedule \"{}\": tz: {problem}", schedule.name));
        }
    }
    ScheduleFacts {
        count: config.schedules.list.len(),
        enabled: config.schedules.list.iter().filter(|schedule| schedule.enabled).count(),
        problems,
    }
}

pub const USAGE: &str = "usage: cursio doctor [--machines] [--machine NAME]
       cursio doctor --agents [--json]
       cursio doctor --session AGENT ID [--cwd DIR] [--json]
       cursio doctor --session AGENT --file FILE [--json]
       what is set up for Cursio, and what is not (changes nothing), and then
       how the last five Threads started, stage by stage; --machines tries to
       reach the machines of the config, --machine NAME looks at another
       computer's; --agents says what the card of each agent says
       (the line that starts it, how it takes tools, how it comes back from a
       session, which of its quirks are on) and, after the cards, how each
       agent stands on this computer (installed, signed in, hooks, adapter,
       sessions, update: files only, no agent is run), as JSON with --json,
       for whoever sets it beside the real agent; --session counts the rows
       that a Thread would show at once from a session of an agent whose files
       Cursio reads, and, for an agent that has a store beside its files
       (Codex's thread store), says in one line when that store was written
       after the files that are read, and prints the lines that the agent said
       to its own program and the Thread did not show (the newest twenty)
";

/// `cursio doctor`.
pub fn command(args: &[String]) -> i32 {
    if args.first().is_some_and(|arg| arg == "--session") {
        return cards::session(&args[1..]);
    }
    let (mut machines, mut agents, mut json) = (false, false, false);
    for arg in args {
        match arg.as_str() {
            "--machines" => machines = true,
            "--agents" => agents = true,
            "--json" => json = true,
            "-h" | "--help" => {
                print!("{USAGE}");
                return 0;
            }
            other => {
                eprintln!("cursio: doctor: {other}?\n{USAGE}");
                return 2;
            }
        }
    }
    if json && !agents {
        eprintln!("cursio: doctor: --json is for --agents\n{USAGE}");
        return 2;
    }
    if agents && machines {
        eprintln!("cursio: doctor: --agents reads the cards of this build and reaches no machine: not with --machines\n{USAGE}");
        return 2;
    }
    if agents {
        return health::agents(json);
    }
    let (text, fine) = render(&lines(&gather(machines)));
    print!("{text}");
    // How the last Threads started, stage by stage (`switch_timeline`): what makes a start slow is read from here.
    print!("\n{}", crate::switch_timeline::doctor_text());
    i32::from(!fine)
}

mod cards;
#[cfg(test)]
mod cards_tests;
// `pub(crate)`: the Diagnostics page of the settings reads how each agent stands from here (`health::standing`), the same facts that `cursio doctor --agents` prints.
pub(crate) mod health;
#[cfg(test)]
mod health_tests;
// How each agent stands, said for the rows of the Diagnostics page of the settings (b2609): only the window asks.
pub(crate) mod standing;
#[cfg(all(test, feature = "gui"))]
mod standing_tests;
pub(crate) mod windows;
#[cfg(test)]
mod windows_tests;
#[cfg(test)]
mod hostile_tests;
#[cfg(test)]
mod plain_lines_tests;
#[cfg(test)]
mod own_log_tests;
#[cfg(test)]
mod store_tests;
#[cfg(test)]
mod tests {
    use super::*;

    pub(super) fn facts() -> Facts {
        Facts {
            server: Probe::Running(2),
            config_path: "~/.config/cursio/config.toml".into(),
            config: ConfigFacts::Fine { agents: 1, machines: 1, legacy_rigs: 0 },
            found: vec!["claude".into(), "codex".into()],
            claude: (Hooked::Yes, "~/.claude/settings.json".into()),
            codex: (Hooked::Yes, "~/.codex/hooks.json".into()),
            others: Vec::new(),
            cursor_managed: None,
            extensions: Vec::new(),
            browser: browser::Standing::Ready {
                name: "Google Chrome".into(),
                path: PathBuf::from("/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"),
            },
            tools: vec![(Agent::Claude, Standing::Current(Vec::new())), (Agent::Codex, Standing::Current(Vec::new()))],
            screen: Some((true, true)),
            machines: vec![MachineFacts { name: "devbox".into(), host: "me@devbox".into(), reached: None }],
            schedules: ScheduleFacts::default(),
            prompts: Vec::new(),
            shell: ShellFacts { on: true, name: "zsh".into() },
            window_log: WindowLogFacts { path: "~/.cursio/window.log".into(), bytes: Some(12_300) },
            warm: Vec::new(),
            windows: None,
            command: CommandFacts {
                state: command_link::State::Linked { at: "/Users/me/.local/bin/cursio".into() },
                binary: Some("/Applications/Cursio.app/Contents/MacOS/cursio".into()),
                home: Some("/Users/me".into()),
                first_run: None,
                outside: None,
                panes: None,
            },
        }
    }

    #[test]
    fn warm_adapters_are_counted_and_none_is_nothing_wrong() {
        let mut facts = facts();
        let warm = |facts: &Facts| lines(facts).into_iter().find(|line| line.what == "warm adapters").expect("the doctor always counts them");
        let (counted, (_, fine)) = (warm(&facts), says(&facts));
        assert!(fine && counted.mark == Mark::Off && counted.says.starts_with("0 ("), "{counted:?}");
        facts.warm = vec![("claude".into(), 4321), ("opencode".into(), 4322)];
        let (counted, (_, fine)) = (warm(&facts), says(&facts));
        assert!(fine && counted.mark == Mark::Ok && counted.says == "2 (claude 4321, opencode 4322)", "{counted:?}");
    }

    #[test]
    fn a_key_of_prompts_that_is_none_of_the_asks_is_something_to_put_right() {
        let mut facts = facts();
        let (text, fine) = says(&facts);
        assert!(fine && !text.contains("[prompts]"), "{text}");
        facts.prompts = vec!["prompts.git_comit is not a key of [prompts]".to_string()];
        let (text, fine) = says(&facts);
        assert!(!fine && text.contains("!!  prompts") && text.contains("prompts.git_comit is not a key of [prompts]"), "{text}");
    }

    #[test]
    fn schedules_are_counted_and_a_wrong_one_is_something_to_put_right() {
        let mut facts = facts();
        // None, and no word about them.
        assert!(!says(&facts).0.contains("schedule"), "{}", says(&facts).0);
        facts.schedules = ScheduleFacts { count: 3, enabled: 2, problems: Vec::new() };
        let (text, fine) = says(&facts);
        assert!(fine && text.contains("3 schedules, 2 on; the session server is running"), "{text}");
        facts.server = Probe::NotRunning;
        let (text, fine) = says(&facts);
        assert!(fine && text.contains("while the session server does"), "{text}");
        facts.schedules.problems = vec!["schedule \"x\": this rule starts a rig, and rigs are gone: choose an agent or a command".to_string()];
        let (text, fine) = says(&facts);
        assert!(!fine && text.contains("!!  schedule") && text.contains("this rule starts a rig, and rigs are gone: choose an agent or a command; it does not run"), "{text}");
        facts.schedules.problems.clear();
        facts.config = ConfigFacts::Fine { agents: 1, machines: 1, legacy_rigs: 2 };
        let (text, fine) = says(&facts);
        assert!(fine && text.contains("--  rigs") && text.contains("2 [[rig]] tables in ~/.config/cursio/config.toml: rigs are gone and these tables can be deleted"), "{text}");
    }

    fn says(facts: &Facts) -> (String, bool) {
        render(&lines(facts))
    }

    /// The line that links the command by hand, for the program of the made-up Mac of `facts()` and the folder `dir`, as the system tells it: `ln -sf` (with
    /// `sudo` where the folder is no one's of the person's) on a Unix, the `New-Item` of PowerShell, which has no `sudo`, on Windows. The link's own name
    /// is joined as the system joins it.
    fn link_line(dir: &Path, sudo: bool) -> String {
        let at = dir.join(command_link::LINK_FILE).display().to_string();
        if cfg!(windows) {
            format!("New-Item -ItemType SymbolicLink -Force -Path '{at}' -Target '/Applications/Cursio.app/Contents/MacOS/cursio'")
        } else {
            format!("{}ln -sf '/Applications/Cursio.app/Contents/MacOS/cursio' '{at}'", if sudo { "sudo " } else { "" })
        }
    }

    #[test]
    fn shell_integration_is_said_to_be_on_for_which_shells_and_off_when_it_is_off() {
        let mut facts = facts();
        let (text, fine) = says(&facts);
        // `zsh` is a shell that Cursio gives its marks to where the system has it; on Windows none of the three is a shell there (`shellint::Kind::of`), and the line says so.
        let covered = if crate::shellint::Kind::of("zsh").is_some() { "so that zsh says" } else { "and zsh is none of them" };
        assert!(fine && text.contains("shell integration") && text.contains(&format!("on for zsh, bash and fish, {covered}")), "{text}");
        facts.shell = ShellFacts { on: true, name: "nu".into() };
        let (text, fine) = says(&facts);
        assert!(fine && text.contains("and nu is none of them"), "{text}");
        facts.shell.on = false;
        let (text, fine) = says(&facts);
        // Off is a choice, not something to put right.
        assert!(fine && text.contains("off (terminal.shell_integration = false)"), "{text}");
    }

    #[test]
    fn when_all_is_set_up_nothing_is_left_to_do() {
        let (text, fine) = says(&facts());
        assert!(fine, "{text}");
        assert!(text.contains("running, with 2 panes"), "{text}");
        assert!(text.contains("1 agent of your own, 1 machine"), "{text}");
        assert!(text.contains("claude, codex"), "{text}");
        assert!(text.contains("Cursio hears when Claude Code works, waits and is done"), "{text}");
        assert!(text.contains("devbox") && text.contains("--machines"), "{text}");
        assert!(text.trim_end().ends_with("Nothing is left to do."), "{text}");
        assert!(!text.contains("!!"), "{text}");
    }

    #[test]
    fn an_agent_whose_hooks_are_missing_is_something_to_do_with_the_way_to_do_it() {
        let mut facts = facts();
        facts.claude = (Hooked::No, "~/.claude/settings.json".into());
        facts.codex = (Hooked::Partly(2, 6), "~/.codex/hooks.json".into());
        let (text, fine) = says(&facts);
        assert!(!fine, "{text}");
        assert!(text.contains("Cursio cannot tell what Claude Code is doing"), "{text}");
        assert!(text.contains("-> cursio hooks install claude"), "{text}");
        assert!(text.contains("only 2 of 6 in ~/.codex/hooks.json"), "{text}");
        assert!(text.contains("-> cursio hooks install codex"), "{text}");
        assert!(text.trim_end().ends_with("2 things to put right (the !! lines)."), "{text}");
    }

    /// What an install of an older Cursio looks like to this one: some of the events that the card lists have its hook and some do not (Claude Code and Cursor
    /// Agent have taken events since, so the settings that were written before have fewer). The doctor says what that is and which command brings it up to date, and
    /// the line is the same for every agent that has a list of events.
    #[test]
    fn a_list_shorter_than_this_cursios_is_an_older_install_and_the_command_brings_it_up_to_date() {
        let mut facts = facts();
        facts.found = ["claude", "codex", "gemini", "cursor-agent", "grok"].map(String::from).to_vec();
        facts.claude = (Hooked::Partly(10, 12), "~/.claude/settings.json".into());
        facts.codex = (Hooked::Partly(2, 6), "~/.codex/hooks.json".into());
        facts.others = vec![
            ("Gemini CLI", "gemini", "gemini", (Hooked::Partly(3, 4), "~/.gemini/settings.json".into())),
            ("Cursor Agent", "cursor-agent", "cursor", (Hooked::Partly(9, 11), "~/.cursor/hooks.json".into())),
            ("Grok", "grok", "grok", (Hooked::Partly(2, 3), "~/.grok/hooks/cursio.json".into())),
        ];
        let all = lines(&facts);
        for (program, word, counts, place) in [
            ("claude", "claude", "10 of 12", "~/.claude/settings.json"),
            ("codex", "codex", "2 of 6", "~/.codex/hooks.json"),
            ("gemini", "gemini", "3 of 4", "~/.gemini/settings.json"),
            ("cursor-agent", "cursor", "9 of 11", "~/.cursor/hooks.json"),
            ("grok", "grok", "2 of 3", "~/.grok/hooks/cursio.json"),
        ] {
            let hooks = all.iter().find(|line| line.what == format!("{program} hooks")).unwrap_or_else(|| panic!("no line for {program}"));
            assert_eq!(hooks.mark, Mark::Fix, "{program}");
            assert_eq!(
                hooks.says,
                format!("only {counts} in {place}, an older install: the command below brings it up to date (hooks that are not Cursio's are left alone)"),
                "{program}"
            );
            assert_eq!(hooks.fix.as_deref(), Some(format!("cursio hooks install {word}").as_str()), "{program}");
        }
        // The command is told under each line, and it is a line for the person to run: the doctor itself writes nothing.
        let (text, fine) = render(&all);
        assert!(!fine && text.trim_end().ends_with("5 things to put right (the !! lines)."), "{text}");
        assert_eq!(text.matches("-> cursio hooks install ").count(), 5, "{text}");
    }

    /// Cursor's file of hooks for a whole Windows machine is `C:\ProgramData\Cursor\hooks.json` (the "Enterprise" level of Cursor's hooks: a Mac keeps it under
    /// `/Library/Application Support/Cursor` and Linux under `/etc/cursor`). The place is written out here as it is, so that a change of it is seen.
    #[test]
    fn cursors_managed_hooks_file_is_at_a_place_that_is_written_out_and_asked_by_that_place_alone() {
        assert_eq!(cursor_managed_hooks(r"C:\ProgramData"), r"C:\ProgramData\Cursor\hooks.json");
        // The folder is the one that Windows names (`%ProgramData%`), which may be on another drive, and a `\` at its end does not make a second one.
        assert_eq!(cursor_managed_hooks(r"D:\ProgramData"), r"D:\ProgramData\Cursor\hooks.json");
        assert_eq!(cursor_managed_hooks(r"C:\ProgramData\"), r"C:\ProgramData\Cursor\hooks.json");
        // Only a file that is there is told, and what is asked is the one place: no folder is listed and no file is opened.
        let asked = std::cell::RefCell::new(Vec::new());
        let there = |at: &str| {
            asked.borrow_mut().push(at.to_string());
            at == r"C:\ProgramData\Cursor\hooks.json"
        };
        assert_eq!(managed_hooks_in(r"C:\ProgramData", there), Some(r"C:\ProgramData\Cursor\hooks.json".to_string()));
        assert_eq!(managed_hooks_in(r"C:\Elsewhere", there), None);
        assert_eq!(*asked.borrow(), [r"C:\ProgramData\Cursor\hooks.json", r"C:\Elsewhere\Cursor\hooks.json"]);
    }

    #[test]
    fn a_managed_hooks_file_of_cursor_is_one_line_that_says_it_is_there_and_is_nothing_to_put_right() {
        let mut facts = facts();
        let (text, _) = says(&facts);
        assert!(!text.contains("managed hooks") && !text.contains("ProgramData"), "no file, no line: {text}");
        facts.cursor_managed = Some(cursor_managed_hooks(r"C:\ProgramData"));
        let all = lines(&facts);
        let managed: Vec<&Line> = all.iter().filter(|line| line.what == "cursor managed hooks").collect();
        assert_eq!(managed.len(), 1, "one line");
        assert_eq!(managed[0].mark, Mark::Ok);
        assert!(managed[0].says.starts_with(r"C:\ProgramData\Cursor\hooks.json is there: "), "{}", managed[0].says);
        assert!(managed[0].says.contains("does not read or change it"), "{}", managed[0].says);
        assert_eq!(managed[0].fix, None);
        // Nothing is left to do because of it.
        let (text, fine) = render(&all);
        assert!(fine && text.trim_end().ends_with("Nothing is left to do."), "{text}");
    }

    #[test]
    fn an_agent_that_is_not_here_has_no_line() {
        let mut facts = facts();
        facts.found = vec!["claude".into()];
        facts.codex = (Hooked::NotHere, "~/.codex/hooks.json".into());
        let (text, fine) = says(&facts);
        assert!(fine, "{text}");
        assert!(!text.contains("codex hooks"), "{text}");
        // One that is installed and has not been run is not a failure.
        facts.found.push("codex".into());
        let (text, fine) = says(&facts);
        assert!(fine, "{text}");
        assert!(text.contains("codex hooks") && text.contains("has not been run here yet"), "{text}");
    }

    #[test]
    fn the_extensions_of_pi_and_opencode_are_told_like_the_hooks_of_the_others() {
        let mut facts = facts();
        facts.found = vec!["pi".into(), "opencode".into()];
        facts.extensions = vec![
            (plugins::Which::Pi, (Hooked::Yes, "~/.pi/agent/extensions/cursio.ts".into())),
            (plugins::Which::OpenCode, (Hooked::No, "~/.config/opencode/plugins/cursio.js".into())),
        ];
        let (text, fine) = says(&facts);
        assert!(!fine, "{text}");
        assert!(text.contains("in ~/.pi/agent/extensions/cursio.ts: Cursio hears when pi works, waits and is done"), "{text}");
        assert!(text.contains("not in ~/.config/opencode/plugins/cursio.js: Cursio cannot tell what OpenCode is doing"), "{text}");
        assert!(text.contains("-> cursio hooks install opencode"), "{text}");
        assert!(!text.contains("-> cursio hooks install pi"), "{text}");

        // From an older Cursio.
        facts.extensions[0].1.0 = Hooked::Old;
        let (text, _) = says(&facts);
        assert!(text.contains("is from an older Cursio") && text.contains("-> cursio hooks install pi"), "{text}");

        // Not here, and not run here: no line.
        facts.found.clear();
        facts.extensions = vec![(plugins::Which::Pi, (Hooked::NotHere, "~/.pi/agent/extensions/cursio.ts".into()))];
        let (text, fine) = says(&facts);
        assert!(fine && !text.contains("pi hooks"), "{text}");
    }

    #[test]
    fn omp_and_dsh_have_nothing_to_put_in_and_are_told_so_when_they_are_here() {
        let mut facts = facts();
        let (text, _) = says(&facts);
        assert!(!text.contains("omp hooks") && !text.contains("dsh"), "{text}");
        facts.found = vec!["omp".into(), "dsh".into()];
        let (text, fine) = says(&facts);
        assert!(fine, "{text}");
        assert!(text.contains("omp hooks") && text.contains("omp tells it when it works, waits and is done by itself"), "{text}");
        assert!(text.contains("has no screen of its own: Cursio talks with it over ACP"), "{text}");
    }

    #[test]
    fn what_cannot_be_read_is_something_to_do_and_hooks_codex_will_not_run_are_too() {
        let mut facts = facts();
        facts.claude = (Hooked::Unreadable("~/.claude/settings.json is not valid JSON (x)".into()), "~/.claude/settings.json".into());
        let (text, fine) = says(&facts);
        assert!(!fine, "{text}");
        assert!(text.contains("is not valid JSON"), "{text}");
        assert!(text.trim_end().ends_with("1 thing to put right (the !! lines)."), "{text}");

        // Codex has them, and skips them until it is told to trust them.
        let mut facts = self::facts();
        facts.codex = (Hooked::Untrusted(6), "~/.codex/hooks.json".into());
        let (text, fine) = says(&facts);
        assert!(!fine, "{text}");
        let line: Vec<&str> = text.lines().filter(|line| line.contains("codex hooks")).collect();
        assert!(line[0].trim_start().starts_with("!!"), "{text}");
        assert!(line[0].contains("Codex skips 6 of Cursio's hooks until it is told to trust them"), "{text}");
        assert!(text.contains("-> cursio hooks install codex"), "{text}");
    }

    #[test]
    fn a_server_that_does_not_answer_is_something_to_do_and_a_missing_one_is_not() {
        let mut facts = facts();
        facts.server = Probe::Troubled("the session server speaks version 2, this window 1".into());
        let (text, fine) = says(&facts);
        assert!(!fine, "{text}");
        assert!(text.contains("speaks version 2") && text.contains("-> cursio --kill-server"), "{text}");
        facts.server = Probe::NotRunning;
        let (text, fine) = says(&facts);
        assert!(fine && text.contains("not running"), "{text}");
    }

    #[test]
    fn a_broken_config_is_something_to_do_and_a_missing_one_is_not() {
        let mut facts = facts();
        facts.config = ConfigFacts::Missing;
        let (text, fine) = says(&facts);
        assert!(fine && text.contains("Open settings"), "{text}");
        facts.config = ConfigFacts::Broken("~/.config/cursio/config.toml: expected `=` at line 3".into());
        let (text, fine) = says(&facts);
        assert!(!fine && text.contains("expected `=` at line 3"), "{text}");
        assert!(text.contains("the defaults are used until it is put right"), "{text}");
        // A file that is read with a value left out says what is used itself (`Config::load`), and the defaults are not all that is.
        let left = config::LeftOut { key: "theme".into(), line: 2, column: 9, said: "invalid type".into() };
        facts.config = ConfigFacts::Broken(format!("~/.config/cursio/config.toml: {}", config::LeftOut::said_in_a_line(&[left])));
        let (text, fine) = says(&facts);
        assert!(!fine && text.contains("theme is left out") && text.contains("the rest of the file is used"), "{text}");
        assert!(!text.contains("the defaults are used"), "{text}");
    }

    #[test]
    fn nothing_running_and_nothing_installed_is_a_fresh_start_not_a_failure() {
        let mut facts = facts();
        facts.server = Probe::NotRunning;
        facts.found.clear();
        facts.claude.0 = Hooked::NotHere;
        facts.codex.0 = Hooked::NotHere;
        facts.browser = browser::Standing::NotFound;
        let (text, fine) = says(&facts);
        assert!(fine, "{text}");
        assert!(text.contains("not running"), "{text}");
        assert!(text.contains("none of the usual ones"), "{text}");
        assert!(text.contains("CURSIO_BROWSER"), "{text}");
    }

    #[test]
    fn the_browser_line_says_which_one_is_used_or_what_to_do_and_that_on_windows_it_is_not_there_yet() {
        let mut facts = facts();
        let said = |facts: &Facts| {
            let lines = lines(facts);
            let line = lines.iter().find(|line| line.what == "browser").expect("every system has the browser line").clone();
            (line.mark, line.says)
        };
        let (mark, says) = said(&facts);
        // The app is put together from the parts of its path (`browser::place_of`), and a Windows joins them with `\`, the root too.
        let app = if cfg!(windows) { "\\Applications\\Google Chrome.app" } else { "/Applications/Google Chrome.app" };
        assert!(mark == Mark::Ok && says.starts_with(&format!("{app}, for `cursio browser`")), "{says}");
        facts.browser = browser::Standing::Chosen { path: PathBuf::from("/opt/brave/brave") };
        assert!(said(&facts).1.starts_with("/opt/brave/brave, the one you chose, for `cursio browser`"), "{}", said(&facts).1);
        facts.browser = browser::Standing::NotFound;
        let (mark, says) = said(&facts);
        assert!(mark == Mark::Off && says.contains("Settings, Tools, Browser") && says.contains("CURSIO_BROWSER"), "{says}");
        facts.browser = browser::Standing::ChosenMissing { path: PathBuf::from("/gone/chrome") };
        let (mark, says) = said(&facts);
        assert!(mark == Mark::Off && says.contains("the browser you chose is not there: /gone/chrome") && says.contains("choose another"), "{says}");
        facts.browser = browser::Standing::NotOnThisSystemYet;
        let (mark, says) = said(&facts);
        assert!(mark == Mark::Off && says == "not on Windows yet: it comes in a later build", "{says}");
    }

    #[test]
    fn tools_that_agents_do_not_have_yet_are_offered_and_stale_ones_are_to_put_right() {
        let mut facts = facts();
        let (text, _) = says(&facts);
        assert!(text.contains("claude tools") && text.contains("on Claude Code's list"), "{text}");

        // Not on the list: a thing that can be done, not one that must.
        facts.tools = vec![(Agent::Claude, Standing::Absent), (Agent::Codex, Standing::Absent)];
        facts.found = vec!["claude".into()];
        let (text, fine) = says(&facts);
        assert!(fine, "{text}");
        assert!(text.contains("Claude Code cannot yet start agents") && text.contains("-> cursio mcp install claude"), "{text}");
        assert!(!text.contains("codex tools"), "an agent that is not here has no line: {text}");

        // On the list, and starting what is not here.
        facts.tools = vec![(Agent::Claude, Standing::Elsewhere { command: "/old/cursio".into(), gone: true })];
        let (text, fine) = says(&facts);
        assert!(!fine, "{text}");
        assert!(text.contains("starts /old/cursio for Cursio's tools, which is not there any more"), "{text}");
        facts.tools = vec![(Agent::Claude, Standing::Elsewhere { command: "/other/cursio".into(), gone: false })];
        assert!(says(&facts).0.contains("and that is not this cursio"));
        facts.tools = vec![(Agent::Claude, Standing::Broken("is not valid JSON (x)".into()))];
        let (text, fine) = says(&facts);
        assert!(!fine && text.contains("is not valid JSON (x)"), "{text}");

        // What it was told to serve is said, and what that lets it do.
        facts.tools = vec![(Agent::Claude, Standing::Current(vec!["--screen".into(), "--screen-only".into(), "Cursio".into()]))];
        let (text, _) = says(&facts);
        assert!(text.contains("(cursio mcp --screen --screen-only Cursio)"), "{text}");
        assert!(text.contains("it can see and work the windows of Cursio ("), "{text}");
        assert!(!text.contains("run agents in Cursio's panes"), "the panes were not asked for: {text}");
        facts.tools = vec![(Agent::Claude, Standing::Current(Vec::new()))];
        assert!(says(&facts).0.contains("it can run agents in Cursio's panes, use Cursio's browser and read the project's files and git state, and start and archive tasks"));
    }

    #[test]
    fn the_screen_is_fine_when_macos_allows_it_and_offered_when_it_does_not() {
        let mut facts = facts();
        let (text, fine) = says(&facts);
        assert!(fine && text.contains("macOS lets this app see windows and work the mouse and keyboard"), "{text}");
        facts.screen = Some((false, true));
        let (text, fine) = says(&facts);
        assert!(fine, "it is not needed for the rest: {text}");
        assert!(text.contains("has not let this app see windows;"), "{text}");
        assert!(text.contains("-> cursio screen check --ask"), "{text}");
        facts.screen = Some((true, false));
        assert!(says(&facts).0.contains("has not let this app work the mouse and keyboard;"));
        facts.screen = Some((false, false));
        assert!(says(&facts).0.contains("see windows, or work the mouse and keyboard;"));
        facts.screen = None;
        assert!(!says(&facts).0.contains("screen"), "not a Mac, nothing to say");
    }

    #[test]
    fn a_machine_that_was_tried_is_reached_or_says_why_not() {
        let mut facts = facts();
        facts.machines = vec![
            MachineFacts { name: "devbox".into(), host: "me@devbox".into(), reached: Some(Ok(())) },
            MachineFacts {
                name: "build".into(),
                host: "me@build".into(),
                reached: Some(Err("me@build: Permission denied (publickey).\n\nCursio logs in without asking for anything.".into())),
            },
        ];
        let (text, fine) = says(&facts);
        assert!(!fine, "{text}");
        assert!(text.contains("me@devbox: reached"), "{text}");
        assert!(text.contains("Permission denied (publickey). / Cursio logs in without asking"), "{text}");
    }

    #[test]
    fn gemini_cursor_and_grok_are_told_like_the_hooks_of_the_others() {
        let mut facts = facts();
        facts.found = vec!["gemini".into(), "cursor-agent".into(), "grok".into()];
        facts.others = vec![
            ("Gemini CLI", "gemini", "gemini", (Hooked::Yes, "~/.gemini/settings.json".into())),
            ("Cursor Agent", "cursor-agent", "cursor", (Hooked::Yes, "~/.cursor/hooks.json".into())),
            ("Grok", "grok", "grok", (Hooked::No, "~/.grok/hooks/cursio.json".into())),
        ];
        let (text, fine) = says(&facts);
        assert!(!fine, "{text}");
        assert!(text.contains("Cursio hears when Gemini CLI works, waits and is done"), "{text}");
        assert!(text.contains("cursor-agent hooks") && text.contains("Cursio reads that off its screen"), "{text}");
        assert!(text.contains("Cursio cannot tell what Grok is doing"), "{text}");
        assert!(text.contains("-> cursio hooks install grok"), "{text}");
        assert!(!text.contains("-> cursio hooks install gemini"), "{text}");
    }

    #[test]
    fn the_command_is_said_to_be_linked_and_where_it_goes() {
        use command_link::State;
        let (text, fine) = says(&facts());
        assert!(fine, "{text}");
        assert!(
            text.contains("ok  cursio command") && text.contains("~/.local/bin/cursio is on your PATH and goes to /Applications/Cursio.app/Contents/MacOS/cursio"),
            "{text}"
        );
        // A link that is not on the PATH, and one that nothing can be put into, are not faults of the Mac: they say how, and are `--`.
        let mut facts = facts();
        facts.command.state = State::Missing { place: Some("/Users/me/.local/bin".into()) };
        let (text, fine) = says(&facts);
        assert!(fine && text.contains("--  cursio command") && text.contains("Settings, Terminal, Command line links it into ~/.local/bin"), "{text}");
        assert!(text.contains(&format!("-> {}", link_line(Path::new("/Users/me/.local/bin"), false))), "{text}");
        facts.command.state = State::Missing { place: None };
        let (text, fine) = says(&facts);
        assert!(fine && text.contains(&format!("none of {} is searched by your shell", command_link::PLACES_WORDS)), "{text}");
        // With none of the places on the PATH the usual one is named: `/usr/local/bin` on a Mac, the person's `~\.local\bin` on Windows.
        #[cfg(unix)]
        assert!(text.contains("none of ~/.local/bin, ~/bin, /usr/local/bin and /opt/homebrew/bin is searched by your shell"), "{text}");
        assert!(text.contains(&format!("-> {}", link_line(&command_link::usual_place(Path::new("/Users/me")), true))), "{text}");
    }

    #[test]
    fn a_link_of_cursios_that_goes_elsewhere_is_to_be_put_right_and_a_cursio_of_somebody_elses_is_not() {
        use command_link::State;
        let mut facts = facts();
        facts.command.state = State::Stale { at: "/Users/me/.local/bin/cursio".into(), to: "/Applications/Cursio Old.app/Contents/MacOS/cursio".into(), another: false };
        let (text, fine) = says(&facts);
        assert!(!fine, "{text}");
        assert!(text.contains("!!  cursio command") && text.contains("goes to /Applications/Cursio Old.app/Contents/MacOS/cursio, which is not this Cursio"), "{text}");
        assert!(text.contains("the app was moved or replaced") && !text.contains("another install"), "a link to an app that is gone is not another install's: {text}");
        assert!(text.contains(&format!("-> {}", link_line(Path::new("/Users/me/.local/bin"), false))), "{text}");
        facts.command.state = State::Elsewhere { at: "/opt/homebrew/bin/cursio".into() };
        let (text, fine) = says(&facts);
        assert!(fine && text.contains("--  cursio command") && text.contains("/opt/homebrew/bin/cursio is not a link of Cursio's"), "{text}");
        assert!(!text.contains("-> ln -sf") && !text.contains("-> New-Item"), "nothing is offered over a file that is not ours: {text}");
    }

    #[test]
    fn a_link_to_another_install_of_cursio_is_said_to_be_another_installs_and_to_stay_when_this_one_goes() {
        use command_link::State;
        let mut facts = facts();
        facts.command.state = State::Stale { at: "/Users/me/.local/bin/cursio".into(), to: "/Applications/Cursio Beta.app/Contents/MacOS/cursio".into(), another: true };
        let (text, fine) = says(&facts);
        assert!(!fine, "a link that does not go to this Cursio is still said to be put right: {text}");
        assert!(text.contains("goes to /Applications/Cursio Beta.app/Contents/MacOS/cursio, which is another install of Cursio, not this one"), "{text}");
        assert!(text.contains("taking this Cursio away leaves it as it is"), "{text}");
        assert!(!text.contains("the app was moved or replaced"), "the app is there: {text}");
        assert!(text.contains(&format!("-> {}", link_line(Path::new("/Users/me/.local/bin"), false))), "the line that makes it go to this Cursio is the person's to run: {text}");
    }

    #[test]
    fn a_cursio_that_is_not_in_applications_or_cannot_see_its_path_says_it_did_not_look() {
        use command_link::State;
        let mut facts = facts();
        facts.command = CommandFacts { state: State::NotInApplications, binary: None, home: Some("/Users/me".into()), first_run: None, outside: None, panes: None };
        let (text, fine) = says(&facts);
        assert!(fine && text.contains("this cursio is not in an Applications folder, so it makes no link"), "{text}");
        facts.command.state = State::Unknown;
        let (text, fine) = says(&facts);
        assert!(fine && text.contains("the PATH of this shell is not known"), "{text}");
    }

    #[test]
    fn a_link_that_cursio_made_by_itself_says_so_and_one_that_was_removed_is_not_made_again() {
        use command_link::{State, first_run::Marker};
        let mut facts = facts();
        facts.command.first_run = Some(Marker::Linked);
        let (text, fine) = says(&facts);
        assert!(fine && text.contains("which Cursio linked when it first ran: type cursio in any terminal"), "{text}");
        for other in [Marker::Asked, Marker::Removed, Marker::Left] {
            facts.command.first_run = Some(other);
            let (text, _) = says(&facts);
            assert!(!text.contains("first ran"), "{other:?}: only a link that Cursio made itself says so: {text}");
        }
        facts.command.state = State::Missing { place: Some("/Users/me/.local/bin".into()) };
        facts.command.first_run = Some(Marker::Removed);
        let (text, fine) = says(&facts);
        assert!(fine && text.contains("(you removed the link, so Cursio does not put it back by itself)"), "{text}");
        assert!(text.contains(&format!("-> {}", link_line(Path::new("/Users/me/.local/bin"), false))), "the way to link it again by hand is still given: {text}");
        facts.command.first_run = None;
        let (text, _) = says(&facts);
        assert!(!text.contains("you removed the link"), "{text}");
    }

    #[test]
    fn a_copy_outside_applications_says_why_in_one_line_and_gives_the_line_to_link_it_by_hand() {
        use command_link::{Outside, State};
        let by_hand = "ln -sf '/Users/me/Downloads/Cursio.app/Contents/MacOS/cursio' '/Users/me/.local/bin/cursio'";
        let mut facts = facts();
        facts.command = CommandFacts {
            state: State::NotInApplications,
            binary: None,
            home: Some("/Users/me".into()),
            first_run: None,
            outside: Some((Outside::Elsewhere, Some(by_hand.to_string()))),
            panes: None,
        };
        let (text, fine) = says(&facts);
        assert!(fine && text.contains("--  cursio command") && text.contains("This copy is not in Applications, so Cursio left the command alone"), "{text}");
        assert!(text.contains(&format!("-> {by_hand}")), "{text}");
        assert!(!text.contains("To link it yourself, run"), "the line is the fix line and is said once: {text}");
        for (kind, word) in [(Outside::Image, "disk image"), (Outside::Moved, "temporary place")] {
            facts.command.outside = Some((kind, None));
            let (text, fine) = says(&facts);
            assert!(fine && text.contains(word) && !text.contains("-> ln -sf") && !text.contains("-> New-Item"), "{kind:?}: a link that would not last is not offered: {text}");
        }
    }

    #[test]
    fn the_link_of_the_panes_is_said_where_it_stands_and_is_no_fault_before_the_first_pane() {
        use command_link::panes::Standing;
        let bin = PathBuf::from("/Users/me/.cursio/bin");
        let program = PathBuf::from("/Applications/Cursio.app/Contents/MacOS/cursio");
        let mut facts = facts();
        let (text, _) = says(&facts);
        assert!(!text.contains("cursio in panes"), "no home to say it in, no line: {text}");
        facts.command.panes = Some((bin.clone(), Standing::Here(program.clone())));
        let (text, fine) = says(&facts);
        assert!(
            fine && text.contains("ok  cursio in panes")
                && text.contains("~/.cursio/bin/cursio goes to /Applications/Cursio.app/Contents/MacOS/cursio: every pane of this Cursio finds it first on its PATH"),
            "{text}"
        );
        facts.command.panes = Some((bin.clone(), Standing::NotYet));
        let (text, fine) = says(&facts);
        assert!(fine && text.contains("--  cursio in panes") && text.contains("~/.cursio/bin/cursio is made when the first pane starts"), "{text}");
        facts.command.panes = Some((bin.clone(), Standing::Elsewhere("/Applications/Cursio Old.app/Contents/MacOS/cursio".into())));
        let (text, fine) = says(&facts);
        assert!(fine && text.contains("which is not this program") && text.contains("the next pane that starts puts it right"), "{text}");
        facts.command.panes = Some((bin, Standing::Stranger));
        let (text, fine) = says(&facts);
        assert!(fine && text.contains("is not a link of Cursio's, so Cursio leaves it as it is and puts no folder on the PATH of a pane"), "{text}");
    }

    #[test]
    fn the_window_log_is_said_in_one_line_with_its_place_and_size_and_none_yet_is_no_fault() {
        let mut facts = facts();
        let (text, fine) = says(&facts);
        let line = text.lines().find(|line| line.contains("window log")).expect("a line for the window's log");
        assert!(fine && line.trim_start().starts_with("ok") && line.contains("~/.cursio/window.log") && line.contains("(13 KB)"), "{line}");
        assert_eq!(text.lines().filter(|line| line.contains("window log")).count(), 1, "one line: {text}");
        facts.window_log.bytes = None;
        let (text, fine) = says(&facts);
        let line = text.lines().find(|line| line.contains("window log")).unwrap();
        assert!(fine && line.trim_start().starts_with("--") && line.contains("none yet") && line.contains("~/.cursio/window.log"), "{line}");
        // An empty file is a file that is there: 0 KB is not "none yet".
        facts.window_log.bytes = Some(0);
        assert!(says(&facts).0.contains("(0 KB)"));
    }
}
