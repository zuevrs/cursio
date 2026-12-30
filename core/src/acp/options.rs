use super::*;
use crate::config::ChatTools;

// ---- what is asked of it ---------------------------------------------------------------

/// What may be done without asking.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Approve {
    /// Nothing: every permission is asked of the user.
    Ask,
    /// What only looks: reading, searching, fetching, thinking.
    Read,
    /// Everything.
    All,
}

impl Approve {
    pub fn parse(word: &str) -> Option<Approve> {
        match word.trim().to_ascii_lowercase().as_str() {
            "ask" | "none" | "never" => Some(Approve::Ask),
            "read" | "reads" | "safe" => Some(Approve::Read),
            "all" | "everything" | "yes" => Some(Approve::All),
            _ => None,
        }
    }
}

/// The message of the agent that a fork is made at (`--fork-point`): the new session keeps what was said up to that message, and none of what came after it. The agent's bridge reads it from
/// `_meta.jetbrains.air.fork` of `session/fork` (Claude Code's and Codex's do, `SessionFacts::fork_at_a_message`). The message is named the way a client that kept no id of it can: by the SHA-256 of
/// its text and by how many messages before it have the very same text, which the bridge uses when no message has the id that goes with them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ForkPoint {
    /// The SHA-256 of the message's text, as 64 lower-case hex digits.
    pub fingerprint: String,
    /// Which of the messages that have that very text it is, counting from the first one (1 for the first), as the bridge counts them on the branch of the message.
    pub occurrence: usize,
}

impl ForkPoint {
    /// The point as the line that starts the Thread says it: `--fork-point FINGERPRINT:OCCURRENCE`.
    pub fn flag_word(&self) -> String {
        format!("{}:{}", self.fingerprint, self.occurrence)
    }

    /// The point that a word of the line names, or none for a word that is not one: 64 hex digits, a colon and a whole number that is not 0.
    pub fn from_flag_word(word: &str) -> Option<ForkPoint> {
        let (fingerprint, occurrence) = word.split_once(':')?;
        if fingerprint.len() != 64 || !fingerprint.chars().all(|c| c.is_ascii_hexdigit()) {
            return None;
        }
        let occurrence: usize = occurrence.parse().ok().filter(|occurrence| *occurrence > 0)?;
        Some(ForkPoint { fingerprint: fingerprint.to_ascii_lowercase(), occurrence })
    }
}

