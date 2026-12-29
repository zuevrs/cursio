//! The cap on a helper's power (`build30_helper_power_down`; the owner's `orch_power` A of 2026-10-24: "a helper never starts with more
//! power than its Manager"; the other half, that an agent may answer a helper's question but may not allow its permission ask, is
//! `Server::gate_input`, and `guard_plugin_answer` here for a plugin's answer).
//!
//! Every door that starts an agent for an agent ends in `Server::handle` as `Request::Launch`, `Request::OpenTab` or a split that runs a command (`Request::Arrange`: `cursio agent start`,
//! `spawn --run`, `tab new`, `pane split --run`, `worktree new --agent`, and the MCP tools over them); the window's own starts are `Request::Spawn` and do not
//! pass here, and neither does a schedule's (no Manager). So the cap is ONE look at the top of `handle`, and the person's palette, Board and
//! plain shell are never capped. A plugin's start is not a request of a client: it comes by `handle_plugin_call`, and `check_plugin_power` is
//! the same look for it (a plugin can be written by an agent in one turn, so its request is an agent's request).
//!
//! A line that an agent types into a person's plain shell is a start too (b2680): the shell runs it. `Request::Say` from an agent (`cursio send`, the MCP
//! tool `pane_send`) is read as a start when its target is a plain shell, and the typing of a plugin (`panes.send`, `agents.prompt`, `agents.answer`) by
//! `check_plugin_typing`, so that the cap is not a door that opens by typing the line where the shell reads it. Text for an agent is a prompt and is not read.
//!
//! A start line is typed as it was given, so a control character in it is a KEY of the shell's line editor and not a letter of the line (`power::editing_key_in`): `echo # <Control-U>claude
//! --dangerously-skip-permissions` reads as an `echo` with a comment and runs as the agent. A start that an agent makes and that holds one is refused whole, whatever it asks for, at the doors that
//! read a start (`Request::Launch`, `Request::OpenTab`, a plugin's start); a person's own start never is. What an agent TYPES is not refused for its keys: `typed_line` follows them one by one.
//!
//! The cap only REFUSES, whole, with words (exit 5 for the command line, `Reply::Refused` for the windows as the caps of `[orchestration]`
//! do), before anything is made: a tab refused for its last pane has made none. It never changes what a helper is given and never lowers
//! it. What a start line asks for, and what a Manager is, is read by `vendors::power` from the cards; this file only finds the caller's
//! pane and reads its words.
//!
//! What a Manager may do is read as of NOW (build76, backlog b198; the owner's answer "Да: по текущему режиму, а где он неизвестен, по словам запуска"):
//! the server keeps the id of the mode that a Thread last said it is in (`PaneInner::hear_mode`, from the `settings` frame that `hear_output` hears where
//! it hears `hello` and `over`: no second listener), and `vendors::power::reading_of` takes the row of that mode in the agent's card where the card says
//! a level, and the words the agent was started with where it does not. A helper that is already running is never changed: the rule is about a START.

use super::*;
use crate::vendors::power::{self, Level};

/// The longest id of a mode that is kept: a real one is a word or two, and a frame is text that an agent's adapter writes.
const MODE_ID: usize = 64;

/// A text as the lines that a shell makes of it: every Return in it (`\r`) ends a line, as a new line (`\n`) does, and a Return with a new line after it is one end. The reader of a start
/// (`power::asked_by`) takes a lone Return for a blank, and a comment that a `#` begins goes on to the next new line, so a start that stood after a Return was a part of the comment and
/// was not read. Every text that is read for the cap is read as these lines.
pub fn as_lines(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}

/// What a command line reads of `text` that it types into a pane of ANOTHER computer (`cursio send`, `agent prompt` with `--machine`), where the pane's own line is that server's to keep and
/// this one cannot ask: the lines that `text`, with a Return after it when `enter`, makes of an empty line, as one text for the reader of a start, and the least that they ask for. It is
/// the reading that `Request::Say` is given here (`typed_line`), so the two never disagree on what a Backspace or an arrow does to what stands before it.
pub fn typed_text_read(text: &str, enter: bool) -> (String, Level) {
    let typing = typed_line::Line::default().typing(0, &typed_line::Typed::Text { text: &said_text(text), enter });
    (typing.text(), typing.floor())
}

/// `typed_text_read` for the keys that `cursio keys` types, by their names.
pub fn typed_keys_read(keys: &[String]) -> (String, Level) {
    let typing = typed_line::Line::default().typing(0, &typed_line::Typed::Keys(keys));
    (typing.text(), typing.floor())
}

