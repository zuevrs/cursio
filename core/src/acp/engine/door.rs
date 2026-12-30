//! Cursio's tools for an agent that takes tool servers at an address and no program (`dsh --profile acp`, build88 h3).
//!
//! The protocol's baseline is a tool server that the agent starts itself (`cursio mcp`, named in `session/new`). An agent that says
//! `mcpCapabilities.http` may take one at an address instead, and dsh takes no other: a program in its request ends in an error that names
//! `mcpServers`, and the Thread had no tools and said `No tools`. For such an agent the engine opens ONE door for the Thread (`mcp_http`) and
//! names its address and its key in the request, in place of the program. The door lives while the agent's process does: the engine drops it
//! when the agent ends or is begun again, and the program ending takes it with it.
//!
//! Which way a session is given its tools is decided here, from the card of the agent and from what it said:
//! - the card says `Stdio` (every card but dsh's): a program, whatever the agent says. Nothing of such an agent changes.
//! - the card says `Http` and the agent says it takes an address: the door. Cursio's own tools are the address; the person's other tool
//!   servers are programs, which the agent starts: left out where the card says it refuses them (dsh), kept beside the address where it
//!   does not (`VendorSpec::refuses_programs`, fix188 t2).
//! - the card says `Http` and the agent says nothing of an address, and the card says that it takes one all the same (`takes_an_address_unsaid`,
//!   Hermes Agent: its `initialize` has no `mcpCapabilities`): the door, as if it had said it. An agent that says it takes none is believed.
//! - no card, a program that was refused by an agent that said it takes an address: the door, asked for once.
//!
//! `door` and `HTTP` are the code's own words for this. What a person reads of it says `address` (an address of the tools, private to the
//! Thread, on this computer) and never `door` or `HTTP` (fix125, the owner's word of 2026-10-28): `words_insiders_tests` keeps a visible
//! string from taking either back.

use super::*;
use crate::vendors::{ToolsDoor, VendorSpec};

mod catalog;

/// What the engine knows of the way its tools are given, and the door itself.
#[derive(Default)]
pub(super) struct Doorway {
    /// The door of this Thread, while the agent's process lives.
    door: Option<crate::mcp_http::Door>,
    /// A list change can precede the matching thread/resume reply on the private relay.
    catalog_retry: Option<(Duration, u8)>,
    catalog_read: Option<std::sync::mpsc::Receiver<bool>>,
    /// The agent said in `initialize` that it takes a tool server at an address, or said nothing of one and its card says that it takes one all the same.
    takes_an_address: bool,
    /// The tools are given as an address: the card says so, or a program was refused by an agent that takes an address.
    by_door: bool,
    /// The person's other tool servers go beside the address, as programs: the card gives the agent its tools at an address and says it starts
    /// programs all the same. False for an agent that takes an address only (dsh) and for one that was asked for the address because it refused
    /// the program, which has shown that it starts none.
    programs_too: bool,
    /// What an agent whose card wants the address was told that it cannot have, because the agent says it takes none, was said (once for the Thread).
    no_address_said: bool,
    /// What is left out for an agent that takes an address only was said (once for the process).
    left_out_said: bool,
    /// Why the door could not be opened, where it could not: the footer says it in place of the usual reason of `No tools`.
    could_not: Option<String>,
    /// The agent's own words when it refused a request that carried the door (it could not reach the address): the Thread went on with no
    /// tools, and the footer says so with these words under `Details`.
    unreached: Option<String>,
}

impl Doorway {
    /// What `initialize` said of the agent (`agentCapabilities`) and what its card says: the way the first request is made.
    pub(super) fn learn(&mut self, capabilities: &Value, card: Option<&VendorSpec>) {
        // What the agent says wins, a no too; where it says nothing of `http`, its card may say that it takes an address all the same (never a name of an agent here).
        let said = capabilities.get("mcpCapabilities").and_then(|how| how.get("http")).and_then(Value::as_bool);
        self.takes_an_address = said.unwrap_or_else(|| card.is_some_and(|card| card.acp_quirks.takes_an_address_unsaid()));
        self.by_door = self.takes_an_address && card.is_some_and(|card| card.tools_door == ToolsDoor::Http);
        self.programs_too = self.by_door && card.is_some_and(|card| !card.refuses_programs);
    }

    /// Lets go of the door: the agent's process is over, or is begun again, or the agent said no to what it was given.
    pub(super) fn shut(&mut self) {
        self.door = None;
        self.catalog_retry = None;
        self.catalog_read = None;
    }

    /// Forgets what the old process said: the one that is begun again says it anew.
    pub(super) fn forget(&mut self) {
        // What was said of tools that were given up stays for the Thread: `servers_refused` stays too, and the new process is not given the door again.
        *self = Doorway { left_out_said: self.left_out_said, no_address_said: self.no_address_said, unreached: self.unreached.take(), ..Doorway::default() };
    }

    /// Whether a door is open now.
    pub(super) fn is_open(&self) -> bool {
        self.door.as_ref().is_some_and(|door| !door.is_closed())
    }
}

impl Engine {
    /// Cursio's own tool server of the Thread, which is the one the level of tools asked for: none where the Thread has no tools.
    fn own_server(&self) -> Option<&McpServerSpec> {
        self.opts.mcp_servers.iter().find(|server| server.name == crate::mcp_setup::NAME)
    }

