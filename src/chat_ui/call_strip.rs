//! The strip of a spoken conversation, over the Thread's field.
//!
//! The conversation is the window's (`shell/call.rs`; the engine is `voice::turns`) and a Thread is only shown what it says of itself (`ChatView::set_call`), as it is shown a dictation
//! (`dictation_bar.rs`): one card of the foot's family (`foot_card.rs`), docked in the flow over the field where the Thread has a list to give it room, and hung from the field's top edge where
//! the field stands in the middle (an empty Thread), in the place of the row of the folder and the model, which is not drawn while the strip is up. It is one row at rest, as Cursor's voice tray is: the
//! wave of the microphone, the stage the conversation is at, `Voice chat` and how long it has gone, and four pictures (the microphone, the gear, the transcript and the end; the pause is a row of the
//! gear, and the screen stands beside the microphone only where a window can be shown). Nothing is said under the head that a person has no need of: what did not go, why the conversation stands still,
//! what waits on the screen and the words that are heard or about to go are, and no explanation of what a stage is for. What was said and answered stands in the transcript (`lines.rs`), which the
//! picture of lines opens and shuts, and is read from the Thread's own rows. It stands in the Thread it is tied to and in no other, so that the Thread that is spoken to is always the one in front
//! of the person.
//!
//! Nothing here decides anything: a press asks the window (`ChatEvent::Call`), which asks the conversation. What the strip is made of is a plain value (`plan`) that a test reads.

#[cfg(target_os = "macos")]
mod direct;

use super::dictation_bar::{self, latest};
use super::foot_card::{FootCard, Sign, Way, letters_in};
use super::thread_card;
use super::*;
use crate::call_panel::{self, CallChoice, CallPanelEvent, Model, What};
use crate::chat::spoken_rows::Exchange;
use crate::os_words::by_system;
use crate::voice::call::{self, Main};
use crate::voice::turns::{CutIn, Fix, Lack, Mode, Notice, Pause, Phase, Place as Where, Snapshot};

/// How many bars the chart of the microphone has before the stage: as wide at the first word as at the last, so that nothing beside it moves.
const BARS: usize = 10;
/// The most letters of a Thread's name that the line of whom the call is with holds before it is cut.
const NAME_MOST: usize = 28;
/// How much of the window's height the words under the head may take, as a share of it: the explanation of a first call is the longest of them, and in a low window or at a large size of text it
/// is scrolled behind the head and its ways instead of running past the top of the window.
const SAID_SHARE: f32 = 0.30;
/// The least height that those words are given, whatever the window.
const SAID_LEAST: f32 = 96.0;

/// One thing a person can press on the strip.
#[derive(Debug, PartialEq)]
pub(super) struct Pressing {
    /// The name a script presses it by.
    pub(super) probe: &'static str,
    pub(super) label: &'static str,
    /// What the window is asked, or none for the button that talks, which is held (`Way::held`).
    pub(super) event: Option<CallPanelEvent>,
    pub(super) main: bool,
    pub(super) danger: bool,
}

/// What the strip is made of, before any of it is drawn.
#[derive(Debug, PartialEq)]
pub(super) struct Plan {
    pub(super) sign: Sign,
    /// The sentence of the head: the stage the conversation is at.
    pub(super) title: String,
    /// The quiet line after it: what the conversation is (`Voice chat`), the computer where that is not this Mac, and how long it has gone. A head that says what went wrong has none: its words and its
    /// ways have the room, and the agent is named in the field beside it.
    pub(super) note: String,
    /// The line under the head: what is heard, what is read, what did not go, or what to do now. Empty for a call that is ready and is talked to by a held key or button: one row.
    pub(super) said: String,
    /// The line under the head is a warning (the words of `warn`).
    pub(super) warn: bool,
    pub(super) ways: Vec<Pressing>,
    /// The microphone's last levels, for the chart, and whether it is open.
    pub(super) levels: Vec<f32>,
    pub(super) live: bool,
    /// The message that the person puts together is shown in a field under the head (`call_field.rs`).
    pub(super) field: bool,
}

/// The Thread a conversation is held in, as the head says it: its name (cut where it is long), and the computer where that is not this Mac. A Thread that is an assistant's has no name of its
/// own beside the assistant's, which the head gives as the agent, so this is the computer alone, or nothing on this Mac.
fn place_of(model: &Model) -> String {
    let thread = crate::graphemes::head(&model.thread, NAME_MOST);
    let thread = if thread.len() < model.thread.len() { format!("{}\u{2026}", thread.trim_end()) } else { thread.to_string() };
    match (thread.is_empty(), model.computer.is_empty()) {
        (_, true) => thread,
        (true, false) => model.computer.clone(),
        (false, false) => format!("{thread} \u{b7} {}", model.computer),
    }
}

/// How long a conversation has gone, as a clock: minutes and seconds, with the hours where there are any.
fn clock(elapsed: std::time::Duration) -> String {
    let secs = elapsed.as_secs();
    if secs >= 3600 { format!("{}:{:02}:{:02}", secs / 3600, secs / 60 % 60, secs % 60) } else { format!("{}:{:02}", secs / 60, secs % 60) }
}

/// What the head says after the stage of a conversation that goes: what it is, the computer where that is not this Mac (the voice goes to an agent that runs there), and how long it has gone.
/// The agent and the Thread are not said: the Thread that is spoken to is the one in front, and its field names the agent.
fn head_note(model: &Model) -> String {
    // words-allow: the owner's own words for the head of a call, from his example of Cursor's voice tray (`Voice chat`), where the glossary's word for a conversation is Thread
    let mut parts = vec![tr!("Voice chat").to_string()];
    if !model.computer.is_empty() {
        parts.push(model.computer.clone());
    }
    parts.extend(model.elapsed.map(clock));
    parts.join(" \u{b7} ")
}

/// How much room the line under the head has for words: two lines of the card's width, less the room that the line keeps at its left (where the words of the head begin) and at its right.
fn said_room(width: f32) -> f32 {
    let line = width - 2.0 * thread_card::SIDE - thread_card::SIGN - thread_card::GAP;
    2.0 * line.max(0.0)
}

/// The words of the person's turn, from their newest end: the line is two lines long at most and a person who talks wants to see what was said last.
fn heard(words: &str, width: f32) -> String {
    latest(words, said_room(width))
}

/// The words that are read aloud, from their start: the voice begins there.
fn read(words: &str, width: f32) -> String {
    cut(words, said_room(width))
}

/// The start of `words` that has room in `room` points, with an ellipsis where the rest is left out.
fn cut(words: &str, room: f32) -> String {
    let most = letters_in(room).max(2);
    let whole = words.trim();
    if whole.chars().count() <= most {
        return whole.to_string();
    }
    format!("{}\u{2026}", crate::graphemes::head(whole, most - 1).trim_end())
}

