//! An entry of a list of tables is found by its name (`Change::SetInEntry`: the switch of a schedule, the Watch of a computer, the mark that a one-time schedule has run) as the reader of the config
//! holds the names up, and not by a compare of its own: a letter written as one character and the same letter written as a letter and its mark are one letter (`fold::lower`), and the name that
//! the reader gives a schedule (`rig_word`: every space and every slash a dash) is the one that the window and the command line ask for, not the one that the file says.

use super::*;

#[test]
fn a_computer_is_found_by_its_name_in_every_spelling_that_a_rename_finds_it_by() {
    let file = "[[machine]]\nname = \"Caf\u{e9} Box\"\nhost = \"me@cafe-box\"\n";
    for typed in ["Caf\u{e9} Box", "cafe\u{301}-box", "CAFE\u{301}   BOX"] {
        let after = apply(file, &Pick::WatchMachine(typed.into(), true).changes()).unwrap_or_else(|why| panic!("{typed:?}: {why}"));
        assert!(after.contains("watch = true"), "{typed:?}: {after}");
    }
}

#[test]
fn a_schedule_is_found_by_the_name_that_the_reader_gives_it_and_not_by_the_one_the_file_says() {
    // The reader makes every space and every slash of a name a dash, so these two are `deploy-prod` and `build--server` in the window and on the command line alike.
    let file = "[[schedule]]\nname = \"deploy/prod\"\nwhen = \"daily 03:00\"\ncommand = \"make\"\n\n[[schedule]]\nname = \"build  server\"\nwhen = \"daily 04:00\"\ncommand = \"make\"\n";
    let enabled = |text: &str| Config::parse(text).unwrap().schedules.list.iter().map(|one| (one.name.clone(), one.enabled)).collect::<Vec<_>>();
    assert_eq!(enabled(file), [("deploy-prod".to_string(), true), ("build--server".to_string(), true)]);
    let after = apply(file, &Pick::ScheduleEnabled("deploy-prod".into(), false).changes()).unwrap_or_else(|why| panic!("deploy-prod: {why}"));
    assert_eq!(enabled(&after), [("deploy-prod".to_string(), false), ("build--server".to_string(), true)]);
    let after = apply(file, &Pick::ScheduleEnabled("build--server".into(), false).changes()).unwrap_or_else(|why| panic!("build--server: {why}"));
    assert_eq!(enabled(&after), [("deploy-prod".to_string(), true), ("build--server".to_string(), false)]);
}
