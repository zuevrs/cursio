//! The settings sheet of the agents other than omp stands on the calm anatomy (`design::card`).

use crate::design::card as anatomy;

const SHEET: &str = include_str!("../agent_sheet.rs");

#[test]
fn the_sheet_is_the_frame_head_facts_and_foot_of_the_anatomy() {
    assert!(SHEET.contains("anatomy::frame"), "the sheet uses the frame of a card");
    assert!(SHEET.contains("anatomy::head"), "the sheet uses the head of a card");
    assert!(SHEET.contains("anatomy::fact"), "a setting is a label over its words");
    assert!(SHEET.contains("anatomy::foot"), "the doors are in the foot of the card");
    assert!(!SHEET.contains("RADIUS_SHEET"), "the corner is the anatomy's, not a control of its own");
    assert!(!SHEET.contains("SECTION_TITLE"), "the name of the card is the head of the anatomy");
    assert_eq!(anatomy::SHEET_PAD, 16.0);
}
