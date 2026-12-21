//! An undo of an import that is stopped by the disk, and what the settings transfer has kept beside it. The undo puts the config back, then the colours that the look had, and then takes its record away;
//! a stop in the middle must leave what the undo said again needs, and the undo said again must put back what the person has and nothing else: no copy of a config that is back already, no copy of what a
//! person saved since, and nothing taken from a way back that a transfer kept in the same state folder. The state folder that is not there yet, or goes while an import is at work, is the import's to make and
//! (when the import is stopped) to take away again; a transfer that was looked at before the import is a conflict only with an import that was made.
use super::*;

/// What a person has who imported the same look twice, with other colours the second time: the second import wrote over the look, and its record holds the colours that the look had.
struct Twice {
    look: PathBuf,
    /// The look as the first import wrote it.
    colours: Vec<u8>,
    /// The config as it was before the second import: what its undo puts back.
    config: String,
}

fn twice(stand: &Stand) -> Twice {
    let first = imported_before(stand);
    let look = first.scheme_file.expect("the colours came as a look");
    let (colours, config) = (std::fs::read(&look).unwrap(), stand.config_text());
    apply_in(&stand.config, &stand.data, &stand.preview(&bigger_font(&settings("#2E3440"))), T0 + 100).expect("the second import goes through");
    assert_ne!(std::fs::read(&look).unwrap(), colours, "the second import wrote other colours over the look");
    Twice { look, colours, config }
}

/// An undo that stops at each of its writes in turn (the copy of the config that the writer keeps, the config, the colours of the look) keeps the record, so that the undo said again is the undo, once: the
/// config and the look are what the first import left, and no copy was made of a config that was back already.
#[test]
fn an_undo_that_the_disk_stops_at_any_write_is_said_again_and_done_once_with_no_copy_of_a_config_that_is_back() {
    let mut stopped = 0;
    for skip in 0..5 {
        let stand = Stand::new(&format!("wt-failed-undo-{skip}"));
        let before = twice(&stand);
        cut_after(skip, 5);
        let said = undo_in(&stand.data, T0 + 200);
        if !was_met() {
            // The undo has no more writes than that, and went through.
            assert!(said.is_ok(), "{said:?}");
            break;
        }
        stopped += 1;
        let said = said.expect_err("the disk is full");
        assert!(said.contains("the disk is full"), "write {skip}: {said}");
        assert!(stand.record().is_file(), "write {skip}: the record stays for the undo said again: {said}");
        assert!(stand.chosen_look_is_whole(), "write {skip}: {said}");
        let copies = stand.copies();

        let said = undo_in(&stand.data, T0 + 300).unwrap_or_else(|error| panic!("write {skip}: the undo said again goes through: {error}"));
        assert_eq!(stand.config_text(), before.config, "write {skip}: the config is as it was before the second import: {said}");
        assert_eq!(std::fs::read(&before.look).unwrap(), before.colours, "write {skip}: the look has the colours that it had: {said}");
        assert_eq!(stand.copies(), copies, "write {skip}: a config that is back is not kept in a copy again: {said}");
        assert!(!stand.record().exists(), "write {skip}: the undo is done once: {said}");
        assert_eq!(undo_in(&stand.data, T0 + 400).unwrap_err(), "there is no import to undo", "write {skip}");
    }
    assert!(stopped >= 3, "the copy of the config, the config and the look are three writes of an undo that was cut: {stopped}");
}

