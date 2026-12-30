//! The coding agents the palette can start: the well-known ones that are
//! installed here, and whatever the user listed in the config.
//!
//! An agent is just a command line. It is typed into a fresh shell of the
//! user's own, so that the same PATH, aliases and version managers apply as
//! in any terminal, and the pane is a shell again when the agent ends.

use crate::config::{ChatTools, Config};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::Stdio;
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

/// One row of the table of the agents Cursio knows by name (`build121_one_card_per_agent`, C8).
#[derive(Clone, Copy)]
enum Row {
    /// An agent that is not a card: how it is shown, and how it is run.
    Plain(&'static str, &'static str),
    /// The own screen of a card's agent, where it stands in the list: its name is the card's `display_name` and its command the card's
    /// `tui_binary`. A card that no row names stands after the last row of its form, so that a new agent is one card and no row.
    Card(&'static str),
    /// The chat form of a card's agent (`display_name (ACP)`): `cursio acp` running the card's `default_acp_command`.
    CardChat(&'static str),
}

/// The rows of the table in the order the palette lists the agents: the screens, then the chats (`candidates` puts the chat of an agent with its
/// screen as its twin, and skips a chat whose screen it has not met).
const ROWS: &[Row] = &[
    Row::Card("claude"),
    Row::Card("codex"),
    Row::Card("omp"),
    Row::Card("pi"),
    Row::Card("opencode"),
    Row::Card("dsh"),
    Row::Card("gemini"),
    Row::Card("cursor"),
    Row::Plain("GitHub Copilot", "copilot"),
    Row::Plain("Qwen Code", "qwen"),
    Row::Plain("Kimi CLI", "kimi"),
    Row::Plain("Kilo", "kilo"),
    Row::Plain("Cline", "cline"),
    Row::Plain("Auggie", "auggie"),
    Row::Plain("Mistral Vibe", "vibe"),
    Row::Plain("Qoder", "qodercli"),
    Row::Plain("CodeBuddy", "codebuddy"),
    Row::Plain("Junie", "junie"),
    Row::Card("devin"),
    Row::Card("grok"),
    Row::Card("hermes"),
    Row::Plain("OpenHands", "openhands"),
    Row::Plain("Kiro", "kiro-cli"),
    Row::Plain("Aider", "aider"),
    Row::Plain("Amp", "amp"),
    Row::Card("droid"),
    Row::Plain("Crush", "crush"),
    Row::Plain("Goose", "goose"),
    Row::Plain("Qodo Command", "qodo"),
    Row::Plain("Trae Agent", "trae-cli"),
    Row::Plain("Letta Code", "letta"),
    Row::Plain("Continue", "cn"),
    Row::Plain("Plandex", "plandex"),
    Row::Plain("gptme", "gptme"),
    Row::Plain("Open Interpreter", "interpreter"),
    Row::Plain("Tabnine", "tabnine"),
    Row::Plain("Blackbox", "blackbox"),
    Row::Plain("Kode", "kode"),
    Row::Card("antigravity"),
    Row::Plain("Autohand Code", "autohand"),
    Row::Plain("Cortex Code", "cortex"),
    Row::Plain("DimCode", "dimcode"),
    Row::Plain("Dirac", "dirac"),
    Row::Plain("fast-agent", "fast-agent"),
    Row::Plain("Kimchi", "kimchi"),
    Row::Plain("Minion Code", "minion-code"),
    Row::Plain("Stakpak", "stakpak"),
    Row::Plain("VT Code", "vtcode"),
    Row::Plain("siGit Code", "sigit"),
    Row::Plain("Harn", "harn"),
    Row::Plain("DeepAgents", "deepagents"),
    // A card says the command of its chat (`default_acp_command`), which names the version of the npm adapter it goes through (fix153 t1).
    Row::CardChat("claude"),
    Row::CardChat("codex"),
    Row::CardChat("omp"),
    Row::CardChat("pi"),
    Row::CardChat("opencode"),
    Row::CardChat("dsh"),
    Row::CardChat("gemini"),
    Row::CardChat("cursor"),
    Row::Plain("GitHub Copilot (ACP)", acp!("GitHub Copilot", "copilot --acp")),
    Row::Plain("Qwen Code (ACP)", acp!("Qwen Code", "qwen --acp")),
    Row::Plain("Kimi CLI (ACP)", acp!("Kimi CLI", "kimi acp")),
    Row::Plain("Kilo (ACP)", acp!("Kilo", "kilo acp")),
    Row::Plain("Cline (ACP)", acp!("Cline", "cline --acp")),
    Row::Plain("Auggie (ACP)", acp!("Auggie", "auggie --acp")),
    Row::Plain("Mistral Vibe (ACP)", acp!("Mistral Vibe", "vibe-acp")),
    Row::Plain("Qoder (ACP)", acp!("Qoder", "qodercli --acp")),
    Row::Plain("CodeBuddy (ACP)", acp!("CodeBuddy", "codebuddy --acp")),
    Row::Plain("Junie (ACP)", acp!("Junie", "junie --acp=true")),
    Row::CardChat("devin"),
    Row::CardChat("grok"),
    Row::CardChat("hermes"),
    Row::CardChat("droid"),
    Row::Plain("Goose (ACP)", acp!("Goose", "goose acp")),
    Row::CardChat("antigravity"),
    Row::Plain("Cortex Code (ACP)", acp!("Cortex Code", "cortex acp serve")),
    Row::Plain("DimCode (ACP)", acp!("DimCode", "dimcode acp")),
    Row::Plain("Harn (ACP)", acp!("Harn", "harn serve acp")),
    Row::Plain("Kimchi (ACP)", acp!("Kimchi", "kimchi --mode acp")),
    Row::Plain("Minion Code (ACP)", acp!("Minion Code", "minion-code acp")),
    Row::Plain("Stakpak (ACP)", acp!("Stakpak", "stakpak acp")),
    Row::Plain("VT Code (ACP)", acp!("VT Code", "vtcode acp")),
];

static KNOWN: crate::vendors::views::Derived<(&'static str, &'static str)> = crate::vendors::views::Derived::new();

/// The agents Cursio knows by name: how they are shown, and how they are run.
///
/// Every one of them runs in a pane, as it would in any terminal; the ones
/// that say how they are (Claude Code, Codex, omp, pi, OpenCode) are followed
/// exactly, and for the others Cursio looks at the screen. The ones marked
/// ACP are run through `cursio acp` (the commands are the ones of the ACP
/// registry, https://agentclientprotocol.com/get-started/registry): they are
/// followed exactly as well, as a chat that Cursio draws.
///
/// An agent that has both forms is one entry, started in the form that is asked for (a chat for the ones in
/// `acp_agents`, and for omp, which speaks ACP itself, unless `own_screen_agents` says otherwise; in its own screen
/// for the rest). The entry that is marked ACP is the other form of the one before it: it is the entry's twin,
/// which Alt-Enter in the palette starts, and which the agent in a pane is switched to. Claude Code, Codex and pi are
/// chats through the adapters that the registry names (they need `npx` and the agent's own program, and use the sign-in the agent already has: an adapter runs the
/// program that is installed, see `adapted_program`).
///
/// What is not installed is not offered, and an adapter is no sign that its agent is.
///
/// The table is made once from `ROWS` and the cards: the rows of a card are read from it (the cards that were rows of their own say exactly what they said then,
/// as the table of `known_tests` pins it), the screens come first and then the chats, each form in the order of its rows, and a card that no row names comes last in its form.
fn known() -> &'static [(&'static str, &'static str)] {
    KNOWN.get(|cards| {
        let leak = |text: String| -> &'static str { Box::leak(text.into_boxed_str()) };
        let card = |key: &str| cards.iter().map(|vendor| vendor.spec()).find(|spec| spec.key == key);
        let screen_of = |spec: &'static crate::vendors::VendorSpec| (spec.display_name, spec.tui_binary);
        let chat_of = |spec: &'static crate::vendors::VendorSpec| {
            spec.default_acp_command.map(|command| {
                let name = spec.display_name;
                (leak(format!("{name} (ACP)")), leak(format!("\"$CURSIO_BIN\" acp --name \"{name}\" -- {command}")))
            })
        };
        let (mut screens, mut chats) = (Vec::new(), Vec::new());
        let mut named: Vec<&str> = Vec::new();
        for row in ROWS {
            match *row {
                Row::Plain(name, command) if name.ends_with(" (ACP)") => chats.push((name, command)),
                Row::Plain(name, command) => screens.push((name, command)),
                Row::Card(key) => {
                    if let Some(spec) = card(key) {
                        named.push(key);
                        screens.push(screen_of(spec));
                    }
                }
                Row::CardChat(key) => {
                    if let Some(chat) = card(key).and_then(chat_of) {
                        chats.push(chat);
                    }
                }
            }
        }
        // A card that no row names: its own screen after the others, and its chat after theirs.
        for vendor in cards {
            let spec = vendor.spec();
            if !named.contains(&spec.key) {
                screens.push(screen_of(spec));
                chats.extend(chat_of(spec));
            }
        }
        screens.extend(chats);
        screens
    })
}

/// The two forms an agent can be started in: its own screen, as any program of a terminal is, or a chat that Cursio
/// draws, which the agent tells over ACP.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    Terminal,
    Chat,
}

impl Form {
    pub fn other(self) -> Form {
        match self {
            Form::Terminal => Form::Chat,
            Form::Chat => Form::Terminal,
        }
    }

    /// What it is called.
    pub fn word(self) -> &'static str {
        match self {
            Form::Terminal => "terminal",
            Form::Chat => "chat",
        }
    }
}

