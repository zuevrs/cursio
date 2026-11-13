//! The line that a hand-off types for an agent's own screen keeps an agent that would leave the home folder in it (`fix181_agents_by_hand`, t2, b714): omp
//! started in the person's home folder works in `/tmp`, so the Thread's `~` is a lie, and the line says `--cwd=<home>` as the last word of the command.

use super::*;
use crate::procinfo::pin_home_in_test;

/// A folder of the test's own, a real one: the home that the test pins is asked about as a folder.
fn a_folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a folder for the test");
    dir
}

#[test]
fn omp_continued_in_the_home_folder_is_told_to_stay_in_it() {
    let home = a_folder("own-screen-home");
    let _pin = pin_home_in_test(home.clone());
    let line = command_kept_in("omp", &home);
    // A word of plain letters stays as it is; a path of Windows has a `\` in it, which is not plain, so the word is put in quotes there.
    let flag = if cfg!(windows) { format!("'--cwd={}'", home.display()) } else { format!("--cwd={}", home.display()) };
    assert_eq!(line, format!("omp {flag}"), "omp would work in /tmp with no flag");
    // The first message comes after the command, so the flag stays before it.
    let typed = terminal_with_prompt(Product::Omp, &line, "Read the brief");
    assert!(typed.starts_with(&format!("omp {flag} ")), "the flag comes before the message: {typed}");
    assert!(typed.ends_with("'Read the brief'"), "the message is the last word: {typed}");
}

#[test]
fn a_folder_that_is_not_the_home_is_left_alone() {
    let home = a_folder("own-screen-other-home");
    let project = a_folder("own-screen-project");
    let _pin = pin_home_in_test(home);
    assert_eq!(command_kept_in("omp", &project), "omp", "omp works in the folder it is started in, a project's");
    assert_eq!(command_kept_in("omp --model fast", &project), "omp --model fast");
}

#[test]
fn an_agent_that_works_where_it_is_started_gets_no_flag() {
    let home = a_folder("own-screen-claude-home");
    let _pin = pin_home_in_test(home.clone());
    for line in ["claude", "codex", "cursor-agent", "opencode", "pi", "gemini", "grok", "dsh", "a-program-no-card-has"] {
        assert_eq!(command_kept_in(line, &home), line, "{line} is no agent that leaves the home folder");
    }
}

#[test]
fn a_line_that_names_the_folder_already_is_left() {
    let home = a_folder("own-screen-said");
    let _pin = pin_home_in_test(home.clone());
    let said = format!("omp --cwd={}", home.display());
    assert_eq!(command_kept_in(&said, &home), said, "not said twice");
    assert_eq!(command_kept_in("omp --cwd /somewhere/else", &home), "omp --cwd /somewhere/else", "a person's own folder is theirs");
}

#[test]
fn a_home_with_spaces_in_its_name_is_quoted_as_one_word() {
    let home = a_folder("own screen spaced home");
    let _pin = pin_home_in_test(home.clone());
    let line = command_kept_in("omp", &home);
    assert_eq!(line, format!("omp '--cwd={}'", home.display()), "one word for a shell, in quotes");
}
