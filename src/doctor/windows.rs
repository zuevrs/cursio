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
    /// The places that the line of a hook outside a pane is not written with (`hooks::silent_places`), as they are, so that the mark in a name is there to be seen: none where it is written.
    pub hooks_silent: Vec<String>,
    /// The status line of the person's own that Cursio runs inside its own, as it was saved, when it looks written for bash (`limits::looks_posix`): none where there is none or it does not.
    pub posix_status_line: Option<String>,
    /// The bash that Cursio runs that status line in (`limits::original_bash`), as a person reads a place: none where it found none, and the line goes to the shell of a pane.
    pub status_bash: Option<String>,
    /// A bash of Git for Windows that a wider look finds (`limits::git_bash`), as a person reads a place: what `CLAUDE_CODE_GIT_BASH_PATH` could name where `status_bash` is none.
    pub wider_bash: Option<String>,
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
    // The row of `cursio app-server` was here. Mended to the new fact: the relay goes to the socket that Codex keeps in its home (`codex_bridge::find_socket`), so `main` no longer
    // refuses the verb and the window's door to a shared server of Codex tells what is so there, as it does on a Mac.
    // The row of `cursio browser` (verb `browser`) was here. Mended to the new fact: the browser starts on Windows now, on two inherited handles and in a job
    // (`browser::win`), so `main` no longer refuses the verb and `cursio doctor` has a line `browser` (which browser it would run) instead of this one.
    // The row `parent of a program` was here. Mended to the new fact: a hook asks the list of the programs that the system gives (`procinfo::program_list`) for its own parent and
    // walks up through it (`outside::find_agent` over `outside::processes`), through `cmd` inside `cmd` as through the shells of an agent; `procinfo::chain_tests` starts such a chain.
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
    // The line of a hook of an agent that is not in a pane is written with two places as they are; where one has a mark of a shell in it there is no such line, and this is the only
    // place a person is told (b2461). It is one line for all the places, and none where they are plain, so that a PC that has none sees nothing new.
    if !facts.hooks_silent.is_empty() {
        lines.push(line(Mark::Off, "hooks outside a pane", hooks_silent_words(&facts.hooks_silent), None));
    }
    // A status line that the person wrote for bash is run by Claude Code in its Git Bash; where Cursio finds none, it goes to the shell of a pane. One line, and none where there is no such status line or a bash is found.
    if let Some(own) = facts.posix_status_line.as_deref().filter(|_| facts.status_bash.is_none()) {
        lines.push(status_line_without_bash(own, facts.wider_bash.as_deref()));
    }
    lines.push(line(Mark::Ok, "shells with marks", SHELLS_WITH_MARKS, None));
    lines.push(line(Mark::Off, "shells without marks", SHELLS_WITHOUT_MARKS, None));
    lines.push(line(Mark::Ok, "recycle bin", RECYCLE_BIN, None));
    lines
}

/// What the line of the hooks outside a pane says for the places that they are not written with: which places they are, what it costs, what stays as it was, and what puts it right.
pub(super) fn hooks_silent_words(places: &[String]) -> String {
    format!(
        "silent for {}: an agent that you start in a terminal of your own, and not in a pane of Cursio, cannot tell Cursio what it does, because its hook is written with these places as they are and a shell reads a mark in a name (such as & % ^ ! $ or a bracket) by its own rules; an agent in a pane is not touched; keep this program, and CURSIO_HOME where you set it, in folders whose names are a drive and plain letters, digits and spaces",
        places.join(" and ")
    )
}

/// What the line of a status line written for bash says where no bash was found for it: which line it is (as the person wrote it), that it goes to the shell of a pane, which reads it
/// differently, and what puts it right: the variable that Claude Code reads for its own bash set to the one that a wider look found (`wider`), or Git for Windows got.
pub(super) fn status_line_without_bash(own: &str, wider: Option<&str>) -> Line {
    let fix = match wider {
        Some(bash) => setx_line("CLAUDE_CODE_GIT_BASH_PATH", bash),
        None => tr!("install Git for Windows, or set CLAUDE_CODE_GIT_BASH_PATH to the bash.exe of the Git you have").to_string(),
    };
    let says = tr_f!(
        "your own status line ({status}) looks written for bash, and Cursio found no Git Bash to run it in: it goes to the shell of a pane, which reads it differently, and the bar may print nothing",
        status = own
    );
    line(Mark::Fix, "status line", says, Some(&fix))
}

/// `setx VARIABLE VALUE` as a person types it at a prompt, to be run in cmd or in PowerShell (it is said, and never run here): the value in double quotes, as it has always been said, where it has no
/// percent sign. Where it has one, cmd would read `%name%` in it even inside the quotes and put the variable of that name in its place (a Windows path may have one: a folder that is called `%USERNAME%`
/// was made by a program that did not expand it), so then the line is made in pieces, as `word_around_percents` says.
pub(super) fn setx_line(variable: &str, value: &str) -> String {
    if value.contains('%') { format!("setx {variable} {}", word_around_percents(value)) } else { format!("setx {variable} \"{value}\"") }
}