/// Whether the conversation may be paused by the person now: not where it stands still already or is over, and not where nothing but the held key is going on (a push to talk that is idle
/// or listens is let go of by letting go of the key). The pause is a row of the gear (`call_gear::plan`) and has no picture of its own in the strip.
pub(super) fn pausable(snapshot: &Snapshot) -> bool {
    match snapshot.phase {
        Phase::Paused(_) | Phase::Ended(_) | Phase::Editing => false,
        Phase::Speaking | Phase::Sending | Phase::Waiting | Phase::Pending => true,
        Phase::Idle | Phase::Listening | Phase::Finalizing => snapshot.mode == Mode::HandsFree,
    }
}

/// The notice of a talk that did not work, while the conversation is ready for the next one and holds no words that did not go. It is the head of the strip in place of the stage word, so that
/// the stage and what happened never disagree (`Hold to talk` over `Speech not recognized`); the way that talks again says that it tries again, and what the microphone gave, where it gave nothing, comes with
/// the way to look at it.
fn talk_trouble(snapshot: &Snapshot) -> Option<&Notice> {
    match (&snapshot.notice, snapshot.phase) {
        (
            Some(notice @ (Notice::NoSound | Notice::Faint | Notice::HeardNothing | Notice::Silence | Notice::TooShort | Notice::DidNotFinish | Notice::Failed(_))),
            Phase::Idle,
        ) if snapshot.kept.is_none() && !snapshot.ask_waits => Some(notice),
        _ => None,
    }
}

/// What the head says of a talk that did not work, and the line under it where there is more to say than the head can: a failure says what failed.
fn trouble_words(notice: &Notice, agent: &str) -> (String, String) {
    match notice {
        Notice::Failed(why) if !why.trim().is_empty() => (tr!("Listening failed").to_string(), why.trim().to_string()),
        other => (call_panel::notice_words(other, agent), String::new()),
    }
}

/// The ways on while a conversation goes: what the stage asks for, the one that goes on, and the end last.
fn ways_of(snapshot: &Snapshot) -> Vec<Pressing> {
    let ended = matches!(snapshot.phase, Phase::Ended(_));
    let editing = snapshot.phase == Phase::Editing;
    let way = |probe: &'static str, label: &'static str, event: CallPanelEvent| Pressing { probe, label, event: Some(event), main: false, danger: false };
    let mut ways = Vec::new();
    // Words that did not go wait for the person, and what to do with them comes before the rest: what the engine says may be done with them, and nothing it did not say (the strip decides
    // nothing). Where the agent is at work the words may wait behind its turn or go into it, each only where the session of the Thread said it takes them there.
    if snapshot.kept.is_some() {
        let kept = snapshot.kept_ways;
        ways.push(way("call-discard", tr!("Discard"), CallPanelEvent::Discard));
        if kept.resend {
            ways.push(way("call-resend", tr!("Send again"), CallPanelEvent::Resend));
        }
        if kept.queue {
            ways.push(way("call-queue", tr!("Queue"), CallPanelEvent::Queue));
        }
        if kept.steer {
            ways.push(way("call-steer", tr!("Steer"), CallPanelEvent::Steer));
        }
    }
    // A message that is put together is the person's to throw away.
    if editing {
        ways.push(way("call-discard", tr!("Discard"), CallPanelEvent::Discard));
    }
    // What is said, what waits to go and what did not go can be taken in hand and written over before anything is sent (`Phase::Editing`): the engine says where (`Snapshot::can_edit`), and the
    // strip offers nothing it did not say.
    if snapshot.can_edit() {
        ways.push(way("call-edit", tr!("Edit"), CallPanelEvent::Edit));
    }
    if call::can_stop_task(snapshot) {
        ways.push(way("call-stop-task", tr!("Stop task"), CallPanelEvent::StopTask));
    }
    // A conversation that may not listen offers the way to where it is allowed, beside the one that tries again.
    if snapshot.phase == Phase::Paused(Pause::Permission) {
        ways.push(way("call-open-access", by_system(|| tr!("Allow in System Settings"), || tr!("Allow in Settings")), CallPanelEvent::OpenAccess));
    }
    // One whose input went offers the way to where an input is chosen, beside the one that goes on: the system's own Sound settings, as the gear and the Settings of Dictation open them. Nothing is chosen
    // or begun by it, and the call is gone on with by the person's own press afterwards (`Main::Resume`).
    if snapshot.phase == Phase::Paused(Pause::Device) {
        ways.push(way("call-choose-input", tr!("Open sound settings"), CallPanelEvent::Choose(CallChoice::SoundSettings)));
    }
    let main = call::main_of(snapshot);
    // After a talk that did not work the way that talks again says that it tries again, and where the microphone gave nothing there stands beside it the way to look at it.
    let trouble = talk_trouble(snapshot).filter(|_| matches!(main, Main::HoldToTalk | Main::Listen));
    if matches!(trouble, Some(Notice::NoSound | Notice::Faint)) {
        // Where the microphone gave nothing the leave is not what is wrong (a talk that got sound is the other notice): the input is, and the system's Sound settings are where it is chosen.
        ways.push(way("call-check-mic", tr!("Check mic"), CallPanelEvent::Choose(CallChoice::SoundSettings)));
    }
    let words = if trouble.is_some() { tr!("Try again") } else { call_panel::main_words(main, snapshot.mode) };
    // While a message is put together the way that goes on is the one that sends it: the microphone is a quiet way beside it.
    let goes_on = |event: Option<CallPanelEvent>| Pressing { probe: "call-main", label: words, event, main: !editing, danger: false };
    match main {
        // The button that talks is held and not pressed: it asks nothing of its own (`Way::held`).
        Main::HoldToTalk => ways.push(goes_on(None)),
        Main::Listen => ways.push(goes_on(Some(CallPanelEvent::Listen))),
        Main::StopListening => ways.push(goes_on(Some(CallPanelEvent::StopListening))),
        Main::CancelPhrase => ways.push(goes_on(Some(CallPanelEvent::CancelPhrase))),
        Main::StopSpeaking => ways.push(goes_on(Some(CallPanelEvent::StopSpeaking))),
        Main::Resume => ways.push(goes_on(Some(CallPanelEvent::Resume))),
        // Nothing can be asked for while the words are on their way (`Wait`), and the end of a conversation that is over is the one thing below.
        Main::Wait | Main::Close => {}
    }
    // Nothing is sent without this press (or Return in the field), and a message with no words has nothing to send.
    if editing && snapshot.message.as_deref().is_some_and(|text| !text.trim().is_empty()) {
        ways.push(Pressing { probe: "call-send", label: tr!("Send"), event: Some(CallPanelEvent::Send), main: true, danger: false });
    }
    if ended {
        ways.push(Pressing { probe: "call-end", label: tr!("Close"), event: Some(CallPanelEvent::Close), main: true, danger: false });
    } else {
        ways.push(Pressing { probe: "call-end", label: tr!("End"), event: Some(CallPanelEvent::End), main: false, danger: true });
    }
    ways
}

