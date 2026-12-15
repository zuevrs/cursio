//! What the list holds: the first value, one entry for many saves, nothing for a change that ends where it began, and what a failed save leaves.

use super::*;

#[test]
fn a_saved_change_is_listed_with_the_value_the_file_had() {
    let mut visit = Visit::opened_on("[font]\nsize = 13\n");
    visit.pick(Pick::FontSize(14.0)).unwrap();
    assert_eq!(visit.moved(&general("font", "size")), Some((int(13), int(14))));
    assert_eq!(visit.list.entries().len(), 1);
}

#[test]
fn a_setting_that_the_file_left_out_began_at_nothing() {
    let mut visit = Visit::opened_on("");
    visit.pick(Pick::Theme(ThemeChoice::Dark)).unwrap();
    assert_eq!(visit.moved(&general("", "theme")), Some((None, text("dark"))));
}

#[test]
fn a_setting_that_is_changed_again_is_one_entry_with_its_first_value() {
    let mut visit = Visit::opened_on("[font]\nsize = 13\n");
    visit.pick(Pick::FontSize(14.0)).unwrap();
    visit.pick(Pick::FontSize(16.0)).unwrap();
    assert_eq!(visit.moved(&general("font", "size")), Some((int(13), int(16))));
    assert_eq!(visit.list.entries().len(), 1);
}

#[test]
fn a_change_that_ends_where_it_began_is_not_listed() {
    let mut visit = Visit::opened_on("[font]\nsize = 13\n");
    visit.pick(Pick::FontSize(14.0)).unwrap();
    visit.pick(Pick::FontSize(13.0)).unwrap();
    assert!(visit.list.is_empty());
}

#[test]
fn a_save_that_says_what_the_file_said_is_not_listed() {
    let mut visit = Visit::opened_on("theme = \"dark\"\n");
    visit.pick(Pick::Theme(ThemeChoice::Dark)).unwrap();
    assert!(visit.list.is_empty());
}

#[test]
fn settings_are_listed_in_the_order_they_were_first_changed() {
    let mut visit = Visit::opened_on("[font]\nsize = 13\n");
    visit.pick(Pick::Theme(ThemeChoice::Dark)).unwrap();
    visit.pick(Pick::FontSize(14.0)).unwrap();
    visit.pick(Pick::Theme(ThemeChoice::Light)).unwrap();
    let ids: Vec<&SettingId> = visit.list.entries().iter().map(|entry| &entry.id).collect();
    assert_eq!(ids, [&general("", "theme"), &general("font", "size")]);
}

#[test]
fn a_line_that_says_what_leaving_it_out_says_is_no_change() {
    let mut visit = Visit::opened_on("");
    visit.pick(Pick::Theme(ThemeChoice::Dark)).unwrap();
    assert!(!visit.list.is_empty());
    visit.pick(Pick::Theme(ThemeChoice::Auto)).unwrap();
    // The file has the line now, and reads as it did when it said nothing.
    assert!(visit.file.contains("\"auto\""));
    assert!(visit.list.is_empty());
}

#[test]
fn a_theme_that_is_switched_keeps_the_theme_the_visit_began_with() {
    let mut visit = Visit::opened_on("theme = \"light\"\n");
    let theme = general("", "theme");
    visit.pick(Pick::Theme(ThemeChoice::Dark)).unwrap();
    assert_eq!(visit.moved(&theme), Some((text("light"), text("dark"))));
    visit.pick(Pick::Theme(ThemeChoice::Auto)).unwrap();
    assert_eq!(visit.moved(&theme), Some((text("light"), text("auto"))));
    visit.pick(Pick::Theme(ThemeChoice::Light)).unwrap();
    assert!(visit.list.is_empty());
}

#[test]
fn a_density_that_is_the_default_is_no_change_from_a_file_that_said_nothing() {
    let mut visit = Visit::opened_on("");
    visit.pick(Pick::Density(Density::Compact)).unwrap();
    visit.pick(Pick::Density(Density::Comfortable)).unwrap();
    assert!(visit.list.is_empty());
}

#[test]
fn a_save_that_the_writer_refused_is_not_listed() {
    let mut visit = Visit::opened_on("font = 3\n");
    assert!(visit.pick(Pick::FontSize(14.0)).is_err());
    assert!(visit.list.is_empty());
    assert_eq!(visit.file, "font = 3\n");
}

#[test]
fn a_refusal_leaves_the_entry_and_the_next_save_goes_on_from_the_first_value() {
    let mut visit = Visit::opened_on("[font]\nsize = 13\n");
    visit.pick(Pick::FontSize(14.0)).unwrap();
    let mended = visit.file.clone();
    // The file is edited by hand into something that is no TOML, so that the next save is refused.
    visit.file.push_str("= broken\n");
    assert!(visit.pick(Pick::FontSize(15.0)).is_err());
    assert_eq!(visit.moved(&general("font", "size")), Some((int(13), int(14))));
    // Mended again, the next save goes on from the first value, and the one that was refused is not in it.
    visit.file = mended;
    visit.pick(Pick::FontSize(16.0)).unwrap();
    assert_eq!(visit.moved(&general("font", "size")), Some((int(13), int(16))));
}