/// What can stand in a word of a command line without a quote and be read the same by cmd, PowerShell and the program that is given the word: letters, digits, and the marks of a path.
fn is_plain_in_a_word(ch: char) -> bool {
    ch.is_alphanumeric() || matches!(ch, '_' | '.' | ':' | '\\' | '/' | '-')
}

/// `value`, which has a percent sign in it, as one word that cmd leaves as it is and that PowerShell and the program read as `value`.
///
/// cmd takes the text between two percent signs for the name of a variable, quotes or none, and puts the variable in its place where one of that name is defined; what it does not
/// take is a name that has a quote in it. So the text between two runs of percent signs is put in double quotes, which the program that reads the word takes out again, and the percent
/// signs stay out of the quotes. Another text is quoted only where it has a mark in it that a shell reads (a space, `&`, a bracket), and the most of a path is left as it is. A quote
/// is never put after a backslash, where the program would read it as a quote of the text: the backslashes at the end of a quoted text are put after the quote. And PowerShell reads a word
/// that begins with a quote as a word of its own, so the word begins with its first letter (and the marks of a path before it, `\\s` of `\\server`), as it is, before the first quote.
fn word_around_percents(value: &str) -> String {
    // The runs of percent signs and the texts between them, in order: one kind, and then the other.
    let mut pieces: Vec<(bool, &str)> = Vec::new();
    let mut rest = value;
    while !rest.is_empty() {
        let percents = rest.starts_with('%');
        let end = rest.find(|ch| (ch == '%') != percents).unwrap_or(rest.len());
        pieces.push((percents, &rest[..end]));
        rest = &rest[end..];
    }
    let mut word = String::new();
    for (at, &(percents, text)) in pieces.iter().enumerate() {
        let between = at > 0 && at + 1 < pieces.len();
        if percents || (!between && text.chars().all(is_plain_in_a_word)) {
            word.push_str(text);
            continue;
        }
        let mut text = text;
        if at == 0 {
            let head = text.char_indices().take_while(|&(_, ch)| is_plain_in_a_word(ch)).find(|&(_, ch)| ch.is_alphanumeric()).map_or(0, |(from, ch)| from + ch.len_utf8());
            word.push_str(&text[..head]);
            text = &text[head..];
        }
        let inside = text.trim_end_matches('\\');
        let backslashes = &text[inside.len()..];
        word.push('"');
        word.push_str(inside);
        // A text of nothing but backslashes cannot stand after its quote: it has no quote to stand after, so each is two, and the quote closes.
        if inside.is_empty() {
            word.push_str(&backslashes.replace('\\', "\\\\"));
        }
        word.push('"');
        if !inside.is_empty() {
            word.push_str(backslashes);
        }
    }
    word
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

/// This program and the `cursio` that the PATH finds, as a person reads their places: the two facts of the line `cursio command`, which the Command line row of Settings tells too
/// (`command_link::OnWindows`).
#[cfg(windows)]
pub(crate) fn command_facts() -> (String, Option<String>) {
    use crate::os_paths::shown;
    let exe = match std::env::current_exe() {
        Ok(path) => shown(&path),
        Err(error) => format!("(it cannot be told where: {})", crate::io_words::why(&error)),
    };
    (exe, crate::agents::find("cursio", &crate::agents::search_dirs()).map(|at| shown(&at)))
}

/// Finds out what Windows has to say. `found` is the list of agents that were found (by `os_exec::find_in`, which tries each name that a program
/// has there); the file of each is looked up again here so that the line can name it.
#[cfg(windows)]
pub(super) fn gather(found: &[String]) -> Option<Facts> {
    use crate::os_paths::shown;
    let dirs = crate::agents::search_dirs();
    let (exe, on_path) = command_facts();
    let data = crate::config::data_dir();
    let shell = crate::pty::user_shell();
    // A shell that is named by a folder and a file is looked for; a bare name is the system's to find (`cmd.exe`, where it always is).
    let is_there = !crate::os_exec::has_separator(&shell) || std::path::Path::new(&shell).is_file();
    Some(Facts {
        exe,
        on_path,
        data: (shown(&data), data.is_dir()),
        shell: Shell { program: shell, is_there },
        console: crate::os_conpty::probe(),
        job: crate::os_conpty::probe_job(),
        agents: found.iter().filter_map(|name| crate::os_exec::find_in(name, &dirs).map(|file| (name.clone(), shown(&file)))).collect(),
        git: crate::disk::git().map(|at| shown(&at)),
        hooks_silent: crate::hooks::silent_places(),
        posix_status_line: crate::limits::posix_original(&crate::limits::usage_dir()),
        status_bash: crate::limits::original_bash().map(|at| shown(&at)),
        wider_bash: crate::limits::git_bash().map(|at| shown(&at)),
    })
}

/// Nothing on a Mac or Linux: the lines there are the ones they always were.
#[cfg(not(windows))]
pub(super) fn gather(_found: &[String]) -> Option<Facts> {
    None
}

#[cfg(test)]
mod setx_tests;
