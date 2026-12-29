//! One live row for the Thread call. The shell still owns capture and delivery.

#[cfg(target_os = "macos")]
mod direct;

use super::dictation_bar;
use super::foot_card::{FootCard, Sign, Way};
#[cfg(test)]
use super::foot_card::letters_in;
use super::thread_card;
use super::*;
use crate::call_panel::{self, CallPanelEvent, Model, What};
#[cfg(test)]
use crate::call_panel::CallChoice;
use crate::chat::spoken_rows::Exchange;
use crate::os_words::by_system;
use crate::voice::call::{self, Main};
use crate::voice::turns::{Fix, Mode, Pause, Phase, Place as Where, Snapshot};
#[cfg(test)]
use crate::voice::turns::{CutIn, Lack, Notice};

/// How many bars the chart of the microphone has before the stage: as wide at the first word as at the last, so that nothing beside it moves.
const BARS: usize = 10;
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
    pub(super) note: String,
    pub(super) said: String,
    pub(super) warn: bool,
    pub(super) ways: Vec<Pressing>,
    /// The microphone's last levels, for the chart, and whether it is open.
    pub(super) levels: Vec<f32>,
    pub(super) live: bool,
    pub(super) field: bool,
}

#[cfg(test)]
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

#[cfg(test)]
fn draft_words() -> &'static str {
    tr!("What you have typed in the field stays as it is.")
}

fn automatic_start(model: &Model) -> bool {
    match &model.what {
        What::Intro { place, lack: None, .. } => !matches!(place, Where::Checking | Where::Nowhere),
        #[cfg(target_os = "macos")]
        What::Direct { stage: crate::codex_bridge::subscription::Stage::Offer, scoped: false, .. } => true,
        _ => false,
    }
}

fn microphone(snapshot: &Snapshot) -> Option<Pressing> {
    let (label, event) = match snapshot.phase {
        Phase::Speaking | Phase::Waiting if snapshot.mode == Mode::PushToTalk => (tr!("Hold to talk"), None),
        Phase::Speaking | Phase::Waiting | Phase::Sending => (tr!("Interrupt and listen"), Some(CallPanelEvent::StopSpeaking)),
        Phase::Finalizing => (tr!("Mute microphone"), Some(CallPanelEvent::StopListening)),
        _ => match call::main_of(snapshot) {
            Main::Listen => (tr!("Unmute microphone"), Some(CallPanelEvent::Listen)),
            Main::StopListening => (tr!("Mute microphone"), Some(CallPanelEvent::StopListening)),
            Main::HoldToTalk => (tr!("Hold to talk"), None),
            Main::Resume => (tr!("Resume"), Some(CallPanelEvent::Resume)),
            Main::CancelPhrase => (tr!("Cancel"), Some(CallPanelEvent::CancelPhrase)),
            Main::StopSpeaking => (tr!("Interrupt and listen"), Some(CallPanelEvent::StopSpeaking)),
            Main::Wait | Main::Close => return None,
        }
    };
    Some(Pressing { probe: "call-main", label, event, main: true, danger: false })
}

pub(super) fn plan(model: &Model, _width: f32) -> Plan {
    let mut ways = Vec::new();
    let mut live = false;
    let mut levels = Vec::new();
    let mut warn = false;
    let mut note = String::new();
    let mut end = CallPanelEvent::End;
    let mut end_probe = "call-end";
    let action = |probe, label, event| Pressing { probe, label, event: Some(event), main: false, danger: false };
    let title = match &model.what {
        What::Call { snapshot } => {
            live = snapshot.listening && !snapshot.muted;
            if live { levels.clone_from(&snapshot.levels); }
            ways.extend(microphone(snapshot));
            match snapshot.phase {
                Phase::Ended(_) => { end = CallPanelEvent::Close; tr!("Ended") }
                Phase::Paused(why) => {
                    warn = true;
                    if why == Pause::Permission {
                        ways.push(action("call-open-access", tr!("Open settings"), CallPanelEvent::OpenAccess));
                    }
                    call_panel::stage_word(snapshot)
                }
                _ if snapshot.muted => tr!("Muted"),
                Phase::Speaking => tr!("Speaking"),
                _ if live => tr!("Listening"),
                Phase::Idle if snapshot.mode == Mode::PushToTalk => tr!("Hold to talk"),
                Phase::Idle if snapshot.armed => tr!("Listening soon"),
                Phase::Idle | Phase::Editing => tr!("Muted"),
                _ => tr!("Working"),
            }
        }
        What::Intro { lack, place, .. } => {
            end = CallPanelEvent::NotNow;
            end_probe = "call-not-now";
            if let Some(lack) = lack {
                warn = true;
                note = lack.words.clone();
                match lack.fix {
                    Fix::Consent => ways.push(action("call-allow-online", tr!("Allow online"), CallPanelEvent::AllowOnline)),
                    Fix::OwnSettings => ways.push(action("call-open-settings", tr!("Open Cursio Settings"), CallPanelEvent::OpenOwnSettings)),
                    Fix::Words => {}
                    _ => ways.push(action("call-open-access", by_system(|| tr!("Open System Settings"), || tr!("Open Windows Settings")), CallPanelEvent::OpenAccess)),
                }
                if lack.fix != Fix::Consent { ways.push(action("call-retry", tr!("Try again"), CallPanelEvent::Retry)); }
                tr!("Unavailable")
            } else if *place == Where::Nowhere { tr!("Unavailable") } else { tr!("Checking…") }
        }
        #[cfg(target_os = "macos")]
        What::Direct { call, stage, mic, history, window, scoped } => {
            end_probe = "call-direct-end";
            match direct::action(*stage, *mic, *history, *window) {
                direct::Action::Talk { muted } => {
                    live = !mic.applied && !mic.requested;
                    if live { levels = mic.levels(); }
                    ways.push(action("call-direct-mic", if muted { tr!("Unmute microphone") } else { tr!("Mute microphone") },
                        CallPanelEvent::DirectMute { call: *call, muted: !muted }));
                    if live { tr!("Listening") } else { tr!("Muted") }
                }
                direct::Action::Cancel => tr!("Working"),
                direct::Action::Offer { .. } if !scoped => tr!("Checking…"),
                direct::Action::Offer { .. } => {
                    note = tr!("Codex receives audio. Allow control also lets this Thread operate the selected window and share task status.").into();
                    ways.push(action("call-codex", tr!("Audio only"), CallPanelEvent::Direct));
                    end = CallPanelEvent::Close;
                    tr!("Voice call")
                }
                direct::Action::Retry | direct::Action::Close => {
                    end = CallPanelEvent::Close;
                    if *stage == crate::codex_bridge::subscription::Stage::Ended { tr!("Ended") } else {
                        warn = true;
                        ways.push(action("call-retry", tr!("Try again"), CallPanelEvent::Retry));
                        tr!("Unavailable")
                    }
                }
            }
        }
    };
    let danger = end == CallPanelEvent::End;
    ways.push(Pressing { danger, ..action(end_probe, if danger { tr!("End") } else { tr!("Close") }, end) });
    let sign = if warn { Sign::Warn } else if live { Sign::WaveLive } else { Sign::Wave };
    Plan { sign, title: title.into(), note, said: String::new(), warn, ways, levels, live, field: false }
}