/// Whether a notice says why words did not go, or what befell the way that they were to be said or sent (a microphone that went or was taken, a leave to listen that was taken back): the words
/// are shown with it (`with_kept`). A short notice of anything else (nothing was heard, the sound is too faint) is shown alone, and the words are shown again when it is gone; over a conversation that
/// stands still it is not shown at all, since the reason for the pause is (`stood_it_still`).
fn tells_of_kept(notice: &Notice) -> bool {
    matches!(notice, Notice::NotSent(_) | Notice::Uncertain | Notice::Failed(_) | Notice::MicTaken | Notice::AccessAsked)
}

/// Whether a notice is what stood the conversation still, and says so in the words of the system or of the Thread: a microphone that went or a leave that was taken back, words that may or may not
/// have gone, words that a Thread which is not the call's refused. Any other notice (a talk that was not recognized, a sound that was too faint, words that waited for an agent at work) is older than
/// the pause or has nothing to do with it, and never hides it. A window that was left, a machine that slept, a pause that was asked for and a reply that was lost have no notice of their own.
fn stood_it_still(notice: &Notice, why: Pause) -> bool {
    match why {
        Pause::Device | Pause::Permission => matches!(notice, Notice::Failed(_)),
        Pause::Uncertain => matches!(notice, Notice::Uncertain | Notice::NotSent(_)),
        Pause::Target | Pause::Link => matches!(notice, Notice::NotSent(_)),
        Pause::Person | Pause::Inactive | Pause::Sleep | Pause::ReplyLost => false,
    }
}

/// A reason that the line under the head gives, with the words that did not go under it where there are any, so that what `Discard` would let go of is in sight beside the reason: words that are
/// about to be sent, put beside a turn, or kept for a microphone that is lost or a leave that is taken back are never out of sight. Of a long one the newest end shows in a line.
fn with_kept(reason: String, snapshot: &Snapshot, width: f32) -> String {
    match snapshot.kept.as_ref().filter(|kept| !kept.text.trim().is_empty()) {
        Some(kept) => format!("{reason}\n{}", latest(&kept.text, said_room(width) / 2.0)),
        None => reason,
    }
}

/// Why cutting in on a reply by speaking is not so, for a person who asked for it: exactly what holds it back. Where it is on there is nothing to say, for the wave and the microphone show that it listens.
fn why_not_cut_in(cut_in: &CutIn) -> Option<String> {
    if matches!(cut_in, CutIn::Held(_)) { call_panel::cut_in_words(cut_in) } else { None }
}

/// The line under the head of a conversation that goes, and whether it is a warning. A stage that goes on by itself (hands-free listens, the agent is at work, the words are on their way) says nothing
/// here: its stage word, its wave and its ways say it, and what each is for was told with the first call. What stands here is what a person has to know or may act on: what did not go, why the
/// conversation stands still, what waits on the screen, the words that are heard, about to go or kept, and why a message cannot go.
fn said_of(model: &Model, snapshot: &Snapshot, width: f32) -> (String, bool) {
    let agent = model.agent.as_str();
    // What did not go, why the conversation stands still, and what the agent asks on the screen are what the person has to know first. A conversation that stands still says why before any notice that
    // is not the very thing that stood it still (`stood_it_still`): a frame of it must be able to tell a window that was left from a pause that was asked for.
    if let Some(notice) = snapshot.notice.as_ref().filter(|notice| !matches!(snapshot.phase, Phase::Paused(why) if !stood_it_still(notice, why))) {
        let line = call_panel::notice_words(notice, agent);
        return if tells_of_kept(notice) { (with_kept(line, snapshot, width), true) } else { (line, true) };
    }
    // A conversation that stands still says why, and shows the words that wait beside it: a microphone that is gone or a leave that is refused is no reason to hide what was said.
    if let Phase::Paused(why) = snapshot.phase {
        return (with_kept(call_panel::pause_words(why, agent), snapshot, width), true);
    }
    let hint = || call_panel::hint_words(snapshot, agent, &model.key, model.toggles);
    if call::needs_the_screen(snapshot) && !matches!(snapshot.phase, Phase::Ended(_)) {
        return (hint(), true);
    }
    // The message is in the field: under it, the words that are being heard (they are not part of it until they are final), or why it cannot go now.
    if snapshot.phase == Phase::Editing {
        if snapshot.listening && !snapshot.words.trim().is_empty() {
            return (heard(&snapshot.words, width), false);
        }
        if let Some(why) = &snapshot.message_blocked {
            return (call_panel::blocked_words(why, agent), true);
        }
        return (String::new(), false);
    }
    if call_panel::text_is_kept(snapshot) {
        let kept = snapshot.kept.as_ref().map(|kept| kept.text.as_str()).unwrap_or_default();
        return (format!("{}: {}", tr!("Not sent"), heard(kept, width)), false);
    }
    match snapshot.phase {
        Phase::Speaking => match snapshot.saying.as_deref().filter(|said| !said.trim().is_empty()) {
            // The reply that is read is in the Thread and in the transcript, and is not said a third time here. What the voice says that is no reply (a sentence to hear it by, what a helper had to tell)
            // is, for no row of the Thread holds it. A person who asked to cut in by speaking is told exactly why it does not work, where it does not.
            Some(saying) => match (snapshot.last.as_ref().is_some_and(|last| last.voicing), why_not_cut_in(&snapshot.cut_in)) {
                (true, why) => (why.unwrap_or_default(), false),
                (false, Some(why)) => (format!("{}\n{}", read(saying, width), why), false),
                (false, None) => (read(saying, width), false),
            },
            None => (String::new(), false),
        },
        // The phrase that is about to go is shown with what the person may do with it: nothing but a press or the time lets it through.
        Phase::Pending if !snapshot.words.trim().is_empty() => (format!("{}\n{}", heard(&snapshot.words, width), hint()), false),
        Phase::Listening | Phase::Finalizing | Phase::Pending | Phase::Sending if !snapshot.words.trim().is_empty() => (heard(&snapshot.words, width), false),
        // A call that is over says that its words stay in the Thread.
        Phase::Ended(_) => (hint(), false),
        // Every other stage is told by its head, its wave and its ways.
        _ => (String::new(), false),
    }
}

