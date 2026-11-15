//! A command that is sent through a shell or to a folder, and one that only looks (b1665): what its row says of it. Codex words every command as
//! `/bin/zsh -lc '...'`, so a row said `Ran /bin/zsh -lc 'ls'` and a person could not tell a listing from a build; a row says what the command
//! does, and the command as it was worded is in the card that the row opens to (`chat_tools::said`, `chat_ui::rich::command`).

use super::*;

fn looks(command: &str) -> Option<(Looks, String)> {
    inspection(command)
}

#[test]
fn a_shell_that_was_started_only_to_run_a_command_is_not_the_command() {
    assert_eq!(command_words("/bin/zsh -lc 'ls'"), "ls");
    assert_eq!(command_words("/bin/bash -lc \"cargo test --release\""), "cargo test --release");
    assert_eq!(command_words("bash -c ls"), "ls");
    assert_eq!(command_words("sh -c 'rg -n \"x\" src'"), "rg -n \"x\" src");
    assert_eq!(command_words("zsh -l -c 'git status -sb'"), "git status -sb");
    assert_eq!(command_words("`/bin/zsh -lc 'ls'`"), "ls", "the backticks that an agent puts round a command are not the command");
    // What the script begins with is taken away from inside it too.
    assert_eq!(command_words("/bin/zsh -lc 'cd /Users/me/p && rg x'"), "rg x");
    assert_eq!(command_words("/bin/zsh -lc 'CI=1 cargo test'"), "cargo test");
}

#[test]
fn a_shell_line_that_is_not_one_quoted_word_is_left_whole() {
    for text in [
        "bash -c 'echo $0' arg",
        "bash -lc \"echo \\\"hi\\\"\"",
        "bash -c 'it'\\''s'",
        "bash -lc",
        "bash -x script.sh",
        "bash -lc ''",
        "env bash -c ls",
        "bash -c 'unclosed",
        "bash --rcfile x -c ls",
    ] {
        assert_eq!(command_words(text), text, "{text}");
    }
}

#[test]
fn a_folder_that_a_command_is_sent_to_first_is_not_the_command() {
    assert_eq!(command_words("cd /Users/me/p && cargo test"), "cargo test");
    assert_eq!(command_words("cd '/Users/me/my project' && ls"), "ls");
    assert_eq!(command_words("cd \"/a b\"; make"), "make");
    assert_eq!(command_words("cd /a && cd b && rg x"), "rg x");
    assert_eq!(command_words("cd /a && CI=1 make"), "make");
    assert_eq!(command_words("cd /a&&make"), "make");
}

#[test]
fn a_cd_that_is_the_whole_command_or_goes_nowhere_is_left_whole() {
    for text in ["cd /Users/me/p", "cd", "cd /a &&", "cd /a ;", "cd /a && | cat", "cdrom --eject", "cd 'unclosed && ls", "cd ; ls", "cd \u{1f600}"] {
        assert_eq!(command_words(text), text, "{text}");
    }
}

#[test]
fn a_read_of_files_is_said_as_the_files() {
    let read = |what: &str| Some((Looks::Read, what.to_string()));
    assert_eq!(looks("cat src/main.rs"), read("src/main.rs"));
    assert_eq!(looks("/bin/zsh -lc 'cat -n src/main.rs'"), read("src/main.rs"));
    assert_eq!(looks("head -n 40 src/chat.rs"), read("src/chat.rs"));
    assert_eq!(looks("tail -20 log.txt"), read("log.txt"));
    assert_eq!(looks("sed -n '10,40p' src/chat.rs"), read("src/chat.rs"));
    assert_eq!(looks("sed -n 5p notes.md"), read("notes.md"));
    assert_eq!(looks("nl -ba Cargo.toml"), read("Cargo.toml"));
    assert_eq!(looks("cat a.rs b.rs"), read("a.rs, b.rs"));
    assert_eq!(looks("cat a b c d"), read("4 files"));
    assert_eq!(looks("cd /p && cat 'my file.txt'"), read("my file.txt"));
    assert_eq!(looks("/usr/bin/cat src/main.rs"), read("src/main.rs"));
}

