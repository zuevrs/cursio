//! A lock of the program is not taken with `unwrap` or `expect`: a panic of one thread that holds the lock poisons it, and every thread that comes to it after
//! would panic too, so one fault in a worker would end the window. A lock of plain state is taken through `unpoisoned` (`Locked`, `Shared`), and a lock of data that is
//! written in steps is taken with `lock()` and its `Err` looked at.

use super::*;

/// The line (from 1) of each lock that `text` takes with `unwrap` or `expect`, outside the items that only a test builds: a `Mutex` is taken by `lock()` and an `RwLock` by
/// `read()` or `write()`, with nothing in the brackets, and a call that is spread over several lines is the same call.
fn unwrapped_locks(text: &str) -> Vec<usize> {
    let (kept, plain) = mask(text);
    let (_, plain) = without_test_items(&kept, &plain);
    let mut lines = Vec::new();
    for call in [".lock()", ".read()", ".write()"] {
        for (at, _) in plain.match_indices(call) {
            let next = skip_space(plain.as_bytes(), at + call.len());
            if plain[next..].starts_with(".unwrap()") || plain[next..].starts_with(".expect(") {
                lines.push(plain[..at].matches('\n').count() + 1);
            }
        }
    }
    lines.sort_unstable();
    lines
}

#[test]
fn a_lock_taken_with_unwrap_or_expect_is_found_where_it_stands_and_no_other_call_is() {
    let text = "\
fn a() { let one = LIST.lock().unwrap(); }
fn b() {
    let two = LIST
        .read()
        .expect(\"the list\");
}
fn c() {
    let three = LIST.locked();
    let four = LIST.lock().unwrap_or_else(PoisonError::into_inner);
    let five = file.read(&mut bytes).unwrap();
    let six = LIST.write().ok();
}
// LIST.lock().unwrap()
fn d() { let said = \"LIST.write().unwrap()\"; }
#[cfg(test)]
mod tests {
    fn t() { LIST.lock().unwrap(); }
}
fn e() { LIST.write().unwrap(); }
";
    assert_eq!(unwrapped_locks(text), vec![1, 4, 19]);
}

#[test]
fn no_lock_of_the_program_is_taken_with_unwrap_or_expect() {
    let root = crate::testkit::tree::root();
    let mut files = vec!["src/main.rs".to_string(), "core/src/lib.rs".to_string()];
    for module in CORE.iter().chain(WINDOW) {
        files.extend(module_files(root, module));
    }
    assert!(files.len() > 100, "the files of the program are found: {}", files.len());
    let mut found = Vec::new();
    for file in files {
        let Ok(text) = std::fs::read_to_string(root.join(&file)) else { continue };
        found.extend(unwrapped_locks(&text).into_iter().map(|line| format!("{file}:{line}")));
    }
    assert!(
        found.is_empty(),
        "a lock that a panic poisoned makes every later call panic too: take a lock of plain state through `unpoisoned::Locked` or `Shared`, \
         and a lock of data that is written in steps with `lock()` and its `Err`: {found:?}"
    );
}
