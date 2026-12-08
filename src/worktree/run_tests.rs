use super::*;
use crate::os_shell::{Cmd, PowerShell, Posix};
use crate::project::ServiceSource;

fn service(name: &str, command: &str) -> ProjectService {
    ProjectService { name: name.to_string(), command: command.to_string(), source: ServiceSource::Config }
}

fn run_in(pane: PaneId, port: u16) -> Run {
    Run { pane, from: 1, port: Some(port), service: "dev".to_string(), waiting: true }
}

fn folder(name: &str) -> PathBuf {
    PathBuf::from(format!("/work/app.worktrees/{name}"))
}

/// The port that a folder's place in the block names, which `port_for` gives first.
fn own_port(folder: &Path) -> u16 {
    PORT_FIRST + slot_of(folder)
}

#[test]
fn an_action_is_the_first_name_of_its_list_that_the_project_has() {
    let services = [service("lint", "npm run lint"), service("start", "npm run start"), service("dev", "npm run dev")];
    assert_eq!(pick(&services, Action::Run).map(|found| found.name.as_str()), Some("dev"), "`dev` is looked for before `start`, wherever each stands");
    let services = [service("lint", "npm run lint"), service("start", "npm run start")];
    assert_eq!(pick(&services, Action::Run).map(|found| found.name.as_str()), Some("start"));
}

#[test]
fn a_project_with_no_service_for_an_action_has_none_and_nothing_is_guessed() {
    let services = [service("lint", "npm run lint"), service("docs", "make docs")];
    for action in Action::ALL {
        assert!(pick(&services, action).is_none(), "{action:?} must not be made up from `lint` or `docs`");
    }
    assert!(pick(&[], Action::Test).is_none());
}

#[test]
fn compose_up_is_not_a_task_s_run() {
    // Two Tasks that start the same compose project fight over its containers, which `PORT` does not govern.
    let services = [service("up", "docker compose up")];
    assert!(pick(&services, Action::Run).is_none());
}

#[test]
fn names_are_matched_without_regard_to_case_or_spaces_round_them() {
    let services = [service(" Dev ", "npm run dev"), service("TEST", "npm test")];
    assert_eq!(pick(&services, Action::Run).map(|found| found.command.as_str()), Some("npm run dev"));
    assert_eq!(pick(&services, Action::Test).map(|found| found.command.as_str()), Some("npm test"));
}

#[test]
fn a_rust_project_runs_and_tests_with_the_commands_that_its_manifest_gives() {
    let services = [service("cargo check", "cargo check"), service("cargo test", "cargo test"), service("cargo run", "cargo run")];
    assert_eq!(pick(&services, Action::Run).map(|found| found.command.as_str()), Some("cargo run"));
    assert_eq!(pick(&services, Action::Test).map(|found| found.command.as_str()), Some("cargo test"));
    assert!(pick(&services, Action::Build).is_none(), "`cargo check` is not a build, and the project has no `build`");
}

#[test]
fn what_is_offered_is_each_action_that_has_a_service_in_the_order_of_the_list_of_actions() {
    let services = [service("build", "make build"), service("dev", "make dev")];
    let listed = offered(&services);
    assert_eq!(listed.iter().map(|(action, _)| *action).collect::<Vec<_>>(), vec![Action::Run, Action::Build]);
    assert!(offered(&[]).is_empty());
}

#[test]
fn a_folder_has_the_same_port_every_time_and_it_is_in_the_block_of_ports_for_tasks() {
    let task = folder("fix-login");
    assert_eq!(own_port(&task), own_port(&task));
    assert_eq!(own_port(&task), own_port(&PathBuf::from("/work/app.worktrees/fix-login")));
    assert!((PORT_FIRST..PORT_FIRST + PORT_SLOTS).contains(&own_port(&task)));
    // Written down, so that a change of the way a port is chosen is a change that someone made and saw: a Task keeps the port its person has put in a bookmark.
    assert_eq!(slot_of(Path::new("")), (0xcbf2_9ce4_8422_2325_u64 % u64::from(PORT_SLOTS)) as u16);
}

#[test]
fn different_folders_mostly_have_different_ports() {
    let ports: BTreeSet<u16> = (0..40).map(|n| own_port(&folder(&format!("task-{n}")))).collect();
    assert!(ports.len() >= 34, "40 folders took only {} ports of {PORT_SLOTS}", ports.len());
}

#[test]
fn a_task_keeps_to_its_own_port_when_nobody_has_it() {
    let task = folder("fix-login");
    assert_eq!(port_for(&task, &BTreeSet::new(), |_| false), Some(own_port(&task)));
}

#[test]
fn a_port_that_another_task_has_is_passed_by_to_the_next_of_the_block() {
    let task = folder("fix-login");
    let own = own_port(&task);
    let taken = BTreeSet::from([own]);
    let got = port_for(&task, &taken, |_| false).expect("the block has room");
    assert_ne!(got, own);
    assert_eq!(got, PORT_FIRST + (slot_of(&task) + 1) % PORT_SLOTS, "the next port of the block, not a port from anywhere");
}

#[test]
fn a_port_that_something_listens_on_is_passed_by_as_well() {
    let task = folder("fix-login");
    let own = own_port(&task);
    let got = port_for(&task, &BTreeSet::new(), |port| port == own || port == own + 1 || port == own + 2).expect("room");
    assert!(got != own && got != own + 1 && got != own + 2, "took {got}");
}

#[test]
fn the_block_wraps_round_at_its_end() {
    let task = (0..).map(|n| folder(&format!("wrap-{n}"))).find(|task| slot_of(task) > 0).expect("a folder that is not in the first slot");
    let slot = slot_of(&task);
    let taken: BTreeSet<u16> = (slot..PORT_SLOTS).map(|at| PORT_FIRST + at).collect();
    assert_eq!(port_for(&task, &taken, |_| false), Some(PORT_FIRST), "after the last port the first is looked at");
}

