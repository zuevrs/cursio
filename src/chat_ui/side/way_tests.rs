//! How a side is answered (`offer_way`, b2428): a Thread of an agent whose card says that it answers a side question itself (omp's `btw`) is asked of the agent, and needs a Thread that
//! is open and nothing more; every other Thread has the fork. Pure: no pane, no window, no program.

use super::*;
use crate::chat::{ChatLog, Event};
use crate::vendors::{VendorId, VendorSpec};

/// The line that the window starts a Thread of `card` with: the program that its card says it is.
fn line_of(card: &VendorSpec) -> String {
    format!("\"$CURSIO_BIN\" acp --name \"{}\" -- {}", card.display_name, card.default_acp_command.unwrap_or(card.tui_binary))
}

/// A Thread of `who` that is up. `said` is whether something was said in it and `can_fork` whether the agent said it can fork.
fn log_of(who: &str, said: bool, can_fork: bool) -> ChatLog {
    let mut log = ChatLog::default();
    log.apply(Event::Hello { who: who.into(), cwd: "/work".into(), ready: true, session: Some("s1".into()) });
    if can_fork {
        log.apply(Event::Forkable { can: true });
    }
    if said {
        log.apply(Event::User { text: "what does main do?".into(), queued: false, files: vec![] });
    }
    log
}

/// What the window knows of a Thread that has nothing a fork needs: no session, no folder, no pane, and an agent on another computer.
fn bare<'a>(log: &'a ChatLog, command: Option<&'a str>) -> Thread<'a> {
    Thread { log: Some(log), command, session: None, folder: None, local: false, pane: false }
}

#[test]
fn a_thread_of_omp_is_asked_of_omp_whatever_the_line_says_and_a_fork_needs_none_of_what_it_has_not() {
    let log = log_of("omp", false, false);
    let line = line_of(VendorId::Omp.spec());
    assert_eq!(offer_way(&bare(&log, Some(&line))), Ok(Way::Own), "no session, no folder, no pane, nothing said, no fork, and the agent far away: {line}");
    assert_eq!(offer_way(&bare(&log, Some("\"$CURSIO_BIN\" acp --name omp --omp-rpc -- omp"))), Ok(Way::Own), "the flag of the protocol is no condition");
    assert_eq!(offer_way(&bare(&log, None)), Ok(Way::Own), "the Thread is omp's by the name it says");
    // The same Thread is refused by the fork, for each of those: that is what the other agents are.
    assert_eq!(offer(&bare(&log, Some(&line))).err(), Some(Why::Far));
}

#[test]
fn a_thread_of_omp_at_work_is_asked_too_for_the_side_sees_what_the_agent_is_writing() {
    let mut log = log_of("omp", true, true);
    log.apply(Event::Started);
    log.apply(Event::Working { doing: None, secs: 0 });
    assert!(log.working.is_some(), "the Thread is at work");
    assert_eq!(offer_way(&bare(&log, Some(&line_of(VendorId::Omp.spec())))), Ok(Way::Own));
}

#[test]
fn a_thread_of_omp_that_is_not_open_is_refused_for_the_reason_a_person_meets_first() {
    let line = line_of(VendorId::Omp.spec());
    let log = log_of("omp", true, true);
    assert_eq!(offer_way(&Thread { log: None, ..bare(&log, Some(&line)) }).err(), Some(Why::NoThread), "a Terminal pane has no Thread");
    let mut starting = ChatLog::default();
    starting.apply(Event::Hello { who: "omp".into(), cwd: "/work".into(), ready: false, session: None });
    assert_eq!(offer_way(&bare(&starting, Some(&line))).err(), Some(Why::Loading));
    let mut loading = log_of("omp", true, true);
    loading.apply(Event::Loading { total: 40 });
    assert_eq!(offer_way(&bare(&loading, Some(&line))).err(), Some(Why::Loading), "a session that is still being told again");
    let mut ended = log_of("omp", true, true);
    ended.apply(Event::Over);
    assert_eq!(offer_way(&bare(&ended, Some(&line))).err(), Some(Why::Ended));
    let mut failed = ChatLog::default();
    failed.apply(Event::Hello { who: "omp".into(), cwd: "/work".into(), ready: false, session: Some("s1".into()) });
    failed.apply(Event::Over);
    assert_eq!(offer_way(&bare(&failed, Some(&line))).err(), Some(Why::DidNotOpen));
}

#[test]
fn every_other_card_has_the_fork_as_before_and_the_ones_with_no_way_have_none() {
    for vendor in VendorId::ALL {
        let card = vendor.spec();
        let line = line_of(card);
        let log = log_of(card.key, true, true);
        let thread = Thread { log: Some(&log), command: Some(&line), session: Some("s1"), folder: Some(Path::new("/work")), local: true, pane: true };
        match card.side {
            None => assert_eq!(offer_way(&thread).err(), Some(Why::NoWay), "{}", card.key),
            Some(way) if way.answers_itself => assert_eq!(offer_way(&thread), Ok(Way::Own), "{}", card.key),
            Some(_) => assert_eq!(offer_way(&thread), offer(&thread).map(|plan| Way::Fork(Box::new(plan))), "{}: the fork is what a card that has to be forked has", card.key),
        }
    }
}

#[test]
fn the_adapter_of_a_wrapped_program_can_answer_while_busy() {
    let mut log = log_of("local wrapper", true, false);
    log.apply(Event::Started);
    for line in [
        "cursio acp -- wrapper --mode rpc-ui",
        "cursio acp -- wrapper --mode=rpc",
        "cursio acp --omp-rpc -- wrapper",
    ] {
        assert_eq!(offer_way(&bare(&log, Some(line))), Ok(Way::Own));
    }
    for line in ["cursio acp -- pi --mode rpc", "cursio acp -- wrapper -- --omp-rpc"] {
        assert_ne!(offer_way(&bare(&log, Some(line))), Ok(Way::Own));
    }
    log.btw.listed(Vec::new(), None, false);
    assert_eq!(offer_way(&bare(&log, None)), Ok(Way::Own));
}
