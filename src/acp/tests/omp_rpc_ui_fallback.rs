//! omp that ends before its session began is started once more in the next plainer way, each way ONCE (fix187 t3, backlog b772): from
//! `--mode rpc-ui` to `--mode rpc`, and from there to `omp acp` as it always was, and then the Thread says why it ended. There is no loop and nothing
//! below `omp acp`. The program (`cli::run`) asks the engine first (`omp_falls_back`), starts the line that `next_after_ended` gives, and tells the
//! engine, which begins the handshake anew; these tests do the same with the stand-in of omp, no real program.

use super::omp_standin::*;
use super::*;
use crate::acp::cli::{command_to_start, omp_falls_back};
use crate::acp::omp_mode::{Next, next_after_ended};
use crate::acp::omp_rpc::OmpRpcBridge;
use std::collections::VecDeque;

fn line(words: &str) -> Vec<String> {
    words.split_whitespace().map(str::to_string).collect()
}

/// The options of a Thread that is configured in omp's mode with the questions (`Options` is not `Clone`: one is made for the engine and one is kept to read).
fn in_ui(folder: &Path, session: Option<&str>) -> Options {
    let mut options = omp_rpc_options(folder, session);
    options.command = line("omp --mode rpc-ui");
    options
}

/// A program that was begun again after the first ended: its bridge and omp, and how many of the engine's lines went to it, as `Wired` keeps them
/// for the first.
struct Again {
    bridge: OmpRpcBridge,
    omp: FakeOmp,
    fed: usize,
}

impl Again {
    /// `fed` is how many of the engine's lines were written before the one that this program is to be given first (the handshake that the restart wrote).
    fn begin(folder: &Path, started: &[String], fed: usize) -> Again {
        Again { bridge: OmpRpcBridge::for_command(started), omp: FakeOmp::start(folder, Vec::new(), started), fed }
    }

    /// What the engine said and was not carried yet goes through the bridge to omp, and what omp answers comes back, until nothing moves.
    fn run(&mut self, talk: &mut Talk) {
        while self.fed < talk.sent.len() {
            let sent = talk.sent[self.fed].to_string();
            self.fed += 1;
            let (to_rpc, told) = self.bridge.from_engine(&sent);
            for message in told {
                talk.ev(Ev::Agent(message));
            }
            let mut waiting: VecDeque<String> = to_rpc.into();
            while let Some(next) = waiting.pop_front() {
                for answer in self.omp.answer(&next) {
                    let (more, told) = self.bridge.from_rpc(&answer);
                    waiting.extend(more);
                    for message in told {
                        talk.ev(Ev::Agent(message));
                    }
                }
            }
        }
    }
}

#[test]
fn each_way_down_is_one_step_and_there_is_nothing_below_omp_acp() {
    let ui = line("omp --mode rpc-ui --model x");
    let ui_resumed = line("omp --mode rpc-ui --resume abc --model x");
    // From the mode with the questions to the plain one: both lines change, and the one that is started keeps the session that it goes back to.
    assert_eq!(
        next_after_ended(&ui, &ui_resumed),
        Some(Next { configured: line("omp --mode rpc --model x"), started: line("omp --mode rpc --resume abc --model x"), rpc: true })
    );
    // From the plain mode to `omp acp`, made from the line that was configured: `omp acp` is not given omp's own `--resume`.
    let plain = line("omp --mode rpc --model x");
    let plain_resumed = line("omp --mode rpc --resume abc --model x");
    assert_eq!(
        next_after_ended(&plain, &plain_resumed),
        Some(Next { configured: line("omp acp --model x"), started: line("omp acp --model x"), rpc: false })
    );
    // Nothing is below it, and a line that is no mode of omp's protocol has no step.
    for spelling in ["omp acp --model x", "omp --mode json", "claude --mode rpcx", "omp"] {
        assert_eq!(next_after_ended(&line(spelling), &line(spelling)), None, "{spelling}");
    }
    assert_eq!(next_after_ended(&[], &[]), None);
}

#[test]
fn from_any_spelling_the_steps_are_two_at_most_and_they_end() {
    for spelling in ["omp --mode rpc-ui", "omp --mode=rpc-ui", "/opt/bin/omp --cwd=/w --mode rpc-ui --resume abc", "omp --mode rpc", "omp --mode=rpc"] {
        let (mut configured, mut started) = (line(spelling), line(spelling));
        let mut steps = 0;
        while let Some(next) = next_after_ended(&configured, &started) {
            (configured, started) = (next.configured, next.started);
            steps += 1;
            assert!(steps <= 2, "{spelling}: no loop");
        }
        assert_eq!(steps, if spelling.contains("rpc-ui") { 2 } else { 1 }, "{spelling}");
        assert!(!configured.iter().any(|word| word.starts_with("--mode")), "{spelling}: what is left is `omp acp`: {configured:?}");
    }
}

