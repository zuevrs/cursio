//! Who a call comes from (`identity`), read off a table of programs that stands in for the system's list: a pane, the engine that runs in it, the agents that the engine started with the holder that
//! sits beside each, the tool servers that an agent started, and the window's list of Threads. Nothing here starts a program or asks the system.

use super::identity::*;
use std::collections::{HashMap, HashSet};

const SHELL: u32 = 4001;
const ENGINE: u32 = 5001;
const PANE: u32 = 11;
const BEGAN: u64 = 1_000;
const THREAD: &str = "thread-a";

/// What the system lists: who started each program, what it says of the programs it says something of (a program with nothing said is gone), and the programs that run and are left out of the
/// list of what their parent started.
#[derive(Default)]
struct Programs {
    parents: HashMap<u32, u32>,
    facts: HashMap<u32, Facts>,
    unlisted: HashSet<u32>,
}

impl Programs {
    fn add(&mut self, pid: u32, parent: u32, kind: Kind, began: u64) {
        self.parents.insert(pid, parent);
        self.facts.insert(pid, Facts { began: Some(began), kind });
    }

    /// A program that ended and was taken: the system lists it no more.
    fn ends(&mut self, pid: u32) {
        self.parents.remove(&pid);
        self.facts.remove(&pid);
        self.unlisted.remove(&pid);
    }

    /// What a program becomes when the one that started it ends: the system's first program takes it, and it is under none of the window's.
    fn left_behind(&mut self, pid: u32) {
        self.parents.insert(pid, 1);
    }

    /// A program that runs and whose words the system does not say.
    fn goes_unsaid(&mut self, pid: u32) {
        self.facts.get_mut(&pid).expect("a program that is listed").kind = Kind::Unsaid;
    }

    /// A program of which the system does not say when it began.
    fn began_unsaid(&mut self, pid: u32) {
        self.facts.get_mut(&pid).expect("a program that is listed").began = None;
    }
}

impl Kin for Programs {
    fn parent(&self, pid: u32) -> Option<u32> {
        self.parents.get(&pid).copied()
    }

    fn facts(&self, pid: u32) -> Option<Facts> {
        self.facts.get(&pid).cloned()
    }

    fn started_by(&self, pid: u32) -> Vec<u32> {
        let mut started: Vec<u32> =
            self.parents.iter().filter(|(child, parent)| **parent == pid && !self.unlisted.contains(*child)).map(|(child, _)| *child).collect();
        started.sort_unstable();
        started
    }
}

/// The window: the system's list, and the Threads with the pane each is in and the program that the session says each pane has.
struct World {
    programs: Programs,
    panes: Vec<(String, u32)>,
    shells: HashMap<u32, u32>,
}

impl Seats for World {
    fn thread_at(&self, pid: u32) -> Option<String> {
        match self.seat_at(pid) {
            Seat::Thread(thread) => Some(thread),
            Seat::Nobody | Seat::Several => None,
        }
    }

    fn seat_at(&self, pid: u32) -> Seat {
        seat_among(pid, &self.panes, &|pane: u32| self.shells.get(&pane).copied())
    }
}

/// The number of the holder that the engine starts beside the agent `root`.
fn holder_of(root: u32) -> u32 {
    root + 9_000
}

impl World {
    /// One Thread in one pane, with the engine in the pane's shell; no agent yet.
    fn new() -> World {
        let mut programs = Programs::default();
        programs.add(SHELL, 3000, Kind::Plain, BEGAN - 60);
        programs.add(ENGINE, SHELL, Kind::Engine, BEGAN);
        World { programs, panes: vec![(THREAD.to_string(), PANE)], shells: HashMap::from([(PANE, SHELL)]) }
    }

    /// An agent that the engine starts in a group of its own, the holder that it starts beside it, and a tool server that the agent starts. The system gives no name to any of them: the agent is
    /// told by its holder and its start, so it may be any program.
    fn starts_agent(&mut self, root: u32, tool: u32, began: u64) {
        self.programs.add(root, ENGINE, Kind::Plain, began);
        self.programs.add(holder_of(root), ENGINE, Kind::Holder(root), began);
        self.programs.add(tool, root, Kind::Plain, began);
    }

    fn asks(&self, pid: u32) -> Result<String, &'static str> {
        sender_of(Some(pid), &self.programs, self)
    }
}

