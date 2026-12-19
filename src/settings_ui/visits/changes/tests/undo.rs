//! Putting a setting back: through the writer, against the file as it is now, and never over a value that this visit did not leave.

use super::*;

#[test]
fn undo_puts_the_first_value_back_and_the_entry_goes() {
    let mut visit = Visit::opened_on("[font]\nsize = 13\n");
    visit.pick(Pick::FontSize(14.0)).unwrap();
    visit.pick(Pick::FontSize(16.0)).unwrap();
    visit.undo(&general("font", "size")).unwrap();
    assert!(visit.file.contains("size = 13"));
    assert!(visit.list.is_empty());
}

#[test]
fn undo_of_a_setting_the_file_left_out_takes_its_line_out() {
    let mut visit = Visit::opened_on("");
    visit.pick(Pick::Theme(ThemeChoice::Dark)).unwrap();
    let theme = general("", "theme");
    assert_eq!(visit.list.undo(&theme, &visit.file), Ok(vec![Change::Unset { table: "", key: "theme" }]));
    visit.undo(&theme).unwrap();
    assert!(!visit.file.contains("theme"));
    assert!(visit.list.is_empty());
}

#[test]
fn undo_of_a_theme_goes_back_to_the_theme_the_visit_began_with() {
    let mut visit = Visit::opened_on("theme = \"light\"\n");
    visit.pick(Pick::Theme(ThemeChoice::Dark)).unwrap();
    visit.pick(Pick::Theme(ThemeChoice::Auto)).unwrap();
    visit.undo(&general("", "theme")).unwrap();
    assert!(visit.file.contains("\"light\""));
    assert!(visit.list.is_empty());
}

#[test]
fn undo_asks_the_list_and_does_not_change_it() {
    let mut visit = Visit::opened_on("[font]\nsize = 13\n");
    visit.pick(Pick::FontSize(14.0)).unwrap();
    let before = visit.list.clone();
    visit.list.undo(&general("font", "size"), &visit.file).unwrap();
    assert_eq!(visit.list, before);
}

#[test]
fn undo_of_a_value_that_was_changed_since_is_refused() {
    let mut visit = Visit::opened_on("[font]\nsize = 13\n");
    visit.pick(Pick::FontSize(14.0)).unwrap();
    // Another window, or a hand, made it 20 after the visit left it at 14.
    visit.file = visit.file.replace("size = 14", "size = 20");
    let id = general("font", "size");
    assert_eq!(visit.list.undo(&id, &visit.file), Err(Refused::ChangedSince(id.clone())));
    assert_eq!(visit.undo(&id), Err(Refused::ChangedSince(id.clone())));
    assert!(visit.file.contains("size = 20"));
    assert_eq!(visit.moved(&id), Some((int(13), int(14))));
}

/// The editor of a colour scheme kept its look as the theme, in a window that is not this visit's, and Settings was not told: the file is all that says so. Putting back the theme that this
/// visit picked would roll that look back, so it is refused and the look stays.
#[test]
fn undo_of_a_theme_is_refused_when_another_window_kept_a_look_as_the_theme_since() {
    let mut visit = Visit::opened_on("theme = \"light\"\n");
    visit.pick(Pick::Theme(ThemeChoice::Dark)).unwrap();
    visit.file = apply(&visit.file, &Pick::Theme(ThemeChoice::Scheme("my-look")).changes()).unwrap();
    let id = general("", "theme");
    assert_eq!(visit.list.undo(&id, &visit.file), Err(Refused::ChangedSince(id.clone())));
    assert_eq!(visit.undo(&id), Err(Refused::ChangedSince(id.clone())));
    assert!(visit.file.contains("\"my-look\""), "the look that the other window kept is still the theme: {}", visit.file);
    assert_eq!(visit.moved(&id), Some((text("light"), text("dark"))), "and the entry is kept as it was");
}

