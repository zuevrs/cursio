//! One list of the programs for a tick of the watch of the panes (`Listed`): the look at every pane of the tick reads from it, and the group in front comes out of the look. The
//! list is the dear part of a look on Windows (every program of the computer, milliseconds of the processor), so what these pin is how many times it is taken.

use super::*;
use std::cell::Cell;

fn row(pid: u32, parent: u32, exe: &str) -> Row {
    Row { pid, parent, exe: exe.to_string() }
}

/// A computer with ten panes: each a `cmd` with its console host and a `node` under it.
fn ten_panes() -> Vec<Row> {
    let mut rows = vec![row(1, 0, "explorer.exe"), row(2, 1, "svchost.exe")];
    for pane in 0..10_u32 {
        let shell = 100 + pane * 10;
        rows.push(row(shell, 1, "cmd.exe"));
        rows.push(row(shell + 1, shell, "conhost.exe"));
        rows.push(row(shell + 2, shell, "node.exe"));
    }
    rows
}

#[test]
fn ten_panes_looked_at_on_one_tick_read_the_list_of_programs_once() {
    let rows = ten_panes();
    let taken = Cell::new(0);
    let mut listed = Listed::default();
    for pane in 0..10_i32 {
        let found = listed
            .front_in(
                || {
                    taken.set(taken.get() + 1);
                    rows.clone()
                },
                |_| None,
                100 + pane * 10,
                &mut Looked::default(),
            )
            .expect("the pane has a program in front");
        assert_eq!(found.name, "node", "the program under the shell is in front of pane {pane}");
        assert_eq!(found.group, Some(102 + pane * 10), "and its number is the group in front, from the list that the look read");
        assert_eq!(found.cwd, None, "a Windows look tells no folder");
    }
    assert_eq!(taken.get(), 1, "ten looks, one list");
    // The next tick has a list of its own: what ran a tick ago is not what is looked at.
    let mut next = Listed::default();
    let mut shell_only = rows.clone();
    shell_only.retain(|row| row.exe != "node.exe");
    let found = next
        .front_in(
            || {
                taken.set(taken.get() + 1);
                shell_only
            },
            |_| None,
            100,
            &mut Looked::default(),
        )
        .expect("the shell is in front of its pane");
    assert_eq!((found.name.as_str(), found.group), ("cmd", Some(100)), "with the program gone the shell is in front again, and it is its own group");
    assert_eq!(taken.get(), 2);
}

/// What a command runs below itself comes and goes (a build starts and ends compilers all the while), and the program in front is the deepest of them: the number that the look says
/// is the command that the shell started, which is the same for as long as it runs, and another for the same command begun again.
#[test]
fn the_group_of_a_pane_is_the_command_the_shell_started_whatever_that_command_runs_below_it() {
    let shell = [row(100, 1, "cmd.exe"), row(101, 100, "conhost.exe")];
    let look = |more: &[Row]| {
        let rows: Vec<Row> = shell.iter().chain(more).cloned().collect();
        Listed::default().front_in(|| rows, |_| None, 100, &mut Looked::default()).expect("the shell has a program in front")
    };
    let first = look(&[row(102, 100, "cargo.exe"), row(103, 102, "rustc.exe")]);
    assert_eq!((first.name.as_str(), first.group), ("rustc", Some(102)), "the compiler is in front, and the command is cargo");
    // The compiler ended, another began and a linker began below it: another program is in front, and the command is the same one.
    let later = look(&[row(102, 100, "cargo.exe"), row(104, 102, "rustc.exe"), row(105, 104, "link.exe")]);
    assert_eq!((later.name.as_str(), later.group), ("link", Some(102)), "the same command, whatever is deepest");
    // The command ended and the shell began it again: the same names below and another command.
    let again = look(&[row(110, 100, "cargo.exe"), row(111, 110, "rustc.exe")]);
    assert_eq!((again.name.as_str(), again.group), ("rustc", Some(110)), "the same command begun again is another one");
    let idle = look(&[]);
    assert_eq!((idle.name.as_str(), idle.group), ("cmd", Some(100)), "with nothing run by the shell it is its own group, which is how a pane at its prompt is told");
}