fn thread() -> Result<String, &'static str> {
    Ok(THREAD.to_string())
}

#[test]
fn the_agent_under_an_engine_and_its_tool_are_the_threads_of_the_pane() {
    let mut world = World::new();
    world.starts_agent(5002, 5003, BEGAN + 1);
    assert_eq!(world.asks(5003), thread(), "the tool server of the agent");
    assert_eq!(world.asks(5002), thread(), "a command that the agent itself runs");
    assert_eq!(world.asks(ENGINE), thread(), "the engine's own process has no agent under it, and is the Thread's");
    assert_eq!(world.asks(SHELL), thread(), "the program of the pane itself");
}

#[test]
fn an_agent_that_the_engine_replaced_is_refused_while_it_runs_and_the_one_that_runs_now_is_served() {
    let mut world = World::new();
    world.starts_agent(5002, 5003, BEGAN + 1);
    assert_eq!(world.asks(5003), thread(), "the first agent is the only one");
    world.starts_agent(5102, 5103, BEGAN + 4);
    assert_eq!(world.asks(5003), Err(LATER), "its tool server, now that another agent began later, whatever program that is");
    assert_eq!(world.asks(5002), Err(LATER), "and a command that it runs itself");
    assert_eq!(world.asks(5103), thread(), "the agent that began later is the Thread's");
}

#[test]
fn the_one_that_runs_now_is_served_as_the_replaced_one_ends_and_is_never_refused_for_it() {
    let mut world = World::new();
    world.starts_agent(5002, 5003, BEGAN + 1);
    world.starts_agent(5102, 5103, BEGAN + 4);
    assert_eq!(world.asks(5103), thread(), "while the other runs");
    world.programs.left_behind(5003);
    assert!(world.asks(5003).is_err(), "a tool server that its agent left behind is under none of the window's programs");
    assert_eq!(world.asks(5103), thread(), "with the other's tool server left behind");
    world.programs.ends(5003);
    world.programs.ends(5002);
    assert!(world.asks(5003).is_err(), "a program that has ended asks no more");
    assert_eq!(world.asks(5103), thread(), "with the other gone, though its holder is there for a moment more");
}

#[test]
fn a_holder_whose_agent_is_gone_is_no_other_agent() {
    let mut world = World::new();
    world.starts_agent(5002, 5003, BEGAN + 1);
    world.programs.add(holder_of(7), ENGINE, Kind::Holder(7), BEGAN + 20);
    assert_eq!(world.asks(5003), thread(), "a holder that names a group whose leader is no program of the engine's holds nothing that runs");
    world.programs.add(7, 3000, Kind::Plain, BEGAN + 30);
    assert_eq!(world.asks(5003), thread(), "and the number having been given to another program, that began later and is not the engine's, changes nothing");
    world.programs.ends(5002);
    world.starts_agent(5102, 5103, BEGAN + 2);
    assert_eq!(world.asks(5103), thread(), "the holder of an agent that ended is not an agent set beside the one that runs");
}

#[test]
fn two_agents_that_began_together_are_both_refused_until_one_is_gone() {
    let mut world = World::new();
    world.starts_agent(5002, 5003, BEGAN + 1);
    world.starts_agent(5102, 5103, BEGAN + 1);
    assert_eq!(world.asks(5003), Err(TOGETHER));
    assert_eq!(world.asks(5103), Err(TOGETHER), "neither can be told from the agent that runs now");
    world.programs.ends(5003);
    world.programs.ends(5002);
    assert_eq!(world.asks(5103), thread(), "the one that is left is the agent that runs now");
}

#[test]
fn of_three_starts_only_the_last_is_served() {
    let mut world = World::new();
    world.starts_agent(5002, 5003, BEGAN + 1);
    world.starts_agent(5102, 5103, BEGAN + 3);
    world.starts_agent(5202, 5203, BEGAN + 6);
    assert_eq!(world.asks(5003), Err(LATER));
    assert_eq!(world.asks(5103), Err(LATER));
    assert_eq!(world.asks(5203), thread());
}