/// The words that say, before a conversation, what it does with the voice and where the voice is recognized; or, where the system is still being read or lacks something, that and nothing else.
fn intro_words(model: &Model, place: Where, input: Option<&str>, language: &str, hands_free: bool, lack: Option<&Lack>) -> String {
    let agent = model.agent.as_str();
    let key = model.key.as_str();
    if place == Where::Checking {
        return tr!("Reading what this PC can hear: the microphone, and the languages that Windows can recognize.").to_string();
    }
    // Where the voice cannot be recognized there is one thing to say, and it is not buried in the rest: exactly what is missing where the system says it, and what to do.
    if place == Where::Nowhere {
        return match lack {
            Some(lack) => lack.words.clone(),
            None => tr!("Speech recognition is not available for this language right now, so a call cannot begin.").to_string(),
        };
    }
    let mut lines = vec![tr_f!("What you say becomes an ordinary message to {agent}, and its last reply is read aloud.", agent = agent)];
    lines.push(match place {
        Where::Parakeet => tr!("Parakeet transcribes your voice on this computer.").to_string(),
        Where::External(id) => tr_f!("Call audio goes to {provider} for transcription.", provider = crate::speech::providers::Provider::External(id).label()),
        Where::AppleServers => tr!("Your voice is recognized by Apple, as macOS dictation does for this language.").to_string(),
        Where::OnThisMac | Where::Nowhere | Where::Checking => tr!("Your voice is recognized on this Mac and does not leave it.").to_string(),
        // The two places that only Windows makes (`Place::OnThisPc`, `Place::Microsoft`) stand where the build has them.
        #[cfg(any(windows, test))]
        Where::OnThisPc => tr!("Your voice is recognized on this PC and does not leave it.").to_string(),
        #[cfg(any(windows, test))]
        Where::Microsoft => tr!("Your voice is sent to Microsoft's online speech service to be turned into text, as Windows dictation does. Cursio keeps no recording.").to_string(),
    });
    let mut how = Vec::new();
    if !language.is_empty() {
        how.push(tr_f!("Language: {language}", language = language));
    }
    if let Some(input) = input {
        how.push(tr_f!("Microphone: {name}", name = input));
    }
    if !how.is_empty() {
        lines.push(how.join(" \u{b7} "));
    }
    lines.push(if hands_free {
        tr!("Hands-free: it listens from the moment you press Start and after each reply, and sends after a short pause.").to_string()
    } else if key.is_empty() {
        // A PC holds no key for talking (`hotkey::holds_the_talk_key`): the button is the whole of it.
        by_system(|| tr!("You talk by holding the key or the button, and let go to send.").to_string(), || tr!("You talk by holding the button, and let go to send.").to_string())
    } else if model.toggles {
        tr_f!("You talk by pressing {key} to begin and again to send, or by holding the button and letting go to send.", key = key)
    } else {
        tr_f!("You talk by holding {key} or the button, and let go to send.", key = key)
    });
    // Where the person talks by holding, nothing is heard until the hold; hands-free listens at Start, so the words of the hold are not the words here.
    lines.push(if hands_free {
        by_system(
            || tr!("macOS asks to allow the microphone and speech recognition the first time you talk. Nothing is heard until you press Start.").to_string(),
            || tr!("Windows asks for nothing: the microphone is allowed in Settings, Privacy & security. Nothing is heard until you press Start.").to_string(),
        )
    } else {
        by_system(
            || tr!("macOS asks to allow the microphone and speech recognition the first time you talk. Nothing is heard until you hold the key or the button.").to_string(),
            || tr!("Windows asks for nothing: the microphone is allowed in Settings, Privacy & security. Nothing is heard until you hold the button.").to_string(),
        )
    });
    lines.push(tr!("Approvals stay on the screen: what you say never answers them.").to_string());
    lines.push(draft_words().to_string());
    lines.join("\n")
}

/// The sentence that says the words typed in the field are left alone by a conversation.
fn draft_words() -> &'static str {
    tr!("What you have typed in the field stays as it is.")
}

/// Where the voice is recognized, in a few words, for the row that begins a call: the sound goes there, and the words go to the Thread as a message.
fn where_words(place: Where) -> Option<&'static str> {
    match place {
        Where::OnThisMac => Some(tr!("On this Mac")),
        Where::Parakeet => Some(crate::speech::providers::Provider::Parakeet.label()),
        Where::External(id) => Some(crate::speech::providers::Provider::External(id).label()),
        Where::AppleServers => Some(tr!("Apple servers")),
        // The two places that only Windows makes (`Place::OnThisPc`, `Place::Microsoft`) stand where the build has them.
        #[cfg(any(windows, test))]
        Where::OnThisPc => Some(tr!("On this PC")),
        #[cfg(any(windows, test))]
        Where::Microsoft => Some(tr!("Microsoft online")),
        Where::Nowhere | Where::Checking => None,
    }
}

/// The row that begins a call says whom it is with and, in a few words, where the voice is recognized, in which language and how the conversation is talked to: what a person looks for before
/// they speak, and whether Start opens the microphone or waits for a hold. The rest is behind `Details`.
fn intro_note(model: &Model, place: Where, language: &str, hands_free: bool) -> String {
    let mut parts = vec![place_of(model)];
    parts.retain(|part| !part.is_empty());
    parts.extend(where_words(place).map(str::to_string));
    if !language.trim().is_empty() {
        parts.push(language.trim().to_string());
    }
    parts.push(if hands_free { tr!("Hands-free") } else { tr!("Hold to talk") }.to_string());
    parts.join(" \u{b7} ")
}