/// The undo stopped at the colours of the look, and the person saves the config (changes a setting in the window) before they say it again: the save is theirs. The undo said again puts the colours
/// back, and does not put the config that is back over what was saved.
#[test]
fn what_a_person_saves_after_an_undo_stopped_at_the_look_is_theirs_when_the_undo_is_said_again() {
    let stand = Stand::new("wt-failed-undo-save");
    let before = twice(&stand);
    // Staging the settings, saving the older backup and writing its replacement precede the colours.
    cut_after(3, 5);
    let said = undo_in(&stand.data, T0 + 200).expect_err("the disk is full");
    assert!(was_met(), "the colours were not the fourth write: {said}");
    assert!(stand.record().is_file(), "{said}");
    assert_eq!(stand.config_text(), before.config, "the config is back: {said}");
    let copies = stand.copies();
    let saved = format!("{}\n# a line of the person's own, saved after the undo stopped\n", stand.config_text());
    std::fs::write(&stand.config, &saved).unwrap();

    let said = undo_in(&stand.data, T0 + 300).expect("the undo said again goes through");
    assert_eq!(stand.config_text(), saved, "what was saved is the person's, and the config that is back is not put back over it: {said}");
    assert_eq!(std::fs::read(&before.look).unwrap(), before.colours, "the look has the colours that it had: {said}");
    assert_eq!(stand.copies(), copies, "what was saved is not kept in a copy: {said}");
    assert!(!stand.record().exists(), "the undo is done once: {said}");
}

/// The state folder goes in the middle of an import (somebody clears it while the import is at work, with the record of the import before it). The writer of the record makes the folder again, so an import that
/// nothing stops is kept whole and has its undo. One that the disk stops at any write is not made: the config and the look are as they were, no copy of the config and no note is left, and the import said
/// again goes through and has its undo.
#[test]
fn a_state_folder_that_goes_in_the_middle_of_an_import_is_made_again_for_the_record_and_a_stopped_import_leaves_nothing() {
    // The writes that were cut, and those of them that came after the folder went.
    let (mut stopped, mut late) = (0, 0);
    for skip in 0..8 {
        let stand = Stand::new(&format!("wt-failed-folder-goes-{skip}"));
        let look = imported_before(&stand).scheme_file.expect("the colours came as a look");
        let (colours, config, copies) = (std::fs::read(&look).unwrap(), stand.config_text(), stand.copies());
        let other = stand.preview(&bigger_font(&settings("#2E3440")));

        let mut gone = false;
        cut_after(skip, 5);
        let said = apply_pausing(&stand.config, &stand.data, &other, T0 + 100, &mut || {
            std::fs::remove_dir_all(&stand.data).unwrap();
            gone = true;
        });
        let met = was_met();
        if met {
            stopped += 1;
            let said = said.expect_err("the disk is full");
            assert_eq!(stand.config_text(), config, "write {skip}: {said}");
            assert_eq!(std::fs::read(&look).unwrap(), colours, "write {skip}: the look has the colours that it had: {said}");
            assert_eq!(stand.copies(), copies, "write {skip}: no copy of the config is left: {said}");
            if gone {
                late += 1;
                assert!(!stand.files().keys().any(|name| name.starts_with("data/")), "write {skip}: nothing of the import is left in the folder that went: {said}");
            }
            apply_in(&stand.config, &stand.data, &other, T0 + 200).unwrap_or_else(|error| panic!("write {skip}: the import said again goes through: {error}"));
        } else {
            said.expect("the import that nothing stops goes through");
            assert!(gone, "write {skip}: the folder went in the middle of it");
        }
        assert!(stand.chosen_look_is_whole() && stand.record().is_file(), "write {skip}: the import that is kept has its record, in the folder that was made again");
        undo_in(&stand.data, T0 + 300).unwrap_or_else(|error| panic!("write {skip}: the import has its undo: {error}"));
        assert_eq!(stand.config_text(), config, "write {skip}");
        assert_eq!(std::fs::read(&look).unwrap(), colours, "write {skip}: the look has the colours that it had");
        assert!(!stand.record().exists(), "write {skip}: the undo is done once");
        if !met {
            break;
        }
    }
    assert!(stopped >= 4 && late >= 2, "the look, its note, the config and the record are writes of an import that was cut, and the config and the record come after the folder went: {stopped}, {late}");
}