/// The form a command runs an agent in: a chat when `cursio acp` runs it.
pub fn form_of(command: &str) -> Form {
    if acp_command_of(command).is_some() { Form::Chat } else { Form::Terminal }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Agent {
    pub name: String,
    /// The command line, as it would be typed.
    pub command: String,
    /// Named in the config: shown whether or not it can be found.
    pub listed: bool,
    /// The command of the same agent in its other form, when it has both: what Alt-Enter starts, in the palette,
    /// and what the agent in a pane is switched to (the entry is the form that is asked for).
    pub twin: Option<String>,
}

#[cfg(any(test, test_support))]
thread_local! {
    /// How many times a test's thread has had the programs of an agent worked out (`Agent::binaries`): a parse of its command lines, which a window that asks it of every pane at every look must not repeat.
    pub static BINARIES_BUILT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

impl Agent {
    /// The program that has to be installed for the agent to start: the same,
    /// but for an agent that is run by `cursio acp`, which is the one that
    /// comes after the `--`.
    pub fn needs(&self) -> Option<&str> {
        needs_of(&self.command)
    }

    /// The programs that are in front in a pane while the agent runs in its own screen, in either form it has: an
    /// agent that is a chat runs as `cursio`, and what is in front of its own screen is the agent's.
    pub fn binaries(&self) -> Vec<&str> {
        #[cfg(any(test, test_support))]
        BINARIES_BUILT.with(|built| built.set(built.get() + 1));
        [Some(self.command.as_str()), self.twin.as_deref()]
            .into_iter()
            .flatten()
            .filter(|command| form_of(command) == Form::Terminal)
            .filter_map(binary_of)
            .collect()
    }

    /// Every program that has to be installed for some form of the agent to start.
    pub fn programs(&self) -> Vec<&str> {
        self.needs().into_iter().chain(self.twin.as_deref().and_then(needs_of)).collect()
    }

    /// The line that starts the agent in `form`, where it has that form: its own command, or its twin's.
    pub fn line_in(&self, form: Form) -> Option<&str> {
        [Some(self.command.as_str()), self.twin.as_deref()].into_iter().flatten().find(|command| form_of(command) == form)
    }

    /// The same agent, started in its other form; none when it has only one.
    pub fn other_form(&self) -> Option<Agent> {
        let twin = self.twin.clone()?;
        Some(Agent { command: twin, twin: Some(self.command.clone()), ..self.clone() })
    }

    /// What to show of the command, where there is room for little: in what form the agent is started, and by
    /// what (an agent that is run by `cursio acp` is shown as its own command line).
    pub fn shown(&self) -> String {
        match acp_command_of(&self.command) {
            Some(command) => format!("Thread  \u{b7}  {command}"),
            None => format!("Terminal  \u{b7}  {}", self.command),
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

/// Whether a word is Cursio: by its name, by a path to it, by where a pane
/// keeps it, or because it is the file of the program that runs. A path is Cursio's by the rule that every place that has one asks
/// (`remote_update::is_cursio_path`): `cursio`, or the file of a build, as a Computer that Cursio updated runs it on Linux (`CURSIO_BIN` is
/// `~/.cursio/bin/cursio-<build>` in its panes), or the link `~/.cursio/bin/current`, which is what `CURSIO_BIN` is on a Mac Computer
/// (`current_exe` does not follow the link there).
pub fn is_cursio(word: &str) -> bool {
    let word = word.trim_matches(['"', '\'']);
    matches!(word, "$CURSIO_BIN" | "${CURSIO_BIN}") || crate::remote_update::is_cursio_path(word) || is_this_program(word)
}

/// Whether a word is the path of the program that runs, whatever its file is called (b475). The rule of names knows `cursio`, the file of a
/// build and the link `current`; a copy that was run under another name (a lane of the scripted window runs `cursio_offscreen_...`, so that two
/// builds run side by side) was a stranger to it, so that a Thread that it started was started in a plain shell, with no key for its
/// conversation, and the window said `no conversation` and nothing of why. A program knows where it is, so it knows a line that starts it. Only
/// an absolute path says it: a bare name is found by the shell's PATH, which is no fact of this program, and a relative path is read against a
/// folder that is not the pane's. A link counts through to its file, and a file that merely is called alike, a link that leads to one, and a path
/// that is not there are strangers. `stat` is asked first because it is strict where a path goes on past a file (`file/`, `file/../other`):
/// a Mac's `realpath` takes the first of those for the file itself, and the word that a shell would refuse is not this program's.
fn is_this_program(word: &str) -> bool {
    let path = Path::new(word);
    path.is_absolute()
        && std::fs::metadata(path).is_ok_and(|meta| meta.is_file())
        && this_program().is_some_and(|this| crate::os_fs::canonical(path).is_ok_and(|that| that == *this))
}

/// The file of the program that runs, as a path with no link in it, asked once (a program is not moved while it runs).
fn this_program() -> Option<&'static Path> {
    static THIS: std::sync::OnceLock<Option<PathBuf>> = std::sync::OnceLock::new();
    THIS.get_or_init(|| std::env::current_exe().ok().and_then(|exe| crate::os_fs::canonical(exe).ok())).as_deref()
}

/// The first word of a command line and what follows it, and whether the word was quoted. A word that opens with a quote is whole to the closing one, whatever is inside (a program whose
/// path has a blank in it: `handoff::shell_word` writes it in single quotes and `catalogue::shell_word_on` writes a path of Windows in double quotes), and the quotes are no part of it; a
/// backslash in it is a letter, as in the path of Windows. Any other word ends at white space. None where there is no word, where a quote is not shut, and where letters follow the closing
/// quote with no blank between (a shell would make one word of the two, and this reads no more of a line than it was written for).
pub fn first_word(text: &str) -> Option<(&str, bool, &str)> {
    let text = text.trim_start();
    let Some(quote) = text.chars().next().filter(|first| matches!(first, '"' | '\'')) else {
        let end = text.find(char::is_whitespace).unwrap_or(text.len());
        return (end > 0).then(|| (&text[..end], false, &text[end..]));
    };
    let inside = &text[1..];
    let end = inside.find(quote)?;
    let rest = &inside[end + 1..];
    (rest.is_empty() || rest.starts_with(char::is_whitespace)).then(|| (&inside[..end], true, rest))
}

/// What follows the `--` in a command that is run by `cursio acp`: the agent's
/// own command line. The program is the first word that is not an assignment, quoted or not (b4837: a path with a blank in it was cut at the blank, and no Thread started).
pub fn acp_command_of(command: &str) -> Option<&str> {
    let mut rest = command;
    let program = loop {
        let (word, quoted, after) = first_word(rest)?;
        rest = after;
        // A quoted word is a word and never the shell's way to set a variable.
        if quoted || !is_assignment(word) {
            break word;
        }
    };
    if !is_cursio(program) || first_word(rest)?.0 != "acp" {
        return None;
    }
    // Where the agent begins: after the first `--`, which is a word of its own.
    let at = command.match_indices(" -- ").next()?.0 + " -- ".len();
    let rest = command[at..].trim();
    (!rest.is_empty()).then_some(rest)
}

/// A command that starts a chat, with `--tools LEVEL` among Cursio's own words (before the `--`): the agent of that chat is
/// given Cursio's tools through its session (see `acp::tools`). Any other command is as it was, and so is a chat that names
/// its tools already, and a level of none. It is for the chats a person starts from a window: what an agent starts for itself
/// (`agent_start`) is run as it is given, so that an agent in a chat never starts a chat that can start chats.
pub fn with_chat_tools(command: &str, level: ChatTools) -> String {
    if level == ChatTools::None || acp_command_of(command).is_none() {
        return command.to_string();
    }
    // `acp_command_of` found it: the agent begins after the first ` -- `.
    let at = command.find(" -- ").unwrap_or(command.len());
    if command[..at].split_whitespace().any(|word| word == "--tools") {
        return command.to_string();
    }
    format!("{} --tools {}{}", &command[..at], level.word(), &command[at..])
}

/// A command that starts a chat, with `--add-dir FOLDER` among Cursio's own words (before the `--`) for each folder in `folders`: the agent of that chat is told them besides the folder it
/// works in, when it lists `additionalDirectories` (see `acp::options`). Any other command is as it was, and so is one given no folder, and a folder that the line names already is not
/// named twice. It is for the Thread that a person starts from a window (`Add folder…`): a fresh start of the same agent has none of them (`fresh_chat_command`).
pub fn with_extra_folders(command: &str, folders: &[std::path::PathBuf]) -> String {
    if folders.is_empty() || acp_command_of(command).is_none() {
        return command.to_string();
    }
    let at = command.find(" -- ").unwrap_or(command.len());
    let named = command[..at].to_string();
    let mut added = String::new();
    for folder in folders {
        let word = quoted(&folder.to_string_lossy());
        if !named.contains(&format!(" --add-dir {word}")) && !added.contains(&format!(" --add-dir {word}")) {
            added.push_str(&format!(" --add-dir {word}"));
        }
    }
    format!("{}{added}{}", &command[..at], &command[at..])
}

/// Whether the Thread that `command` starts has Cursio's tool that reads an earlier Thread (`thread_read`): a chat of Cursio's (`cursio acp ... -- agent`)
/// whose own words (before the `--`) say `--tools SCOPE` with a scope that gives the project tools, which is how `cursio acp` reads the line itself. A line that
/// is not a chat, one with no `--tools` (a chat is begun with none unless it is given them) and one whose scope gives no such tool have none. Ask it of the line
/// that is really run (`with_chat_tools` has been applied): the brief that a switch writes names the tool only where it is there (b627).
pub fn chat_line_reads_threads(command: &str) -> bool {
    tools_scope_of(command).is_some_and(crate::acp::scope_reads_threads)
}

/// Whether the Thread that `command` starts is given any tool of Cursio's: a chat of Cursio's whose own words (before the `--`) say `--tools SCOPE` with a scope that is not none, read as
/// `cursio acp` reads it. What a Thread has and the agent's own screen has not (the screen starts only the tools on the agent's own list), so a switch to the screen asks it of the line the
/// Thread was begun with. A line that is no chat, one with no `--tools` and one whose scope cannot be read have none.
pub fn chat_line_has_tools(command: &str) -> bool {
    tools_scope_of(command).is_some_and(crate::acp::scope_gives_tools)
}

/// The scope that a chat of Cursio's line names with `--tools` among its own words (the last one, as `cursio acp` takes it), or none for a line that is no chat or names none.
fn tools_scope_of(command: &str) -> Option<&str> {
    acp_command_of(command)?;
    let at = command.find(" -- ").unwrap_or(command.len());
    let mut words = command[..at].split_whitespace();
    let mut scope = None;
    while let Some(word) = words.next() {
        if word == "--tools" {
            scope = words.next();
        }
    }
    scope
}

/// Keep a saved restriction across a server restart. Only options belonging to
/// Cursio count, never the adapter's own flags or words in a quoted label.
pub fn cap_restored_tools(saved: &str, command: &mut String, limit: ChatTools) {
    if acp_command_of(saved).is_none() || acp_command_of(command).is_none() { return }
    if let Some(spec) = saved_tools_scope(saved) && let Some(at) = command.find(" -- ") {
        let level = crate::acp::restored_scope(spec, limit);
        command.insert_str(at, &format!(" --tools {level}"));
    }
}

/// Safe as one unquoted argument and one file name. The store checks the full identity on lookup.
pub fn valid_assistant_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 128 && id != "--"
        && id.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
}

/// Verify the boundary again before using a saved line as a ceiling. A
/// label may contain a separator or consume a word that looks like a flag.
/// Do not parse the adapter's words as permissions.
pub fn verified_chat_options(command: &str) -> Option<(&str, Option<&str>)> {
    let parts = chat_options(command)?;
    (parts.adapter == acp_command_of(command)?).then_some((parts.adapter, parts.scope))
}

/// Keep an existing owner only when it is the one the window has checked.
pub fn with_assistant(mut command: String, id: &str) -> Option<String> {
    if !valid_assistant_id(id) { return None }
    acp_command_of(&command)?;
    let parts = chat_options(&command)?;
    match parts.assistant {
        Some(owner) if owner != id => return None,
        Some(_) => {}
        None => command.insert_str(parts.separator, &format!(" --assistant {id}")),
    }
    Some(command)
}

struct ChatOptions<'a> {
    adapter: &'a str,
    scope: Option<&'a str>,
    assistant: Option<&'a str>,
    separator: usize,
}

fn chat_options(command: &str) -> Option<ChatOptions<'_>> {
    let mut rest = command;
    loop {
        let (word, quoted, after) = first_word(rest)?;
        rest = after;
        if quoted || !is_assignment(word) { break }
    }
    rest = first_word(rest)?.2;
    let mut options = Vec::new();
    let mut values = Vec::new();
    let adapter = loop {
        let (word, quoted, after) = first_word(rest)?;
        if !quoted && word == "--" {
            break after.trim();
        }
        options.push(word.to_owned());
        values.push(word);
        rest = after;
    };
    if adapter.is_empty() { return None }
    // A synthetic separator ensures it was not consumed as an option value.
    options.push("--".to_string());
    let walked = crate::acp::walk_options(&options);
    if !walked.dashed || walked.agent_at != options.len() { return None }
    let mut at = 0;
    let mut scope = None;
    let mut assistant = None;
    for (flag, value) in walked.own {
        if flag == "--assistant" {
            let id = *values.get(at + 1)?;
            if !valid_assistant_id(id) || assistant.replace(id).is_some() { return None }
        }
        if flag == "--tools" {
            scope = Some(if value.is_some() { values[at + 1] } else { "none" });
        }
        at += 1 + usize::from(value.is_some());
    }
    Some(ChatOptions { adapter, scope, assistant, separator: command.len() - rest.len() })
}

pub fn saved_tools_scope(saved: &str) -> Option<&str> {
    acp_command_of(saved)?;
    verified_chat_options(saved).map_or(Some("none"), |(_, scope)| scope)
}

/// The session that a chat line forks and the message that it forks at (`--fork ID` and `--fork-point POINT` among Cursio's own words, the last of each as `cursio acp` takes it), or none for a
/// line that is no chat or forks nothing. It reads the line that a pane was STARTED with (`Terminal::initial_command`): the line that a pane keeps to start a conversation again has these taken
/// out (`fresh_chat_command`), so that the fork that a pane began with is told only by the first.
pub fn fork_asked_by(command: &str) -> Option<(&str, Option<&str>)> {
    let command = command.trim();
    acp_command_of(command)?;
    let at = command.find(" -- ").unwrap_or(command.len());
    let mut words = command[..at].split_whitespace();
    let (mut source, mut point) = (None, None);
    while let Some(word) = words.next() {
        match word {
            "--fork" => source = words.next(),
            "--fork-point" => point = words.next(),
            _ => {}
        }
    }
    source.map(|source| (source, point))
}

/// A command that starts a chat, with any `--resume` or `--fork` among Cursio's own words (before the `--`) taken out so that
/// running it again starts a fresh session of the same agent. The message that a fork was made at (`--fork-point`) goes with its `--fork`: left alone, a line kept for a later start would be refused
/// as a point with nothing to fork, or would fork at the old message again. A first message that came in a file (`--prompt-file`, `start_prompt`) is taken out
/// too: the file is gone once it was read, and it was the first message of that Thread and of no other. The folders that were added for a Thread (`--add-dir`) are
/// of that Thread and of no other, as the menu line says (`Add folder to next Thread…`). The word of a return to an agent that was in the Thread (`--held`: the window holds every row of the
/// session that `--resume` went back to) is of that start as the session is, and goes with it: it takes no word after it, `cursio acp` refuses it where no `--resume` is, and a session put on the
/// line later (`Resume thread`, the way back from the agent's own screen) is one that the new pane holds no row of.
pub fn fresh_chat_command(command: &str) -> Option<String> {
    let command = command.trim();
    acp_command_of(command)?;
    let at = command.find(" -- ")?;
    let mut head = command[..at].to_string();
    let tail = &command[at..];
    // `--warm-take` is no part of what a chat IS: it names an adapter that was held for one start (`workspace/warm_watch.rs`), and a line that is run again is not given it.
    for flag in [" --resume ", " --fork ", " --fork-point ", " --warm-take ", " --prompt-file ", " --add-dir "] {
        while let Some(pos) = head.find(flag) {
            let arg_len = word_len(&head[pos + flag.len()..]);
            head.replace_range(pos..pos + flag.len() + arg_len, "");
        }
    }
    let head = without_bare_flag(&head, "--held");
    Some(format!("{head}{tail}"))
}

/// `head`, Cursio's own words of a chat line (the text before its ` -- `), without each word `flag` that takes no word of its own, and the white space that stood before it. The words are cut as
/// `cursio acp` cuts them (`acp::walk_options`), so a quoted value with the letters of the flag in it, a word that only begins as the flag does, and the word that another option takes
/// (`--name --held`) are left where they stand. A line that has none of it is given back as it was.
fn without_bare_flag(head: &str, flag: &str) -> String {
    cut_bare_flag(head, flag).unwrap_or_else(|| head.to_string())
}

fn cut_bare_flag(head: &str, flag: &str) -> Option<String> {
    // Cursio's own options begin after the program, which may follow shell variables, and its `acp` (`acp_command_of` finds them the same way).
    let mut rest = head;
    loop {
        let (word, quoted, after) = first_word(rest)?;
        rest = after;
        if quoted || !is_assignment(word) {
            break;
        }
    }
    let from = head.len() - first_word(rest)?.2.len();
    let mut spans: Vec<(usize, usize)> = Vec::new();
    let mut at = from;
    while at < head.len() {
        at += head[at..].len() - head[at..].trim_start().len();
        if at >= head.len() {
            break;
        }
        let end = at + word_len(&head[at..]);
        spans.push((at, end));
        at = end;
    }
    let words: Vec<String> = spans.iter().map(|&(start, end)| head[start..end].to_string()).collect();
    let (mut place, mut found) = (0, Vec::new());
    for (word, taken) in crate::acp::walk_options(&words).own {
        if word == flag && taken.is_none() {
            found.push(place);
        }
        place += 1 + usize::from(taken.is_some());
    }
    if found.is_empty() {
        return None;
    }
    let (mut cut, mut copied) = (String::new(), 0);
    for place in found {
        let before = if place == 0 { from } else { spans[place - 1].1 };
        cut.push_str(&head[copied..before]);
        copied = spans[place].1;
    }
    cut.push_str(&head[copied..]);
    Some(cut)
}

/// How many bytes of `text` the word of the shell at its start takes: up to the first white space that is not inside quotes and not after a backslash. A path that `quoted` wrote is
/// one word, and one with an apostrophe in it (`'it'\''s'`) is still one.
fn word_len(text: &str) -> usize {
    let (mut quote, mut escaped) = (None, false);
    for (at, ch) in text.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        match (quote, ch) {
            (None | Some('"'), '\\') => escaped = true,
            (Some(open), ch) if ch == open => quote = None,
            (Some(_), _) => {}
            (None, '\'' | '"') => quote = Some(ch),
            (None, ch) if ch.is_whitespace() => return at,
            (None, _) => {}
        }
    }
    text.len()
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

/// What an agent is called when something is said about it (in a tab, in the rail, in a notice): its name without the
/// mark of the form it is in (`Cursor Agent (ACP)`, `omp (terminal)`, `Claude Code (chat)`), for the two forms of an
/// agent are not two agents.
pub fn plain(name: &str) -> &str {
    [" (terminal)", " (chat)", " (ACP)"].iter().find_map(|suffix| name.strip_suffix(suffix)).unwrap_or(name)
}

/// What an agent that is started over ACP is called in the list of the known
/// ones: `Cursor Agent (ACP)` is the other form of `Cursor Agent`.
fn own_screen_of(name: &str) -> Option<&str> {
    name.strip_suffix(" (ACP)").filter(|own| known().iter().any(|(known, _)| known == own))
}

/// The agents that can be started in their own screen or over ACP, as they are
/// named: the ones the settings offer a choice for.
pub fn both_ways() -> Vec<&'static str> {
    known().iter().filter_map(|(name, _)| own_screen_of(name)).collect()
}