#[test]
fn a_look_for_a_pane_that_has_no_program_takes_no_list_or_finds_nothing_in_the_one_it_has() {
    let taken = Cell::new(0);
    let mut listed = Listed::default();
    let mut look = |shell: i32| {
        listed.front_in(
            || {
                taken.set(taken.get() + 1);
                ten_panes()
            },
            |_| None,
            shell,
            &mut Looked::default(),
        )
    };
    assert!(look(-1).is_none(), "a number that no program can have");
    assert_eq!(taken.get(), 0, "is not worth a list");
    assert!(look(0).is_none(), "the number of the system's idle process stands for a pane that has no program");
    assert!(look(7777).is_none(), "and a program that is not in the list has no pane");
    assert_eq!(taken.get(), 1, "the list was read once for the two that asked");
}

/// A computer that runs an agent (`cursio`) with programs under it four generations deep, a console host beside one of them, and a program that is none of its.
fn tree_of_an_agent() -> Vec<Row> {
    vec![
        row(1, 0, "explorer.exe"),
        row(500, 1, "cursio.exe"),
        row(501, 500, "node.exe"),
        row(502, 500, "cmd.exe"),
        row(503, 502, "conhost.exe"),
        row(504, 502, "PING.EXE"),
        row(505, 501, "node.exe"),
        row(506, 505, "esbuild.exe"),
        row(900, 1, "notepad.exe"),
    ]
}

#[test]
fn a_walk_down_a_tree_of_programs_reads_the_list_once_and_finds_what_runs_under_the_program() {
    let rows = tree_of_an_agent();
    let taken = Cell::new(0);
    let take = || {
        taken.set(taken.get() + 1);
        rows.clone()
    };
    let mut listed = Listed::default();
    assert_eq!(listed.tree_in(take, 500), vec![500, 501, 502, 505, 503, 504, 506], "the program and what runs under it, nearest first, and not notepad");
    assert_eq!(taken.get(), 1, "seven programs walked, one list");
    assert_eq!(listed.tree_in(take, 502), vec![502, 503, 504], "the next question is asked of the same list");
    assert_eq!(taken.get(), 1);
    assert_eq!(Listed::default().tree_in(take, 9999), vec![9999], "a program that is in no list has nothing under it");
    assert_eq!(taken.get(), 2, "and a list of its own is a list taken");
}

#[test]
fn the_parent_and_the_name_of_a_program_are_read_from_the_list_that_the_walk_read() {
    let rows = tree_of_an_agent();
    let taken = Cell::new(0);
    let take = || {
        taken.set(taken.get() + 1);
        rows.clone()
    };
    // A program that began later has a larger number here, as it does when no number has been given again.
    let began = |pid: u32| Some(u64::from(pid));
    let mut listed = Listed::default();
    assert_eq!(listed.tree_in(take, 500).len(), 7);
    assert_eq!(listed.parent_in(take, began, 506), Some(505));
    assert_eq!(listed.parent_in(take, began, 504), Some(502));
    assert_eq!(listed.comm_in(take, 504).as_deref(), Some("ping"), "the system lists its own programs in capitals, and a person says ping");
    assert_eq!(listed.comm_in(take, 506).as_deref(), Some("esbuild"));
    assert_eq!(listed.comm_in(take, 7777), None, "a number that is in no list is no program");
    assert_eq!(taken.get(), 1, "a walk, two parents and three names, one list");
}

#[test]
fn a_parent_that_began_after_its_child_is_no_parent_and_what_is_in_no_list_has_none() {
    let rows = tree_of_an_agent();
    let mut listed = Listed::default();
    // 504 says that 502 started it, and 502 began after it: the number was given to another program since.
    let reused = |pid: u32| Some(if pid == 502 { 900 } else { 100 });
    assert_eq!(listed.parent_in(|| rows.clone(), reused, 504), None);
    assert_eq!(listed.parent_in(|| unreachable!("the list is read once"), |_| None, 503), Some(502), "where neither time can be asked the list is believed");
    assert_eq!(listed.parent_in(|| unreachable!("the list is read once"), reused, 1), None, "a parent of 0 is no program");
    for pid in [-1, 0, 7777] {
        assert_eq!(listed.parent_in(|| unreachable!("the list is read once"), reused, pid), None, "{pid} has no program that started it");
    }
}