/// A window that follows the system keeps a look it saved for one side of Auto, and leaves the theme alone. Putting back the theme that this visit picked changes the theme and nothing
/// else: the look that the other window kept for a side is not rolled back with it.
#[test]
fn undo_of_a_theme_does_not_roll_back_the_look_that_another_window_kept_for_a_side_of_auto() {
    let mut visit = Visit::opened_on("theme = \"light\"\n");
    visit.pick(Pick::Theme(ThemeChoice::Dark)).unwrap();
    visit.file = apply(&visit.file, &Pick::ThemeDark(ThemeChoice::Scheme("my-look")).changes()).unwrap();
    visit.undo(&general("", "theme")).unwrap();
    assert!(visit.file.contains("\"light\""), "the theme is the one the visit began with: {}", visit.file);
    assert!(visit.file.contains("\"my-look\""), "and the look that the other window kept for a side of Auto is still there: {}", visit.file);
    assert!(visit.list.is_empty());
}

#[test]
fn undo_of_a_key_that_was_taken_out_since_is_refused() {
    let mut visit = Visit::opened_on("[font]\nsize = 13\nfamily = \"Menlo\"\n");
    visit.pick(Pick::FontSize(14.0)).unwrap();
    visit.file = visit.file.replace("size = 14\n", "");
    let id = general("font", "size");
    assert_eq!(visit.list.undo(&id, &visit.file), Err(Refused::ChangedSince(id.clone())));
}

#[test]
fn undo_of_a_setting_that_is_not_listed_is_refused() {
    let mut visit = Visit::opened_on("");
    visit.pick(Pick::Theme(ThemeChoice::Dark)).unwrap();
    assert_eq!(visit.list.undo(&general("", "density"), &visit.file), Err(Refused::NotChanged));
}

#[test]
fn undo_of_a_setting_that_is_put_back_already_is_refused() {
    let mut visit = Visit::opened_on("");
    visit.pick(Pick::Theme(ThemeChoice::Dark)).unwrap();
    visit.undo(&general("", "theme")).unwrap();
    // A row that is still on the screen is a stale one.
    assert_eq!(visit.undo(&general("", "theme")), Err(Refused::NotChanged));
}

#[test]
fn undo_that_the_writer_would_refuse_is_refused_and_keeps_the_entry() {
    let mut visit = Visit::opened_on("[font]\nsize = 13\n");
    visit.pick(Pick::FontSize(14.0)).unwrap();
    let id = general("font", "size");
    let broken = format!("{}= broken\n", visit.file);
    assert!(matches!(visit.list.undo(&id, &broken), Err(Refused::Unwritable(_))));
    assert_eq!(visit.moved(&id), Some((int(13), int(14))));
}

#[test]
fn a_group_is_put_back_together_by_either_of_its_settings() {
    let mut visit = Visit::opened_on("interface_style = \"classic\"\nglass = false\n");
    visit.pick(Pick::InterfaceStyle(InterfaceStyle::Glass)).unwrap();
    let changes = visit.list.undo(&general("", "interface_style"), &visit.file).unwrap();
    assert_eq!(changes.len(), 2);
    visit.undo(&general("", "glass")).unwrap();
    assert!(visit.list.is_empty());
    assert!(visit.file.contains("\"classic\""));
    assert!(visit.file.contains("glass = false"));
}

#[test]
fn a_group_is_refused_whole_when_one_of_its_settings_was_changed_since() {
    let mut visit = Visit::opened_on("interface_style = \"classic\"\nglass = false\n");
    visit.pick(Pick::InterfaceStyle(InterfaceStyle::Glass)).unwrap();
    visit.file = visit.file.replace("glass = true", "glass = false");
    let style = general("", "interface_style");
    assert_eq!(visit.list.undo(&style, &visit.file), Err(Refused::ChangedSince(general("", "glass"))));
    assert_eq!(visit.list.entries().len(), 2);
}

#[test]
fn undoing_one_of_two_changed_settings_keeps_the_other_with_its_first_value() {
    let mut visit = Visit::opened_on("theme = \"light\"\n[font]\nsize = 13\n");
    visit.pick(Pick::FontSize(14.0)).unwrap();
    visit.pick(Pick::Theme(ThemeChoice::Dark)).unwrap();
    visit.pick(Pick::FontSize(15.0)).unwrap();
    visit.undo(&general("font", "size")).unwrap();
    assert!(visit.file.contains("size = 13"));
    assert_eq!(visit.list.entries().len(), 1);
    assert_eq!(visit.moved(&general("", "theme")), Some((text("light"), text("dark"))));
    // And the other goes back from where it stands.
    visit.undo(&general("", "theme")).unwrap();
    assert!(visit.file.contains("\"light\""));
    assert!(visit.list.is_empty());
}

