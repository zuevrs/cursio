//! How the Thread says a call that its agent worded in a way of its own, and what a card is asked to say it (`VendorAcpQuirks::reword_call`).
//!
//! The window reads a call of a tool of a server from its title in ONE shape, the name that Claude Code and omp give it, `mcp__server__tool`
//! (`chat_tools::server_of`): the row then says `Ran pane_list in cursio`, the live line says the same, and Cursio's own question tool is known by it. The newer agents each word
//! the same call another way (SEEN on real runs of a call of Cursio's `pane_list`: Droid 1.25.0 `cursio: Pane list`, Hermes Agent 0.23.2 `mcp__editor_cursio_86ff2559__pane_list`,
//! Antigravity 1.5.14 `Run mcp_cursio_pane_list`, Gemini CLI 0.68.0 `pane_list (cursio MCP Server)`, Grok 1.0.89 `use_tool` with the name in its input), so a card that knows
//! its agent's way says the call here in the one shape and the row is the same row for every agent. A call that a card does not know is left as the agent said it.

use serde_json::Value;

/// What a card is told of one call to word it, as far as the engine has it.
#[derive(Clone, Copy, Debug)]
pub struct CallWords<'a> {
    /// The title of the call as it stands: the agent's own words, or what an earlier frame of the call was made into.
    pub title: &'a str,
    /// The kind of the call, as the agent said it (`other` where it said none).
    pub kind: &'a str,
    /// The `_meta` of THIS frame. An agent may say what a call is in its first frame only, so a card reads it here and the engine keeps what the card made of it.
    pub meta: Option<&'a Value>,
    /// What the call was given (`rawInput`), where the agent said it.
    pub input: Option<&'a Value>,
    /// The places it named, as the engine keeps them: an object with the list under `locations`.
    pub places: Option<&'a Value>,
}

impl CallWords<'_> {
    /// The path of the first place that the call named, where it named one.
    pub fn first_place(&self) -> Option<&str> {
        self.places?.get("locations")?.as_array()?.first()?.get("path")?.as_str().filter(|path| !path.trim().is_empty())
    }

    /// The file that the call is about: the first place it named, else the path in what it was given (`file_path`, `path`, `Path`).
    pub fn file(&self) -> Option<&str> {
        self.first_place().or_else(|| path_given(self.input?))
    }
}

/// The path in what a call was given, under the names that the agents say it by.
fn path_given(input: &Value) -> Option<&str> {
    ["file_path", "filePath", "path", "Path", "AbsolutePath"].into_iter().find_map(|key| input.get(key)?.as_str()).map(str::trim).filter(|path| !path.is_empty())
}

/// How the Thread says the call: the words of its row and, for a tool of a server, what it was given.
#[derive(Clone, Debug, PartialEq)]
pub struct Reworded {
    /// The title of the call. For a tool of a server it is `mcp__server__tool`; for a read it is `Read` and the file.
    pub title: String,
    /// What the call was given, where the agent puts it in words of its own (Grok wraps the arguments of a tool in a call of its own, Antigravity says a summary of its own where they
    /// are): `Some` stands in for `rawInput` in the words after the names of a tool of a server, an empty object says that nothing was given. `None` leaves `rawInput`.
    pub given: Option<Value>,
}

impl Reworded {
    /// A call that is said as these words, with `rawInput` left as it was.
    pub fn titled(title: impl Into<String>) -> Reworded {
        Reworded { title: title.into(), given: None }
    }

    /// A call of the tool `tool` of the server `server`, in the shape that the Thread reads (`mcp__server__tool`). A name that cannot be told apart again (empty, or a server with `__`
    /// in it, where the two names would be cut in the wrong place) is no such call.
    pub fn mcp(server: &str, tool: &str) -> Option<Reworded> {
        let (server, tool) = (server.trim(), tool.trim());
        if server.is_empty() || tool.is_empty() || server.contains("__") || server.contains(char::is_whitespace) || tool.contains(char::is_whitespace) {
            return None;
        }
        Some(Reworded::titled(format!("mcp__{server}__{tool}")))
    }

