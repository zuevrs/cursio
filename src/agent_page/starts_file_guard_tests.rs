//! The guard of `starts::file_control` (b3012): the rows write the file of ONE agent, `WRITES_FILE_OF` (his answer `d69_writes`: Cursio writes no key of any other agent's file), and the guard
//! is what says so. Today no other card has a key that the page writes (`KeyKind::Pick` is Codex's alone), so the lookup of keys would leave every other card out by itself and no input
//! could tell the guard from its absence. Here the lookup is given: every card is handed the keys of Codex's card, as a card that one day had such keys would be, and only the guard keeps it out.

use super::starts::*;
use crate::vendors::VendorId;
use crate::vendors::settings_sheet::SettingKey;

/// The keys of Codex's card, for whatever card is asked.
fn codex_keys(_card: VendorId, id: &str) -> Option<&'static SettingKey> {
    VendorId::Codex.spec().settings_sheet?.keys.iter().find(|key| key.id == id)
}

fn inputs_of(card: VendorId) -> Inputs<'static> {
    Inputs { card, file: &[], label: Some("~/.agent/config"), can_write: true, unreadable: None, table: None, models: &[] }
}

#[test]
fn a_card_that_is_not_the_one_whose_file_is_written_gets_no_control_for_a_key_of_its_file_whatever_keys_its_card_has() {
    for &card in crate::testkit::vendors::all() {
        for (part, id) in [(Part::Effort, "effort"), (Part::Approval, "approval"), (Part::Sandbox, "sandbox")] {
            let control = file_control_of(&codex_keys, part, id, &inputs_of(card));
            assert_eq!(control.is_some(), card == WRITES_FILE_OF, "{card:?}, the key {id}: only the card of the agent whose file is written has a control for it");
        }
    }
}

#[test]
fn the_card_of_the_agent_whose_file_is_written_gets_the_control_of_its_own_keys_and_no_other_card_has_a_row_that_writes_a_file() {
    let control = file_control_of(&codex_keys, Part::Effort, "effort", &inputs_of(WRITES_FILE_OF)).expect("a control for the effort of Codex");
    assert_eq!((control.writes, control.editable), (Writes::File("effort"), true));
    // A key that the card does not have is no control.
    assert!(file_control_of(&codex_keys, Part::Effort, "no-such-key", &inputs_of(WRITES_FILE_OF)).is_none());
    // The rows as they are made from the cards as they stand: a control that writes a file is Codex's, and no card's rows has one beside it.
    for &card in crate::testkit::vendors::all() {
        let writes: Vec<Writes> = rows(&inputs_of(card)).iter().flat_map(|row| &row.controls).map(|control| control.writes).filter(|writes| matches!(writes, Writes::File(_))).collect();
        assert_eq!(!writes.is_empty(), card == WRITES_FILE_OF, "{card:?}: {writes:?}");
    }
}