#[test]
fn a_listing_is_said_as_the_folders() {
    let list = |what: &str| Some((Looks::List, what.to_string()));
    assert_eq!(looks("ls"), list("files"));
    assert_eq!(looks("ls -la"), list("files"));
    assert_eq!(looks("/bin/zsh -lc 'ls'"), list("files"));
    assert_eq!(looks("ls -la src/chat_ui"), list("files in src/chat_ui"));
    assert_eq!(looks("ls ."), list("files"));
    assert_eq!(looks("ls a b"), list("files in a, b"));
    assert_eq!(looks("ls a b c d"), list("files in 4 folders"));
    assert_eq!(looks("find src -type f"), list("files in src"));
    assert_eq!(looks("find . -maxdepth 2"), list("files"));
    assert_eq!(looks("rg --files src"), list("files in src"));
    assert_eq!(looks("rg --files -g '*.rs' src/chat_ui"), list("files in src/chat_ui"));
}

#[test]
fn a_search_is_said_as_its_pattern_and_its_places() {
    let search = |what: &str| Some((Looks::Search, what.to_string()));
    assert_eq!(looks("rg -n \"fn main\" src"), search("fn main in src"));
    assert_eq!(looks("rg HashMap src/chat.rs src/acp"), search("HashMap in src/chat.rs, src/acp"));
    assert_eq!(looks("grep -rn TODO ."), search("TODO in ."));
    assert_eq!(looks("/bin/zsh -lc 'cd /w && rg -n \"x\" src'"), search("x in src"));
    assert_eq!(looks("find src -name '*.rs'"), search("*.rs in src"));
    assert_eq!(looks("find . -name Cargo.toml"), search("Cargo.toml"));
}

#[test]
fn a_command_that_does_more_than_look_or_is_a_script_is_not_a_look() {
    for text in [
        "cat a.rs | wc -l",
        "ls > out.txt",
        "ls; rm -rf x",
        "ls && make",
        "ls &",
        "cat $FILE",
        "cat $(which cc)",
        "cat `which cc`",
        "cat <(ls)",
        "ls\nrm x",
        "sed -i 's/a/b/' f.rs",
        "sed -n -e '1p' f",
        "sed 's/a/b/' f",
        "sed -n '/x/p' f",
        "sed -n '1,5p'",
        "find . -name x -exec rm {} ;",
        "find . -delete",
        "find . -type f -fprint out",
        "tail -f log",
        "tail -F log",
        "tail -n 5 -f log",
        "cat",
        "head -n 5",
        "rg",
        "rg --help",
        "cargo test",
        "git status",
        "echo hi",
        "rg \"unclosed",
        "ls ${HOME}",
    ] {
        assert_eq!(looks(text), None, "{text}");
    }
}

#[test]
fn a_dollar_that_ends_a_pattern_in_quotes_is_a_pattern_and_one_that_starts_a_name_is_not() {
    assert_eq!(looks("rg \"fn main$\" src"), Some((Looks::Search, "fn main$ in src".to_string())));
    assert_eq!(looks("rg '$HOME' src"), Some((Looks::Search, "$HOME in src".to_string())), "single quotes keep a dollar");
    assert_eq!(looks("rg \"$HOME\" src"), None, "double quotes do not");
}

#[test]
fn hostile_lines_are_read_from_the_front_and_never_panic() {
    assert_eq!(looks(&format!("cat {}", "a".repeat(10_000))), None, "a line that no person says is the command it is");
    let many = "cd a && ".repeat(50_000) + "ls";
    assert_eq!(command_words(&many), "ls", "a long run of folders is read once, from its front");
    assert_eq!(looks(&many), Some((Looks::List, "files".to_string())));
    for text in [
        "bash -c '",
        "bash -lc \"",
        "cd '",
        "cd \u{1f600}",
        "'",
        "\"",
        "cd \u{65e5}\u{672c} && \u{fc}ls",
        "bash -c \u{65e5}\u{672c}",
        "ls \u{1f9d1}\u{200d}\u{1f4bb} \u{65e5}\u{672c}",
        "sed -n \u{65e5}p f",
        "rg \u{fc} \u{65e5}\u{672c}",
        "find \u{65e5} -name \u{fc}",
        "-",
        "--",
        "cat -- -x",
    ] {
        let _ = command_words(text);
        let _ = looks(text);
    }
}
