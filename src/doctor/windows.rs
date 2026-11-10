//! What `cursio doctor` says on Windows and nowhere else: which `cursio` the PATH has, the folder that Cursio writes to, the shell that a pane
//! starts, whether the system can make a pseudo-console for a pane and a job to hold its programs, which agents were found and by which file, whether git is there,
//! which shells have the marks that command blocks need and which have none, where a look that is taken away goes, and what does not work there yet, a line
//! for each. The lines are made from plain facts, so that a test on any system reads them as a person on Windows would; only `gather` asks Windows, and a thing
//! that cannot be asked is a line in words and never a panic.

use super::{line, Line, Mark};

/// What Windows has to say, found out (`gather`) before it is put in words (`places`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Facts {
    /// This program, written as a person reads a place (`%LOCALAPPDATA%\Programs\Cursio\cursio.exe`).
    pub exe: String,
    /// Where a `cursio` is on the PATH, if one is.
    pub on_path: Option<String>,
    /// What Cursio keeps between runs (`config::data_dir`): the folder, and whether it is there yet.
    pub data: (String, bool),
    /// The shell that a pane starts.
    pub shell: Shell,
    /// Whether the system can make a pseudo-console, with the words of why not if it cannot.
    pub console: Result<(), String>,
    /// Whether it can make the job that holds the programs of a pane, with the words if it cannot.
    pub job: Result<(), String>,
    /// The file that was found for each coding agent that was found, as a person reads a place.
    pub agents: Vec<(String, String)>,
    /// The git that Worktrees and Changes ask (on the PATH, or in a folder of the setup of Git for Windows), as a person reads a place, if one was found.
    pub git: Option<String>,
}

/// The shell of a pane, as it is handed to the system.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shell {
    pub program: String,
    /// False when the shell is named by a place and nothing is there.
    pub is_there: bool,
}

/// One thing that does not work on Windows yet.
pub(crate) struct NotYet {
    /// What the line is called.
    pub what: &'static str,
    /// The word of `cursio` that says so and leaves with 3 when it is run on Windows (none where the thing is not a word of its own).
    pub verb: Option<&'static str>,
    pub says: &'static str,
}

/// Everything that does not work on Windows yet, which `cursio doctor` lists and which `main` takes the verbs to refuse from. Where the code fails
/// in words (`os_pty::not_yet`) a test holds the words to a line here, so that a thing that is stubbed out without one is found.
pub(crate) const NOT_YET: &[NotYet] = &[
    NotYet { what: "cursio screen", verb: Some("screen"), says: "not on Windows yet: it works the screen, the mouse and the keyboard of a Mac" },
    NotYet { what: "cursio rail", verb: Some("rail"), says: "not on Windows yet: it is the status panel of a Mac" },
    NotYet { what: "cursio --voice", verb: Some("--voice"), says: "not on Windows yet: dictation is Apple's speech" },
    NotYet {
        what: "cursio app-server",
        verb: Some("app-server"),
        says: "not on Windows yet: it passes on to the shared Codex server, which listens at a Unix address that no program can connect to there",
    },
    NotYet {
        what: "cursio browser",
        verb: Some("browser"),
        says: "not on Windows yet: Chrome is handed its debugging pipe as the descriptors 3 and 4, a way that Windows has no twin of",
    },
    NotYet {
        what: "ending by number",
        verb: None,
        says: "not on Windows yet: a program that Cursio did not start cannot be ended by its number (it can be asked whether it is still there)",
    },
    NotYet {
        what: "asking a group",
        verb: None,
        says: "not on Windows yet: a group that is named by a number cannot be asked to end, only ended at once (the program that leads it and every one that runs under it)",
    },
    NotYet {
        what: "hanging up a group",
        verb: None,
        says: "not on Windows yet: closing a pane tells its programs that their window is gone, and nothing else does",
    },
    NotYet {
        what: "holding a group",
        verb: None,
        says: "not on Windows yet: the programs that Cursio starts for itself are not ended with the one that started them",
    },
    NotYet {
        what: "parent of a program",
        verb: None,
        says: "not on Windows yet: a hook cannot ask which program started it, so it cannot walk up to the agent above it",
    },
    NotYet {
        what: "what runs under an agent",
        verb: None,
        says: "not on Windows yet: the programs that a Thread's agent started are not listed, so a Stop does not end the command that it was running",
    },
    NotYet {
        what: "pictures in memory",
        verb: None,
        says: "not on Windows yet: a picture that a program sends by shared memory is refused, and the program is left to send it directly",
    },
];

/// What the line of the shells that have marks says. What is named is what the code does (`os_shell::prompt_marks` for PowerShell and `cmd`, `os_shell::unix_shell` for
/// the other two), and a test holds the words to it; `docs/WINDOWS.md` says the same.
pub(crate) const SHELLS_WITH_MARKS: &str = "PowerShell 7, Windows PowerShell, cmd, Git Bash and WSL (where its shell is bash) are started with marks on their prompts, which command blocks need: nothing is written to a file of yours, and cmd cannot say where a command starts or ends";

/// What the line of the shells that have none says.
pub(crate) const SHELLS_WITHOUT_MARKS: &str = "any other shell (zsh or fish in WSL, nu, xonsh; a bash named without its folder, or the bash.exe in the folder of Windows, which is WSL's; the launcher of a distribution such as ubuntu.exe) is started as it is, and its pane has no command blocks unless the shell marks its own prompts";

/// What the line of the Recycle Bin says (`os_recycle`, `theme::custom::delete`).
pub(crate) const RECYCLE_BIN: &str = "taking a custom look away puts its file in the Recycle Bin, from where it can be put back; on a drive that has none, the system asks before it deletes the file for good";

