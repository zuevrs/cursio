//! The kit's row and head (`build169_settings_kit_select`, k1). A row is a title with what it does at the left and ONE control at the
//! right, and the control is narrow: the row's own words set how tall it is, so that every row of a page has the pitch of its sentence.
//! The one control that ran past a quarter of the sheet was a track of four or more words (255 to 376 points): it took the sentence's
//! room, and a row that is 59 points tall by its words became 76 or 93; four words are a select now (`controls::select`, `SELECT_FROM`). And a group has ONE head, the kit's
//! `settings_section_header` (15 on 22): the Computers page drew the name of its list in a second, smaller one.
//!
//! The pin of the first (`no_control_wider_than_260_points_stands_at_the_right_of_a_title`, with the table `WIDE_TODAY` of the controls that were wider) is DELETED (his A1051a, rule 8: a
//! pin of a size that a change breaks is taken out, not loosened): the track of the row `Display language` (his A1062f) is three words, 264 points in the test renderer's font, which is
//! about a tenth wider than the real one, and 260 was a size and not a fact about what a person meets.
//!
//! (The window is here and not in `tests/` because the rule that stays is read off boxes that a window drew.)

use super::*;

fn machine(name: &str, host: &str) -> config::MachineConfig {
    config::MachineConfig { name: name.into(), host: host.into(), command: None, ssh_args: Vec::new(), watch: false }
}

/// Asks the rows to draw `settings-control-NAME` for as long as it lives, and gives that back when it ends (also when an assertion fails).
pub(super) struct Probing;

impl Probing {
    pub(super) fn on() -> Probing {
        PROBE_CONTROLS.with(|flag| flag.set(true));
        Probing
    }
}

impl Drop for Probing {
    fn drop(&mut self) {
        PROBE_CONTROLS.with(|flag| flag.set(false));
    }
}

/// "One head size on the Computers page": the list's name is a label of the page's rhythm like `Add a computer`, on a line of 16 (`design51`).
#[gpui_kit::test]
fn the_computers_page_has_one_size_of_head(cx: &mut TestAppContext) {
    let config = Config { machines: vec![machine("studio", "me@studio")], ..Config::default() };
    let (_guard, handle, _view) = settings_window(cx, Page::Computers, &config);
    let boxes = drawn(cx, handle);
    for name in ["settings-header-your-computers", "settings-header-add-a-computer"] {
        assert!(boxes.has(name), "{name} is not drawn: the heads of the page are {:?}", boxes.0.keys().filter(|key| key.starts_with("settings-header-")).collect::<Vec<_>>());
    }
    for (name, spot) in boxes.0.iter().filter(|(name, _)| name.starts_with("settings-header-")) {
        // MENDED to the new fact (design51, his A835): the name over a group is the small label of the page's rhythm, a line of 16 (it was the kit's 22).
        assert!(same(spot.h, rhythm::LABEL_LINE), "{name} is not on the label's line of {}: {spot:?}", rhythm::LABEL_LINE);
    }
}
