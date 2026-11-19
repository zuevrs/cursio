//! The scanner of `io::Error`s that are put bare into a line (`raw_error_tests`) reads a thread that a `thread::Builder` starts. Its `spawn(..)` gives an `io::Result` where the system has no
//! thread to give, and a `map_err(|e| e.to_string())` after it turns the system's own sentence (`Resource temporarily unavailable (os error 11)`, in the language of the PC on Windows) into
//! the line that a person reads: the start of a pane, of a watch. A thread that is started any other way has no error to put there.

use super::raw_error_tests::{declared, sites_in};

/// The names of the variables that `source` puts bare into a line, as the scanner finds them.
fn names_in(source: &str) -> Vec<String> {
    let sources = [("src/x.rs", source.to_string())];
    let declared = declared(&sources);
    sites_in("src/x.rs", source, &declared).into_iter().map(|site| site.name).collect()
}

#[test]
fn the_error_of_a_thread_that_a_builder_does_not_start_is_found_where_it_is_put_bare_into_a_line_and_the_words_of_the_system_are_not() {
    let source = r#"
fn a() -> Result<(), String> {
    std::thread::Builder::new().name("a".into()).spawn(|| ()).map_err(|e| e.to_string())?;
    Ok(())
}
fn b() -> Result<(), String> {
    thread::Builder::new().spawn(|| ()).map_err(|error| format!("no thread: {error}"))?;
    Ok(())
}
fn c() -> Result<(), String> {
    std::thread::Builder::new().spawn(|| ()).map_err(|e| crate::io_words::why(&e))?;
    Ok(())
}
fn d(pool: &Pool) -> Result<(), String> {
    pool.spawn(|| ()).map_err(|e| e.to_string())?;
    Ok(())
}
fn e(scope: &Scope) -> Result<(), String> {
    scope.spawn(|| ()).map_err(|error| format!("not io: {error}"))?;
    Ok(())
}
"#;
    let mut found = names_in(source);
    found.sort();
    assert_eq!(found, ["e", "error"], "a thread of a Builder, with a name or without one, and no other `spawn` that is given a function");
}
