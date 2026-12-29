//! What a Manager is told after its session server was reached again, with the session server as bytes of the wire: the welcome that names its run and the list of its panes come as frames
//! (`wire::control`) that a socket hands over in pieces, between frames that are news to every connection, and are read by the parsers of the wire; the ledger is the file that it is. A
//! Windows computer gives the same bytes as any other, and a pane's number is its own only within one run of its session server, so a Manager that asked in one run is told only by the
//! session server of that run, a replacement of it that has its pane number is told only of its own work, and taking back the old request leaves the replacement's alone. Nothing here
//! opens a socket or runs a program; the Computers are simulated and the clock is a counter.

use super::super::drive::{Ask, Computers, Sent, Told, cancel, request, tick};
use super::super::facts::{Doing, Facts};
use super::super::judge::Allowance;
use super::super::ledger::{Assignment, Fault, Sending, State, Store, id_from};
use super::super::real::{closed_among, may_be_told};
use crate::testkit::dispatch_sim::{FOLDER, Sim, ask, store as ledger_for};
use crate::testkit::small::status;
use crate::wire::{self, AgentState, PaneInfo, Reply};
use std::io::Read;
use std::sync::Mutex;

/// A stream that gives at most `piece` bytes with each read, as a socket gives a frame that came in parts.
struct Pieces<'a> {
    bytes: &'a [u8],
    piece: usize,
}

impl Read for Pieces<'_> {
    fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
        let count = self.piece.min(out.len()).min(self.bytes.len());
        out[..count].copy_from_slice(&self.bytes[..count]);
        self.bytes = &self.bytes[count..];
        Ok(count)
    }
}

/// What a session server says to a command that connects: the frames that every connection is told (a pane's output, a picture of a pane) in front of its welcome and between, the welcome that
/// names its run, and the list of its panes as the answer to the request for it.
fn conversation(run: u64, panes: &[PaneInfo]) -> Vec<u8> {
    let mut bytes = wire::output(3, b"what a pane printed, which every connection is told");
    bytes.extend(wire::control(&Reply::Welcome {
        version: wire::VERSION,
        server_id: run,
        pid: 4_242,
        panes: panes.to_vec(),
        chat_tokens: true,
        parent_panes: Vec::new(),
        plugins: false,
        manager: true,
        wake: None,
        park: true,
        reads: wire::reads(),
        build: None,
    }));
    bytes.extend(wire::snapshot(3, 80, 24, b"a picture of a pane"));
    bytes.extend(wire::control(&Reply::Ok));
    bytes.extend(wire::control(&Reply::Panes(panes.to_vec())));
    bytes
}

/// What a command makes of the bytes of a conversation: the run of the server from its welcome (what comes before is let by), and then the list of its panes, the first answer of its kind.
fn hear(bytes: &[u8], piece: usize) -> (u64, Vec<PaneInfo>) {
    let mut stream = Pieces { bytes, piece };
    let run = loop {
        if let wire::Outgoing::Reply(Reply::Welcome { server_id, .. }) = wire::read_raw(&mut stream).expect("a frame").into_outgoing().expect("a reply") {
            break server_id;
        }
    };
    let panes = loop {
        if let wire::Outgoing::Reply(Reply::Panes(panes)) = wire::read_raw(&mut stream).expect("a frame").into_outgoing().expect("a reply") {
            break panes;
        }
    };
    (run, panes)
}

/// The pane of a Manager: an agent that has said how it stands, marked as a Manager.
fn a_manager(id: u32) -> PaneInfo {
    PaneInfo { process: "claude".into(), manager: true, status: Some(status(AgentState::Waiting)), ..wire::pane_info_for_test(id) }
}

/// A Thread, whose key the server holds: another conversation's agent, which a line may be typed to.
fn a_thread(id: u32) -> PaneInfo {
    PaneInfo { process: "cursio".into(), thread: true, ..wire::pane_info_for_test(id) }
}

