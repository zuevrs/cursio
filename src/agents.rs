//! The coding agents the palette can start: the well-known ones that are
//! installed here, and whatever the user listed in the config.
//!
//! An agent is just a command line. It is typed into a fresh shell of the
//! user's own, so that the same PATH, aliases and version managers apply as
//! in any terminal, and the pane is a shell again when the agent ends.

use crate::config::Config;
use std::collections::HashSet;
use std::io::Read;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// An agent that has no screen Cursio can use, or is better talked with than
/// looked at: `cursio acp` runs it in the pane and talks with it over the
/// Agent Client Protocol, so that Cursio knows exactly what it is doing. A
/// pane has `CURSIO_BIN`, which is where this Cursio is.
macro_rules! acp {
    ($name:literal, $command:literal) => {
        concat!("\"$CURSIO_BIN\" acp --name \"", $name, "\" -- ", $command)
    };
}

/// The agents Cursio knows by name: how they are shown, and how they are run.
///
/// Every one of them runs in a pane, as it would in any terminal; the ones
/// that say how they are (Claude Code, Codex, omp, pi, OpenCode) are followed
/// exactly, and for the others Cursio looks at the screen. The ones marked
/// ACP are run through `cursio acp` (the commands are the ones of the ACP
/// registry, https://agentclientprotocol.com/get-started/registry): they are
/// followed exactly as well, in a screen that is Cursio's own.
///
/// An agent that has both forms is one entry, started in its own screen unless
/// the config asks for ACP (`acp_agents`, which the settings turn on and off);
/// the entry that is marked ACP is the other form of the one before it.
///
/// What is not installed is not offered.
const KNOWN: &[(&str, &str)] = &[
    ("Claude Code", "claude"),
    ("Codex", "codex"),
    ("omp", "omp"),
    ("pi", "pi"),
    ("OpenCode", "opencode"),
    ("dsh", acp!("dsh", "dsh --profile acp")),
    ("Gemini CLI", "gemini"),
    ("Cursor Agent", "cursor-agent"),
    ("GitHub Copilot", "copilot"),
    ("Qwen Code", "qwen"),
    ("Kimi CLI", "kimi"),
    ("Kilo", "kilo"),
    ("Cline", "cline"),
    ("Auggie", "auggie"),
    ("Mistral Vibe", "vibe"),
    ("Qoder", "qodercli"),
    ("CodeBuddy", "codebuddy"),
    ("Junie", "junie"),
    ("Devin", "devin"),
    ("Grok", "grok"),
    ("OpenHands", "openhands"),
    ("Kiro", "kiro-cli"),
    ("Aider", "aider"),
    ("Amp", "amp"),
    ("Droid", "droid"),
    ("Crush", "crush"),
    ("Goose", "goose"),
    ("Qodo Command", "qodo"),
    ("Trae Agent", "trae-cli"),
    ("Letta Code", "letta"),
    ("Continue", "cn"),
    ("Plandex", "plandex"),
    ("gptme", "gptme"),
    ("Open Interpreter", "interpreter"),
    ("Tabnine", "tabnine"),
    ("Blackbox", "blackbox"),
    ("Kode", "kode"),
    ("Antigravity", "agy"),
    ("Autohand Code", "autohand"),
    ("Cortex Code", "cortex"),
    ("DimCode", "dimcode"),
    ("Dirac", "dirac"),
    ("fast-agent", "fast-agent"),
    ("Kimchi", "kimchi"),
    ("Minion Code", "minion-code"),
    ("Stakpak", "stakpak"),
    ("VT Code", "vtcode"),
    ("siGit Code", "sigit"),
    ("Harn", "harn"),
    ("DeepAgents", "deepagents"),
    ("omp (ACP)", acp!("omp", "omp acp")),
    ("OpenCode (ACP)", acp!("OpenCode", "opencode acp")),
    ("Gemini CLI (ACP)", acp!("Gemini CLI", "gemini --acp")),
    ("Cursor Agent (ACP)", acp!("Cursor Agent", "cursor-agent acp")),
    ("GitHub Copilot (ACP)", acp!("GitHub Copilot", "copilot --acp")),
    ("Qwen Code (ACP)", acp!("Qwen Code", "qwen --acp")),
    ("Kimi CLI (ACP)", acp!("Kimi CLI", "kimi acp")),
    ("Kilo (ACP)", acp!("Kilo", "kilo acp")),
    ("Cline (ACP)", acp!("Cline", "cline --acp")),
    ("Auggie (ACP)", acp!("Auggie", "auggie --acp")),
    ("Mistral Vibe (ACP)", acp!("Mistral Vibe", "vibe-acp")),
    ("Qoder (ACP)", acp!("Qoder", "qodercli --acp")),
    ("CodeBuddy (ACP)", acp!("CodeBuddy", "codebuddy --acp")),
    ("Junie (ACP)", acp!("Junie", "junie --acp=true")),
    ("Devin (ACP)", acp!("Devin", "devin acp")),
    ("Grok (ACP)", acp!("Grok", "grok agent stdio")),
    ("Droid (ACP)", acp!("Droid", "droid exec --output-format acp-daemon")),
    ("Goose (ACP)", acp!("Goose", "goose acp")),
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Agent {
    pub name: String,
    /// The command line, as it would be typed.
    pub command: String,
    /// Named in the config: shown whether or not it can be found.
    pub listed: bool,
}

impl Agent {
    /// The program the command starts: what is in front in the pane while the
    /// agent runs.
    pub fn binary(&self) -> Option<&str> {
        binary_of(&self.command)
    }

    /// The program that has to be installed for the agent to start: the same,
    /// but for an agent that is run by `cursio acp`, which is the one that
    /// comes after the `--`.
    pub fn needs(&self) -> Option<&str> {
        needs_of(&self.command)
    }

    /// What to show of the command, where there is room for little: an agent
    /// that is run by `cursio acp` is shown as its own command line, and that
    /// it is talked with over ACP.
    pub fn shown(&self) -> String {
        match acp_command_of(&self.command) {
            Some(command) => format!("{command}  \u{b7}  ACP"),
            None => self.command.clone(),
        }
    }
}

fn is_assignment(word: &str) -> bool {
    word.contains('=') && !word.starts_with('/') && !word.starts_with('.')
}

/// `claude --resume` starts `claude`; `FOO=1 aider` starts `aider`.
pub fn binary_of(command: &str) -> Option<&str> {
    command.split_whitespace().find(|word| !is_assignment(word))
}

/// Whether a word is Cursio: by its name, by a path to it, or by where a pane
/// keeps it.
fn is_cursio(word: &str) -> bool {
    let word = word.trim_matches(['"', '\'']);
    matches!(word, "$CURSIO_BIN" | "${CURSIO_BIN}") || word.rsplit('/').next() == Some("cursio")
}

/// What follows the `--` in a command that is run by `cursio acp`: the agent's
/// own command line.
fn acp_command_of(command: &str) -> Option<&str> {
    let mut words = command.split_whitespace().skip_while(|word| is_assignment(word));
    if !is_cursio(words.next()?) || words.next() != Some("acp") {
        return None;
    }
    // Where the agent begins: after the first `--`, which is a word of its own.
    let at = command.match_indices(" -- ").next()?.0 + " -- ".len();
    let rest = command[at..].trim();
    (!rest.is_empty()).then_some(rest)
}

/// What has to be installed for a command to start: `claude --resume` needs
/// `claude`, and `cursio acp --approve read -- gemini --experimental-acp`
/// needs `gemini`.
pub fn needs_of(command: &str) -> Option<&str> {
    let mut words = command.split_whitespace().skip_while(|word| is_assignment(word));
    let program = words.next()?;
    if let Some(agent) = acp_command_of(command).and_then(binary_of) {
        return Some(agent);
    }
    Some(program)
}

/// What an agent that is started over ACP is called in the list of the known
/// ones: `Cursor Agent (ACP)` is the other form of `Cursor Agent`.
fn own_screen_of(name: &str) -> Option<&str> {
    name.strip_suffix(" (ACP)").filter(|own| KNOWN.iter().any(|(known, _)| known == own))
}

/// The agents that can be started in their own screen or over ACP, as they are
/// named: the ones the settings offer a choice for.
pub fn both_ways() -> Vec<&'static str> {
    KNOWN.iter().filter_map(|(name, _)| own_screen_of(name)).collect()
}