#[test]
fn omp_that_ended_in_the_mode_with_questions_is_started_again_in_the_plain_mode_and_the_thread_says_so() {
    let folder = work_folder("omp-rpc-ui-ends");
    let options = in_ui(&folder, None);
    let mut talk = Talk::new(in_ui(&folder, None));
    talk.ev(Ev::Start);
    // The person writes while the Thread is still starting, and omp ends with a line on its error output before it answered `initialize`.
    talk.ev(Ev::Said("list files".to_string()));
    talk.ev(Ev::Log("error: the tool UI could not be started".to_string()));
    let gone = Ev::Gone(Some(1));
    assert!(omp_falls_back(true, &gone, &talk.engine), "it ended before its session began: it is started again");
    let next = next_after_ended(&options.command, &command_to_start(&options)).expect("the plain mode is the next way");
    assert_eq!(next.started, line("omp --mode rpc"));
    assert!(next.rpc);
    // The engine begins the handshake anew, and the person's messages that waited are still there.
    let before = talk.sent.len();
    let outs = talk.engine.fallback_to_omp_plain(next.configured.clone());
    talk.absorb(outs);
    assert!(talk.sent.len() > before, "the handshake is sent again to the program that begins now");
    // The plain program answers; the Thread opens and says once that omp cannot ask in it.
    let mut again = Again::begin(&folder, &next.started, before);
    assert_eq!(again.omp.ended, None);
    again.run(&mut talk);
    let told = talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::Hello { .. })), "the Thread is up: {told:?}");
    assert!(failure_notes(&told).is_empty(), "no failure is told: {told:?}");
    let notes = every_note(&told);
    assert_eq!(notes.iter().filter(|note| note.contains("omp ended before it answered") && note.contains("ask you questions")).count(), 1, "{notes:?}");
    assert_eq!(prompts_sent(&talk), ["list files"], "what the person wrote while it started goes to the program that is up");
}

#[test]
fn a_session_that_the_thread_goes_back_to_is_asked_for_again_by_the_plain_start() {
    let folder = work_folder("omp-rpc-ui-ends-resume");
    let kept = vec![OmpSession::new("abc12345", &folder, &[("user", "first question"), ("assistant", "first answer")])];
    let options = in_ui(&folder, Some("abc12345"));
    let started = command_to_start(&options);
    assert_eq!(started, line("omp --mode rpc-ui --resume abc12345"));
    let mut talk = Talk::new(in_ui(&folder, Some("abc12345")));
    talk.ev(Ev::Start);
    assert!(omp_falls_back(true, &Ev::Gone(Some(1)), &talk.engine));
    let next = next_after_ended(&options.command, &started).expect("the plain mode is the next way");
    assert_eq!(next.configured, line("omp --mode rpc"));
    assert_eq!(next.started, line("omp --mode rpc --resume abc12345"));
    let before = talk.sent.len();
    let outs = talk.engine.fallback_to_omp_plain(next.configured.clone());
    talk.absorb(outs);
    let mut again = Again { bridge: OmpRpcBridge::for_command(&next.started), omp: FakeOmp::start(&folder, kept, &next.started), fed: before };
    assert_eq!(again.omp.ended, None, "omp has the session that the plain start was told to go back to");
    again.run(&mut talk);
    let told = talk.heard();
    // The Thread is up in the session that was asked for, with the two rows that it held, as it is for the first start.
    assert!(told.iter().any(|event| matches!(event, chat::Event::Hello { ready: true, session, .. } if session.as_deref() == Some("abc12345"))), "{told:?}");
    assert!(told.iter().any(|event| matches!(event, chat::Event::Resumed { loaded: true, told: 2 })), "{told:?}");
    assert!(failure_notes(&told).is_empty(), "{told:?}");
}

#[test]
fn the_plain_start_that_ends_too_is_replaced_by_omp_acp_once_and_then_nothing_is_left() {
    let folder = work_folder("omp-rpc-ui-ends-twice");
    let options = in_ui(&folder, None);
    let mut talk = Talk::new(in_ui(&folder, None));
    talk.ev(Ev::Start);
    let gone = Ev::Gone(Some(1));
    let first = next_after_ended(&options.command, &command_to_start(&options)).unwrap();
    assert!(omp_falls_back(true, &gone, &talk.engine));
    let outs = talk.engine.fallback_to_omp_plain(first.configured.clone());
    talk.absorb(outs);
    // The plain start ends before it answers too: the engine is before its session again, so it is replaced, and this time by `omp acp`.
    assert!(omp_falls_back(true, &gone, &talk.engine), "the plain start ended before its session too");
    let second = next_after_ended(&first.configured, &first.started).unwrap();
    assert_eq!((second.configured.clone(), second.rpc), (line("omp acp"), false));
    let outs = talk.engine.fallback_to_omp_acp(second.configured.clone());
    talk.absorb(outs);
    // `omp acp` is not omp's own protocol: the run no longer asks (`omp_rpc` is false), and no line is left to take.
    assert!(!omp_falls_back(false, &gone, &talk.engine));
    assert_eq!(next_after_ended(&second.configured, &second.started), None);
    // What the Thread says is the last step's words, once: the note of the plain start was never shown (the Thread was not up).
    let notes = every_note(&talk.heard());
    assert!(notes.iter().all(|note| !note.contains("ask you questions")), "{notes:?}");
}