    /// Whether the tools of this session are told as an address.
    pub(super) fn tools_by_door(&self) -> bool {
        self.doorway.by_door
    }

    /// Whether the card says that the agent starts only the tool servers of its own list and uses none that a request gives it (`ToolsDoor::File`, Devin): the
    /// Thread sends no list, tells the agent nothing of Cursio's tools, and says in its footer that it has none.
    pub(super) fn tools_from_own_list_only(&self) -> bool {
        self.vendor().is_some_and(|card| card.tools_door == ToolsDoor::File)
    }

    /// The footer's word for such an agent, when this Thread was to have Cursio's tools: what is so (the Thread gives none) and where the way is (the Tools page puts
    /// Cursio on the agent's own list). Said whether or not Cursio is on that list already: it is about what THIS Thread gives.
    fn own_list_state(&self) -> chat::Quiet {
        chat::Quiet {
            word: tr!("No tools").to_string(),
            reason: tr_f!("{who} starts only the tools on its own list, so this Thread has none of Cursio's.", who = self.who),
            what_to_do: tr!("Add Cursio to that list in Settings, Tools.").to_string(),
            details: String::new(),
        }
    }

    /// Whether the door of the Thread is open now.
    pub(super) fn doorway_is_open(&self) -> bool {
        self.doorway.is_open()
    }

    /// Whether the address is something the person is told of, in the one line of the Terminal form (`door_words`): it is open, and the agent is one that takes
    /// tools at an address only. An agent that starts programs (`programs_too`) has Cursio's tools as it always had them, and the address is how one of them
    /// reaches it: the screen says nothing of it, as it says nothing of a program. The footer says nothing of an open address for any agent (fix394).
    pub(super) fn door_is_news(&self) -> bool {
        self.doorway_is_open() && !self.doorway.programs_too
    }

    /// Says, once, what an agent whose card gives it its tools at an address and starts programs all the same is missing when it says it takes
    /// no address (another version of it than the card was written for): it is given the program, as every agent is, and Cursio's tool that asks the
    /// person is not in it, so the agent has no way to ask with a card. An agent that refuses programs is not told of this: its card is the one
    /// that has no program to fall back on (`servers_refused` says it has none).
    ///
    /// The note has two lines (`fix200` t4). A Thread shows the first and keeps the rest behind `Details` (`chat_ui/notes.rs`), so the first is
    /// what a person reads and has no `address` and no name of a tool in it; the second is the reason, for the one who opens it. The agent is
    /// named as its card names it (`Codex`), not as the command line spelt it.
    pub(super) fn say_no_address(&mut self, card: Option<&VendorSpec>) {
        // The ordinary stdio request serializes the list directly. Filter once at initialize,
        // before any new, resume or load request and its retries.
        let one_window = self.own_server().is_some_and(|s| s.args.iter().any(|arg| arg == "--attended"));
        if one_window {
            self.opts.mcp_servers.retain(|s| s.name == crate::mcp_setup::NAME);
        } else if !self.doorway.takes_an_address {
            let mut skipped = Vec::new();
            self.opts.mcp_servers.retain(|s| {
                if s.http_url().is_none() { return true }
                skipped.push(s.name.clone());
                false
            });
            if !skipped.is_empty() {
                let names = skipped.iter().map(String::as_str).collect::<Vec<_>>();
                self.skipped_mcp_notes.push(format!("{} does not take tools at an address. Left out: {}.", self.who, left_out_names(&names)));
            }
        }
        let wanted = card.is_some_and(|card| card.tools_door == ToolsDoor::Http && card.lacks_question_tool && !card.refuses_programs) && !self.asks_itself;
        if !wanted || self.doorway.takes_an_address || self.doorway.no_address_said || self.own_server().is_none() {
            return;
        }
        self.doorway.no_address_said = true;
        let name = card.map_or(self.who.as_str(), |card| card.display_name);
        self.skipped_mcp_notes.push(format!(
            "{}\n{}",
            tr_f!("{name} asks questions in chat", name = name),
            tr_f!("{name} does not take tools at an address, so Cursio cannot give it its tool that asks you with a card.", name = name)
        ));
    }

    /// An agent that refused the program and said it takes an address is asked again that way, once. False for the one that was asked that way
    /// already, for the one that said nothing of an address and for a Thread that has no tools of its own to give.
    pub(super) fn door_instead(&mut self) -> bool {
        if self.doorway.by_door || !self.doorway.takes_an_address || self.own_server().is_none() {
            return false;
        }
        self.doorway.by_door = true;
        true
    }

    /// An agent that was given the door and refused the request (dsh does when it cannot reach the address: it fails the session at its start, and
    /// says so in words that name no tool server) is asked again with no tool server, once: the Thread starts with none of Cursio's tools, says so in
    /// ONE quiet line, and the footer says `No tools` with the agent's own words under `Details` (`unreached_state`). False when the request carried
    /// no door (what failed was something else), when the agent wants signing in or another program holds the session (neither is about the door),
    /// when the agent has no such method (a fork falls back its own way) and when the tools were given up already. What fails again with no door is
    /// a failure like any other.
    pub(super) fn door_unreached(&mut self, failure: &Failure) -> bool {
        if !self.doorway.is_open()
            || self.servers_refused
            || failure.wants_signing_in()
            || held_by_another(failure)
            || failure.code == crate::acp::wire::NO_SUCH_METHOD
        {
            return false;
        }
        self.doorway.unreached = Some(failure.said());
        self.servers_refused = true;
        self.skipped_mcp_notes.push(tr_f!("{who} could not reach Cursio's tools, so this Thread has none", who = self.who));
        true
    }

