//! The calls of one agent to another, in one voice. An agent in a Thread starts, tells, stops and lists other agents by four tools of Cursio's own server
//! (`agent_start`, `agent_prompt`, `agent_stop`, `agent_list`), and an agent in a Terminal reaches the same tools through its hooks. Every place that tells what an
//! agent does, or what it asks leave for, says such a call from here and has no words for it of its own: the row of the Thread and its live line, the rail, the cards of
//! the Board, the hover of a tab, the card that asks and the banner that carries its question, and the queue that the notices are told from. What they say is the deed
//! (`Starting a worker`) and who it is for (`Ada`, or `pane 12` where all that the call gave was a number), never the name of a tool or of its server. A call that failed is the one
//! exception: its row is the plain row of a tool of a server, which says that it was attempted, as the row of every other failed call does (`chat_tools::deed_words`).
//!
//! The words of the deed are `Which::words`, the one table. How a call stands is the frame of each place and is its own (`Waiting for approval` as the verb of a row,
//! `Needs approval:` before a line of the rail, a question mark after the question of a card); what stands in the frame is made here.
//!
//! A call is known by the ways its places hold it: the tool of a Thread (`Call::of_tool`), the permission that is asked for it (`of_ask`, `Which::of_title`), the tool that
//! a hook told of (`of_hook`), and the text that the rail keeps of the act (`what`, `of_what`), which has no word of a language in it: the window words it, so that a server
//! on another computer, and a hook, never say a word in a language that the window does not speak.

use crate::chat::{Ask, Item, Tool, ToolState};
use crate::facts::cut_chars;
use crate::mcp_setup::NAME as SERVER;
use serde_json::Value;

/// The four calls of Cursio's own server that deal with agents.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Which {
    Start,
    Tell,
    Stop,
    List,
}

/// The names that the agents give the calls, read without their case, their underscores and their spaces (`agent_stop`, `AgentStop` and `agent stop` are one name): the
/// name of the server's own tool, and the others that agents call the same deed (Codex's `list_agents`, `close_agent`, `stop_agent`).
pub const START_NAMES: &[&str] = &["agentstart"];
pub const TELL_NAMES: &[&str] = &["agentprompt"];
pub const STOP_NAMES: &[&str] = &["agentstop", "stopagent", "closeagent", "killagent"];
pub const LIST_NAMES: &[&str] = &["agentlist", "listagents", "checkagents", "agentstatus", "getagentstatus"];

impl Which {
    const ALL: [Which; 4] = [Which::Start, Which::Tell, Which::Stop, Which::List];