/// The session server of this Computer as every command meets it: each question is a conversation of its own, in the bytes of the wire, with the run that the server is in and its panes then. The
/// Manager's pane is the pane that `may_be_told` finds in them, and what is typed is the line, the run and the pane.
struct Server<'a> {
    far: &'a Sim,
    state: Mutex<(u64, Vec<PaneInfo>)>,
    /// How many bytes a read gives.
    piece: usize,
    /// Whether the link finds a Computer by the letters of its name alone, as the settings do (`Config::machine`): `DevBox` is the Computer that `devbox` is.
    by_letters: bool,
    typed: Mutex<Vec<(u64, u32, String)>>,
    /// The session server is started again as the nth question whether Managers' panes are closed is answered: the number of that question, the run and the panes of the new one.
    restart_at: Mutex<Option<(u32, u64, Vec<PaneInfo>)>>,
    asked: Mutex<u32>,
}

impl<'a> Server<'a> {
    fn new(far: &'a Sim, run: u64, panes: Vec<PaneInfo>, piece: usize) -> Server<'a> {
        Server { far, state: Mutex::new((run, panes)), piece, by_letters: false, typed: Mutex::new(Vec::new()), restart_at: Mutex::new(None), asked: Mutex::new(0) }
    }

    /// The same, with a link that finds a Computer by the letters of its name alone.
    fn found_by_letters(mut self) -> Server<'a> {
        self.by_letters = true;
        self
    }

    /// The session server is started again: another run, with the panes that it has then.
    fn start_again(&self, run: u64, panes: Vec<PaneInfo>) {
        *self.state.lock().unwrap() = (run, panes);
    }

    /// The session server is started again after the nth question whether Managers' panes are closed was answered.
    fn start_again_after_question(&self, number: u32, run: u64, panes: Vec<PaneInfo>) {
        *self.asked.lock().unwrap() = 0;
        *self.restart_at.lock().unwrap() = Some((number, run, panes));
    }

    /// One conversation with the session server: its run and its panes, read from the bytes that it says.
    fn talk(&self) -> (u64, Vec<PaneInfo>) {
        let (run, panes) = self.state.lock().unwrap().clone();
        hear(&conversation(run, &panes), self.piece)
    }

    fn typed(&self) -> Vec<(u64, u32, String)> {
        self.typed.lock().unwrap().clone()
    }

    fn name(&self, computer: Option<&str>) -> Option<String> {
        computer.map(|name| if self.by_letters { name.to_ascii_lowercase() } else { name.to_string() })
    }
}

impl Computers for Server<'_> {
    fn allowed(&self) -> Vec<Allowance> {
        self.far.allowed()
    }

    fn cap(&self) -> u32 {
        self.far.cap()
    }

    fn elsewhere(&self, manager: u32) -> u32 {
        self.far.elsewhere(manager)
    }

    fn closed(&self, managers: &[u32]) -> Vec<u32> {
        let (_, panes) = self.talk();
        let closed = closed_among(&panes, managers);
        let asked = {
            let mut asked = self.asked.lock().unwrap();
            *asked += 1;
            *asked
        };
        let mut planned = self.restart_at.lock().unwrap();
        if planned.as_ref().is_some_and(|(number, ..)| *number == asked)
            && let Some((_, run, panes)) = planned.take()
        {
            self.start_again(run, panes);
        }
        closed
    }

    fn look(&self, computer: Option<&str>, ask: &Ask<'_>) -> Facts {
        self.far.look(self.name(computer).as_deref(), ask)
    }

    fn send(&self, sending: &Sending) -> Sent {
        self.far.send(&Sending { computer: self.name(sending.computer.as_deref()), ..sending.clone() })
    }

    /// What `real::tell_over` makes of the conversation that hands the line over: a Manager that asked in another run than the one it is in is gone, and else the line goes to the pane that is the Manager.
    fn tell(&self, manager: u32, run: Option<u64>, text: &str) -> Told {
        let (now, panes) = self.talk();
        if let Some(gone) = Told::of_another_run(run, now) {
            return gone;
        }
        match may_be_told(&panes, manager) {
            Ok(pane) => {
                self.typed.lock().unwrap().push((now, pane, text.to_string()));
                Told::Delivered
            }
            Err(not) => not,
        }
    }

    fn session_run(&self) -> Option<u64> {
        Some(self.talk().0)
    }
}

