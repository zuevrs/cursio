//! Computers that fail the way real ones do, one at a time: down, full, at another commit, without the agent, refusing a start, or making a start and losing the answer.

use crate::dispatch::drive::{Aim, Ask, Computers, Replied, Sent, Told};
use crate::dispatch::facts::{AgentFacts, Doing, Facts, Folder, Need, Project, Seen, Standing, Worker};
use crate::dispatch::judge::Allowance;
use crate::dispatch::ledger::{Order, Request, Sending, Store};
use std::collections::{BTreeMap, VecDeque};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

/// What a start does on a simulated Computer.
#[derive(Clone, Debug, PartialEq)]
pub enum Start {
    /// It begins, and the answer comes.
    Works,
    /// It is refused, and nothing begins.
    Refuses(String),
    /// It begins, and the answer is lost on the way back.
    LosesAnswer,
    /// It never arrives, and no answer comes.
    NeverArrives,
}

/// What a reply that is typed into a pane of a simulated Computer does, once the pane is confirmed to be the one that was aimed at.
#[derive(Clone, Debug, PartialEq)]
pub enum Replying {
    /// It is typed, and the answer comes.
    Takes,
    /// The Computer says no, and nothing is typed.
    Refuses(String),
    /// It is typed, and the answer is lost on the way back.
    LosesAnswer,
    /// It never arrives, and no answer comes.
    NeverArrives,
}

/// One simulated Computer.
#[derive(Clone, Debug)]
pub struct Host {
    pub up: bool,
    pub why_down: String,
    pub working: Option<u32>,
    pub limit: Option<u32>,
    pub folders: Vec<Folder>,
    pub agent: Option<AgentFacts>,
    /// The agent as a folder of its own has it (a folder may have an account of its own), by the folder; what it says besides `agent`, which is the agent in the first folder that holds a project, as
    /// an older Cursio says it. A folder that is not in it is not said.
    pub agent_in: BTreeMap<String, AgentFacts>,
    /// What changes in it between two looks: once it was looked at that many times, the agent in the folder is as given, and the next look says so.
    pub changes_after_looks: Option<(u32, String, AgentFacts)>,
    /// What the person does to the settings between two looks: once it was looked at that many times, the folders that it is allowed with are those, and the next step asks for them.
    pub narrows_after_looks: Option<(u32, Vec<String>)>,
    pub panes: Option<Vec<(u32, Standing)>>,
    /// The run of its session server, and whether its link says so (a link that does not is not confirmed, and a worker is not followed over it).
    pub server: u64,
    pub confirmed: bool,
    /// The panes that it lists for what a Manager is told of a worker there.
    pub workers: Vec<Worker>,
    pub start: Start,
    /// The keys it remembers, and the pane each began.
    pub keys: BTreeMap<String, u32>,
    /// Every start that really began there: the key, the pane, the command and the folder it was given.
    pub began: Vec<(String, u32, String, Option<String>)>,
    /// The key of every start that was sent to it.
    pub sent: Vec<String>,
    /// How many times it was looked at.
    pub looked: u32,
    /// What a reply does there, every reply that was asked for (the pane and the words, whatever came of it), and the words that really were typed into a pane.
    pub replying: Replying,
    pub replies_asked: Vec<(u32, String)>,
    pub typed: Vec<(u32, String)>,
    next: u32,
}

/// The folder that every simulated Computer holds the project in.
pub const FOLDER: &str = "/work/app";
pub const FIRST: &str = "1111111aaaa";
pub const HEAD: &str = "2222222bbbb";

impl Host {
    /// A Computer that fits: up, with room, the project at the same commit, the agent on the same account, and a start that works.
    pub fn healthy() -> Host {
        Host {
            up: true,
            why_down: String::new(),
            working: Some(0),
            limit: Some(0),
            folders: vec![Folder { path: FOLDER.to_string(), seen: Seen::Repo { first: FIRST.to_string(), head: HEAD.to_string(), dirty: false } }],
            agent: Some(AgentFacts { found: true, account: None, spent: false, models: Some(vec!["fast".to_string(), "deep".to_string()]) }),
            agent_in: BTreeMap::new(),
            changes_after_looks: None,
            narrows_after_looks: None,
            panes: Some(Vec::new()),
            server: 100,
            confirmed: true,
            workers: Vec::new(),
            start: Start::Works,
            keys: BTreeMap::new(),
            began: Vec::new(),
            sent: Vec::new(),
            looked: 0,
            replying: Replying::Takes,
            replies_asked: Vec::new(),
            typed: Vec::new(),
            next: 10,
        }
    }