/// The program that has to be installed for an agent to be started over ACP:
/// mostly the one of its own screen, and not always (`vibe-acp`).
pub fn needs_over_acp(name: &str) -> Option<&'static str> {
    let twin = format!("{name} (ACP)");
    KNOWN.iter().find(|(known, _)| *known == twin).and_then(|(_, command)| needs_of(command))
}

/// Whether the config asks for an agent to be started over ACP.
pub fn asked_over_acp(config: &Config, name: &str) -> bool {
    config.acp_agents.iter().any(|asked| asked.eq_ignore_ascii_case(name))
}

/// Every agent that could be offered: the known ones, then the user's. A
/// listed agent replaces a known one with the same name or command.
pub fn candidates(config: &Config) -> Vec<Agent> {
    let mut agents: Vec<Agent> = Vec::new();
    if config.builtin_agents != Some(false) {
        for (name, command) in KNOWN {
            // One entry for an agent that has two forms: the form that is asked for.
            if let Some(own) = own_screen_of(name) {
                if asked_over_acp(config, own)
                    && let Some(entry) = agents.iter_mut().find(|entry| entry.name == own)
                {
                    entry.command = (*command).to_string();
                }
                continue;
            }
            agents.push(Agent {
                name: (*name).to_string(),
                command: (*command).to_string(),
                listed: false,
            });
        }
    }
    // What the user said is an agent, though Cursio does not know its name:
    // it is followed, and it is offered if it is installed.
    for program in &config.agent_programs {
        if agents.iter().any(|known| known.binary() == Some(program.as_str())) {
            continue;
        }
        agents.push(Agent { name: title_of(program), command: program.clone(), listed: false });
    }
    for own in &config.agents {
        let name = own.name.trim();
        let command = own.command.trim();
        if name.is_empty() || command.is_empty() {
            continue;
        }
        agents.retain(|known| {
            !known.name.eq_ignore_ascii_case(name) && known.command != command
        });
        agents.push(Agent {
            name: name.to_string(),
            command: command.to_string(),
            listed: true,
        });
    }
    agents
}