    /// External addresses work even when this agent cannot start programs or the bot has no workspace tools.
    fn external_servers(&self) -> impl Iterator<Item = Value> {
        self.opts.mcp_servers.iter().filter(|s| s.name != crate::mcp_setup::NAME && match s.http_url() {
            Some(_) => self.doorway.takes_an_address,
            None => self.doorway.programs_too,
        }).map(McpServerSpec::to_json)
    }

    pub(super) fn door_servers(&mut self) -> Value {
        self.say_left_out();
        let Some(own) = self.own_server().cloned() else {
            return Value::Array(self.external_servers().collect());
        };
        // What `cursio mcp` is given after its own name says which tools; the pane is the one the Thread is in. The scope of one window (`ToolScope::attended`) is read from it, as the door reads it.
        let args = own.args.split_first().map(|(_, flags)| flags.to_vec()).unwrap_or_default();
        let one_window = args.iter().any(|word| word == "--attended");
        if !self.doorway.is_open() {
            let pane = own.env.iter().find(|(name, _)| name == "CURSIO_PANE").and_then(|(_, value)| value.parse().ok());
            // The scope of one window has no one to ask: the tool that asks the person and the one that asks for a secret are not its own.
            let asker = if one_window { None } else { self.thread_asker() };
            match crate::mcp_http::open_lent(crate::mcp_http::Wish { args, pane, asker }, self.thread_window()) {
                Ok(door) => {
                    if self.vendor().is_some_and(|card| card.id == crate::vendors::VendorId::Codex)
                        && let Some(tx) = self.events.clone()
                    {
                        door.wake_after_notice(move || { let _ = tx.send(Ev::Tick); });
                    }
                    self.doorway.door = Some(door);
                    self.doorway.could_not = None;
                }
                Err(why) => {
                    self.doorway.could_not = Some(why);
                    self.servers_refused = true;
                    return json!([]);
                }
            }
        }
        match self.doorway.door.as_ref() {
            Some(door) => {
                let mut servers = vec![door.entry(crate::mcp_setup::NAME)];
                if !one_window {
                    servers.extend(self.external_servers());
                }
                Value::Array(servers)
            }
            None => json!([]),
        }
    }

    /// A Codex connection reads a changed catalog lazily. Request that read without a prompt or a new connection.
    pub fn refresh_window_catalog(&mut self, socket: &std::path::Path, profile: Option<&std::path::Path>) {
        // The wake tick can arrive during load. Leave the notice on this door until Hello is ready.
        if !matches!(self.phase, Phase::Idle | Phase::Turn(_)) || !self.doorway.is_open() || self.servers_refused {
            return;
        }
        let changed = self.doorway.door.as_ref().is_some_and(crate::mcp_http::Door::take_notice);
        // Only a reply to the latest notice on this door can end the retries.
        if let Some(read) = self.doorway.catalog_read.take().filter(|_| !changed) {
            match read.try_recv() {
                Ok(true) => {
                    self.doorway.catalog_retry = None;
                    return;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    self.doorway.catalog_read = Some(read);
                    return;
                }
                _ => {}
            }
        }
        self.doorway.catalog_retry = catalog::refresh(self.doorway.catalog_retry, self.now, changed, || {
            let Some(owner) = self.codex_thread_for(self.runs, profile, || crate::codex_bridge::confirmed_thread(socket, profile)) else {
                return false;
            };
            let offered = self.doorway.door.as_ref().and_then(crate::mcp_http::Door::assistant_notice);
            let (socket, home, wake) = (socket.to_owned(), profile.map(std::path::Path::to_owned), self.events.clone());
            let (send, read) = std::sync::mpsc::channel();
            if std::thread::Builder::new().name("codex inventory".into()).spawn(move || {
                let listed = crate::codex_bridge::refresh_catalog(&socket, home.as_deref(), &owner, offered);
                if send.send(listed).is_ok() && let Some(tx) = wake {
                    let _ = tx.send(Ev::Tick);
                }
            }).is_ok() {
                self.doorway.catalog_read = Some(read);
            }
            // Reserve a retry until the status read confirms the new inventory.
            false
        });
    }

    /// The tool of a lent window for this Thread's address, where the person may lend a window to its agent here (`attended_agent::capabilities::offered_here`: Codex, on a Mac). It is listed only while a
    /// window is lent to this Thread, and each call is asked of the window's own process, which tells who calls from the connection and not from anything said (`mcp::window`). None for every other agent.
    fn thread_window(&self) -> Option<std::sync::Arc<dyn crate::mcp::window::Lent>> {
        crate::mcp::window::relayed_for(self.vendor()?.id)
    }

