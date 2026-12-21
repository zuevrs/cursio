//! The steps of a placement, over what a Computer can be asked and told (`Computers`): look, hold a place, look again, write the start down, make it, write down the answer.
//!
//! Nothing here holds the file while it waits for a Computer: every step that changes the ledger is one short `Store::change`, and what a Computer says is asked between them. So a slow
//! Computer holds up one placement and no other, and what is decided is decided on the newest copy of the ledger, never on one that was read before the wait.
//!
//! Who calls it: `cursio agent start --anywhere` (`request`, which makes one pass at placing what it asked for), `cursio agent dispatch run` and the window's timer (`tick`, which goes through
//! everything that waits). They may run at the same moment, on the same ledger: a place is taken by one of them and a start is made by one of them.

use super::facts::Facts;
use super::judge::{Allowance, Target};
use super::ledger::{Assignment, Fault, Inputs, Looks, RESTARTED_DURING_START, Rechecked, Request, Reserved, Sending, State, Store, candidates, random_id, same_computer, same_run};
use std::collections::{BTreeMap, BTreeSet};

/// What a start came to, as the Computer that made it says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Sent {
    /// It began, as this pane of that Computer.
    Pane(u32),
    /// The Computer said no, and nothing was started.
    Refused(String),
    /// No answer came (the connection broke, the time ran out): the start may or may not have been made.
    Lost(String),
}

/// What came of handing a Manager a notice about its worker on another Computer (`relay`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Told {
    /// The Manager's pane took it: it is typed, or held by its server until the pane is idle.
    Delivered,
    /// It was not taken now (the pane waits for its user, its inbox is full, the server did not answer): it may be handed over again.
    Refused(String),
    /// There is nobody to tell: the Manager's pane is gone, or is no agent's (what is typed into a shell runs).
    Gone(String),
}

impl Told {
    /// What handing a line to a Manager that asked in the run `asked` of the session server comes to when the server that would take it is in the run `now`: where those differ the Manager is gone, for its
    /// number is another pane's in this run (`Computers::tell`). None where they are the same, and where the run it asked in is not known: not knowing is not another run.
    pub fn of_another_run(asked: Option<u64>, now: u64) -> Option<Told> {
        asked.filter(|then| *then != now).map(|_| Told::Gone(super::ledger::EARLIER_RUN.to_string()))
    }
}

/// What came of typing a Manager's reply into the pane of a worker on another Computer (`Computers::reply`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Replied {
    /// The pane took the words: they were typed there, once.
    Taken,
    /// The Computer said no and nothing was typed (why): the pane is not the one that was aimed at, or its Computer would not take it.
    Refused(String),
    /// No answer came (the connection broke, the time ran out): the words may or may not have arrived.
    Lost(String),
}

/// The pane that a reply is for, exactly as the Manager's ledger bound it: a Computer, a pane of that Computer's session server, and the run of that server and the process of that pane. A pane's
/// number is its own only within one run of its server, and a server that was started again gives the numbers to other panes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Aim {
    pub computer: String,
    pub pane: u32,
    pub server: u64,
    pub pid: u32,
}

/// What a Computer is asked about.
pub struct Ask<'a> {
    /// The project folders to look at (empty: none).
    pub folders: &'a [String],
    /// The agent to look for, by its program (empty: none).
    pub agent: &'a str,
    /// The panes of workers that Cursio started there, to say how each stands.
    pub panes: &'a [u32],
}