/// What follows the `--` of the chat form of a known agent, by the name of the agent (`cursor-agent acp` for `Cursor Agent`):
/// the one place that says what `cursio acp` runs for it. A session of the agent is gone back to as a chat by this too (see
/// `sessions::Product::chat`).
pub fn chat_command_of(name: &str) -> Option<&'static str> {
    let name = current_name(name);
    known().iter().find(|(known, _)| known.strip_suffix(" (ACP)") == Some(name)).and_then(|(_, command)| acp_command_of(command))
}

/// The agent's own program that a chat line runs through an adapter of a package (`npx -y PACKAGE@VERSION`, which the cards of Claude Code, Codex and pi have): `claude`, `codex`, `pi`.
/// None for any other line, which starts the agent itself. The adapter is Cursio's own copy of a go-between and `npx`, which is on most computers, is no sign that the agent is: the
/// agent is here where its own program is, and where it is not, a chat through the adapter would fetch the program that the package brings, and run it against the vendor's servers
/// for a person who never installed it. `command` is a chat line as the table has it (`cursio acp ... -- npx -y ...`) or the words after its `--`.
pub fn adapted_program(command: &str) -> Option<&'static str> {
    let words: Vec<String> = acp_command_of(command).unwrap_or(command).split_whitespace().map(str::to_string).collect();
    let (adapter, _) = crate::adapters::adapter_for(&words)?;
    Some(crate::vendors::by_key(adapter.name)?.spec().tui_binary)
}

/// Whether an agent's chat is only an adapter that runs the agent's own program (`adapted_program`: Claude Code, Codex, pi), and that program is not among the programs found: there
/// is then no chat to start, no screen to offer for it and none to ask about its sessions, and `npx` being there changes none of it.
pub fn lacks_own_program(agent: &Agent, found: &HashSet<String>) -> bool {
    [Some(agent.command.as_str()), agent.twin.as_deref()].into_iter().flatten().filter_map(adapted_program).any(|program| !found.contains(program))
}

/// The program that has to be installed for an agent to be started over ACP: the agent's own where its chat is an adapter of a package (`adapted_program`), else mostly the one of
/// its own screen, and not always (`vibe-acp`).
pub fn needs_over_acp(name: &str) -> Option<&'static str> {
    let name = current_name(name);
    let chat = known().iter().find(|(known, _)| *known == format!("{name} (ACP)")).map(|(_, command)| *command)?;
    adapted_program(chat).or_else(|| needs_of(chat))
}

/// Whether an agent is a chat unless it is told otherwise, which the settings say with `own_screen_agents`. The card of the agent says it (`VendorSpec::starts_as_thread`): omp and dsh
/// speak ACP themselves, and are worked with as a conversation; their own screen is one switch away. A name that is no card's is a screen.
pub fn starts_as_chat_unless_told(name: &str) -> bool {
    crate::vendors::all().iter().map(|id| id.spec()).any(|card| card.starts_as_thread && card.display_name.eq_ignore_ascii_case(name))
}

/// Whether an agent is started as a chat: the config asks for it (`acp_agents`), or it is one of the agents that
/// are, and the config does not say it is to be started in its own screen (`own_screen_agents`).
pub fn starts_as_chat(config: &Config, name: &str) -> bool {
    let said = |list: &[String], name: &str| list.iter().any(|asked| same_agent(asked, name));
    // Where Cursor Agent and Grok Build are one program on this Mac, what a person said of the name that is not offered any more (`catalogue::is_folded`) is what they said of the one that is: it is
    // read only where they said nothing of this name.
    let word_of = match twin_of(name) {
        Some(twin) if !said(&config.acp_agents, name) && !said(&config.own_screen_agents, name) => twin,
        _ => name,
    };
    said(&config.acp_agents, word_of) || (starts_as_chat_unless_told(name) && !said(&config.own_screen_agents, word_of))
}

/// Where an agent opens when the door that opens it names no form: a tile of the new tab's page, a row of the palette, a session. It is ONE answer for every such door. The person's word comes first
/// (`[agent_start.KEY] open_in`, which the switch of how the agent opens writes together with the older lists), then what those lists say (`acp_agents` the Thread, `own_screen_agents` the Terminal), and
/// where nothing was said it is the Thread, which is what Cursio draws. A door that names a form (`New Terminal`, `Open in Terminal`, `cursio agent start --terminal`) keeps its own and does not ask. Whether the
/// agent HAS the form is not asked here: `Agent::line_in` and `Product::has_screen` say.
pub fn opens_in(config: &Config, name: &str) -> Form {
    opens_in_said(config, name).unwrap_or(Form::Chat)
}

/// What the person said of where an agent opens, by the word of its card or by the list it stands in, and none where they said nothing of it: `opens_in` answers with the Thread then all the same, so
/// the answer of that is no sign that the agent was asked for, and this is. An agent that is not installed and was said something of stays in the Agents list.
pub fn opens_in_said(config: &Config, name: &str) -> Option<Form> {
    use crate::config::OpenIn;
    let said = |list: &[String], name: &str| list.iter().any(|asked| same_agent(asked, name));
    let own_word = |name: &str| crate::vendors::by_name(name).and_then(|card| config.open_in_of(card));
    // Where Cursor Agent and Grok Build are one program on this Mac (`starts_as_chat`), what a person said of the name that is not offered any more is what they said of the one that is: only where they said nothing of this name.
    let word_of = match twin_of(name) {
        Some(twin) if own_word(name).is_none() && !said(&config.acp_agents, name) && !said(&config.own_screen_agents, name) => twin,
        _ => name,
    };
    match own_word(word_of) {
        Some(OpenIn::Terminal) => Some(Form::Terminal),
        Some(OpenIn::Thread) => Some(Form::Chat),
        None if said(&config.acp_agents, word_of) => Some(Form::Chat),
        None if said(&config.own_screen_agents, word_of) => Some(Form::Terminal),
        None => None,
    }
}

/// `agent` in the form that its person chose for it to open in (`opens_in`): as the table has it where that is the form it is asked in, else its other form where it has one. The table asks the Terminal
/// first for most agents (`starts_as_chat`, `candidates`), and a row of the palette is the person's choice and not the table's. An agent that has one form only is as it is.
pub fn opening_in(config: &Config, agent: Agent) -> Agent {
    if agent.listed || form_of(&agent.command) == opens_in(config, &agent.name) {
        return agent;
    }
    agent.other_form().unwrap_or(agent)
}

/// What an agent was called before its card was renamed, by the name it has now (`(now, was)`). A name that a person kept in their settings (`acp_agents`, `own_screen_agents`) is still
/// theirs after the rename, and the catalogue keeps the id that the old name made (`catalogue::id_of_known`).
const FORMER_NAMES: &[(&str, &str)] = &[("Grok Build", "Grok")];

/// Whether two names are one agent: the same name in any case, or a card's name and the name that it had before it was renamed. A name of the person's own agent is never made one with a card's
/// by this: only the pairs of `FORMER_NAMES` are.
pub fn same_agent(saved: &str, name: &str) -> bool {
    let (saved, name) = (saved.trim(), name.trim());
    let former = |now: &str, was: &str| FORMER_NAMES.iter().any(|(card, old)| card.eq_ignore_ascii_case(now) && old.eq_ignore_ascii_case(was));
    saved.eq_ignore_ascii_case(name) || former(name, saved) || former(saved, name)
}

/// The name a card has now for a name that was its own before (`Grok` is `Grok Build`), and any other name as it is: a lookup by the exact name of the known list takes a name that was kept.
fn current_name(name: &str) -> &str {
    FORMER_NAMES.iter().find(|(_, was)| was.eq_ignore_ascii_case(name.trim())).map_or(name, |(card, _)| card)
}

/// The name of the other agent of the pair that is one program on this Mac (Cursor Agent and Grok Build, where `vendors::cursor::kind::is_grok_here`), or none for any other name and anywhere else.
fn twin_of(name: &str) -> Option<&'static str> {
    use crate::vendors::VendorId;
    if !crate::vendors::cursor::kind::is_grok_here() {
        return None;
    }
    match crate::vendors::by_name(name)? {
        VendorId::Cursor => Some(VendorId::Grok.spec().display_name),
        VendorId::Grok => Some(VendorId::Cursor.spec().display_name),
        _ => None,
    }
}

/// What `agent start` runs: a Thread when a single plain known agent name was given and its Thread form can run,
/// or the command line as given.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StartLine {
    Thread(String),
    AsGiven(String),
}

/// A word as the shell takes it: as it is if it is plain, else in quotes.
pub fn quoted(word: &str) -> String {
    let plain = |ch: char| ch.is_ascii_alphanumeric() || "_@%+=:,./-".contains(ch);
    let tilde = word.strip_prefix("~/").unwrap_or(word);
    if !word.is_empty() && tilde.chars().all(plain) {
        word.to_string()
    } else {
        format!("'{}'", word.replace('\'', "'\\''"))
    }
}

/// What is typed to start an agent from the words of the command. One word is
/// the command line itself (`"claude --resume"`, or `"cd src && codex"`); several are
/// a program and what it is given, and each is quoted for the shell where it
/// has to be (`claude --allowedTools "Bash(ls:*)" "fix the build"`).
pub fn command_line(words: &[String]) -> String {
    match words {
        [one] => one.clone(),
        several => several.iter().map(|word| quoted(word)).collect::<Vec<_>>().join(" "),
    }
}

/// Chooses the command line for `cursio agent start`: when `words` is a single plain token matching the binary of a
/// known agent that has a Thread twin, `config.own_screen_agents` does not name it, and the programs its Thread form
/// needs are in `found`, returns `StartLine::Thread` with its `cursio acp` command; otherwise `StartLine::AsGiven`.
pub fn start_line(words: &[String], config: &Config, found: &HashSet<String>) -> StartLine {
    if let [only] = words
        && config.builtin_agents != Some(false)
        && !only.is_empty()
        && !only.starts_with('-')
        && !only.contains('/')
        && only.chars().all(|ch| ch.is_ascii_alphanumeric() || "_-.".contains(ch))
        && let Some(&(name, command)) = known()
            .iter()
            .find(|&&(_, cmd)| acp_command_of(cmd).is_none() && cmd.eq_ignore_ascii_case(only))
        && let twin_name = format!("{name} (ACP)")
        && let Some(&(_, chat_cmd)) = known().iter().find(|&&(known, _)| known == twin_name)
        && !config
            .agents
            .iter()
            .any(|own| own.name.trim().eq_ignore_ascii_case(name) || own.command.trim().eq_ignore_ascii_case(command))
        && !config
            .own_screen_agents
            .iter()
            .any(|asked| same_agent(asked, name) || asked.eq_ignore_ascii_case(command))
        && needs_over_acp(name).is_some_and(|program| found.contains(program))
        && needs_of(chat_cmd).is_some_and(|program| found.contains(program))
    {
        return StartLine::Thread(chat_cmd.to_string());
    }
    StartLine::AsGiven(command_line(words))
}

