//! What stands at the very top of the settings file when its first thing is taken out (`Change::Unset`): a note of the person's and the comments of the template are the file's and not that thing's, so they
//! stay, whether a blank line sets them apart or not; what stands over any other thing still goes with it.

use super::*;

fn taken_out(text: &str, table: &'static str, key: &'static str) -> String {
    apply(text, &[Change::Unset { table, key }]).expect("the writer takes it out")
}

#[test]
fn the_words_at_the_top_of_the_file_stay_when_its_first_setting_goes_and_go_before_the_next_thing() {
    let setting = |text: &str| taken_out(text, "", "keep_awake");
    let apart = "# the template\n# says what each key does\n\nkeep_awake = \"while_working\"\nshow_status_bar = false\n";
    assert_eq!(setting(apart), "# the template\n# says what each key does\n\nshow_status_bar = false\n", "words that stand apart stay, and no blank line is asked for twice");
    let touching = "# my note\nkeep_awake = \"while_working\"\nshow_status_bar = false\n";
    assert_eq!(setting(touching), "# my note\nshow_status_bar = false\n", "a note over the first setting is the file's too");
    // The next thing may be a table, and keeps what it had over it.
    let table = "# the template\n\nkeep_awake = \"while_working\"\n\n# my fonts\n[font]\nsize = 14\n";
    assert_eq!(setting(table), "# the template\n\n# my fonts\n[font]\nsize = 14\n");
}

#[test]
fn a_table_that_is_first_and_left_empty_leaves_the_words_over_it_too() {
    let text = "# the template\n\n[font]\nsize = 14\n\n[terminal]\nscrollback = 5000\n";
    let after = taken_out(text, "font", "size");
    assert_eq!(after, "# the template\n\n[terminal]\nscrollback = 5000\n");
    assert!(Config::parse(&after).is_ok(), "{after}");
}

#[test]
fn the_words_are_all_that_is_left_of_a_file_whose_only_setting_goes() {
    for (text, table, key) in [
        ("# the template\n\nkeep_awake = \"while_working\"\n", "", "keep_awake"),
        ("# the template\n\n[font]\nsize = 14\n", "font", "size"),
    ] {
        let after = taken_out(text, table, key);
        assert_eq!(after.trim_end(), "# the template", "{text:?}");
        assert!(after.ends_with('\n') && Config::parse(&after).is_ok(), "{after:?}");
    }
    assert_eq!(taken_out("keep_awake = \"while_working\"\n", "", "keep_awake"), "", "a file that had no words has none");
}

#[test]
fn what_stands_over_a_setting_that_is_not_the_first_goes_with_it_as_it_always_did() {
    let text = "theme = \"dark\"\n# about awake\nkeep_awake = \"while_working\"\n\n[font]\nsize = 14\n";
    assert_eq!(taken_out(text, "", "keep_awake"), "theme = \"dark\"\n\n[font]\nsize = 14\n");
    let own = "# the template\n\ntheme = \"dark\"\n\n[font]\nsize = 14\n";
    assert_eq!(taken_out(own, "font", "size"), "# the template\n\ntheme = \"dark\"\n", "the words stay with the setting that stands under them");
    assert_eq!(taken_out("# only a note\n", "", "keep_awake"), "# only a note\n", "a thing that is not there changes nothing");
}
