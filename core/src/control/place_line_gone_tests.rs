//! The ticket of a start that was killed does not hold the line (`place_line::owner_is_gone`). A signal that does nothing finds a process that has ended but is still listed (its parent has not
//! taken its end) "alive", and finds a number that was given to another program alive too, so the ticket of a start that was killed used to hold up every start behind it until it went `STALE`, up to
//! three minutes. The tickets are files in a folder that each test gives its own, and a start of another process is a ticket that names that process.

use super::place_line::{Order, Turn};
use crate::testkit::scratch::Scratch;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// The number of this process.
fn here() -> u32 {
    std::process::id()
}

/// A ticket of another start, put there by hand: it came at `arrival` (milliseconds since 1970), from the process `pid` and its thread 1.
fn ticket(folder: &Path, arrival: u64, pid: u32) -> PathBuf {
    std::fs::create_dir_all(folder).unwrap();
    let path = folder.join(format!("{arrival:016}-{pid}-1"));
    std::fs::File::create(&path).unwrap();
    path
}

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis() as u64
}

/// A start that waits for another process's turn (its thread is 9).
fn turn(folder: &Path) -> Turn {
    Turn::at(folder.to_path_buf(), here(), "9")
}

/// A program that runs until the test ends it, and is taken back (killed and waited for) when the test ends in any way, so that none is left behind or listed for ever.
#[cfg(unix)]
struct Sleeper(std::process::Child);

#[cfg(unix)]
impl Sleeper {
    fn start() -> Sleeper {
        Sleeper(std::process::Command::new("sleep").arg("60").spawn().expect("a program that only waits"))
    }

    fn pid(&self) -> u32 {
        self.0.id()
    }
}

#[cfg(unix)]
impl Drop for Sleeper {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[cfg(unix)]
#[test]
fn the_ticket_of_a_start_that_was_killed_and_not_yet_taken_by_its_parent_is_taken_away_at_once() {
    let scratch = Scratch::new("place-line-killed");
    let folder = scratch.path().join("7");
    let mut sleeper = Sleeper::start();
    let pid = sleeper.pid();
    let arrival = now_ms();

    // While it lives, its ticket holds the line: whoever looks finds a start before it.
    let held = ticket(&folder, arrival, pid);
    assert!(!turn(&folder).may_go(), "a start that is there holds its turn");
    assert!(held.exists());

    // It is killed and nobody takes its end: the system lists it still, and a signal that does nothing says it is alive.
    sleeper.0.kill().expect("the program is killed");
    let listed_still = (0..500).any(|_| {
        std::thread::sleep(std::time::Duration::from_millis(10));
        crate::procinfo::is_zombie(pid as crate::os_process::Pid)
    });
    assert!(listed_still, "the system lists the killed program until its end is taken");
    assert!(crate::outside::is_alive(pid), "and a signal that does nothing finds it alive, which is why the line held its ticket");

    let mut next = turn(&folder);
    assert!(next.may_go(), "the start behind it goes now, and does not wait for the ticket to go stale");
    assert_eq!(next.ahead(), 0);
    assert!(!held.exists(), "the ticket of the killed start was taken away by the one that found it");
}

#[test]
fn the_ticket_that_names_a_number_that_was_given_to_another_program_is_taken_away() {
    let scratch = Scratch::new("place-line-reused");
    let folder = scratch.path().join("7");
    let began = crate::procinfo::started_secs(here() as crate::os_process::Pid).expect("the system says when this process began");
    // This process is there, but it began an hour after the ticket that names it was laid: the start that laid it ended, and its number was given to this program.
    let before_it_was_there = ticket(&folder, (began - 3600) * 1000, here());
    let mut next = turn(&folder);
    assert!(next.may_go());
    assert!(!before_it_was_there.exists());
}

#[test]
fn a_ticket_laid_after_its_process_began_is_the_processs_own_and_stays() {
    let scratch = Scratch::new("place-line-after");
    let folder = scratch.path().join("7");
    let kept = ticket(&folder, now_ms(), here());
    let mut next = turn(&folder);
    assert!(!next.may_go(), "a start of a process that is there stands before it");
    assert_eq!(next.ahead(), 1);
    assert!(kept.exists());
}

#[test]
fn a_start_never_takes_away_its_own_ticket_whatever_the_time_on_it_says() {
    let scratch = Scratch::new("place-line-own");
    let folder = scratch.path().join("7");
    // The ticket of this very start (this process, thread 9), with a time that no process could have laid it at.
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join(format!("{:016}-{}-9", 1, here()));
    std::fs::File::create(&path).unwrap();
    let mut mine = turn(&folder);
    assert!(mine.may_go(), "it is the first of the line");
    assert!(path.exists(), "a start does not judge its own ticket");
    mine.leave();
    assert!(!path.exists());
}