#[test]
fn a_block_that_is_all_taken_gives_no_port() {
    let task = folder("fix-login");
    let taken: BTreeSet<u16> = (0..PORT_SLOTS).map(|at| PORT_FIRST + at).collect();
    assert_eq!(port_for(&task, &taken, |_| false), None);
    assert_eq!(port_for(&task, &BTreeSet::new(), |_| true), None);
}

#[test]
fn a_listening_port_is_seen_and_a_closed_one_is_not() {
    // A port that was just let go can be taken at once by another test of this process that binds one at the same moment, so the closed one is looked at on a new port, up to five times:
    // a check that is wrong sees a listener on every one of them.
    let mut refused = false;
    for _ in 0..5 {
        let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).expect("a loopback port");
        let port = listener.local_addr().expect("its address").port();
        assert!(listening(port));
        drop(listener);
        if !listening(port) {
            refused = true;
            break;
        }
    }
    assert!(refused, "a port that nothing listens on refuses the connection");
}

#[test]
fn the_line_sets_port_for_the_command_in_the_words_of_each_shell() {
    let dev = service("dev", "pnpm run dev");
    assert_eq!(line(&Posix, &dev, 30412).as_deref(), Some("env PORT=30412 pnpm run dev"));
    assert_eq!(line(&PowerShell, &dev, 30412).as_deref(), Some("$env:PORT='30412'; pnpm run dev"));
    assert_eq!(line(&Cmd, &dev, 30412).as_deref(), Some("set \"PORT=30412\" && pnpm run dev"));
}

#[test]
fn a_service_with_no_command_has_no_line() {
    assert!(line(&Posix, &service("dev", "  "), 30412).is_none());
}

#[test]
fn the_address_of_a_run_is_localhost_and_its_port() {
    assert_eq!(address(30412), "http://localhost:30412");
}

#[test]
fn a_new_start_of_an_action_takes_the_place_of_the_old_one_of_the_same_task() {
    let mut runs = Runs::default();
    let task = folder("a");
    runs.put(task.clone(), Action::Run, run_in(7, 30001));
    runs.put(task.clone(), Action::Test, run_in(8, 30001));
    runs.put(task.clone(), Action::Run, run_in(9, 30002));
    assert_eq!(runs.get(&task, Action::Run).map(|run| (run.pane, run.port)), Some((9, Some(30002))));
    assert_eq!(runs.get(&task, Action::Test).map(|run| run.pane), Some(8), "the Test is a run of its own");
    assert!(runs.get(&task, Action::Build).is_none());
    assert!(runs.get(&folder("b"), Action::Run).is_none());
}

#[test]
fn the_ports_that_a_task_keeps_off_are_those_of_the_other_tasks_whose_tabs_are_still_there() {
    let mut runs = Runs::default();
    runs.put(folder("a"), Action::Run, run_in(7, 30001));
    runs.put(folder("b"), Action::Run, run_in(8, 30002));
    runs.put(folder("c"), Action::Run, run_in(9, 30003));
    let taken = runs.taken_by_others(&folder("a"), |pane| pane != 9);
    assert_eq!(taken, BTreeSet::from([30002]), "its own run is not another's, and the tab of c is gone");
}

#[test]
fn what_is_kept_for_tabs_that_are_gone_is_let_go_of() {
    let mut runs = Runs::default();
    runs.put(folder("a"), Action::Run, run_in(7, 30001));
    runs.put(folder("b"), Action::Run, run_in(8, 30002));
    runs.forget_gone(|pane| pane == 8);
    assert!(runs.get(&folder("a"), Action::Run).is_none());
    assert!(runs.get(&folder("b"), Action::Run).is_some());
}

#[test]
fn a_look_waits_until_the_run_listens_and_then_opens_the_port_it_was_given() {
    assert_eq!(look(true, &[], 30412, 0), Look::Wait);
    assert_eq!(look(true, &[5432, 30412], 30412, 3), Look::Open(30412), "the port that was asked for, whatever else the run listens on");
}

#[test]
fn a_server_that_does_not_read_port_is_opened_where_it_does_listen() {
    assert_eq!(page_port(&[5173], 30412), Some(5173));
    assert_eq!(page_port(&[9229, 5173, 24678], 30412), Some(5173), "the lowest, which is the page's and not the debugger's or the socket's");
    assert_eq!(page_port(&[], 30412), None);
    assert_eq!(look(true, &[5173], 30412, 1), Look::Open(5173));
}

#[test]
fn a_run_that_has_no_port_of_its_own_to_ask_for_is_not_counted_among_the_taken() {
    let mut runs = Runs::default();
    runs.put(folder("a"), Action::Test, Run { pane: 7, from: 1, port: None, service: "test".to_string(), waiting: false });
    assert!(runs.taken_by_others(&folder("b"), |_| true).is_empty());
}

#[test]
fn a_look_is_done_when_the_tab_is_gone_or_the_two_minutes_are_over() {
    assert_eq!(look(false, &[30412], 30412, 0), Look::Done);
    assert_eq!(look(true, &[], 30412, MOST_LOOKS), Look::Done);
    assert_eq!(look(true, &[30412], 30412, MOST_LOOKS), Look::Done, "a server that came up after the time is left to the person");
    assert_eq!(look(true, &[], 30412, MOST_LOOKS - 1), Look::Wait);
    assert_eq!(LOOK_EVERY * MOST_LOOKS, Duration::from_secs(120));
}
