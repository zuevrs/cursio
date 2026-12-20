//! Who a call comes from (`identity`), read off a table of programs that stands in for the system's list: a pane, the engine that runs in it, the agent that the engine started, the tool
//! servers that the agent started, and the window's list of Threads. Nothing here starts a program or asks the system.

use super::identity::*;
use std::collections::HashMap;

const SHELL: u32 = 4001;
const ENGINE: u32 = 5001;
const HOLDER: u32 = 5009;
const PANE: u32 = 11;
const BEGAN: u64 = 1_000;
const THREAD: &str = "thread-a";

/// What the system lists: who started each program, and what it says of the programs it says something of.
#[derive(Default)]
struct Programs {
    parents: HashMap<u32, u32>,
    facts: HashMap<u32, Facts>,
}

impl Programs {
    fn add(&mut self, pid: u32, parent: u32, kind: Kind, leads_a_group: bool, began: u64) {
        self.parents.insert(pid, parent);
        self.facts.insert(pid, Facts { began, leads_a_group, kind });
    }

    /// A program that is listed and that the system says nothing else of.
    fn add_unsaid(&mut self, pid: u32, parent: u32) {
        self.parents.insert(pid, parent);
    }

    fn ends(&mut self, pid: u32) {
        self.parents.remove(&pid);
        self.facts.remove(&pid);
    }

    /// What a program becomes when the one that started it ends: the system's first program takes it, and it is under none of the window's.
    fn left_behind(&mut self, pid: u32) {
        self.parents.insert(pid, 1);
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
        let mut started: Vec<u32> = self.parents.iter().filter(|(_, parent)| **parent == pid).map(|(child, _)| *child).collect();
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

impl World {
    /// One Thread in one pane, with the engine in the pane's shell and the holder that sits beside an agent; no agent yet.
    fn new() -> World {
        let mut programs = Programs::default();
        programs.add(SHELL, 3000, Kind::Program("zsh".into()), false, BEGAN - 60);
        programs.add(ENGINE, SHELL, Kind::Engine, false, BEGAN);
        programs.add(HOLDER, ENGINE, Kind::Program("sh".into()), false, BEGAN);
        World { programs, panes: vec![(THREAD.to_string(), PANE)], shells: HashMap::from([(PANE, SHELL)]) }
    }

    /// An agent that the engine starts in a group of its own, and a tool server that it starts.
    fn starts_agent(&mut self, root: u32, tool: u32, began: u64) {
        self.programs.add(root, ENGINE, Kind::Program("node".into()), true, began);
        self.programs.add(tool, root, Kind::Cursio, false, began);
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
    assert_eq!(world.asks(5003), Err(LATER), "its tool server, now that another agent began later");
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
    assert_eq!(world.asks(5103), thread(), "with the other gone");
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
    world.programs.add(5004, 5002, Kind::Cursio, false, BEGAN + 9);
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
fn programs_that_are_not_the_agents_kind_are_not_set_beside_it() {
    let mut world = World::new();
    world.starts_agent(5002, 5003, BEGAN + 1);
    world.programs.add(5301, ENGINE, Kind::Program("sleep".into()), true, BEGAN + 8);
    world.programs.add(5302, ENGINE, Kind::Program("node".into()), false, BEGAN + 8);
    world.programs.add(5303, ENGINE, Kind::Cursio, true, BEGAN + 8);
    world.programs.add_unsaid(5304, ENGINE);
    assert_eq!(world.asks(5003), thread(), "a program of another name, one that leads no group, one of Cursio's and one that is not said are not agents");
}

#[test]
fn an_agent_is_set_beside_the_programs_of_its_own_engine_only() {
    let mut world = World::new();
    world.starts_agent(5002, 5003, BEGAN + 1);
    world.programs.add(4101, 3000, Kind::Program("zsh".into()), false, BEGAN);
    world.programs.add(5101, 4101, Kind::Engine, false, BEGAN);
    world.programs.add(5102, 5101, Kind::Program("node".into()), true, BEGAN + 9);
    world.programs.add(5103, 5102, Kind::Cursio, false, BEGAN + 9);
    world.panes.push(("thread-b".to_string(), 12));
    world.shells.insert(12, 4101);
    assert_eq!(world.asks(5003), thread(), "the agent of the other Thread is under another engine");
    assert_eq!(world.asks(5103), Ok("thread-b".to_string()));
}

#[test]
fn nothing_is_told_apart_where_the_system_says_too_little() {
    let mut world = World::new();
    world.starts_agent(5002, 5003, BEGAN + 1);
    world.starts_agent(5102, 5103, BEGAN + 4);
    world.programs.facts.remove(&5002);
    assert_eq!(world.asks(5003), thread(), "a program that is not said of is not set beside another");
    world.programs.facts.remove(&ENGINE);
    world.programs.facts.insert(5002, Facts { began: BEGAN + 1, leads_a_group: true, kind: Kind::Program("node".into()) });
    assert_eq!(world.asks(5003), thread(), "and no program is under an engine that is not said to be one");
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
    world.programs.add(3000, 2000, Kind::Program("zsh".into()), false, BEGAN - 90);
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
    world.programs.add(4002, 3000, Kind::Program("zsh".into()), false, BEGAN + 20);
    world.programs.add(5401, 4002, Kind::Engine, false, BEGAN + 20);
    world.programs.add(5402, 5401, Kind::Program("node".into()), true, BEGAN + 21);
    world.programs.add(5403, 5402, Kind::Cursio, false, BEGAN + 21);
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