    /// Says, once, what an agent that takes an address only is not given: the programs of the person's library. They are programs, and it
    /// starts none: only Cursio's own tools reach it, through the door. An agent that starts programs is given them (`programs_too`), so nothing
    /// is left out and nothing is said.
    pub(super) fn say_left_out(&mut self) {
        if self.doorway.left_out_said || self.doorway.programs_too {
            return;
        }
        let others: Vec<&str> = self.opts.mcp_servers.iter().filter(|server| server.name != crate::mcp_setup::NAME && server.http_url().is_none()).map(|server| server.name.as_str()).collect();
        let words = match others.as_slice() {
            [] => return,
            names if self.own_server().is_none() || self.opts.mcp_servers.iter().any(|s| s.http_url().is_some()) => {
                format!("{} takes tools only at an address. Left out: {}.", self.who, left_out_names(names))
            }
            names => tr_n!(
                names.len(),
                "{who} takes tools only at an address, so {names} is left out: only Cursio's own tools are given to it.",
                "{who} takes tools only at an address, so {names} are left out: only Cursio's own tools are given to it.",
                who = self.who,
                names = left_out_names(names)
            ),
        };
        self.doorway.left_out_said = true;
        self.skipped_mcp_notes.push(words);
    }

    /// The footer's word when the door could not be opened.
    pub(super) fn no_door_state(&self, why: &str) -> chat::Quiet {
        chat::Quiet {
            word: tr!("No tools").to_string(),
            reason: tr_f!("Cursio could not open an address to give its tools to {who}: {why}.", who = self.who, why = why),
            what_to_do: tr!("Start a new Thread to try again.").to_string(),
            details: String::new(),
        }
    }

    /// The footer's word when the agent refused the request that carried the door: what happened and what the agent said of it.
    pub(super) fn unreached_state(&self, said: &str) -> chat::Quiet {
        chat::Quiet {
            word: tr!("No tools").to_string(),
            reason: tr_f!("{who} could not reach the address that Cursio opened for its tools, so this Thread has none.", who = self.who),
            what_to_do: tr!("Start a new Thread to try again.").to_string(),
            details: said.to_string(),
        }
    }

    /// The one line on the screen that says the door is open (a Terminal form has no footer to say it).
    pub(super) fn door_words(&self) -> String {
        let level = match self.opts.tools {
            crate::config::ChatTools::None => "on",
            level => level.word(),
        };
        tr_f!("{who} takes tools at an address: Cursio's tools ({level}) reach it at a private address of this Thread, on this computer only", who = self.who, level = level)
    }

    /// What the footer says about the tools of the Thread, and under which word: `No tools` for an agent that takes none (or for a door that
    /// would not open or could not be reached), and nothing for the rest: where tools are on, as every agent has them, nothing is said, and a door that is open
    /// and well is said nowhere in the footer (fix394: the empty Thread is the same for every agent, and the Tools page of Settings says which tools there are).
    pub(super) fn tools_quiet(&self) -> Option<(chat::QuietKey, chat::Quiet)> {
        // An agent that starts only the servers of its own list is given none, and a Thread that was to have Cursio's tools says so (one that was to have none says nothing).
        if self.tools_from_own_list_only() && self.own_server().is_some() {
            return Some((chat::QuietKey::Tools, self.own_list_state()));
        }
        if self.servers_refused && !self.pi_has_extension_tools() {
            let quiet = match (self.doorway.unreached.as_deref(), self.doorway.could_not.as_deref()) {
                (Some(said), _) => self.unreached_state(said),
                (None, Some(why)) => self.no_door_state(why),
                (None, None) => super::session::tools_state(&self.who),
            };
            return Some((chat::QuietKey::Tools, quiet));
        }
        None
    }
}

/// What an agent says when it refuses a start because a settings file of its own is invalid (Claude Code's adapter answers `session/new` with `-32603` and `data.settingsErrors`, a list of the file, the key in
/// it and what is wrong there): its own sentence, which names the file, the key and what to do about it, with the name of the code it begins with taken off (`Internal error:` says nothing, and is where the
/// line of a Thread would be cut first). None for every other refusal, and for a `settingsErrors` that holds no entry, where the agent has said nothing of a file. Such a refusal is none of the tools' and none of
/// the door's: the start is not asked for again with fewer tool servers, which would be refused in the same words after the same wait.
pub(super) fn settings_refusal(failure: &Failure) -> Option<String> {
    let listed = failure.data.as_ref()?.get("settingsErrors")?.as_array()?;
    if listed.is_empty() {
        return None;
    }
    let message = failure.message.trim();
    let said = match message.split_once(':') {
        Some((lead, rest)) if lead.trim().eq_ignore_ascii_case("internal error") => rest.trim(),
        _ => message,
    };
    (!said.is_empty()).then(|| said.to_string())
}

