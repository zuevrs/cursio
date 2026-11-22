//! The tests of the tooltip's voyage (`tip_travel_tests.rs`) and of its card and its run (`tip_tests.rs`) ask whether motion is wanted only once they hold the window lock. `widgets::ASKED_FOR_LESS` is the
//! one flag of the whole test process, and a window test that turns it does so under that lock and gives it back before the lock goes (`probe/leak_tests.rs`): a test that reads `moves()` before it has the
//! lock finds the flag turned when it runs beside one of those, and fails with "the test binary wants motion" for nothing that it did (seen on a busy machine, in one run of a few).

use std::path::Path;

/// For each function of a file of tests of this folder: its name, where (the line) it first takes the window lock and where it first asks `moves()`.
fn locks_and_asks(file: &str) -> Vec<(String, Option<usize>, Option<usize>)> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("src").join("widgets").join(file);
    let source = std::fs::read_to_string(&path).unwrap_or_else(|why| panic!("{}: {why}", path.display()));
    let mut found: Vec<(String, Option<usize>, Option<usize>)> = Vec::new();
    for (at, line) in source.lines().enumerate() {
        let line_number = at + 1;
        let trimmed = line.trim_start();
        if let Some(rest) = trimmed.strip_prefix("fn ") {
            found.push((rest.split('(').next().unwrap_or("").to_string(), None, None));
        } else if let Some(last) = found.last_mut() {
            if trimmed.contains("lock_window()") && last.1.is_none() {
                last.1 = Some(line_number);
            }
            if trimmed.starts_with("assert!(moves()") && last.2.is_none() {
                last.2 = Some(line_number);
            }
        }
    }
    found
}

/// Every function of `file` that does both takes the lock first. At least `least` of them do, so that a file that was rewritten is not a file that is no longer looked at.
fn lock_comes_first(file: &str, least: usize) {
    let found = locks_and_asks(file);
    let both: Vec<&(String, Option<usize>, Option<usize>)> = found.iter().filter(|(_, lock, asks)| lock.is_some() && asks.is_some()).collect();
    assert!(both.len() >= least, "{file} still has its tests that ask for motion and take the lock: {found:?}");
    for (name, lock, asks) in both {
        assert!(lock < asks, "{file}, {name}: asks for motion (line {asks:?}) before it holds the window lock (line {lock:?})");
    }
}

#[test]
fn a_test_of_the_tooltips_voyage_asks_for_motion_only_when_it_holds_the_window_lock() {
    lock_comes_first("tip_travel_tests.rs", 4);
}

#[test]
fn a_test_of_the_tooltips_run_asks_for_motion_only_when_it_holds_the_window_lock() {
    lock_comes_first("tip_tests.rs", 1);
}