/// The lines that stand, on Windows, where the `cursio` command and the pane's command stand elsewhere (a Mac links `cursio` into a folder of the
/// PATH; Windows has no such folder that Cursio may write to), with where Cursio writes, the shell of a pane, the pseudo-console, which shells have marks and
/// which have none, and where a look that is taken away goes.
pub(super) fn places(facts: &Facts) -> Vec<Line> {
    let mut lines = Vec::new();
    lines.push(match &facts.on_path {
        Some(at) => line(Mark::Ok, "cursio command", format!("{at} is on your PATH: type cursio in any terminal"), None),
        None => line(
            Mark::Off,
            "cursio command",
            format!(
                "no `cursio` is on your PATH, so a terminal outside Cursio finds nothing to type (a pane of Cursio has its folder first on its PATH, and finds it); Cursio makes no link on Windows yet: run {}, or add its folder to your PATH",
                facts.exe
            ),
            None,
        ),
    });
    let (folder, there) = &facts.data;
    lines.push(if *there {
        line(Mark::Ok, "data folder", format!("{folder}: where Cursio writes what it keeps (the layout, the session server's port and key, the logs)"), None)
    } else {
        line(Mark::Off, "data folder", format!("{folder}: not there yet; the window or the session server makes it when it starts"), None)
    });
    lines.push(if facts.shell.is_there {
        line(
            Mark::Ok,
            "shell",
            format!(
                "{}: what a pane starts (SHELL where something sets it, as Git Bash does, else the first of pwsh, Windows PowerShell and cmd that is there)",
                facts.shell.program
            ),
            None,
        )
    } else {
        line(
            Mark::Fix,
            "shell",
            format!("{} is not there, so a pane cannot start; set SHELL to a shell that is, or clear it", facts.shell.program),
            None,
        )
    });
    lines.push(match &facts.console {
        Ok(()) => line(Mark::Ok, "pseudo-console", "the system makes one (ConPTY): a pane has a screen of its own to run its shell on", None),
        Err(words) => line(
            Mark::Fix,
            "pseudo-console",
            format!("the system cannot make one: {words}; a pane needs Windows 10 version 1809 or later"),
            None,
        ),
    });
    lines.push(match &facts.job {
        Ok(()) => line(Mark::Ok, "pane programs", "the system makes the job that ends a pane's programs together, with what they started, when the pane is closed", None),
        Err(words) => line(
            Mark::Off,
            "pane programs",
            format!("the system cannot make a job for them: {words}; closing a pane ends its shell and not what the shell started"),
            None,
        ),
    });
    // Worktrees and Changes ask git: a PC without it is told where to get it, in the words that the program says at start (`win_git`).
    lines.push(match &facts.git {
        Some(at) => line(Mark::Ok, "git", format!("{at}: what Worktrees and Changes ask"), None),
        None => line(Mark::Fix, "git", crate::win_git::missing_words(), None),
    });
    lines.push(line(Mark::Ok, "shells with marks", SHELLS_WITH_MARKS, None));
    lines.push(line(Mark::Off, "shells without marks", SHELLS_WITHOUT_MARKS, None));
    lines.push(line(Mark::Ok, "recycle bin", RECYCLE_BIN, None));
    lines
}

/// The coding agents that were found, each with the file that was found for it (`claude.exe`, `cursor-agent.cmd`): a program on Windows has more
/// than one name, and which of them was found is what a person looks for when an agent does not start.
pub(super) fn agents_found(found: &[String], facts: &Facts) -> String {
    found
        .iter()
        .map(|name| match facts.agents.iter().find(|(agent, _)| agent == name) {
            Some((_, file)) => format!("{name} ({file})"),
            None => name.clone(),
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// One line for each thing that does not work on Windows yet.
pub(super) fn not_yet() -> Vec<Line> {
    NOT_YET.iter().map(|row| line(Mark::Off, row.what, row.says, None)).collect()
}

/// Finds out what Windows has to say. `found` is the list of agents that were found (by `os_exec::find_in`, which tries each name that a program
/// has there); the file of each is looked up again here so that the line can name it.
#[cfg(windows)]
pub(super) fn gather(found: &[String]) -> Option<Facts> {
    use crate::os_paths::shown;
    let dirs = crate::agents::search_dirs();
    let exe = match std::env::current_exe() {
        Ok(path) => shown(&path),
        Err(error) => format!("(it cannot be told where: {})", crate::io_words::why(&error)),
    };
    let data = crate::config::data_dir();
    let shell = crate::pty::user_shell();
    // A shell that is named by a folder and a file is looked for; a bare name is the system's to find (`cmd.exe`, where it always is).
    let is_there = !crate::os_exec::has_separator(&shell) || std::path::Path::new(&shell).is_file();
    Some(Facts {
        exe,
        on_path: crate::agents::find("cursio", &dirs).map(|at| shown(&at)),
        data: (shown(&data), data.is_dir()),
        shell: Shell { program: shell, is_there },
        console: crate::os_conpty::probe(),
        job: crate::os_conpty::probe_job(),
        agents: found.iter().filter_map(|name| crate::os_exec::find_in(name, &dirs).map(|file| (name.clone(), shown(&file)))).collect(),
        git: crate::disk::git().map(|at| shown(&at)),
    })
}

/// Nothing on a Mac or Linux: the lines there are the ones they always were.
#[cfg(not(windows))]
pub(super) fn gather(_found: &[String]) -> Option<Facts> {
    None
}