/// What the settings transfer does beside an import. The transfer is the app's (its window is behind the `gui` feature), so these are built with it.
#[cfg(feature = "gui")]
mod with_a_transfer {
    use super::*;
    use crate::settings_transfer::{apply as way_back, fixtures_tests::doc_text, preview::Preview};

    /// What the settings transfer keeps in the state folder, beside the record of the import.
    const WAY_BACK: &str = "settings-transfer-undo.json";

    /// What the transfer brings: two keys of the look, one of which the import has changed too.
    const INCOMING: &str = "[appearance]\ntheme = \"nord\"\nui_scale = 110\n";

    /// The transfer as the window shows it for the config as it is now.
    fn looked_at(stand: &Stand) -> Preview {
        let now = way_back::read_destination(&stand.config).expect("the config reads");
        Preview::build(&doc_text(INCOMING, "mac"), now.as_deref(), None).expect("the file is previewed")
    }

    /// A transfer of settings to the config of the stand, with its way back kept in the state folder.
    fn transfer(stand: &Stand) {
        way_back::apply_in(&stand.config, &stand.data, &looked_at(stand)).expect("the transfer goes through");
    }

    /// A transfer made after the import changes the config that the undo puts back, so the undo keeps that config in a copy. The undo that stops at the colours of the look and is said again keeps it once, and
    /// the way back that the transfer kept in the same folder is not touched by either.
    #[test]
    fn an_undo_that_stops_after_a_transfer_changed_the_config_keeps_that_config_once_and_leaves_the_way_back_of_the_transfer() {
        for skip in 0..5 {
            let stand = Stand::new(&format!("wt-failed-undo-transfer-{skip}"));
            let before = twice(&stand);
            transfer(&stand);
            let (transferred, kept_way_back) = (stand.config_text(), std::fs::read(stand.data.join(WAY_BACK)).expect("the transfer kept its way back"));
            cut_after(skip, 5);
            let said = undo_in(&stand.data, T0 + 200);
            if !was_met() {
                assert!(said.is_ok(), "{said:?}");
                break;
            }
            let said = said.expect_err("the disk is full");
            assert!(stand.record().is_file(), "write {skip}: the record stays for the undo said again: {said}");
            assert_eq!(std::fs::read(stand.data.join(WAY_BACK)).unwrap(), kept_way_back, "write {skip}: the way back of the transfer is as the transfer kept it: {said}");

            undo_in(&stand.data, T0 + 300).unwrap_or_else(|error| panic!("write {skip}: the undo said again goes through: {error}"));
            assert_eq!(stand.config_text(), before.config, "write {skip}: the config is as it was before the second import");
            assert_eq!(std::fs::read(&before.look).unwrap(), before.colours, "write {skip}: the look has the colours that it had");
            assert_eq!(stand.copies().iter().filter(|copy| **copy == transferred).count(), 1, "write {skip}: the config with the transfer is kept in one copy: {:?}", stand.copies());
            assert_eq!(std::fs::read(stand.data.join(WAY_BACK)).unwrap(), kept_way_back, "write {skip}: the way back of the transfer is as the transfer kept it");
        }
    }