#[derive(Debug)]
pub struct Options {
    /// The agent: the program and what it is run with.
    pub command: Vec<String>,
    pub cwd: PathBuf,
    pub approve: Approve,
    /// What to begin with.
    pub prompt: Option<String>,
    /// Answer the prompt and end, with a code that says how it went.
    pub once: bool,
    pub auth: Option<String>,
    /// What it is called, where the agent's own name for itself is not wanted.
    pub name: Option<String>,
    /// Show what it thinks as it goes.
    pub thoughts: bool,
    /// A person is there: keys one at a time, a line to edit, a list to
    /// choose from. Without, lines are read and nothing is asked.
    pub interactive: bool,
    pub color: bool,
    pub width: usize,
    /// Say what happens in words that a window can read (see `chat`), beside
    /// the screen: for a pane of Cursio, which asks for them by being one.
    pub chat: bool,
    /// A session of the agent's to go back to, by the id the agent gave it, instead of beginning one.
    pub resume: Option<String>,
    /// A session of the agent's to make another from (`session/fork`), by the id the agent gave it, instead of beginning one: the chat
    /// goes on in the session that the agent makes of it, with what was said in it shown again. For the agents that say they can.
    pub fork: Option<String>,
    /// The message of the session to fork at (`--fork-point`, with `--fork`): the fork keeps the history up to it and no more (`ForkPoint`). None forks the whole session, as it always did.
    pub fork_at: Option<ForkPoint>,
    /// Ask the agent which sessions it has in the folder, say them as one JSON array, and end (see `list`).
    pub list: bool,
    /// How many of Cursio's tools the agent is given (`--tools`): none, unless it is asked.
    pub tools: ChatTools,
    /// The tool servers that go in the requests that begin a session or go back to one: what `tools` comes to for the
    /// program that runs (see `tools::servers_here`). Where it is set, and not by `parse_args`, is `cli::command`.
    pub mcp_servers: Vec<McpServerSpec>,
    /// Whether the turns keep checkpoints (see `checkpoint`): asked at each turn, with the folder the chat works in (a project may say
    /// its own), so that the switch in Settings reaches a chat that is open. None, which is what a program that nobody set it for and
    /// the tests have, is never. Where it is set, and not by `parse_args`, is `cli::command`.
    pub checkpoints: Option<fn(&Path) -> Option<crate::checkpoint::Limits>>,
    /// Drive `omp --mode rpc` over JSON-lines stdio instead of ACP JSON-RPC (`--omp-rpc`, or when `omp --mode rpc` is given).
    pub omp_rpc: bool,
    /// A SIDE (`--side ID=VALUE`, see `chat_ui/side`): the chat goes on in a fork of a session (`--fork`), or in a session of its own that is new (a review by
    /// another agent, `chat_ui/reviewer`: no session of the Thread's is forked, the brief carries what it needs), and only reads. As soon as the session is up
    /// the setting `ID` is changed to `VALUE` (the mode of the agent in which it changes nothing), and nothing that is said is sent to the agent until it
    /// has taken that; if it does not, or has no such value, the chat ends and says so. The session that a fork makes is not gone back to, so none of
    /// what was said in the Thread it was forked from is told again, and a fork that makes no session is no reason to begin another one.
    pub side: Option<(String, String)>,
    /// Tell the agent that this program runs commands for it (`--client-terminal`: ACP `clientCapabilities.terminal`, which `engine::client_terminal`
    /// answers). A spike of fix188 (t3): no card turns it on, so only a stand-in that is run with the flag is ever told.
    pub client_terminal: bool,
    /// How many times the usual wait for `initialize` the agent is given, because the computer it starts on is busy (`computer_load::start_factor`): 1 is the usual wait and
    /// `computer_load::MOST_START_FACTOR` the most. It is read once, where the program that runs the Thread begins (`cli::command`), and carried here, so that the engine never asks the
    /// computer anything and every test, replay and recording of it keeps the usual wait: `parse_args` leaves it 1.
    pub start_factor: u32,
    /// The Thread's own record says that nobody ever spoke in the session that `--resume` goes back to (`--unspoken`, which the window puts on the line that brings a Thread back, from `SavedAgent::spoken`). An agent
    /// that only resumes a session (`session/resume`) tells nothing of what was said in it, so the wire cannot say that nothing was: this does, and the session is then one that was made and never spoken to
    /// (`Engine::resumed_unprompted`), which is still owed the briefing and the standing instructions of a first turn.
    pub unspoken: bool,
}

thread_local! {
    static PARSED_MODEL: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}

pub fn remember_parsed_model(model: Option<String>) {
    PARSED_MODEL.with(|cell| *cell.borrow_mut() = model);
}

pub fn take_parsed_model() -> Option<String> {
    PARSED_MODEL.with(|cell| cell.borrow_mut().take())
}

thread_local! {
    /// The effort and the mode that a start by a profile asks for (`--effort`, `--mode`, `profiles.rs`), kept as the model is: beside the options, so that
    /// no list of `Options` that a test writes out has to grow. The engine takes each once its session is up (`apply_initial_choice`).
    static PARSED_TASK_EDIT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static PARSED_CHOICES: std::cell::RefCell<(Option<String>, Option<String>)> = const { std::cell::RefCell::new((None, None)) };
}

pub fn remember_parsed_choices(effort: Option<String>, mode: Option<String>) {
    PARSED_TASK_EDIT.with(|cell| cell.set(false));
    PARSED_CHOICES.with(|cell| *cell.borrow_mut() = (effort, mode));
}

/// Only the start of a delegated edit can negotiate the id of its preset with the installed adapter.
pub(super) fn take_task_edit() -> bool {
    PARSED_TASK_EDIT.with(|cell| cell.replace(false))
}

/// The effort and the mode asked for, and none from then on.
pub fn take_parsed_choices() -> (Option<String>, Option<String>) {
    PARSED_CHOICES.with(|cell| std::mem::take(&mut *cell.borrow_mut()))
}

thread_local! {
    /// The folders that a start line gives the agent besides the one it works in (`--add-dir`, `agents::with_extra_folders`), kept beside the options as the model and the choices are.
    /// The engine takes them when it is made and tells them to an agent that lists `additionalDirectories` (`engine/session.rs`, `with_extra_dirs`).
    static PARSED_DIRS: std::cell::RefCell<Vec<PathBuf>> = const { std::cell::RefCell::new(Vec::new()) };
}

