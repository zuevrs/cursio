//! A lock must not be taken in the middle of a statement that then waits. A guard that is made inside an expression is a temporary: it lives to the end of the
//! statement, so what the statement does after it, it does with the lock held. `pane.is_agent(&lock(&pane.inner), &Config::load().0)` read the config file with
//! the pane's lock held: a disk that was slow to answer held up the pane's reader and every request that waited for that pane. To read the file first, in a statement
//! of its own, costs one line and holds nothing.
//!
//! This reads the sources of the program, NOT of the tests (a file named for tests or for the kit that they share, and the `#[cfg(test)]` items of the rest), with
//! the comments and the insides of strings blanked, and looks at every statement (the text between two of `;`, `{` and `}`) that takes a lock and, later in that same
//! text, reads the config or a file, runs a program, ends a thread or sleeps. The table is empty and stays so: what is found is mended by taking what waits out of
//! the statement and putting it before the lock.
//!
//! What it cannot see: a guard that a `let`, an `if let`, a `match` or a `while let` keeps through the block that follows, a wait that a called function makes, and
//! a wait for a channel (a pool of workers that share one receiver holds the lock for the wait on purpose). It is a line against the one shape that was found, not a
//! proof that no lock is held across a wait. It stands on text, so it runs headless in a few seconds. It is a test of logic: no size, colour or word of the look is
//! pinned here.

/// What takes a lock: the helper `lock(&x)` and the method `.lock()`.
const LOCKS: &[&str] = &["lock(&", ".lock()"];

/// What waits for something outside the program: the config, a file, a program, the end of a thread, the clock.
const WAITS: &[&str] = &[
    "::load()",
    "fs::read",
    "fs::write(",
    "fs::metadata(",
    "File::open(",
    "File::create(",
    "OpenOptions",
    "atomic_file::",
    "read_text(",
    ".read_to_string(",
    ".read_to_end(",
    ".read_line(",
    "Command::new(",
    ".output()",
    ".join()",
    "sleep(",
    ".wait()",
];

