//! What the tests of the words of a start share: a program of this computer that is really run, and what a Thread is told of it by a start. No agent is run: the programs are
//! what Windows has (`cmd`, a script), and the words they print are put in files by the test, so that they do not depend on the language of the computer.

#[cfg(windows)]
use super::*;
#[cfg(windows)]
use std::sync::Arc;

/// What a start hears of a program that was run, until it is gone.
#[cfg(windows)]
pub(super) fn heard_of(command: &[&str]) -> Vec<Ev> {
    let command: Vec<String> = command.iter().map(|word| word.to_string()).collect();
    let (tx, rx) = mpsc::channel::<Ev>();
    let backlog = Arc::new(cli::Backlog::new(cli::MOST_QUEUED));
    let Ok(agent) = cli::start_agent(&command, &std::env::temp_dir(), &tx, &backlog) else {
        panic!("a program of this computer was not run");
    };
    let mut heard = Vec::new();
    while let Ok(ev) = rx.recv_timeout(crate::testkit::slack_for(Duration::from_secs(20))) {
        let gone = matches!(ev, Ev::Gone(_));
        heard.push(ev);
        if gone {
            break;
        }
    }
    drop(agent);
    heard
}

/// The Thread of an agent that is told what a start heard, after its own start.
#[cfg(windows)]
pub(super) fn told_by(heard: Vec<Ev>) -> Talk {
    let mut talk = Talk::new(Options { command: vec!["agentprog".into(), "acp".into()], name: Some("Agent".into()), ..chatty() });
    talk.ev(Ev::Start);
    for ev in heard {
        talk.ev(ev);
    }
    talk
}

/// The red words of a Thread, in the order they came.
#[cfg(windows)]
pub(super) fn red_words(talk: &Talk) -> Vec<String> {
    talk.chat.iter().filter_map(|event| if let chat::Event::Note { text, bad: true } = event { Some(text.clone()) } else { None }).collect()
}