    /// The names that the agents know the call by (`START_NAMES`).
    fn names(self) -> &'static [&'static str] {
        match self {
            Which::Start => START_NAMES,
            Which::Tell => TELL_NAMES,
            Which::Stop => STOP_NAMES,
            Which::List => LIST_NAMES,
        }
    }

    /// The name that the server gives the tool.
    fn tool(self) -> &'static str {
        match self {
            Which::Start => "agent_start",
            Which::Tell => "agent_prompt",
            Which::Stop => "agent_stop",
            Which::List => "agent_list",
        }
    }

    /// Which call a name is, by any of the names that agents give it.
    pub fn of_name(name: &str) -> Option<Which> {
        let name: String = name.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect();
        Which::ALL.into_iter().find(|call| call.names().contains(&name.as_str()))
    }

    /// Which call a title names, when it names a tool of Cursio's own server in a way that agents word a tool of a server: `mcp__cursio__agent_start` (Claude Code, omp),
    /// `Tool: cursio/agent_start` (Codex), and the one that Cursor Agent puts in the title of the permission it asks before it calls an MCP tool, the server and the tool
    /// joined by a colon, a hyphen, a dot or a slash (`cursio: agent_start`). A tool of another server that has the same name is its server's and none, and so is a name
    /// with no server.
    pub fn of_title(title: &str) -> Option<Which> {
        let title = title.trim().trim_end_matches(['?', '.']).trim();
        let tool = match title.strip_prefix("mcp__") {
            Some(rest) => rest.strip_prefix(SERVER)?.strip_prefix("__")?,
            None => {
                let title = title.strip_prefix("MCP:").or_else(|| title.strip_prefix("Tool:")).map_or(title, str::trim);
                title.strip_prefix(SERVER)?.trim_start().strip_prefix([':', '-', '.', '/'])?
            }
        };
        Which::of_name(tool.trim())
    }

    /// What the call says, by the state it is in: `Starting a worker` while it goes, `Started a worker` when it did, `Start a worker` when it was stopped before it did, which is also
    /// what a permission for it asks. A call that failed has no words of its own here: the row says that it was attempted (`chat_tools::deed_words`), and what is said in the voice of this table
    /// is only ever a call that goes, that waits or that is done.
    pub fn words(self, state: ToolState) -> &'static str {
        use ToolState::{Done, Failed, Running, Stopped};
        match (self, state) {
            (Which::Start, Running) => tr!("Starting a worker"),
            (Which::Start, Stopped) => tr!("Start a worker"),
            (Which::Start, Done | Failed) => tr!("Started a worker"),
            (Which::Tell, Running) => tr!("Telling a worker"),
            (Which::Tell, Stopped) => tr!("Tell a worker"),
            (Which::Tell, Done | Failed) => tr!("Told a worker"),
            (Which::Stop, Running) => tr!("Stopping a worker"),
            (Which::Stop, Stopped) => tr!("Stop a worker"),
            (Which::Stop, Done | Failed) => tr!("Stopped a worker"),
            (Which::List, Running) => tr!("Checking workers"),
            (Which::List, Stopped) => tr!("Check workers"),
            (Which::List, Done | Failed) => tr!("Checked workers"),
        }
    }
}

/// Who a call is for, from what it was given (`given` says the value of a key): the name that a start gave (else the program that it runs, as the first word of its command says),
/// or the pane that a tell or a stop was for, which is a number or a name (`agent_prompt` and `agent_stop` take either). The one reading of it that the Thread and the hooks of a
/// Terminal agent share.
pub fn who_given(call: Which, given: impl Fn(&str) -> Option<String>) -> Option<String> {
    match call {
        Which::Start => given("name").or_else(|| given("command").and_then(|command| command.split_whitespace().next().map(str::to_string))),
        Which::Tell | Which::Stop => given("pane"),
        Which::List => None,
    }
}

/// What the line that tells what a call was given (`acp::child::args_of`: `name: Ada, prompt: Fix the parser, +1 more`) says for `key`: the value as it was cut, none where the key is not in the
/// line or has nothing after it. A key begins the line or follows a comma, and is a word and a colon; a comma inside a value is the value's own, and so is a colon. The `+N more` at the end is no key.
pub fn given_for(args: &str, key: &str) -> Option<String> {
    // Where each key is, and where its value begins.
    let mut keys: Vec<(usize, &str, usize)> = Vec::new();
    for start in std::iter::once(0).chain(args.match_indices(", ").map(|(at, _)| at + 2)) {
        let Some((word, _)) = args[start..].split_once(": ") else { continue };
        if !word.is_empty() && word.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            keys.push((start, word, start + word.len() + 2));
        }
    }
    let at = keys.iter().position(|(_, word, _)| *word == key)?;
    let from = keys[at].2;
    let to = keys.get(at + 1).map_or(args.len(), |(next, _, _)| next.saturating_sub(2));
    let value = args.get(from..to)?.trim();
    // The last value is followed by `, +N more` where the line left keys out.
    let value = match value.rfind(", +") {
        Some(cut) if value[cut + 3..].strip_suffix(" more").is_some_and(|count| !count.is_empty() && count.chars().all(|c| c.is_ascii_digit())) => &value[..cut],
        _ => value,
    };
    (!value.is_empty()).then(|| value.to_string())
}

/// One call of one agent to another: which of the four, and who it is for as the call said it (a name, or the number of a pane).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Call {
    which: Which,
    who: Option<String>,
}

