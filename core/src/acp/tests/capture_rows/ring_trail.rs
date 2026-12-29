//! What a window says of the context after each line of the recorded runs of Claude Code. Its adapter says a count of nothing when each request begins and no cost until the update that ends
//! the turn (`chat::readout`), and the ring that took each report as it came fell to nothing and came back at every request. The recordings are the real ones, run through the engine as the
//! table of this folder runs them; the window is looked at after each line, not at the end.

use super::*;

/// What a window says of the context after each line of a recording, in the order of the lines: none until the agent has said something.
fn trail_of(name: &str, vendor: VendorId) -> Vec<Option<chat::Usage>> {
    let mut rig = Rig::new(vendor, None);
    steps_of(&read(name))
        .iter()
        .map(|step| {
            rig.play(step);
            rig.log.usage.clone()
        })
        .collect()
}

#[test]
fn on_the_recorded_runs_of_claude_code_a_count_that_was_said_is_not_taken_back_and_the_cost_does_not_go() {
    let mut readings = 0;
    for case in CASES.iter().filter(|case| case.vendor == VendorId::Claude) {
        let (mut count, mut paid, mut said) = (0, false, false);
        for (line, usage) in trail_of(case.name, case.vendor).into_iter().enumerate() {
            let Some(usage) = usage else {
                assert!(!said, "{}: after line {line} the ring had nothing, which it had a reading before", case.name);
                continue;
            };
            readings += 1;
            assert!(usage.used >= count, "{}: after line {line} the count fell from {count} to {}", case.name, usage.used);
            assert!(usage.cost.is_some() || !paid, "{}: after line {line} what the session cost was gone", case.name);
            (count, paid, said) = (usage.used, paid || usage.cost.is_some(), true);
        }
    }
    assert!(readings > 0, "the recordings say the usage at least once");
}
