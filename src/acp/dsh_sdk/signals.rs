//! What the program says to the agent in the name of someone else, and what the Thread says of it.
//!
//! dsh puts a message into the agent's inbox when a helper that ran in the background settles (`source.kind` `subagent-settled`: the helper's session in `senderSessionId`, and a first line that says how it ended), when a
//! background job ends (`tool-jobs`: `summary` is the line that the program wrote of the job) and when one agent sends a message to another (`agent-message`: the sender in `senderSessionId`). The agent answers each of
//! them with a turn of its own, so without a word the Thread shows an agent that begins to talk again, and a card that ended, with nothing to say what woke the turn: dsh's own window says it above such a turn. The message
//! comes as a `user/message` whose source is not the person's, which is where it is read (`events::Tracker::hear`); the queue's own bookkeeping of it (`agent/inbox/spliced`) says nothing more.
//!
//! The shapes are the ones that the program's own packages build for these three (the settlement notice of its subagent package, the completion notice of its jobs package and the message of one agent to another) and the
//! shape that its logs keep a message in (`content`, `source`, `role`, `id`). A real run of a helper that settles has not been seen on this wire, so a message of another shape, or of another kind of source, is left alone.

use super::*;

/// The kinds of source that the program gives a message that it puts in for someone else.
const SETTLED: &str = "subagent-settled";
const JOB: &str = "tool-jobs";
const MESSAGE: &str = "agent-message";

/// The most characters of the line that the note of a job holds.
const MOST_SUMMARY: usize = 160;

/// How a helper that settled ended, as the first line of its notice says it. The program words that line from how the helper's last turn ended: it finished, it was stopped, it ran out of room, it declined the
/// task, it failed, or it ended some other way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Ending {
    Finished,
    Stopped,
    /// It ran out of room, declined the task or failed: its work is not done.
    Unfinished,
    /// The line says none of these.
    Other,
}

/// A message that the program put in for someone else, and who it is from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Signal {
    /// A helper settled: its session, and how it ended.
    Settled { child: String, ending: Ending },
    /// A background job ended: the line that the program wrote of it, where it wrote one.
    Job { summary: Option<String> },
    /// A helper sent its parent a message: the helper's session.
    Message { from: String },
}

impl Signal {
    /// The session of the helper that the signal is from, where it is from one.
    pub(super) fn helper(&self) -> Option<&str> {
        match self {
            Signal::Settled { child, .. } | Signal::Message { from: child } => Some(child),
            Signal::Job { .. } => None,
        }
    }
}

/// The signal that a message puts to the agent, read from the data of its `user/message` (the message itself, or the message under `message`). A message of the person's, a context that the program put in and a source
/// that is not one of these three is none, and so is one that names no sender where it has to.
pub(super) fn of(data: &Value) -> Option<Signal> {
    let source = data.get("source").or_else(|| data.pointer("/message/source"))?;
    let sender = || text(source, "senderSessionId").map(str::trim).filter(|id| !id.is_empty()).map(str::to_string);
    match text(source, "kind")? {
        SETTLED => {
            let child = sender()?;
            let ending = ending_of(&super::events::said_by_person(data).unwrap_or_default(), &child);
            Some(Signal::Settled { child, ending })
        }
        JOB => Some(Signal::Job { summary: text(source, "summary").and_then(|summary| summary.lines().map(str::trim).find(|line| !line.is_empty())).map(|line| cut(line, MOST_SUMMARY)) }),
        MESSAGE => Some(Signal::Message { from: sender()? }),
        _ => None,
    }
}

/// How the first line of a settlement notice says that the helper `child` ended. The program names the helper by its session id in that line, and an id is no word of how it ended, so it is taken out first.
fn ending_of(opening: &str, child: &str) -> Ending {
    let line = opening.replace(child, " ").to_lowercase();
    let says = |words: &[&str]| words.iter().any(|word| line.contains(word));
    if says(&["was stopped"]) {
        Ending::Stopped
    } else if says(&["ran out of room", "declined", "failed", "ended abnormally"]) {
        Ending::Unfinished
    } else if says(&["finished"]) {
        Ending::Finished
    } else {
        Ending::Other
    }
}

