//! A station of a test's own in the place of the app's, so that a test of the window reaches what the app has only after the person's Go: the lease that the window is lent under and the word of the
//! relay that the client of the agent was offered the tool under it. The station is the real one, over a stand-in for the platform and the real adapter of the agent. The client is the real server of the
//! agent's tools (`mcp::Server`), and what it writes as its own list goes through the command's own boundary (`Relay::answer`) from the program of the Thread's pane, as the command writes it. Only the wait
//! for the tool reads this station in place of the app's (`tool_wait_of`), and the window tells it nothing in a frame: the test tells it what the window tells the app's (`up`, `agent_is`).
//! The one controller of the process is this one until it is dropped, as everywhere a test opens a Go (`attended::rig::ALONE`), so it is made before a window's lock is taken.
//!
//! Not real: the window of the system, the Mac's adapter, the socket and the process of the command (`relay_system`), the client and its agent.

// The window's tests and this station's own tests each use part of it, and a build that has neither of them leaves the rest unused.
#![allow(dead_code)]

use super::*;
use crate::mcp::window::{Lent, Lost, Under};
use crate::mcp::{Cancel, Options, Server};
use crate::screen::attended::rig::ALONE;
use crate::screen::attended::stand_in::Machine;
use crate::screen::attended::{self, uninstall};
use crate::screen::attended_agent::Attended;
use crate::screen::attended_agent::mcp::{PROBE, TOOL, listed_line, mark_of, says_lent};
use crate::screen::attended_host::AgentAdapter;
use crate::screen::attended_host::relay::{Kin, Panes, Relay};
use crate::screen::attended_host::tests::initialize;
use crate::testkit::mcp_stand::Quiet;
use std::sync::MutexGuard;
use std::sync::atomic::AtomicBool;

/// The shell of the Thread's pane, and the program of the agent's tool server that its agent started in it: the command (`IN_THREAD`) was started by the agent, which the shell started.
const SHELL: u32 = 4001;
const IN_THREAD: u32 = 5003;
/// A program that no pane's shell started: the agent of nothing that this window has.
const STRANGER: u32 = 6003;

/// How programs came to run in the pane of the Thread, and in no pane.
struct Tree;

impl Kin for Tree {
    fn parent(&self, pid: u32) -> Option<u32> {
        match pid {
            IN_THREAD => Some(5002),
            5002 => Some(5001),
            5001 => Some(SHELL),
            SHELL => Some(1),
            STRANGER => Some(6002),
            6002 => Some(1),
            _ => None,
        }
    }
}

/// A strip of the test's own.
struct Own(Mutex<ui::Ui>);

impl Face for Own {
    fn with(&self, change: &mut dyn FnMut(&mut ui::Ui)) {
        change(&mut self.0.locked());
    }
}

type Queue = Arc<Mutex<Vec<Box<dyn FnOnce() + Send>>>>;

/// The window of the Thread as the server of its agent's tools asks of it: through the command's own boundary, from the program of the agent's pane. What the production door writes to the process of
/// the window once the client was given its list (`Lent::client_listed`) is written here to the relay in the same words.
struct Door {
    relay: Arc<Relay>,
}

impl std::fmt::Debug for Door {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("Door")
    }
}

impl Lent for Door {
    fn is_lent(&self) -> bool {
        says_lent(&self.relay.answer(Some(IN_THREAD), PROBE))
    }

    fn lent_under(&self) -> Under {
        Under::of_the_answer(&self.relay.answer(Some(IN_THREAD), PROBE))
    }

    fn client_listed(&self, under: &str) {
        let _ = self.relay.answer(Some(IN_THREAD), &listed_line(under));
    }

    fn call(&self, arguments: &Value, _give_up: &AtomicBool) -> Result<Value, Lost> {
        let line = self.relay.answer(Some(IN_THREAD), &arguments.to_string());
        serde_json::from_str(&line).map_err(|_| Lost::Unanswered("what it answered is not a tool's answer".to_string()))
    }
}

/// A list of tools that the server composed for its client and that has not been written to it yet, as the server holds it until it is: written, it tells the window that the client was offered the
/// tool; not written, or written after the window was lent under another yes, it tells nothing.
pub(crate) struct Listing {
    receipt: Mutex<Option<String>>,
    /// The tool of the window was in the list.
    pub(crate) has_the_tool: bool,
}

/// The app's station as a test makes it, for as long as this is held: what it stands in for is as it was when it is dropped, whether the test ends well or not.
pub(crate) struct Isolated {
    station: Arc<Station>,
    machine: Arc<Machine>,
    strip: Arc<Own>,
    queue: Queue,
    server: Server,
    relay: Arc<Relay>,
    pane: u32,
    _alone: MutexGuard<'static, ()>,
}