fn is_ident(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

/// Where `word` stands in `text` as itself, and not as the end of a longer name (`asleep(` is no `sleep(`, `unlock(&` is no `lock(&`). A word that begins with a mark
/// (`.join()`, `::load()`) hangs on the name before it, so there it is no matter what comes before.
fn places<'a>(text: &'a str, word: &'a str) -> impl Iterator<Item = usize> + 'a {
    let bytes = text.as_bytes();
    let begins_a_name = word.as_bytes().first().is_some_and(|byte| is_ident(*byte));
    text.match_indices(word).map(|(at, _)| at).filter(move |at| !begins_a_name || *at == 0 || !is_ident(bytes[*at - 1]))
}

/// Where the first lock of `statement` is taken, as the place where its call ends.
fn first_lock_end(statement: &str) -> Option<usize> {
    LOCKS.iter().flat_map(|word| places(statement, word).map(move |at| at + word.len())).min()
}

/// The line, from 1, that holds byte `at`.
fn line_of(text: &str, at: usize) -> usize {
    text.as_bytes()[..at.min(text.len())].iter().filter(|byte| **byte == b'\n').count() + 1
}

/// The statements of `text` (the text of a program file, its comments and strings blanked) that take a lock and wait after it: the line of the lock and the statement as it
/// is written, on one line.
fn locks_before_waits(text: &str) -> Vec<(usize, String)> {
    let mut found = Vec::new();
    let mut from = 0;
    // The end of the text ends a statement too.
    for (at, mark) in text.char_indices().filter(|(_, mark)| matches!(*mark, ';' | '{' | '}')).chain(std::iter::once((text.len(), ';'))) {
        let statement = &text[from..at];
        if let Some(end) = first_lock_end(statement)
            && WAITS.iter().any(|word| places(&statement[end..], word).next().is_some())
        {
            found.push((line_of(text, from + end), statement.split_whitespace().collect::<Vec<_>>().join(" ")));
        }
        from = at + mark.len_utf8();
    }
    found
}

/// Every such statement of the program, as `file:line: statement`.
fn found_in_the_program() -> Vec<String> {
    let mut found = Vec::new();
    for (path, text) in crate::testkit::sources::rust_files() {
        if crate::testkit::test_files::is_test_file(path) || path.starts_with("src/testkit") || !text.contains("lock(") {
            continue;
        }
        let (kept, plain) = crate::core_rules::mask(text);
        if plain.contains("#![cfg(test)]") {
            continue;
        }
        let (_, program) = crate::core_rules::without_test_items(&kept, &plain);
        for (line, statement) in locks_before_waits(&program) {
            found.push(format!("{path}:{line}: {statement}"));
        }
    }
    found
}

#[test]
fn no_statement_of_the_program_takes_a_lock_and_then_waits_in_the_same_statement() {
    let found = found_in_the_program();
    assert!(
        found.is_empty(),
        "a lock is taken in the middle of a statement that then reads a file, runs a program or waits, so it is held for all of that: do the wait first, in a statement of its \
         own, and take the lock after it:\n{}",
        found.join("\n")
    );
}

#[test]
fn a_lock_that_a_statement_takes_before_it_waits_is_found_and_the_same_work_in_two_statements_is_not() {
    let count = |text: &str| locks_before_waits(text).len();
    // The shape that was found: the lock is taken in an argument, and the config is read in the next one.
    assert_eq!(count("fn f() { pane.is_agent(&lock(&pane.inner), &config::Config::load().0); }"), 1);
    assert_eq!(count("fn f() { let n = self.table.lock().unwrap().get(&std::fs::read_to_string(path)); }"), 1);
    assert_eq!(count("fn f() { let name = lock(&a).name.clone() + &String::from_utf8_lossy(&std::fs::read(p)); }"), 1);
    assert_eq!(count("fn f() { lock(&a).push(Command::new(\"ls\").output()); }"), 1);
    assert_eq!(count("fn f() { lock(&a).push(std::thread::spawn(g).join()); }"), 1);
    assert_eq!(count("fn f() { let g = lock(&a); std::thread::sleep(d); drop(g); }"), 0, "a guard that a `let` keeps is not what this reads");
    // The same work as two statements, and the other order.
    assert_eq!(count("fn f() { let config = config::Config::load().0; pane.is_agent(&lock(&pane.inner), &config); }"), 0);
    assert_eq!(count("fn f() { let text = std::fs::read(p); lock(&a).push(text); }"), 0);
    assert_eq!(count("fn f() { pane.is_agent(&config::Config::load().0, &lock(&pane.inner)); }"), 0, "the wait is before the lock");
    assert_eq!(count("fn f() { let n = lock(&a).len(); let text = std::fs::read(p); }"), 0);
    assert_eq!(count("fn f() { if lock(&a).is_empty() { std::thread::sleep(d); } }"), 0, "a block is another statement");
    // A name that ends in the word is no lock.
    assert_eq!(count("fn f() { unlock(&a).push(std::fs::read(p)); block(&a).join(); a.try_lock().ok().map(|_| std::fs::read(p)); }"), 0);
    // What is not a wait.
    assert_eq!(count("fn f() { lock(&a).push(path.join(\"x\")); lock(&a).push(parts.join(\", \")); }"), 0, "`join` with an argument is no wait");
    assert_eq!(count("fn f() { lock(&a).push(c.status()); lock(&a).insert(asleep(1)); }"), 0, "a name that ends in `sleep` is no sleep");
}

#[test]
fn a_statement_is_told_by_its_line_and_its_words_and_a_hostile_text_is_read_to_its_end() {
    let found = locks_before_waits("fn f() {\n    let a = 1;\n    pane.is_agent(\n        &lock(&pane.inner),\n        &config::Config::load().0,\n    );\n}\n");
    assert_eq!(found, [(4_usize, "pane.is_agent( &lock(&pane.inner), &config::Config::load().0, )".to_string())], "the line of the lock, and the statement on one line");
    for text in ["", ";", "{", "}", "lock(&", ".lock()", "lock(&;sleep(", "é lock(&é Config::load(é", "}}}} lock(& ;;;; fs::read", "\n\n\nlock(&x).join()"] {
        let _ = locks_before_waits(text);
        let _ = first_lock_end(text);
    }
    assert_eq!(first_lock_end("x.lock().len()"), Some("x.lock()".len()));
    assert_eq!(first_lock_end("f(&lock(&a), &lock(&b))"), Some("f(&lock(&".len()));
    assert_eq!(first_lock_end("unlock(&a)"), None);
}