    /// Makes the pane `pane` that this Computer began stand as `how` (none: gone).
    pub fn pane_is(&mut self, pane: u32, how: Option<Standing>) {
        let panes = self.panes.get_or_insert_with(Vec::new);
        panes.retain(|(number, _)| *number != pane);
        if let Some(how) = how {
            panes.push((pane, how));
        }
    }

    /// The agent in the pane `pane` says it is `doing`, with `said`, as an agent does to its server: the count of what it said goes up, and its place stands as it does (an end frees it).
    pub fn worker_says(&mut self, pane: u32, doing: Doing, said: Option<&str>) {
        let worker = self.workers.iter_mut().find(|worker| worker.pane == pane).expect("a pane that was begun");
        worker.doing = Some(doing);
        worker.serial += 1;
        worker.said = said.map(str::to_string);
        let standing = if matches!(doing, Doing::Finished | Doing::Failed) { Standing::Over } else { Standing::AtWork };
        self.pane_is(pane, Some(standing));
    }

    /// The program in the pane `pane` ends with `code`: the pane stays listed, and its place is free.
    pub fn worker_ends(&mut self, pane: u32, code: i32) {
        self.workers.iter_mut().find(|worker| worker.pane == pane).expect("a pane that was begun").ended = Some(code);
        self.pane_is(pane, Some(Standing::Over));
    }

    /// The pane `pane` is closed.
    pub fn worker_goes(&mut self, pane: u32) {
        self.workers.retain(|worker| worker.pane != pane);
        self.pane_is(pane, None);
    }

    /// Its session server is started again: another run, with no pane in it and no key remembered, and the numbers of its panes begin again.
    pub fn restart_server(&mut self) {
        self.server += 1;
        self.workers.clear();
        self.keys.clear();
        self.panes = Some(Vec::new());
        self.next = 10;
    }
}

/// The simulated world: Computers by name (`None` is this one), what the person allowed, and the clock.
pub struct Sim {
    pub hosts: Mutex<BTreeMap<Option<String>, Host>>,
    pub allowed: Mutex<Vec<Allowance>>,
    pub cap: Mutex<u32>,
    pub elsewhere: Mutex<u32>,
    /// The Managers whose panes were closed: the Computer says they are not there.
    pub closed: Mutex<Vec<u32>>,
    /// What the hand-overs to a Manager come to, in the order they are asked for; once it is empty, they are taken, unless `refuses` says why they are not.
    pub tells: Mutex<VecDeque<Told>>,
    /// A Manager's pane that takes nothing: the reason it gives.
    pub refuses: Mutex<Option<String>>,
    /// Every hand-over that was asked for: the Manager's pane, the line and what it came to.
    pub handed: Mutex<Vec<(u32, String, Told)>>,
    pub now: Arc<AtomicU64>,
}

impl Sim {
    /// A world with this Computer healthy and no other.
    pub fn new() -> Sim {
        let mut hosts = BTreeMap::new();
        hosts.insert(None, Host::healthy());
        Sim {
            hosts: Mutex::new(hosts),
            allowed: Mutex::new(Vec::new()),
            cap: Mutex::new(6),
            elsewhere: Mutex::new(0),
            closed: Mutex::new(Vec::new()),
            tells: Mutex::new(VecDeque::new()),
            refuses: Mutex::new(None),
            handed: Mutex::new(Vec::new()),
            now: Arc::new(AtomicU64::new(1_000)),
        }
    }

    /// The lines that Managers were handed and took, in order: the Manager's pane and the line.
    pub fn told(&self) -> Vec<(u32, String)> {
        self.handed.lock().unwrap().iter().filter(|(_, _, came)| *came == Told::Delivered).map(|(manager, text, _)| (*manager, text.clone())).collect()
    }

    /// How many hand-overs were asked for, taken or not.
    pub fn handed_over(&self) -> usize {
        self.handed.lock().unwrap().len()
    }

    /// Adds a Computer, healthy, and allows `workers` new workers on it.
    pub fn add(&self, name: &str, workers: u32) -> &Sim {
        self.hosts.lock().unwrap().insert(Some(name.to_string()), Host::healthy());
        self.allowed.lock().unwrap().push(Allowance { name: name.to_string(), workers, folders: vec![FOLDER.to_string()] });
        self
    }

    /// Changes one Computer (`None`: this one).
    pub fn with(&self, name: Option<&str>, change: impl FnOnce(&mut Host)) -> &Sim {
        let mut hosts = self.hosts.lock().unwrap();
        change(hosts.get_mut(&name.map(str::to_string)).expect("a simulated Computer of that name"));
        self
    }

    /// What one Computer has recorded.
    pub fn of<T>(&self, name: Option<&str>, read: impl FnOnce(&Host) -> T) -> T {
        read(self.hosts.lock().unwrap().get(&name.map(str::to_string)).expect("a simulated Computer of that name"))
    }