/// This Computer full and devbox with room for `workers`.
fn devbox_has_room(sim: &Sim, workers: u32) {
    sim.add("devbox", workers);
    sim.with(None, |host| {
        host.working = Some(1);
        host.limit = Some(1);
    });
}

/// One beat of the timer: a quarter of a minute goes by, and the steps of a placement go through the ledger.
fn beat(sim: &Sim, world: &Server<'_>, store: &Store) {
    sim.tick(15);
    tick(store, world).unwrap();
}

fn pane_of(placed: &Assignment) -> u32 {
    let State::Started { computer: Some(_), pane, .. } = placed.state else { panic!("{placed:?}") };
    pane
}

fn item(store: &Store, id: &str) -> Assignment {
    store.read().unwrap().get(id).unwrap().clone()
}

/// The ledger as an older build wrote it: it did not write down the run that a Manager asked in.
fn as_an_older_build_wrote_it(store: &Store) {
    let mut value: serde_json::Value = serde_json::from_slice(&std::fs::read(store.file()).unwrap()).unwrap();
    for entry in value["items"].as_array_mut().unwrap() {
        entry.as_object_mut().unwrap().remove("manager_server");
    }
    std::fs::write(store.file(), serde_json::to_vec_pretty(&value).unwrap()).unwrap();
}

#[test]
fn the_bytes_of_a_conversation_say_the_same_run_and_panes_in_any_pieces() {
    let panes = vec![
        PaneInfo { replaced: vec![4, 7], ..a_thread(9) },
        PaneInfo { pid: 5_320, status: Some(status(AgentState::Done)), ..a_manager(12) },
    ];
    // A run is a number of sixty-four bits: its digits are all kept through the frame, which a reader that went by a float would lose.
    let run = (1_797_678_476_123_456_789_u64 ^ (4_088_u64 << 40)).max(1);
    assert!(run > 1 << 53);
    let bytes = conversation(run, &panes);
    for piece in [1, 2, 3, 5, 7, 64, 4_096, usize::MAX] {
        assert_eq!(hear(&bytes, piece), (run, panes.clone()), "pieces of {piece}");
    }
    // A conversation that ends in the middle of a frame has no answer: it is an end of the stream, not a list of fewer panes.
    let short = &bytes[..bytes.len() - 3];
    let mut stream = Pieces { bytes: short, piece: 9 };
    let mut whole = 0;
    while let Ok(raw) = wire::read_raw(&mut stream) {
        assert!(raw.into_outgoing().is_ok());
        whole += 1;
    }
    assert_eq!(whole, 4, "the frames that came whole were read, and the list that did not was not");
}

#[test]
fn a_run_keeps_every_digit_in_the_ledger_file_and_is_the_run_of_the_server_that_says_it() {
    let sim = Sim::new();
    devbox_has_room(&sim, 3);
    let store = ledger_for(&sim, "digits");
    let run = (1_797_678_476_123_456_789_u64 ^ (4_088_u64 << 40)).max(1);
    let world = Server::new(&sim, run, vec![a_manager(7)], 3);
    let placed = request(&store, &world, ask("a")).unwrap().0;
    assert_eq!(placed.manager_server, Some(run));
    // Read back from the file by a later program.
    let again = item(&store, &placed.id);
    assert_eq!(again.manager_server, Some(run));
    assert_eq!(Told::of_another_run(again.manager_server, run), None);
    for other in [run - 1, run + 1, run ^ (1 << 40), 0] {
        assert!(matches!(Told::of_another_run(again.manager_server, other), Some(Told::Gone(_))), "{other}");
    }
}