#[test]
fn the_members_of_a_group_lose_the_console_hosts_and_a_group_that_nobody_holds_takes_no_list() {
    let taken = Cell::new(0);
    let mut none = Listed::default();
    let nothing = none.group_in(
        || {
            taken.set(taken.get() + 1);
            Vec::new()
        },
        Vec::new(),
    );
    assert!(nothing.is_empty());
    assert_eq!(taken.get(), 0, "no member, no list");
    let rows = tree_of_an_agent();
    let mut listed = Listed::default();
    let members = listed.group_in(
        || {
            taken.set(taken.get() + 1);
            rows.clone()
        },
        vec![500, 503, 504, -4, 4242],
    );
    assert_eq!(members, vec![500, 504, 4242], "the console host and a number that is no number of a program are left out, a program that the list does not know stays");
    assert_eq!(taken.get(), 1);
}

/// A shell of the system's that runs four `ping`s side by side for half a minute: the root of a tree that no other test has a part in. The look is made at this and not at the test program,
/// whose programs are the ones that every test beside this one started, and which a look would hold open while it read them.
#[cfg(windows)]
struct Agent(std::process::Child);

#[cfg(windows)]
impl Agent {
    fn start() -> Agent {
        use std::process::{Command, Stdio};
        let system = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".to_string());
        let ping = "ping -n 30 127.0.0.1";
        let child = Command::new(format!(r"{system}\System32\cmd.exe"))
            .args(["/d", "/c", &format!("start /b {ping} & start /b {ping} & start /b {ping} & {ping}")])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("cmd starts");
        Agent(child)
    }

    fn pid(&self) -> Pid {
        Pid::try_from(self.0.id()).expect("the number of a program is a number")
    }
}

#[cfg(windows)]
impl Drop for Agent {
    fn drop(&mut self) {
        let _ = crate::os_process::kill_hard_group(self.pid());
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[cfg(windows)]
#[test]
fn a_look_at_what_runs_under_a_program_reads_the_list_of_programs_once_however_much_runs_there() {
    let agent = Agent::start();
    let root = agent.pid();
    // The system lists a program once it runs: the four are there when a look says so.
    let pings = |seen: &[crate::running::Seen]| seen.iter().filter(|one| one.name == "ping" && one.ppid == root).count();
    let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(30));
    while pings(&crate::running::scan(root)) < 4 && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(50));
    }
    let before = lists_taken_on_this_thread();
    let tree = child_tree(root);
    let walked = lists_taken_on_this_thread() - before;
    let seen = crate::running::scan(root);
    let scanned = lists_taken_on_this_thread() - before - walked;
    drop(agent);
    assert_eq!(pings(&seen), 4, "the four programs that the shell runs side by side are rows of a look at it: {seen:?}");
    for one in seen.iter().filter(|one| one.name == "ping") {
        assert!(u32::try_from(one.pid).is_ok_and(|number| tree.contains(&number)), "program {} is under the shell: {tree:?}", one.pid);
    }
    assert!(tree.len() >= 4, "a walk down the tree finds the four: {tree:?}");
    assert_eq!(walked, 1, "a walk down a tree of {} programs read the list of the programs {walked} times", tree.len());
    assert_eq!(scanned, 1, "a look at {} programs that an agent left running read the list of the programs {scanned} times", seen.len());
}