/// What the strip is made of for this conversation at this width.
pub(super) fn plan(model: &Model, width: f32) -> Plan {
    match &model.what {
        #[cfg(target_os = "macos")]
        What::Direct { call, stage, history, window, mic, scoped } => {
            use crate::codex_bridge::subscription::Stage;
            let action = direct::action(*stage, *mic, *history, *window);
            let live = *stage == Stage::Listening && !mic.applied && !mic.requested;
            let busy = matches!(action, direct::Action::Talk { .. } | direct::Action::Cancel);
            let warn = action == direct::Action::Retry;
            let mut ways = Vec::new();
            if matches!(action, direct::Action::Offer { .. } | direct::Action::Retry | direct::Action::Close) {
                ways.push(Pressing { probe: "call-not-now", label: tr!("Close"), event: Some(CallPanelEvent::Close), main: false, danger: false });
                if !scoped {
                    ways.push(Pressing { probe: "call-local", label: tr!("Talk in Thread"), event: Some(CallPanelEvent::Begin), main: false, danger: false });
                }
            }
            if action == direct::Action::Retry {
                ways.push(Pressing { probe: "call-retry", label: tr!("Try again"), event: Some(CallPanelEvent::Retry), main: true, danger: false });
            }
            if let direct::Action::Offer { history, window } = action {
                ways.push(Pressing { probe: "call-codex", label: tr!("Audio only"), event: Some(CallPanelEvent::Direct), main: true, danger: false });
                if window {
                    ways.push(Pressing { probe: "call-codex-window", label: tr!("Allow control and talk"), event: Some(CallPanelEvent::DirectWindow), main: false, danger: false });
                } else if history && !scoped {
                    ways.push(Pressing { probe: "call-codex-history", label: tr!("With history"), event: Some(CallPanelEvent::DirectWithHistory), main: false, danger: false });
                }
                if !window && !scoped {
                    ways.push(Pressing { probe: "call-codex-task", label: tr!("Talk with agent"), event: Some(CallPanelEvent::DirectTask), main: false, danger: false });
                }
            }
            if let direct::Action::Talk { muted } = action {
                let label = if muted { tr!("Unmute microphone") } else { tr!("Mute microphone") };
                ways.push(Pressing { probe: "call-direct-mic", label, event: Some(CallPanelEvent::DirectMute { call: *call, muted: !muted }), main: false, danger: false });
            }
            if busy {
                ways.push(Pressing { probe: "call-direct-end", label: tr!("End"), event: Some(CallPanelEvent::End), main: false, danger: true });
            }
            let title = match stage {
                Stage::Offer => tr!("Voice call"),
                Stage::Connecting => tr!("Connecting to Codex Voice…"),
                Stage::Listening if mic.requested != mic.applied => tr!("Updating microphone…"),
                Stage::Listening if mic.applied => tr!("Mic off"),
                Stage::Listening => tr!("Codex Voice"),
                Stage::Ended => tr!("Codex Voice ended"),
                Stage::Failed | Stage::AccountChanged | Stage::VoiceUnavailable | Stage::WindowLost | Stage::DeviceUnavailable => tr!("Codex Voice stopped"),
            };
            let said = match stage {
                Stage::Offer if *window => tr!("Codex receives audio. Allow control also lets this Thread operate the selected window and share task status."),
                Stage::Offer if *scoped => tr!("Only audio is available. Close and reopen the call when the window is ready."),
                Stage::Offer if *history => tr!("Codex receives audio. Talk with agent sends tasks to this Thread. With history also shares up to 6 messages."),
                Stage::Offer => tr!("Codex receives audio. Talk with agent also sends tasks to this Thread."),
                Stage::WindowLost => tr!("Window control ended. Choose the window again to allow control."),
                Stage::DeviceUnavailable => tr!("Check microphone access and the selected audio devices, then start a new call."),
                Stage::VoiceUnavailable => tr!("Voice unavailable. Choose Service default in Settings → Dictation and retry."),
                Stage::AccountChanged => tr!("The ChatGPT account check failed. Check the Codex account and try again."),
                Stage::Failed => tr!("Check the Codex login, plan limit and microphone. You can still talk in this Thread."),
                _ => "",
            };
            Plan { title: title.into(), note: model.elapsed.map(clock).unwrap_or_default(), said: said.into(),
                sign: if live { Sign::WaveLive } else if warn { Sign::Warn } else { Sign::Wave },
                live, warn, ways, levels: if *stage == Stage::Listening { mic.levels() } else { vec![] }, field: false }
        }
        What::Intro { place, input, language, hands_free, lack } => {
            let said = intro_words(model, *place, input.as_deref(), language, *hands_free, lack.as_ref());
            let not_now = |main: bool, label: &'static str| Pressing { probe: "call-not-now", label, event: Some(CallPanelEvent::NotNow), main, danger: false };
            // The system is being read: nothing is offered but to put the strip away, and nothing is said of where the voice goes until it is known.
            if *place == Where::Checking {
                return Plan {
                    sign: Sign::Wave,
                    title: tr_f!("Talk with {agent}", agent = model.agent),
                    note: place_of(model),
                    said,
                    warn: false,
                    ways: vec![not_now(false, tr!("Not now"))],
                    levels: Vec::new(),
                    live: false,
                    field: false,
                };
            }
            // A conversation that cannot begin offers no button that does nothing: the line says why, the thing that mends it where a button can (`Fix`, and Cursio's own settings where they mend it
            // too), trying again once it is mended, and the way to put the strip away. Asking for a yes is the one thing that trying again would not do: the yes is its own button.
            if *place == Where::Nowhere {
                let mut ways = Vec::new();
                let fix = |probe: &'static str, label: &'static str, event: CallPanelEvent| Pressing { probe, label, event: Some(event), main: false, danger: false };
                let door = |mends: Fix| match mends {
                    Fix::Words => None,
                    Fix::Microphone => Some(fix("call-open-access", by_system(|| tr!("Allow in System Settings"), || tr!("Open Windows Settings")), CallPanelEvent::OpenAccess)),
                    Fix::Sound | Fix::OnlineSwitch | Fix::Languages => Some(fix("call-open-access", by_system(|| tr!("Open System Settings"), || tr!("Open Windows Settings")), CallPanelEvent::OpenAccess)),
                    Fix::OwnSettings => Some(fix("call-open-settings", tr!("Open Cursio Settings"), CallPanelEvent::OpenOwnSettings)),
                    Fix::Consent => Some(fix("call-allow-online", tr!("Allow online"), CallPanelEvent::AllowOnline)),
                };
                if let Some(lack) = lack {
                    ways.extend(door(lack.fix));
                    if lack.own_settings_too && lack.fix != Fix::OwnSettings {
                        ways.extend(door(Fix::OwnSettings));
                    }
                }
                let again = lack.as_ref().is_some_and(|lack| lack.fix != Fix::Consent);
                if again {
                    ways.push(Pressing { probe: "call-retry", label: tr!("Try again"), event: Some(CallPanelEvent::Retry), main: true, danger: false });
                }
                ways.push(not_now(!again, tr!("Close")));
                return Plan { sign: Sign::Warn, title: tr_f!("Talk with {agent}", agent = model.agent), note: place_of(model), said, warn: true, ways, levels: Vec::new(), live: false, field: false };
            }
            Plan {
                sign: Sign::Wave,
                title: tr_f!("Talk with {agent}", agent = model.agent),
                note: intro_note(model, *place, language, *hands_free),
                said,
                warn: false,
                ways: vec![
                    Pressing { probe: "call-not-now", label: tr!("Not now"), event: Some(CallPanelEvent::NotNow), main: false, danger: false },
                    Pressing { probe: "call-begin", label: tr!("Start"), event: Some(CallPanelEvent::Begin), main: true, danger: false },
                ],
                levels: Vec::new(),
                live: false,
                field: false,
            }
        }
        What::Call { snapshot } => {
            let trouble = talk_trouble(snapshot).map(|notice| trouble_words(notice, &model.agent));
            let (said, warn) = match &trouble {
                Some((_, why)) => (why.clone(), !why.is_empty()),
                None => said_of(model, snapshot, width),
            };
            let troubled = trouble.is_some();
            Plan {
                sign: if troubled {
                    Sign::Warn
                } else if snapshot.listening && !snapshot.muted {
                    Sign::WaveLive
                } else {
                    Sign::Wave
                },
                title: match trouble {
                    Some((head, _)) => head,
                    None => call_panel::stage_word(snapshot).to_string(),
                },
                note: if troubled { String::new() } else { head_note(model) },
                said,
                warn,
                ways: ways_of(snapshot),
                levels: snapshot.levels.clone(),
                live: snapshot.listening && !snapshot.muted,
                field: snapshot.message.is_some(),
            }
        }
    }
}

/// Whether the model is a conversation whose main button is held to talk.
fn holds_to_talk(model: Option<&Model>) -> bool {
    matches!(model.map(|model| &model.what), Some(What::Call { snapshot }) if call::main_of(snapshot) == Main::HoldToTalk)
}