/// Every agent that could be offered: the known ones, then the user's. A
/// listed agent replaces a known one with the same name or command.
pub fn candidates(config: &Config) -> Vec<Agent> {
    let mut agents: Vec<Agent> = Vec::new();
    if config.builtin_agents != Some(false) {
        for &(name, command) in known() {
            // One entry for an agent that has two forms: the form that is asked for, with the other one as its twin.
            if let Some(own) = own_screen_of(name) {
                if let Some(entry) = agents.iter_mut().find(|entry| entry.name == own) {
                    if starts_as_chat(config, own) {
                        entry.twin = Some(std::mem::replace(&mut entry.command, command.to_string()));
                    } else {
                        entry.twin = Some(command.to_string());
                    }
                }
                continue;
            }
            agents.push(Agent {
                name: name.to_string(),
                command: command.to_string(),
                listed: false,
                twin: None,
            });
        }
    }
    // What the user said is an agent, though Cursio does not know its name:
    // it is followed, and it is offered if it is installed.
    for program in &config.agent_programs {
        if agents.iter().any(|known| known.binaries().contains(&program.as_str())) {
            continue;
        }
        agents.push(Agent { name: title_of(program), command: program.clone(), listed: false, twin: None });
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
            twin: None,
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

/// The agent as the window can start it, or none where it cannot. dsh's own screen is not the bare program that the table has for it
/// (`dsh` alone stops with `--profile <name> is required`) but its `tui` profile, a folder in dsh's home that the person makes: where it
/// is made, the screen is typed as `Product::terminal` says, and where it is not, dsh has its Thread only and nothing of its screen is
/// offered. `local` is whether the window is on this Mac: the folder is looked for on this Mac's disk, and a window on another Computer
/// cannot see that computer's disk from here, so there dsh is its Thread only whatever this Mac has (`Product::has_screen`, which the
/// doors of a pane and of a session ask in the same way). The table itself (`candidates`) says nothing of the disk, so that what follows
/// the agent's programs stays as it was. Every other agent is as the table has it.
fn as_started_here(agent: &Agent, local: bool) -> Option<Agent> {
    use crate::sessions::Product;
    // The agent whose screen is a profile that the person makes (`vendors::profile_forms`: dsh's) is the only one that is not as the table has it.
    let Some(product) = Product::named(&agent.name).filter(|product| product.spec().profile_forms.is_some()) else {
        return Some(agent.clone());
    };
    let screen = if product.has_screen(local) { product.terminal(None) } else { None };
    let typed = |command: &str| if form_of(command) == Form::Terminal { screen.clone() } else { Some(command.to_string()) };
    let twin = agent.twin.as_deref().and_then(typed);
    match typed(&agent.command) {
        Some(command) => Some(Agent { command, twin, ..agent.clone() }),
        None => twin.map(|command| Agent { command, twin: None, ..agent.clone() }),
    }
}

/// The agents to show, given the programs found so far. An agent that has both forms is shown when either can be
/// started, in the form that is asked for when it can be, and in the other when only that can. A screen that the person has
/// to make before there is one (dsh's) can be started only once it is made, and only in a window on this Mac, which is what `local`
/// says (`as_started_here`). `found` is what the window's own place has: this Mac's in a window of this Mac, and in the window of a Computer
/// what that Computer said it has (`Workspace::programs_there`), this Mac's until it has said.
pub fn available(candidates: &[Agent], found: &HashSet<String>, local: bool) -> Vec<Agent> {
    let here = |command: &str| needs_of(command).is_some_and(|binary| found.contains(binary));
    candidates
        .iter()
        .filter_map(|agent| {
            if agent.listed {
                return Some(agent.clone());
            }
            if lacks_own_program(agent, found) {
                return None;
            }
            // Cursor Agent and Grok are one program where Grok Build's updater has run (`vendors::cursor::kind::is_grok_here`): offered once, as Grok. Only on this Mac, whose files are the ones looked at.
            if local && crate::vendors::by_name(&agent.name) == Some(crate::vendors::VendorId::Cursor) && crate::vendors::cursor::kind::is_grok_here() {
                return None;
            }
            let agent = &as_started_here(agent, local)?;
            match (here(&agent.command), agent.twin.as_deref().is_some_and(here)) {
                (true, true) => Some(agent.clone()),
                (true, false) => Some(Agent { twin: None, ..agent.clone() }),
                (false, true) => agent.other_form().map(|other| Agent { twin: None, ..other }),
                (false, false) => None,
            }
        })
        .collect()
}

/// The folders of a PATH-like list that a program may be looked for in: the ones named from the root. An empty entry, a `.`, `bin` or
/// `node_modules/.bin` means the folder that the process happens to be in, or one that a project's own file adds relative to it, and a
/// program found there is the project's and not the person's: a cloned repository with a file called `git` or `claude` at its top would
/// run as soon as a window looked at it. A person's own shell may do what it likes with its own PATH; Cursio's lookups never search there
/// (every one of them takes its folders from here, and `inbound_doors_tests` fails for a new place that splits a PATH by itself).
pub fn path_dirs(path: &std::ffi::OsStr) -> Vec<PathBuf> {
    crate::os_exec::split_search_path(path).into_iter().filter(|dir| dir.is_absolute()).collect()
}

/// A program by its bare name, as the path that is run: the first of the folders of `search_dirs` that has it. The name is never left to
/// `Command::new` to look up, which would search a relative entry of the PATH in the folder that the child starts in (a project's). A name
/// that no folder has stays the bare name, and starting it fails in the words that starting a missing program always failed in. A way (a name with a place in it) is asked of no folder: it is the file
/// that it says, and where programs are run by their ending a way that has none is the program that one ending makes of it (`os_exec::way_with_ending`).
pub fn on_path(name: &str) -> PathBuf {
    if crate::os_exec::has_separator(name) {
        return crate::os_exec::way_with_ending(Path::new(name));
    }
    find(name, &search_dirs()).unwrap_or_else(|| PathBuf::from(name))
}

/// `on_path` for the thread that draws the window: the folders that answered within a moment (`search_dirs_within`).
pub fn on_path_within(name: &str) -> PathBuf {
    find(name, &search_dirs_within()).unwrap_or_else(|| PathBuf::from(name))
}

/// Where a program may be: the PATH of this process (its folders named from the root only: `path_dirs`), which for an app opened
/// from the Dock is bare, and the places tools of this kind install to.
pub fn search_dirs() -> Vec<PathBuf> {
    // A test of a window that is about the window and not about the computer looks in its own folder alone (`testkit::programs_first::alone`).
    #[cfg(any(test, test_support))]
    if let Some(only) = crate::testkit::programs_first::only_these() {
        return only;
    }
    let dirs = search_dirs_of_the_process_by(true);
    // A test that is about a page and not about the computer puts stand-ins of its own first, for its own thread (`testkit::programs_first`).
    #[cfg(any(test, test_support))]
    let dirs = crate::testkit::programs_first::put_first(dirs);
    dirs
}

/// `search_dirs` for what the thread that draws the window asks, and for its timers: the folders of it that answered when they were all asked at once, for a moment at most in all
/// (`os_exec::asked_of_dirs`), in their order. A folder on a share that is gone holds each `stat` that is made in it for half a minute and more, and a window that looked for the programs of its
/// agents in it stood still; here it is left out for this answer, like a folder with no program in it, and asked again the next time. The look that each folder is asked to make is the one that a lookup
/// of a program makes there: a name that is not in it. What is read from the person's home to name the folders (`search_dirs_asked`) is asked in the same way. Where every folder is well the list is
/// `search_dirs`, as it always was. What runs off the window's thread asks `search_dirs` and waits.
pub fn search_dirs_within() -> Vec<PathBuf> {
    let within = crate::os_exec::dirs_within();
    crate::os_exec::dirs_that_answer(&search_dirs_asked(within), within, |dir| {
        let _ = std::fs::metadata(dir.join(".cursio-asks-nothing"));
    })
}

/// `search_dirs` where what it reads from the person's home (`~/.npmrc`, the folders of the versions that a manager of Node keeps) is asked on a thread of its own and waited for for `within` at the
/// most: a home on a share that is gone holds each of those reads for half a minute and more, and every look at the programs of the agents began with them. A home that has not answered is
/// left unread for this answer, the folders that are named without a look are all that is added from it (`node_dirs::node_tool_dirs`), and it is not asked a second time while the first question
/// is out (`os_exec::asked_of_dirs`), so that nothing waits twice and no thread is added for each look. A home that answers gives the list that `search_dirs` gives.
fn search_dirs_asked(within: Duration) -> Vec<PathBuf> {
    #[cfg(any(test, test_support))]
    if let Some(only) = crate::testkit::programs_first::only_these() {
        return only;
    }
    let dirs = search_dirs_asked_of(home_that_is_read(), within, |_| search_dirs_of_the_process_by(true));
    // A test that is about a page and not about the computer puts stand-ins of its own first, for its own thread (`testkit::programs_first`): this thread's, not the one that asked the home.
    #[cfg(any(test, test_support))]
    let dirs = crate::testkit::programs_first::put_first(dirs);
    dirs
}

/// `search_dirs_asked` for a `home` (none: nothing is read from one) and the full read of the folders, `read`, which is what waits for the disk.
fn search_dirs_asked_of(home: Option<PathBuf>, within: Duration, read: impl Fn(&Path) -> Vec<PathBuf> + Send + Sync + 'static) -> Vec<PathBuf> {
    let Some(home) = home else {
        // Nothing here reads a disk: the PATH, the folders of the system and what a shell said.
        return search_dirs_of_the_process_by(true);
    };
    // The question is named by a place under the home, which is no folder that a program is looked for in, so that it is its own and the folders' questions never stand in its way.
    let place = home.join(".cursio-asks-the-home");
    let answered = crate::os_exec::asked_of_dirs(&[place], within, read).into_iter().next().flatten();
    answered.unwrap_or_else(|| search_dirs_of_the_process_by(false))
}

/// The person's home where `search_dirs` reads something from it to name folders: none where the process has none, or a run is told that only its own PATH counts (`CURSIO_PATH_ONLY`).
fn home_that_is_read() -> Option<PathBuf> {
    if path_only() {
        return None;
    }
    crate::os_paths::home_var().map(PathBuf::from).filter(|home| home.is_absolute())
}

/// Whether a scripted run says that only its own PATH counts, so that a test finds (and runs) the stand-ins it made, and never an agent that the Mac under it happens to have.
fn path_only() -> bool {
    std::env::var_os("CURSIO_PATH_ONLY").is_some_and(|value| !value.is_empty())
}

/// `home_dirs_by` as a test asks it: the disk is read.
#[cfg(any(test, test_support))]
fn home_dirs(home: &Path, var: &dyn Fn(&str) -> Option<std::ffi::OsString>) -> Vec<PathBuf> {
    home_dirs_by(home, var, true)
}

/// The places under a person's home that programs of this kind install to, which a window from the Dock has not on its PATH: the folders of the installers of the agents and of
/// the tools they need, and where `npm install -g` and the managers of Node put a program (`node_dirs`). Where a variable moved bun or cargo to another folder it comes before the usual ones, and
/// the profiles of nix come after them (`manager_dirs`). `var` says what a variable is, so that a test can hand in its own. `from_disk` says whether the disk is asked to find more of them
/// (`node_dirs::node_tool_dirs`): the folders that are named without a look are the same either way.
fn home_dirs_by(home: &Path, var: &dyn Fn(&str) -> Option<std::ffi::OsString>, from_disk: bool) -> Vec<PathBuf> {
    let usual = [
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
        "bin",
    ]
    .iter()
    // Joined part by part: a path that a PC shows or types has its own separator in every place, not a `/` among them.
    .map(|sub| sub.split('/').fold(home.to_path_buf(), |path, part| path.join(part)));
    let mut dirs: Vec<PathBuf> = Vec::new();
    add_new(&mut dirs, manager_dirs::moved_dirs(var).into_iter().chain(usual));
    add_new(&mut dirs, node_dirs::node_tool_dirs(home, var, from_disk));
    #[cfg(unix)]
    add_new(&mut dirs, manager_dirs::nix_dirs(home, var));
    dirs
}

/// The folders of `more` that `dirs` has not, each once and in their order.
fn add_new(dirs: &mut Vec<PathBuf>, more: impl IntoIterator<Item = PathBuf>) {
    for dir in more {
        if !dirs.contains(&dir) {
            dirs.push(dir);
        }
    }
}

/// The folders of a Mac and of Linux that hold programs and that an app opened from the Dock has none of on its PATH, which launchd gives it (`/usr/bin:/bin:/usr/sbin:/sbin`): Homebrew's
/// two (Apple Silicon, then Intel), MacPorts's, the profiles of nix that are the same for every account (the default one of its multi-user install, and the system's own of nix-darwin and
/// NixOS), and the system's own. MacPorts and nix put their folders on the PATH of a terminal with a startup file of the shell, before `/usr/bin`, and so they stand before it here.
#[cfg(unix)]
const SYSTEM_DIRS: [&str; 7] = [
    "/opt/homebrew/bin",
    "/usr/local/bin",
    "/opt/local/bin",
    "/nix/var/nix/profiles/default/bin",
    "/run/current-system/sw/bin",
    "/usr/bin",
    "/bin",
];

/// `places_by` as a test asks it: the disk is read.
#[cfg(any(test, test_support))]
fn places_for(path: Option<&std::ffi::OsStr>, home: Option<&Path>, var: &dyn Fn(&str) -> Option<std::ffi::OsString>, shell: &[PathBuf]) -> Vec<PathBuf> {
    places_by(path, home, var, shell, true)
}

/// Where a program may be for a process whose PATH is `path`, whose home folder is `home` and whose variables are what `var` says: its PATH, the places under the home (`home_dirs_by`), on a Mac or
/// Linux the folders of the system (`SYSTEM_DIRS`), and last the folders that the person's own shell said programs are in (`shell`: `shell_dirs`), in that order. `search_dirs` is this for the
/// process that asks; a test hands in the PATH of an app from the Dock. `from_disk` says whether the disk is asked of the person's home to find more folders.
fn places_by(path: Option<&std::ffi::OsStr>, home: Option<&Path>, var: &dyn Fn(&str) -> Option<std::ffi::OsString>, shell: &[PathBuf], from_disk: bool) -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = path.map(path_dirs).unwrap_or_default();
    if let Some(home) = home {
        dirs.extend(home_dirs_by(home, var, from_disk));
    }
    #[cfg(unix)]
    dirs.extend(SYSTEM_DIRS.iter().map(PathBuf::from));
    for dir in shell {
        if !dirs.contains(dir) {
            dirs.push(dir.clone());
        }
    }
    dirs
}

/// The places of this process (`places_by`), where `from_disk` says whether what the person's home holds is read to find more of them.
fn search_dirs_of_the_process_by(from_disk: bool) -> Vec<PathBuf> {
    let path = std::env::var_os("PATH");
    // A scripted run says that only its own PATH counts, so that a test finds (and runs) the stand-ins it made, and never an
    // agent that the Mac under it happens to have.
    if path_only() {
        return path.map(|path| path_dirs(&path)).unwrap_or_default();
    }
    let home = crate::os_paths::home_var().map(PathBuf::from).filter(|home| home.is_absolute());
    #[cfg_attr(not(windows), allow(unused_mut))]
    let mut dirs = places_by(path.as_deref(), home.as_deref(), &|name| std::env::var_os(name), &shell_dirs(), from_disk);
    // The folders of a Mac and of Linux are in `places_for`; on Windows `windows_dirs` adds the rest.
    #[cfg(windows)]
    {
        let cards: Vec<&crate::vendors::VendorSpec> = crate::vendors::all().iter().map(|id| id.spec()).collect();
        add_new(&mut dirs, windows_dirs(home.as_deref(), &crate::os_paths::config_dir(), &crate::os_paths::local_dir(), &cards));
    }
    dirs
}

/// The places on a Windows account where a program of an agent may be besides its PATH and `home_dirs`, in the order they are looked in. The folders the cards name under the profile
/// (`OnWindows::program_dirs`, from the pages the plan kept and a real PC: Claude Code's `.local\bin`, Cursor Agent's `AppData\Local\cursor-agent`, which is in `local`, what
/// `%LOCALAPPDATA%` says), and nothing is guessed beyond them: the PATH is the rest of what it has. And the global programs of npm, which are in `npm` under `roaming`
/// (`%APPDATA%`), its default prefix there: the installer of Node puts that folder on the PATH, but a program that began before Node was there never saw it, and an agent that npm had
/// installed was said not to be installed, and the card gave its install line again.
#[cfg(any(windows, any(test, test_support)))]
fn windows_dirs(home: Option<&Path>, roaming: &Path, local: &Path, cards: &[&crate::vendors::VendorSpec]) -> Vec<PathBuf> {
    let mut dirs = home.map(|home| crate::vendors::windows::program_dirs_under(home, local, cards)).unwrap_or_default();
    let npm = roaming.join("npm");
    if npm.is_absolute() && !dirs.contains(&npm) {
        dirs.push(npm);
    }
    dirs
}

/// Where a program is, in the first of the directories that has it. A directory that is not named from the root is no place (`path_dirs`):
/// what a caller hands in is held to it too, so that the rule does not depend on every caller having kept it. For the program of an agent's card the copy is the one that the person's login shell runs, where it
/// has said which and the directories have it (`copies`); a copy that the shell's PATH lacks is still found, behind.
pub fn find(binary: &str, dirs: &[PathBuf]) -> Option<PathBuf> {
    copies::pick(binary, dirs).or_else(|| crate::os_exec::find_in(binary, dirs))
}

/// Every copy of a program that the directories have, each file once: the first is what `find` says (the copy that the shell runs, for the program of a card, where `copies` has it), the others follow in
/// the order of the directories (`os_exec::find_all_in`).
pub fn find_all(binary: &str, dirs: &[PathBuf]) -> Vec<PathBuf> {
    let mut all = crate::os_exec::find_all_in(binary, dirs);
    if let Some(runs) = copies::pick(binary, dirs) {
        // A link in an earlier folder may have taken this file's place. Keep the path the shell
        // selected so the launch, the Agents page and the update record name the same program.
        all.retain(|copy| !copies::same_file(copy, &runs));
        all.insert(0, runs);
    }
    all
}

/// The program to run for `program`, as a way from the root, or none (fix114 q1). A name with a slash is the caller's own: a setting or a
/// file of the person's said it, and it is run as it says, but where programs are run by their ending a way that has none is the program that one ending makes of it
/// (`os_exec::way_with_ending`). A bare name is looked for in `dirs` by `find` and by nothing else; it is never
/// handed on as a bare name for the system to look up, which would search the PATH of whatever started this program (the entry's own
/// `env`, a pane's), and a relative entry of that in the folder that the child starts in, a project's. The doors that start a program that
/// a file or a setting names, and that have no better place to ask, go through here.
pub fn way_to(program: &str, dirs: &[PathBuf]) -> Option<PathBuf> {
    if crate::os_exec::has_separator(program) { Some(crate::os_exec::way_with_ending(Path::new(program))) } else { find(program, dirs) }
}

/// Which of these programs are in one of the directories. Quick: a few
/// `stat` calls.
pub fn installed(binaries: &[&str], dirs: &[PathBuf]) -> HashSet<String> {
    binaries
        .iter()
        .filter(|binary| {
            !crate::os_exec::has_separator(binary) && dirs.iter().any(|dir| dir.is_absolute() && crate::os_exec::program_in(dir, binary).is_some())
        })
        .map(|binary| (*binary).to_string())
        .collect()
}

/// How long a login shell is given the first time it is asked, and the second time when the first got no answer: a shell that reads a heavy startup file (a version manager, a prompt that
/// fetches something) is slow when the Mac has just started or is busy and quick again once the system has its files, so a shell that was too slow is asked once more with time to spare,
/// where it used to be taken for a shell that has no agent. The second ask runs where the first does, off the window's thread.
const FIRST_ASK: Duration = Duration::from_secs(6);
const SECOND_ASK: Duration = Duration::from_secs(30);

/// Why a shell gave no answer at all, which is not the same as an answer of nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// The shell could not be started.
    NotStarted,
    /// The shell was started and was not done in the time it was given: it was ended with what it had started.
    TimedOut,
}