impl Call {
    /// The call of a Thread, from its tool: which it is by its title, and who it is for by what it was given. A tool of a kind that nothing is known of whose title is no more than the
    /// name of one of the four is the call too (omp writes to the device `xd://agent_start`, and its title is `agent_start`): the row of the Thread says it as the deed already.
    pub fn of_tool(tool: &Tool) -> Option<Call> {
        let which = Which::of_title(&tool.title).or_else(|| if tool.kind == "other" { Which::of_name(&tool.title) } else { None })?;
        let given = |key: &str| tool.args.as_deref().and_then(|args| given_for(args, key));
        Some(Call { which, who: who_given(which, given) })
    }

    /// The call that a tool of a hook is (`mcp__cursio__agent_start` and what it was given, as Claude Code and Codex tell it, or the same through `hooks::normal`).
    pub fn of_hook(name: &str, input: &Value) -> Option<Call> {
        let which = Which::of_title(name)?;
        let given = |key: &str| {
            let said = match input.get(key)? {
                Value::String(text) => text.trim().to_string(),
                Value::Number(number) => number.to_string(),
                _ => return None,
            };
            (!said.is_empty()).then_some(said)
        };
        Some(Call { which, who: who_given(which, given) })
    }

    /// The call that a title names (`Which::of_title`), for no one in particular: a title says no more than which tool is called.
    pub fn of_title(title: &str) -> Option<Call> {
        Which::of_title(title).map(|which| Call { which, who: None })
    }

    /// The call that a permission is asked for: the call it is paired with in the Thread (`Ask::call`), which knows who it is for, or else the call that its title names.
    pub fn of_ask(items: &[Item], ask: &Ask) -> Option<Call> {
        let paired = ask.call().and_then(|id| {
            items.iter().find_map(|item| match item {
                Item::Tool(tool) if tool.id == id => Some(tool),
                _ => None,
            })
        });
        paired.and_then(Call::of_tool).or_else(|| Call::of_title(&ask.title))
    }

    /// What the rail keeps of the act of a call, in the text of `activity::Act::what`: the server, the tool and who it is for (`cursio agent_start Ada`). It holds no word of a
    /// language (a window words it with `of_what` and `going`), and a window of an older build says it as it stands, `Using cursio agent_start Ada`.
    pub fn what(&self) -> String {
        match &self.who {
            Some(who) => format!("{SERVER} {} {who}", self.which.tool()),
            None => format!("{SERVER} {}", self.which.tool()),
        }
    }

    /// The call that such a text is of; none for any other text. The hooks of an older build said `cursio agent_start` and no more, which reads as a call that is for no one.
    pub fn of_what(what: &str) -> Option<Call> {
        let mut words = what.trim().splitn(3, char::is_whitespace);
        if words.next()? != SERVER {
            return None;
        }
        let tool = words.next()?;
        let which = Which::ALL.into_iter().find(|call| call.tool() == tool)?;
        let who = words.next().map(str::trim).filter(|who| !who.is_empty()).map(str::to_string);
        Some(Call { which, who })
    }

    /// Who the call is for, in words: the name that it gave, and a pane that it gave only by its number as the Thread says a pane that has no name (`pane 12`).
    pub fn who(&self) -> Option<String> {
        self.who.as_deref().map(who_words)
    }

    /// The deed in a state and who it is for: `Starting a worker Ada`, `Started a worker Ada`, `Start a worker Ada`.
    pub fn said(&self, state: ToolState) -> String {
        let words = self.which.words(state);
        match self.who() {
            Some(who) => format!("{words} {who}"),
            None => words.to_string(),
        }
    }

    /// What a person is asked to allow: the deed as a verb that has not happened (`Start a worker Ada`). The question of a card is this and a question mark.
    pub fn asks(&self) -> String {
        self.said(ToolState::Stopped)
    }