    /// Takes the allowance of a Computer back.
    pub fn take_back(&self, name: &str) {
        self.allowed.lock().unwrap().retain(|allowance| allowance.name != name);
    }

    pub fn tick(&self, seconds: u64) {
        self.now.fetch_add(seconds, Ordering::SeqCst);
    }

    pub fn clock(&self) -> impl Fn() -> u64 + Send + Sync + 'static {
        let now = self.now.clone();
        move || now.load(Ordering::SeqCst)
    }

    /// How many real starts began on all the Computers together.
    pub fn began(&self) -> usize {
        self.hosts.lock().unwrap().values().map(|host| host.began.len()).sum()
    }
}

impl Computers for Sim {
    fn allowed(&self) -> Vec<Allowance> {
        self.allowed.lock().unwrap().clone()
    }

    fn cap(&self) -> u32 {
        *self.cap.lock().unwrap()
    }

    fn elsewhere(&self, _manager: u32) -> u32 {
        *self.elsewhere.lock().unwrap()
    }

    fn closed(&self, managers: &[u32]) -> Vec<u32> {
        let closed = self.closed.lock().unwrap();
        managers.iter().copied().filter(|manager| closed.contains(manager)).collect()
    }

    fn look(&self, computer: Option<&str>, ask: &Ask<'_>) -> Facts {
        let mut hosts = self.hosts.lock().unwrap();
        let Some(host) = host_named(&mut hosts, computer) else { return Facts::down("no such Computer", 0) };
        host.looked += 1;
        if let Some((after, path, agent)) = host.changes_after_looks.clone()
            && host.looked > after
        {
            host.agent_in.insert(path, agent);
            host.changes_after_looks = None;
        }
        if !host.up {
            return Facts::down(host.why_down.clone(), 0);
        }
        let mut facts = Facts { working: host.working, limit: host.limit, ..Facts::default() };
        facts.folders = ask
            .folders
            .iter()
            .map(|path| host.folders.iter().find(|folder| folder.path == *path).cloned().unwrap_or(Folder { path: path.clone(), seen: Seen::Missing }))
            .collect();
        if !ask.agent.is_empty() {
            facts.agent = host.agent.clone();
            facts.agent_in_folders = ask.folders.iter().filter_map(|path| host.agent_in.get(path).map(|agent| (path.clone(), agent.clone()))).collect();
        }
        if !ask.panes.is_empty() {
            facts.panes = host.panes.clone();
            facts.server = host.confirmed.then_some(host.server);
            facts.workers = host.confirmed.then(|| host.workers.iter().filter(|worker| ask.panes.contains(&worker.pane)).cloned().collect());
        }
        if let Some((after, kept)) = host.narrows_after_looks.clone()
            && host.looked == after
        {
            host.narrows_after_looks = None;
            for entry in self.allowed.lock().unwrap().iter_mut().filter(|entry| computer == Some(entry.name.as_str())) {
                entry.folders = kept.clone();
            }
        }
        facts
    }

    fn tell(&self, manager: u32, _run: Option<u64>, text: &str) -> Told {
        let refused = self.refuses.lock().unwrap().clone().map(Told::Refused);
        let came = self.tells.lock().unwrap().pop_front().or(refused).unwrap_or(Told::Delivered);
        self.handed.lock().unwrap().push((manager, text.to_string(), came.clone()));
        came
    }

    fn can_reply(&self) -> bool {
        true
    }

    /// A reply is typed only into the pane that the conversation confirms to be the one aimed at: the run of the session server that is there now and the process of the pane are the ones in `aim`.
    /// Anything else is refused whole, and nothing is typed anywhere, whatever other Computer or pane has that number.
    fn reply(&self, aim: &Aim, text: &str) -> Replied {
        let mut hosts = self.hosts.lock().unwrap();
        let Some(host) = host_named(&mut hosts, Some(aim.computer.as_str())) else { return Replied::Refused("no such Computer".to_string()) };
        host.replies_asked.push((aim.pane, text.to_string()));
        if !host.up {
            return Replied::Refused(host.why_down.clone());
        }
        if !host.confirmed || host.server != aim.server {
            return Replied::Refused("the session server there is another run now".to_string());
        }
        match host.workers.iter().find(|worker| worker.pane == aim.pane) {
            None => return Replied::Refused("there is no such pane".to_string()),
            Some(worker) if worker.pid != aim.pid => return Replied::Refused("another program runs in that pane now".to_string()),
            Some(_) => {}
        }
        match host.replying.clone() {
            Replying::Takes => {
                host.typed.push((aim.pane, text.to_string()));
                Replied::Taken
            }
            Replying::Refuses(why) => Replied::Refused(why),
            Replying::LosesAnswer => {
                host.typed.push((aim.pane, text.to_string()));
                Replied::Lost("the connection broke".to_string())
            }
            Replying::NeverArrives => Replied::Lost("the connection broke".to_string()),
        }
    }