/// `db`, `db and docs`, `db, docs and git`: the verb that goes after them is the sentence's, for it is one of two forms of it (`tr_n!`).
fn left_out_names(names: &[&str]) -> String {
    match names {
        [one] => one.to_string(),
        [first @ .., last] => tr_f!("{names} and {last}", names = first.join(", "), last = last),
        [] => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn engine() -> Engine {
        Engine::new(Options {
            command: vec!["dsh".into(), "--profile".into(), "acp".into()],
            cwd: PathBuf::from("/work/project"),
            approve: Approve::Ask,
            prompt: None,
            once: false,
            auth: None,
            name: None,
            thoughts: false,
            interactive: true,
            color: false,
            width: 80,
            chat: true,
            resume: None,
            fork: None,
            fork_at: None,
            side: None,
            client_terminal: false,
            start_factor: 1,
            unspoken: false,
            list: false,
            tools: crate::config::ChatTools::Panes,
            mcp_servers: Vec::new(),
            checkpoints: None,
            omp_rpc: false,
        })
    }

    #[test]
    fn a_door_that_would_not_open_is_said_in_place_of_the_words_of_an_agent_that_takes_none() {
        let quiet = engine().no_door_state("the system gave no random numbers");
        assert_eq!(quiet.word, "No tools");
        assert!(quiet.reason.contains("the system gave no random numbers"), "{quiet:?}");
        assert!(!quiet.reason.contains("does not take tools"), "{quiet:?}");
    }

    /// fix125: the footer, the Terminal's line and the note of what is left out say `address`, in the words that the owner agreed to, and
    /// never the code's `door` or `HTTP` (a person has never heard of either).
    #[test]
    fn what_a_person_reads_of_the_tools_address_is_in_plain_words() {
        let mut engine = engine();
        engine.opts.mcp_servers = vec![
            McpServerSpec { name: "cursio".into(), command: "/opt/cursio/cursio".into(), args: vec!["mcp".into(), "--panes".into()], env: Vec::new() },
            McpServerSpec { name: "db".into(), command: "/opt/db/server".into(), args: Vec::new(), env: Vec::new() },
        ];
        engine.doorway.by_door = true;
        engine.door_servers();
        // The footer says nothing of an address that is open and well (fix394): the room is the same for every agent, and the Tools page of Settings says which tools.
        assert!(engine.doorway_is_open() && engine.tools_quiet().is_none(), "{:?}", engine.tools_quiet());
        let line = engine.door_words();
        assert_eq!(line, "dsh takes tools at an address: Cursio's tools (panes) reach it at a private address of this Thread, on this computer only");
        let unreached = engine.unreached_state("Internal error (could not reach the tool server at its address: connection refused)");
        assert_eq!(unreached.reason, "dsh could not reach the address that Cursio opened for its tools, so this Thread has none.");
        let refused = engine.no_door_state("permission was denied");
        assert_eq!(refused.reason, "Cursio could not open an address to give its tools to dsh: permission was denied.");
        assert_eq!(engine.skipped_mcp_notes, ["dsh takes tools only at an address, so db is left out: only Cursio's own tools are given to it."]);
        for words in [&line, &unreached.word, &unreached.reason, &refused.reason, &engine.skipped_mcp_notes[0]] {
            assert!(!words.to_lowercase().contains("door") && !words.contains("HTTP"), "a person reads `address`: {words}");
        }
    }

    /// fix125 (`w7`): an address that the computer will not open is said in the footer with the reason in words that a person can read:
    /// the cause is `io_words`' and the sentence around it has no `door`, no `HTTP` and no number of the system's.
    #[test]
    fn an_address_that_the_computer_refuses_is_said_with_the_reason_in_plain_words() {
        use crate::mcp_http::{Refusal, refused_for_this_test};
        for (refusal, why) in [
            (Refusal::Port, "permission was denied"),
            (Refusal::RandomNumbers, "this computer gave no random numbers to keep the address private"),
            (Refusal::Program, "cannot find its own program file: it is not there"),
        ] {
            let mut engine = engine();
            engine.opts.mcp_servers = vec![McpServerSpec {
                name: "cursio".into(),
                command: "/opt/cursio/cursio".into(),
                args: vec!["mcp".into(), "--panes".into()],
                env: Vec::new(),
            }];
            engine.doorway.by_door = true;
            let refused = refused_for_this_test(refusal);
            assert_eq!(engine.door_servers(), json!([]), "{refusal:?}");
            drop(refused);
            assert!(!engine.doorway_is_open(), "{refusal:?}");
            let (key, quiet) = engine.tools_quiet().expect("the footer says why there are no tools");
            assert!(matches!(key, chat::QuietKey::Tools), "{refusal:?}");
            assert_eq!(quiet.word, "No tools");
            assert_eq!(quiet.reason, format!("Cursio could not open an address to give its tools to dsh: {why}."), "{refusal:?}");
            assert_eq!(quiet.what_to_do, "Start a new Thread to try again.");
            for words in [&quiet.reason, &quiet.what_to_do] {
                assert!(!words.contains("os error") && !words.to_lowercase().contains("door") && !words.contains("HTTP"), "{refusal:?}: {words}");
            }
        }
    }

    /// fix138: what an agent that takes an address only is not given is the Library's programs and nothing else. The files of a folder are not
    /// a list that Cursio hands over (the agent reads them itself), so with Cursio's own server alone in the list nothing is said, and the note
    /// of what is left out never speaks of a folder.
    #[test]
    fn nothing_is_said_of_what_is_left_out_when_the_list_is_cursios_own_alone_and_the_note_never_names_a_folder() {
        let cursio = McpServerSpec { name: "cursio".into(), command: "/opt/cursio/cursio".into(), args: vec!["mcp".into(), "--panes".into()], env: Vec::new() };
        let mut alone = engine();
        alone.opts.mcp_servers = vec![cursio.clone()];
        alone.doorway.by_door = true;
        alone.door_servers();
        assert!(alone.skipped_mcp_notes.is_empty(), "{:?}", alone.skipped_mcp_notes);

        let mut with_library = engine();
        with_library.opts.mcp_servers = vec![cursio, McpServerSpec { name: "db".into(), command: "/opt/db/server".into(), args: Vec::new(), env: Vec::new() }];
        with_library.doorway.by_door = true;
        with_library.door_servers();
        with_library.door_servers();
        assert_eq!(with_library.skipped_mcp_notes.len(), 1, "said once: {:?}", with_library.skipped_mcp_notes);
        let note = &with_library.skipped_mcp_notes[0];
        assert!(!note.to_lowercase().contains("folder") && !note.contains("this folder names"), "{note}");
    }

    #[test]
    fn what_is_left_out_is_named_in_one_breath() {
        // Mended to the new fact (b3027): the verb that follows the names is one of the two forms of the sentence, so the helper says the names alone. The pin said `db is` and `db and docs are`.
        assert_eq!(left_out_names(&["db"]), "db");
        assert_eq!(left_out_names(&["db", "docs"]), "db and docs");
        assert_eq!(left_out_names(&["db", "docs", "git"]), "db, docs and git");
        // The sentence has the verb of the count.
        let cursio = McpServerSpec { name: "cursio".into(), command: "/opt/cursio/cursio".into(), args: vec!["mcp".into(), "--panes".into()], env: Vec::new() };
        let library = |name: &str| McpServerSpec { name: name.into(), command: "/opt/library/server".into(), args: Vec::new(), env: Vec::new() };
        let mut engine = engine();
        engine.opts.mcp_servers = vec![cursio, library("db"), library("docs")];
        engine.doorway.by_door = true;
        engine.door_servers();
        assert_eq!(engine.skipped_mcp_notes, ["dsh takes tools only at an address, so db and docs are left out: only Cursio's own tools are given to it."]);
    }

    #[test]
    fn a_wish_for_a_door_is_the_servers_flags_and_pane_and_the_door_that_opens_shuts_with_the_way() {
        let mut engine = engine();
        engine.opts.mcp_servers = vec![McpServerSpec {
            name: "cursio".into(),
            command: "/opt/cursio/cursio".into(),
            args: vec!["mcp".into(), "--read-only".into()],
            env: vec![("CURSIO_PANE".into(), "7".into())],
        }];
        engine.doorway.by_door = true;
        let servers = engine.door_servers();
        assert_eq!(servers.as_array().map(Vec::len), Some(1), "{servers}");
        assert!(engine.doorway_is_open());
        // Asked again, it is the same door and the same key.
        assert_eq!(engine.door_servers(), servers);
        engine.doorway.shut();
        assert!(!engine.doorway_is_open());
    }

    /// The scope of one window is given the address of its server and no program beside it, though the card says that the agent starts programs and the list holds one of the person's.
    /// Each of the other scopes is given what it always was (the program beside the address), so that this is what the scope does and not what the test's list says.
    #[test]
    fn the_scope_of_one_window_is_given_the_address_alone_though_the_agent_starts_programs() {
        let library = McpServerSpec { name: "db".into(), command: "/opt/db/server".into(), args: Vec::new(), env: Vec::new() };
        let with = |args: &[&str]| {
            let mut engine = engine();
            engine.opts.mcp_servers = vec![
                McpServerSpec { name: "cursio".into(), command: "/opt/cursio/cursio".into(), args: args.iter().map(|word| word.to_string()).collect(), env: Vec::new() },
                library.clone(),
            ];
            engine.doorway.by_door = true;
            engine.doorway.programs_too = true;
            engine
        };
        // Another scope: the address, and the person's program beside it.
        let beside = with(&["mcp", "--scope", "none"]).door_servers();
        assert_eq!(beside.as_array().map(Vec::len), Some(2), "{beside}");
        // The scope of one window: the address alone. Where no window can be lent its server is not begun (`mcp::window_served`), and there is nothing to say of it.
        if !cfg!(target_os = "macos") {
            return;
        }
        let mut alone = with(&["mcp", "--attended"]);
        let servers = alone.door_servers();
        assert_eq!(servers.as_array().map(Vec::len), Some(1), "{servers}");
        assert_eq!(servers[0]["name"], "cursio", "{servers}");
        assert!(alone.doorway_is_open());
    }

    #[test]
    fn codex_assistant_open_failure_cannot_strip_servers_or_replace_history() {
        for resume in [None, Some("saved-a"), Some("saved-b")] {
            for flags in [vec!["mcp"], vec!["mcp", "--panes"]] {
                let mut engine = engine();
                engine.opts.command = vec!["codex-acp".into()];
                engine.who = "codex".into();
                let id = crate::assistants::id::AssistantId::fresh(|_| false).unwrap();
                engine.opts.cwd = crate::assistants::store::Store::at(PathBuf::from("state")).home_of(&id, "desk");
                engine.opts.resume = resume.map(String::from);
                engine.opts.unspoken = true;
                engine.opts.mcp_servers = vec![cursio_server()];
                engine.opts.mcp_servers[0].args = flags.into_iter().map(String::from).collect();
                engine.opts.mcp_servers.push(db_server());
                let before = engine.opts.mcp_servers.len();
                let vendor = engine.vendor();
                engine.doorway.learn(&json!({"mcpCapabilities":{"http":true}}), vendor);
                assert!(engine.tools_by_door());
                engine.enter(Phase::Session(7));
                let mut out = Vec::new();
                engine.session_failed(Failure { code: -32602, message: "mcpServers".into(), data: None }, &mut out);
                assert_eq!(engine.opts.resume.as_deref(), resume);
                assert_eq!(engine.opts.mcp_servers.len(), before);
                assert!(!engine.servers_refused);
                assert!(out.iter().all(|item| !matches!(item, Out::Agent(_))));
            }
        }
    }

    #[test]
    fn catalog_retry_waits_for_restore_and_expires_with_its_own_door() {
        let mut engine = engine();
        engine.opts.mcp_servers = vec![cursio_server()];
        engine.door_servers();
        let socket = std::path::Path::new("unused");
        // No account is bound. The owner check must decline before any socket read.
        engine.doorway.catalog_retry = Some((Duration::ZERO, 0));
        engine.enter(Phase::Session(8));
        engine.refresh_window_catalog(socket, None);
        assert_eq!(engine.doorway.catalog_retry, Some((Duration::ZERO, 0)));
        engine.enter(Phase::Idle);
        engine.refresh_window_catalog(socket, None);
        let pending = engine.doorway.catalog_retry.unwrap();
        assert!(pending.0 > engine.now);
        engine.refresh_window_catalog(socket, None);
        assert_eq!(engine.doorway.catalog_retry, Some(pending));
        engine.now = pending.0;
        engine.refresh_window_catalog(socket, None);
        assert!(engine.doorway.catalog_retry.is_some_and(|(due, _)| due > engine.now));
        engine.enter(Phase::Asleep);
        assert!(engine.doorway.catalog_retry.is_none());
        assert!(!engine.doorway_is_open());
    }

    fn cursio_server() -> McpServerSpec {
        McpServerSpec { name: "cursio".into(), command: "/opt/cursio/cursio".into(), args: vec!["mcp".into(), "--panes".into()], env: Vec::new() }
    }

    fn db_server() -> McpServerSpec {
        McpServerSpec { name: "db".into(), command: "/opt/db/server".into(), args: vec!["--quiet".into()], env: vec![("DB_HOST".into(), "localhost".into())] }
    }

    /// The card of an agent that wants its tools at an address and starts programs all the same (fix188 t2): dsh's card with the one fact turned.
    fn card_that_starts_programs() -> VendorSpec {
        let mut card = *crate::vendors::VendorId::Dsh.spec();
        card.refuses_programs = false;
        card
    }

    #[test]
    fn an_agent_that_starts_programs_is_given_the_address_beside_the_programs_of_the_library_and_nothing_is_said_of_it() {
        let mut engine = engine();
        engine.opts.mcp_servers = vec![cursio_server(), db_server()];
        engine.doorway.learn(&json!({"mcpCapabilities": {"http": true}}), Some(&card_that_starts_programs()));
        assert!(engine.tools_by_door());
        let servers = engine.door_servers();
        let list = servers.as_array().expect("a list");
        assert_eq!(list.len(), 2, "{servers}");
        assert_eq!((&list[0]["type"], &list[0]["name"]), (&json!("http"), &json!("cursio")), "Cursio's own tools are the address, first");
        assert_eq!(list[1], db_server().to_json(), "the person's own program, as it is given to every agent");
        assert!(list.iter().all(|server| server["command"] != "/opt/cursio/cursio"), "Cursio's own program is not in the list: {servers}");
        assert!(engine.skipped_mcp_notes.is_empty(), "nothing is left out, so nothing is said: {:?}", engine.skipped_mcp_notes);
        // The address is how one of Cursio's tools reaches the agent and not news to the person: no word of it in the footer, no line of it on the screen.
        assert!(engine.doorway_is_open() && !engine.door_is_news());
        assert!(engine.tools_quiet().is_none(), "{:?}", engine.tools_quiet());
        // Asked again, it is the same address and the same key, and the programs beside it.
        assert_eq!(engine.door_servers(), servers);
    }

    #[test]
    fn an_agent_that_refuses_programs_is_given_the_address_alone_and_is_told_what_was_left_out() {
        let mut engine = engine();
        engine.opts.mcp_servers = vec![cursio_server(), db_server()];
        engine.doorway.learn(&json!({"mcpCapabilities": {"http": true}}), Some(crate::vendors::VendorId::Dsh.spec()));
        let servers = engine.door_servers();
        assert_eq!(servers.as_array().map(Vec::len), Some(1), "{servers}");
        assert_eq!(engine.skipped_mcp_notes.len(), 1, "{:?}", engine.skipped_mcp_notes);
        // dsh's address is told in the Terminal form's one line (`door_words`), as it was, and not in the footer (fix394): its empty Thread is the one of every agent.
        assert!(engine.door_is_news());
        assert!(engine.tools_quiet().is_none(), "{:?}", engine.tools_quiet());
    }

    #[test]
    fn an_agent_that_was_asked_for_the_address_because_it_refused_the_program_keeps_nothing_beside_it() {
        // No card: the agent showed by its refusal that it starts no program, so what is not Cursio's is left out, as it ever was.
        let mut engine = engine();
        engine.opts.mcp_servers = vec![cursio_server(), db_server()];
        engine.doorway.learn(&json!({"mcpCapabilities": {"http": true}}), None);
        assert!(!engine.tools_by_door());
        assert!(engine.door_instead());
        let servers = engine.door_servers();
        assert_eq!(servers.as_array().map(Vec::len), Some(1), "{servers}");
        assert!(engine.door_is_news());
    }

    #[test]
    fn an_agent_whose_card_wants_the_address_and_who_takes_none_is_told_of_what_that_costs_it_once() {
        let card = card_that_starts_programs();
        for capabilities in [json!({}), json!({"mcpCapabilities": {"http": false}})] {
            let mut engine = engine();
            engine.opts.mcp_servers = vec![cursio_server()];
            engine.doorway.learn(&capabilities, Some(&card));
            assert!(!engine.tools_by_door(), "{capabilities}: no address is asked of an agent that takes none: it is given the program");
            engine.say_no_address(Some(&card));
            engine.say_no_address(Some(&card));
            assert_eq!(engine.skipped_mcp_notes.len(), 1, "{capabilities}: said once: {:?}", engine.skipped_mcp_notes);
            let note = engine.skipped_mcp_notes[0].clone();
            // The first line is the plain one and the reason is the second line, behind `Details`; the words of neither are pinned.
            assert_eq!(note.lines().count(), 2, "{note}");
            assert!(!note.to_lowercase().contains("door") && !note.contains("HTTP"), "a person reads `address`: {note}");
            // The process that comes after is not told it again: the Thread has been.
            engine.doorway.forget();
            engine.doorway.learn(&capabilities, Some(&card));
            engine.say_no_address(Some(&card));
            assert_eq!(engine.skipped_mcp_notes.len(), 1, "{capabilities}: {:?}", engine.skipped_mcp_notes);
        }
    }

    #[test]
    fn nobody_is_told_of_a_missing_address_where_it_costs_nothing_or_was_not_wanted() {
        let starts = card_that_starts_programs();
        let said = |card: Option<&VendorSpec>, capabilities: Value, servers: Vec<McpServerSpec>| {
            let mut engine = engine();
            engine.opts.mcp_servers = servers;
            engine.doorway.learn(&capabilities, card);
            engine.say_no_address(card);
            engine.skipped_mcp_notes.len()
        };
        let none = json!({});
        // dsh refuses programs: for it the program is no way out, and what it says when it is given one is what is said (`names_servers`).
        assert_eq!(said(Some(crate::vendors::VendorId::Dsh.spec()), none.clone(), vec![cursio_server()]), 0);
        // An agent that takes an address is given it.
        assert_eq!(said(Some(&starts), json!({"mcpCapabilities": {"http": true}}), vec![cursio_server()]), 0);
        // A Thread with no tools of its own has nothing to give at an address.
        assert_eq!(said(Some(&starts), none.clone(), Vec::new()), 0);
        // A card that says `Stdio` never wanted an address, and an agent with no card never did. (This was Codex's card before its flip: fix188 t2
        // moved the pin to Claude Code's, which gives its tools as a program still.)
        assert_eq!(said(Some(crate::vendors::VendorId::Claude.spec()), none.clone(), vec![cursio_server()]), 0);
        assert_eq!(said(None, none, vec![cursio_server()]), 0);
    }

    /// What `learn` makes of a handshake and a card: whether the agent takes an address, whether the tools go by the address, and whether the person's own programs go beside it.
    fn learned(capabilities: &Value, card: Option<&VendorSpec>) -> (bool, bool, bool) {
        let mut way = Doorway::default();
        way.learn(capabilities, card);
        (way.takes_an_address, way.by_door, way.programs_too)
    }

    #[test]
    fn a_card_that_says_an_address_is_taken_gives_it_where_the_handshake_says_nothing_of_one_and_a_no_of_the_agent_is_believed() {
        use crate::vendors::VendorId;
        let hermes = VendorId::Hermes.spec();
        // Nothing of `http`: no `mcpCapabilities` at all (what Hermes Agent's real `initialize` has), an empty one, one that names only the other kind, and `http` that is no yes or no.
        for said in [json!({}), json!({"loadSession": true}), json!({"mcpCapabilities": {}}), json!({"mcpCapabilities": {"sse": true}}), json!({"mcpCapabilities": {"http": "yes"}})] {
            assert_eq!(learned(&said, Some(hermes)), (true, true, true), "{said}: the card's word, with the person's own programs beside the address (Hermes does not refuse them)");
        }
        assert_eq!(learned(&json!({"mcpCapabilities": {"http": true}}), Some(hermes)), (true, true, true), "what it says, a yes too");
        // What the agent says wins, a no too: it is given the program, and told once that it cannot ask with a card (`say_no_address`).
        assert_eq!(learned(&json!({"mcpCapabilities": {"http": false}}), Some(hermes)), (false, false, false));
        assert_eq!(learned(&json!({"mcpCapabilities": {"http": false, "sse": true}}), Some(hermes)), (false, false, false));
    }

    #[test]
    fn a_handshake_that_says_nothing_of_an_address_gives_none_to_any_other_card_and_to_no_card() {
        use crate::vendors::VendorId;
        for vendor in VendorId::ALL.into_iter().filter(|vendor| *vendor != VendorId::Hermes) {
            for said in [json!({}), json!({"mcpCapabilities": {}}), json!({"mcpCapabilities": {"http": false}})] {
                assert_eq!(learned(&said, Some(vendor.spec())), (false, false, false), "{}: {said}", vendor.spec().key);
            }
        }
        assert_eq!(learned(&json!({}), None), (false, false, false), "an agent with no card says what it says");
        assert_eq!(learned(&json!({"mcpCapabilities": {"http": true}}), None), (true, false, false), "and an address that it takes is not asked of it before it refused the program");
    }
}