#[cfg(target_os = "macos")]
type DirectStamp = (u64, crate::codex_bridge::subscription::Stage, bool, bool);

#[cfg(target_os = "macos")]
fn direct_stamp(model: &Model) -> Option<DirectStamp> {
    match &model.what {
        What::Direct { call, stage, history, window, .. } => Some((*call, *stage, *history, *window)),
        _ => None,
    }
}

#[cfg(target_os = "macos")]
fn accepts_press(displayed: Option<DirectStamp>, current: Option<DirectStamp>, event: &CallPanelEvent) -> bool {
    use crate::codex_bridge::subscription::Stage;
    // End can also dismiss this call if it failed during the click.
    // Retry gets a fresh seat. Consent still needs the exact offer.
    if let CallPanelEvent::End = event
        && let Some((before, Stage::Connecting | Stage::Listening, ..)) = displayed
    {
        return current.is_some_and(|(after, ..)| before == after);
    }
    displayed == current
}

#[cfg(all(test, target_os = "macos"))]
mod direct_presses {
    use super::*;
    use crate::codex_bridge::subscription::Stage;

    #[test]
    fn end_follows_connection_but_cannot_cross_a_retry_or_change_consent() {
        let seat = (u64::MAX, Stage::Connecting, false, false);
        let live = Some((seat.0, Stage::Listening, false, false));
        assert!(accepts_press(Some(seat), live, &CallPanelEvent::End));
        assert!(accepts_press(live, Some(seat), &CallPanelEvent::End));
        assert!(accepts_press(live, Some((seat.0, Stage::Failed, false, false)), &CallPanelEvent::End));
        assert!(!accepts_press(live, None, &CallPanelEvent::End));
        assert!(!accepts_press(live, Some((1, Stage::Listening, false, false)), &CallPanelEvent::End));
        assert!(!accepts_press(live, Some(seat), &CallPanelEvent::DirectMute { call: seat.0, muted: false }));
        let offer = Some((seat.0, Stage::Offer, false, true));
        assert!(!accepts_press(offer, Some((seat.0, Stage::Offer, false, false)), &CallPanelEvent::DirectWindow));
    }
}

impl ChatView {
    /// The strip follows the conversation: it is shown while the conversation is tied to this Thread and none when it is over or is tied to another. The window pushes it to the Thread
    /// that the conversation began with and to no other (`Workspace::voice_set_bar`).
    pub fn set_call(&mut self, model: Option<Model>, cx: &mut Context<Self>) {
        if self.call == model {
            return;
        }
        // A button that was held while the conversation moved on is let go of: nothing is held for a stage that is gone.
        if !holds_to_talk(model.as_ref()) {
            self.call_held.set(false);
        }
        // The explanation of a first call is open for that call only: the next one begins as one row again.
        if !matches!(model.as_ref().map(|model| &model.what), Some(What::Intro { .. })) {
            self.call_details = false;
        }
        // The transcript is open for that call only, too: the next one begins as one row, as Cursor's tray does, and so does the strip that a call that ended leaves.
        let number = |model: Option<&Model>| match model.map(|model| &model.what) {
            Some(What::Call { snapshot }) => Some(snapshot.call.0),
            _ => None,
        };
        let call_moved = number(model.as_ref()) != number(self.call.as_ref());
        if call_moved {
            self.call_transcript = false;
        }
        let begun = |model: Option<&Model>| matches!(model.map(|model| &model.what), Some(What::Call { .. }));
        let begins = begun(model.as_ref()) && !begun(self.call.as_ref());
        let previous = self.screen_call();
        let was_talking = self.in_conversation();
        self.call = model;
        if !was_talking && self.in_conversation() {
            self.withdraw_screen_authority(cx);
        }
        if let Some(call) = previous.filter(|old| Some(*old) != self.screen_call()) {
            self.release_call_screen(call, cx);
        }
        // A conversation that begins from the field under the page of an assistant is this Thread's own: what is said in it is rows of the Thread, so the page gives way to them (`assistant_space.rs`).
        if begins {
            self.leave_space(cx);
        }
        // What is said into a conversation stands after the last row that the Thread has as it begins, and the text of the conversation begins at the first of what it said itself (`call_text_row`):
        // the rows are not enough, for the agent may tell the words of a conversation before it after this one began.
        if begins {
            self.call_from = self.terminal.read(cx).chat().map(|log| {
                let at = crate::chat::rows_end(&log.items).0;
                at.checked_sub(1).and_then(|last| log.items.id_of(last))
            });
        }
        // What the gear is drawn from, and where the text begins, go with the strip.
        if self.call.is_none() {
            self.call_gear = None;
            self.call_from = None;
        }
        // The strip is the one line that stands for the words of the conversation while it is on, so the words are left out of the rows from the moment it is up, and the line that it leaves
        // when it ends takes its place (`call_fold.rs`).
        if call_moved {
            self.words_follow_call(cx);
        }
        cx.notify();
    }

    /// The transcript of the conversation that is on, as a way of the strip beside the gear: a picture of lines. A press opens what was said and answered under the head, and a press on it again
    /// shuts it; it is lit while it is open. It is a stop of the Tab key like the words beside it, and asks nothing of the window: the strip, the field, what is typed in it and the keyboard stay as
    /// they were. The Thread is not moved by it: `Show in Thread` (`call_text_pressed`) is the way into the rows, offered while the transcript is open.
    pub(super) fn call_text_way(&self, cx: &mut Context<Self>) -> Option<Way> {
        match self.call.as_ref().map(|model| &model.what) {
            Some(What::Call { snapshot }) if !matches!(snapshot.phase, Phase::Ended(_)) => {}
            _ => return None,
        }
        let open = self.call_transcript;
        let view = cx.entity().downgrade();
        let tip = if open { tr!("Hide transcript") } else { tr!("Transcript") };
        let way = Way::icon("call-text", assets::LIST, tip, move |_: &ClickEvent, _, cx| {
            view.update(cx, |this, cx| {
                this.call_transcript = !this.call_transcript;
                cx.notify();
            })
            .ok();
        });
        Some(way.stop(self.stop_handle("call-text", cx)).lit(open))
    }

    /// Whether the transcript stands open under the head now: the person opened it, and the conversation is one that is on (the picture that opens it is not offered to one that is over).
    pub(super) fn call_transcript_open(&self) -> bool {
        self.call_transcript && matches!(self.call.as_ref().map(|model| &model.what), Some(What::Call { snapshot }) if !matches!(snapshot.phase, Phase::Ended(_)))
    }

    /// The press on `Show in Thread`: the Thread goes to where the conversation's words begin, as the line that the call leaves does (`show_call_words`). The words are behind the strip while it is
    /// up, so they come back among the rows first (`call_fold.rs`). The keyboard stays where it was: in the
    /// field, where a draft is typed, or on the way if the press was made with a key.
    pub(super) fn call_text_pressed(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        if let Some(first) = self.call_text_row(cx) {
            self.glide_to(first, cx);
        }
    }