    fn send(&self, sending: &Sending) -> Sent {
        let mut hosts = self.hosts.lock().unwrap();
        let host = host_named(&mut hosts, sending.computer.as_deref()).expect("a start is only sent to a Computer that exists");
        host.sent.push(sending.id.clone());
        match host.start.clone() {
            Start::Works => Sent::Pane(begin(host, sending)),
            Start::Refuses(why) => Sent::Refused(why),
            Start::LosesAnswer => {
                begin(host, sending);
                Sent::Lost("the connection broke".to_string())
            }
            Start::NeverArrives => Sent::Lost("the connection broke".to_string()),
        }
    }
}

/// The Computer called `name` however it is written in capitals, as the settings find a machine (`Config::machine`); none is this one. Only the looks and starts that the world gets go by it: a
/// test that opens one Computer's record (`with`, `of`) names it as it was added.
fn host_named<'a>(hosts: &'a mut BTreeMap<Option<String>, Host>, name: Option<&str>) -> Option<&'a mut Host> {
    hosts.iter_mut().find(|(key, _)| matches!((key.as_deref(), name), (None, None)) || matches!((key.as_deref(), name), (Some(a), Some(b)) if a.eq_ignore_ascii_case(b))).map(|(_, host)| host)
}

/// What a Computer does with a start: it hands back the pane of a key it remembers, and else begins one.
fn begin(host: &mut Host, sending: &Sending) -> u32 {
    if let Some(pane) = host.keys.get(&sending.id) {
        return *pane;
    }
    let pane = host.next;
    host.next += 1;
    host.keys.insert(sending.id.clone(), pane);
    host.began.push((sending.id.clone(), pane, sending.order.words.join(" "), sending.folder.clone()));
    host.pane_is(pane, Some(Standing::AtWork));
    // Its program has the process of its own: another run of the server gives another one to the same number.
    host.workers.push(Worker { pane, pid: (host.server as u32) * 1_000 + pane, doing: Some(Doing::Working), serial: 1, said: None, ended: None });
    pane
}

/// The work that every test hands out: the project of the Manager, and a command.
pub fn need() -> Need {
    Need { agent: "claude".to_string(), model: None, account: None, project: Some(Project { name: "app".to_string(), first: FIRST.to_string(), head: HEAD.to_string(), dirty: false }) }
}

pub fn order(name: &str) -> Order {
    Order { words: vec!["claude".to_string()], name: Some(name.to_string()), prompt: Some("Do the work.".to_string()), model: None, notify: None, same_folder: false, terminal: false, folder: "/home/me/app".to_string() }
}

/// A request of the Manager in pane 7, with a key of its own.
pub fn ask(key: &str) -> Request {
    Request { manager: 7, key: Some(key.to_string()), need: need(), order: order(key) }
}

/// A ledger in a folder of its own (taken away when the test ends), with the clock of `sim`.
pub fn store(sim: &Sim, name: &str) -> Store {
    let folder = crate::testkit::scratch::fresh(&format!("dispatch-{name}"));
    Store::at(folder.join("assignments.json")).with_clock(sim.clock())
}

/// Writes the request down and holds a place for it, as the first half of a pass does, and goes no further: what a program that stops after holding a place leaves. The id of the assignment.
pub fn hold_a_place(sim: &Sim, store: &Store, key: &str) -> String {
    use crate::dispatch::drive::{Ask, Computers};
    use crate::dispatch::ledger::{Inputs, Looks, Reserved, random_id};
    let (id, _) = store.change(|ledger, now| ledger.request(ask(key), None, now, random_id)).unwrap();
    let now = sim.now.load(Ordering::SeqCst);
    let allowed = sim.allowed();
    let mut looks = Looks { here: Some(sim.look(None, &Ask { folders: &[], agent: "claude", panes: &[] }).said_at(now)), ..Looks::default() };
    for allowance in &allowed {
        looks.there.insert(allowance.name.clone(), sim.look(Some(&allowance.name), &Ask { folders: &allowance.folders, agent: "claude", panes: &[] }).said_at(now));
    }
    let took = store.change(|ledger, now| Ok(ledger.reserve(&id, &Inputs { now, allowed: &allowed, looks: &looks, cap: 6, elsewhere: 0 }))).unwrap();
    assert!(matches!(took, Reserved::Took { .. }), "{took:?}");
    id
}
