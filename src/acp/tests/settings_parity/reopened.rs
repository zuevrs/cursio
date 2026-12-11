//! A Thread that goes back to a session. The agent loads (or resumes) the session from its own record and answers with the options as they stand in it, which is what a person left on the
//! agent's own screen: the model, the level and the mode that they changed there. The Thread shows those, whatever it showed or asked for before, and asks the agent for nothing from memory.

use super::kit::*;
use super::offered::{controls_vs_settings, learned_vs_offered, lit_vs_current};

#[test]
fn a_thread_that_goes_back_to_a_session_shows_what_the_agent_says_it_has_and_asks_for_nothing() {
    let mut faults = Vec::new();
    let mut differing = 0;
    for shape in &REOPENED {
        let rec = Recording::read(shape.file);
        let thread = begin(shape.agent, &rec);
        let name = thread.name();
        let caps = &rec.init["agentCapabilities"];
        let goes_by = if caps["loadSession"] == true { "session/load" } else { "session/resume" };
        if rec.via != goes_by {
            faults.push(format!("{name}: its agent says {caps} and the recording goes back by {}", rec.via));
        }
        faults.extend(learned_vs_offered(&thread, &rec).into_iter().map(|line| format!("{name}: after going back: {line}")));
        faults.extend(controls_vs_settings(&thread).into_iter().map(|line| format!("{name}: after going back: {line}")));
        faults.extend(lit_vs_current(&thread).into_iter().map(|line| format!("{name}: after going back: {line}")));
        let asked: Vec<String> = thread.talk.sent_methods().into_iter().filter(|method| CHANGES.contains(&method.as_str())).collect();
        if !asked.is_empty() {
            faults.push(format!("{name}: a Thread that went back asked its agent for {asked:?}"));
        }
        // What the first start of the same agent said, where the session was left with another value than that start: the Thread shows the loaded one.
        let first = CANON.iter().find(|canon| canon.agent == shape.agent).map(|canon| Recording::read(canon.file));
        for loaded in rec.options() {
            let before = first.as_ref().and_then(|first| first.options().into_iter().find(|offered| offered.id == loaded.id)).map(|offered| offered.current);
            if before.as_ref().is_some_and(|before| *before != loaded.current) {
                differing += 1;
                let shown = thread.setting(&loaded.id).map(|setting| setting.current.clone());
                if shown.as_deref() != Some(loaded.current.as_str()) {
                    faults.push(format!("{name}: {} was {before:?} at the first start and {:?} in the loaded session, and the Thread shows {shown:?}", loaded.id, loaded.current));
                }
            }
        }
    }
    assert!(differing >= 1, "no reopened recording differs from its first start in a value");
    no_faults(faults, "a Thread that shows what its agent did not say after the session was loaded");
}
