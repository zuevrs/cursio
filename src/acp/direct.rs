//! What `cursio acp` does about the adapter of an agent that goes through an npm package, before the agent starts and until it has answered
//! `initialize` once (fix105, `w2`). The files and the rules are `crate::adapters`; this is only the part that talks to the Thread.

use crate::adapters::{self, InUse, Ready, Where};
use crate::chat;

/// What a start found out about its adapter.
pub(super) struct Prepared {
    /// The folder the agent starts from, until it has answered `initialize` once.
    pub(super) in_use: Option<InUse>,
    /// A line for the Thread where a direct start was not possible and has not been said before: told after the agent is up, when a quiet
    /// note is kept (`ChatLog` drops the notes that were told before).
    pub(super) say: Option<String>,
    /// Whether the agent is started through `npx` as it was given, which fetches it when it is not on the computer yet: the Thread's wait for
    /// the first answer says so (`Engine::starts_by_npx`). An adapter that Cursio put on the computer itself is never started so.
    pub(super) by_npx: bool,
    /// Set where the adapter could not be put on the computer for a cause that `npx` would meet again: the start ends here (`stopped_events`) and nothing is started.
    pub(super) stopped: Option<adapters::Stopped>,
    /// The agent's own program, where the line runs it through an adapter and the program is not on this computer (`adapters::missing_program`): the start ends here as one whose program
    /// is not there ends (exit code 127), and nothing is fetched and nothing is started.
    pub(super) missing: Option<&'static str>,
}

/// Makes the adapter of `command` ready. The first time it is installed, and the Thread is told the seconds that go by (`tell`, once for
/// each second), so that its line says `Getting Codex ready (first time only)` with a number that moves. What is not an adapter from a
/// package costs nothing. The way the adapter starts is told to the clock of the switch.
pub(super) fn prepare(command: &[String], tell: impl FnMut(chat::Event)) -> Prepared {
    prepare_in(&Where::here(), command, tell)
}

/// `prepare` for the computer that `w` describes, so that a test gives a computer of its own (a stand-in `npm`, a folder for the adapters) and reads what the window is told.
/// A second window, a second connection and a restart of the session server are all the same to it: a new start over the folders that the first left, which is all a start knows of its computer.
pub(super) fn prepare_in(w: &Where, command: &[String], mut tell: impl FnMut(chat::Event)) -> Prepared {
    // An agent that is not on this computer is not made to be: its adapter is not put on the computer, the package that brings a copy of the program is not fetched, and nothing runs
    // against the vendor's servers. The Thread ends as any whose program is not there does (`Prepared::missing`).
    if let Some(program) = adapters::missing_program(w, command) {
        return Prepared { in_use: None, say: None, by_npx: false, stopped: None, missing: Some(program) };
    }
    // What is about to be fetched is known before the fetch begins (afterwards the folder is there) and said when the wait is long enough to be seen, so that the card of the Thread can say
    // how big it is and offer Stop (`chat_ui::start_card`) and a start that takes two seconds shows no card.
    let mut plan = adapters::fetch_plan(w, command);
    let mut last = None::<u32>;
    let ready = adapters::make_ready_in(w, command, &mut |adapter, waited| {
        let secs = waited.as_secs().min(u32::MAX as u64) as u32;
        if last != Some(secs) {
            last = Some(secs);
            if secs >= adapters::COUNT_FROM
                && let Some(plan) = plan.take()
            {
                tell(chat::Event::Fetching { mb: plan.mb, whole: plan.whole });
            }
            tell(chat::Event::Preparing { who: adapter.display.to_string(), secs });
        }
    });
    if let (Some(pane), Some(how)) = (crate::control::current_pane(), ready.how()) {
        crate::switch_timeline::note_how(pane, how);
    }
    let none = Prepared { in_use: None, say: None, by_npx: false, stopped: None, missing: None };
    match ready {
        Ready::Direct(in_use) => Prepared { in_use: Some(in_use), ..none },
        Ready::Npx { why: Some(why) } => {
            let said = adapters::adapter_for(command).is_some_and(|(adapter, _)| adapters::said_once(w, &adapter, &why));
            Prepared { say: said.then_some(why), by_npx: true, ..none }
        }
        Ready::Npx { why: None } => Prepared { by_npx: true, ..none },
        Ready::Own => none,
        Ready::Stopped(stopped) => Prepared { stopped: Some(stopped), ..none },
    }
}

/// What `cursio acp` tells the window when the adapter of its agent could not be put on this computer for a cause that `npx` would meet again (`Ready::Stopped`), in the shape of
/// any start that ends before the agent is up (`cli::spawn_failure_events`): who the Thread is with, the failure in a note of its own (`adapters::not_put_in_place_note`: the window
/// says the reason in its own words and its own language), what npm printed as the quiet note under it, which the band keeps behind `Details`, and the end. The exit code is 1,
/// and the technical line is for the pane's own screen and for `agent start`.
pub(crate) fn stopped_events(options: &super::Options, stopped: &adapters::Stopped) -> (i32, String, [chat::Event; 4]) {
    let technical = format!("cursio: acp: {}", stopped.failed.words);
    let printed = if stopped.failed.printed.is_empty() { stopped.failed.words.clone() } else { stopped.failed.printed.join("\n") };
    let events = [
        super::cli::failed_hello(options),
        chat::Event::Note { text: adapters::not_put_in_place_note(stopped.reason), bad: true },
        chat::Event::Note { text: printed, bad: false },
        chat::Event::Over,
    ];
    (1, technical, events)
}

/// The adapter answered `initialize` from the folder it was started from: a newer folder that was on trial is the one that starts from now,
/// and a look for a still newer one is made in the background (at most once a day).
pub(super) fn proved(in_use: &InUse) {
    adapters::proved(&Where::here(), &in_use.adapter, &in_use.folder);
    adapters::look_in_background(in_use.adapter.clone());
}

/// The adapter ended before it answered: the folder is not used again, and the line that was given runs for this Thread.
pub(super) fn distrust(in_use: &InUse) {
    adapters::distrust(&Where::here(), &in_use.adapter, &in_use.folder);
}
