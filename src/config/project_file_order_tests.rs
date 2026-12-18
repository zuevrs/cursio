//! The tables of the projects (`[projects."/folder"]`) are held in the order the file wrote them, and not in the order of their names, which is the order of the table that the reader of TOML gives
//! (`Projects::in_file_order`): the lists that are said to be in the order of the file, and the table that holds where two name a folder alike, go by it.

use super::*;
use std::path::Path;

/// A folder that is absolute on the system the test runs on.
const ROOT: &str = if cfg!(windows) { "C:/projects" } else { "/projects" };

fn tables(config: &Config) -> Vec<String> {
    config.project_tables().into_iter().map(|(table, _)| table).collect()
}

#[test]
fn the_tables_are_listed_in_the_order_of_the_file_and_not_in_the_order_of_their_names() {
    let (zeta, alpha, mid) = (format!("{ROOT}/zeta"), format!("{ROOT}/alpha"), format!("{ROOT}/mid"));
    // One of them has only a table of its own below it, and none of its own, as a person's file may have it.
    let file = format!("[projects.\"{zeta}\"]\ncheckpoints = false\n\n[projects.\"{alpha}\".notifications]\nbell = false\n\n[projects.\"{mid}\"]\nchat_tools = \"none\"\n");
    assert_eq!(tables(&Config::parse(&file).unwrap()), [zeta, alpha, mid]);
    assert_eq!(tables(&Config::parse("").unwrap()), Vec::<String>::new(), "no file, no table");
}

#[test]
fn of_two_tables_that_name_the_same_folder_the_first_of_the_file_holds() {
    let (slash, plain) = (format!("{ROOT}/app/"), format!("{ROOT}/app"));
    // The name with the slash sorts after the one without it, so the order of the file is not the order of the names.
    let file = format!("[projects.\"{slash}\"]\ncheckpoints = false\n\n[projects.\"{plain}\"]\ncheckpoints = true\n");
    let config = Config::parse(&file).unwrap();
    let view = config.for_folder_at(Path::new(&plain), None);
    assert_eq!(view.project_key(), Some(slash.as_str()));
    assert!(!view.checkpoints_in_chats(), "the first table says what the project says");
}