/// What a program that Cursio does not know is called: `my-agent` is My Agent.
pub fn title_of(program: &str) -> String {
    program
        .trim_start_matches('-')
        .split(['-', '_', '.'])
        .filter(|word| !word.is_empty())
        .map(|word| {
            let mut letters = word.chars();
            match letters.next() {
                Some(first) => first.to_uppercase().collect::<String>() + letters.as_str(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// The agents to show, given the programs found so far.
pub fn available(candidates: &[Agent], found: &HashSet<String>) -> Vec<Agent> {
    candidates
        .iter()
        .filter(|agent| {
            agent.listed || agent.needs().is_some_and(|binary| found.contains(binary))
        })
        .cloned()
        .collect()
}

/// Where a program may be: the PATH of this process, which for an app opened
/// from the Dock is bare, and the places tools of this kind install to.
pub fn search_dirs() -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = std::env::var_os("PATH")
        .map(|path| std::env::split_paths(&path).collect())
        .unwrap_or_default();
    if let Some(home) = std::env::var_os("HOME").map(PathBuf::from) {
        for sub in [
            ".local/bin",
            ".cargo/bin",
            ".bun/bin",
            ".npm-global/bin",
            ".claude/local",
            ".opencode/bin",
            ".volta/bin",
            "go/bin",
            ".pyenv/shims",
            ".local/share/mise/shims",
            ".factory/bin",
            ".amp/bin",
        ] {
            dirs.push(home.join(sub));
        }
    }
    for dir in ["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin", "/bin"] {
        dirs.push(PathBuf::from(dir));
    }
    dirs
}

fn is_executable(path: &Path) -> bool {
    std::fs::metadata(path)
        .map(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
        .unwrap_or(false)
}

/// Where a program is, in the first of the directories that has it.
pub fn find(binary: &str, dirs: &[PathBuf]) -> Option<PathBuf> {
    if binary.is_empty() || binary.contains('/') {
        return None;
    }
    dirs.iter().map(|dir| dir.join(binary)).find(|path| is_executable(path))
}

/// Which of these programs are in one of the directories. Quick: a few
/// `stat` calls.
pub fn installed(binaries: &[&str], dirs: &[PathBuf]) -> HashSet<String> {
    binaries
        .iter()
        .filter(|binary| {
            !binary.contains('/') && dirs.iter().any(|dir| is_executable(&dir.join(binary)))
        })
        .map(|binary| (*binary).to_string())
        .collect()
}

/// Asks the user's own shell, which knows the PATH a terminal would have:
/// version managers and profile scripts are applied there and nowhere else.
/// Slow (it starts a login shell), so it runs off the main thread.
pub fn ask_login_shell(binaries: &[String]) -> HashSet<String> {
    let Some(shell) = std::env::var_os("SHELL").map(PathBuf::from) else {
        return HashSet::new();
    };
    let names: Vec<&str> = binaries
        .iter()
        .map(String::as_str)
        .filter(|name| {
            !name.is_empty()
                && name
                    .chars()
                    .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.'))
        })
        .collect();
    if names.is_empty() {
        return HashSet::new();
    }
    let list = names.join(" ");
    let script = match shell.file_name().and_then(|name| name.to_str()) {
        Some("zsh" | "bash" | "sh" | "ksh" | "dash") => format!(
            "for c in {list}; do command -v \"$c\" >/dev/null 2>&1 && echo \"cursio-agent:$c\"; done"
        ),
        Some("fish") => format!(
            "for c in {list}; type -q $c; and echo cursio-agent:$c; end"
        ),
        _ => return HashSet::new(),
    };
    parse_answer(&login_shell_output(&shell, &script, Duration::from_secs(6)))
}

/// What a script prints when the user's own login shell runs it, as a
/// terminal's would be started; nothing if it is not done in time.
fn login_shell_output(shell: &Path, script: &str, wait: Duration) -> String {
    let mut command = Command::new(shell);
    command
        .args(["-l", "-i", "-c", script])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .env("TERM", "dumb");
    // SAFETY: only `setsid` and the signal mask, which are async-signal-safe,
    // are touched between fork and exec. A shell with no terminal of its own
    // cannot disturb ours.
    unsafe {
        command.pre_exec(|| {
            crate::pty::unblock_signals();
            libc::setsid();
            Ok(())
        });
    }
    let Ok(mut child) = command.spawn() else {
        return String::new();
    };
    let mut stdout = child.stdout.take();
    let reader = std::thread::spawn(move || {
        let mut text = String::new();
        if let Some(stdout) = stdout.as_mut() {
            let mut bytes = Vec::new();
            let _ = stdout.read_to_end(&mut bytes);
            text = String::from_utf8_lossy(&bytes).into_owned();
        }
        text
    });
    let deadline = Instant::now() + wait;
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(25));
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                break;
            }
        }
    }
    reader.join().unwrap_or_default()
}

// ---- Codex and its shared server ----------------------------------------------

/// Codex's commands that are not a session in a terminal.
const CODEX_OTHER: &[&str] = &[
    "exec", "e", "review", "login", "logout", "mcp", "plugin", "app-server", "remote-control", "app",
    "completion", "update", "doctor", "sandbox", "debug", "apply", "a", "queue", "archive", "delete",
    "migrate-rollouts", "unarchive", "cloud", "exec-server", "features", "help", "agents",
];

/// Whether a line is a single command, with no pipe, list, redirection,
/// group or background in it: whatever of that there is is in quotes.
fn one_simple_command(line: &str) -> bool {
    let mut quote: Option<char> = None;
    let mut chars = line.chars();
    while let Some(ch) = chars.next() {
        match (quote, ch) {
            (Some(open), _) if ch == open => quote = None,
            // In double quotes a backslash takes the next character with it.
            (Some('"'), '\\') | (None, '\\') => {
                // (A backslash at the end of the line goes on in the next one.)
                if chars.next().is_none() {
                    return false;
                }
            }
            (Some(_), _) => {}
            (None, '\'' | '"') => quote = Some(ch),
            (None, ';' | '|' | '&' | '<' | '>' | '(' | ')' | '`' | '\r' | '\n') => return false,
            (None, _) => {}
        }
    }
    quote.is_none()
}

/// What is typed to start Codex, with `--no-daemon` in it: since Codex 0.157
/// the sessions of every `codex` run in one shared background server, and it
/// runs the hooks with the environment of whichever terminal started it, so a
/// hook cannot tell which pane its session is in. Run in the pane's own
/// process, it can. `None` when what is typed is not plainly a Codex
/// session (another program, something more than one command, one of Codex's
/// other commands) or has the flag already: it is left as it is then.
pub fn with_no_daemon(input: &str) -> Option<String> {
    let body = input.trim_end_matches(['\r', '\n']);
    let tail = &input[body.len()..];
    if !one_simple_command(body) {
        return None;
    }
    // The program: the first word that is not `NAME=value`.
    let mut at = 0;
    let program_end = loop {
        let rest = &body[at..];
        let start = at + (rest.len() - rest.trim_start().len());
        if start >= body.len() {
            return None;
        }
        let end = body[start..].find(char::is_whitespace).map_or(body.len(), |n| start + n);
        let word = &body[start..end];
        if word.contains('=') && !word.starts_with('/') && !word.starts_with('.') {
            at = end;
            continue;
        }
        if word.rsplit('/').next() != Some("codex") {
            return None;
        }
        break end;
    };
    let (program, rest) = body.split_at(program_end);
    let blocked = rest.split_whitespace().map(|word| word.trim_matches(['"', '\''])).any(|word| {
        matches!(word, "--no-daemon" | "--remote") || word.starts_with("--remote=") || CODEX_OTHER.contains(&word)
    });
    (!blocked).then(|| format!("{program} --no-daemon{rest}{tail}"))
}

/// Whether the Codex that a terminal would start knows `--no-daemon`, which is
/// to say whether it has a shared server to keep out of. Asked of the program
/// itself, through the user's own shell (which has the PATH it needs), and
/// remembered for a few minutes.
pub fn codex_has_no_daemon() -> bool {
    static ANSWER: std::sync::Mutex<Option<(Instant, bool)>> = std::sync::Mutex::new(None);
    let mut known = ANSWER.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some((when, answer)) = *known
        && when.elapsed() < Duration::from_secs(300)
    {
        return answer;
    }
    let answer = std::env::var_os("SHELL").map(PathBuf::from).is_some_and(|shell| {
        let script = match shell.file_name().and_then(|name| name.to_str()) {
            Some("zsh" | "bash" | "sh" | "ksh" | "dash" | "fish") => {
                "codex --help 2>/dev/null | grep -q -e --no-daemon && echo cursio-codex:no-daemon"
            }
            _ => return false,
        };
        login_shell_output(&shell, script, Duration::from_secs(8))
            .lines()
            .any(|line| line.trim() == "cursio-codex:no-daemon")
    });
    *known = Some((Instant::now(), answer));
    answer
}

/// Only the lines that carry the marker count: a shell may print anything
/// else when it starts.
fn parse_answer(text: &str) -> HashSet<String> {
    text.lines()
        .filter_map(|line| line.trim().strip_prefix("cursio-agent:"))
        .map(|name| name.trim().to_string())
        .filter(|name| !name.is_empty())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::AgentConfig;

    #[test]
    fn codex_is_started_in_the_pane_and_not_in_the_shared_server() {
        let go = |input: &str| with_no_daemon(input);
        assert_eq!(go("codex\r").as_deref(), Some("codex --no-daemon\r"));
        assert_eq!(go("codex").as_deref(), Some("codex --no-daemon"));
        assert_eq!(go("codex -s read-only -a never\r").as_deref(), Some("codex --no-daemon -s read-only -a never\r"));
        assert_eq!(go("  codex   fix the build\r").as_deref(), Some("  codex --no-daemon   fix the build\r"));
        assert_eq!(go("codex \"fix it\"\n").as_deref(), Some("codex --no-daemon \"fix it\"\n"));
        assert_eq!(go("FOO=1 BAR=x codex resume --last\r").as_deref(), Some("FOO=1 BAR=x codex --no-daemon resume --last\r"));
        assert_eq!(go("/opt/homebrew/bin/codex fork\r").as_deref(), Some("/opt/homebrew/bin/codex --no-daemon fork\r"));
        assert_eq!(go("./bin/codex\r").as_deref(), Some("./bin/codex --no-daemon\r"));
        // Not Codex.
        for other in ["claude\r", "codex-fork\r", "mycodex x\r", "echo codex\r", "FOO=codex claude\r", "\r", "", "FOO=1\r"] {
            assert_eq!(go(other), None, "{other:?}");
        }
        // Not a session in a terminal: those are left to Codex.
        for other in ["codex exec \"fix it\"\r", "codex review\r", "codex mcp list\r", "codex login\r", "codex -c x=1 e foo\r",
                      "codex agents\r", "codex app-server\r", "codex --remote ws://x\r", "codex --remote=ws://x\r"] {
            assert_eq!(go(other), None, "{other:?}");
        }
        // Not plainly one command.
        for other in ["cd src && codex\r", "codex; ls\r", "codex | tee log\r", "codex > out\r", "(codex)\r", "codex `x`\r", "codex $(x)\r", "codex &\r",
                      "codex 'unclosed\r", "codex \"x\r", "codex a\\\r"] {
            assert_eq!(go(other), None, "{other:?}");
        }
        // What is in quotes, or escaped, is only text.
        assert_eq!(go("codex 'fix foo(); bar | baz'\r").as_deref(), Some("codex --no-daemon 'fix foo(); bar | baz'\r"));
        assert_eq!(go("codex \"say \\\"hi\\\"; ok\"\r").as_deref(), Some("codex --no-daemon \"say \\\"hi\\\"; ok\"\r"));
        assert_eq!(go("codex a\\;b\r").as_deref(), Some("codex --no-daemon a\\;b\r"));
        // Already so.
        assert_eq!(go("codex --no-daemon\r"), None);
        assert_eq!(go("codex resume --no-daemon\r"), None);
    }

    #[test]
    fn the_program_is_the_first_word_that_is_not_a_variable() {
        assert_eq!(binary_of("claude"), Some("claude"));
        assert_eq!(binary_of("claude --resume"), Some("claude"));
        assert_eq!(binary_of("FOO=1 BAR=2 aider --model x"), Some("aider"));
        assert_eq!(binary_of("/opt/bin/tool a=b"), Some("/opt/bin/tool"));
        assert_eq!(binary_of("  "), None);
    }

    #[test]
    fn an_agent_that_is_run_by_cursio_needs_the_one_it_runs() {
        assert_eq!(needs_of("claude --resume"), Some("claude"));
        assert_eq!(needs_of("FOO=1 aider --model x"), Some("aider"));
        assert_eq!(needs_of("cursio acp -- gemini --experimental-acp"), Some("gemini"));
        assert_eq!(needs_of("cursio acp --approve read -- gemini --experimental-acp"), Some("gemini"));
        assert_eq!(needs_of("\"$CURSIO_BIN\" acp -- dsh --profile acp"), Some("dsh"));
        assert_eq!(needs_of("$CURSIO_BIN acp --prompt hi --once -- dsh"), Some("dsh"));
        assert_eq!(needs_of("/opt/cursio/bin/cursio acp -- x"), Some("x"));
        assert_eq!(needs_of("FOO=1 cursio acp -- x"), Some("x"));
        // What it starts in the pane is Cursio, all the same.
        assert_eq!(binary_of("cursio acp -- gemini"), Some("cursio"));
        // Nothing after the `--`, or not an `acp` command: Cursio is what is needed.
        assert_eq!(needs_of("cursio acp --"), Some("cursio"));
        assert_eq!(needs_of("cursio acp"), Some("cursio"));
        assert_eq!(needs_of("cursio ps -- x"), Some("cursio"));
        assert_eq!(needs_of("not-cursio acp -- x"), Some("not-cursio"));
        assert_eq!(needs_of("  "), None);
    }

    #[test]
    fn the_agents_that_were_asked_for_are_known() {
        let config = Config::default();
        let agents = candidates(&config);
        let names: Vec<&str> = agents.iter().map(|agent| agent.name.as_str()).collect();
        for wanted in ["omp", "pi", "OpenCode", "dsh"] {
            assert!(names.contains(&wanted), "{wanted}: {names:?}");
        }
        let dsh = agents.iter().find(|agent| agent.name == "dsh").unwrap();
        assert_eq!(dsh.needs(), Some("dsh"));
        assert!(dsh.command.contains("acp") && dsh.command.contains("--profile acp"), "{}", dsh.command);
        // It is offered when dsh is installed, and not when only Cursio is.
        let with: HashSet<String> = ["dsh".to_string()].into();
        let without: HashSet<String> = ["cursio".to_string()].into();
        assert!(available(&agents, &with).iter().any(|agent| agent.name == "dsh"));
        assert!(!available(&agents, &without).iter().any(|agent| agent.name == "dsh"));
        // The others are what they are called.
        for (name, program) in [("omp", "omp"), ("pi", "pi"), ("OpenCode", "opencode")] {
            let agent = agents.iter().find(|agent| agent.name == name).unwrap();
            assert_eq!((agent.binary(), agent.needs()), (Some(program), Some(program)), "{name}");
        }
    }

    #[test]
    fn many_agents_are_known_and_each_only_once() {
        let agents = candidates(&Config::default());
        assert!(agents.len() >= 40, "{}", agents.len());
        let mut names = HashSet::new();
        let mut commands = HashSet::new();
        for agent in &agents {
            assert!(names.insert(agent.name.to_lowercase()), "{} is there twice", agent.name);
            assert!(commands.insert(agent.command.clone()), "{} is there twice", agent.command);
            assert!(agent.needs().is_some_and(|program| program != "cursio"), "{}: {:?}", agent.name, agent.needs());
        }
        for wanted in [
            "Claude Code", "Codex", "omp", "pi", "OpenCode", "dsh", "Gemini CLI", "Cursor Agent", "GitHub Copilot",
            "Qwen Code", "Kimi CLI", "Cline", "Auggie", "Mistral Vibe", "Junie", "Goose", "Aider", "Amp", "Droid",
        ] {
            assert!(names.contains(&wanted.to_lowercase()), "{wanted} is not known");
        }
    }

    #[test]
    fn a_program_that_was_called_an_agent_is_one_whether_or_not_cursio_knows_it() {
        let config = Config::parse(
            "agent_programs = [\"my-agent\", \"claude\", \"  \", \"a b\", \"x/y\", \" my-agent \", \"zed\"]",
        )
        .unwrap();
        assert_eq!(config.agent_programs, vec!["my-agent", "claude", "zed"]);
        let agents = candidates(&config);
        let mine = agents.iter().find(|agent| agent.binary() == Some("my-agent")).unwrap();
        assert_eq!((mine.name.as_str(), mine.listed), ("My Agent", false));
        // What is known by name is there once, and by that name.
        assert_eq!(agents.iter().filter(|agent| agent.binary() == Some("claude")).count(), 1);
        assert!(agents.iter().any(|agent| agent.name == "Claude Code"));
        // It is offered where it is installed, and is followed wherever it runs.
        let with: HashSet<String> = ["my-agent".to_string()].into();
        assert!(available(&agents, &with).iter().any(|agent| agent.binary() == Some("my-agent")));
        assert!(!available(&agents, &HashSet::new()).iter().any(|agent| agent.binary() == Some("my-agent")));
        // With the built-in list hidden, only what the user said is left.
        let own = Config::parse("builtin_agents = false\nagent_programs = [\"my-agent\"]").unwrap();
        assert_eq!(candidates(&own).iter().map(|agent| agent.name.as_str()).collect::<Vec<_>>(), vec!["My Agent"]);
    }

    #[test]
    fn a_program_is_called_by_its_words() {
        assert_eq!(title_of("my-agent"), "My Agent");
        assert_eq!(title_of("crow_cli"), "Crow Cli");
        assert_eq!(title_of("agent.py"), "Agent Py");
        assert_eq!(title_of("aider"), "Aider");
        assert_eq!(title_of("-x"), "X");
        assert_eq!(title_of("--"), "");
    }

    fn over_acp_config() -> Config {
        Config { acp_agents: both_ways().into_iter().map(str::to_string).collect(), ..Config::default() }
    }

    #[test]
    fn an_agent_that_is_talked_with_over_acp_is_run_by_cursio_and_said_so() {
        let agents = candidates(&over_acp_config());
        let over_acp: Vec<&Agent> = agents.iter().filter(|agent| acp_command_of(&agent.command).is_some()).collect();
        // dsh, and the other ones, by the commands of the ACP registry.
        assert!(over_acp.len() >= 15, "{}", over_acp.len());
        for agent in &over_acp {
            assert!(agent.command.starts_with("\"$CURSIO_BIN\" acp --name \""), "{}", agent.command);
            // It is run by Cursio, and it is the agent that has to be installed.
            assert_eq!(agent.binary(), Some("\"$CURSIO_BIN\""), "{}", agent.name);
            let own = acp_command_of(&agent.command).unwrap();
            assert_eq!(agent.needs(), binary_of(own), "{}", agent.name);
            assert!(agent.shown().ends_with("ACP") && agent.shown().starts_with(own), "{}", agent.shown());
        }
        let gemini = over_acp.iter().find(|agent| agent.name == "Gemini CLI").unwrap();
        assert_eq!(acp_command_of(&gemini.command), Some("gemini --acp"));
        assert_eq!(gemini.needs(), Some("gemini"));
        // The ones that are not are shown as they are.
        let codex = agents.iter().find(|agent| agent.name == "Codex").unwrap();
        assert_eq!(codex.shown(), "codex");
        assert_eq!(acp_command_of("claude --resume"), None);
        assert_eq!(acp_command_of("cursio acp --"), None);
        assert_eq!(acp_command_of("cursio ps -- x"), None);
        assert_eq!(acp_command_of("FOO=1 cursio acp --approve read -- gemini --acp"), Some("gemini --acp"));
    }

    #[test]
    fn an_agent_that_has_two_ways_to_be_run_is_one_entry_that_is_run_the_way_that_was_asked_for() {
        let found: HashSet<String> = ["gemini".to_string(), "goose".to_string(), "cursor-agent".to_string()].into();
        // As it is: its own screen, and one entry, whatever else can be done.
        let agents = candidates(&Config::default());
        let shown: Vec<(String, String)> =
            available(&agents, &found).into_iter().map(|agent| (agent.name, agent.command)).collect();
        assert_eq!(
            shown,
            [
                ("Gemini CLI".to_string(), "gemini".to_string()),
                ("Cursor Agent".to_string(), "cursor-agent".to_string()),
                ("Goose".to_string(), "goose".to_string()),
            ]
        );
        assert!(agents.iter().all(|agent| !agent.name.ends_with("(ACP)")));
        // Asked for over ACP (however it is written): the same entry, run by Cursio.
        let config = Config::parse("acp_agents = [\"cursor agent\", \"Goose\", \"  \", \"goose\"]").unwrap();
        assert_eq!(config.acp_agents, ["cursor agent", "Goose"]);
        let agents = candidates(&config);
        let shown: Vec<Agent> = available(&agents, &found);
        assert_eq!(shown.iter().map(|agent| agent.name.as_str()).collect::<Vec<_>>(), ["Gemini CLI", "Cursor Agent", "Goose"]);
        assert_eq!(shown[0].shown(), "gemini");
        assert_eq!(shown[1].shown(), "cursor-agent acp  \u{b7}  ACP");
        assert_eq!(shown[2].shown(), "goose acp  \u{b7}  ACP");
        assert_eq!(shown[1].needs(), Some("cursor-agent"));
        // An agent that is only ever run over ACP is that, as it was.
        assert!(agents.iter().any(|agent| agent.name == "dsh" && acp_command_of(&agent.command).is_some()));
    }

    #[test]
    fn the_agents_that_can_be_run_either_way_are_the_ones_that_have_both() {
        let both = both_ways();
        assert!(both.len() >= 15, "{}", both.len());
        for name in &both {
            assert!(KNOWN.iter().any(|(known, command)| known == name && acp_command_of(command).is_none()), "{name}");
            let twin = format!("{name} (ACP)");
            assert!(KNOWN.iter().any(|(known, command)| *known == twin && acp_command_of(command).is_some()), "{name}");
        }
        // dsh has no screen of its own to be run in; Claude Code and Codex have no ACP here.
        for not in ["dsh", "Claude Code", "Codex"] {
            assert!(!both.contains(&not), "{not}");
        }
        // What has to be installed is what the ACP form runs.
        assert_eq!(needs_over_acp("Gemini CLI"), Some("gemini"));
        assert_eq!(needs_over_acp("Mistral Vibe"), Some("vibe-acp"));
        assert_eq!(needs_over_acp("Claude Code"), None);
        assert!(both_ways().iter().all(|name| needs_over_acp(name).is_some()));
        assert!(asked_over_acp(&Config::parse("acp_agents = [\"Gemini CLI\"]").unwrap(), "gemini cli"));
        assert!(!asked_over_acp(&Config::default(), "Gemini CLI"));
    }

    #[test]
    fn the_known_agents_are_there_unless_hidden() {
        let config = Config::default();
        let agents = candidates(&config);
        assert_eq!(agents[0].name, "Claude Code");
        assert!(agents.iter().all(|agent| !agent.listed));

        let hidden = Config {
            builtin_agents: Some(false),
            agents: vec![AgentConfig {
                name: "Mine".into(),
                command: "mine --fast".into(),
            }],
            ..Config::default()
        };
        let agents = candidates(&hidden);
        assert_eq!(agents.len(), 1);
        assert!(agents[0].listed);
    }

    #[test]
    fn a_listed_agent_replaces_a_known_one() {
        let config = Config {
            agents: vec![
                AgentConfig {
                    name: "claude code".into(),
                    command: "claude --dangerously-skip-permissions".into(),
                },
                AgentConfig {
                    name: "  ".into(),
                    command: "ignored".into(),
                },
            ],
            ..Config::default()
        };
        let agents = candidates(&config);
        let claude: Vec<_> = agents
            .iter()
            .filter(|agent| agent.name.eq_ignore_ascii_case("claude code"))
            .collect();
        assert_eq!(claude.len(), 1);
        assert_eq!(claude[0].command, "claude --dangerously-skip-permissions");
        assert!(agents.iter().all(|agent| agent.command != "ignored"));
    }

    #[test]
    fn only_what_is_installed_or_listed_is_offered() {
        let config = Config {
            agents: vec![AgentConfig {
                name: "Mine".into(),
                command: "mine".into(),
            }],
            ..Config::default()
        };
        let all = candidates(&config);
        let found: HashSet<String> = ["codex".to_string()].into();
        let shown: Vec<String> = available(&all, &found)
            .into_iter()
            .map(|agent| agent.name)
            .collect();
        assert_eq!(shown, ["Codex", "Mine"]);
    }

    #[test]
    fn programs_are_found_by_their_files() {
        let dir = std::env::temp_dir().join(format!("cursio-agents-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let tool = dir.join("a-tool");
        std::fs::write(&tool, "#!/bin/sh\n").unwrap();
        std::fs::set_permissions(&tool, std::fs::Permissions::from_mode(0o755)).unwrap();
        let plain = dir.join("not-run");
        std::fs::write(&plain, "text").unwrap();
        std::fs::set_permissions(&plain, std::fs::Permissions::from_mode(0o644)).unwrap();

        let found = installed(&["a-tool", "not-run", "missing", "../a-tool"], std::slice::from_ref(&dir));
        assert_eq!(found, HashSet::from(["a-tool".to_string()]));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_shells_chatter_is_ignored() {
        let found = parse_answer("Last login: today\ncursio-agent:claude\r\n% cursio-agent:no\n  cursio-agent:codex  \ncursio-agent:\n");
        assert_eq!(
            found,
            HashSet::from(["claude".to_string(), "codex".to_string()])
        );
    }
}