#[test]
fn a_save_that_the_disk_did_not_take_is_not_told() {
    let mut visit = Visit::opened_on("[font]\nsize = 13\n");
    // The writer made the text and the disk did not take it: nobody is told, and the file is as it was.
    let lost = apply(&visit.file, &Pick::FontSize(14.0).changes()).unwrap();
    assert_ne!(lost, visit.file);
    assert!(visit.list.is_empty());
    visit.pick(Pick::FontSize(15.0)).unwrap();
    assert_eq!(visit.moved(&general("font", "size")), Some((int(13), int(15))));
}

#[test]
fn a_save_of_two_keys_is_listed_as_one_group() {
    let mut visit = Visit::opened_on("interface_style = \"classic\"\nglass = false\n");
    visit.pick(Pick::InterfaceStyle(InterfaceStyle::Glass)).unwrap();
    let style = visit.entry(&general("", "interface_style")).unwrap().clone();
    let glass = visit.entry(&general("", "glass")).unwrap().clone();
    assert_eq!(style.save, glass.save);
    assert_eq!((style.before, style.now), (text("classic"), text("glass")));
    assert_eq!((glass.before, glass.now), (flag(false), flag(true)));
}

#[test]
fn two_saves_are_two_groups() {
    let mut visit = Visit::opened_on("[font]\nsize = 13\n");
    visit.pick(Pick::FontSize(14.0)).unwrap();
    visit.pick(Pick::Theme(ThemeChoice::Dark)).unwrap();
    let saves: Vec<u64> = visit.list.entries().iter().map(|entry| entry.save).collect();
    assert_eq!(saves.len(), 2);
    assert_ne!(saves[0], saves[1]);
}

#[test]
fn a_style_that_is_switched_and_switched_back_is_no_change() {
    let mut visit = Visit::opened_on("interface_style = \"classic\"\nglass = false\n");
    visit.pick(Pick::InterfaceStyle(InterfaceStyle::Glass)).unwrap();
    visit.pick(Pick::InterfaceStyle(InterfaceStyle::Classic)).unwrap();
    assert!(visit.list.is_empty());
}

#[test]
fn a_project_and_the_general_settings_are_kept_apart() {
    let mut visit = Visit::opened_on("");
    visit.pick(Pick::Checkpoints(false)).unwrap();
    visit.save(Pick::Checkpoints(false).changes_for("/work/a")).unwrap();
    visit.save(Pick::Checkpoints(true).changes_for("/work/b")).unwrap();
    assert_eq!(visit.list.entries().len(), 3);
    assert_eq!(visit.moved(&general("", "checkpoints")), Some((None, flag(false))));
    assert_eq!(visit.moved(&project("/work/a", "", "checkpoints")), Some((None, flag(false))));
    assert_eq!(visit.moved(&project("/work/b", "", "checkpoints")), Some((None, flag(true))));
}

#[test]
fn a_spelling_of_the_same_value_is_read_the_same() {
    // A header, dotted keys and an inline table are the same place for the writer, so they are for the list.
    for file in ["[font]\nsize = 13\n", "font.size = 13\n", "font = { size = 13 }\n"] {
        let mut visit = Visit::opened_on(file);
        visit.pick(Pick::FontSize(14.0)).unwrap();
        assert_eq!(visit.moved(&general("font", "size")), Some((int(13), int(14))), "{file}");
    }
}

#[test]
fn leaving_clears_the_list() {
    let mut visit = Visit::opened_on("");
    visit.pick(Pick::Theme(ThemeChoice::Dark)).unwrap();
    visit.pick(Pick::FontSize(14.0)).unwrap();
    assert_eq!(visit.list.entries().len(), 2);
    visit.list.clear();
    assert!(visit.list.is_empty());
    assert_eq!(visit.list, Changes::default());
}

#[test]
fn a_reopened_visit_has_a_fresh_list_that_begins_from_the_file() {
    let mut visit = Visit::opened_on("");
    visit.pick(Pick::Theme(ThemeChoice::Dark)).unwrap();
    visit.pick(Pick::FontSize(14.0)).unwrap();
    // Settings is put away and opened again: the view is built anew, and with it the list.
    visit.list = Changes::default();
    assert!(visit.list.is_empty());
    visit.pick(Pick::Theme(ThemeChoice::Light)).unwrap();
    assert_eq!(visit.moved(&general("", "theme")), Some((text("dark"), text("light"))));
    // What the visit before changed is not this visit's to put back.
    assert_eq!(visit.list.undo(&general("font", "size"), &visit.file), Err(Refused::NotChanged));
}
