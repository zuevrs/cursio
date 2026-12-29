//! What the Thread says of the call that runs a piece of code in place of a command (OpenCode 2's Code Mode), from what the agent really sent (`../captures/`): live and in a session that is loaded
//! again. The call is named by its tool alone and carries the code as what it was given, so the row says what ran only when the card reads it there.

use super::*;

/// The Thread of a recording, run live.
fn live(name: &str, vendor: VendorId) -> Rig {
    let mut rig = Rig::new(vendor, None);
    rig.run(&steps_of(&read(name)));
    rig
}

/// The Thread of a recording, told again as a session that is loaded.
fn loaded(name: &str, vendor: VendorId) -> Rig {
    let steps = steps_of(&read(name));
    let mut rig = Rig::new(vendor, Some(main_session(&steps)));
    rig.run(&as_history(&steps));
    rig
}

/// What a row is called.
fn title_of(rig: &Rig, id: &str) -> String {
    let rows = rows_of(&rig.log);
    row_for(&rows, id).unwrap_or_else(|| panic!("the recording has no row {id}")).title.clone()
}

#[test]
fn a_call_of_code_mode_is_called_by_the_first_line_of_the_code_it_ran_and_not_by_the_name_of_its_tool() {
    for rig in [live("opencode-2026-12-11-edit-d7d0", VendorId::OpenCode), loaded("opencode-2026-12-11-edit-d7d0", VendorId::OpenCode)] {
        // `return await search({ query: "apply_patch", limit: 10 });` is the whole of the code of the first call.
        assert_eq!(title_of(&rig, "T2"), "return await search({ query: \"apply_patch\", limit: 10 });");
        assert_eq!(title_of(&rig, "T3"), "return await search({ query: \"patch file edit diff\", limit: 10 });");
        // A command of the same tool is called by its command, as it was.
        assert_eq!(title_of(&rig, "T5"), "command -v apply_patch || echo \"apply_patch not found\"");
    }
}

#[test]
fn a_call_of_code_mode_that_a_helper_made_is_called_by_its_code_too() {
    for rig in [live("opencode-2.x-think-read-other", VendorId::OpenCode), loaded("opencode-2.x-think-read-other", VendorId::OpenCode)] {
        // Its code has three lines: the row says the first.
        assert_eq!(title_of(&rig, "T6"), "const r1 = await search({ query: \"task subagent\", limit: 10 });");
    }
}
