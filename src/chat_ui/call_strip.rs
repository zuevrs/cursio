//! Call actions and live captions. Consent, downloads and interrupted sessions
//! keep their original cards. The shell owns capture and delivery.

#[cfg(target_os = "macos")]
mod direct;

use super::dictation_bar;
use super::foot_card::{FootCard, Sign, Way};
use super::thread_card;
use super::*;
use crate::call_panel::{self, CallChoice, CallPanelEvent, Model, What};
use crate::chat::spoken_rows::Exchange;
use crate::os_words::by_system;
use crate::speech::local::{cancel::Cancel, catalogue, disk, fetch, live, ready::Microphone, says};
use crate::voice::call::{self, Main};
use crate::voice::turns::{Fix, Mode, Pause, Phase, Place as Where, Snapshot};

/// How many bars the chart of the microphone has before the stage: as wide at the first word as at the last, so that nothing beside it moves.
const BARS: usize = 8;

/// Keep the baseline fixed. A short weighted average softens isolated peaks
/// without animating a stale sample after the microphone closes.
pub(super) fn meter(levels: &[f32], count: usize, live: bool, theme: Theme) -> Div {
    let motion = live && widgets::moves();
    let bars = dictation_bar::chart_of(if motion { levels } else { &[] }, count + 2);
    let ink = if live { theme.done } else { theme.text_faint };
    div().flex_none().h(px(dictation_bar::BAR_MOST)).flex().items_center().gap(px(dictation_bar::BAR_GAP))
        .children(bars.windows(3).map(|samples| {
            let high = (samples[0] + 2.0 * samples[1] + 3.0 * samples[2]) / 6.0;
            div().w(px(dictation_bar::BAR_WIDTH)).h(px(high)).flex_none().rounded_full().bg(ink)
        }))
}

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