    /// Where the rows of the conversation that is on may begin in a Thread's log: the one after the row that the Thread ended with when it began. None where no conversation is tied to the Thread,
    /// or where that row is gone: no place is guessed.
    fn call_rows_from(&self, log: &crate::chat::ChatLog) -> Option<usize> {
        match self.call_from? {
            None => Some(0),
            Some(after) => Some(log.items.place_of(after)? + 1),
        }
    }

    /// The row where the text of the conversation that is on begins: the first message that THIS conversation said, among the rows that came after the one that the Thread ended with when it began,
    /// as the line that the call leaves goes to the first message that the call handed over (`call_start`). A message that the person wrote, and what the agent did for it, are rows of the
    /// Thread and no words of the conversation, so one in which nothing has been said has none, and the press that asks for it moves nothing. The words of an earlier conversation may come
    /// late: the agent can tell them after this one began, and they then stand after the row that it began at. They belong to the conversation that said them, and words that no
    /// conversation is known to have said belong to none (`ChatLog::first_spoken_row_in`): neither kind is this one's, and neither is a place to go to. None as well where no conversation is tied to the Thread,
    /// or where the row that it began after is gone: no place is guessed.
    pub(crate) fn call_text_row(&self, cx: &App) -> Option<usize> {
        let Some(What::Call { snapshot }) = self.call.as_ref().map(|model| &model.what) else { return None };
        let log = self.terminal.read(cx).chat()?;
        log.first_spoken_row_in(snapshot.call.0, self.call_rows_from(log)?)
    }

    /// What the conversation that is on has said and been answered, read from the Thread's own rows (`ChatLog::spoken_exchanges_in`), by the same rule that the text's place is: none where nothing
    /// has been said, and none where no place can be told.
    pub(super) fn call_exchanges(&self, cx: &App) -> Vec<Exchange> {
        let Some(What::Call { snapshot }) = self.call.as_ref().map(|model| &model.what) else { return Vec::new() };
        let Some(log) = self.terminal.read(cx).chat() else { return Vec::new() };
        match self.call_rows_from(log) {
            Some(from) => log.spoken_exchanges_in(snapshot.call.0, from),
            None => Vec::new(),
        }
    }

    /// Whether the Thread is in a conversation: the wave beside the microphone is lit and ends it.
    pub(super) fn call_is_on(&self) -> bool {
        self.call.is_some()
    }

    /// Whether the strip stands where the row of the empty Thread (the folder and where it runs) stands: the strip is its one owner while it is up, as the dictation's is
    /// (`dictation_over_the_row`).
    pub(super) fn call_over_the_row(&self) -> bool {
        self.call.is_some()
    }

    /// What the Thread was last given to show of the conversation, for a test of the window that pushes it.
    #[cfg(test)]
    pub fn call(&self) -> Option<&Model> {
        self.call.as_ref()
    }

    /// What the strip is made of now, for a test.
    #[cfg(test)]
    pub(super) fn call_plan(&self) -> Option<Plan> {
        self.call.as_ref().map(|model| plan(model, self.foot_width()))
    }

    /// A way of the strip was pressed. The window is asked; where the press puts the strip away and the keyboard was in the Thread (on the button that was pressed), it goes back to the field,
    /// where typing goes on.
    pub(super) fn call_pressed(&mut self, event: CallPanelEvent, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(event, CallPanelEvent::End | CallPanelEvent::Close | CallPanelEvent::NotNow) && self.focus.contains_focused(window, cx) {
            window.focus(&self.focus, cx);
        }
        match event {
            // The keyboard goes into the field of the message once it is there (`call_field_follow`), so that typing and pasting go on from the press.
            CallPanelEvent::Edit => self.call_focus_pending = true,
            // What the field holds is told before the conversation is asked to send it.
            CallPanelEvent::Send => return self.call_field_send(window, cx),
            _ => {}
        }
        cx.emit(ChatEvent::Call(event));
    }

