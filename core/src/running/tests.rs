//! The list of what an agent left running (`build151`, t1): the model as data, and the two functions that touch the system with a stand-in
//! program that is a plain `sleep` and never an agent.

use super::*;
#[cfg(unix)]
use std::io::BufRead;
#[cfg(unix)]
use std::io::BufReader;
#[cfg(unix)]
use std::os::unix::process::{CommandExt, ExitStatusExt};
#[cfg(unix)]
use std::process::{Child, Command, Stdio};

fn secs(n: u64) -> Duration {
    Duration::from_secs(n)
}

/// The system's clock is this many seconds ahead of the engine's at the first moment, so that a start is `EPOCH` and the engine second.
const EPOCH: u64 = 1_000_000;

fn seen(pid: i32, ppid: i32, started_at: u64, name: &str) -> Seen {
    Seen { pid, ppid, started: EPOCH + started_at, name: name.to_string(), folder: Some("/work/web".to_string()), tail: Vec::new() }
}

fn look_at<'a>(at: u64, seen: &'a [Seen], panes: &'a [i32]) -> Look<'a> {
    Look { at: secs(at), unix: EPOCH + at, seen, panes, own: &[] }
}

/// A watch that ran one command from second 10 to second 12 and has looked twice at `procs`, at 13 and 15.
fn after_one_command(procs: &[Seen], panes: &[i32]) -> Watch {
    let mut watch = Watch::default();
    watch.began("c1", secs(10));
    watch.ended("c1", secs(12));
    watch.look(&look_at(13, procs, panes));
    watch.look(&look_at(15, procs, panes));
    watch
}

#[test]
fn a_server_that_a_command_started_is_listed_once_it_has_been_seen_to_stay() {
    let mut watch = Watch::default();
    watch.began("c1", secs(10));
    watch.ended("c1", secs(12));
    let procs = [seen(200, 1, 11, "npm run dev")];
    watch.look(&look_at(13, &procs, &[]));
    assert!(watch.rows(secs(13)).is_empty(), "seen once it may be the last child of the command, going out: not a row yet");
    assert!(!watch.any());
    watch.look(&look_at(15, &procs, &[]));
    let rows = watch.rows(secs(15));
    assert_eq!(rows.len(), 1);
    assert_eq!((rows[0].pid, rows[0].name.as_str(), rows[0].since), (200, "npm run dev", EPOCH + 11));
    assert_eq!(rows[0].folder.as_deref(), Some("/work/web"));
    assert_eq!(rows[0].stop, StopState::Running);
    assert!(watch.any());
}

#[test]
fn the_agents_own_helpers_are_not_what_it_left() {
    // One began at second 1, before any command, and one at 20, between two commands.
    let procs = [seen(100, 1, 1, "claude"), seen(101, 100, 20, "mcp-server")];
    let mut watch = after_one_command(&procs, &[]);
    for at in [20, 30, 60] {
        watch.look(&look_at(at, &procs, &[]));
        assert!(watch.rows(secs(at)).is_empty(), "at {at}: what began when no command ran is the agent's own");
    }
}

#[test]
fn what_a_command_that_is_still_going_has_started_waits_for_its_end() {
    let mut watch = Watch::default();
    watch.began("c1", secs(10));
    let procs = [seen(300, 1, 11, "cargo build")];
    for at in [13, 15, 17] {
        watch.look(&look_at(at, &procs, &[]));
        assert!(watch.rows(secs(at)).is_empty(), "at {at}: a build that the command is waiting for is not left behind");
    }
    watch.ended("c1", secs(18));
    watch.look(&look_at(19, &procs, &[]));
    assert!(watch.rows(secs(19)).is_empty());
    watch.look(&look_at(21, &procs, &[]));
    assert_eq!(watch.rows(secs(21)).len(), 1, "it is still there after the command ended, and has been seen to stay");
}