    /// A transfer that was looked at before an import. An import that is stopped at any of its writes leaves the config as the transfer saw it, so that transfer is no conflict and goes through (and the state
    /// folder that the import made for its record is gone, the transfer makes its own). An import that was made has changed the config: that transfer is refused, writes nothing and leaves the record of the
    /// import alone, and it goes through once the import is taken back.
    #[test]
    fn a_transfer_that_was_looked_at_before_an_import_is_a_conflict_only_with_an_import_that_was_made() {
        for skip in 0..4 {
            let stand = Stand::new(&format!("wt-failed-conflict-cut-{skip}"));
            std::fs::write(&stand.config, MINE).unwrap();
            let (seen, before) = (looked_at(&stand), stand.files());
            cut_after(skip, 5);
            let said = apply_in(&stand.config, &stand.data, &stand.preview(&settings("#2E3440")), T0).expect_err("the disk is full");
            assert!(was_met(), "write {skip} was not cut: {said}");
            assert_eq!(stand.differs_from(&before), Vec::<String>::new(), "write {skip}: {said}");
            assert!(!stand.data.exists(), "write {skip}: {said}");

            way_back::apply_in(&stand.config, &stand.data, &seen).unwrap_or_else(|fault| panic!("write {skip}: the transfer that was looked at is no conflict: {fault:?}: {said}"));
            let undone = way_back::undo_in(&stand.config, &stand.data).expect("the transfer is taken back");
            assert_eq!((undone.restored, undone.kept), (2, 0), "write {skip}");
            let config = stand.config_text();
            assert!(!config.contains("ui_scale") && config.contains("theme = \"light\""), "write {skip}: the config is as the person had it: {config}");
        }

        let stand = Stand::new("wt-failed-conflict-made");
        std::fs::write(&stand.config, MINE).unwrap();
        let seen = looked_at(&stand);
        apply_in(&stand.config, &stand.data, &stand.preview(&settings("#2E3440")), T0).expect("the import goes through");
        let kept = stand.files();
        assert_eq!(way_back::apply_in(&stand.config, &stand.data, &seen), Err(way_back::Fault::Changed));
        assert_eq!(stand.differs_from(&kept), Vec::<String>::new(), "the transfer that was refused wrote nothing, and the record of the import is as it was");
        undo_in(&stand.data, T0 + 100).expect("the import is taken back");
        assert_eq!(stand.config_text(), MINE);
        way_back::apply_in(&stand.config, &stand.data, &seen).expect("the transfer that was looked at goes through over the config that it saw");
    }

    /// A person with no state folder yet: an import that is stopped at any of its writes leaves none (the folder that it made for its record is taken away with the rest), the transfer that is made next
    /// keeps its way back in a folder of its own, and the import said again goes through. The two taken back in the order that they were made leave the config as the person had it.
    #[test]
    fn an_import_stopped_where_there_is_no_state_folder_leaves_none_and_the_transfer_and_the_import_after_it_are_taken_back_in_turn() {
        for skip in 0..4 {
            let stand = Stand::new(&format!("wt-failed-no-state-{skip}"));
            std::fs::write(&stand.config, MINE).unwrap();
            let imported = stand.preview(&settings("#2E3440"));
            let before = stand.files();
            assert!(!stand.data.exists(), "the state folder is not there yet");

            cut_after(skip, 5);
            let said = apply_in(&stand.config, &stand.data, &imported, T0).expect_err("the disk is full");
            assert!(was_met(), "write {skip} was not cut: {said}");
            assert!(said.contains("the disk is full"), "write {skip}: {said}");
            assert_eq!(stand.differs_from(&before), Vec::<String>::new(), "write {skip}: {said}");
            assert!(!stand.data.exists(), "write {skip}: the folder that the import made for its record is taken away with the rest: {said}");

            transfer(&stand);
            assert!(stand.data.join(WAY_BACK).is_file(), "write {skip}: the transfer keeps its way back in a folder of its own");
            apply_in(&stand.config, &stand.data, &stand.preview(&settings("#2E3440")), T0 + 100).expect("the import said again goes through");
            assert!(stand.chosen_look_is_whole() && stand.record().is_file() && stand.data.join(WAY_BACK).is_file(), "write {skip}");

            undo_in(&stand.data, T0 + 200).expect("the import is taken back first");
            let undone = way_back::undo_in(&stand.config, &stand.data).expect("and the transfer after it");
            assert_eq!((undone.restored, undone.kept), (2, 0), "write {skip}: both keys of the transfer are back");
            let config = stand.config_text();
            assert!(!config.contains("ui_scale") && config.contains("theme = \"light\""), "write {skip}: the config is as the person had it: {config}");
            assert!(!stand.record().exists() && !stand.data.join(WAY_BACK).exists(), "write {skip}: both records are used up");
        }
    }
}