pub fn remember_parsed_dirs(dirs: Vec<PathBuf>) {
    PARSED_DIRS.with(|cell| *cell.borrow_mut() = dirs);
}

/// The folders asked for on the line, and none from then on.
pub fn take_parsed_dirs() -> Vec<PathBuf> {
    PARSED_DIRS.with(|cell| std::mem::take(&mut *cell.borrow_mut()))
}

/// The folders asked for on the line, left where they are for the engine (`take_parsed_dirs`): the start of an agent that takes them by a flag of its own reads them first.
pub fn parsed_dirs() -> Vec<PathBuf> {
    PARSED_DIRS.with(|cell| cell.borrow().clone())
}

thread_local! {
    /// The ids of the folders that a Project keeps, which the line asks for (`--project-folder ID`, `project_folders::start`): kept beside the options as the folders of `--add-dir` are. The engine takes them
    /// when it is made and resolves them against the file and the disk each time it begins a session (`engine/said.rs`, `project_dirs_now`): the line never carries a place for them.
    static PARSED_PROJECT_FOLDERS: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
    /// What the start of an agent that takes folders on its own line (omp) gave of them and held back, for the engine that is made after the start (`cli::command_with_project_flags`).
    static FLAGGED_PROJECT_FOLDERS: std::cell::RefCell<Option<crate::project_folders::reach::Told>> = const { std::cell::RefCell::new(None) };
}

pub fn remember_parsed_project_folders(ids: Vec<String>) {
    PARSED_PROJECT_FOLDERS.with(|cell| *cell.borrow_mut() = ids);
}

/// The ids asked for on the line, and none from then on.
pub fn take_parsed_project_folders() -> Vec<String> {
    PARSED_PROJECT_FOLDERS.with(|cell| std::mem::take(&mut *cell.borrow_mut()))
}

/// The ids asked for on the line, left where they are for the engine: the start of an agent that takes folders by a flag of its own reads them first.
pub fn parsed_project_folders() -> Vec<String> {
    PARSED_PROJECT_FOLDERS.with(|cell| cell.borrow().clone())
}

pub fn remember_flagged_project_folders(told: Option<crate::project_folders::reach::Told>) {
    FLAGGED_PROJECT_FOLDERS.with(|cell| *cell.borrow_mut() = told);
}

/// What the start of the agent's program gave of the folders, and none from then on.
pub fn take_flagged_project_folders() -> Option<crate::project_folders::reach::Told> {
    FLAGGED_PROJECT_FOLDERS.with(|cell| cell.borrow_mut().take())
}

/// The words that start an agent, with `flag=FOLDER` added for each folder in `dirs` that the words do not name already (`--add-dir /a` and `--add-dir=/a` both name `/a`). The words are a
/// list for the program and not a line for a shell, so a folder with a blank in its name is one word. It is for an agent that lists no `additionalDirectories` but has the flag in its own
/// `--help` (`session_reach::SessionReach::folder_flag`): it works in the folders from its first moment, where the protocol's field tells an agent that is already up.
pub fn with_folder_flag(command: &[String], flag: &str, dirs: &[PathBuf]) -> Vec<String> {
    let mut words = command.to_vec();
    let named = |words: &[String], dir: &str| {
        let own = format!("{flag}={dir}");
        words.iter().enumerate().any(|(at, word)| *word == own || (word == flag && words.get(at + 1).is_some_and(|next| next == dir)))
    };
    for dir in dirs {
        let dir = dir.to_string_lossy();
        if !named(&words, &dir) {
            words.push(format!("{flag}={dir}"));
        }
    }
    words
}

/// What the line says of a warm adapter (`warm.rs`, `build226`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WarmWord {
    /// `--warm`: this program holds the adapter and says `initialize` to it and nothing else, for a Thread to take.
    Hold,
    /// `--warm-take SOCKET`: the first start of the agent may take the adapter that is held at this socket, where it is the one this Thread would have started.
    Take(PathBuf),
}

thread_local! {
    /// The warm word of the line, kept beside the options as the model is, so that no list of `Options` that a test writes out has to grow.
    static PARSED_WARM: std::cell::RefCell<Option<WarmWord>> = const { std::cell::RefCell::new(None) };
}