#[test]
fn a_program_that_ends_is_gone_from_the_list() {
    let procs = [seen(200, 1, 11, "npm run dev")];
    let mut watch = after_one_command(&procs, &[]);
    assert_eq!(watch.rows(secs(15)).len(), 1);
    watch.look(&look_at(20, &[], &[]));
    assert!(watch.rows(secs(20)).is_empty());
    assert!(!watch.any());
}

#[test]
fn a_number_that_another_program_is_given_is_not_the_one_that_was_listed() {
    let first = [seen(700, 1, 11, "vite")];
    let mut watch = after_one_command(&first, &[]);
    assert_eq!(watch.rows(secs(15)).len(), 1);
    watch.look(&look_at(30, &[], &[]));
    // The number comes back, for a program that began at second 30, when no command ran.
    let again = [seen(700, 1, 30, "vite")];
    for at in [31, 33, 35] {
        watch.look(&look_at(at, &again, &[]));
        assert!(watch.rows(secs(at)).is_empty(), "at {at}: a new program with an old number is not listed on the old one's word");
    }
}

#[test]
fn a_pane_is_not_left_behind_and_nothing_under_it_is() {
    let procs = [seen(400, 1, 11, "zsh"), seen(401, 400, 11, "vite")];
    let without = after_one_command(&procs, &[]);
    assert_eq!(without.rows(secs(15)).len(), 1, "without the pane, what runs in the shell is a row");
    let with = after_one_command(&procs, &[400]);
    assert!(with.rows(secs(15)).is_empty(), "a pane is in the rail already, and what runs under it is its own");
}

#[test]
fn a_shell_stands_for_what_runs_in_it_and_by_itself_is_no_row() {
    let procs = [seen(500, 1, 11, "bash"), seen(501, 500, 11, "vite"), seen(502, 500, 11, "tail")];
    let watch = after_one_command(&procs, &[]);
    let names: Vec<String> = watch.rows(secs(15)).into_iter().map(|left| left.name).collect();
    // Mended to the new count: the two programs that the shell began in the same second are one command, which is ONE row named by both (they were two rows).
    assert_eq!(names, ["vite | tail"], "the shell is walked through to the programs in it, and what it began together is one row");
    let alone = after_one_command(&[seen(510, 1, 11, "zsh")], &[]);
    assert!(alone.rows(secs(15)).is_empty());
}

#[test]
fn what_a_program_started_is_one_row_and_its_lines_are_the_ones_that_can_be_read() {
    let mut esbuild = seen(602, 601, 11, "esbuild");
    esbuild.tail = vec!["ready in 300 ms".to_string()];
    let procs = [seen(600, 1, 11, "npm run dev"), seen(601, 600, 11, "node"), esbuild];
    let watch = after_one_command(&procs, &[]);
    let rows = watch.rows(secs(15));
    assert_eq!(rows.len(), 1, "the node under npm and the esbuild under node are its own");
    assert_eq!(rows[0].tail, ["ready in 300 ms"]);
}

#[test]
fn a_program_whose_parent_ended_is_listed_by_itself_and_the_rows_are_oldest_first_and_few() {
    // Mended to the new count: the programs that one parent began in the same second are one row, so each of these has a parent of its own (they were all the one that is gone).
    let mut procs = vec![seen(900, 3900, 11, "later")];
    for n in 0..14 {
        procs.push(seen(800 + n, 3800 + n, 11, &format!("job{n}")));
    }
    procs[0].started += 1;
    let watch = after_one_command(&procs, &[]);
    let rows = watch.rows(secs(15));
    assert_eq!(rows.len(), MOST_ROWS);
    assert_eq!(rows[0].name, "job0", "oldest first, and by number among the same second");
    assert!(rows.iter().all(|left| left.name != "later"), "the newest are the ones that fall off the end");
}

