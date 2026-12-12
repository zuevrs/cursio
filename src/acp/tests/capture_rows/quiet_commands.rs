//! What the Thread says of a command that printed nothing, from what the agents really sent (`../captures/`): live and in a session that is loaded again. An agent words the answer of a
//! command for its model, and a command that printed nothing still has words in it (Grok heads them with the code it ended with); none of them are lines that the
//! command printed, so the row holds no line of output.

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

/// The lines that a row holds as what its command printed.
fn printed_by(rig: &Rig, id: &str) -> Vec<String> {
    let rows = rows_of(&rig.log);
    let row = row_for(&rows, id).unwrap_or_else(|| panic!("the recording has no row {id}"));
    row.details
        .iter()
        .filter_map(|detail| if let chat::Detail::Output(line) = detail { Some(line.clone()) } else { None })
        .collect()
}

#[test]
fn a_command_of_grok_that_printed_nothing_holds_no_line_and_not_the_code_that_heads_the_words_for_its_model() {
    // `sleep 25`: its result for the model is `exit: 0` and nothing else, and the call ends `completed`.
    for rig in [live("grok-1206-sleep-second-prompt", VendorId::Grok), loaded("grok-1206-sleep-second-prompt", VendorId::Grok)] {
        assert_eq!(printed_by(&rig, "T1"), Vec::<String>::new());
    }
}
