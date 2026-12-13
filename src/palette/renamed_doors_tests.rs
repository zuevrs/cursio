//! A row of the settings that was renamed or joined is found in the palette by the name it had, as the search of the settings finds it: the door to the row carries the words of its line in
//! `rows.tsv`, where the older names stand (`Entry::setting_door`). The table of the older titles is `rows::RENAMED`, which the search of the settings is held to as well.
use super::*;
use crate::settings_ui::rows;

/// The doors that the palette has for a window of this system.
fn doors() -> Vec<Entry> {
    rows::listed().into_iter().map(Entry::setting_door).collect()
}

#[test]
fn a_renamed_row_is_found_in_the_palette_by_the_older_title_and_by_the_title_it_has_now() {
    let entries = doors();
    let mut lost = Vec::new();
    let mut tried = 0;
    for (older, now) in rows::RENAMED {
        // A row with no door here (the command of a switch stands for it, or its page has no doors) is found by the search of the settings and by its command.
        let Some(door) = entries.iter().position(|entry| entry.title == *now) else { continue };
        tried += 1;
        for typed in [*older, *now] {
            if !rank(&entries, typed).iter().any(|hit| hit.entry == door) {
                lost.push(format!("{typed:?} does not find the door {now:?}"));
            }
        }
    }
    assert!(tried >= 20, "the table has the doors of twenty rows at least: {tried}");
    assert!(lost.is_empty(), "the palette does not find a renamed row by the name it had:\n{}", lost.join("\n"));
}

#[test]
fn a_door_is_found_by_the_words_of_its_line_in_the_table_that_are_not_in_its_title() {
    let entries = doors();
    let tab_status = entries.iter().position(|entry| entry.title == "Tab status").expect("the row Tab status has a door");
    assert!(entries[tab_status].keywords.contains("words on tabs"), "the door keeps the synonyms of its line: {:?}", entries[tab_status].keywords);
    assert!(!entries[tab_status].keywords.contains(','), "the commas of the table are taken out: {:?}", entries[tab_status].keywords);
    assert!(rank(&entries, "words on tabs").iter().any(|hit| hit.entry == tab_status), "the older title of the row finds it");
}