#[test]
fn a_setting_that_was_put_back_begins_again_from_the_file_as_it_is() {
    let mut visit = Visit::opened_on("[font]\nsize = 13\n");
    visit.pick(Pick::FontSize(14.0)).unwrap();
    visit.undo(&general("font", "size")).unwrap();
    // Changed by a hand while nothing was listed: that is where the next change begins from.
    visit.file = visit.file.replace("size = 13", "size = 15");
    visit.pick(Pick::FontSize(18.0)).unwrap();
    assert_eq!(visit.moved(&general("font", "size")), Some((int(15), int(18))));
}

#[test]
fn a_project_is_put_back_in_its_own_table_and_the_general_value_stays() {
    let mut visit = Visit::opened_on("");
    visit.pick(Pick::Checkpoints(false)).unwrap();
    visit.save(Pick::Checkpoints(false).changes_for("/work/a")).unwrap();
    let one = project("/work/a", "", "checkpoints");
    let reset = Change::ResetForProject { folder: "/work/a".to_string(), table: "", key: "checkpoints" };
    assert_eq!(visit.list.undo(&one, &visit.file), Ok(vec![reset]));
    visit.undo(&one).unwrap();
    assert!(!visit.file.contains("/work/a"));
    assert!(visit.file.contains("checkpoints = false"));
    assert_eq!(visit.moved(&general("", "checkpoints")), Some((None, flag(false))));
}

#[test]
fn a_project_is_put_back_to_its_own_first_value() {
    let mut visit = Visit::opened_on("[projects.\"/work/a\"]\ncheckpoints = true\n");
    visit.save(Pick::Checkpoints(false).changes_for("/work/a")).unwrap();
    let one = project("/work/a", "", "checkpoints");
    let set = Change::SetForProject { folder: "/work/a".to_string(), table: "", key: "checkpoints", value: Setting::Bool(true) };
    assert_eq!(visit.list.undo(&one, &visit.file), Ok(vec![set]));
}

#[test]
fn the_setting_of_another_project_or_scope_is_not_put_back_by_the_same_name() {
    let mut visit = Visit::opened_on("");
    visit.save(Pick::Checkpoints(false).changes_for("/work/a")).unwrap();
    assert_eq!(visit.list.undo(&project("/work/b", "", "checkpoints"), &visit.file), Err(Refused::NotChanged));
    assert_eq!(visit.list.undo(&general("", "checkpoints"), &visit.file), Err(Refused::NotChanged));
}

#[test]
fn a_project_value_that_was_changed_since_is_refused() {
    let mut visit = Visit::opened_on("");
    visit.save(Pick::Checkpoints(false).changes_for("/work/a")).unwrap();
    visit.file = visit.file.replace("checkpoints = false", "checkpoints = true");
    let one = project("/work/a", "", "checkpoints");
    assert_eq!(visit.list.undo(&one, &visit.file), Err(Refused::ChangedSince(one.clone())));
}

/// A folder of Windows is the key of the table of its project, written with its backslashes as the file needs and read whole again: the setting is put back in that table, and a value that the
/// file has since is not written over, for a drive, a share and a name that is not English alike.
#[cfg(windows)]
#[test]
fn a_project_with_a_folder_of_windows_is_put_back_in_its_own_table_and_a_value_changed_since_is_refused() {
    for folder in [r"C:\work\a", r"D:\Проекты\Тест", r"\\server\share\code"] {
        let mut visit = Visit::opened_on("");
        visit.save(Pick::Checkpoints(false).changes_for(folder)).unwrap();
        let one = project(folder, "", "checkpoints");
        let reset = Change::ResetForProject { folder: folder.to_string(), table: "", key: "checkpoints" };
        assert_eq!(visit.list.undo(&one, &visit.file), Ok(vec![reset]), "{folder}: {}", visit.file);
        let changed_by_hand = visit.file.replace("checkpoints = false", "checkpoints = true");
        assert_eq!(visit.list.undo(&one, &changed_by_hand), Err(Refused::ChangedSince(one.clone())), "{folder}");
        visit.undo(&one).unwrap();
        assert!(!visit.file.contains("checkpoints"), "{folder}: {}", visit.file);
        assert!(visit.list.is_empty(), "{folder}");
    }
}