#[test]
fn a_reconnect_to_the_same_run_hands_each_notice_over_once_whatever_the_pieces_of_the_frames() {
    for piece in [1, 2, 3, 7, 64, usize::MAX] {
        let sim = Sim::new();
        devbox_has_room(&sim, 3);
        let store = ledger_for(&sim, &format!("resume-{piece}"));
        let world = Server::new(&sim, 100, vec![a_manager(7)], piece);
        let placed = request(&store, &world, ask("a")).unwrap().0;
        let pane = pane_of(&placed);
        beat(&sim, &world, &store);
        sim.with(Some("devbox"), |host| host.worker_says(pane, Doing::Finished, Some("done a")));
        // The window reconnects between the beats: every question is a conversation of its own, with the same run.
        for _ in 0..4 {
            beat(&sim, &world, &store);
        }
        let typed = world.typed();
        assert_eq!(typed.len(), 1, "pieces of {piece}: {typed:?}");
        assert_eq!((typed[0].0, typed[0].1), (100, 7), "pieces of {piece}");
        assert!(typed[0].2.contains("done a"), "{typed:?}");
        let relay = item(&store, &placed.id).relay.unwrap();
        assert_eq!((relay.told, relay.notice, relay.ended), (1, None, None), "pieces of {piece}");
    }
}

#[test]
fn a_replacement_that_has_the_pane_number_of_the_manager_is_told_only_of_its_own_work() {
    let sim = Sim::new();
    devbox_has_room(&sim, 3);
    let store = ledger_for(&sim, "replacement");
    let world = Server::new(&sim, 100, vec![a_manager(7)], 5);
    let old = request(&store, &world, ask("a")).unwrap().0;
    let old_pane = pane_of(&old);
    beat(&sim, &world, &store);
    // The session server is started again: the pane of number 7 is another agent's, and it asks for work with the very key that the Manager before it used.
    world.start_again(200, vec![a_thread(7)]);
    let (new, made) = request(&store, &world, ask("a")).unwrap();
    assert!(made, "a key is the Manager's own, and this is not that Manager");
    let new_pane = pane_of(&new);
    assert_ne!(old.id, new.id);
    assert_eq!(old.id, id_from(7, "a"));
    assert_eq!((old.manager_server, new.manager_server), (Some(100), Some(200)));
    beat(&sim, &world, &store);
    // Both workers end in the same beat.
    sim.with(Some("devbox"), |host| {
        host.worker_says(old_pane, Doing::Finished, Some("done of the old Manager's"));
        host.worker_says(new_pane, Doing::Finished, Some("done of the replacement's"));
    });
    for _ in 0..4 {
        beat(&sim, &world, &store);
    }
    let typed = world.typed();
    assert_eq!(typed.len(), 1, "{typed:?}");
    assert_eq!((typed[0].0, typed[0].1), (200, 7));
    assert!(typed[0].2.contains("done of the replacement's") && !typed[0].2.contains("old Manager's"), "{typed:?}");
    let (old, new) = (item(&store, &old.id), item(&store, &new.id));
    let (old_relay, new_relay) = (old.relay.unwrap(), new.relay.unwrap());
    assert_eq!((old_relay.told, old_relay.notice), (0, None));
    assert!(old_relay.ended.as_deref().is_some_and(|why| why.contains("session")), "{:?}", old_relay.ended);
    assert_eq!((new_relay.told, new_relay.notice, new_relay.ended), (1, None, None));
    assert_eq!(sim.began(), 2, "nothing was started again");
}

#[test]
fn a_server_started_again_after_the_notices_were_claimed_hands_them_to_nobody() {
    let sim = Sim::new();
    devbox_has_room(&sim, 3);
    let store = ledger_for(&sim, "claimed");
    let world = Server::new(&sim, 100, vec![a_manager(7)], 11);
    let first = request(&store, &world, ask("a")).unwrap().0;
    let second = request(&store, &world, ask("b")).unwrap().0;
    let panes = [pane_of(&first), pane_of(&second)];
    beat(&sim, &world, &store);
    sim.with(Some("devbox"), |host| {
        host.worker_says(panes[0], Doing::Asking, Some("which branch?"));
        host.worker_says(panes[1], Doing::Finished, Some("done b"));
    });
    // The pass asks twice whether the Managers' panes are closed: before the workers are looked at, and after the notices were claimed, just before they are handed over. The server is started again in
    // between, and the pane of number 7 is another Thread, which is an agent that a line may be typed to, and which asked for none of it.
    world.start_again_after_question(2, 200, vec![a_thread(7)]);
    beat(&sim, &world, &store);
    assert_eq!(world.typed(), Vec::new());
    for placed in [&first, &second] {
        let relay = item(&store, &placed.id).relay.unwrap();
        assert_eq!((relay.told, relay.notice), (0, None), "it is not kept to be handed over again: nobody is left to hear it");
        assert!(relay.ended.as_deref().is_some_and(|why| why.contains("session")), "{:?}", relay.ended);
    }
    for _ in 0..4 {
        beat(&sim, &world, &store);
    }
    assert_eq!(world.typed(), Vec::new());
    assert_eq!(sim.began(), 2);
}