/// What the placement needs from the world: the person's settings, the Computers, and the start. A test gives it Computers of its own that fail in the ways that the real ones do.
pub trait Computers: Sync {
    /// The Computers that the person allowed new work to go to, as the config says it now. Asked again at every step that can send, so that a Computer that was taken back is not sent to.
    fn allowed(&self) -> Vec<Allowance>;
    /// How many workers one Manager may have at work (`orchestration.max_children`).
    fn cap(&self) -> u32;
    /// How many workers of `manager` are at work on this Computer that the ledger does not hold: the ones that were started the usual way.
    fn elsewhere(&self, manager: u32) -> u32;
    /// Which of these Managers' panes are no longer on this Computer. A server that cannot be asked, or that has no pane at all (its panes may not be back yet), says none: not knowing is not gone.
    fn closed(&self, _managers: &[u32]) -> Vec<u32> {
        Vec::new()
    }
    /// What `computer` (none: this one) says of itself. A Computer that cannot be reached is `Facts::down`; this never waits long.
    fn look(&self, computer: Option<&str>, ask: &Ask<'_>) -> Facts;
    /// Makes the start on the Computer, with `sending.id` as its key. It is called once for an assignment: what it does not answer is never asked for again.
    fn send(&self, sending: &Sending) -> Sent;
    /// Hands the Manager in pane `manager` of this Computer the line `text`, as an agent's words and never as the user's. It is the only way anything of a worker on another Computer reaches its
    /// Manager, and it is made again where it was not taken (`relay`). `run` is the run of the session server that the Manager was a pane of when it asked (`Assignment::manager_server`), where that
    /// is known. It is compared with the run of the server that takes the line by the very conversation that hands the line over (`Told::of_another_run`), so that a server that was started again
    /// after the last look, or between two hand-overs of one pass, cannot give the line to the pane that has the number now: that is `Told::Gone`. None goes by the number alone.
    fn tell(&self, _manager: u32, _run: Option<u64>, _text: &str) -> Told {
        Told::Refused("this world tells no Manager".to_string())
    }
    /// The run of this Computer's session server that is there now. A pane's number is its own only within one run, and a server that was started again gives the numbers to other panes, so the
    /// run that a Manager asked in is written down with its work (`Assignment::manager_server`) and compared with this one before anything is started or told for it, and again after a start on this
    /// Computer was made (`send_held`). None where the server cannot be asked: not knowing is not another run.
    fn session_run(&self) -> Option<u64> {
        None
    }
    /// Whether this world can type a reply into a worker's pane on another Computer (`reply`). A window offers such a worker to a reply only where it can, so that nothing is listed that cannot be told.
    fn can_reply(&self) -> bool {
        false
    }
    /// Types `text` into the pane `aim` and says what came of it. It is asked only for a pane that was just looked at and found to be that worker's, and it confirms that again on the very conversation
    /// that carries the words: where the run of the session server there, or the process of the pane, is not the one in `aim`, nothing is typed and the answer is `Replied::Refused`. It is made once
    /// for one try: what it does not answer is never asked for again by itself (a reply that may have arrived is the person's to look at, never sent again from here).
    fn reply(&self, _aim: &Aim, _text: &str) -> Replied {
        Replied::Refused("this world types nothing into a pane of another Computer".to_string())
    }
}

/// How an assignment stands after a step.
pub type Placed = Assignment;

/// How old what a Computer said may be, in seconds, for the start to go on it without a second look at it, and for a request that comes soon after another to choose by it without a look of its own. A
/// Computer other than this one is looked at again right before a start of work that names an account, whatever the age (`send_held`).
const RECHECK_AFTER: u64 = 5;

/// What was asked of each Computer during one pass, so that many assignments that wait do not ask the same Computer many times.
#[derive(Default)]
pub struct Seen {
    by_computer: BTreeMap<(Option<String>, String), Facts>,
}

/// Asks for a place for new work and makes one pass at placing it. The answer is the assignment as it stands, and whether it is new: a Manager that asks again with its key is given the one
/// it made.
pub fn request(store: &Store, world: &dyn Computers, request: Request) -> Result<(Placed, bool), Fault> {
    // The run of the session server that the Manager is a pane of, asked before the ledger is taken, and written down in the step that makes the assignment: a program that asks later, after the
    // server was started again, would find the Manager's number to be another pane's and write that run down. It is also the run that the Manager's key is looked for in.
    let run = if request.manager == 0 { None } else { world.session_run() };
    // A Manager that asks again with its key is told how its assignment stands, whatever has been allowed since: the Manager of this run, not the pane of an earlier run that had its number.
    let known = request.key.as_deref().is_some_and(|key| store.read().is_ok_and(|ledger| ledger.by_key(request.manager, run, key).is_some()));
    if !known && world.allowed().is_empty() {
        return Err(Fault::NoneAllowed);
    }
    let (id, new) = store.change(|ledger, now| ledger.request(request, run, now, random_id))?;
    Ok((place(store, world, &id, &mut Seen::default())?, new))
}

/// One pass at one assignment: if it waits, a place for it. What is further along is left as it is.
pub fn place(store: &Store, world: &dyn Computers, id: &str, seen: &mut Seen) -> Result<Placed, Fault> {
    let ledger = store.read()?;
    let Some(item) = ledger.get(id) else { return Err(Fault::Unknown(id.to_string())) };
    match item.state {
        State::Waiting => {}
        _ => return Ok(item.clone()),
    }
    let allowed = world.allowed();
    let looks = look_everywhere(world, &allowed, item, store.now(), seen);
    let (cap, elsewhere) = (world.cap(), world.elsewhere(item.manager));
    let reserved = store.change(|ledger, now| Ok(ledger.reserve(id, &Inputs { now, allowed: &allowed, looks: &looks, cap, elsewhere })))?;
    if let Reserved::Took { computer, .. } = reserved {
        send_held(store, world, id, computer.as_deref(), &looks)?;
    }
    current(store, id)
}

/// Looks again at the place that is held for `id`, and when it still fits writes the start down as sent, makes it, and writes down what it came to.
fn send_held(store: &Store, world: &dyn Computers, id: &str, computer: Option<&str>, earlier: &Looks) -> Result<(), Fault> {
    let ledger = store.read()?;
    let Some(item) = ledger.get(id) else { return Ok(()) };
    let (now, manager_run) = (store.now(), item.manager_server);
    // Looked at again, with the settings as they are now: a Computer that was taken back, or filled, or whose commit moved since the first look is not sent to.
    let mut looks = Looks::default();
    let folders: Vec<String> = world.allowed().iter().find(|allowance| same_computer(Some(&allowance.name), computer)).map(|allowance| allowance.folders.clone()).unwrap_or_default();
    // A look of a few seconds ago is not asked for again, except where an account can be confused: the account of the agent on another Computer has to be the one the work names (`judge`), and the start
    // says nothing of it, so what that Computer says right before the start, of the folder that was chosen, is all that stands between the work and another account. However new the look that chose it
    // is, and however many folders the Computer lists, or listed when it was chosen. This Computer is not asked for its account: it is the Manager's own.
    let account_matters = computer.is_some() && item.need.account.is_some();
    let known = earlier.of(computer).filter(|facts| !account_matters && now.saturating_sub(facts.at) <= RECHECK_AFTER);
    let facts = match known {
        Some(facts) => facts.clone(),
        None => world.look(computer, &Ask { folders: &folders, agent: &item.need.agent, panes: &[] }).said_at(now),
    };
    match computer {
        None => looks.here = Some(facts),
        Some(name) => {
            looks.there.insert(name.to_string(), facts);
        }
    }
    let allowed = world.allowed();
    let (cap, elsewhere) = (world.cap(), world.elsewhere(item.manager));
    let rechecked = store.change(|ledger, now| Ok(ledger.recheck(id, &Inputs { now, allowed: &allowed, looks: &looks, cap, elsewhere })))?;
    if !matches!(rechecked, Rechecked::Fits { .. }) {
        return Ok(());
    }
    // The looks above can take long, and the session server may have been started again since this pass began: the Manager's number is another pane's then, and a start made for it would be a child
    // of that pane and wake it when it ends. The run is asked as late as it can be, before the ledger is taken, and what a Manager of an earlier run holds is let go of in the very step that writes
    // the start down.
    let run = world.session_run();
    // Written down BEFORE it is made. If this program dies from here to the answer, the assignment says `Sent`, and once `ACK_WAIT` has passed it is held for the person: it is never sent again.
    let marked = store.change(|ledger, now| {
        if let Some(run) = run {
            ledger.let_go_of_stale(run, now);
        }
        Ok(ledger.mark_sent(id, now))
    })?;
    let Some(sending) = marked else { return Ok(()) };
    let mut sent = world.send(&sending);
    // A start made on this Computer is a child of the pane that its program names, in whichever run of the session server takes it, and that program connects after the run was asked above. If the
    // server was started again in between, the pane that has the Manager's number is another pane and the worker may be its child: it is not followed as the Manager's, and it is not closed, since
    // its pane cannot be told from here, but held for the person and never made again, as every start that cannot be told. A start on another Computer carries no pane of this one's, one that was
    // refused began nothing, and a server that cannot say its run is not another run.
    if matches!(sent, Sent::Pane(_)) && sending.computer.is_none() && sending.manager != 0 {
        let after = world.session_run();
        if [run, manager_run].into_iter().any(|then| !same_run(then, after)) {
            sent = Sent::Lost(RESTARTED_DURING_START.to_string());
        }
    }
    store.change(|ledger, now| {
        ledger.result(id, sent, now);
        Ok(())
    })
}

fn current(store: &Store, id: &str) -> Result<Placed, Fault> {
    store.read()?.get(id).cloned().ok_or_else(|| Fault::Unknown(id.to_string()))
}

/// What this Computer and each Computer that was allowed say, asked at the same time.
fn look_everywhere(world: &dyn Computers, allowed: &[Allowance], item: &Assignment, now: u64, seen: &mut Seen) -> Looks {
    // Each candidate brings its own folders: a Computer is not found again by its name, which the settings may write in other capitals than an entry does.
    let wanted: Vec<(Option<&str>, &[String])> = candidates(allowed)
        .into_iter()
        .map(|(name, target)| {
            let folders = match target {
                Target::Here => &[][..],
                Target::There(allowance) => allowance.folders.as_slice(),
            };
            (name, folders)
        })
        .collect();
    let agent = item.need.agent.as_str();
    let fresh = |name: Option<&str>| seen.by_computer.get(&(name.map(str::to_string), agent.to_string())).filter(|facts| now.saturating_sub(facts.at) <= RECHECK_AFTER).cloned();
    let (kept, to_ask): (Vec<_>, Vec<_>) = wanted.into_iter().map(|(name, folders)| (name, folders, fresh(name))).partition(|(_, _, kept)| kept.is_some());
    let asked: Vec<(Option<&str>, Facts)> = std::thread::scope(|scope| {
        let handles: Vec<_> = to_ask
            .iter()
            .map(|(name, folders, _)| scope.spawn(move || (*name, world.look(*name, &Ask { folders, agent, panes: &[] }).said_at(now))))
            .collect();
        handles.into_iter().filter_map(|handle| handle.join().ok()).collect()
    });
    let mut looks = Looks::default();
    let all = kept.into_iter().filter_map(|(name, _, facts)| facts.map(|facts| (name, facts))).chain(asked);
    for (name, facts) in all {
        seen.by_computer.insert((name.map(str::to_string), agent.to_string()), facts.clone());
        match name {
            None => looks.here = Some(facts),
            Some(name) => {
                looks.there.insert(name.to_string(), facts);
            }
        }
    }
    looks
}

/// How long an assignment that waits is left alone between two looks, in seconds: a short while at first and a longer one the longer it has waited, up to five minutes, so that work that
/// waits for a Computer that is gone does not ask it all day.
pub fn pause_for(waited: u64) -> u64 {
    (15 + waited / 10).min(300)
}

/// One pass at everything: places whose lease ran out are let go of, what waited too long is refused, starts that were never answered are held for the person, workers that are over free their
/// places, and each assignment that waits gets a pass at a place, the oldest first. Every step that fails is left for the next pass.
pub fn tick(store: &Store, world: &dyn Computers) -> Result<Vec<Placed>, Fault> {
    store.change(|ledger, now| {
        ledger.release_stale(now);
        ledger.expire(now);
        ledger.hold_unanswered(now);
        Ok(())
    })?;
    let_go_of_closed(store, world)?;
    reap(store, world)?;
    deliver(store, world)?;
    let ledger = store.read()?;
    let now = store.now();
    let mut seen = Seen::default();
    let mut changed = Vec::new();
    for item in ledger.waiting() {
        if item.looked != 0 && now.saturating_sub(item.looked) < pause_for(now.saturating_sub(item.made)) {
            continue;
        }
        if let Ok(placed) = place(store, world, &item.id, &mut seen)
            && placed.state != State::Waiting
        {
            changed.push(placed);
        }
    }
    Ok(changed)
}

/// Lets go of the work that waits for a Manager that was closed: closing a Manager ends the workers that it started, and work that is not started yet is one of them. A start that was sent or
/// that began is left as it is, and so is work that no Manager asked for (a person's own command); only what was to be told to that Manager of a worker on another Computer is let go of, for nobody is
/// left to tell.
pub fn let_go_of_closed(store: &Store, world: &dyn Computers) -> Result<(), Fault> {
    let managers: BTreeSet<u32> = store.read()?.items.iter().filter(|item| item.state == State::Waiting || item.relaying()).map(|item| item.manager).filter(|manager| *manager != 0).collect();
    if managers.is_empty() {
        return Ok(());
    }
    let closed = world.closed(&managers.into_iter().collect::<Vec<u32>>());
    // A Manager's number is another pane's once the session server was started again: what it handed out in the run before is let go of too (`Assignment::manager_server`), whether or not a pane has its
    // number now. Where the server cannot say which run it is, nothing is let go of for that.
    let run = world.session_run();
    let earlier = run.is_some_and(|run| store.read().is_ok_and(|ledger| ledger.items.iter().any(|item| item.of_an_earlier_run(run))));
    if closed.is_empty() && !earlier {
        return Ok(());
    }
    store.change(|ledger, now| {
        ledger.let_go_of_closed(&closed, now);
        ledger.relay_close(&closed);
        if let Some(run) = run {
            ledger.let_go_of_stale(run, now);
        }
        Ok(())
    })
}

/// Looks at the panes of the workers that are at work or followed, once for each Computer, and with what each says: tells what a Manager is to be told of a worker on another Computer (`relay`)
/// and frees the places of workers that their Computer says are over or gone.
fn reap(store: &Store, world: &dyn Computers) -> Result<(), Fault> {
    let ledger = store.read()?;
    let mut panes: BTreeMap<Option<String>, Vec<u32>> = BTreeMap::new();
    for item in &ledger.items {
        if let State::Started { computer, pane, .. } = &item.state {
            panes.entry(computer.clone()).or_default().push(*pane);
        }
    }
    // A worker that is over may be asked of again, by its Manager: it is followed as long as its pane is.
    for (computer, pane) in ledger.followed() {
        panes.entry(Some(computer)).or_default().push(pane);
    }
    for asked in panes.values_mut() {
        asked.sort_unstable();
        asked.dedup();
    }
    let computers: BTreeSet<Option<String>> = panes.keys().cloned().collect();
    for computer in computers {
        let asked = panes.get(&computer).map(Vec::as_slice).unwrap_or_default();
        let facts = world.look(computer.as_deref(), &Ask { folders: &[], agent: "", panes: asked }).said_at(store.now());
        store.change(|ledger, now| {
            // What is to be told is decided before the places are freed: the same look says both.
            if let Some(name) = computer.as_deref() {
                ledger.relay_decide(name, asked, &facts, now);
            }
            ledger.reap(computer.as_deref(), asked, &facts, now);
            Ok(())
        })?;
    }
    Ok(())
}

/// Hands each notice that is due to the pane of the Manager it is for, and writes down what came of it. The notice is claimed in the ledger first, so that of two programs that go through the same
/// ledger one hands it over; a Manager whose pane was closed is not told, and its notices are let go of. The claims of one pass are handed over one after the other, and what is true of the session
/// server at the start of the pass is not true of the later ones: each is looked at again in the ledger just before it is handed over (`relay_holds`), and is handed over with the run that its Manager
/// asked in (`Computers::tell`), so that a server that was started again between two hand-overs gives a later one to nobody.
fn deliver(store: &Store, world: &dyn Computers) -> Result<(), Fault> {
    let claims = store.change(|ledger, now| Ok(ledger.relay_take(now)))?;
    if claims.is_empty() {
        return Ok(());
    }
    let managers: BTreeSet<u32> = claims.iter().map(|claim| claim.manager).collect();
    let closed = world.closed(&managers.into_iter().collect::<Vec<u32>>());
    for claim in claims {
        if !store.read()?.relay_holds(&claim) {
            continue;
        }
        let told = if closed.contains(&claim.manager) {
            Told::Gone("the Manager that asked for it was closed".to_string())
        } else {
            world.tell(claim.manager, claim.server, &claim.text)
        };
        store.change(|ledger, now| {
            ledger.relay_told(&claim, &told, now);
            Ok(())
        })?;
    }
    Ok(())
}

/// Takes an assignment back, if it was not sent.
pub fn cancel(store: &Store, id: &str) -> Result<State, Fault> {
    store.change(|ledger, now| ledger.cancel(id, now))
}
