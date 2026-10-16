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
    /// Ask the agent which sessions it has in the folder, say them as one JSON array, and end (see `list`).
    pub list: bool,
    /// How many of Cursio's tools the agent is given (`--tools`): none, unless it is asked.
    pub tools: ChatTools,
    /// The tool servers that go in the requests that begin a session or go back to one: what `tools` comes to for the
    /// program that runs (see `tools::servers_here`). Where it is set, and not by `parse_args`, is `cli::command`.
    pub mcp_servers: Vec<McpServerSpec>,
    /// Whether the turns keep checkpoints (see `checkpoint`): asked at each turn, so that the switch in Settings reaches a chat that is open. None, which is what a program
    /// that nobody set it for and the tests have, is never. Where it is set, and not by `parse_args`, is `cli::command`.
    pub checkpoints: Option<fn() -> Option<crate::checkpoint::Limits>>,
    /// Drive `omp --mode rpc` over JSON-lines stdio instead of ACP JSON-RPC (`--omp-rpc`, or when `omp --mode rpc` is given).
    pub omp_rpc: bool,
}

#[allow(dead_code)]
impl Options {
    /// Which `sessions::Product` this ACP session runs, if it is one of the known coding agents.
    pub fn product(&self) -> Option<crate::sessions::Product> {
        super::dialect::product_of(&self.command)
    }

    /// The native slash command or CLI invocation for `action` on this session's agent.
    pub fn native_command(&self, action: crate::sessions::NativeAction) -> Option<&'static str> {
        self.product()?.native_command(action)
    }

    /// Builds the argument list to hand off this ACP session (`Chat UI -> Native TUI`) to the agent's native TUI
    /// with 100% of the user's native flags and plugins preserved.
    pub fn tui_resume_args(&self, active_session: Option<&str>) -> Option<Vec<String>> {
        let id = active_session.or(self.resume.as_deref())?;
        self.product()?.resume_args(id, &self.command)
    }

    /// Formats the shell command to hand off this ACP session (`Chat UI -> Native TUI`) to the agent's native TUI
    /// with 100% of the user's native flags and plugins preserved.
    pub fn tui_resume_command(&self, active_session: Option<&str>) -> Option<String> {
        let id = active_session.or(self.resume.as_deref())?;
        self.product()?.resume_with_args(id, &self.command)
    }

    /// Returns the granular `ToolScope` for this session (`none`, `read`, `panes`, `browser`, `git`, `all`, or
    /// comma-separated combinations like `read,browser,git`).
    pub fn tool_scope(&self) -> super::tools::ToolScope {
        super::tools::active_scope_for(self.tools)
    }
}

/// What the config says of the checkpoints of a turn, as it is now: the limits to make them within, or none where `checkpoints` is off.
/// A chat keeps them unless the config says no.
pub fn checkpoints_by_config() -> Option<crate::checkpoint::Limits> {
    let (config, _) = crate::config::Config::load();
    config.checkpoints_in_chats().then(|| crate::checkpoint::Limits::from_config(&config))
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
  --fork ID           make another session from one the agent had (by the id it
                      gave it) and go on in that, with what was said in it shown;
                      the first stays as it was; for the agents that say they can
                      (`session/fork`)
  --tools LEVEL       give the agent of this chat Cursio's own tools (the panes,
                      other agents, the browser), through the session itself:
                      Cursio is named as a tool server in the request that begins
                      it, and nothing is written in the agent's files. LEVEL is
                      none (the default), read (looking only), panes (panes,
                      agents, browser) or all (and the screen: needs the macOS
                      permissions, `cursio screen check`). An agent that takes
                      no tools is asked again without them, and says so
  --list              ask the agent which sessions it has in the folder (--cwd),
                      for the agents that can say (`session/list`), and print
                      them as one JSON array on the standard output: sessionId,
                      cwd, title and updatedAt as the agent gave them, and
                      resume (the method that goes back to it); then end the
                      agent. An empty array has its reason on the error output
  --omp-rpc           drive omp via its native JSON-lines `--mode rpc` protocol
  --no-color

  cursio acp -- gemini --experimental-acp
  cursio acp --approve read --prompt 'what does this folder do?' --once -- AGENT
";

/// What the command line comes to.
pub fn parse_args(args: &[String], interactive: bool, color: bool, width: usize) -> Result<Options, String> {
    super::tools::remember_parsed_scope(None);
    let mut options = Options {
        command: Vec::new(),
        cwd: std::env::current_dir().map_err(|error| format!("no folder to work in: {error}"))?,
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
        list: false,
        tools: ChatTools::None,
        mcp_servers: Vec::new(),
        checkpoints: None,
        omp_rpc: false,
    };
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        let mut value = |name: &str| -> Result<String, String> {
            rest.next()
                .cloned()
                .ok_or_else(|| format!("{name} wants a value"))
        };
        match arg.as_str() {
            "--" => {
                options.command = rest.by_ref().cloned().collect();
                break;
            }
            "--cwd" => {
                let dir = PathBuf::from(value("--cwd")?);
                options.cwd = std::fs::canonicalize(&dir)
                    .map_err(|error| format!("{}: {error}", dir.display()))?;
            }
            "--approve" => {
                let word = value("--approve")?;
                options.approve =
                    Approve::parse(&word).ok_or_else(|| format!("`{word}` is not one of ask, read, all"))?;
            }
            "--prompt" => options.prompt = Some(value("--prompt")?),
            "--auth" => options.auth = Some(value("--auth")?),
            "--name" => {
                let name = value("--name")?;
                if name.trim().is_empty() {
                    return Err("--name wants a name".to_string());
                }
                options.name = Some(name.trim().to_string());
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
            "--tools" => {
                let word = value("--tools")?;
                let scope = super::tools::ToolScope::parse(&word)?;
                options.tools = scope.to_chat_tools();
                super::tools::remember_parsed_scope(Some(scope));
            }
            "--once" => options.once = true,
            "--list" => options.list = true,
            "--thoughts" => options.thoughts = true,
            "--omp-rpc" => options.omp_rpc = true,
            "--no-color" => options.color = false,
            "-h" | "--help" => return Err(String::new()),
            flag if flag.starts_with('-') => return Err(format!("no option {flag}")),
            // The first word that is no option is the agent.
            _ => {
                options.command = std::iter::once(arg.clone()).chain(rest.by_ref().cloned()).collect();
                break;
            }
        }
    }
    if options.command.is_empty() {
        return Err("which agent? it follows `--`".to_string());
    }
    if options.list && (options.prompt.is_some() || options.once || options.resume.is_some() || options.fork.is_some()) {
        return Err("--list only asks which sessions there are: it takes no --prompt, --once, --resume or --fork".to_string());
    }
    if options.fork.is_some() && options.resume.is_some() {
        return Err("--fork makes a session of one, and --resume goes back to one: not both".to_string());
    }
    if options.once && options.prompt.is_none() {
        return Err("--once is for --prompt: it answers that, and ends".to_string());
    }
    Ok(options)
}