impl PaneInner {
    /// Keeps the id of the mode that the Thread says it is in, from its `settings` frame: the first setting that is the mode (by its id or its category),
    /// and none when the frame has no mode or an id that is no mode's. A frame that is not a whole Settings event changes nothing, and a Thread that is
    /// over says no more.
    pub(super) fn hear_mode(&mut self, json: &str) {
        if self.chat_over {
            return;
        }
        let Ok(crate::chat::Event::Settings { items }) = serde_json::from_str::<crate::chat::Event>(json) else {
            return;
        };
        self.mode = items
            .into_iter()
            .find(|item| item.id == "mode" || item.category == "mode")
            .map(|item| item.current)
            .filter(|id| !id.is_empty() && id.len() <= MODE_ID);
    }
}

#[cfg(any(test, test_support))]
thread_local! {
    /// What the tests say each test pane's agent was started with: the test panes have no process, and the number that they would be read by
    /// (`100 + id`) may be a real one on the computer, whose words must not be taken for the pane's.
    static TEST_WORDS: std::cell::RefCell<std::collections::HashMap<u32, Vec<String>>> = std::cell::RefCell::new(std::collections::HashMap::new());
    /// How many times a Manager's words were read on this thread, which is what a test of "a start that asks for nothing reads nothing" counts.
    static TEST_READS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Says what the agent in a test pane was started with, as the words of its process.
#[cfg(any(test, test_support))]
pub(super) fn set_test_words(pane: u32, words: &[&str]) {
    TEST_WORDS.with(|table| table.borrow_mut().insert(pane, words.iter().map(|word| word.to_string()).collect()));
}

/// How many times a Manager's words were read on this thread.
#[cfg(any(test, test_support))]
pub(super) fn reads() -> usize {
    TEST_READS.with(std::cell::Cell::get)
}

impl Pane {
    /// The words the agent in this pane was started with, read from its process tree (`power::agent_words_below`).
    fn agent_words(&self) -> Option<Vec<String>> {
        #[cfg(any(test, test_support))]
        {
            TEST_READS.with(|reads| reads.set(reads.get() + 1));
            TEST_WORDS.with(|table| table.borrow().get(&self.id).cloned())
        }
        #[cfg(not(any(test, test_support)))]
        power::agent_words_below(self.pid, None)
    }
}

impl Server {
    /// The agent whose hands a plain shell's pane is: the pane of the agent that last typed into it through `Say` or `Keys`, while no person has typed
    /// there since (`window_typed`). The claim of a plain shell's pane (`CURSIO_PANE`) is a person's by the rules of the server, because a person typed the
    /// line there; where an AGENT typed it (`pane_send` into a shell it opened, `cursio answer 5 1` or `cursio agent start -- claude
    /// --dangerously-skip-permissions` as the line) it is the agent's, and the owner's two rules hold for it: it never allows what a helper asks to be allowed
    /// (`gate_input`), and a helper it starts has no more power than it has (`check_power`). None for a pane that is not a plain shell's, or that no agent typed in.
    pub(super) fn hands_of(&self, pane: u32) -> Option<u32> {
        let shell = self.pane(pane)?;
        lock(&shell.inner).typed_by_agent
    }

    /// Refuses a start whose lines ask for more power than the agent that makes it has. Only what is sent by an AGENT is looked at: a start with
    /// no parent is a person's (`cursio agent start` in a shell where nobody set `CURSIO_PANE`), and so is one that names a plain shell's pane
    /// (a person typed it there), as `gate_input` takes them, unless an agent typed into that shell and no person since (`hands_of`). A pane that is not there
    /// is an agent's (it is what `gate_input` takes it for).
    /// Whether a pane is an agent's is `Pane::is_agent`, which is `is_agent_pane` with all the server knows; the command line asks the same
    /// function with the facts it has, for the starts that the server cannot judge (`agent_pane_*` in `server_power_tests.rs` says where they
    /// answer differently for one pane). A start that asks for nothing known is never looked at further: the reading of the process tree is
    /// spent only on a start that asks for more than a plain one.
    pub(super) fn check_power(&self, request: &Request) -> Result<(), String> {
        self.check_power_floor(request, Level::Unknown)
    }

    /// `check_power`, for a request that asks for at least `floor`: the line that an agent's pieces make is cut at its front, and what was cut off names an agent
    /// (`typed_line`), so it asks for what a cut line does, full access.
    pub(super) fn check_power_floor(&self, request: &Request, floor: Level) -> Result<(), String> {
        let (parent, lines): (Option<u32>, Vec<&str>) = match request {
            Request::Launch(launch) => (launch.parent_pane, launch.input.as_deref().into_iter().collect()),
            // The tab belongs to the first parent that one of its panes names (`open_tab_with` does the same for the caps), and every pane of
            // it is read against that Manager before any is started.
            Request::OpenTab(spec) => (spec.panes.iter().find_map(|pane| pane.parent_pane), spec.panes.iter().filter_map(|pane| pane.input.as_deref()).collect()),
            // What an agent types into a plain shell is run by that shell as a line, so a line that starts an agent is a start, whether or not it is ended with Return
            // (the next call may end it). `from` is the Manager as it is for a launch: none is a person's, and a plain shell's pane is a person typing in it.
            Request::Say { text, from, .. } => (*from, vec![text.as_str()]),
            // A split that runs a command starts it in a pane of its own: the line is read against the power of the agent that arranges, as the line of any start is (`server_arrange`).
            Request::Arrange { what: wire::Arrange::Split { input: Some(input), .. }, from, agent } => (self.arranger(*from, *agent).manager(), vec![input.as_str()]),
            _ => return Ok(()),
        };
        let Some(parent) = parent else {
            return Ok(());
        };
        // A key of the shell's line editor in a start line (a Backspace, a Tab, a Control-U: `power::editing_key_in`) is no letter of the line to the shell, so the line that runs is not the line that
        // is read below: `echo # <Control-U>claude --dangerously-skip-permissions` reads as a comment. A start line is typed as it was given and nothing follows its keys, so such a start is refused whole,
        // whatever it asks for, once its Manager is known to be an agent (below: a person's own start is never refused). What an agent types with `Say` is followed key by key (`typed_line`), and
        // keys are what `cursio keys` is made of, so it is not looked at for them.
        let key = match request {
            Request::Say { .. } => None,
            _ => lines.iter().find_map(|line| power::editing_key_in(line)),
        };
        let read: Vec<String> = lines.iter().copied().map(as_lines).collect();
        let lines: Vec<&str> = read.iter().map(String::as_str).collect();
        let asked = power::asked_by_all(lines.iter().copied()).join(floor);
        if key.is_none() && !asked.above(Level::Safe) {
            return Ok(());
        }
        // Text for an agent is a prompt for it and starts nothing: only what a plain shell is told is read by a shell. A pane that is not there is left to the typing itself, which says so.
        if let Request::Say { pane, .. } = request
            && !self.is_plain_shell(*pane)
        {
            return Ok(());
        }
        // A plain shell that an agent typed the line into, and no person since, is that agent's hands: the helper is judged by the agent that typed it.
        let parent = self.hands_of(parent).unwrap_or(parent);
        let manager = self.pane(parent);
        if let Some(pane) = &manager {
            let config = config::Config::load().0;
            if !pane.is_agent(&lock(&pane.inner), &config) {
                return Ok(());
            }
        }
        // The windows are told of this refusal as of the other: the row of the Manager says why its helper did not start.
        if let Some(key) = key {
            let message = power::editing_key_refusal(key);
            self.tell_everyone(&Reply::Refused { parent, message: message.clone() });
            return Err(message);
        }
        let name = manager
            .as_ref()
            .and_then(|pane| lock(&pane.inner).name.clone())
            .unwrap_or_else(|| format!("pane {parent}"));
        let words = manager.as_ref().and_then(|pane| pane.agent_words());
        // What the Manager may do NOW is the mode its Thread is in, where its card knows that mode, and the words it was started with where not.
        let mode = manager.as_ref().and_then(|pane| lock(&pane.inner).mode.clone());
        let refused = power::verdict_in(asked, &name, words.as_deref(), mode.as_deref())
            .map_err(|message| power::with_way_out(message, lines.iter().copied(), asked));
        // The windows are told as well as the agent that asked: the row of the Manager says why its helper did not start.
        if let Err(message) = &refused {
            self.tell_everyone(&Reply::Refused { parent, message: message.clone() });
        }
        refused
    }

    /// The guard of what a helper asks to be allowed, for a PLUGIN's `agents.answer` (`gate_input` is the door of an agent's input, and a plugin's
    /// calls never meet it: `gate_plugin_input` lets an answer through a pane that waits). What the plugin says is typed at the helper, so it is
    /// judged as an agent's typing is: at a permission ask it is refused in the words of that refusal, whatever it says (a plugin cannot tell the
    /// ask's Yes from its No by a text, and the user allows on the Board or in the helper's pane); at a question, or a pane that asks nothing, it
    /// is let through and the typing guard is asked as before. A pane that is not there is left to the typing guard, which says so.
    pub(super) fn guard_plugin_answer(&self, target_id: u32, response: &str) -> Result<(), String> {
        let Some(target) = self.pane(target_id) else {
            return Ok(());
        };
        let now = Instant::now();
        let held = HeldInput::Say { text: response.to_string(), enter: true };
        let (human_typed_recently, seen) = {
            let inner = lock(&target.inner);
            let recent = inner.last_human_key_at.is_some_and(|at| now.saturating_duration_since(at) < HUMAN_TYPING_COOLDOWN);
            // As `gate_input` reads it, under the one lock that read the state: the ask that the typed text would answer.
            let seen = (target.target_input_state(&inner) == TargetInputState::WaitingForPerson).then(|| Pane::ask_seen(&inner, &held, None));
            (recent, seen)
        };
        match seen.and_then(|seen| guard_answer(&seen, false, target_id, human_typed_recently)) {
            Some(InputDecision::Refuse(words)) => Err(words),
            _ => Ok(()),
        }
    }

    /// The look of `check_power` at the start of a PLUGIN (`agents.start`, and `panes.spawn` with a command, which is the same start), before
    /// anything is made. A plugin's request is an agent's request, so it is judged as a helper's start is:
    /// - `parent` names an agent's pane (or a pane that is not there, as an agent's): that pane is the Manager, and `check_power` says what it
    ///   may start, by the mode it is in now and the words it was started with, and tells the windows;
    /// - `parent` names a plain shell, or none: nobody typed this line, so the person's own start does not excuse it (a plugin that names a
    ///   shell as its parent would be the way round the cap), and no agent holds it. Such a start may ask for no more than a start that asks
    ///   first does, which is the lowest of what a start from the palette gives: a plain start of most agents asks for nothing, and Claude Code's
    ///   plain start (`PowerTable::bare`) changes files without asking, so the lowest is `Safe`. A start that names no agent of a card, or only
    ///   agents whose cards say nothing, asks for nothing that is known and is never refused.
    ///
    /// The refusal is whole and its words are for the plugin to show: the plugin's own name, what it asked, and the one way that is its own.
    pub(super) fn check_plugin_power(&self, plugin: &str, launch: &Launch) -> Result<(), String> {
        let Some(line) = launch.input.as_deref() else {
            return Ok(());
        };
        let line = as_lines(line);
        // A key of the line editor is refused whichever pane the plugin names: nobody typed this line, so no person's own start excuses it (`check_power_floor` says why a key is refused).
        if let Some(key) = power::editing_key_in(&line) {
            return Err(power::editing_key_refusal(key));
        }
        let asked = power::asked_by(&line);
        if !asked.above(Level::Safe) {
            return Ok(());
        }
        let names_an_agent = match launch.parent_pane.map(|parent| self.pane(parent)) {
            // The config is read before the pane's lock is taken: a file that is slow to read must not hold up
            // everything that waits for the pane.
            Some(Some(pane)) => {
                let config = config::Config::load().0;
                pane.is_agent(&lock(&pane.inner), &config)
            }
            Some(None) => true,
            None => false,
        };
        if names_an_agent {
            return self.check_power(&Request::Launch(launch.clone()));
        }
        Err(power::with_way_out(plugin_refusal(plugin, asked), [line.as_str()], asked))
    }

    /// The look of `check_plugin_power` at TEXT or KEYS that a plugin types (`panes.send`, `panes.keys`, `agents.prompt`, `agents.answer`): typed into a plain shell, a line that starts
    /// an agent is a start, and the plugin names no Manager for it, so it may ask for no more than a start that asks first does (the words of `plugin_refusal`). What is typed in
    /// pieces is read as the line that the pieces make (`typed_line`), so the answer is the line that is left in the pane when it is let through, for the caller to keep once the
    /// typing itself is let through. Text for an agent is a prompt and is let through as before, and so is a pane that is not there (the call says so itself): there is no line to keep.
    pub(super) fn check_plugin_typing(&self, plugin: &str, target: u32, input: &typed_line::Typed) -> Result<Option<typed_line::Typing>, String> {
        let Some(typing) = self.typing_into(target, input)? else {
            return Ok(None);
        };
        // A paste too long to follow key by key is one read, with the Returns that it has.
        let reads: Vec<String> = typing.reads.iter().map(|read| as_lines(read)).collect();
        let asked = power::asked_by_all(reads.iter().map(String::as_str)).join(typing.floor());
        if !asked.above(Level::Safe) {
            return Ok(Some(typing));
        }
        Err(power::with_way_out(plugin_refusal(plugin, asked), reads.iter().map(String::as_str), asked))
    }

    /// Whether `pane` is there and no agent runs in it: what is typed into it is read by a shell, which runs a line that names a program.
    pub(super) fn is_plain_shell(&self, pane: u32) -> bool {
        let Some(target) = self.pane(pane) else { return false };
        // Read before the pane's lock is taken, as in `check_plugin_power`.
        let config = config::Config::load().0;
        !target.is_agent(&lock(&target.inner), &config)
    }
}

/// The words that refuse a plugin's start that asks for more than a start that asks first, where the plugin names no agent as its Manager. They
/// end as every refusal of this cap does (`power::with_way_out` puts the way that a card names before the last words).
pub(super) fn plugin_refusal(plugin: &str, asked: Level) -> String {
    format!(
        "refused: a plugin that names no agent as its Manager starts only agents that ask before they act: plugin {plugin} asked {}; ask the user to start it",
        asked.asked_words()
    )
}