pub fn remember_parsed_warm(word: Option<WarmWord>) {
    PARSED_WARM.with(|cell| *cell.borrow_mut() = word);
}

/// The warm word the line had, and none from then on.
pub fn take_parsed_warm() -> Option<WarmWord> {
    PARSED_WARM.with(|cell| cell.borrow_mut().take())
}

thread_local! {
    /// Whether the line said `--held` (the window holds every row of the session that `--resume` goes back to), kept beside the options as the model is, so that no list of `Options` that a test writes
    /// out has to grow. The preview, which is begun before the engine, looks at it (`parsed_held`); the engine takes it when it is made (`Engine::rows_held`).
    static PARSED_HELD: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

pub fn remember_parsed_held(held: bool) {
    PARSED_HELD.with(|cell| cell.set(held));
}

/// Whether the line said `--held`, and not from then on.
pub fn take_parsed_held() -> bool {
    PARSED_HELD.with(|cell| cell.replace(false))
}

/// Whether the line said `--held`, left as it is for the engine to take.
pub fn parsed_held() -> bool {
    PARSED_HELD.with(std::cell::Cell::get)
}

#[cfg(any(test, test_support))]
impl Options {
    /// Returns the granular `ToolScope` for this session (`none`, `read`, `panes`, `browser`, `git`, `all`, or
    /// comma-separated combinations like `read,browser,git`).
    pub fn tool_scope(&self) -> super::tools::ToolScope {
        super::tools::active_scope_for(self.tools)
    }
}

/// What the config says of the checkpoints of a turn of a chat that works in `folder`, as it is now: the limits to make them within, or
/// none where `checkpoints` is off (the general switch, or the one the folder's project says). A chat keeps them unless the config says no.
pub fn checkpoints_by_config(folder: &Path) -> Option<crate::checkpoint::Limits> {
    let (config, _) = crate::config::Config::load();
    checkpoints_in(&config, folder)
}

/// The same, for a config that is in hand.
pub(super) fn checkpoints_in(config: &crate::config::Config, folder: &Path) -> Option<crate::checkpoint::Limits> {
    config.for_folder(folder).checkpoints_in_chats().then(|| crate::checkpoint::Limits::from_config(config))
}

/// Whether a turn that failed in a way that may pass is sent again by itself, as the config says it is now (`retry_failed_turns`: on unless the file
/// says not). It is asked at each failure, so that the switch of the settings reaches a Thread that is open.
pub fn retry_failed_turns_by_config() -> bool {
    let (config, _) = crate::config::Config::load();
    config.retry_failed_turns()
}

pub const USAGE: &str = "\
usage: cursio acp [options] -- AGENT [ARGS…]
       runs an agent that speaks the Agent Client Protocol, and talks with it
       here (in a pane of Cursio, it is on the rail like the agents that have a
       screen of their own, and the window shows the conversation as one:
       messages, cards for what the agent did, buttons for what it asks. The
       pane's two words, Chat and Terminal, switch between that and this screen)

  --cwd DIR           the folder it works in (default: this one)
  --approve WHAT      what it may do without asking: ask (default), read
                      (looking at things, not changing them), or all
  --prompt TEXT       what to ask it first
  --prompt-file FILE  the same, read from a file that `cursio agent start` saved for
                      it (and taken away once read): the way a worker's first
                      message reaches a Thread that is still starting
  --once              with --prompt: answer once and end; the exit code says
                      whether it went well
  --auth ID           sign in with this method first (the agent lists them
                      when it wants one)
  --name NAME         what it is called on the rail (default: what the agent
                      says it is called)
  --thoughts          show what it thinks as it goes
  --resume ID         go back to a session the agent had (by the id it gave
                      it), with what was said in it shown again, instead of
                      beginning one; for the agents that can (`loadSession`)
  --unspoken          with --resume: nothing was ever said in that session, so it
                      still gets what a first message brings
  --fork ID           make another session from one the agent had (by the id it
                      gave it) and go on in that, with what was said in it shown;
                      the first stays as it was; for the agents that say they can
                      (`session/fork`)
  --fork-point HASH:N with --fork: keep only what was said up to one message of
                      the agent, the one whose text has this SHA-256 (64 hex
                      digits) and is the Nth with that very text; for the agents
                      that read it (`_meta.jetbrains.air.fork`)
  --model MODEL       the model it starts with, if the agent offers it (a start
                      that is refused says what the agent does offer)
  --effort LEVEL      the effort it starts with, as the agent words its levels:
                      asked after the model; one it does not offer is left out,
                      it starts at its own level and a line says so
  --mode MODE         the mode it starts in (`plan`, `acceptEdits`, as the agent
                      writes the id), asked after the effort and refused with
                      the list it offers; what the mode lets it do is part of
                      what a Manager's worker asks for. A profile (`agent start
                      --profile`) is these three
  --side ID=VALUE     a side, a question asked beside a thread: with --fork it is
                      a fork of that session, without it a session of its own (a
                      review by another agent). It only reads: the setting ID
                      (`mode`) is changed to VALUE (the agent's mode that changes
                      nothing) before anything is said to it, and the chat ends
                      if the agent does not take that. What was said in the first
                      session is not shown again
  --assistant ID      use this assistant’s tool servers and Library permissions
  --tools LEVEL       give the agent of this chat Cursio's own tools (the panes,
                      other agents, the browser), through the session itself:
                      Cursio is named as a tool server in the request that begins
                      it, and nothing is written in the agent's files. LEVEL is
                      none (the default), read (looking only), panes (panes,
                      agents, browser) or all (and the screen: needs the macOS
                      permissions, `cursio screen check`). An agent that takes
                      no tools is asked again without them, and says so
  --add-dir FOLDER    give the agent this folder besides the one it works in (it may be given several), in the request that begins
                      the session, for an agent that lists `additionalDirectories`; any other agent is not told. An absolute path
  --project-folder ID ask for a folder that a Project keeps beside its own (`fld-` and 32 digits; it may be given several): it is
                      looked at each time a session begins, and given as --add-dir is only where it is still the folder that
                      was added. No place is on the line
  --list              ask the agent which sessions it has in the folder (--cwd),
                      for the agents that can say (`session/list`), and print
                      them as one JSON array on the standard output: sessionId,
                      cwd, title and updatedAt as the agent gave them, and
                      resume (the method that goes back to it); then end the
                      agent. An empty array has its reason on the error output
  --omp-rpc           drive omp via its native JSON-lines `--mode rpc` protocol
  --client-terminal   tell the agent that this program runs commands for it (`terminal/create` and the four that follow it), as a
                      child of this program in the folder it works in: a spike, which no agent is given by itself
  --warm              start the agent's adapter and say `initialize` to it, and nothing else (no session, no prompt): hold it on a
                      socket of this user's until a Thread takes it with --warm-take, and end when it does not come. It is what the
                      window starts while an agent's own screen is quiet; it never holds an agent that answers at once
  --warm-take SOCKET  take the adapter that --warm holds at SOCKET in place of starting one, when it was started as this Thread
                      would start it; in any other case start it as always
  --no-color

  cursio acp -- gemini --experimental-acp
  cursio acp --approve read --prompt 'what does this folder do?' --once -- AGENT
";

/// What `command` says on its error output when the folder that the agent is to work in is not one, or none: ONE line, in words and with nothing
/// of the usage, for the line was right and the folder is what is not (b438). A folder that is not there is said as every start in a folder
/// says it (`start_folder`); an empty one is the folder that this was run in, which is gone, and the system says why it has none.
pub fn folder_line(cwd: &Path) -> Option<String> {
    let words = if cwd.as_os_str().is_empty() {
        match std::env::current_dir() {
            Err(error) => format!("no folder to work in: {}", crate::io_words::why(&error)),
            Ok(_) => "no folder to work in".to_string(),
        }
    } else {
        crate::start_folder::is_folder(cwd, &cwd.display().to_string()).err()?
    };
    Some(format!("cursio: acp: {words}"))
}

/// The options of `cursio acp` that take the next word for their value, WHATEVER the word is: `--name --` is a name, and the `--` that stands there ends nothing. They are the arms of
/// `parse_args` that ask for a value, and a test holds the two together (`vendors::power_acp_cut_tests`).
const TAKE_A_WORD: [&str; 18] = [
    "--cwd", "--approve", "--prompt", "--prompt-file", "--auth", "--name", "--model", "--effort", "--mode", "--resume", "--fork", "--fork-point", "--side", "--tools", "--warm-take", "--add-dir",
    "--project-folder", "--assistant",
];

/// The words that follow `cursio acp`, cut where `cursio acp` cuts them (`walk_options`).
#[derive(Debug, PartialEq, Eq)]
pub struct Walked<'a> {
    /// Cursio's own options in the order that they stand, each with the word it takes; none for one that takes no word, for one whose word is missing (the line ended), and for a word
    /// that begins with a dash and is no option of Cursio's (`parse_args` refuses it).
    pub own: Vec<(&'a str, Option<&'a str>)>,
    /// Where the agent's own words begin, as a place in the words that were walked; the number of them where none do.
    pub agent_at: usize,
    /// Whether the options ended at a `--` (the agent follows it, and it is no part of the agent) and not at the first word that is no option.
    pub dashed: bool,
}

/// The words after `cursio acp`, cut into Cursio's own options and the agent's own words, the one way that the program that runs the line cuts them: an option that takes a word takes the
/// next one, whatever it is (a `--` too), a `--` that is not taken so ends the options, and where there is none the first word that is no option is the agent. Both `parse_args` and the
/// reading of a helper's start line (`vendors::power`, which a Manager's cap is held to) take their cut from here, so that a line is read as it is run: before, the reading cut the line at the
/// first word that was a `--`, whatever took it, and found no agent at all in a line with no `--`.
pub fn walk_options(words: &[String]) -> Walked<'_> {
    let mut own = Vec::new();
    let mut at = 0;
    while let Some(word) = words.get(at) {
        match word.as_str() {
            "--" => return Walked { own, agent_at: at + 1, dashed: true },
            flag if flag.starts_with('-') => {
                let taken = if TAKE_A_WORD.contains(&flag) { words.get(at + 1).map(String::as_str) } else { None };
                at += 1 + usize::from(taken.is_some());
                own.push((flag, taken));
            }
            _ => return Walked { own, agent_at: at, dashed: false },
        }
    }
    Walked { own, agent_at: words.len(), dashed: false }
}

/// The owner stays with the launch, including when the adapter reconnects.
pub(super) struct LaunchOptions {
    pub options: Options,
    pub assistant: Option<String>,
}

#[cfg(any(test, test_support))]
pub fn parse_args(args: &[String], interactive: bool, color: bool, width: usize) -> Result<Options, String> {
    parse_launch(args, interactive, color, width).map(|launch| launch.options)
}

pub(super) fn parse_launch(args: &[String], interactive: bool, color: bool, width: usize) -> Result<LaunchOptions, String> {
    let mut assistant = None;
    super::tools::remember_parsed_scope(None);
    remember_parsed_model(None);
    remember_parsed_choices(None, None);
    remember_parsed_dirs(Vec::new());
    remember_parsed_project_folders(Vec::new());
    remember_flagged_project_folders(None);
    remember_parsed_warm(None);
    remember_parsed_held(false);
    let mut added_dirs: Vec<PathBuf> = Vec::new();
    let mut project_ids: Vec<String> = Vec::new();
    let mut warm_asked: Option<WarmWord> = None;
    let mut held_asked = false;
    let mut task_edit = false;
    let mut prompt_file: Option<String> = None;
    let (mut effort_asked, mut mode_asked): (Option<String>, Option<String>) = (None, None);
    let mut options = Options {
        command: Vec::new(),
        // None where this was run in a folder that is gone: `folder_line` says so.
        cwd: std::env::current_dir().unwrap_or_default(),
        approve: Approve::Ask,
        prompt: None,
        once: false,
        auth: None,
        name: None,
        thoughts: false,
        interactive,
        color,
        width,
        chat: false,
        resume: None,
        fork: None,
        fork_at: None,
        list: false,
        tools: ChatTools::None,
        mcp_servers: Vec::new(),
        checkpoints: None,
        omp_rpc: false,
        side: None,
        client_terminal: false,
        start_factor: 1,
        unspoken: false,
    };
    // The words are cut once, as the reading of a helper's start line cuts them (`walk_options`): the options that stand before the agent, each with the word that it takes, and the agent's own
    // words after them.
    let walked = walk_options(args);
    for (arg, taken) in &walked.own {
        let value = |name: &str| -> Result<String, String> { taken.map(str::to_string).ok_or_else(|| format!("{name} wants a value")) };
        match *arg {
            "--cwd" => {
                let dir = PathBuf::from(value("--cwd")?);
                // A folder that is not there is no mistake of the line: `command` says it, alone and in words (`folder_line`), so here the
                // path is only made whole (b438).
                options.cwd = crate::os_fs::canonical(&dir).unwrap_or_else(|_| std::path::absolute(&dir).unwrap_or(dir));
            }
            "--approve" => {
                let word = value("--approve")?;
                options.approve =
                    Approve::parse(&word).ok_or_else(|| format!("`{word}` is not one of ask, read, all"))?;
            }
            "--prompt" => options.prompt = Some(value("--prompt")?),
            "--prompt-file" => prompt_file = Some(value("--prompt-file")?),
            "--auth" => options.auth = Some(value("--auth")?),
            "--name" => {
                let name = value("--name")?;
                if name.trim().is_empty() {
                    return Err("--name wants a name".to_string());
                }
                options.name = Some(name.trim().to_string());
            }
            "--model" => {
                let model = value("--model")?;
                let trimmed = model.trim();
                if trimmed.is_empty() || trimmed.chars().any(char::is_control) {
                    return Err("--model wants a model".to_string());
                }
                remember_parsed_model(Some(trimmed.to_string()));
            }
            "--effort" | "--mode" => {
                let flag = if *arg == "--effort" { "--effort" } else { "--mode" };
                let given = value(flag)?;
                // The word is kept exactly as it was said: what a Manager's helper is held to (`vendors::power` reads `--mode` from the line, word for
                // word, in the card) is what is asked of the agent, so a spelling that the one reads and the other does not is no way round it.
                if given.is_empty() || given.trim() != given || given.chars().any(char::is_control) {
                    return Err(format!("{flag} wants the word as the agent writes it, with no space around it"));
                }
                if flag == "--effort" {
                    effort_asked = Some(given);
                } else {
                    mode_asked = Some(given);
                }
            }
            "--resume" => {
                let id = value("--resume")?;
                if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | ':')) {
                    return Err(format!("`{id}` is not an id of a session"));
                }
                options.resume = Some(id);
            }
            "--fork" => {
                let id = value("--fork")?;
                if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | ':')) {
                    return Err(format!("`{id}` is not an id of a session"));
                }
                options.fork = Some(id);
            }
            "--fork-point" => {
                let word = value("--fork-point")?;
                options.fork_at = Some(ForkPoint::from_flag_word(&word).ok_or_else(|| format!("`{word}` is not a message to fork at, as in --fork-point HASH:2 (64 hex digits, a colon and a number)"))?);
            }
            "--side" => {
                let word = value("--side")?;
                let plain = |part: &str| !part.is_empty() && part.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | ':'));
                match word.split_once('=') {
                    Some((id, value)) if plain(id) && plain(value) => options.side = Some((id.to_string(), value.to_string())),
                    _ => return Err(format!("`{word}` is not a setting and its value, as in --side mode=plan")),
                }
            }
            "--assistant" => {
                let id = value("--assistant")?;
                if !crate::agents::valid_assistant_id(&id) || assistant.is_some() {
                    return Err("--assistant wants one valid assistant id".into());
                }
                assistant = Some(id);
            }
            "--tools" => {
                let word = value("--tools")?;
                let scope = super::tools::ToolScope::parse(&word)?;
                options.tools = scope.to_chat_tools();
                super::tools::remember_parsed_scope(Some(scope));
            }
            "--once" => options.once = true,
            "--unspoken" => options.unspoken = true,
            "--held" => held_asked = true,
            "--task-edit" => task_edit = true,
            "--list" => options.list = true,
            "--thoughts" => options.thoughts = true,
            "--omp-rpc" => options.omp_rpc = true,
            "--client-terminal" => options.client_terminal = true,
            "--warm" => warm_asked = Some(WarmWord::Hold),
            "--warm-take" => {
                let socket = value("--warm-take")?;
                // The word after it is the socket and not the `--` that ends the options, which an agent's own line begins with.
                if socket.is_empty() || socket.starts_with('-') {
                    return Err("--warm-take wants the socket that the adapter is held at".to_string());
                }
                warm_asked = Some(WarmWord::Take(PathBuf::from(socket)));
            }
            "--add-dir" => {
                // The protocol names the folders by absolute path (`additionalDirectories`); a word that is not one is the line's mistake, said before anything starts.
                let dir = PathBuf::from(value("--add-dir")?);
                if !dir.is_absolute() {
                    return Err(format!("`{}` is not an absolute path to a folder, as --add-dir wants", dir.display()));
                }
                if !added_dirs.contains(&dir) {
                    added_dirs.push(dir);
                }
            }
            "--project-folder" => {
                // An id and nothing else: the place of the folder is read from the file when a session begins, so a line that names a place here was not written by a window.
                let id = value("--project-folder")?;
                if !crate::project_folders::store::is_id(&id) {
                    return Err(format!("`{id}` is not the id of a folder that a Project keeps, as --project-folder wants"));
                }
                if !project_ids.contains(&id) && project_ids.len() < crate::project_folders::MOST_FOLDERS {
                    project_ids.push(id);
                }
            }
            "--no-color" => options.color = false,
            "-h" | "--help" => return Err(String::new()),
            // Every word that the walker hands over as an option begins with a dash.
            flag => return Err(format!("no option {flag}")),
        }
    }
    options.command = args[walked.agent_at..].to_vec();
    let dashed = walked.dashed;
    if options.command.is_empty() {
        return Err("which agent? it follows `--`".to_string());
    }
    // The first message may come in a file that a start made for it (`start_prompt`): it is read, and taken away, here, so that every rule below
    // sees the `--prompt` it comes to.
    if let Some(file) = prompt_file {
        if options.prompt.is_some() {
            return Err("--prompt and --prompt-file both say the first message: give one of them".to_string());
        }
        options.prompt = Some(crate::start_prompt::take(&file)?);
    }
    if options.list && (options.prompt.is_some() || options.once || options.resume.is_some() || options.fork.is_some()) {
        return Err("--list only asks which sessions there are: it takes no --prompt, --once, --resume or --fork".to_string());
    }
    if options.fork.is_some() && options.resume.is_some() {
        return Err("--fork makes a session of one, and --resume goes back to one: not both".to_string());
    }
    if options.unspoken && options.resume.is_none() {
        return Err("--unspoken says that nothing was ever said in the session that --resume goes back to: give the session to go back to too".to_string());
    }
    if held_asked && options.resume.is_none() {
        return Err("--held says that the window holds every row of the session that --resume goes back to: give the session to go back to too".to_string());
    }
    if options.fork_at.is_some() && options.fork.is_none() {
        return Err("--fork-point names the message of a --fork: give the session to fork too".to_string());
    }
    if options.fork_at.is_some() && options.side.is_some() {
        return Err("--fork-point is for a fork that goes on as a Thread: a side forks the whole session".to_string());
    }
    if options.once && options.prompt.is_none() {
        return Err("--once is for --prompt: it answers that, and ends".to_string());
    }
    // A side is a fork or a new session that is asked later: what it is asked is said to it by the window, never on the line, and a session that is gone back to
    // (`--resume`) is one that was not made to only read.
    if options.side.is_some() && (options.resume.is_some() || options.prompt.is_some() || options.once || options.list) {
        return Err("--side is a session that is asked later, a fork (--fork) or a new one: it takes no --resume, --prompt, --once or --list".to_string());
    }
    // The two are Cursio's own words, and only a line with a `--` takes them (every start that carries one is written with it). The rule is older than `walk_options`, which finds the agent
    // of a line with no `--` as well, and it is kept as it was.
    if (effort_asked.is_some() || mode_asked.is_some()) && !dashed {
        return Err("--effort and --mode are Cursio's own words: the agent follows a `--`".to_string());
    }
    // A holder says `initialize` and nothing else: no session to go back to or to ask for, no question, and no list.
    if warm_asked == Some(WarmWord::Hold)
        && (options.prompt.is_some() || options.once || options.list || options.resume.is_some() || options.fork.is_some() || options.side.is_some())
    {
        return Err("--warm holds an adapter that has been asked `initialize` and nothing else: it takes no --prompt, --once, --list, --resume, --fork or --side".to_string());
    }
    if matches!(warm_asked, Some(WarmWord::Take(_))) && options.list {
        return Err("--warm-take is for a Thread: it takes no --list".to_string());
    }
    remember_parsed_choices(effort_asked, mode_asked);
    PARSED_TASK_EDIT.with(|cell| cell.set(task_edit));
    remember_parsed_dirs(added_dirs);
    remember_parsed_project_folders(project_ids);
    remember_parsed_warm(warm_asked);
    remember_parsed_held(held_asked);
    Ok(LaunchOptions { options, assistant })
}