#[test]
fn records_that_say_no_run_go_by_the_number_and_each_is_told_once_beside_the_records_that_say_one() {
    let sim = Sim::new();
    devbox_has_room(&sim, 4);
    let store = ledger_for(&sim, "legacy");
    let world = Server::new(&sim, 100, vec![a_manager(7)], 13);
    let legacy = request(&store, &world, ask("a")).unwrap().0;
    beat(&sim, &world, &store);
    // The file of an older build holds the record without the run, and the Manager asks again before the server is started again, so that its record says its run.
    as_an_older_build_wrote_it(&store);
    assert_eq!(item(&store, &legacy.id).manager_server, None);
    let earlier = request(&store, &world, ask("b")).unwrap().0;
    assert_eq!(earlier.manager_server, Some(100));
    beat(&sim, &world, &store);
    // The server is started again, and the replacement of the Manager that has its pane number asks (the record of its run says it).
    world.start_again(200, vec![a_thread(7)]);
    let current = request(&store, &world, ask("c")).unwrap().0;
    assert_eq!(current.manager_server, Some(200));
    let panes = [pane_of(&legacy), pane_of(&earlier), pane_of(&current)];
    beat(&sim, &world, &store);
    sim.with(Some("devbox"), |host| {
        host.worker_says(panes[0], Doing::Finished, Some("done a"));
        host.worker_says(panes[1], Doing::Finished, Some("done b"));
        host.worker_says(panes[2], Doing::Finished, Some("done c"));
    });
    for _ in 0..4 {
        beat(&sim, &world, &store);
    }
    // What does not say its run is not known to be another Manager's, so it goes by the number, as it always did; what says an earlier run is told to nobody. Each notice is typed once, to that one pane.
    let typed = world.typed();
    assert_eq!(typed.len(), 2, "{typed:?}");
    assert!(typed.iter().all(|(run, pane, _)| (*run, *pane) == (200, 7)), "{typed:?}");
    for (said, times) in [("done a", 1), ("done b", 0), ("done c", 1)] {
        assert_eq!(typed.iter().filter(|(.., text)| text.contains(said)).count(), times, "{said}: {typed:?}");
    }
    let relay = item(&store, &earlier.id).relay.unwrap();
    assert_eq!((relay.told, relay.notice), (0, None));
    assert!(relay.ended.as_deref().is_some_and(|why| why.contains("session")), "{:?}", relay.ended);
}

