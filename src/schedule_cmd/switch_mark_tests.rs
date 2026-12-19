//! Where `cursio schedule enable` leaves its mark of when an Automation was switched on (`scheduler::save_armed`): under the name that the entry has, and only for one that was off. A mark for one
//! that was on already would move the time that the list tells for it away from the time that the server holds, since the server reads the file again only where it changed.

use super::*;

fn entry(name: &str, more: &str) -> String {
    format!("[[schedule]]\nname = \"{name}\"\nwhen = \"every 1h\"\ncommand = \"true\"\nproject = \"/tmp\"\n{more}\n")
}

#[test]
fn a_switch_on_marks_an_entry_that_was_off_under_the_name_it_has_and_nothing_else() {
    let config = Config::parse(&format!("{}{}", entry("Nightly", "enabled = false"), entry("tests", ""))).unwrap();
    assert_eq!(config.schedules.problems, Vec::<String>::new());
    let list = &config.schedules.list;
    // The letters that were typed are not the entry's own: the one that the writer of the config finds is marked, under its own name, which is the one the server and the list ask for.
    assert_eq!(mark_of_switch(list, "nightly", true), Some("Nightly".to_string()));
    assert_eq!(mark_of_switch(list, "Nightly", true), Some("Nightly".to_string()));
    // One that is on already keeps the time that the server holds for it, and a switch off marks nothing.
    assert_eq!(mark_of_switch(list, "tests", true), None);
    assert_eq!(mark_of_switch(list, "Nightly", false), None);
    assert_eq!(mark_of_switch(list, "nobody", true), None);
}
