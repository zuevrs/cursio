//! An agent that the person signed in to, or mended, outside Cursio is looked at again by the first run's review: what the session kept of it (that it is signed out, that it answered) is let go
//! (`forget`), its program is asked afresh and the new answer is kept, and what the session kept of every other agent stays as it was. The programs are stand-ins that count how often they are
//! asked, and the session is the test's own.

use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;

fn here(agent: Agent) -> Row {
    Row { agent, here: true, program: Some(PathBuf::from(format!("/stand-in/{}", agent.word()))), probe: Probe::Pending, hooks: Standing::Done }
}

fn answered(signed_in: bool) -> Probe {
    Probe::Answered { version: Some("1.0".into()), signed_in: Some(signed_in) }
}

/// A session that kept these answers, each of the file that `here` gives the agent.
fn a_session_that_knows(known: &[(Agent, Probe)]) -> Known {
    let kept = known.iter().map(|(agent, probe)| (*agent, Kept { program: PathBuf::from(format!("/stand-in/{}", agent.word())), probe: probe.clone() }));
    Arc::new(Mutex::new(kept.collect()))
}

/// Everything that a look at `rows` tells up to `Done`, over `session`, with programs that say `says` and count how often they are asked.
fn told_of_a_look(rows: &[Row], session: &Known, says: Probe, asked: &Arc<AtomicUsize>) -> Vec<Found> {
    let counted = asked.clone();
    let program: AskProgram = Arc::new(move |_: Agent, _: &Path, _: Option<&Path>| {
        counted.fetch_add(1, Ordering::SeqCst);
        says.clone()
    });
    let asking = Asking { shell: Arc::new(|_: &[String]| agents::ShellHas::default()), program, used: Arc::new(|_: Agent| None), known: session.clone() };
    let (tell, told) = mpsc::channel();
    let tell = Mutex::new(tell);
    probe_in_background_with(rows, None, asking, move |found| {
        let _ = tell.lock().unwrap().send(found);
    });
    let mut all = Vec::new();
    loop {
        match told.recv_timeout(Duration::from_secs(60)).expect("the last thing told is Done") {
            Found::Done => return all,
            found => all.push(found),
        }
    }
}

#[test]
fn what_the_session_kept_of_an_agent_is_told_at_once_and_its_program_is_not_asked() {
    let session = a_session_that_knows(&[(Agent::Codex, answered(false))]);
    let asked = Arc::new(AtomicUsize::new(0));
    let told = told_of_a_look(&[here(Agent::Codex)], &session, answered(true), &asked);
    assert_eq!(told, [Found::Probed(Agent::Codex, answered(false))], "the session's word is the answer, signed out as it was");
    assert_eq!(asked.load(Ordering::SeqCst), 0);
}

#[test]
fn an_agent_that_was_forgotten_is_asked_again_and_the_new_answer_is_kept() {
    let session = a_session_that_knows(&[(Agent::Codex, answered(false))]);
    forget_in(&session, Agent::Codex);
    let asked = Arc::new(AtomicUsize::new(0));
    let told = told_of_a_look(&[here(Agent::Codex)], &session, answered(true), &asked);
    assert_eq!(told, [Found::Probed(Agent::Codex, answered(true))]);
    assert_eq!(asked.load(Ordering::SeqCst), 1, "its program was asked once");
    assert_eq!(session.lock().unwrap().get(&Agent::Codex).map(|kept| &kept.probe), Some(&answered(true)), "the new answer is what the session keeps now");
}

#[test]
fn forgetting_one_agent_leaves_what_the_session_kept_of_the_others() {
    let session = a_session_that_knows(&[(Agent::Claude, answered(true)), (Agent::Codex, answered(false))]);
    forget_in(&session, Agent::Codex);
    let asked = Arc::new(AtomicUsize::new(0));
    let told = told_of_a_look(&[here(Agent::Claude), here(Agent::Codex)], &session, answered(true), &asked);
    assert_eq!(told.len(), 2, "{told:?}");
    assert!(told.contains(&Found::Probed(Agent::Claude, answered(true))), "{told:?}");
    assert!(told.contains(&Found::Probed(Agent::Codex, answered(true))), "{told:?}");
    assert_eq!(asked.load(Ordering::SeqCst), 1, "only the agent that was forgotten was asked");
}

#[test]
fn forgetting_an_agent_that_the_session_never_knew_changes_nothing() {
    let session = a_session_that_knows(&[(Agent::Claude, answered(true))]);
    forget_in(&session, Agent::Pi);
    assert_eq!(session.lock().unwrap().len(), 1);
}