#[test]
fn stop_asks_first_waits_and_only_then_offers_the_hard_one() {
    let procs = [seen(200, 1, 11, "npm run dev")];
    let mut watch = after_one_command(&procs, &[]);
    assert_eq!(watch.stop(999, secs(16)), None, "a program that is not listed is never touched");
    let first = watch.stop(200, secs(16)).expect("the first press asks");
    assert_eq!(first, Do { pid: 200, started: EPOCH + 11, hard: false, also: Vec::new() });
    assert_eq!(watch.rows(secs(17))[0].stop, StopState::Asked);
    assert_eq!(watch.stop(200, secs(17)), None, "a press while the asking is waited for does nothing");
    assert_eq!(watch.rows(secs(19))[0].stop, StopState::Asked, "three seconds is not the wait yet");
    assert_eq!(watch.rows(secs(21))[0].stop, StopState::Stuck);
    let second = watch.stop(200, secs(21)).expect("the second press, after the wait, ends it with no asking");
    assert_eq!(second, Do { pid: 200, started: EPOCH + 11, hard: true, also: Vec::new() });
    assert_eq!(watch.rows(secs(22))[0].stop, StopState::Asked);
    assert!(matches!(watch.rows(secs(26))[0].stop, StopState::Failed { .. }), "still there after that: said so, not asked about again");
    let again = watch.stop(200, secs(27)).expect("a press after that starts over, with the asking");
    assert!(!again.hard);
}

#[test]
fn a_stop_that_could_not_be_sent_says_why_and_may_be_pressed_again() {
    let procs = [seen(200, 1, 11, "npm run dev")];
    let mut watch = after_one_command(&procs, &[]);
    watch.stop(200, secs(16)).expect("asked");
    watch.failed(200, "not allowed".to_string());
    assert_eq!(watch.rows(secs(16))[0].stop, StopState::Failed { why: "not allowed".to_string() });
    assert_eq!(watch.stop(200, secs(17)).map(|stop| stop.hard), Some(false));
    assert_eq!(watch.rows(secs(17))[0].stop, StopState::Asked, "the failure is cleared by the new asking");
}

#[test]
fn calls_that_never_ended_are_closed_when_nothing_runs() {
    let mut watch = Watch::default();
    watch.began("c1", secs(10));
    watch.began("c1", secs(11));
    watch.close_all(secs(14));
    let procs = [seen(200, 1, 12, "vite")];
    watch.look(&look_at(15, &procs, &[]));
    watch.look(&look_at(17, &procs, &[]));
    assert_eq!(watch.rows(secs(17)).len(), 1, "a command that began at 10 and was closed at 14 is a command that left it");
    watch.ended("c2", secs(20));
    assert_eq!(watch.spans.len(), 1, "the end of a call that was never a command is nothing");
}

#[test]
fn the_name_of_a_runner_says_what_it_runs_and_a_secret_in_it_is_not_shown() {
    let words = |line: &str| line.split(' ').map(str::to_string).collect::<Vec<_>>();
    assert_eq!(name_of(&words("npm run dev --port 3000")), "npm run dev");
    assert_eq!(name_of(&words("/usr/local/bin/node /app/server.js --port 3000")), "server.js");
    assert_eq!(name_of(&words("sleep 600")), "sleep");
    let name = name_of(&words("npm run ghp_Zq9XkLm2NvB7rT4wYd8sPa3UeCh6JfG1oI5"));
    assert!(!name.contains("Zq9XkLm2"), "a key that a command line carries is not on the card: {name}");
}

