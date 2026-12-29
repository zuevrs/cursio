use crate::import::{apply_in, undo_in};
use crate::testkit::import::{MINE, T0, Stand, cut_after, settings, twice, was_met};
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