/// A shell that gave no answer: why, and what it said before it was ended (a shell that ran out of time has said some of what it has).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NoAnswer {
    pub why: Why,
    pub said: String,
}

/// What a login shell has of the programs that it was asked for. `unanswered` says why the ask did not end by the shell's own word; `found` is then what it said before that, and a name that is not
/// in it is not known to be missing: what was known before is kept (`over`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ShellHas {
    pub found: HashSet<String>,
    /// Where the shell says some of them are, by name: a program has a way from the root, and an alias or a function has none, so a name may be in `found` and not here.
    pub ways: HashMap<String, PathBuf>,
    pub unanswered: Option<Why>,
}

impl ShellHas {
    /// A shell that said it all and gave no way (what the tests make an answer of).
    #[cfg(any(test, test_support))]
    fn answered(found: HashSet<String>) -> ShellHas {
        ShellHas { found, ..ShellHas::default() }
    }

    /// Whether the shell ended by its own word: what it did not name is missing.
    pub fn complete(&self) -> bool {
        self.unanswered.is_none()
    }

    /// What is known of the shell's programs once it has said this: its answer, in place of what was known, where it was asked to the end; else what was known, with what it said before it was
    /// ended added, so that a shell that is slow does not take back what it said the time before.
    pub fn over(self, known: &HashSet<String>) -> HashSet<String> {
        if self.complete() { self.found } else { known.union(&self.found).cloned().collect() }
    }
}

/// Asks the user's own shell, which knows the PATH a terminal would have:
/// version managers and profile scripts are applied there and nowhere else.
/// Slow (it starts a login shell), so it runs off the main thread. A shell that was not done in time is asked once more (`ask_login_shell_patiently`); the set is empty where it was not done then either.
pub fn ask_login_shell(binaries: &[String]) -> HashSet<String> {
    ask_login_shell_patiently(binaries).found
}

/// `ask_login_shell` that says whether the shell answered: the page that shows what is installed keeps what it knew while the shell is silent, and does not take the silence for an agent that was removed.
pub fn ask_login_shell_patiently(binaries: &[String]) -> ShellHas {
    let Some(shell) = crate::os_paths::login_shell_path() else {
        return ShellHas::default();
    };
    let has = ask_shell_patiently(&shell, binaries, FIRST_ASK, SECOND_ASK);
    // What the person's own shell found by its way is kept, so that every lookup that follows finds the program by that way (`search_dirs`), and so that the program of a card is the copy that the shell
    // runs (`copies`). Not in a test: its shell is the one of the computer that runs it, and what it says must not be found by the tests that run beside this one.
    #[cfg(not(any(test, test_support)))]
    keep_ways(binaries, &has);
    has
}

/// The folders that the person's own login shell said programs are in, which no folder of `search_dirs` names: what a version manager, a startup file or a package manager of its own puts on the
/// PATH of a terminal and on no other. Asked for once a session and kept (`keep_ways`), so that a program that only the shell finds is found by its way like any other, and is asked its version and
/// whether it is signed in, which a name alone could not be.
static SHELL_DIRS: std::sync::Mutex<Vec<PathBuf>> = std::sync::Mutex::new(Vec::new());

/// `kept` and the folders of `ways` it has not: each folder once, in the order of the programs' names, so that two asks that say the same leave the same list. A way that is not named from the
/// root is none (`path_dirs` says why).
fn add_ways(kept: &mut Vec<PathBuf>, ways: &HashMap<String, PathBuf>) {
    let mut names: Vec<&String> = ways.keys().collect();
    names.sort();
    for name in names {
        if let Some(dir) = ways[name].parent().filter(|dir| dir.is_absolute())
            && !kept.iter().any(|known| known == dir)
        {
            kept.push(dir.to_path_buf());
        }
    }
}

/// Keeps what the shell said when it was asked about `asked`: the folders of what it found (`SHELL_DIRS`), and for each program of a card the copy that it runs (`copies::keep`).
#[cfg(not(any(test, test_support)))]
fn keep_ways(asked: &[String], has: &ShellHas) {
    if let Ok(mut kept) = SHELL_DIRS.lock() {
        add_ways(&mut kept, &has.ways);
    }
    copies::keep(asked, has);
}

/// The folders that the shell has said programs are in so far.
fn shell_dirs() -> Vec<PathBuf> {
    SHELL_DIRS.lock().map(|kept| kept.clone()).unwrap_or_default()
}

/// `dirs`, and after them the folders that the shell has said programs are in since `dirs` was made, each once: what a window that was given its places when it began takes to find the copy that the shell
/// said afterwards (`copies`).
pub fn with_shell_dirs(dirs: &[PathBuf]) -> Vec<PathBuf> {
    let mut all = dirs.to_vec();
    for dir in shell_dirs() {
        if !all.contains(&dir) {
            all.push(dir);
        }
    }
    all
}

/// The ask of `ask_shell_once` with `first` to answer, and, when the shell was not done in that time, once more with `second`; what the first said before it was ended is kept with what the second says.
pub fn ask_shell_patiently(shell: &Path, binaries: &[String], first: Duration, second: Duration) -> ShellHas {
    let has = ask_shell_once(shell, binaries, first);
    if has.unanswered != Some(Why::TimedOut) {
        return has;
    }
    let mut again = ask_shell_once(shell, binaries, second);
    again.found.extend(has.found);
    for (name, way) in has.ways {
        again.ways.entry(name).or_insert(way);
    }
    again
}

/// `ask_login_shell` for the shell that the caller names: the person's login shell, or the stand-in of a test (the environment is a
/// process's, shared by every test that runs beside this one, so a test never sets `SHELL`). Asked once, with `FIRST_ASK`: a shell that was not done is told as one that has none of them.
/// Nothing but the tests of the asks asks it so: what runs asks `shell_has` or `ask_login_shell_patiently`.
#[cfg(any(test, test_support))]
pub fn ask_shell(shell: &Path, binaries: &[String]) -> HashSet<String> {
    ask_shell_once(shell, binaries, FIRST_ASK).found
}

/// Whether `shell` has `program`, asked as the list of agents asks (`ask_login_shell_patiently`): a shell that is slow to start when the Mac has just begun or is busy is asked once more with
/// time to spare, and is not taken for a shell that has none. The read of an agent's models through the login shell (`models_probe::by_login_shell`) asks so too.
pub fn shell_has(shell: &Path, program: &str) -> bool {
    shell_has_within(shell, program, FIRST_ASK, SECOND_ASK)
}

/// `shell_has` with the time of each ask given, for a test that cannot wait six seconds and then thirty.
pub fn shell_has_within(shell: &Path, program: &str, first: Duration, second: Duration) -> bool {
    ask_shell_patiently(shell, &[program.to_string()], first, second).found.contains(program)
}

/// One ask of `shell` for `binaries`, with `wait` to answer; a shell that did not end by itself is told in `unanswered`.
pub fn ask_shell_once(shell: &Path, binaries: &[String], wait: Duration) -> ShellHas {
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
        return ShellHas::default();
    }
    let list = names.join(" ");
    let script = match shell.file_name().and_then(|name| name.to_str()) {
        // `command -v` says the way of a program (`/Users/me/.bun/bin/omp`) and the word or the definition of an alias or a function, which have none: the way is told only where it starts at the root.
        Some("zsh" | "bash" | "sh" | "ksh" | "dash") => format!(
            "for c in {list}; do p=$(command -v \"$c\" 2>/dev/null) && {{ echo \"cursio-agent:$c\"; case \"$p\" in /*) echo \"cursio-way:$c:$p\";; esac; }}; done"
        ),
        Some("fish") => format!(
            "for c in {list}; type -q $c; and echo cursio-agent:$c; end"
        ),
        // Any other shell (Nushell, tcsh, elvish, xonsh ...) has none of those words, and is not skipped: it is asked with `which`.
        _ => return ask_with_which(shell, &names, wait),
    };
    has_of(login_shell_answer(shell, &script, wait), &|text| (parse_answer(text), parse_ways(text)))
}

