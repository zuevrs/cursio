//! The tests that ask whether motion is wanted (`assert!(moves())`) ask it only once they hold the window lock. `widgets::ASKED_FOR_LESS` is the one flag of the whole test process,
//! and a window test that turns it does so under that lock and gives it back before the lock goes (`leak_tests.rs`, `flag_rules.rs`): a test that reads `moves()` before it has the lock
//! finds the flag turned when it runs beside one of those, and fails with "the test binary wants motion" for nothing that it did. `widgets/tip_travel_lock_tests.rs` reads the two files
//! of the tooltips; this reads the others that ask in an assertion.

use std::path::Path;

/// Whether a line takes the window lock, or calls the helper of its file that takes it before it does anything else (`omp_window`).
fn takes_the_lock(line: &str) -> bool {
    line.contains("lock_window()") || line.contains("omp_window(")
}

/// Whether a line is an assertion that motion is wanted.
fn asks_for_motion(line: &str) -> bool {
    ["assert!(moves()", "assert!(widgets::moves()", "assert!(crate::widgets::moves()"].iter().any(|ask| line.starts_with(ask))
}

/// For each function of a file of tests (its path from the folder of the sources): its name, where (the line) it first takes the window lock and where it first asks for motion.
fn locks_and_asks(file: &str) -> Vec<(String, Option<usize>, Option<usize>)> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("src").join(file);
    let source = std::fs::read_to_string(&path).unwrap_or_else(|why| panic!("{}: {why}", path.display()));
    let mut found: Vec<(String, Option<usize>, Option<usize>)> = Vec::new();
    for (at, line) in source.lines().enumerate() {
        let line_number = at + 1;
        let trimmed = line.trim_start();
        if trimmed.starts_with("//") {
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("fn ") {
            found.push((rest.split('(').next().unwrap_or("").to_string(), None, None));
        } else if let Some(last) = found.last_mut() {
            if takes_the_lock(trimmed) && last.1.is_none() {
                last.1 = Some(line_number);
            }
            if asks_for_motion(trimmed) && last.2.is_none() {
                last.2 = Some(line_number);
            }
        }
    }
    found
}

/// Every function of `file` that asks for motion holds the lock before it does. At least `least` of them ask, so that a file that was rewritten is not a file that is no longer looked at.
fn lock_comes_first(file: &str, least: usize) {
    let found = locks_and_asks(file);
    let asking: Vec<&(String, Option<usize>, Option<usize>)> = found.iter().filter(|(_, _, asks)| asks.is_some()).collect();
    assert!(asking.len() >= least, "{file} still has its tests that ask for motion: {found:?}");
    for (name, lock, asks) in asking {
        assert!(matches!((lock, asks), (Some(lock), Some(asks)) if lock < asks), "{file}, {name}: asks for motion (line {asks:?}) before it holds the window lock (line {lock:?})");
    }
}

#[test]
fn a_test_of_the_pill_of_a_row_of_choices_asks_for_motion_only_when_it_holds_the_window_lock() {
    lock_comes_first("controls/segment_glide_tests.rs", 2);
}

#[test]
fn a_test_of_a_thread_that_comes_back_asks_for_motion_only_when_it_holds_the_window_lock() {
    lock_comes_first("chat_ui/window_tests/replay_no_jump.rs", 1);
}