    /// The strip over the card while a conversation is tied to the Thread, as the card of the foot that it is (a share that is up at the same time stands in the same frame: `render`), or nothing.
    pub(super) fn call_card(&self, window: &Window, cx: &mut Context<Self>) -> Option<FootCard> {
        // The names of one frame: a strip that is gone leaves none of them.
        for name in [
            "chat-call",
            "chat-call-title",
            "chat-call-note",
            "chat-call-body",
            "chat-call-chart",
            "call-main",
            "call-settings",
            "call-end",
            "call-direct-end",
            "call-direct-mic",
            "call-codex",
            "call-codex-window",
            "call-codex-history",
            "call-codex-task",
            "call-local",
            "call-screen",
            "chat-call-lines",
            "chat-call-empty",
            "chat-call-you",
            "chat-call-reply",
            "chat-call-voicing",
            "call-stop-task",
            "call-text",
            "call-text-show",
            "call-queue",
            "call-steer",
            "call-resend",
            "call-discard",
            "call-open-access",
            "call-open-settings",
            "call-allow-online",
            "call-retry",
            "call-begin",
            "call-details",
            "call-check-mic",
            "call-choose-input",
            "call-not-now",
            "call-edit",
            "call-send",
            "call-field",
        ] {
            crate::probe::forget_exact(name);
        }
        crate::probe::forget_named("chat-screen-hud");
        let screen = self.screen_hud_card(cx);
        let Some(model) = self.call.as_ref() else { return screen };
        let theme = self.theme;
        let width = self.foot_width();
        let Plan { sign, title, note, said, warn, ways, levels, live, field } = plan(model, width);
        // Before a first call the row says whom it is with and where the voice goes, and has one way on; the rest of the explanation is one press away, under `Details`. Where the voice cannot be
        // recognized, or the system is still being read, the words are the whole of the card and are shown.
        let ready_to_begin = matches!(&model.what, What::Intro { place, .. } if !matches!(place, Where::Checking | Where::Nowhere));
        let said = if ready_to_begin && !self.call_details { String::new() } else { said };
        let view = cx.entity().downgrade();
        let troubled = matches!(&model.what, What::Call { snapshot } if talk_trouble(snapshot).is_some());
        // An offer may change while a pointer is down. Its consent belongs to
        // the displayed call and choices, never to the next offer in this pane.
        #[cfg(target_os = "macos")]
        let displayed = direct_stamp(model);
        let tell = |event: CallPanelEvent| {
            let view = view.clone();
            move |window: &mut Window, cx: &mut App| {
                view.update(cx, |this, cx| {
                    #[cfg(target_os = "macos")]
                    if !accepts_press(displayed, this.call.as_ref().and_then(direct_stamp), &event) {
                        return;
                    }
                    this.call_pressed(event.clone(), window, cx);
                }).ok();
            }
        };
        let details = ready_to_begin.then(|| {
            let view = view.clone();
            let label = if self.call_details { tr!("Hide details") } else { tr!("Details") };
            Way::new("call-details", label, move |_: &ClickEvent, _, cx| {
                view.update(cx, |this, cx| {
                    this.call_details = !this.call_details;
                    cx.notify();
                })
                .ok();
            })
        });
        // The end stands last; the pictures that are added stand before it.
        let tail = ways.iter().rev().take_while(|way| matches!(way.probe, "call-end" | "call-direct-end")).count();
        let mut ways: Vec<Way> = details
            .into_iter()
            .chain(ways.into_iter().map(|pressing| {
                // The way that listens is the microphone, a picture, and says what it does when it is rested on; after a talk that did not work it is the words `Try again` again, which the head of
                // the strip and the way beside it explain.
                let mic = pressing.probe == "call-main" && !troubled && matches!(pressing.event, None | Some(CallPanelEvent::Listen | CallPanelEvent::StopListening));
                let way = match pressing.event {
                    // Before a call the way to put the strip away is the cross, as the dictation's is: the words say it when it is rested on.
                    Some(event) if ready_to_begin && pressing.probe == "call-not-now" => {
                        let say = tell(event);
                        return Way::icon(pressing.probe, assets::CLOSE, pressing.label, move |_: &ClickEvent, window, cx| say(window, cx));
                    }
                    // The end of a conversation that goes on is a picture beside the microphone, and says what it does when it is rested on; it is in the danger's ink (`danger`).
                    Some(event) if matches!(pressing.probe, "call-end" | "call-direct-end") && event == CallPanelEvent::End => {
                        let stop = self.stop_handle(pressing.probe, cx);
                        let say = tell(event);
                        Way::icon(pressing.probe, assets::CALL_END, pressing.label, move |_: &ClickEvent, window, cx| say(window, cx)).stop(stop)
                    }
                    #[cfg(target_os = "macos")]
                    Some(event @ CallPanelEvent::DirectMute { muted, .. }) => {
                        let stop = self.stop_handle(pressing.probe, cx);
                        let say = tell(event);
                        Way::icon(pressing.probe, assets::MIC, pressing.label, move |_: &ClickEvent, window, cx| say(window, cx)).stop(stop).lit(muted)
                    }
                    // The microphone that talks is held, as the button was: the key goes down on the press and up on the release, once each, by the pointer or by Space and Return.
                    None if mic => {
                        let stop = self.stop_handle(pressing.probe, cx);
                        Way::held_icon(pressing.probe, assets::MIC, pressing.label, self.call_held.clone(), tell(CallPanelEvent::TalkDown), tell(CallPanelEvent::TalkUp)).stop(stop)
                    }
                    Some(event) if mic => {
                        let (stop, lit) = (self.stop_handle(pressing.probe, cx), event == CallPanelEvent::StopListening);
                        let say = tell(event);
                        Way::icon(pressing.probe, assets::MIC, pressing.label, move |_: &ClickEvent, window, cx| say(window, cx)).stop(stop).lit(lit)
                    }
                    // The button that talks: the key goes down on the press and up on the release, once each, by the pointer or by Space and Return.
                    None => Way::held(pressing.probe, pressing.label, self.call_held.clone(), tell(CallPanelEvent::TalkDown), tell(CallPanelEvent::TalkUp)),
                    Some(event) => {
                        let say = tell(event);
                        Way::new(pressing.probe, pressing.label, move |_: &ClickEvent, window, cx| say(window, cx))
                    }
                };
                match (pressing.main, pressing.danger) {
                    (true, _) => way.main(),
                    (_, true) => way.danger(),
                    _ => way,
                }
            }))
            .collect();
        // The pictures stand together after the microphone and before the end: the screen that is shown to the agent, the gear and the transcript.
        let pictures = self.call_screen_way(cx).into_iter().chain(self.call_gear_way(cx)).chain(self.call_text_way(cx));
        let at = ways.len().saturating_sub(tail);
        for (more, picture) in pictures.enumerate() {
            ways.insert(at + more, picture);
        }
        // The transcript is open: the way into the Thread, where the same words stand with the rest, is a word before the end.
        let transcript = self.call_transcript_open();
        if transcript && self.call_text_row(cx).is_some() {
            let view = view.clone();
            let at = ways.len().saturating_sub(tail);
            ways.insert(
                at,
                Way::new("call-text-show", tr!("Show in Thread"), move |_: &ClickEvent, window, cx| {
                    view.update(cx, |this, cx| this.call_text_pressed(window, cx)).ok();
                }),
            );
        }
        // The chart of the microphone is for a call that is on: the explanation before the first one has nothing to measure, and the room it would take goes to its words.
        let on = width >= 440.0 && (matches!(model.what, What::Call { .. }) || !levels.is_empty());
        let chart = on.then(|| {
            let ink = if live { theme.text_dim } else { theme.text_faint };
            let bars = div().flex_none().h(px(dictation_bar::BAR_MOST)).flex().items_center().gap(px(dictation_bar::BAR_GAP)).children(
                dictation_bar::chart_of(&levels, BARS).into_iter().map(|high| div().w(px(dictation_bar::BAR_WIDTH)).h(px(high)).flex_none().bg(ink)),
            );
            crate::probe::named(bars, || "chat-call-chart".to_string())
        });
        // What stands before the head's sentence takes room that the shape of the head does not count: the card is told it is narrower by so much.
        let chart_room = if on { BARS as f32 * dictation_bar::BAR_WIDTH + (BARS - 1) as f32 * dictation_bar::BAR_GAP + thread_card::GAP } else { 0.0 };
        let mut card = FootCard::new(theme, "chat-call", sign, title).ways(ways).width((width - chart_room).max(0.0));
        if !note.is_empty() {
            card = card.note(note).note_named("chat-call-note");
        }
        if let Some(chart) = chart {
            card = card.before(chart);
        }
        // What was said and what the agent answered, under the head, before the message and the line, where the person has opened it.
        if let (true, What::Call { snapshot }) = (transcript, &model.what) {
            let voicing = snapshot.last.as_ref().is_some_and(|last| last.voicing);
            card = card.lines(lines::element(&lines::transcript_of(&model.agent, &self.call_exchanges(cx), voicing, width), theme));
        }
        // The message that is put together stands under the head, where the words of the head begin.
        if field && let Some(field) = self.call_field.as_ref() {
            card = card.field(field.element(theme, cx));
        }
        // What has nothing to say under its head has no line there, so that a call that is ready is one row.
        if !said.trim().is_empty() {
            let height = self.rest.marks.pane_height().map(crate::scale::design).unwrap_or_else(|| f32::from(crate::scale::viewport(window).height));
            card = card.said(said).said_warns(warn).said_most((height * SAID_SHARE).max(SAID_LEAST));
        }
        Some(match screen { Some(hud) => card.then(hud), None => card })
    }
}

mod lines;
#[cfg(test)]
mod lines_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod message_tests;
#[cfg(test)]
mod trouble_tests;
#[cfg(test)]
mod timer_tests;
#[cfg(test)]
mod way_tests;
#[cfg(test)]
mod kept_tests;

#[cfg(test)]
mod screen_hud_tests;
