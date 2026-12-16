//! The keys of the settings file that the reference left out (the third pass of the hunt of words and claims). The README says that the reference lists every key and setting, and eight keys that
//! stand alone (`thread_ci_lines`, `retry_failed_turns`, `warm_adapters`, `thread_sleep`, `search_threads_mb`, `max_working_threads`, `keep_awake`, `worktree_clean_days`) and two keys of tables (`banner_buttons`,
//! `max_tab_panes`) were named in no page, though the file that a new config starts from lists them. Each has its row now, with the default that the code has.

use super::root;
use crate::config::Config;

fn read(relative: &str) -> String {
    std::fs::read_to_string(root().join(relative)).unwrap_or_else(|error| panic!("{relative}: {error}")).replace("\r\n", "\n")
}

/// The cells of the row of the reference that begins with this first cell.
fn row_of(page: &str, first: &str) -> Vec<String> {
    let start = format!("| {first} |");
    let line = page.lines().find(|line| line.starts_with(start.as_str())).unwrap_or_else(|| panic!("docs/REFERENCE.md has no row that begins {first}"));
    line.trim().trim_matches('|').split('|').map(|cell| cell.trim().to_string()).collect()
}

#[test]
fn the_reference_has_a_row_for_each_key_that_stands_alone_and_was_left_out_with_the_default_that_the_code_has() {
    let page = read("docs/REFERENCE.md");
    let config = Config::default();
    // A later pass found an eighth: `worktree_clean_days` was named in the rows of its neighbours and had none of its own.
    let keys: [(&str, String); 8] = [
        ("thread_ci_lines", config.thread_ci_lines().to_string()),
        ("retry_failed_turns", config.retry_failed_turns().to_string()),
        ("warm_adapters", config.warm_adapters().to_string()),
        ("thread_sleep", format!("\"{}\"", config.thread_sleep().word())),
        ("search_threads_mb", config.search_threads_mb().to_string()),
        ("max_working_threads", config.max_working_threads().unwrap_or(0).to_string()),
        ("keep_awake", format!("\"{}\"", config.keep_awake.word())),
        ("worktree_clean_days", config.worktree_clean_days.to_string()),
    ];
    for (key, default) in keys {
        let row = row_of(&page, &format!("`{key}`"));
        assert_eq!(row[1], format!("`{default}`"), "the reference gives {} for `{key}`, and the code gives {default}", row[1]);
        assert!(row[2].split_whitespace().count() >= 12, "the row of `{key}` says too little of what it does: {}", row[2]);
    }
}

#[test]
fn the_rows_of_the_tables_list_the_two_keys_that_they_left_out_and_say_what_each_does() {
    let page = read("docs/REFERENCE.md");
    let config = Config::default();
    for (table, key, said) in [
        ("`[notifications]`", "banner_buttons", format!("`banner_buttons` (`{}`)", config.notifications.banner_buttons)),
        ("`[orchestration]`", "max_tab_panes", format!("`max_tab_panes` (`{}`)", config.orchestration.max_tab_panes)),
    ] {
        let row = row_of(&page, table);
        assert!(row[1].contains(&format!("`{key}`")), "the keys of the row of {table} do not list `{key}`");
        assert!(row[2].contains(&said), "the row of {table} lists `{key}` and does not say {said}");
    }
}
