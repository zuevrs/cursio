//! The descriptors that Cursio's own code makes with `libc` and not with `std`, and why none of them reaches a program that is started. `std` makes every file, pipe and socket close-on-exec; a
//! descriptor that `libc` makes is not, and a program that this one starts then holds it for as long as it lives: a copy of the pipe that the window reads is not at its end until the
//! last holder lets go. A call that is not in the table has to be, with the way that its descriptor is kept from a program that is started, or be made with `std`. The count only goes down or stays.

use crate::inbound_doors_tests::code;
use std::collections::BTreeMap;

/// The calls that make a descriptor.
const CALLS: &[&str] = &[
    "libc::dup(", "libc::dup2(", "libc::dup3(", "libc::pipe(", "libc::pipe2(", "libc::socket(", "libc::socketpair(", "libc::accept(", "libc::accept4(", "libc::openpty(", "libc::posix_openpt(", "libc::open(",
    "libc::openat(", "libc::shm_open(", "libc::eventfd(", "libc::kqueue(", "libc::epoll_create1(", "libc::mkstemp(",
];

/// Every place that makes one: the file, the call, how many there are, and how the descriptor is kept from a program that is started.
const BY_LIBC: &[(&str, &str, usize, &str)] = &[
    ("core/src/acp/cli.rs", "libc::pipe(", 1, "marked close-on-exec on the next lines, before any program is started: the pipe that the handler of a signal knocks on"),
    ("core/src/browser/mod.rs", "libc::dup2(", 2, "the two ends that the browser host is given as its descriptors 3 and 4, between fork and exec: on purpose, and the only ones"),
    ("core/src/browser/mod.rs", "libc::pipe(", 1, "moved above the numbers that the host is given with `F_DUPFD_CLOEXEC` and closed: only the copies stay, and they are close-on-exec"),
    ("core/src/pty.rs", "libc::open(", 1, "the end that the shell is given as its standard streams: close-on-exec from the call itself (`O_CLOEXEC`), under the lock that the start of every pane takes (`SPAWN`)"),
    ("core/src/pty.rs", "libc::posix_openpt(", 1, "the end that the window holds: close-on-exec from the call itself (`O_CLOEXEC`), so that a program that another thread starts never holds it (`open_pair`)"),
    ("core/src/term_images/files.rs", "libc::shm_open(", 1, "owned by a `File` at once and closed at the end of the same call, with no program started in between: the object is only read"),
    ("core/src/server.rs", "libc::pipe(", 1, "marked close-on-exec on the next lines: the pipe that the handler of a signal wakes the server's loop by"),
];

#[test]
fn every_descriptor_that_libc_makes_is_kept_from_the_programs_that_are_started_or_says_why_not() {
    let mut found: BTreeMap<(String, &str), usize> = BTreeMap::new();
    for (file, lines) in code() {
        let lines = crate::program_table_tests::without_test_items(&lines);
        for call in CALLS {
            let here: usize = lines.iter().map(|line| line.matches(*call).count()).sum();
            if here > 0 {
                found.insert((file.clone(), *call), here);
            }
        }
    }
    let mut wrong = Vec::new();
    for ((file, call), here) in &found {
        match BY_LIBC.iter().find(|row| row.0 == file.as_str() && row.1 == *call) {
            None => wrong.push(format!("{file}: {here} of `{call}` and no row that says how the descriptor is kept from a program that is started (make it with `std`, which makes it close-on-exec)")),
            Some(row) if *here > row.2 => wrong.push(format!("{file}: {here} of `{call}`, and its row says {}", row.2)),
            Some(row) if *here < row.2 => wrong.push(format!("{file}: {here} of `{call}`, and its row says {}: lower it", row.2)),
            Some(_) => {}
        }
    }
    for row in BY_LIBC {
        if !found.contains_key(&(row.0.to_string(), row.1)) {
            wrong.push(format!("{}: a row for `{}` and none is made there: take the row out", row.0, row.1));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