#[test]
fn a_tool_server_that_was_started_again_under_the_same_agent_is_served() {
    let mut world = World::new();
    world.starts_agent(5002, 5003, BEGAN + 1);
    world.programs.ends(5003);
    world.programs.add(5004, 5002, Kind::Plain, BEGAN + 9);
    assert_eq!(world.asks(5004), thread(), "the agent is the same, and so is the Thread");
    assert!(world.asks(5003).is_err(), "the one that ended asks no more");
}

#[test]
fn a_call_is_judged_by_the_programs_that_run_when_it_is_read_and_not_when_its_program_began() {
    let mut world = World::new();
    world.starts_agent(5002, 5003, BEGAN + 1);
    assert_eq!(world.asks(5003), thread(), "the call arrives while the agent is the only one");
    world.starts_agent(5102, 5103, BEGAN + 5);
    assert_eq!(world.asks(5003), Err(LATER), "the same program asks again once the Thread's agent has been replaced");
    world.programs.ends(5002);
    world.programs.ends(5003);
    assert!(world.asks(5003).is_err(), "and once it has ended");
}

#[test]
fn a_tool_server_that_the_engine_runs_is_not_an_agent_and_is_not_set_beside_one() {
    let mut world = World::new();
    world.starts_agent(5002, 5003, BEGAN + 1);
    // What an omp Thread's engine starts for it: servers in groups of their own, after the agent and in the same second, and a helper in the engine's own group. None of them has a holder.
    world.programs.add(5301, ENGINE, Kind::Plain, BEGAN + 8);
    world.programs.add(5302, ENGINE, Kind::Plain, BEGAN + 1);
    world.programs.add(5303, ENGINE, Kind::Plain, BEGAN + 9);
    assert_eq!(world.asks(5003), thread(), "the agent is served, however late and however like it the servers began");
    world.programs.add(5311, 5301, Kind::Plain, BEGAN + 8);
    assert_eq!(world.asks(5311), Err(NOT_HELD), "a program of a server is not an agent's");
    assert_eq!(world.asks(5303), Err(NOT_HELD), "and nor is a program of the engine's own");
}

#[test]
fn a_program_under_the_engine_that_no_holder_holds_is_refused() {
    let mut world = World::new();
    world.programs.add(5002, ENGINE, Kind::Plain, BEGAN + 1);
    world.programs.add(5003, 5002, Kind::Plain, BEGAN + 1);
    assert_eq!(world.asks(5003), Err(NOT_HELD), "an agent whose holder did not start is not told from a program of the engine's own");
    assert_eq!(world.asks(5002), Err(NOT_HELD));
}

#[test]
fn an_agent_is_set_beside_the_agents_of_its_own_engine_only() {
    let mut world = World::new();
    world.starts_agent(5002, 5003, BEGAN + 1);
    world.programs.add(4101, 3000, Kind::Plain, BEGAN);
    world.programs.add(5101, 4101, Kind::Engine, BEGAN);
    world.programs.add(5102, 5101, Kind::Plain, BEGAN + 9);
    world.programs.add(holder_of(5102), 5101, Kind::Holder(5102), BEGAN + 9);
    world.programs.add(5103, 5102, Kind::Plain, BEGAN + 9);
    world.panes.push(("thread-b".to_string(), 12));
    world.shells.insert(12, 4101);
    assert_eq!(world.asks(5003), thread(), "the agent of the other Thread is under another engine");
    assert_eq!(world.asks(5103), Ok("thread-b".to_string()));
}

// The test that stood here said that a program of which the system says too little is served. That is mended to the new fact: where the system says too little it is refused, and served once the
// program that it cannot read is gone.
#[test]
fn a_program_of_the_engine_that_the_system_does_not_say_refuses_every_agent_until_it_is_gone() {
    let mut world = World::new();
    world.starts_agent(5002, 5003, BEGAN + 1);
    world.starts_agent(5102, 5103, BEGAN + 4);
    world.programs.add(5301, ENGINE, Kind::Plain, BEGAN + 5);
    world.programs.goes_unsaid(5301);
    assert_eq!(world.asks(5103), Err(UNCLEAR), "it may be the holder of an agent that began after, and what it is is not guessed");
    assert_eq!(world.asks(5003), Err(UNCLEAR), "the agent that was replaced is refused the same");
    world.programs.ends(5301);
    assert_eq!(world.asks(5103), thread(), "served once the program that could not be read is gone");
    assert_eq!(world.asks(5003), Err(LATER), "and the replaced one is refused as it was");
}