/// What reading a shell's words gives: the names it found, and the ways it gave to some of them.
type ShellRead = (HashSet<String>, HashMap<String, PathBuf>);

/// What a shell's answer, or its silence, says of the programs: what it said is read in either case (the names it found, and the ways it gave to some of them), and the silence is told with it.
fn has_of(said: Result<String, NoAnswer>, read: &dyn Fn(&str) -> ShellRead) -> ShellHas {
    match said {
        Ok(text) => {
            let (found, ways) = read(&text);
            ShellHas { found, ways, unanswered: None }
        }
        Err(none) => {
            let (found, ways) = read(&none.said);
            ShellHas { found, ways, unanswered: Some(none.why) }
        }
    }
}

/// The agents that a shell whose words are not known has. Each is asked as `which NAME`, which nu, tcsh, elvish and xonsh all take (and
/// `which` of the system is there for any other), the statements one after the other with a semicolon; what the shell prints is read for
/// the one thing that counts (`way_map`), whatever the shell makes of it. A shell that has no flag for a login (elvish) fails on `-l -i` and
/// prints nothing: then the same question is put with `-c` alone. A shell that was not done in time is not asked a second way: it is told as it was.
fn ask_with_which(shell: &Path, names: &[&str], wait: Duration) -> ShellHas {
    let script = names.iter().map(|name| format!("which {name}")).collect::<Vec<_>>().join("; ");
    let read = |text: &str| {
        let ways = way_map(text, names);
        (ways.keys().cloned().collect(), ways)
    };
    let first = has_of(login_shell_answer(shell, &script, wait), &read);
    if !first.found.is_empty() || first.unanswered.is_some() {
        return first;
    }
    has_of(shell_output(shell, &["-c"], &script, wait), &read)
}

/// Which of `names` a shell's answer to `which` gives a way to, and the way: a word that starts at the root, ends in the name, and is a program that is
/// there (`/opt/homebrew/bin/claude`). A shell may say it as a line, in a table with borders (nu), or in a line of words with the way among
/// them, and a startup file may say anything; a word that is a folder's, ends in another name or is not a program on this computer is not it. The first way that is said for a name stands.
fn way_map(text: &str, names: &[&str]) -> HashMap<String, PathBuf> {
    let mut ways = HashMap::new();
    for word in text
        .split(|ch: char| ch.is_whitespace() || matches!(ch, '\u{2502}' | '\u{2503}' | '|' | '"' | '\'' | '(' | ')' | ',' | ';'))
        .filter(|word| word.starts_with('/') && !word.ends_with('/'))
    {
        let Some(name) = Path::new(word).file_name().and_then(|name| name.to_str()) else { continue };
        if names.contains(&name) && crate::os_fs::is_executable(Path::new(word)) {
            ways.entry(name.to_string()).or_insert_with(|| PathBuf::from(word));
        }
    }
    ways
}

/// The ways that the lines of a shell's answer carry (`cursio-way:NAME:WAY`, which a POSIX shell prints after the `cursio-agent:NAME` of a program that has a way from the root): only a way
/// that starts at the root and is a program on this computer, the first for a name. Only the lines that carry the marker count, as for the names (`parse_answer`).
fn parse_ways(text: &str) -> HashMap<String, PathBuf> {
    let mut ways = HashMap::new();
    for line in text.lines() {
        let Some((name, way)) = line.trim().strip_prefix("cursio-way:").and_then(|rest| rest.split_once(':')) else { continue };
        let way = Path::new(way.trim());
        if !name.is_empty() && way.is_absolute() && crate::os_fs::is_executable(way) {
            ways.entry(name.to_string()).or_insert_with(|| way.to_path_buf());
        }
    }
    ways
}

/// What a script prints when the user's own login shell runs it, as a
/// terminal's would be started; what it said before the time ran out, or nothing, if it is not done in time (`login_shell_answer` tells the two apart).
pub fn login_shell_output(shell: &Path, script: &str, wait: Duration) -> String {
    login_shell_answer(shell, script, wait).unwrap_or_else(|none| none.said)
}

/// `login_shell_output` for a question whose silence would be taken for an answer of nothing: when the shell is not done in `first`, it is asked once more with `second`, and what it says then is the answer.
pub fn login_shell_patiently(shell: &Path, script: &str, first: Duration, second: Duration) -> String {
    match login_shell_answer(shell, script, first) {
        Err(NoAnswer { why: Why::TimedOut, .. }) => login_shell_output(shell, script, second),
        other => other.unwrap_or_else(|none| none.said),
    }
}

/// What a script prints when the user's own login shell runs it: `Ok` with what it said (nothing is an answer, a shell that had nothing to say), `Err` for a shell that did not start or was not done in time,
/// with what it said before it was ended.
pub fn login_shell_answer(shell: &Path, script: &str, wait: Duration) -> Result<String, NoAnswer> {
    shell_output(shell, &crate::os_shell::login_args(shell), script, wait)
}

/// What a script prints when `shell` runs it with `flags` before it (the last of them is the one that takes the script, `-c`): `Ok` when the shell ended by itself, whatever it said and however it ended;
/// `Err(NotStarted)` when it does not start and `Err(TimedOut)` when it is not done in `wait`, where it is ended with all that it started.
fn shell_output(shell: &Path, flags: &[&str], script: &str, wait: Duration) -> Result<String, NoAnswer> {
    let mut command = crate::os_exec::command(shell);
    command
        .args(flags)
        .arg(script)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .env("TERM", "dumb");
    // A shell with no terminal of its own cannot disturb ours.
    crate::os_process::lead_session(&mut command);
    let Ok(mut child) = command.spawn() else {
        return Err(NoAnswer { why: Why::NotStarted, said: String::new() });
    };
    let group = child.id() as crate::os_process::Pid;
    let drain = child.stdout.take().map(|stdout| crate::pipe_drain::Drain::start(stdout, MOST_SHELL_SAYS));
    let deadline = Instant::now() + wait;
    let mut out_of_time = false;
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(25));
            }
            _ => {
                out_of_time = true;
                // What the shell started in the time it had (a `curl`, a version manager) holds the pipe after the shell is gone: the whole group goes, or the reader waits for it.
                let _ = crate::os_process::kill_hard_group(group);
                let _ = child.kill();
                let _ = child.wait();
                break;
            }
        }
    }
    let said = match drain {
        // The shell has ended, and so has the pipe unless a program that its startup files left running holds it: such a program is no part of the answer, and the answer is what came.
        Some(drain) => {
            let (said, ended) = drain.finish(crate::pipe_drain::GRACE);
            if !ended {
                let _ = crate::os_process::kill_hard_group(group);
            }
            String::from_utf8_lossy(&said).into_owned()
        }
        None => String::new(),
    };
    if out_of_time { Err(NoAnswer { why: Why::TimedOut, said }) } else { Ok(said) }
}

/// The most of what a shell says that is kept: a startup file that prints without end is read to the end of its time and let go.
const MOST_SHELL_SAYS: usize = 8 << 20;

// ---- Codex and its shared server ----------------------------------------------

/// Codex's commands that are not a session in a terminal.
const CODEX_OTHER: &[&str] = &[
    "exec", "e", "review", "login", "logout", "mcp", "plugin", "app-server", "remote-control", "app",
    "completion", "update", "doctor", "sandbox", "debug", "apply", "a", "queue", "archive", "delete",
    "migrate-rollouts", "unarchive", "cloud", "exec-server", "features", "help", "agents",
];