    /// A read of the file at `path`, said as `Read` and the path, the way the engine words a read whose title is only a tool's name: the row names the file, and its folder is said quietly. A
    /// path that is empty or holds a control character (a line break would end the title in the middle) is no file to name.
    pub fn read(path: &str) -> Option<Reworded> {
        let path = path.trim();
        if path.is_empty() || path.contains(char::is_control) {
            return None;
        }
        Some(Reworded::titled(format!("Read {path}")))
    }

    /// The same call with what it was given, as the agent says it somewhere other than `rawInput`.
    pub fn with_given(mut self, given: Value) -> Reworded {
        self.given = Some(given);
        self
    }
}

/// What the engine has of the call that a frame is of, when a frame of a call of that id was told before: the title that the call has now (as the engine says it, which may be what a card made of the agent's)
/// and what it was given, where the agent said it.
#[derive(Clone, Copy, Debug)]
pub struct Earlier<'a> {
    pub title: &'a str,
    pub input: Option<&'a Value>,
}

/// What a card says of one frame of its agent that belongs to a helper (`VendorAcpQuirks::helper_frame`): the frames that an agent words in a way that no other does, which the engine reads in the shape
/// that the others have. The card reads one frame by itself and keeps nothing; what has to be remembered from one frame to the next (which call began which helper) is the engine's, in its roster.
#[derive(Clone, Debug, PartialEq)]
pub enum HelperFrame {
    /// The frame as every agent's call that hands work to a helper words it (a `name` that is the tool's, a `title`, a `rawInput` with `description`, `prompt` and `subagent_type`, the words of its end as
    /// `content`): the engine reads this in place of the frame that the agent sent. `fact` is one quiet line for the card of the call, where the agent said a thing about the helper that the card has a
    /// place for.
    Said { update: Value, fact: Option<String> },
    /// The frame says that the helper `helper` began, and what it was sent to do (`task`, as the call that sent it said it); `kind` is the kind of helper, `title` what it is called and `model` the model it runs,
    /// where the frame says them. It is no call of its own and draws no row: the card of the call that was sent that task is the helper's card from now on.
    Began { helper: String, task: String, kind: Option<String>, title: Option<String>, model: Option<String> },
    /// The frame is a call that the helper `helper` made: it is a step of the card of the call that began that helper, where the engine knows which that is.
    Step(String),
    /// The frame says that the helper `helper` is over: `ok` is how it went and `words` is what it says of it. It draws no row; the card of the call that began the helper ends with the words.
    Over { helper: String, ok: bool, words: String },
    /// The frame is the answer of the call that launched the helper `helper`, which goes on apart from the call and from the turn (dsh's `subagent` answers at once with the name it gave the helper): `update` is the
    /// call read as still at work, so that its card stays open for as long as the helper does, and the roster has the helper at work from that call (`kind`: what it is called, `title`: what it is for, `task`: what it was
    /// sent to do, where the call said them). What ends the card is the helper's end (`Heard`, or the turns: `VendorAcpQuirks::holds_helpers_by_turn`).
    Launched { update: Value, helper: String, kind: Option<String>, title: Option<String>, task: Option<String> },
    /// The frame goes on as it came and says, of the helpers that a call launched, which are at work (`at_work`) and which are over (`over`), by their names, as the answer of a list of the agents does. `one_over` is that a
    /// wait on the helpers ended because one of them is over, which it does not name: it ends the helper that is at work when there is only one.
    Heard { at_work: Vec<String>, over: Vec<String>, one_over: bool },
    /// The frame is the last word of a call that launched helpers, and it goes on as it came: it ends the card of the call with the call's own words (Droid's `Task` says `Running in background` first, and the helper's
    /// report comes later as the end of the same call). The helpers that this call launched and that still run apart from it are over with it, as done, or as failed where `ok` is false.
    CallEnded { ok: bool },
}