#[test]
fn a_start_that_the_system_does_not_say_refuses_the_agents_it_is_set_against() {
    let mut world = World::new();
    world.starts_agent(5002, 5003, BEGAN + 1);
    world.starts_agent(5102, 5103, BEGAN + 4);
    world.programs.began_unsaid(5102);
    assert_eq!(world.asks(5103), Err(UNCLEAR), "its own start is not said");
    assert_eq!(world.asks(5003), Err(UNCLEAR), "and the start of the agent that it is set beside is not said");
    world.programs.ends(5103);
    world.programs.ends(5102);
    assert_eq!(world.asks(5003), thread(), "the one that is left is served");
}

#[test]
fn a_program_on_the_way_that_the_system_does_not_say_is_not_taken_for_no_engine() {
    for unsaid in [5003, 5002, ENGINE] {
        let mut world = World::new();
        world.starts_agent(5002, 5003, BEGAN + 1);
        world.programs.goes_unsaid(unsaid);
        assert_eq!(world.asks(5003), Err(UNCLEAR), "program {unsaid} of the way up is listed and not said");
    }
    let mut world = World::new();
    world.starts_agent(5002, 5003, BEGAN + 1);
    world.programs.facts.remove(&5003);
    assert_eq!(world.asks(5003), Err(UNCLEAR), "the program that asks is gone when it is looked at");
}

#[test]
fn a_list_of_what_the_engine_started_that_lacks_the_program_that_asks_is_not_served() {
    let mut world = World::new();
    world.starts_agent(5002, 5003, BEGAN + 1);
    world.programs.unlisted.insert(5002);
    assert_eq!(world.asks(5003), Err(UNCLEAR), "a list that may have been cut says nothing of the agent");
    world.programs.unlisted.clear();
    assert_eq!(world.asks(5003), thread(), "the whole list serves it");
}

#[test]
fn a_call_from_the_engines_own_process_is_served_whatever_the_programs_it_started_are() {
    let mut world = World::new();
    world.starts_agent(5002, 5003, BEGAN + 1);
    world.starts_agent(5102, 5103, BEGAN + 1);
    world.programs.add(5301, ENGINE, Kind::Plain, BEGAN + 2);
    world.programs.goes_unsaid(5301);
    assert_eq!(world.asks(ENGINE), thread(), "its door and its bridge have no agent under them; the lifetime of the grant that they hold is theirs");
}

#[test]
fn a_program_of_a_pane_with_no_engine_on_its_way_is_the_panes() {
    let mut world = World::new();
    world.programs.add(6001, SHELL, Kind::Plain, BEGAN + 2);
    world.programs.add(6002, 6001, Kind::Plain, BEGAN + 2);
    assert_eq!(world.asks(6002), thread(), "a program that a person ran in the pane's own terminal");
}

#[test]
fn a_tool_of_an_adapter_that_the_window_holds_ready_is_still_refused() {
    let mut world = World::new();
    world.starts_agent(5002, 5003, BEGAN + 1);
    // The window's process started a holder (`cursio acp`) that started an adapter ahead of any Thread; a tool server of that adapter asks, and no pane is on its way up.
    world.programs.add(3000, 2000, Kind::Plain, BEGAN - 600);
    world.programs.add(7001, 3000, Kind::Engine, BEGAN + 2);
    world.programs.add(7002, 7001, Kind::Plain, BEGAN + 2);
    world.programs.add(holder_of(7002), 7001, Kind::Holder(7002), BEGAN + 2);
    world.programs.add(7003, 7002, Kind::Plain, BEGAN + 2);
    assert!(world.asks(7003).is_err(), "it reaches the window and the window is no pane's: the refusal is not widened");
    assert_eq!(world.asks(5003), thread(), "the Thread's own agent is served as it was");
}

#[test]
fn a_pane_that_two_threads_claim_has_no_sender() {
    let mut world = World::new();
    world.starts_agent(5002, 5003, BEGAN + 1);
    world.panes.push(("thread-b".to_string(), 13));
    world.shells.insert(13, SHELL);
    assert_eq!(world.asks(5003), Err(SEVERAL));
    assert_eq!(world.asks(SHELL), Err(SEVERAL), "the pane's own program too");
    world.panes.reverse();
    assert_eq!(world.asks(5003), Err(SEVERAL), "whichever the list puts first");
}