#[test]
fn taking_back_the_old_request_leaves_the_replacements_request_key_and_place_alone() {
    let sim = Sim::new();
    devbox_has_room(&sim, 1);
    sim.with(Some("devbox"), |host| {
        host.up = false;
        host.why_down = "offline".to_string();
    });
    let store = ledger_for(&sim, "taken-back");
    let world = Server::new(&sim, 100, vec![a_manager(7)], 17);
    let old = request(&store, &world, ask("a")).unwrap().0;
    assert_eq!((old.state.clone(), old.manager_server), (State::Waiting, Some(100)));
    world.start_again(200, vec![a_thread(7)]);
    let (new, made) = request(&store, &world, ask("a")).unwrap();
    assert!(made);
    assert_eq!((new.state.clone(), new.manager_server), (State::Waiting, Some(200)));
    // The Manager that the old request was for takes it back by its id.
    assert!(matches!(cancel(&store, &old.id), Ok(State::Cancelled { .. })));
    let ledger = store.read().unwrap();
    assert_eq!(ledger.get(&new.id), Some(&new), "the replacement's request is as it was");
    assert_eq!(ledger.by_key(7, Some(200), "a").map(|found| &found.id), Some(&new.id));
    assert_eq!(ledger.by_key(7, Some(100), "a").map(|found| &found.id), Some(&old.id));
    // What each pane may see and take back: its own, and a person's shell all.
    let (old_now, new_now) = (ledger.get(&old.id).unwrap(), ledger.get(&new.id).unwrap());
    assert!(new_now.is_for(Some(7), Some(200)) && !old_now.is_for(Some(7), Some(200)));
    assert!(old_now.is_for(None, Some(200)) && new_now.is_for(None, Some(200)));
    assert_eq!(ledger.ours_on(Some("devbox"), None), 0, "no place is held for either");
    drop(ledger);
    // The Manager that asks again with its key is given its own request, not the one that was taken back.
    let (again, made) = request(&store, &world, ask("a")).unwrap();
    assert_eq!((again.id.as_str(), made), (new.id.as_str(), false));
    // And the Computer coming back is a place for the replacement's request, which is made once, with its own key.
    sim.with(Some("devbox"), |host| host.up = true);
    sim.tick(120);
    beat(&sim, &world, &store);
    let ledger = store.read().unwrap();
    let placed = ledger.get(&new.id).unwrap();
    assert!(matches!(placed.state, State::Started { computer: Some(_), .. }), "{placed:?}");
    assert!(matches!(ledger.get(&old.id).unwrap().state, State::Cancelled { .. }));
    assert_eq!((sim.began(), ledger.ours_on(Some("devbox"), None), ledger.at_work_with(placed)), (1, 1, 0));
    assert!(placed.is_for(Some(7), Some(200)) && placed.is_of(7, Some(200)));
    assert_eq!(sim.of(Some("devbox"), |host| host.sent.clone()), vec![new.id.clone()], "only the replacement's start was sent");
}

#[test]
fn a_request_that_began_is_not_taken_back_and_the_replacements_is_as_it_was() {
    let sim = Sim::new();
    devbox_has_room(&sim, 3);
    let store = ledger_for(&sim, "began");
    let world = Server::new(&sim, 100, vec![a_manager(7)], 19);
    let old = request(&store, &world, ask("a")).unwrap().0;
    world.start_again(200, vec![a_thread(7)]);
    let new = request(&store, &world, ask("a")).unwrap().0;
    let before = store.read().unwrap();
    let refused = cancel(&store, &old.id);
    assert!(matches!(refused, Err(Fault::Cannot { ref id, .. }) if *id == old.id), "{refused:?}");
    assert_eq!(store.read().unwrap(), before, "nothing in the ledger changed, the replacement's request included");
    assert!(matches!(item(&store, &new.id).state, State::Started { computer: Some(_), .. }));
}