impl Isolated {
    /// A station with nothing open. `pane` is the pane that the Thread of the test runs in, as the window tells it.
    pub(crate) fn new(pane: u32) -> Isolated {
        Isolated::over(pane, Machine::new())
    }

    /// The same over a platform of the test's own, which a test makes to show the window as it needs it (`Machine::over`).
    pub(crate) fn over(pane: u32, machine: Machine) -> Isolated {
        let alone = ALONE.locked();
        uninstall();
        let machine = Arc::new(machine);
        let strip = Arc::new(Own(Mutex::new(ui::Ui::new())));
        let queue: Queue = Arc::new(Mutex::new(Vec::new()));
        let run: Runner = {
            let queue = queue.clone();
            Arc::new(move |job| queue.locked().push(job))
        };
        let agent = Arc::new(AgentAdapter::standing_in(Arc::new(Attended::new())));
        let station = Station::new(machine.clone(), agent, strip.clone(), run);
        let shells = Arc::new(move |asked: u32| (asked == pane).then_some(SHELL));
        let relay = Relay::new(station.clone(), Arc::new(Tree), Arc::new(Panes::new(station.clone(), shells)));
        let door: Arc<dyn Lent> = Arc::new(Door { relay: Arc::clone(&relay) });
        let server = Server::new(&Options::default(), Box::new(Quiet)).with_window(Some(door));
        STAND_IN.with(|stood| *stood.borrow_mut() = Some(station.clone()));
        Isolated { station, machine, strip, queue, server, relay, pane, _alone: alone }
    }

    /// The jobs that the station gave to the platform's side, run in the order they were given until none is left.
    pub(crate) fn settle(&self) {
        loop {
            let jobs: Vec<_> = std::mem::take(&mut *self.queue.locked());
            if jobs.is_empty() {
                return;
            }
            for job in jobs {
                job();
            }
        }
    }

    /// What the window tells the app's station each frame: `thread` has Claude Code running in the pane of this stand, a person began it, and it is the Thread in front.
    pub(crate) fn up(&self, thread: &str) {
        self.agent_is(thread, "claude");
        self.station.select(Some(thread));
    }

    /// The window tells the station that the agent in `thread` is `agent` (the key of its card): where that is not the agent it was, what was lent to the Thread ends with its task.
    pub(crate) fn agent_is(&self, thread: &str, agent: &str) {
        self.agent_is_told_but_not_settled(thread, agent);
        self.settle();
    }

    /// The same, before the end that it posts has run: what the window says of the Thread is the new agent's already, and the task of the agent that went is still open.
    pub(crate) fn agent_is_told_but_not_settled(&self, thread: &str, agent: &str) {
        self.station.thread_began(thread, ThreadFacts { agent: agent.to_string(), initialize: initialize(), a_person_is_at_it: true, pane: Some(self.pane) });
    }

    /// The person chooses a window in the Thread's strip, the card names Claude, and they press Share: a look at the window, and a new yes of the person.
    pub(crate) fn go(&self, thread: &str) {
        let request = {
            let mut strip = self.strip.0.locked();
            let recipient = ui::Recipient { agent: "Claude".to_string(), computer: None };
            let window = ui::Scope::Window { id: 7, app: "Notes".to_string(), title: "Notes".to_string() };
            strip.choose(thread, recipient, window, ui::Asked::Person).expect("a window may be chosen");
            strip.intend(ui::Intent::Share).expect("the share asks")
        };
        self.station.request(request);
        self.settle();
    }

    /// The person presses something on the strip.
    pub(crate) fn press(&self, intent: ui::Intent) {
        let request = self.strip.0.locked().intend(intent).expect("the press asks");
        self.station.request(request);
        self.settle();
    }

    /// The person presses Stop.
    pub(crate) fn stop(&self) {
        self.press(ui::Intent::Stop);
    }

    /// The system takes back the leave to work the window that is lent, and the station takes the platform's word in at its next two ticks: the share and its task end as those of a window that was
    /// closed do.
    pub(crate) fn the_system_takes_the_access_back(&self) {
        *self.machine.access_lost.locked() = Some("accessibility was taken back".to_string());
        for _ in 0..2 {
            self.station.poll();
            self.settle();
        }
    }

    /// The system lets the window be worked again, as it did before it was taken back.
    pub(crate) fn the_system_gives_the_access_back(&self) {
        *self.machine.access_lost.locked() = None;
    }

    /// The id of the lease that the Thread holds, none where it holds none.
    pub(crate) fn lease_of(&self, thread: &str) -> Option<String> {
        attended::live()?.controller().lease_of(thread)
    }