#[test]
fn the_walk_does_not_pass_a_pane_that_two_threads_claim_to_one_above_it() {
    let mut world = World::new();
    world.starts_agent(5002, 5003, BEGAN + 1);
    world.programs.add(3000, 2000, Kind::Plain, BEGAN - 90);
    world.panes.push(("outer".to_string(), 14));
    world.shells.insert(14, 3000);
    assert_eq!(world.asks(5003), thread(), "with one claim the nearest pane is the sender, as before");
    world.panes.push(("thread-b".to_string(), 13));
    world.shells.insert(13, SHELL);
    assert_eq!(world.asks(5003), Err(SEVERAL), "with two it is nobody's, and the pane above is not asked instead");
}

#[test]
fn a_thread_is_served_again_when_the_other_no_longer_claims_the_pane() {
    let mut world = World::new();
    world.starts_agent(5002, 5003, BEGAN + 1);
    world.panes.push(("thread-b".to_string(), 13));
    world.shells.insert(13, SHELL);
    assert_eq!(world.asks(5003), Err(SEVERAL));
    world.shells.remove(&13);
    assert_eq!(world.asks(5003), thread(), "the session no longer names a program for the other Thread's pane");
}

#[test]
fn a_thread_that_the_list_has_twice_for_one_pane_is_one() {
    let mut world = World::new();
    world.starts_agent(5002, 5003, BEGAN + 1);
    world.panes.push((THREAD.to_string(), PANE));
    assert_eq!(world.asks(5003), thread());
}

#[test]
fn a_pane_that_took_the_place_of_another_serves_its_own_programs_and_not_the_old_ones() {
    let mut world = World::new();
    world.starts_agent(5002, 5003, BEGAN + 1);
    assert_eq!(world.asks(5003), thread(), "before the Thread was moved to a pane of its own");
    world.panes = vec![(THREAD.to_string(), 12)];
    world.shells = HashMap::from([(12, 4002)]);
    world.programs.add(4002, 3000, Kind::Plain, BEGAN + 20);
    world.programs.add(5401, 4002, Kind::Engine, BEGAN + 20);
    world.programs.add(5402, 5401, Kind::Plain, BEGAN + 21);
    world.programs.add(holder_of(5402), 5401, Kind::Holder(5402), BEGAN + 21);
    world.programs.add(5403, 5402, Kind::Plain, BEGAN + 21);
    assert!(world.asks(5003).is_err(), "the old pane's programs, which the session no longer names");
    assert_eq!(world.asks(5403), thread(), "the new pane's");
}

#[test]
fn a_list_and_a_table_that_say_no_more_than_they_did_are_as_they_were() {
    struct OnlyParents(HashMap<u32, u32>);
    impl Kin for OnlyParents {
        fn parent(&self, pid: u32) -> Option<u32> {
            self.0.get(&pid).copied()
        }
    }
    struct OnlyThreadAt;
    impl Seats for OnlyThreadAt {
        fn thread_at(&self, pid: u32) -> Option<String> {
            (pid == 4001).then(|| THREAD.to_string())
        }
    }
    let kin = OnlyParents(HashMap::from([(5003, 5002), (5002, 5001), (5001, 4001)]));
    assert_eq!(sender_of(Some(5003), &kin, &OnlyThreadAt), thread());
    assert!(sender_of(Some(5003), &OnlyParents(HashMap::from([(5003, 5002)])), &OnlyThreadAt).is_err());
    assert!(sender_of(None, &kin, &OnlyThreadAt).is_err(), "a connection that the system names nobody for");
}

#[test]
fn a_pane_is_found_by_its_program_among_the_threads_of_the_window() {
    let panes = vec![("a".to_string(), 1), ("b".to_string(), 2), ("c".to_string(), 3)];
    let shells = |pane: u32| match pane {
        1 => Some(10),
        2 => Some(20),
        3 => Some(20),
        _ => None,
    };
    assert_eq!(seat_among(10, &panes, &shells), Seat::Thread("a".to_string()));
    assert_eq!(seat_among(20, &panes, &shells), Seat::Several, "two Threads claim it");
    assert_eq!(seat_among(30, &panes, &shells), Seat::Nobody);
    assert_eq!(seat_among(10, &[], &shells), Seat::Nobody);
}
