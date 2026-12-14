//! Where the files of an agent are read when the person moved them with the agent's own variable: the one table of the variables that the login shell is asked for (the word, the agent, the place
//! that the agent's reader gives for it), and what OpenCode's `OPENCODE_DB` makes of its database (`session_picks_read::database_in`). Every reader here is the one that Cursio reads the agent's files
//! with; the environment of a test is its own (`pin_environment_in_test`, `pin_in_test`), and no file of the person who runs the test is read.

use super::forced_effort::pin_environment_in_test;
use super::session_picks_fixture::place;
use super::session_picks_read::{database_in, opencode_db};
use crate::moved_homes::{HOMES, pin_in_test};
use std::path::{Path, PathBuf};

/// The reader of one agent's files: given the way that its variable names, what the reader finds.
type Reads = fn(&Path) -> PathBuf;

/// The home that holds the folder of an agent whose variable names the home and not the folder (Gemini CLI's `GEMINI_CLI_HOME` and Droid's `FACTORY_HOME_OVERRIDE`): the place that the word names.
fn home_of(folder: PathBuf) -> PathBuf {
    folder.parent().map(Path::to_path_buf).unwrap_or_default()
}

/// What each variable that the login shell is asked for moves: its word, the agent, and the reader that Cursio finds that agent's files through. The place is the way that the word names, as it is.
const READS: [(&str, &str, Reads); 11] = [
    ("CLAUDE_CONFIG_DIR", "Claude Code", |_| crate::install::agent_folder("CLAUDE_CONFIG_DIR", ".claude")),
    ("CODEX_HOME", "Codex", |_| crate::vendors::codex::codex_folder()),
    ("OMP_CODING_AGENT_DIR", "omp", |_| crate::vendors::omp::omp_folder_from(&crate::procinfo::home().unwrap_or_default(), crate::moved_homes::var_os, None)),
    ("PI_CODING_AGENT_DIR", "pi", |_| crate::plugins::Which::Pi.folder()),
    ("GEMINI_CLI_HOME", "Gemini CLI", |_| home_of(crate::vendors::gemini::gemini_folder())),
    ("GROK_HOME", "Grok", |_| crate::vendors::grok::grok_folder()),
    ("HERMES_HOME", "Hermes", |_| crate::vendors::hermes_hooks::hermes_folder()),
    ("OPENCODE_CONFIG_DIR", "OpenCode", |_| crate::plugins::Which::OpenCode.folder()),
    ("FACTORY_HOME_OVERRIDE", "Droid", |_| home_of(crate::vendors::droid::droid_folder())),
    ("CURSOR_CONFIG_DIR", "Cursor Agent", |_| crate::cursor_store::base_of(crate::cursor_store::own_folder(), crate::procinfo::home()).unwrap_or_default()),
    // OpenCode's word names a file, which has to be there to be read.
    ("OPENCODE_DB", "OpenCode", |moved| {
        std::fs::create_dir_all(moved.parent().expect("a file has a folder")).expect("a folder for the database");
        std::fs::write(moved, b"database").expect("a database");
        opencode_db().expect("the file that the variable names is the database")
    }),
];

/// Whether this process has none of the variables itself: a process that was started with one has the person's own, which is read before what a test says the shell gave.
fn process_has_none() -> bool {
    HOMES.iter().all(|name| std::env::var_os(name).is_none())
}

#[test]
fn each_variable_that_the_shell_is_asked_for_moves_the_files_of_its_agent_and_none_is_asked_for_without_a_reader() {
    let mut asked: Vec<&str> = HOMES.to_vec();
    let mut read: Vec<&str> = READS.iter().map(|(word, _, _)| *word).collect();
    asked.sort_unstable();
    read.sort_unstable();
    assert_eq!(asked, read, "a variable is asked of the login shell only with a row here that says which reader finds it, and each row is asked");
    if !process_has_none() {
        return;
    }
    let base = place("moved-table");
    let _home = crate::procinfo::pin_home_in_test(base.join("person"));
    for (word, agent, reads) in READS {
        let moved = base.join("moved").join(word.to_lowercase());
        let way = moved.to_string_lossy().into_owned();
        let _shell = pin_in_test(&[(word, way.as_str())]);
        assert_eq!(reads(&moved), moved, "{agent}: {word} names the place that its files are read in");
    }
    // With no word left the readers are where they always were: the default folders of the person's home, and no database where the agent has made none.
    assert_eq!(crate::install::agent_folder("CLAUDE_CONFIG_DIR", ".claude"), base.join("person").join(".claude"));
    assert_eq!(opencode_db(), None);
}