    /// What a place that tells what an agent is at says while the call goes on, in at most `room` letters when it has them: the deed, and who it is for cut short before the deed
    /// is. The chip, which says the least that is telling, has the whole deed where it fits (`CHIP` letters) and else its verb: `Starting`.
    pub fn going(&self, room: Option<usize>, chip: bool) -> String {
        let words = self.which.words(ToolState::Running);
        if chip {
            return if words.chars().count() <= crate::activity::CHIP { words.to_string() } else { words.split(' ').next().unwrap_or(words).to_string() };
        }
        let Some(who) = self.who() else {
            return cut_chars(words, room.unwrap_or(usize::MAX));
        };
        let left = room.map_or(usize::MAX, |room| room.saturating_sub(words.chars().count() + 1));
        if left < 4 { words.to_string() } else { format!("{words} {}", cut_chars(&who, left)) }
    }
}

/// A pane that a call gave by its number is said `pane 12`, as the Thread says a pane that has no name; a name is the agent's and is said as it is.
pub fn who_words(who: &str) -> String {
    match who.parse::<u32>() {
        Ok(pane) => tr_f!("pane {pane}", pane = pane),
        Err(_) => who.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const TOOLS: [(Which, &str); 4] = [(Which::Start, "agent_start"), (Which::Tell, "agent_prompt"), (Which::Stop, "agent_stop"), (Which::List, "agent_list")];
    const STATES: [ToolState; 4] = [ToolState::Running, ToolState::Done, ToolState::Stopped, ToolState::Failed];

    fn tool(title: &str, kind: &str, args: Option<&str>) -> Tool {
        Tool {
            id: "call-1".into(),
            title: title.into(),
            kind: kind.into(),
            state: ToolState::Running,
            details: Vec::new(),
            whole: Vec::new(),
            parent: None,
            agent: None,
            args: args.map(str::to_string),
            purpose: None,
        }
    }

    #[test]
    fn every_way_that_an_agent_words_a_tool_of_the_server_names_the_same_call() {
        for (which, name) in TOOLS {
            let shouted = name.replace('_', "").to_uppercase();
            for title in [
                format!("mcp__cursio__{name}"),
                format!("Tool: cursio/{name}"),
                format!("cursio: {name}"),
                format!("MCP: cursio-{name}"),
                format!("cursio.{name}?"),
                format!("mcp__cursio__{shouted}"),
            ] {
                assert_eq!(Which::of_title(&title), Some(which), "{title}");
            }
            // The same name on another server is that server's, a name with no server is the device's, and a name joined by one underscore or by a space is no way of wording a server's tool.
            for title in [format!("mcp__github__{name}"), format!("Tool: github/{name}"), name.to_string(), format!("mcp__cursio_{name}"), format!("cursios: {name}"), format!("cursio {name}")] {
                assert_eq!(Which::of_title(&title), None, "{title}");
            }
        }
        for title in ["mcp__cursio__pane_list", "mcp__cursio__ask_user_question", "cursio: browser_open", "mcp__cursio__", "cursio:", ""] {
            assert_eq!(Which::of_title(title), None, "{title:?}");
        }
    }

    #[test]
    fn a_thread_and_the_hooks_of_a_terminal_agent_read_the_same_call_and_who_it_is_for_alike() {
        let cases: [(&str, &str, serde_json::Value, Option<&str>); 8] = [
            ("agent_start", "command: omp, name: Ada, prompt: Fix the parser", json!({"command": "omp", "name": "Ada", "prompt": "Fix the parser"}), Some("Ada")),
            // No name: the program that it runs, as the first word of its command says.
            ("agent_start", "command: omp --model fast, prompt: x", json!({"command": "omp --model fast", "prompt": "x"}), Some("omp")),
            ("agent_start", "profile: reviewer", json!({"profile": "reviewer"}), None),
            // A tell and a stop are for a pane, which a number or a name says.
            ("agent_prompt", "pane: 12, prompt: Run the tests", json!({"pane": 12, "prompt": "Run the tests"}), Some("12")),
            ("agent_prompt", "pane: 12, prompt: Run the tests", json!({"pane": "12", "prompt": "Run the tests"}), Some("12")),
            ("agent_stop", "pane: Bea", json!({"pane": "Bea"}), Some("Bea")),
            ("agent_stop", "interrupt: true", json!({"interrupt": true}), None),
            ("agent_list", "machine: here", json!({"machine": "here"}), None),
        ];
        for (name, args, input, who) in cases {
            let title = format!("mcp__cursio__{name}");
            let in_a_thread = Call::of_tool(&tool(&title, "other", Some(args))).expect("a call of the server's");
            let in_a_hook = Call::of_hook(&title, &input).expect("a call of the server's");
            assert_eq!(in_a_thread, in_a_hook, "{name} {args}");
            assert_eq!(in_a_thread.who.as_deref(), who, "{name} {args}");
        }
        // omp writes to the device `xd://agent_start`, and its title is the name alone; that is a call only where nothing is known of the tool.
        let device = Call::of_tool(&tool("agent_start", "other", Some("name: Ada"))).expect("the device's call");
        assert_eq!(device.who.as_deref(), Some("Ada"));
        assert_eq!(Call::of_tool(&tool("agent_start", "execute", Some("name: Ada"))), None);
        assert_eq!(Call::of_tool(&tool("mcp__github__agent_start", "other", Some("name: Ada"))), None);
        assert_eq!(Call::of_hook("mcp__github__agent_start", &json!({"name": "Ada"})), None);
    }

    #[test]
    fn what_the_rail_keeps_of_a_call_reads_back_to_the_same_call_and_holds_no_word_of_a_language() {
        for (which, name) in TOOLS {
            for who in [None, Some("Ada"), Some("12"), Some("Code reviewer")] {
                let call = Call { which, who: who.map(str::to_string) };
                let kept = call.what();
                assert!(kept.is_ascii(), "{kept}");
                assert!(kept.starts_with(&format!("{SERVER} {name}")), "{kept}");
                assert_eq!(Call::of_what(&kept), Some(call), "{kept}");
            }
        }
        // What an older build kept (`cursio agent_start`) is a call for no one, and any other text is no call.
        assert_eq!(Call::of_what("cursio agent_start"), Some(Call { which: Which::Start, who: None }));
        for other in ["", "cursio", "cursio pane_list", "github agent_start Ada", "Using cursio agent_start", "run cargo test", "agent_start Ada"] {
            assert_eq!(Call::of_what(other), None, "{other:?}");
        }
    }

    #[test]
    fn the_deed_is_the_words_of_the_table_and_who_it_is_for_follows_them() {
        for (which, _) in TOOLS {
            let for_no_one = Call { which, who: None };
            let named = Call { which, who: Some("Ada".into()) };
            let numbered = Call { which, who: Some("12".into()) };
            for state in STATES {
                let words = which.words(state);
                assert_eq!(for_no_one.said(state), words);
                assert_eq!(named.said(state), format!("{words} Ada"));
                assert_eq!(numbered.said(state), format!("{words} {}", who_words("12")));
            }
            // What a person is asked to allow is the deed that has not happened, and what a line says of a call that goes on is the deed that goes on.
            assert_eq!(named.asks(), named.said(ToolState::Stopped));
            assert_eq!(named.going(None, false), named.said(ToolState::Running));
            assert_eq!(named.going(Some(usize::MAX), false), named.said(ToolState::Running));
            // A name is the agent's own; a number is a pane.
            assert_ne!(who_words("12"), "12");
            assert_eq!(who_words("Ada"), "Ada");
        }
    }

    #[test]
    fn a_place_with_less_room_cuts_who_it_is_for_and_never_the_deed() {
        let long = "A".repeat(80);
        for (which, _) in TOOLS {
            let words = which.words(ToolState::Running);
            let call = Call { which, who: Some(long.clone()) };
            for room in [crate::activity::LINE, 72, words.chars().count() + 5, words.chars().count() + 1, words.chars().count(), 3] {
                let said = call.going(Some(room), false);
                assert!(said.starts_with(words), "{said:?} in {room}");
                assert!(said.chars().count() <= room.max(words.chars().count()), "{said:?} in {room}");
            }
            // The chip has the whole deed where it fits and its verb where it does not, and never the agent.
            let chip = call.going(None, true);
            assert!(chip.chars().count() <= crate::activity::CHIP, "{chip:?}");
            assert!(words.starts_with(&chip) && !chip.is_empty(), "{chip:?} of {words:?}");
        }
    }
}