/// Where the list of every program of the computer is read outside the tests (`windows_list::processes`, `program_list`), and how many times in each file. On a Windows each reading is
/// milliseconds of the processor, so a place that reads it for each program of a tree, each pane of a tick or each question of a look reads it as many times as there are items, which is what the
/// watch of the panes, the walks down a tree and the look at what an agent left running did. A look that asks more than once holds ONE list (`Listed`) and asks it.
const READS_THE_LIST: [(&str, usize); 6] = [
    // `Here`: one list for the whole walk of a turn's tree.
    ("core/src/acp/engine/tree.rs", 1),
    // The name of the program of one pane, for one command of the command line.
    ("core/src/control/run_verb.rs", 1),
    // The parent of this program, asked once by a hook that is a program of its own.
    ("core/src/os_process.rs", 1),
    // The snapshot that a look at what is above a hook reads from, taken once.
    ("core/src/outside.rs", 1),
    // `foreground`, `foreground_group`, `command_lines`, `descendants` and `program_list` (a list for each call), and the five questions of `Listed` that give the reading of the list to a look that holds one.
    ("core/src/procinfo.rs", 11),
    // `pane_process_stats` (one list for a pane's tree) and `proc_stat_of` (one list for one program).
    ("core/src/project.rs", 2),
];

/// Whether a file of the program is a test's: the lines of one that read the list are no reading of a running program.
fn is_a_test_file(path: &str) -> bool {
    path.contains("/testkit/") || path.contains("/tests/") || path.ends_with("tests.rs") || path.ends_with("_test.rs")
}

/// How many times a file reads the list outside its tests: its lines that are not comments, up to a module of tests that is written inline (an attribute of the configuration `test` and then `mod`).
fn readings_of_the_list(text: &str) -> usize {
    let mut counted = 0;
    let mut lines = text.lines().peekable();
    while let Some(line) = lines.next() {
        let line = line.trim_start();
        if line.starts_with("#[cfg(") && line.contains("test") && lines.peek().is_some_and(|next| next.starts_with("mod ") && next.ends_with('{')) {
            break;
        }
        if !line.starts_with("//") {
            counted += line.matches("windows_list::processes").count() + line.matches("program_list(").count();
        }
    }
    counted
}

#[test]
fn the_list_of_every_program_is_read_in_the_places_that_read_it_for_a_whole_look_and_in_no_other() {
    let found: std::collections::BTreeMap<&str, usize> = crate::testkit::sources::by_path()
        .iter()
        .filter(|(path, _)| !is_a_test_file(path))
        .map(|(path, text)| (*path, readings_of_the_list(text)))
        .filter(|(_, readings)| *readings > 0)
        .collect();
    let said: std::collections::BTreeMap<&str, usize> = READS_THE_LIST.iter().copied().collect();
    let differ: Vec<String> = found
        .keys()
        .chain(said.keys())
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .filter(|path| found.get(*path) != said.get(*path))
        .map(|path| format!("{path}: {} readings of the list, {} said", found.get(path).unwrap_or(&0), said.get(path).unwrap_or(&0)))
        .collect();
    assert!(
        differ.is_empty(),
        "the places that read the list of every program changed: {differ:?}. A place that reads it for each program of a tree, each pane or each poll reads it as many times as there are items: hold one `procinfo::Listed` for the look and ask that. A place that reads it once for a whole look is put in READS_THE_LIST, with what it is."
    );
}

#[test]
fn the_readings_that_are_counted_are_those_of_code_that_runs_outside_the_tests() {
    let text = "fn look() {\n    let all = windows_list::processes();\n    // windows_list::processes() in a comment\n    let again = program_list();\n}\n/// program_list() in a doc\n#[cfg(test)]\nmod tests {\n    fn a() { windows_list::processes(); }\n}\n";
    assert_eq!(readings_of_the_list(text), 2, "two readings in the code, none in a comment, a doc or the module of tests");
    for test_file in ["core/src/procinfo/list_once_tests.rs", "core/src/acp/tests/tree_windows.rs", "src/testkit/small.rs", "src/words_test.rs"] {
        assert!(is_a_test_file(test_file), "{test_file} is a test's");
    }
    assert!(!is_a_test_file("core/src/running.rs") && !is_a_test_file("core/src/procinfo.rs"), "the files that run are not a test's");
}