#[test]
fn opencodes_variable_puts_its_database_where_the_agent_finds_it() {
    let data = std::env::temp_dir().join("moved-database-data").join("opencode");
    let elsewhere = std::env::temp_dir().join("moved-database-elsewhere").join("mine.db");
    let elsewhere_word = elsewhere.to_string_lossy().into_owned();
    // The word, and the file that OpenCode opens for it (none for a database that is kept in memory).
    let rows: [(&str, Option<&str>, Option<PathBuf>); 7] = [
        ("no word", None, Some(data.join("opencode.db"))),
        ("an empty word is no word", Some(""), Some(data.join("opencode.db"))),
        ("a way from the root is the file as it stands", Some(&elsewhere_word), Some(elsewhere.clone())),
        ("a name is a file of the data folder", Some("work.db"), Some(data.join("work.db"))),
        ("a way that is not from the root is below the data folder", Some("many/work.db"), Some(data.join("many").join("work.db"))),
        ("a database in memory is no file", Some(":memory:"), None),
        ("the default name is the name of a file like any other", Some("opencode.db"), Some(data.join("opencode.db"))),
    ];
    for (what, word, file) in rows {
        assert_eq!(database_in(&data, word), file, "{what}");
    }
}

/// The folder of a person who runs OpenCode, with the database in its data folder and the files that the variable may name, each made (empty but for a mark): the person's home is the folder, and the
/// data folder is under it as the agent makes it.
fn person(name: &str, files: &[&str]) -> (PathBuf, crate::procinfo::HomePin) {
    let base = place(name);
    let home = base.join("person");
    std::fs::create_dir_all(home.join(".local/share/opencode")).expect("the data folder");
    for file in files {
        let file = home.join(".local/share/opencode").join(file);
        std::fs::create_dir_all(file.parent().expect("a file has a folder")).expect("a folder");
        std::fs::write(file, b"database").expect("a database");
    }
    (base, crate::procinfo::pin_home_in_test(home))
}

/// What the reads of OpenCode's sessions take for its database when the process says `process` and the login shell says `shell`.
fn found_with(process: &[(&str, &str)], shell: &[(&str, &str)]) -> Option<PathBuf> {
    let _environment = pin_environment_in_test(process);
    let _shell = pin_in_test(shell);
    opencode_db()
}

#[test]
fn the_database_that_is_read_is_the_one_that_the_variable_names_and_none_where_that_file_is_not_there() {
    let (base, _home) = person("moved-database", &["opencode.db", "work.db", "many/work.db"]);
    let data = base.join("person/.local/share/opencode");
    let other = base.join("other").join("mine.db");
    std::fs::create_dir_all(other.parent().unwrap()).unwrap();
    std::fs::write(&other, b"database").unwrap();
    let other_word = other.to_string_lossy().into_owned();
    let shell_file = base.join("other").join("shell.db");
    std::fs::write(&shell_file, b"database").unwrap();
    let shell_word = shell_file.to_string_lossy().into_owned();
    let missing = base.join("other").join("missing.db").to_string_lossy().into_owned();

    assert_eq!(found_with(&[], &[]), Some(data.join("opencode.db")), "no word: the database of the data folder");
    assert_eq!(found_with(&[("OPENCODE_DB", "")], &[]), Some(data.join("opencode.db")), "an empty word is no word");
    assert_eq!(found_with(&[("OPENCODE_DB", &other_word)], &[]), Some(other.clone()), "a way from the root");
    assert_eq!(found_with(&[("OPENCODE_DB", "work.db")], &[]), Some(data.join("work.db")), "a name is a file of the data folder");
    assert_eq!(found_with(&[("OPENCODE_DB", "many/work.db")], &[]), Some(data.join("many/work.db")), "and so is a way that is not from the root");
    assert_eq!(found_with(&[("OPENCODE_DB", ":memory:")], &[]), None, "a database in memory is no file, whatever else is in the data folder");
    assert_eq!(found_with(&[("OPENCODE_DB", &missing)], &[]), None, "the file that the variable names is not there: the other database is not read in its place");
    // The data folder that XDG moves is where a name is looked for, as the agent resolves it.
    let moved_data = base.join("xdg").join("opencode");
    std::fs::create_dir_all(&moved_data).unwrap();
    std::fs::write(moved_data.join("work.db"), b"database").unwrap();
    let xdg = base.join("xdg").to_string_lossy().into_owned();
    assert_eq!(found_with(&[("XDG_DATA_HOME", &xdg), ("OPENCODE_DB", "work.db")], &[]), Some(moved_data.join("work.db")));
    // A window that was opened from the Dock has the word of the login shell, and the process's own word comes before it.
    assert_eq!(found_with(&[], &[("OPENCODE_DB", &shell_word)]), Some(shell_file.clone()), "the word that the shell exports");
    assert_eq!(found_with(&[("OPENCODE_DB", &other_word)], &[("OPENCODE_DB", &shell_word)]), Some(other), "the process's own word first");
}