/// Whether the conversation may be paused by the person now: not where it stands still already or is over, and not where nothing but the held key is going on (a push to talk that is idle
/// or listens is let go of by letting go of the key). The pause is a row of the gear (`call_gear::plan`) and has no picture of its own in the strip.
pub(super) fn pausable(snapshot: &Snapshot) -> bool {
    match snapshot.phase {
        Phase::Paused(_) | Phase::Ended(_) | Phase::Editing => false,
        Phase::Speaking | Phase::Sending | Phase::Waiting | Phase::Pending => true,
        Phase::Idle | Phase::Listening | Phase::Finalizing => snapshot.mode == Mode::HandsFree,
    }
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
        _ if snapshot.muted && snapshot.mode == Mode::HandsFree && !matches!(snapshot.phase, Phase::Paused(_) | Phase::Ended(_)) =>
            (tr!("Unmute microphone"), Some(CallPanelEvent::Listen)),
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

/// The saved call note owns the fold and its original row anchors. The
/// transient ended state uses the same minute count as that note.
pub(super) fn call_summary(seconds: u64) -> String {
    // words-allow: Call summaries show whole minutes in the approved transcript format.
    tr_f!("Call · {minutes} min", minutes = seconds.div_ceil(60))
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
                    if why == Pause::Device {
                        ways.push(action("call-choose-input", tr!("Open sound settings"), CallPanelEvent::Choose(CallChoice::SoundSettings)));
                    } else if why == Pause::Permission {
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
                direct::Action::Offer { window, .. } => {
                    note = tr!("Codex receives audio. Allow control also lets this Thread operate the selected window and share task status.").into();
                    ways.push(action("call-codex", tr!("Audio only"), CallPanelEvent::Direct));
                    if window {
                        ways.push(Pressing { main: true, ..action("call-codex-window", tr!("Allow control and talk"), CallPanelEvent::DirectWindow) });
                    }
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
    let ended = end == CallPanelEvent::Close && !warn && note.is_empty();
    ways.push(Pressing { danger, ..action(end_probe, if danger { tr!("End") } else { tr!("Close") }, end) });
    let sign = if warn { Sign::Warn } else if live { Sign::WaveLive } else { Sign::Wave };
    let title = if let Some(time) = model.elapsed.filter(|_| ended) {
        call_summary(time.as_secs())
    } else { title.into() };
    Plan { sign, title, note, said: String::new(), warn, ways, levels, live, field: false }
}

impl Plan {
    fn include_screen(&mut self, hud: super::call_screen::ScreenHud) {
        self.note = hud.status;
        self.warn |= hud.warn;
        if hud.warn { self.sign = Sign::Warn; }
    }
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
    fn only_a_bound_window_offer_can_start_a_control_call() {
        for window in [false, true] {
            let model = Model {
                agent: String::new(), thread: String::new(), computer: String::new(), key: String::new(),
                toggles: false, elapsed: None,
                what: What::Direct { call: 9, stage: Stage::Offer, mic: Default::default(), history: false, window, scoped: true },
            };
            let choices = plan(&model, 640.0).ways;
            assert!(choices.iter().any(|way| way.event == Some(CallPanelEvent::Direct)));
            assert_eq!(choices.iter().any(|way| way.event == Some(CallPanelEvent::DirectWindow)), window);
        }
    }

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

/// One model is shared across Threads. Check it on call entry, never on microphone frames.
#[derive(Default)]
struct CallDownload {
    missing: bool,
    stop: Option<Cancel>,
}

impl gpui_kit::Global for CallDownload {}

fn missing_model() -> Option<crate::config::VoiceConfig> {
    let voice = config_of_the_thread().voice;
    if voice.recognizer != crate::config::VoiceRecognizer::Local { return None }
    #[cfg(any(target_os = "macos", windows, test))]
    let language = crate::voice::language_for(&voice.language, crate::keymap::live::layout().and_then(|layout| layout.typing_language()));
    #[cfg(not(any(target_os = "macos", windows, test)))]
    let language = voice.language.clone();
    let language = catalogue::asked_language(&language, || crate::host::system_languages().into_iter().next());
    live::readiness(&live::Here::real(), &language, Microphone::Unknown).needs_download().then_some(voice)
}

fn can_offer_download(model: &Model) -> bool {
    matches!(&model.what, What::Intro { .. })
        || matches!(&model.what, What::Call { snapshot } if !matches!(snapshot.phase, Phase::Ended(_)))
}

/// A direct call has a separate number space. Its connection and live
/// frames must share the same starting row, including during microphone updates.
fn identity(model: Option<&Model>) -> Option<(bool, u64)> {
    match &model?.what {
        What::Call { snapshot } => Some((false, snapshot.call.0)),
        #[cfg(target_os = "macos")]
        What::Direct { call, .. } => Some((true, *call)),
        _ => None,
    }
}

fn recovery_kind(model: Option<&Model>) -> Option<Fix> {
    match &model?.what {
        What::Intro { lack: Some(lack), .. } => Some(lack.fix),
        What::Call { snapshot } => match snapshot.phase {
            Phase::Paused(Pause::Device) => Some(Fix::Sound),
            Phase::Paused(Pause::Permission) => Some(Fix::Microphone),
            _ => None,
        },
        _ => None,
    }
}

/// A transcript can arrive before the next snapshot. Prefer its newest
/// answer unless speech is in progress. Never show two versions of one reply.
pub(super) fn captions<'a>(s: Option<&'a Snapshot>, transcript: Option<(&'a str, Option<&'a str>)>) -> [Option<&'a str>; 2] {
    let last = s.and_then(|s| s.last.as_ref());
    let saying = s.filter(|s| s.phase == Phase::Speaking && last.is_some_and(|turn| turn.voicing))
        .and_then(|s| s.saying.as_deref());
    let hearing = s.filter(|s| matches!(s.phase, Phase::Listening | Phase::Finalizing | Phase::Pending | Phase::Sending | Phase::Waiting))
        .map(|s| s.words.as_str());
    let (said, reply) = transcript.unzip();
    let user = last.map(|turn| turn.said.as_str()).or(said).map(crate::control::request_words);
    let response = saying.or(reply.flatten()).or_else(|| last.and_then(|turn| turn.reply.as_deref()));
    let mut phrases = [hearing, response, user].into_iter().flatten().map(str::trim).filter(|words| !words.is_empty());
    let current = phrases.next();
    [current, phrases.find(|words| Some(*words) != current)]
}

impl ChatView {
    /// Consent always stays in its original card with the exact choices that
    /// the controller offered. A download must remain cancellable as well.
    pub(super) fn has_voice_stage(&self, cx: &Context<Self>) -> bool {
        let Some(model) = &self.call else { return false };
        if super::voice_orb::replaces_inline(cx.entity_id().as_u64(), cx)
            || (can_offer_download(model) && cx.try_global::<CallDownload>().is_some_and(|state| state.missing)) {
            return false;
        }
        match &model.what {
            What::Intro { lack, .. } => lack.as_ref().is_none_or(|lack| lack.fix != Fix::Consent),
            What::Call { snapshot } => match snapshot.phase {
                Phase::Paused(why) => matches!(why, Pause::Permission | Pause::Device),
                Phase::Ended(_) | Phase::Editing => false,
                _ => true,
            },
            #[cfg(target_os = "macos")]
            What::Direct { stage, .. } => {
                use crate::codex_bridge::subscription::Stage;
                !matches!(stage, Stage::Offer | Stage::Ended)
            }
        }
    }

    /// Borrow just the last exchange, even during long calls. A typed message
    /// or a late row from another call cannot become this call's caption.
    pub(super) fn last_exchange<'a>(&self, log: &'a chat::ChatLog, call: u64) -> Option<(&'a str, Option<&'a str>)> {
        let from = self.call_rows_from(log)?;
        let mut reply = None;
        for at in (from..log.items.len()).rev() {
            match log.items.get(at)? {
                Item::Said(words) if reply.is_none() => reply = Some(words.as_str()),
                Item::User { text, .. } => return (log.call_of_row(at) == Some(call)).then_some((text, reply)),
                _ => {}
            }
        }
        None
    }

    /// A settings trip leaves a single explicit retry. Opening a pane never
    /// grants access or resumes the microphone by itself.
    pub(super) fn stage_actions(&self, model: &Model) -> Vec<Pressing> {
        let mut ways = plan(model, self.foot_width()).ways;
        if let Some(fix) = recovery_kind(Some(model)) {
            let retry = self.call_details || fix == Fix::Words;
            ways.retain(|way| match way.event.as_ref() {
                Some(CallPanelEvent::Retry | CallPanelEvent::Resume) => retry,
                Some(CallPanelEvent::OpenAccess | CallPanelEvent::OpenOwnSettings | CallPanelEvent::Choose(_)) => !retry,
                _ => true,
            });
        }
        ways
    }

    fn download_model(&mut self, cx: &mut Context<Self>) {
        if !self.call.as_ref().is_some_and(can_offer_download) || cx.default_global::<CallDownload>().stop.is_some() { return }
        let Some(voice) = missing_model() else {
            cx.default_global::<CallDownload>().missing = false;
            cx.notify();
            return;
        };
        let stop = Cancel::new();
        cx.default_global::<CallDownload>().stop = Some(stop.clone());
        cx.notify();
        let working = cx.background_executor().spawn(async move {
            let here = live::Here::real();
            let mut road = fetch::Curl::new(crate::agents::on_path("curl"));
            let outcome = fetch::run(&here.store, &here.model, &mut road, &disk::free_bytes, crate::tabs::unix_now(), &mut |_| {}, &stop);
            outcome.prewarm_if_verified(voice.model_idle_seconds, live::prewarm);
            outcome
        });
        cx.spawn(async move |this, cx| {
            let outcome = working.await;
            cx.update(|cx| {
                let state = cx.default_global::<CallDownload>();
                state.stop = None;
                state.missing = missing_model().is_some();
                if let Some(note) = says::download(&outcome) {
                    let _ = this.update(cx, |chat, cx| chat.input_error(note.line, cx));
                }
                cx.refresh_windows();
            });
        }).detach();
    }

    fn model_way(&self, model: &Model, cx: &mut Context<Self>) -> Option<Way> {
        let state = cx.try_global::<CallDownload>()?;
        if !state.missing || !can_offer_download(model) { return None }
        if let Some(stop) = state.stop.clone() {
            return Some(Way::new("call-cancel-download", tr!("Cancel download"), move |_, _, _| stop.cancel()));
        }
        let view = cx.entity().downgrade();
        Some(Way::new("call-download-model", tr!("Download model"), move |_, _, cx| {
            let _ = view.update(cx, |chat, cx| chat.download_model(cx));
        }))
    }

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
        let call_moved = identity(model.as_ref()) != identity(self.call.as_ref());
        if call_moved || recovery_kind(self.call.as_ref()) != recovery_kind(model.as_ref()) {
            self.call_details = false;
        }
        if call_moved {
            if let Some(call) = self.live_call() {
                self.call_shown.retain(|shown| *shown != call);
            }
            self.call_transcript = false;
            self.call_held.set(false);
            self.call_from = None;
        }
        let begins = call_moved && identity(model.as_ref()).is_some();
        if model.as_ref().is_some_and(can_offer_download)
            && (call_moved || !self.call.as_ref().is_some_and(can_offer_download))
        {
            cx.default_global::<CallDownload>().missing = missing_model().is_some();
        }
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
            // Include spoken rows in the first list update. Waiting for the
            // dock to draw would briefly fold the first message out of view.
            if let Some(call) = self.live_call() && !self.call_shown.contains(&call) {
                self.call_shown.push(call);
            }
            self.call_from = self.terminal.read(cx).chat().map(|log| {
                let at = crate::chat::rows_end(&log.items).0;
                at.checked_sub(1).and_then(|last| log.items.id_of(last))
            });
        }
        // What the gear is drawn from, and where the text begins, go with the strip.
        if self.call.is_none() {
            self.call_transcript = false;
            self.call_gear = None;
            self.call_from = None;
        }
        // A finished call can fold back into its saved summary.
        if call_moved {
            self.words_follow_call(cx);
        }
        cx.notify();
    }

    /// Both direct and local calls use the Thread once it has opened.
    pub(super) fn call_transcript_open(&self) -> bool {
        self.call_transcript && self.call.is_some()
    }

    /// Returning to a docked call keeps the transcript and any open search.
    pub(super) fn focus_call_controls(&self, window: &mut Window, cx: &mut Context<Self>) {
        if self.has_voice_stage(cx) && let Some(model) = &self.call
            && let Some(action) = self.stage_actions(model).first()
        {
            window.focus(&self.stop_handle(action.probe, cx), cx);
        } else {
            window.focus(&self.focus, cx);
        }
    }

    /// Where the rows of the conversation that is on may begin in a Thread's log: the one after the row that the Thread ended with when it began. None where no conversation is tied to the Thread,
    /// or where that row is gone: no place is guessed.
    pub(super) fn call_rows_from(&self, log: &crate::chat::ChatLog) -> Option<usize> {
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
            "chat-call-dock",
            "call-restore",
            "call-main",
            "call-mic",
            "call-settings",
            "call-end",
            "call-direct-end",
            "call-direct-mic",
            "call-codex",
            "call-codex-window",
            "call-codex-history",
            "call-codex-task",
            "call-local",
            "call-download-model",
            "call-cancel-download",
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
        if self.has_voice_stage(cx) {
            // A card at the foot would take the composer's place during a
            // screen preview. Its HUD lives with the dock instead.
            return None;
        }
        if super::voice_orb::replaces_inline(cx.entity().entity_id().as_u64(), cx) {
            return self.screen_hud_card(cx);
        }
        let theme = self.theme;
        let width = self.foot_width();
        let mut strip = plan(model, width);
        use crate::screen::attended_ui as share;
        let hud = if self.local && share::connected() {
            let owner = self.share_owner(cx);
            share::with(|ui| super::call_screen::thread_hud(ui, &owner, self.screen_call()))
        } else { None };
        let sharing = hud.is_some();
        if let Some(hud) = hud { strip.include_screen(hud); }
        let Plan { sign, title, note, ways, levels, live, .. } = strip;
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
        // The end snapshot can precede the persisted call note. Toggle the
        // original rows using the same stable anchor as the saved summary.
        if matches!(&model.what, What::Call { snapshot } if matches!(snapshot.phase, Phase::Ended(_)))
            && let Some(first) = self.call_text_row(cx)
        {
            let open = self.call_words_shown(first, cx);
            let label = if open { tr!("Hide replies") } else { tr!("Transcript") };
            let view = view.clone();
            ways.insert(0, Way::new("call-text", label, move |_, _, cx| {
                view.update(cx, |this, cx| {
                    if this.call.as_ref().and_then(thread_call) != shown || this.call_text_row(cx) != Some(first)
                        || this.call_words_shown(first, cx) != open { return }
                    if open { this.hide_call_words(first, cx); } else { this.glide_to(first, cx); }
                }).ok();
            }));
        }
        let at = ways.len().saturating_sub(1);
        ways.splice(at..at, self.model_way(model, cx).into_iter().chain(self.call_screen_way(cx)).chain(self.call_gear_way(cx)));
        let on = width >= 340.0 && !levels.is_empty();
        let chart = on.then(|| {
            let bars = meter(&levels, BARS, live, theme);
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
        if sharing { card = card.also_named("chat-screen-hud"); }
        Some(card.one_line())
    }
}

impl ChatView {
    fn call_button(&self, probe: &'static str, icon: &'static str, label: &'static str, tip: &'static str,
        compact: bool, danger: bool, cx: &App) -> gpui_kit::Stateful<Div> {
        let theme = self.theme;
        let ink = if danger { theme.danger } else { theme.text };
        let face = div().id(probe).flex_none().flex().items_center().justify_center().gap(px(S1))
            .h(px(crate::controls::ICON_BUTTON)).px(px(S2)).rounded_full().cursor_pointer()
            .text_size(px(THREAD_META)).text_color(ink)
            .hover(move |style| style.bg(design::hover(&theme, Tone::Raised)))
            .active(move |style| style.bg(design::pressed(&theme, Tone::Raised)))
            .child(glyph(icon, crate::controls::ICON_SMALL, ink))
            .when(!compact, |button| button.child(label))
            .tooltip(widgets::tip(tip, None, None, theme));
        crate::controls::key_stop(face, &self.stop_handle(probe, cx), probe, &theme)
    }

    fn share_button(&self, compact: bool, cx: &mut Context<Self>) -> Option<AnyElement> {
        use crate::screen::attended_ui as share;
        let call = self.screen_call()?;
        if !self.local || !share::connected() { return None }
        let agent = self.share_agent(cx)?;
        let owner = self.share_owner(cx);
        let session = self.share_generation(cx);
        let state = |ui: &share::Ui, owner: &str| (ui.control_stamp().0, screen_share::stand(ui, owner), matches!(ui.step(), share::Step::Preview(_)));
        let stamp = share::with(|ui| state(ui, &owner));
        let press = call_screen::press_of(stamp.1, stamp.2);
        let label = if press.lit { press.tip } else { tr!("Share window") };
        let button = self.call_button("call-screen", assets::DESKTOP, label, label, compact, false, cx)
            .when(press.lit, |button| button.bg(self.theme.pill_active))
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                if !this.local || !share::connected() || this.screen_call() != Some(call) || this.share_owner(cx) != owner
                    || this.share_generation(cx) != session || this.share_agent(cx).as_ref() != Some(&agent)
                    || share::with(|ui| state(ui, &owner)) != stamp { return }
                match &press.takes_back {
                    Some(intent) => this.press_share(*intent, window, cx),
                    None => this.call_screen_open(agent.clone(), stamp.1, event.position(), window, cx),
                }
            }));
        Some(named(button, || "call-screen".into()).into_any_element())
    }

    fn stage_press(&self, model: &Model, action: Pressing, compact: bool, cx: &mut Context<Self>) -> AnyElement {
        let id = action.probe;
        let shown = identity(Some(model));
        let fix = recovery_kind(Some(model));
        let (icon, label) = match &action.event {
            Some(CallPanelEvent::End) => (assets::CALL_END, tr!("End")),
            Some(CallPanelEvent::Close | CallPanelEvent::NotNow) => (assets::CLOSE, tr!("Close")),
            Some(CallPanelEvent::Resume | CallPanelEvent::Retry) => (assets::RELOAD, tr!("Retry")),
            Some(CallPanelEvent::OpenAccess | CallPanelEvent::OpenOwnSettings | CallPanelEvent::Choose(_)) =>
                (assets::SETTINGS, tr!("Open Settings")),
            None => (assets::MIC, tr!("Hold to talk")),
            _ => (assets::MIC, tr!("Mic")),
        };
        let button = self.call_button(id, icon, label, action.label, compact, action.danger, cx);
        let button = if let Some(event) = action.event {
            button.on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                let Some(current) = &this.call else { return };
                if identity(Some(current)) != shown || recovery_kind(Some(current)) != fix
                    || !this.stage_actions(current).iter().any(|way| way.probe == id && way.event.as_ref() == Some(&event)) { return }
                this.call_details = matches!(event, CallPanelEvent::OpenAccess | CallPanelEvent::OpenOwnSettings | CallPanelEvent::Choose(_));
                this.call_pressed(event.clone(), window, cx);
                cx.notify();
            }))
        } else {
            // A hold can cross frames, including a change from stage to dock.
            let hold = move |this: &mut ChatView, down: bool, window: &mut Window, cx: &mut Context<ChatView>| {
                if shown != identity(this.call.as_ref()) || !holds_to_talk(this.call.as_ref()) || this.call_held.replace(down) == down { return }
                this.call_pressed(if down { CallPanelEvent::TalkDown } else { CallPanelEvent::TalkUp }, window, cx);
            };
            button.on_mouse_down(MouseButton::Left, cx.listener(move |this, _, window, cx| hold(this, true, window, cx)))
                .on_mouse_up(MouseButton::Left, cx.listener(move |this, _, window, cx| hold(this, false, window, cx)))
                .on_mouse_up_out(MouseButton::Left, cx.listener(move |this, _, window, cx| hold(this, false, window, cx)))
                .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                    if !event.is_held && matches!(event.keystroke.key.as_str(), "space" | "enter") {
                        hold(this, true, window, cx);
                        cx.stop_propagation();
                    }
                }))
                .on_key_up(cx.listener(move |this, event: &gpui_kit::KeyUpEvent, window, cx| {
                    if matches!(event.keystroke.key.as_str(), "space" | "enter") {
                        hold(this, false, window, cx);
                        cx.stop_propagation();
                    }
                }))
        };
        let button = button.when(id == "call-main" && icon == assets::MIC, |button| named(button, || "call-mic".into()));
        named(button, || id.into()).into_any_element()
    }

    pub(super) fn call_capsule(&self, model: &Model, dock: bool, cx: &mut Context<Self>) -> AnyElement {
        let compact = dock || self.foot_width() < 360.0;
        let mut actions = self.stage_actions(model);
        let end = actions.pop();
        let mut capsule = div().flex_none().flex().items_center().gap(px(S1)).rounded_full().p(px(S1))
            .bg(self.theme.chip).text_color(self.theme.text);
        for action in actions {
            capsule = capsule.child(self.stage_press(model, action, compact, cx));
        }
        if self.in_conversation() && recovery_kind(Some(model)).is_none() {
            capsule = capsule.children(self.share_button(compact, cx));
        }
        if let Some(end) = end {
            capsule = capsule.child(self.stage_press(model, end, compact, cx));
        }
        named(capsule, || "chat-call-strip".into()).into_any_element()
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod screen_hud_tests;
