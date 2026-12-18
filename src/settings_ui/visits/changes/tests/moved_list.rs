//! The list of general settings that differ from what the program does without the file, which `@changed` shows: made from text in memory, by the reader and the writer that every save goes
//! through, so that nothing is kept between one asking and the next.

use super::*;

/// The keys that the list has for a file, in a fixed order.
fn keys(file: &str) -> Vec<&'static str> {
    let mut keys: Vec<&'static str> = moved(file).iter().map(|one| one.id.key).collect();
    keys.sort_unstable();
    keys
}

#[test]
fn a_setting_that_says_what_the_program_does_without_it_is_no_difference_and_one_that_says_another_is() {
    let file = "show_tips = true\nshow_status_bar = false\nkeep_awake = \"while_working\"\ncopy_on_select = false\n";
    assert_eq!(keys(file), ["keep_awake", "show_status_bar"]);
    let all = moved(file);
    let bar = all.iter().find(|one| one.id.key == "show_status_bar").expect("the status bar is listed");
    assert_eq!((bar.now.clone(), bar.default.clone()), (Setting::Bool(false), flag(true)), "the list says what the file says and what the platform's own file says");
}

#[test]
fn a_number_written_another_way_is_the_default_all_the_same() {
    assert_eq!(keys("ui_scale = 100.0\n"), Vec::<&str>::new(), "a whole number as a fraction is the number");
    assert_eq!(keys("ui_scale = 125\n"), ["ui_scale"]);
}

#[test]
fn what_may_start_a_program_or_reach_a_secret_is_never_listed_whatever_it_says() {
    let file = "editor = \"code --wait\"\nterminal_command = \"wezterm\"\nworktree_made_command = \"make\"\nssh_agent_path = \"/tmp/agent\"\nworktree_clean_days = 1\n";
    assert_eq!(keys(file), Vec::<&str>::new(), "only what the tray of changes may hold is looked at");
}

#[test]
fn taking_one_listed_setting_out_with_the_writer_leaves_the_others_listed_and_the_file_as_it_was() {
    let file = "# my note\nkeep_awake = \"while_working\"\nshow_status_bar = false\n";
    let after = apply(file, &[Change::Unset { table: "", key: "keep_awake" }]).expect("the writer takes it out");
    assert_eq!(keys(&after), ["show_status_bar"]);
    assert!(after.contains("# my note") && after.contains("show_status_bar = false"), "nothing else was touched: {after}");
}

#[test]
fn the_same_file_gives_the_same_list_each_time_and_after_a_restart() {
    let file = "keep_awake = \"while_working\"\nshow_status_bar = false\n";
    assert_eq!(moved(file), moved(file));
    // A restart reads the file and nothing else: the file written again through the writer, with nothing changed, is the same text and the same list.
    let again = apply(file, &[]).expect("the writer");
    assert_eq!(moved(&again), moved(file));
    assert!(moved("").is_empty(), "no file, no difference");
}