/// Whether a line is a single command, with no pipe, list, redirection,
/// group or background in it: whatever of that there is is in quotes. (`Terminal::folder_while_agent` asks it of the line a pane was made with: nothing
/// in such a line can have moved the shell it is typed into.)
pub fn one_simple_command(line: &str) -> bool {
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
        if crate::os_paths::last_part(word) != "codex" {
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
/// remembered for a few minutes. The one who wants the answer is a pane that
/// is being started, and a login shell may take its whole eight seconds: the
/// ask is made by a thread of its own, the last answer is given at once while
/// the next is found, and only the very first answer is waited for.
pub fn codex_has_no_daemon() -> bool {
    static ANSWER: remembered::Remembered = remembered::Remembered::new();
    ANSWER.get(Duration::from_secs(300), Duration::from_secs(10), ask_for_no_daemon)
}

/// The ask itself: `codex --help`, through the person's login shell, for the flag.
fn ask_for_no_daemon() -> bool {
    crate::os_paths::login_shell_path().is_some_and(|shell| {
        let script = match shell.file_name().and_then(|name| name.to_str()) {
            Some("zsh" | "bash" | "sh" | "ksh" | "dash" | "fish") => {
                "codex --help 2>/dev/null | grep -q -e --no-daemon && echo cursio-codex:no-daemon"
            }
            _ => return false,
        };
        login_shell_output(&shell, script, Duration::from_secs(8))
            .lines()
            .any(|line| line.trim() == "cursio-codex:no-daemon")
    })
}

/// The flag (with its trailing space, or `""` for a positional argument) with which an agent's own
/// terminal program takes its first prompt on the command line, or `None` when it has none. It is the word of the card of the program
/// (`initial_prompt_flag`), so that the two cannot differ and a card that is added needs no line here.
pub fn first_words_flag(program: &str) -> Option<&'static str> {
    if program.is_empty() {
        return None;
    }
    crate::vendors::all().iter().map(|vendor| vendor.spec()).find(|spec| spec.tui_binary == program)?.initial_prompt_flag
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

pub mod publication;
pub mod recovery;
mod manager_dirs;
mod node_dirs;
mod remembered;
pub mod copies;
pub mod kept_programs;
pub use kept_programs::{Seen, kept_find, kept_there, kept_way};
#[cfg(test)]
mod kept_answer_tests;
#[cfg(all(test, feature = "offscreen"))]
mod dsh_screen_tests;
#[cfg(all(test, feature = "offscreen"))]
mod dsh_remote_tests;
#[cfg(test)]
mod build_name_tests;
#[cfg(test)]
mod way_to_tests;
// Where an agent opens when a door names no form, and the row of the palette in that form.
#[cfg(test)]
mod opens_in_tests;
#[cfg(test)]
mod this_program_tests;
#[cfg(test)]
mod spaced_program_tests;
#[cfg(test)]
mod other_shell_tests;
// The ask of the login shell is answered in the shell's time, not in the time of a program that its startup files left running on the same pipe.
#[cfg(test)]
mod login_shell_pipe_tests;
#[cfg(test)]
mod known_tests;
#[cfg(test)]
mod thread_tools_tests;
#[cfg(test)]
mod thread_has_tools_tests;
#[cfg(test)]
mod own_names_tests;
#[cfg(test)]
mod droid_rows_tests;
#[cfg(test)]
mod first_words_tests;
#[cfg(test)]
mod chat_cell_tests;
#[cfg(test)]
mod extra_folders_tests;
#[cfg(test)]
mod held_rows_tests;
#[cfg(test)]
mod node_dirs_tests;
#[cfg(test)]
mod ways_tests;
#[cfg(test)]
mod shell_ways_tests;
#[cfg(test)]
mod same_agent_tests;
#[cfg(test)]
mod present_tests;
// A shell that was too slow is told apart from one that had nothing to say, and is asked once more.
#[cfg(test)]
mod login_shell_silence_tests;
// A pane that is being started is given the last answer of the ask of a slow shell at once, and does not wait for the next.
#[cfg(test)]
mod remembered_tests;
// The places that bun, cargo, nvm, nix and MacPorts keep a program in beyond the usual folders.
#[cfg(test)]
mod manager_places_tests;
// The door of every card on a PC, read in four cells: where its program is found, what is typed for it in each shell, where its folder is, and what a person is shown to get it.
#[cfg(test)]
mod doors_windows_tests;
// A press is not held by a home or a program that is on a disk that does not answer: what it asks is bounded, and a question that is out is not asked again.
#[cfg(test)]
mod bounded_presses_tests;
// Two copies of one agent's program in two folders: which of them each part of Cursio takes, beside the one that the person's own shell runs.
#[cfg(test)]
mod copies_tests;
// The rule that picks the copy (`copies.rs`): the shell's where the folders have it, the order of the folders where not, and what is kept of the shell's word.
#[cfg(test)]
mod copy_rule_tests;
// One copy named two ways on a PC (a capital, the long form, a separator) is one copy, and two copies that are named alike are two: the rule that asks whether a copy is still the selected one.
#[cfg(test)]
mod copy_alias_tests;
// The prefix that the person's own `.npmrc` says, as a PC writes the file: with the mark of UTF-8, in a code page, and with a folder in Cyrillic that has a space in it.
#[cfg(test)]
mod npm_prefix_tests;
// A way that a setting or a file names with a place in it, as a person copies it from `where` on a PC that has npm: the program that an ending makes of it, as the bare name is found, and no other way touched.
#[cfg(test)]
mod explicit_way_tests;
// What npm leaves for an agent on a PC (the script with no ending, `.cmd` and `.ps1`) in the folders of an account with names in Cyrillic: which of the files is the program, in what order, and what a gone entry is.
#[cfg(test)]
mod npm_places_tests;
// What `cmd` and Windows PowerShell run for a bare name, against the file that `find` picks for it: the order of the folders and of the endings, the shims of npm, the folder that a shell is in, and the copy that is told once.
#[cfg(all(test, windows))]
mod shell_search_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::AgentConfig;
    use crate::sessions::Product;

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
    fn a_command_that_starts_a_chat_names_the_tools_of_the_chat_among_cursios_own_words() {
        let chat = "\"$CURSIO_BIN\" acp --name \"Claude Code (chat)\" -- npx -y @agentclientprotocol/claude-agent-acp\r";
        assert_eq!(
            with_chat_tools(chat, ChatTools::Panes),
            "\"$CURSIO_BIN\" acp --name \"Claude Code (chat)\" --tools panes -- npx -y @agentclientprotocol/claude-agent-acp\r"
        );
        for (level, word) in [(ChatTools::Read, "read"), (ChatTools::Panes, "panes"), (ChatTools::All, "all")] {
            let given = with_chat_tools("cursio acp --approve read -- gemini --experimental-acp", level);
            assert_eq!(given, format!("cursio acp --approve read --tools {word} -- gemini --experimental-acp"));
            // Said so, it is read as what it says: Cursio's word, and not the agent's.
            assert_eq!(acp_command_of(&given), Some("gemini --experimental-acp"));
        }
        // A chat that goes back to a session.
        assert_eq!(
            with_chat_tools("\"$CURSIO_BIN\" acp --name \"omp\" --resume abc-123 -- omp acp", ChatTools::All),
            "\"$CURSIO_BIN\" acp --name \"omp\" --resume abc-123 --tools all -- omp acp"
        );
        // None is the command as it was; so is a command that is not a chat, and a chat that names its tools already
        // (and what the agent is run with is not its to say).
        for (command, level) in [
            (chat, ChatTools::None),
            ("claude --resume\r", ChatTools::All),
            ("codex", ChatTools::Panes),
            ("echo cursio acp -- x", ChatTools::Panes),
            ("cursio acp --tools read -- agent", ChatTools::All),
            ("cursio acp", ChatTools::All),
            ("cursio acp --list", ChatTools::All),
            ("", ChatTools::All),
        ] {
            assert_eq!(with_chat_tools(command, level), command, "{command:?}");
        }
        let said = with_chat_tools("cursio acp -- agent --tools none", ChatTools::Read);
        assert_eq!(said, "cursio acp --tools read -- agent --tools none");
        // Every chat that Cursio starts the known agents as takes it, and the agent is run as it was.
        let agents = candidates(&Config::default());
        let chats: Vec<String> = agents
            .iter()
            .flat_map(|agent| [Some(agent.command.clone()), agent.twin.clone()])
            .flatten()
            .filter(|command| form_of(command) == Form::Chat)
            .collect();
        assert!(chats.len() >= 4, "{chats:?}");
        for command in chats {
            let given = with_chat_tools(&command, ChatTools::All);
            assert_eq!(acp_command_of(&given), acp_command_of(&command), "{command}");
            assert!(given.contains(" --tools all -- "), "{given}");
            assert_eq!(form_of(&given), Form::Chat);
        }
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
        assert!(available(&agents, &with, true).iter().any(|agent| agent.name == "dsh"));
        assert!(!available(&agents, &without, true).iter().any(|agent| agent.name == "dsh"));
        // The others are what they are called.
        for (name, program) in [("omp", "omp"), ("pi", "pi"), ("OpenCode", "opencode")] {
            let agent = agents.iter().find(|agent| agent.name == name).unwrap();
            assert_eq!((agent.binaries(), agent.needs()), (vec![program], Some(program)), "{name}");
        }
    }

    #[test]
    fn an_agent_that_can_be_started_two_ways_is_spoken_of_by_one_name() {
        assert_eq!(plain("omp (terminal)"), "omp");
        assert_eq!(plain("Claude Code (chat)"), "Claude Code");
        assert_eq!(plain("Cursor Agent (ACP)"), "Cursor Agent");
        assert_eq!(plain("omp"), "omp");
        assert_eq!(plain("my (own) agent"), "my (own) agent");
    }

    #[test]
    fn omp_claude_code_and_codex_are_one_entry_each_with_a_chat_and_a_screen_of_their_own() {
        let agents = candidates(&Config::default());
        let by = |name: &str| agents.iter().find(|agent| agent.name == name).unwrap_or_else(|| panic!("{name}"));
        // omp is a chat, which it speaks itself, and its screen is the twin.
        assert_eq!(acp_command_of(&by("omp").command), Some("omp --mode rpc"));
        assert_eq!((by("omp").needs(), by("omp").twin.as_deref()), (Some("omp"), Some("omp")));
        assert_eq!(by("omp").binaries(), ["omp"], "what is in front of its own screen in a pane is omp");
        // Claude Code and Codex are as they were, and have a chat through the adapters of the ACP registry.
        assert_eq!((by("Claude Code").command.as_str(), by("Codex").command.as_str()), ("claude", "codex"));
        // fix153 t1: the card pins the version of the adapter (`PACKAGE@VERSION`), so the line it starts with names it.
        assert_eq!(by("Claude Code").twin.as_deref().and_then(acp_command_of), Some("npx -y @agentclientprotocol/claude-agent-acp@0.115.1"));
        assert_eq!(by("Codex").twin.as_deref().and_then(acp_command_of), Some("npx -y @agentclientprotocol/codex-acp@2.13.0"));
        assert_eq!((by("Claude Code").programs(), by("Codex").programs()), (vec!["claude", "npx"], vec!["codex", "npx"]));
        // The chat is the same as the one that a session is gone back to as, but for the session.
        for (product, name) in [
            (Product::Claude, "Claude Code"),
            (Product::Codex, "Codex"),
            (Product::Omp, "omp"),
            (Product::Pi, "pi"),
            (Product::Cursor, "Cursor Agent"),
            (Product::OpenCode, "OpenCode"),
        ] {
            let chat = product.chat(None).expect("a chat");
            let own_chat = [Some(by(name).command.as_str()), by(name).twin.as_deref()]
                .into_iter()
                .flatten()
                .find(|command| form_of(command) == Form::Chat);
            assert_eq!(own_chat, Some(chat.as_str()), "{name}");
            let resume = product.resume_as_chat("abc-123").unwrap();
            assert_eq!(resume, chat.replacen(" -- ", " --resume abc-123 -- ", 1), "{name}");
            assert!(resume.contains(&format!("--name \"{name}\"")), "{resume}");
            assert_eq!(product.terminal(None).as_deref(), Some(product.key()));
        }
        // Where only `npx` is, neither is offered: it was, as a chat, until the adapter stopped counting as the agent (an adapter fetches a copy of the agent's own program and runs it, for a
        // person who never installed the agent). Where only the agent is, its own screen; where both are, the form that is asked for, with the other one as the twin.
        let only = |programs: &[&str]| -> Vec<(String, String, bool)> {
            let found: HashSet<String> = programs.iter().map(|program| program.to_string()).collect();
            available(&agents, &found, true)
                .into_iter()
                .map(|agent| (agent.name.clone(), agent.command.clone(), agent.twin.is_some()))
                .collect()
        };
        assert_eq!(only(&["npx"]), Vec::<(String, String, bool)>::new());
        let screens = only(&["claude"]);
        assert_eq!(screens, [("Claude Code".to_string(), "claude".to_string(), false)]);
        let both = only(&["claude", "codex", "npx", "omp"]);
        assert_eq!(both.iter().map(|(name, ..)| name.as_str()).collect::<Vec<_>>(), ["Claude Code", "Codex", "omp"]);
        assert!(both.iter().all(|(.., twin)| *twin), "{both:?}");
        // The config can ask for the other form first: a chat for Claude Code, and the screen for omp.
        let config = Config::parse("acp_agents = [\"claude code\"]\nown_screen_agents = [\"OMP\"]").unwrap();
        let agents = candidates(&config);
        let by = |name: &str| agents.iter().find(|agent| agent.name == name).unwrap_or_else(|| panic!("{name}"));
        assert_eq!(form_of(&by("Claude Code").command), Form::Chat);
        assert_eq!(by("Claude Code").twin.as_deref(), Some("claude"));
        assert_eq!((by("omp").command.as_str(), by("omp").twin.as_deref().map(form_of)), ("omp", Some(Form::Chat)));
        // And the other form is what a key away starts.
        let other = by("omp").other_form().unwrap();
        assert_eq!((form_of(&other.command), other.twin.as_deref()), (Form::Chat, Some("omp")));
        assert_eq!(by("Aider").other_form(), None, "an agent that has one form has no other");
    }

    #[test]
    fn pi_is_a_screen_that_has_a_chat_through_pi_acp_and_is_only_offered_where_pi_is() {
        let agents = candidates(&Config::default());
        let pi = agents.iter().find(|agent| agent.name == "pi").unwrap();
        // Its own screen first; the chat is the twin, which the adapter of the ACP registry runs, and says pi.
        assert_eq!((pi.command.as_str(), pi.shown().as_str()), ("pi", "Terminal  \u{b7}  pi"));
        // fix153 t1: the card pins the version of the adapter (`PACKAGE@VERSION`), so the line it starts with names it.
        assert_eq!(pi.twin.as_deref().and_then(acp_command_of), Some("npx -y pi-acp@0.0.35"));
        assert!(pi.twin.as_deref().is_some_and(|twin| twin.contains("--name \"pi\"")), "{:?}", pi.twin);
        assert_eq!((pi.programs(), pi.binaries()), (vec!["pi", "npx"], vec!["pi"]));
        let chat = pi.other_form().unwrap();
        assert_eq!((form_of(&chat.command), chat.shown().as_str()), (Form::Chat, "Thread  \u{b7}  npx -y pi-acp@0.0.35"));
        assert_eq!(chat.twin.as_deref(), Some("pi"));
        // It is the chat that a session of pi is gone back to as.
        assert_eq!(Product::Pi.chat(None).as_deref(), Some(chat.command.as_str()));
        assert_eq!(Product::named("pi"), Some(Product::Pi));
        // `npx` is on most computers and pi on few: with `npx` alone it is not offered, with pi alone it is, in its own
        // screen, and with both it is one entry that has both.
        let offered = |programs: &[&str], agents: &[Agent]| {
            let found: HashSet<String> = programs.iter().map(|program| program.to_string()).collect();
            available(agents, &found, true).into_iter().find(|agent| agent.name == "pi")
        };
        assert_eq!(offered(&["npx"], &agents), None);
        assert_eq!(offered(&["claude", "codex", "npx", "omp"], &agents), None);
        let screen = offered(&["pi"], &agents).unwrap();
        assert_eq!((screen.command.as_str(), screen.twin), ("pi", None));
        let both = offered(&["pi", "npx"], &agents).unwrap();
        assert_eq!((both.command.as_str(), both.twin.as_deref().map(form_of)), ("pi", Some(Form::Chat)));
        // Asked for as a chat: that, where `npx` is as well, and else its own screen.
        let asked = candidates(&Config::parse("acp_agents = [\"pi\"]").unwrap());
        let screen = offered(&["pi"], &asked).unwrap();
        assert_eq!((screen.command.as_str(), screen.twin), ("pi", None));
        let chat = offered(&["pi", "npx"], &asked).unwrap();
        assert_eq!((form_of(&chat.command), chat.twin.as_deref()), (Form::Chat, Some("pi")));
        assert_eq!(offered(&["npx"], &asked), None);
    }

    #[test]
    fn cursor_agent_and_opencode_are_one_entry_with_both_forms_and_their_chat_is_the_same_agent_not_another() {
        let agents = candidates(&Config::default());
        for (name, program, chat) in [("Cursor Agent", "cursor-agent", "cursor-agent acp"), ("OpenCode", "opencode", "opencode acp")] {
            let entries: Vec<&Agent> = agents.iter().filter(|agent| plain(&agent.name) == name).collect();
            assert_eq!(entries.len(), 1, "{name}: `{name} (ACP)` is its other form, and not a second agent");
            let entry = entries[0];
            // Its own screen is what is started (the config's `acp_agents` and `own_screen_agents` say otherwise): the chat
            // is its twin, which Alt-Enter in the palette starts and which the agent in a pane is switched to.
            assert_eq!((entry.command.as_str(), entry.shown()), (program, format!("Terminal  \u{b7}  {program}")));
            assert_eq!(entry.twin.as_deref().and_then(acp_command_of), Some(chat), "{name}");
            assert_eq!(entry.twin.as_deref().map(form_of), Some(Form::Chat), "{name}");
            assert_eq!(entry.other_form().map(|other| other.shown()), Some(format!("Thread  \u{b7}  {chat}")));
            assert_eq!((entry.programs(), entry.binaries()), (vec![program, program], vec![program]), "{name}");
            // Both forms need the one program: where it is both are offered, and where it is not, neither.
            let here: HashSet<String> = [program.to_string()].into();
            let offered = available(&agents, &here, true).into_iter().find(|agent| agent.name == name).expect(name);
            assert!(offered.twin.is_some(), "{name}");
            assert!(available(&agents, &HashSet::new(), true).iter().all(|agent| agent.name != name), "{name}");
            // Asked for as a chat by the config: the chat first, the screen as the twin.
            let asked = candidates(&Config::parse(&format!("acp_agents = [\"{name}\"]")).unwrap());
            let first = asked.iter().find(|agent| agent.name == name).unwrap();
            assert_eq!((form_of(&first.command), first.twin.as_deref()), (Form::Chat, Some(program)), "{name}");
            // What a session is gone back to as is what that chat runs, and its own screen is the program that is in front.
            let product = Product::named(name).unwrap();
            assert_eq!(product.chat(None).as_deref(), Some(first.command.as_str()), "{name}");
            assert_eq!((product.terminal(None).as_deref(), Product::named(program)), (Some(program), Some(product)));
            assert_eq!(chat_command_of(name), Some(chat));
        }
        assert_eq!(chat_command_of("Aider"), None, "an agent that has no chat has none");
        assert_eq!(chat_command_of("Cursor Agent (ACP)"), None, "it is asked for by the agent's name");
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
        let mine = agents.iter().find(|agent| agent.binaries() == ["my-agent"]).unwrap();
        assert_eq!((mine.name.as_str(), mine.listed), ("My Agent", false));
        // What is known by name is there once, and by that name.
        assert_eq!(agents.iter().filter(|agent| agent.binaries().contains(&"claude")).count(), 1);
        assert!(agents.iter().any(|agent| agent.name == "Claude Code"));
        // It is offered where it is installed, and is followed wherever it runs.
        let with: HashSet<String> = ["my-agent".to_string()].into();
        assert!(available(&agents, &with, true).iter().any(|agent| agent.binaries() == ["my-agent"]));
        assert!(!available(&agents, &HashSet::new(), true).iter().any(|agent| agent.binaries() == ["my-agent"]));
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
            assert_eq!(binary_of(&agent.command), Some("\"$CURSIO_BIN\""), "{}", agent.name);
            let own = acp_command_of(&agent.command).unwrap();
            assert_eq!(agent.needs(), binary_of(own), "{}", agent.name);
            assert_eq!(agent.shown(), format!("Thread  \u{b7}  {own}"), "{}", agent.shown());
        }
        let gemini = over_acp.iter().find(|agent| agent.name == "Gemini CLI").unwrap();
        assert_eq!(acp_command_of(&gemini.command), Some("gemini --acp"));
        assert_eq!(gemini.needs(), Some("gemini"));
        // The ones that are not are shown as they are, by the form they are started in.
        let aider = agents.iter().find(|agent| agent.name == "Aider").unwrap();
        assert_eq!(aider.shown(), "Terminal  \u{b7}  aider");
        let pi = agents.iter().find(|agent| agent.name == "pi").unwrap();
        // fix153 t1: the card pins the version of the adapter (`PACKAGE@VERSION`), so the line it starts with names it.
        assert_eq!(pi.shown(), "Thread  \u{b7}  npx -y pi-acp@0.0.35");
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
            available(&agents, &found, true).into_iter().map(|agent| (agent.name, agent.command)).collect();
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
        let shown: Vec<Agent> = available(&agents, &found, true);
        assert_eq!(shown.iter().map(|agent| agent.name.as_str()).collect::<Vec<_>>(), ["Gemini CLI", "Cursor Agent", "Goose"]);
        assert_eq!(shown[0].shown(), "Terminal  \u{b7}  gemini");
        assert_eq!(shown[1].shown(), "Thread  \u{b7}  cursor-agent acp");
        assert_eq!(shown[2].shown(), "Thread  \u{b7}  goose acp");
        // The other form is its twin, and is what Alt-Enter starts.
        assert_eq!(shown[0].twin.as_deref().map(form_of), Some(Form::Chat));
        assert_eq!(shown[1].twin.as_deref(), Some("cursor-agent"));
        assert_eq!(shown[1].needs(), Some("cursor-agent"));
        // An agent that is only ever run over ACP is that, as it was.
        assert!(agents.iter().any(|agent| agent.name == "dsh" && acp_command_of(&agent.command).is_some()));
    }

    #[test]
    fn the_agents_that_can_be_run_either_way_are_the_ones_that_have_both() {
        let both = both_ways();
        assert!(both.len() >= 15, "{}", both.len());
        for name in &both {
            assert!(known().iter().any(|(known, command)| known == name && acp_command_of(command).is_none()), "{name}");
            let twin = format!("{name} (ACP)");
            assert!(known().iter().any(|(known, command)| *known == twin && acp_command_of(command).is_some()), "{name}");
        }
        // dsh, omp, Claude Code, Codex and pi can be run either way; dsh and omp start as a chat unless told otherwise.
        for yes in ["dsh", "omp", "Claude Code", "Codex", "pi"] {
            assert!(both.contains(&yes), "{yes}");
        }
        // What has to be installed is what the ACP form runs.
        assert_eq!(needs_over_acp("Gemini CLI"), Some("gemini"));
        assert_eq!(needs_over_acp("Mistral Vibe"), Some("vibe-acp"));
        // The adapter of Claude Code, of Codex and of pi runs the agent's own program, which is what there has to be: `npx` says nothing of it (it was `npx` for Claude Code and Codex, so a
        // computer with Node.js and neither agent was offered both).
        assert_eq!(needs_over_acp("Claude Code"), Some("claude"));
        assert_eq!(needs_over_acp("Codex"), Some("codex"));
        assert_eq!(needs_over_acp("pi"), Some("pi"));
        assert!(both_ways().iter().all(|name| needs_over_acp(name).is_some()));
        assert!(starts_as_chat(&Config::parse("acp_agents = [\"Gemini CLI\"]").unwrap(), "gemini cli"));
        assert!(!starts_as_chat(&Config::default(), "Gemini CLI"));
        // omp and dsh are chats unless told otherwise; what is asked for as a chat is one all the same.
        assert!(starts_as_chat(&Config::default(), "omp"));
        assert!(starts_as_chat(&Config::default(), "dsh"));
        assert!(!starts_as_chat(&Config::parse("own_screen_agents = [\"Omp\"]").unwrap(), "omp"));
        assert!(!starts_as_chat(&Config::parse("own_screen_agents = [\"Dsh\"]").unwrap(), "dsh"));
        assert!(starts_as_chat(&Config::parse("acp_agents = [\"omp\"]\nown_screen_agents = [\"omp\"]").unwrap(), "omp"));
        assert!(starts_as_chat_unless_told("OMP") && starts_as_chat_unless_told("dsh") && !starts_as_chat_unless_told("Codex"));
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
        assert_eq!(agents[0].twin, None);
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
        let shown: Vec<String> = available(&all, &found, true)
            .into_iter()
            .map(|agent| agent.name)
            .collect();
        assert_eq!(shown, ["Codex", "Mine"]);
    }

    #[cfg(unix)]
    #[test]
    fn programs_are_found_by_their_files() {
        let dir = std::env::temp_dir().join(format!("cursio-agents-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        crate::testkit::stage::executable(&dir.join("a-tool"), "#!/bin/sh\n");
        crate::testkit::stage::with_mode(&dir.join("not-run"), "text", 0o644);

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

    #[test]
    fn first_words_flag_covers_every_product_and_terminal_agent_that_takes_a_prompt() {
        for product in [Product::Claude, Product::Codex, Product::Omp, Product::Pi, Product::Cursor, Product::OpenCode] {
            let expected = if product == Product::OpenCode { Some("--prompt ") } else { Some("") };
            assert_eq!(first_words_flag(product.key()), expected, "{product:?}");
        }
        assert_eq!(first_words_flag("droid"), Some(""));
        assert_eq!(first_words_flag("gemini"), Some("-i "));
        // The two cards that had no word here: each says it by the program its card runs for the screen (`tui_binary`), and the list is what the line that reads a long first message from
        // a file asks (`vendors::screen_door_tests` holds the list to every card).
        assert_eq!(first_words_flag("devin"), Some("-- "), "Devin takes `devin -- \"query\"`: a bare word is a path");
        assert_eq!(first_words_flag("agy"), Some("-i "), "Antigravity takes `agy -i \"query\"`");
        assert_eq!(first_words_flag("aider"), None);
    }

    #[test]
    fn fresh_chat_command_strips_resume_and_fork_flags_before_the_separator() {
        assert_eq!(
            fresh_chat_command("\"$CURSIO_BIN\" acp --name \"Claude Code\" --resume \"sess-1\" -- npx -y @agentclientprotocol/claude-agent-acp\r"),
            Some("\"$CURSIO_BIN\" acp --name \"Claude Code\" -- npx -y @agentclientprotocol/claude-agent-acp".to_string())
        );
        assert_eq!(
            fresh_chat_command("/tmp/cursio acp --fork sess-2 --name \"omp\" -- omp acp --resume keep-agent-flag"),
            Some("/tmp/cursio acp --name \"omp\" -- omp acp --resume keep-agent-flag".to_string())
        );
        assert_eq!(fresh_chat_command("claude --resume sess-1\r"), None);
    }

    #[test]
    fn fork_asked_by_reads_the_session_and_the_message_a_chat_line_forks_and_nothing_of_the_agents_own_words() {
        let point = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef:2";
        assert_eq!(
            fork_asked_by("\"$CURSIO_BIN\" acp --name \"Claude Code\" --fork sess-2 -- npx -y @agentclientprotocol/claude-agent-acp\r"),
            Some(("sess-2", None))
        );
        let at_a_message = format!("/tmp/cursio acp --fork sess-2 --fork-point {point} --name \"omp\" -- omp acp");
        assert_eq!(fork_asked_by(&at_a_message), Some(("sess-2", Some(point))));
        // What follows the first ` -- ` is the agent's, whatever it says; a chat that forks nothing, and a line that is no chat, have none.
        assert_eq!(fork_asked_by("/tmp/cursio acp --name \"omp\" -- omp acp --fork keep-agent-flag"), None);
        assert_eq!(fork_asked_by("/tmp/cursio acp --resume sess-1 -- omp acp"), None);
        assert_eq!(fork_asked_by("pi --fork sess-2"), None);
        // The line that a pane keeps to begin a conversation again has the fork taken out, so only the line it was started with says what it forked.
        let started = "/tmp/cursio acp --fork sess-2 --name \"omp\" -- omp acp";
        assert_eq!(fresh_chat_command(started).as_deref().and_then(fork_asked_by), None);
        assert_eq!(fork_asked_by(started), Some(("sess-2", None)));
    }

    #[cfg(unix)]
    #[test]
    fn start_line_opens_a_thread_for_a_plain_known_agent_and_runs_anything_else_as_given() {
        let words = |list: &[&str]| list.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let found = |list: &[&str]| list.iter().map(|s| s.to_string()).collect::<HashSet<_>>();
        let all = found(&["pi", "claude", "codex", "omp", "opencode", "cursor-agent", "gemini", "aider", "npx"]);
        let cfg = Config::default();

        let table: &[(&[&str], &Config, &HashSet<String>, StartLine)] = &[
            (&["pi"], &cfg, &all, StartLine::Thread(acp!("pi", "npx -y pi-acp@0.0.35").into())),
            (
                &["claude"],
                &cfg,
                &all,
                StartLine::Thread(acp!("Claude Code", "npx -y @agentclientprotocol/claude-agent-acp@0.115.1").into()),
            ),
            (
                &["codex"],
                &cfg,
                &all,
                StartLine::Thread(acp!("Codex", "npx -y @agentclientprotocol/codex-acp@2.13.0").into()),
            ),
            (&["omp"], &cfg, &all, StartLine::Thread(acp!("omp", "omp --mode rpc").into())),
            (&["opencode"], &cfg, &all, StartLine::Thread(acp!("OpenCode", "opencode acp").into())),
            (&["cursor-agent"], &cfg, &all, StartLine::Thread(acp!("Cursor Agent", "cursor-agent acp").into())),
            (&["gemini"], &cfg, &all, StartLine::Thread(acp!("Gemini CLI", "gemini --acp").into())),
            // Case-insensitive match on a known agent token.
            (
                &["CLAUDE"],
                &cfg,
                &all,
                StartLine::Thread(acp!("Claude Code", "npx -y @agentclientprotocol/claude-agent-acp@0.115.1").into()),
            ),
            // Two or more words, or a single word with spaces, or flags.
            (&["claude", "--resume"], &cfg, &all, StartLine::AsGiven("claude --resume".into())),
            (&["claude --resume"], &cfg, &all, StartLine::AsGiven("claude --resume".into())),
            (&["claude", "fix the build"], &cfg, &all, StartLine::AsGiven("claude 'fix the build'".into())),
            // An agent without a Thread twin, a shell command, or a path.
            (&["aider"], &cfg, &all, StartLine::AsGiven("aider".into())),
            (&["sh", "-c", "echo hi"], &cfg, &all, StartLine::AsGiven("sh -c 'echo hi'".into())),
            (&["/usr/local/bin/claude"], &cfg, &all, StartLine::AsGiven("/usr/local/bin/claude".into())),
        ];
        for (input, config, installed_set, expected) in table {
            assert_eq!(&start_line(&words(input), config, installed_set), expected, "{input:?}");
        }

        // An agent listed in `own_screen_agents` (by name or command, in any case) runs in its own screen.
        let own_by_name = Config { own_screen_agents: vec!["claude code".into()], ..Config::default() };
        assert_eq!(start_line(&words(&["claude"]), &own_by_name, &all), StartLine::AsGiven("claude".into()));
        let own_by_cmd = Config { own_screen_agents: vec!["PI".into()], ..Config::default() };
        assert_eq!(start_line(&words(&["pi"]), &own_by_cmd, &all), StartLine::AsGiven("pi".into()));

        // Missing `npx` falls back to the agent's own screen for adapters (`claude`, `codex`, `pi`), and missing `pi` does too.
        let no_npx = found(&["pi", "claude", "codex", "omp"]);
        assert_eq!(start_line(&words(&["claude"]), &cfg, &no_npx), StartLine::AsGiven("claude".into()));
        assert_eq!(start_line(&words(&["codex"]), &cfg, &no_npx), StartLine::AsGiven("codex".into()));
        assert_eq!(start_line(&words(&["pi"]), &cfg, &no_npx), StartLine::AsGiven("pi".into()));
        assert_eq!(start_line(&words(&["omp"]), &cfg, &no_npx), StartLine::Thread(acp!("omp", "omp --mode rpc").into()));
        let only_npx = found(&["npx"]);
        assert_eq!(start_line(&words(&["pi"]), &cfg, &only_npx), StartLine::AsGiven("pi".into()));
    }
}
