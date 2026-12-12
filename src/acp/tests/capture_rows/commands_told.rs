//! What the Thread says of a command that an agent ran, from what the agent really sent (`../captures/`): the lines it printed and the code it ended with, live and in a session that is loaded again.
//! An agent may write words of its own round the output for its model; they are not what the command printed.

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

/// What a row says of a command: the lines it printed, each as it is told, and the code it ended with where it is not zero.
fn told_of(rig: &Rig, id: &str) -> (Vec<String>, Option<i32>) {
    let rows = rows_of(&rig.log);
    let row = row_for(&rows, id).unwrap_or_else(|| panic!("the recording has no row {id}"));
    let mut lines = Vec::new();
    let mut code = None;
    for detail in &row.details {
        match detail {
            chat::Detail::Output(line) => lines.push(line.clone()),
            chat::Detail::Exit(exit) => code = Some(*exit),
            _ => {}
        }
    }
    (lines, code)
}

#[test]
fn a_command_of_antigravity_says_what_it_printed_and_how_it_ended_and_none_of_the_header_it_writes_for_its_model() {
    for rig in [live("antigravity-1.5.14-run-and-read-files", VendorId::Antigravity), loaded("antigravity-1.5.14-run-and-read-files", VendorId::Antigravity)] {
        // `pwd && echo OK`.
        assert_eq!(told_of(&rig, "T5"), (vec!["/tmp/work".to_string(), "OK".to_string()], None));
        // `ls` of a folder with a file missing: it printed four lines and ended with 1, and the call is `completed` all the same.
        let (lines, code) = told_of(&rig, "T2");
        assert_eq!(lines.first().map(String::as_str), Some("total 0"), "{lines:?}");
        assert_eq!(lines.last().map(String::as_str), Some("---"), "{lines:?}");
        assert_eq!(code, Some(1));
        // No row of the recording holds a word of the header.
        for id in ["T2", "T3", "T4", "T5"] {
            let (lines, _) = told_of(&rig, id);
            let header = ["Created At", "Completed At", "Command exited", "Command output"];
            assert!(lines.iter().all(|line| header.iter().all(|word| !line.contains(word))), "{id}: {lines:?}");
        }
    }
}