fn folder_of(test: &str) -> std::path::PathBuf {
    let folder = std::env::temp_dir().join(format!("cursio-running-{}-{test}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("a folder for the test");
    folder
}

#[test]
fn the_end_of_an_output_file_is_plain_short_and_has_no_secret() {
    let folder = folder_of("lines");
    let file = folder.join("dev.log");
    let secret = "ghp_Zq9XkLm2NvB7rT4wYd8sPa3UeCh6JfG1oI5";
    let text = format!("old\nold2\n\u{1b}[32mready in 300 ms\u{1b}[0m\n\nprogress 10%\rprogress 90%\nkey {secret}\n{}\n", "word ".repeat(100));
    std::fs::write(&file, text).expect("the file");
    let lines = last_lines(&file);
    assert_eq!(lines.len(), TAIL_LINES, "the last five of what it printed: {lines:?}");
    assert_eq!((lines[0].as_str(), lines[1].as_str(), lines[2].as_str()), ("old2", "ready in 300 ms", "progress 90%"));
    assert!(lines[3].starts_with("key "), "{lines:?}");
    assert!(lines.iter().all(|line| !line.contains("Zq9XkLm2")), "a key in its output is not on the card");
    assert_eq!(lines[4].chars().count(), LINE_AT_MOST, "a long line is cut");
    // A file that is longer than what is read begins with half a line, which is not one of them.
    let long = format!("{}\nfirst\nsecond\n", "y".repeat(2 * TAIL_BYTES as usize));
    std::fs::write(&file, long).expect("the file");
    assert_eq!(last_lines(&file), ["first", "second"]);
    assert!(last_lines(&folder.join("none.log")).is_empty());
    let _ = std::fs::remove_dir_all(&folder);
}

/// A stand-in program that a test starts and always ends.
#[cfg(unix)]
struct Standin(Child);

#[cfg(unix)]
impl Drop for Standin {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[cfg(unix)]
fn standin(script: &str) -> Standin {
    let mut command = Command::new("/bin/sh");
    command.args(["-c", script]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    Standin(command.spawn().expect("the stand-in starts"))
}

#[cfg(unix)]
fn waits_for_the_words(script: &str) -> Standin {
    let mut command = Command::new("/bin/sh");
    command.args(["-c", script]).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
    let mut child = Standin(command.spawn().expect("the stand-in starts"));
    let mut line = String::new();
    BufReader::new(child.0.stdout.take().expect("its output")).read_line(&mut line).expect("it says it is ready");
    assert_eq!(line.trim(), "ready");
    child
}

#[cfg(unix)]
fn pid_of(program: &Standin) -> i32 {
    program.0.id() as i32
}

#[cfg(unix)]
fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).expect("a clock").as_secs()
}

#[cfg(unix)]
#[test]
fn a_scan_finds_the_children_of_a_program_with_their_folder_and_the_end_of_their_output() {
    let folder = folder_of("scan");
    let log = folder.join("dev.log");
    let mut command = Command::new("/bin/sh");
    command
        .args(["-c", "echo first; echo second; exec sleep 600"])
        .stdin(Stdio::null())
        .stdout(std::fs::File::create(&log).expect("the log"))
        .stderr(Stdio::null());
    let child = Standin(command.spawn().expect("the stand-in starts"));
    // The shell has said its two lines and has become the `sleep` before it is looked at: the file and the program are read until they
    // are so (no program is started to wait).
    let is_sleep = |pid: i32| crate::procinfo::process_args(pid).and_then(|args| args.first().cloned()).is_some_and(|first| first.ends_with("sleep"));
    let deadline = std::time::Instant::now() + crate::testkit::slack_for(secs(10));
    while (std::fs::read_to_string(&log).map_or(0, |text| text.lines().count()) < 2 || !is_sleep(pid_of(&child))) && std::time::Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(20));
    }
    let found = scan(std::process::id() as i32);
    let mine = found.iter().find(|seen| seen.pid == pid_of(&child)).expect("the child of this program is in the scan");
    assert_eq!(mine.name, "sleep");
    assert_eq!(mine.ppid, std::process::id() as i32);
    assert!(mine.folder.is_some(), "its folder is read");
    assert!(now_secs().saturating_sub(mine.started) < 20, "it began a moment ago: {}", mine.started);
    assert_eq!(mine.tail, ["first", "second"], "what it printed to a file is read from the file");
    assert!(found.iter().all(|seen| seen.pid != std::process::id() as i32), "the program that is asked of is not one of its own");
    let _ = std::fs::remove_dir_all(&folder);
}