#[test]
fn a_manager_that_was_resumed_in_its_place_is_told_at_the_pane_that_took_its_place_and_a_shell_never() {
    let sim = Sim::new();
    devbox_has_room(&sim, 3);
    let store = ledger_for(&sim, "resumed");
    let world = Server::new(&sim, 100, vec![a_manager(7)], 23);
    let placed = request(&store, &world, ask("a")).unwrap().0;
    let pane = pane_of(&placed);
    beat(&sim, &world, &store);
    // The agent of pane 7 is started again in its place (a restart): the same run, and the pane that took its place says which it took the place of.
    world.start_again(100, vec![PaneInfo { replaced: vec![7], ..a_manager(9) }]);
    sim.with(Some("devbox"), |host| host.worker_says(pane, Doing::Asking, Some("which branch?")));
    beat(&sim, &world, &store);
    let typed = world.typed();
    assert_eq!(typed.len(), 1, "{typed:?}");
    assert_eq!((typed[0].0, typed[0].1), (100, 9));
    // Its agent ends and the shell is back in front, as a Manager's pane is left: what is typed into a shell runs, so nothing is typed, and the notice waits for the agent.
    let mut shells = vec!["pwsh", "bash"];
    if cfg!(windows) {
        shells.extend(["PowerShell", "powershell", "CMD", "cmd"]);
    }
    for shell in shells {
        let sim = Sim::new();
        devbox_has_room(&sim, 3);
        let store = ledger_for(&sim, &format!("shell-{shell}"));
        let world = Server::new(&sim, 100, vec![a_manager(7)], 29);
        let placed = request(&store, &world, ask("a")).unwrap().0;
        let pane = pane_of(&placed);
        beat(&sim, &world, &store);
        world.start_again(100, vec![PaneInfo { process: shell.into(), status: None, ..a_manager(7) }]);
        sim.with(Some("devbox"), |host| host.worker_says(pane, Doing::Asking, Some("which branch?")));
        beat(&sim, &world, &store);
        assert_eq!(world.typed(), Vec::new(), "{shell}");
        let notice = item(&store, &placed.id).relay.unwrap().notice.expect("the notice waits for a taker");
        assert_eq!(notice.tries, 1, "{shell}: {notice:?}");
        // The agent is there again: the notice is handed over, once.
        world.start_again(100, vec![a_manager(7)]);
        sim.tick(40);
        beat(&sim, &world, &store);
        let typed = world.typed();
        assert_eq!(typed.len(), 1, "{shell}: {typed:?}");
        assert_eq!(typed[0].1, 7, "{shell}");
    }
}

#[test]
fn a_computer_in_other_letters_is_the_same_computer_and_a_pane_number_it_gave_again_is_not_the_old_workers() {
    let sim = Sim::new();
    devbox_has_room(&sim, 3);
    let store = ledger_for(&sim, "letters");
    let world = Server::new(&sim, 100, vec![a_manager(7)], 31).found_by_letters();
    let old = request(&store, &world, ask("a")).unwrap().0;
    let old_pane = pane_of(&old);
    beat(&sim, &world, &store);
    // Its session server is started again (the numbers of its panes begin again), and the person writes the Computer's name in other letters: it is the one Computer, and the next work goes to it under the new name.
    sim.with(Some("devbox"), |host| host.restart_server());
    sim.take_back("devbox");
    sim.allowed.lock().unwrap().push(Allowance { name: "DevBox".to_string(), workers: 3, folders: vec![FOLDER.to_string()] });
    let new = request(&store, &world, ask("b")).unwrap().0;
    let new_pane = pane_of(&new);
    assert!(matches!(&new.state, State::Started { computer: Some(name), .. } if name == "DevBox"), "{:?}", new.state);
    assert_eq!(new_pane, old_pane, "the Computer gave the number again to another worker");
    beat(&sim, &world, &store);
    sim.with(Some("devbox"), |host| host.worker_says(new_pane, Doing::Finished, Some("done b")));
    for _ in 0..4 {
        beat(&sim, &world, &store);
    }
    // The first Manager's worker is not followed in the pane of the second's: it is told that it cannot be followed, and the end of the second's worker is told of the second's alone.
    let typed = world.typed();
    assert_eq!(typed.len(), 2, "{typed:?}");
    assert!(typed.iter().all(|(run, pane, _)| (*run, *pane) == (100, 7)), "{typed:?}");
    let moved: Vec<_> = typed.iter().filter(|(.., text)| text.contains("cannot be followed")).collect();
    let finished: Vec<_> = typed.iter().filter(|(.., text)| text.contains("finished")).collect();
    assert_eq!((moved.len(), finished.len()), (1, 1), "{typed:?}");
    assert!(moved[0].2.contains("Worker a on devbox"), "{typed:?}");
    assert!(finished[0].2.contains("Worker b on DevBox") && finished[0].2.contains("done b"), "{typed:?}");
    let (old, new) = (item(&store, &old.id), item(&store, &new.id));
    assert!(matches!(old.state, State::Over { .. }), "{:?}", old.state);
    assert_eq!((old.relay.unwrap().told, new.relay.unwrap().told), (1, 1));
}
