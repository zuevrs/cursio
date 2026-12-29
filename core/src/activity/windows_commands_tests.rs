//! A command of a PC says its paths with backslashes, and the shell that runs it (PowerShell, cmd) keeps each of them as a letter of the name. `shell_words` reads a line as a Unix shell does,
//! where a backslash outside quotes takes the letter after it and is gone, so `cat src\main.rs` was said as a read of `srcmain.rs`. Which shell ran a command is not known here, and a row that
//! says a path that is not the one that was read is worse than one that says the command (`inspect.rs`): such a line is not read.

use super::*;

#[test]
fn a_path_of_a_pc_that_is_not_in_quotes_is_not_read_as_the_path_with_its_backslashes_gone() {
    for line in [
        r"cat src\main.rs",
        r"head -n 20 C:\proj\src\main.rs",
        r#"rg -n "TODO" src\view"#,
        r"ls src\view",
        r"find src\view -name lexer.rs",
        r"sed -n '1,40p' src\main.rs",
        r"cat \\server\share\notes.txt",
        "cat src\\\u{e9}.txt",
        // A name that begins with a dot or an underscore is a name too.
        r"cat src\.env",
        r"ls src\_build",
    ] {
        assert_eq!(inspection(line), None, "{line}: the row would say a place that is not the one that was read");
    }
}

#[test]
fn a_path_in_quotes_keeps_its_backslashes_and_a_backslash_that_escapes_is_an_escape_as_it_was() {
    let read = |what: &str| Some((Looks::Read, what.to_string()));
    assert_eq!(inspection(r#"cat "C:\proj\src\main.rs""#), read(r"C:\proj\src\main.rs"));
    assert_eq!(inspection(r"cat 'C:\proj\src\main.rs'"), read(r"C:\proj\src\main.rs"));
    assert_eq!(inspection(r"cat my\ notes.txt"), read("my notes.txt"));
    assert_eq!(inspection(r#"rg "a\"b" src"#), Some((Looks::Search, "a\"b in src".to_string())));
    // The folder that a command is sent to first is taken away whole, with its backslashes: what is read is what follows it.
    assert_eq!(inspection(r"cd C:\proj && rg x src"), Some((Looks::Search, "x in src".to_string())));
    assert_eq!(inspection("cat src/main.rs"), read("src/main.rs"));
    assert_eq!(inspection("cat C:/proj/src/main.rs"), read("C:/proj/src/main.rs"));
}