    /// The name that the window's process gives the yes that the Thread is lent under now.
    pub(crate) fn mark(&self, thread: &str) -> Option<String> {
        self.lease_of(thread).as_deref().map(mark_of)
    }

    /// Whether the client of the Thread's agent was offered the tool under the yes that the Thread is lent under now.
    pub(crate) fn offered(&self, thread: &str) -> bool {
        self.lease_of(thread).is_some_and(|lease| self.station.offered_under(thread, &lease))
    }

    /// The server composes the answer to the client's own `tools/list`, and it is not written to the client yet.
    pub(crate) fn asks_for_the_list(&self) -> Listing {
        let receipt = Mutex::new(None);
        let message = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list", "params": {} });
        let answer = self.server.answer_with_receipt(&message, &Cancel::default(), &receipt).expect("a request is answered");
        let has_the_tool = answer["result"]["tools"].as_array().is_some_and(|tools| tools.iter().any(|tool| tool["name"] == TOOL));
        Listing { receipt, has_the_tool }
    }

    /// The list was written to the client: the server tells the window's process, if the window is lent under the yes that the list was composed under.
    pub(crate) fn writes(&self, list: &Listing) {
        self.server.settle_receipt(&list.receipt, true);
        self.settle();
    }

    /// The list could not be written: the client was not given it, and nothing is told.
    pub(crate) fn fails_to_write(&self, list: &Listing) {
        self.server.settle_receipt(&list.receipt, false);
        self.settle();
    }

    /// The client asks for its list and is given it: whether the tool was in it.
    pub(crate) fn lists_the_tool(&self) -> bool {
        let list = self.asks_for_the_list();
        self.writes(&list);
        list.has_the_tool
    }

    /// One call of the agent's tool as the command hands it over from the program of the agent's pane, through the relay: what the boundary answered, and whether the call was an error.
    pub(crate) fn calls(&self, arguments: Value) -> (Value, bool) {
        let line = self.relay.answer(Some(IN_THREAD), &arguments.to_string());
        let result: Value = serde_json::from_str(&line).expect("an answer is one JSON line");
        let text = result["content"][0]["text"].as_str().expect("the answer is text");
        (serde_json::from_str(text).expect("the text is JSON"), result["isError"] == true)
    }

    /// The agent looks at the window that is lent to its Thread.
    pub(crate) fn looks(&self) -> (Value, bool) {
        self.calls(json!({ "op": "preview" }))
    }

    /// The agent presses the Save button that its look showed.
    pub(crate) fn presses_save(&self, looked: &Value) -> (Value, bool) {
        let save = looked["tree"]["root"]["children"].as_array().and_then(|nodes| nodes.iter().find(|node| node["name"] == "Save")).expect("the Save button is in the tree").clone();
        self.calls(json!({ "op": "act", "frame": looked["tree"]["frame"], "selector": { "id": save["id"] }, "action": { "kind": "press" } }))
    }

    /// The presses that the platform was asked to make in the window, in order.
    pub(crate) fn acts_made(&self) -> Vec<Value> {
        self.machine.asked.locked().iter().filter(|request| request["op"] == "act").cloned().collect()
    }

    /// The leases that the platform was armed to work the window under, each once, in order: every one is a yes that the person gave by hand to a window that may be worked.
    pub(crate) fn leases_armed_to_work(&self) -> Vec<String> {
        let mut leases: Vec<String> = Vec::new();
        for line in self.machine.said() {
            let mut words = line.split(' ');
            if words.next() == Some("arm")
                && line.contains("acts=true")
                && let Some(lease) = words.nth(1)
                && !leases.iter().any(|known| known == lease)
            {
                leases.push(lease.to_string());
            }
        }
        leases
    }

    /// The window's own beat: the station finds out what ended a share by the controller's word (a stop that was said, a lease that ran out) and not only by what the window tells it.
    pub(crate) fn polls(&self) {
        self.station.poll();
        self.settle();
    }

    /// A program that no pane's shell started says that it listed the tool under the yes that the Thread is lent under now: the relay finds no Thread that it is the agent of, and refuses.
    pub(crate) fn a_stranger_says_it_listed(&self, thread: &str) {
        if let Some(mark) = self.mark(thread) {
            let _ = self.relay.answer(Some(STRANGER), &listed_line(&mark));
        }
    }

    /// Whether window control is open.
    pub(crate) fn is_open(&self) -> bool {
        self.station.is_open()
    }
}

impl Drop for Isolated {
    fn drop(&mut self) {
        STAND_IN.with(|stood| *stood.borrow_mut() = None);
        uninstall();
    }
}