/// Whether the model is a conversation whose main button is held to talk.
fn holds_to_talk(model: Option<&Model>) -> bool {
    matches!(model.map(|model| &model.what), Some(What::Call { snapshot }) if microphone(snapshot).is_some_and(|way| way.event.is_none()))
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
    pub fn set_call(&mut self, mut model: Option<Model>, cx: &mut Context<Self>) {
        // The shell retains any unsent phrase. The view must never mount a second editor.
        if let Some(Model { what: What::Call { snapshot }, .. }) = &mut model {
            snapshot.message = None;
        }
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
        let begin = model.as_ref().is_some_and(automatic_start) && !matches!((&self.call, &model),
            (Some(before), Some(after)) if before.what == after.what);
        self.call = model;
        if begin {
            // Begin selects the ordinary Thread route. Never grant history or window access.
            cx.emit(ChatEvent::Call(CallPanelEvent::Begin));
        }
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
        let listen = event == CallPanelEvent::StopSpeaking
            && matches!(self.call.as_ref().map(|m| &m.what), Some(What::Call { snapshot }) if snapshot.mode == Mode::HandsFree);
        cx.emit(ChatEvent::Call(event));
        if listen { cx.emit(ChatEvent::Call(CallPanelEvent::Listen)); }
    }

    /// The strip over the card while a conversation is tied to the Thread, as the card of the foot that it is (a share that is up at the same time stands in the same frame: `render`), or nothing.
    pub(super) fn call_card(&self, _window: &Window, cx: &mut Context<Self>) -> Option<FootCard> {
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
        let Some(model) = self.call.as_ref() else { return self.screen_hud_card(cx) };
        let theme = self.theme;
        let width = self.foot_width();
        let Plan { mut sign, title, mut note, ways, levels, live, .. } = plan(model, width);
        use crate::screen::attended_ui as share;
        let hud = if self.local && share::connected() {
            let owner = self.share_owner(cx);
            share::with(|ui| super::call_screen::thread_hud(ui, &owner, self.screen_call()))
        } else { None };
        if let Some(hud) = &hud {
            if hud.warn { sign = Sign::Warn; }
            note = hud.status.clone();
        }
        let view = cx.entity().downgrade();
        let thread_call = |model: &Model| match &model.what {
            What::Call { snapshot } => Some(snapshot.call),
            _ => None,
        };
        let shown = thread_call(model);
        // An offer may change while a pointer is down. Its consent belongs to
        // the displayed call and choices, never to the next offer in this pane.
        #[cfg(target_os = "macos")]
        let displayed = direct_stamp(model);
        let tell = |event: CallPanelEvent| {
            let view = view.clone();
            move |window: &mut Window, cx: &mut App| {
                view.update(cx, |this, cx| {
                    if shown != this.call.as_ref().and_then(thread_call) { return }
                    #[cfg(target_os = "macos")]
                    if !accepts_press(displayed, this.call.as_ref().and_then(direct_stamp), &event) {
                        return;
                    }
                    this.call_pressed(event.clone(), window, cx);
                }).ok();
            }
        };
        let mut ways: Vec<Way> = ways.into_iter().map(|pressing| {
                let mic = pressing.probe == "call-main";
                let way = match pressing.event {
                    Some(event) if matches!(pressing.probe, "call-end" | "call-direct-end" | "call-not-now") => {
                        let stop = self.stop_handle(pressing.probe, cx);
                        let icon = if pressing.danger { assets::CALL_END } else { assets::CLOSE };
                        let say = tell(event);
                        Way::icon(pressing.probe, icon, pressing.label, move |_: &ClickEvent, window, cx| say(window, cx)).stop(stop)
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
            }).collect();
        let at = ways.len().saturating_sub(1);
        ways.splice(at..at, self.call_screen_way(cx).into_iter().chain(self.call_gear_way(cx)));
        let on = width >= 340.0 && !levels.is_empty();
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
        if hud.is_some() { card = card.also_named("chat-screen-hud"); }
        Some(card.one_line())
    }
}

#[cfg(test)]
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