/// The note that the Thread shows of a signal, with the helper's name where it is known: what the agent was told, in the person's words.
pub(super) fn words(signal: &Signal, name: Option<&str>) -> String {
    match (signal, name) {
        (Signal::Settled { ending: Ending::Finished, .. }, Some(name)) => tr_f!("Subagent {name} finished", name = name),
        (Signal::Settled { ending: Ending::Finished, .. }, None) => tr!("A subagent finished").to_string(),
        (Signal::Settled { ending: Ending::Stopped, .. }, Some(name)) => tr_f!("Subagent {name} was stopped", name = name),
        (Signal::Settled { ending: Ending::Stopped, .. }, None) => tr!("A subagent was stopped").to_string(),
        (Signal::Settled { ending: Ending::Unfinished, .. }, Some(name)) => tr_f!("Subagent {name} did not finish", name = name),
        (Signal::Settled { ending: Ending::Unfinished, .. }, None) => tr!("A subagent did not finish").to_string(),
        (Signal::Settled { ending: Ending::Other, .. }, Some(name)) => tr_f!("Subagent {name} reported back", name = name),
        (Signal::Settled { ending: Ending::Other, .. }, None) => tr!("A subagent reported back").to_string(),
        (Signal::Job { summary: Some(summary) }, _) => tr_f!("Background job finished: {summary}", summary = summary),
        (Signal::Job { summary: None }, _) => tr!("A background job finished").to_string(),
        (Signal::Message { .. }, Some(name)) => tr_f!("Subagent {name} sent the agent a message", name = name),
        (Signal::Message { .. }, None) => tr!("A subagent sent the agent a message").to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A `user/message` of the program's, in the shape that its logs keep a message in: the content, the source, the role and the id on the data itself.
    fn put_in(source: Value, first_line: &str) -> Value {
        json!({"id": "m9", "role": "user", "content": [{"type": "text", "text": first_line}], "source": source})
    }

    #[test]
    fn a_settlement_notice_names_the_helper_and_says_how_it_ended_by_the_words_of_its_first_line() {
        let ends = [
            ("Background subagent h1 finished and will do no further work unless you send it more.", Ending::Finished),
            ("Background subagent h1 finished. It cannot receive follow-up messages.", Ending::Finished),
            ("Background subagent h1 was stopped before it finished.", Ending::Stopped),
            ("Background subagent h1 ran out of room before it finished.", Ending::Unfinished),
            ("Background subagent h1 declined the task.", Ending::Unfinished),
            ("Background subagent h1 failed before it finished.", Ending::Unfinished),
            ("Background subagent h1 ended abnormally (something new) before it finished.", Ending::Unfinished),
            ("Something that a newer program says of h1.", Ending::Other),
            ("", Ending::Other),
        ];
        for (line, ending) in ends {
            let data = put_in(json!({"kind": "subagent-settled", "form": "notice", "summary": line, "senderSessionId": "h1"}), line);
            assert_eq!(of(&data), Some(Signal::Settled { child: "h1".into(), ending }), "{line:?}");
        }
    }

    #[test]
    fn the_id_of_the_helper_is_no_word_of_how_it_ended() {
        // A session id that happens to hold the words of an ending is the helper's name for the program and no more.
        let id = "stopped-or-failed-1";
        let line = format!("Background subagent {id} finished. It cannot receive follow-up messages.");
        let data = put_in(json!({"kind": "subagent-settled", "form": "notice", "senderSessionId": id}), &line);
        assert_eq!(of(&data), Some(Signal::Settled { child: id.into(), ending: Ending::Finished }));
    }

    #[test]
    fn a_job_says_the_one_line_that_the_program_wrote_of_it_cut_short_and_a_message_says_who_sent_it() {
        let long = "x".repeat(400);
        let data = put_in(json!({"kind": "tool-jobs", "form": "notice", "summary": format!("\n  bash sleep 30 exited 0\nsecond line {long}")}), "background job j1 finished");
        assert_eq!(of(&data), Some(Signal::Job { summary: Some("bash sleep 30 exited 0".into()) }));
        let data = put_in(json!({"kind": "tool-jobs", "form": "notice", "summary": long}), "background job j1 finished");
        let Some(Signal::Job { summary: Some(line) }) = of(&data) else { panic!("a job with a long line is a signal") };
        assert_eq!(line.chars().count(), MOST_SUMMARY, "the line is cut to what the note holds, with the mark of the cut");
        assert!(line.ends_with('\u{2026}'), "{line}");
        assert_eq!(of(&put_in(json!({"kind": "tool-jobs", "form": "notice"}), "x")), Some(Signal::Job { summary: None }));
        let data = put_in(json!({"kind": "agent-message", "form": "relay", "senderSessionId": "h2"}), "Agent h2 sent a message: ");
        assert_eq!(of(&data), Some(Signal::Message { from: "h2".into() }));
    }

    #[test]
    fn the_message_is_read_where_it_stands_on_the_data_or_under_message_and_nothing_else_is_a_signal() {
        let source = json!({"kind": "subagent-settled", "form": "notice", "senderSessionId": "h1"});
        let nested = json!({"id": "m9", "message": {"role": "user", "content": "Background subagent h1 finished.", "source": source}});
        assert_eq!(of(&nested), Some(Signal::Settled { child: "h1".into(), ending: Ending::Finished }));
        for data in [
            put_in(json!({"kind": "user"}), "go"),
            put_in(json!({"kind": "plugin", "plugin": "x", "form": "context"}), "context"),
            put_in(json!({"kind": "schedule"}), "a reminder"),
            put_in(json!({"kind": "team-message"}), "team"),
            // A notice that names no helper, and a message that names no sender, are not told: there is nothing to say whose they are.
            put_in(json!({"kind": "subagent-settled", "form": "notice"}), "Background subagent h1 finished."),
            put_in(json!({"kind": "subagent-settled", "senderSessionId": "  "}), "Background subagent h1 finished."),
            put_in(json!({"kind": "agent-message", "form": "relay"}), "hi"),
            put_in(json!({"form": "notice"}), "no kind"),
            put_in(json!(null), "no source"),
            json!({"id": "m9"}),
            json!(null),
            json!("text"),
        ] {
            assert_eq!(of(&data), None, "{data}");
        }
    }

    #[test]
    fn every_signal_has_its_words_with_the_name_of_the_helper_or_without_it() {
        let settled = |ending| Signal::Settled { child: "h1".into(), ending };
        let said = |signal: &Signal, name: Option<&str>| words(signal, name);
        assert_eq!(said(&settled(Ending::Finished), Some("scout")), "Subagent scout finished");
        assert_eq!(said(&settled(Ending::Finished), None), "A subagent finished");
        assert_eq!(said(&settled(Ending::Stopped), Some("scout")), "Subagent scout was stopped");
        assert_eq!(said(&settled(Ending::Stopped), None), "A subagent was stopped");
        assert_eq!(said(&settled(Ending::Unfinished), Some("scout")), "Subagent scout did not finish");
        assert_eq!(said(&settled(Ending::Unfinished), None), "A subagent did not finish");
        assert_eq!(said(&settled(Ending::Other), Some("scout")), "Subagent scout reported back");
        assert_eq!(said(&settled(Ending::Other), None), "A subagent reported back");
        let job = Signal::Job { summary: Some("bash sleep 30 exited 0".into()) };
        assert_eq!(said(&job, None), "Background job finished: bash sleep 30 exited 0");
        assert_eq!(said(&job, Some("a name that a job does not use")), "Background job finished: bash sleep 30 exited 0");
        assert_eq!(said(&Signal::Job { summary: None }, None), "A background job finished");
        let sent = Signal::Message { from: "h2".into() };
        assert_eq!(said(&sent, Some("scout")), "Subagent scout sent the agent a message");
        assert_eq!(said(&sent, None), "A subagent sent the agent a message");
        assert_eq!(sent.helper(), Some("h2"));
        assert_eq!(job.helper(), None);
    }
}