#[cfg(unix)]
#[test]
fn a_scan_finds_what_stayed_in_the_group_after_its_parent_went() {
    // The shell starts a job, says its number and ends: the job has no parent that is there, and stays in the group of the shell.
    let mut command = Command::new("/bin/sh");
    command.args(["-c", "sleep 600 & echo $!"]).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).process_group(0);
    let mut leader = command.spawn().expect("the stand-in starts");
    let mut line = String::new();
    BufReader::new(leader.stdout.take().expect("its output")).read_line(&mut line).expect("it says the number of the job");
    let job: i32 = line.trim().parse().expect("a number");
    let leader_pid = leader.id() as i32;
    let _ = leader.wait();
    // The job has said its number before it has become `sleep` (a fork is the shell until its exec), and a process in between cannot be read: it is read
    // when it is the program (no program is started to wait).
    let is_sleep = |pid: i32| crate::procinfo::process_args(pid).and_then(|args| args.first().cloned()).is_some_and(|first| first.ends_with("sleep"));
    let deadline = std::time::Instant::now() + crate::testkit::slack_for(secs(10));
    while !is_sleep(job) && std::time::Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(20));
    }
    let found = scan(leader_pid);
    let _ = crate::os_process::kill_hard(job);
    assert!(found.iter().any(|seen| seen.pid == job), "the job is in the group of the shell that started it: {found:?}");
}

#[cfg(unix)]
#[test]
fn a_stop_ends_the_program_that_was_listed_and_not_its_neighbour() {
    let mut one = standin("exec sleep 600");
    let other = standin("exec sleep 600");
    let started = crate::procinfo::started_secs(pid_of(&one)).expect("it is there");
    end(&Do { pid: pid_of(&one), started, hard: false, also: Vec::new() }).expect("the asking is sent");
    let status = one.0.wait().expect("it ends");
    assert_eq!(status.signal(), Some(libc::SIGTERM));
    std::thread::sleep(Duration::from_millis(200));
    assert!(Standin::alive(&other), "the one beside it was not touched");
}

#[cfg(unix)]
impl Standin {
    fn alive(program: &Standin) -> bool {
        crate::os_process::is_alive(pid_of(program))
    }
}

#[cfg(unix)]
#[test]
fn a_stop_never_touches_a_number_that_belongs_to_another_program_now() {
    let program = standin("exec sleep 600");
    let started = crate::procinfo::started_secs(pid_of(&program)).expect("it is there");
    // The listed program began a minute before this one: its number was given to this one since.
    end(&Do { pid: pid_of(&program), started: started - 60, hard: true, also: Vec::new() }).expect("nothing to do is not a failure");
    std::thread::sleep(Duration::from_millis(300));
    assert!(Standin::alive(&program), "a program that is not the listed one is left alone, even for a hard stop");
}

#[cfg(unix)]
#[test]
fn a_program_that_will_not_be_asked_is_ended_by_the_second_kind_of_stop() {
    let mut stubborn = waits_for_the_words("trap '' TERM; echo ready; exec sleep 600");
    let started = crate::procinfo::started_secs(pid_of(&stubborn)).expect("it is there");
    end(&Do { pid: pid_of(&stubborn), started, hard: false, also: Vec::new() }).expect("the asking is sent");
    std::thread::sleep(Duration::from_millis(300));
    assert!(Standin::alive(&stubborn), "it does not end by being asked");
    end(&Do { pid: pid_of(&stubborn), started, hard: true, also: Vec::new() }).expect("the hard stop is sent");
    assert_eq!(stubborn.0.wait().expect("it ends").signal(), Some(libc::SIGKILL));
}

#[cfg(unix)]
#[test]
fn a_program_that_is_gone_is_not_a_failure_of_the_stop() {
    let mut gone = standin("exit 0");
    let started = crate::procinfo::started_secs(pid_of(&gone)).unwrap_or(EPOCH);
    let _ = gone.0.wait();
    assert_eq!(end(&Do { pid: pid_of(&gone), started, hard: false, also: Vec::new() }), Ok(()));
}
