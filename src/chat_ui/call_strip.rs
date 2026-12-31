//! Call actions and live captions. Consent, downloads and interrupted sessions
//! keep their original cards. The shell owns capture and delivery.

#[cfg(any(target_os = "macos", windows))]
mod direct;
mod header;
pub(super) use header::actions as header_actions;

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
        #[cfg(any(target_os = "macos", windows))]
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
            // Keep reply notices visible without opening another reader.
            use crate::voice::turns::{How, Notice};
            note = match &snapshot.notice {
                Some(Notice::NothingToSay) => tr!("The answer is in the Thread. There is no text to read aloud."),
                Some(Notice::CutShort) => tr!("The rest is in the Thread."),
                Some(Notice::NoReply(How::Failed)) => tr!("The agent failed or declined the request. Check the Thread for details."),
                Some(Notice::NoReply(How::Stopped)) => tr!("The agent stopped before finishing. Check the Thread for partial results."),
                Some(Notice::NoReply(How::Empty)) => tr!("The agent finished without a written answer."),
                _ => "",
            }.to_owned();
            if let Some(kept) = &snapshot.kept {
                note = kept.text.clone();
                let available = snapshot.kept_ways;
                if available.resend { ways.push(action("call-resend", tr!("Send again"), CallPanelEvent::Resend)); }
                if available.queue { ways.push(action("call-queue", tr!("Queue"), CallPanelEvent::Queue)); }
                if available.steer { ways.push(action("call-steer", tr!("Steer"), CallPanelEvent::Steer)); }
                ways.push(action("call-discard", tr!("Discard"), CallPanelEvent::Discard));
            }
            match snapshot.phase {
                Phase::Ended(_) => { end = CallPanelEvent::Close; tr!("Ended") }
                Phase::Paused(why) => {
                    warn = true;
                    if why == Pause::Device {
                        ways.push(action("call-choose-input", tr!("Open sound settings"), CallPanelEvent::Choose(CallChoice::SoundSettings)));
                    } else if why == Pause::Permission {
                        ways.push(action("call-open-access", tr!("Open settings"), CallPanelEvent::OpenAccess));
                    }
                    match why {
                        Pause::Device => tr!("Microphone unavailable"),
                        Pause::Permission => tr!("No microphone access"),
                        _ => call_panel::stage_word(snapshot),
                    }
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
        #[cfg(any(target_os = "macos", windows))]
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
                direct::Action::Cancel if *stage == crate::codex_bridge::subscription::Stage::Reconnecting => tr!("Reconnecting…"),
                direct::Action::Cancel => tr!("Working"),
                direct::Action::Offer { history, .. } if !scoped => {
                    end = CallPanelEvent::Close;
                    note = format!("{} · {}", tr!("Codex subscription voice"), if history { tr!("This Thread") } else { tr!("Thread access unavailable") });
                    ways.push(action("call-local", tr!("Local Voice"), CallPanelEvent::Begin));
                    ways.push(action("call-codex", tr!("Audio only"), CallPanelEvent::Direct));
                    if history {
                        ways.push(Pressing { main: true, ..action("call-codex-task", tr!("This Thread"), CallPanelEvent::DirectTask) });
                    }
                    tr!("Codex Live")
                }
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
                        use crate::codex_bridge::subscription::Stage;
                        match stage {
                            Stage::DeviceUnavailable => {
                                ways.push(action("call-choose-input", tr!("Open sound settings"), CallPanelEvent::Choose(CallChoice::SoundSettings)));
                                tr!("Microphone unavailable")
                            }
                            Stage::VoiceUnavailable => {
                                ways.push(action("call-open-settings", tr!("Open Cursio Settings"), CallPanelEvent::OpenOwnSettings));
                                tr!("Saved Codex voice unavailable")
                            }
                            Stage::WindowLost => tr!("Shared window unavailable"),
                            Stage::AccountChanged => tr!("Account changed"),
                            _ => tr!("Codex call failed"),
                        }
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

#[cfg(any(target_os = "macos", windows))]
enum AccountCheck {
    SignIn,
    Network(String),
    Unknown,
}

#[cfg(any(target_os = "macos", windows))]
fn codex_account_check(name: &str, signed_out: impl FnOnce() -> bool) -> AccountCheck {
    use crate::limits::{self, at_hand};
    // Direct calls use the default login. Never show another profile's failure or
    // raw server output. Only a recent failed check can supply a network hint.
    if !limits::feed_is_of(name, Some("")) { return AccountCheck::Unknown }
    if signed_out() || matches!(at_hand::outcome_of(name), Some(at_hand::Outcome::SignIn)) {
        return AccountCheck::SignIn;
    }
    if let limits::Ask::Failed(words) = limits::ask_state_for(name) {
        return account_network_issue(&words);
    }
    AccountCheck::Unknown
}

#[cfg(any(target_os = "macos", windows))]
fn account_network_issue(words: &str) -> AccountCheck {
    use crate::thread_states::errors_form::{Cause, cause_of, parts_of};
    let parts = parts_of(words);
    match cause_of(&parts) {
        cause @ (Cause::ProxyBlocked | Cause::ProxySignIn | Cause::NoAddress | Cause::NotVerified | Cause::Lost | Cause::Region) =>
            AccountCheck::Network(cause.line(&parts)),
        _ => AccountCheck::Unknown,
    }
}

impl Plan {
    /// The bridge can report a failed connection without a reason. Check known
    /// blockers only on failure. The account action belongs to the Thread.
    #[cfg(any(target_os = "macos", windows))]
    fn direct_access(&mut self, stage: crate::codex_bridge::subscription::Stage,
        microphone: impl FnOnce() -> crate::speech::Grant, host_available: impl FnOnce() -> bool,
        account: impl FnOnce() -> AccountCheck) -> bool {
        use crate::codex_bridge::subscription::Stage;
        use crate::speech::Grant;
        if matches!(stage, Stage::Failed | Stage::DeviceUnavailable) && matches!(microphone(), Grant::Refused | Grant::Restricted) {
            self.title = tr!("No microphone access").into();
            self.ways.retain(|way| way.event != Some(CallPanelEvent::Choose(CallChoice::SoundSettings)));
            self.ways.insert(0, Pressing { probe: "call-open-access", label: by_system(|| tr!("Open System Settings"), || tr!("Open Windows Settings")),
                event: Some(CallPanelEvent::OpenAccess), main: false, danger: false });
            return false;
        }
        if stage == Stage::Failed && !host_available() {
            self.title = tr!("Codex voice host unavailable").into();
            self.ways.insert(0, Pressing { probe: "call-open-settings", label: tr!("Open Cursio Settings"),
                event: Some(CallPanelEvent::OpenOwnSettings), main: false, danger: false });
            return false;
        }
        if matches!(stage, Stage::Failed | Stage::AccountChanged) {
            match account() {
                AccountCheck::SignIn => {
                    self.title = tr!("Sign in to Codex with ChatGPT").into();
                    return true;
                }
                AccountCheck::Network(reason) => self.note = tr_f!("Codex account check · {reason}", reason = reason),
                AccountCheck::Unknown if stage == Stage::Failed => {
                    self.note = tr!("Check your ChatGPT sign-in in Codex and your network connection.").into();
                }
                AccountCheck::Unknown => {}
            }
        }
        stage == Stage::AccountChanged
    }

    fn include_screen(&mut self, hud: super::call_screen::ScreenHud) {
        self.note = hud.status;
        self.warn |= hud.warn;
        if hud.warn { self.sign = Sign::Warn; }
    }
}

// Both the header and the compact menu can stay mounted across a
// transition to Listening. Only the original call owns the release.
fn hold_event(model: Option<&Model>, shown: Option<(bool, u64)>, held: &std::cell::Cell<bool>, down: bool) -> Option<CallPanelEvent> {
    if shown != identity(model) || !holds_to_talk(model) || held.replace(down) == down { return None }
    Some(if down { CallPanelEvent::TalkDown } else { CallPanelEvent::TalkUp })
}

/// Whether the model is a conversation whose main button is held to talk.
fn holds_to_talk(model: Option<&Model>) -> bool {
    matches!(model.map(|model| &model.what), Some(What::Call { snapshot }) if microphone(snapshot).is_some_and(|way| way.event.is_none()))
}

#[cfg(any(target_os = "macos", windows))]
type DirectStamp = (u64, crate::codex_bridge::subscription::Stage, bool, bool);

#[cfg(any(target_os = "macos", windows))]
fn direct_stamp(model: &Model) -> Option<DirectStamp> {
    match &model.what {
        What::Direct { call, stage, history, window, .. } => Some((*call, *stage, *history, *window)),
        _ => None,
    }
}

#[cfg(any(target_os = "macos", windows))]
fn accepts_press(displayed: Option<DirectStamp>, current: Option<DirectStamp>, event: &CallPanelEvent) -> bool {
    use crate::codex_bridge::subscription::Stage;
    // End can also dismiss this call if it failed during the click.
    // Retry gets a fresh seat. Consent still needs the exact offer.
    if let CallPanelEvent::End = event
        && let Some((before, Stage::Connecting | Stage::Reconnecting | Stage::Listening, ..)) = displayed
    {
        return current.is_some_and(|(after, ..)| before == after);
    }
    displayed == current
}

#[cfg(any(target_os = "macos", windows))]
#[cfg(test)]
mod direct_presses {
    use super::*;
    use crate::codex_bridge::subscription::Stage;

    #[test]
    fn direct_recovery_uses_known_blockers_and_does_not_guess_at_sign_in() {
        use crate::speech::Grant;
        let model = Model {
            agent: String::new(), thread: String::new(), computer: String::new(), key: String::new(),
            toggles: false, elapsed: None,
            what: What::Direct { call: 9, stage: Stage::Failed, mic: Default::default(), history: false, window: false, scoped: false },
        };
        let mut strip = plan(&model, 640.0);
        assert!(!strip.direct_access(Stage::Failed, || Grant::NotAsked, || true, || AccountCheck::Unknown));
        // A failure without a reported cause offers guidance without claiming a sign-in failure.
        assert!(!strip.note.is_empty());
        assert_eq!(strip.ways, plan(&model, 640.0).ways);
        let mut strip = plan(&model, 640.0);
        assert!(strip.direct_access(Stage::Failed, || Grant::Given, || true, || AccountCheck::SignIn));
        let mut strip = plan(&model, 640.0);
        assert!(!strip.direct_access(Stage::Failed, || Grant::Refused, || unreachable!(), || unreachable!()));
        assert!(strip.ways.iter().any(|way| way.event == Some(CallPanelEvent::OpenAccess)));
        assert!(strip.ways.iter().any(|way| way.event == Some(CallPanelEvent::Retry)));
        let mut strip = plan(&model, 640.0);
        assert!(!strip.direct_access(Stage::Failed, || Grant::Given, || false, || unreachable!()));
        assert!(strip.ways.iter().any(|way| way.event == Some(CallPanelEvent::OpenOwnSettings)));
        assert!(strip.ways.iter().any(|way| way.event == Some(CallPanelEvent::Retry)));
        let mut strip = plan(&model, 640.0);
        assert!(matches!(account_network_issue("Codex did not answer"), AccountCheck::Unknown));
        let issue = account_network_issue("Codex said: ENETUNREACH");
        assert!(matches!(issue, AccountCheck::Network(_)));
        assert!(!strip.direct_access(Stage::Failed, || Grant::Given, || true, || issue));
        assert!(!strip.note.is_empty() && !strip.note.contains("ENETUNREACH"));
        assert_eq!(strip.ways, plan(&model, 640.0).ways);
    }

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
pub(super) fn identity(model: Option<&Model>) -> Option<(bool, u64)> {
    match &model?.what {
        What::Call { snapshot } => Some((false, snapshot.call.0)),
        #[cfg(any(target_os = "macos", windows))]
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
        if begin && matches!(self.call.as_ref().map(|m| &m.what), Some(What::Intro { .. })) {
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
            // Spoken rows belong in the Thread from the first frame, even
            // when the call starts in an empty Thread.
            self.call_transcript = true;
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

    /// Returning to a call preserves the draft and any open search.
    pub(super) fn focus_call_controls(&self, window: &mut Window, cx: &mut Context<Self>) {
        if self.in_conversation() && let Some(model) = &self.call
            && let Some(action) = header::actions(model).first()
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

    /// Only a decision at the foot needs the empty Thread's row.
    pub(super) fn call_over_the_row(&self) -> bool {
        self.call.is_some() && (!self.in_conversation() || self.call_needs_card())
    }

    fn call_needs_card(&self) -> bool {
        matches!(self.call.as_ref().map(|model| &model.what), Some(What::Call { snapshot })
            if matches!(snapshot.phase, Phase::Paused(why) if why != Pause::Person) || snapshot.kept.is_some())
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

    fn call_hold_event(&self, shown: Option<(bool, u64)>, down: bool) -> Option<CallPanelEvent> {
        hold_event(self.call.as_ref(), shown, &self.call_held, down)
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
            "chat-call-recovery",
            "chat-call-note",
            "chat-call-body",
            "chat-call-chart",
            "chat-call-dock",
            "chat-call-stage",
            "chat-call-strip",
            "chat-call-status",
            "chat-call-wave",
            "chat-call-previous",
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
            "call-codex-settings",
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
        let active = self.in_conversation();
        let download = self.model_way(model, cx);
        // Keep consent, interrupted calls and downloads actionable without
        // duplicating the live microphone, settings and end controls.
        if active && download.is_none() && !self.call_needs_card() {
            return None;
        }
        if super::voice_orb::replaces_inline(cx.entity().entity_id().as_u64(), cx) {
            return self.screen_hud_card(cx);
        }
        let theme = self.theme;
        let width = self.foot_width();
        let mut strip = plan(model, width);
        // System recognition can still work without the optional local model.
        // Only explain the download on the local setup card, never on a Codex call.
        if download.is_some() && matches!(&model.what, What::Intro { lack: None, .. }
            | What::Intro { lack: Some(crate::voice::turns::Lack { fix: Fix::OwnSettings, .. }), .. })
        {
            strip.title = tr!("The speech model is not downloaded yet").into();
        }
        #[cfg(any(target_os = "macos", windows))]
        let account_settings = if let What::Direct { stage, .. } = &model.what {
            strip.direct_access(*stage, || crate::speech::standing().microphone, crate::codex_bridge::subscription::available, || {
                let codex = crate::vendors::VendorId::Codex;
                let name = codex.spec().display_name;
                if self.terminal.read(cx).chat().is_some_and(|log| {
                    crate::vendors::by_name(&log.who) == Some(codex) && log.asked().is_some_and(|ask| ask.shape.sign_in)
                }) {
                    AccountCheck::SignIn
                } else {
                    codex_account_check(name, || self.placing.list_limits.as_ref().is_some_and(|source| source(name, cx).signed_out))
                }
            })
        } else { false };
        use crate::screen::attended_ui as share;
        let hud = if self.local && share::connected() {
            let owner = self.share_owner(cx);
            share::with(|ui| super::call_screen::thread_hud(ui, &owner, self.screen_call()))
        } else { None };
        let sharing = hud.is_some();
        if let Some(hud) = hud {
            // An independent share can outlive a failed call. Keep both diagnostics visible.
            #[cfg(any(target_os = "macos", windows))]
            let hud = if matches!(model.what, What::Direct { .. }) && strip.warn && !strip.note.is_empty() {
                super::call_screen::ScreenHud { status: format!("{} · {}", strip.note, hud.status), ..hud }
            } else { hud };
            strip.include_screen(hud);
        }
        if let What::Intro { lack: Some(lack), .. } = &model.what && lack.fix != Fix::Consent {
            let retry = self.call_details || lack.fix == Fix::Words;
            strip.ways.retain(|way| match way.event {
                Some(CallPanelEvent::Retry) => retry,
                Some(CallPanelEvent::OpenAccess | CallPanelEvent::OpenOwnSettings) => !retry,
                _ => true,
            });
        }
        if active {
            strip.ways.retain(|way| !matches!(way.probe, "call-main" | "call-direct-mic" | "call-end" | "call-direct-end"));
            strip.levels.clear();
        }
        let Plan { sign, title, note, ways, levels, live, warn, .. } = strip;
        let view = cx.entity().downgrade();
        let thread_call = |model: &Model| match &model.what {
            What::Call { snapshot } => Some(snapshot.call),
            _ => None,
        };
        let shown = thread_call(model);
        let fix = recovery_kind(Some(model));
        let kept = |model: &Model| match &model.what {
            What::Call { snapshot } => snapshot.kept.clone().map(|phrase| (phrase, snapshot.kept_ways)),
            _ => None,
        };
        let phrase = kept(model);
        // An offer may change while a pointer is down. Its consent belongs to
        // the displayed call and choices, never to the next offer in this pane.
        #[cfg(any(target_os = "macos", windows))]
        let displayed = direct_stamp(model);
        let tell = |event: CallPanelEvent| {
            let view = view.clone();
            let phrase = phrase.clone();
            move |window: &mut Window, cx: &mut App| {
                view.update(cx, |this, cx| {
                    if shown != this.call.as_ref().and_then(thread_call) { return }
                    if matches!(event, CallPanelEvent::Resend | CallPanelEvent::Queue | CallPanelEvent::Steer | CallPanelEvent::Discard)
                        && this.call.as_ref().and_then(kept) != phrase { return }
                    #[cfg(any(target_os = "macos", windows))]
                    if !accepts_press(displayed, this.call.as_ref().and_then(direct_stamp), &event) {
                        return;
                    }
                    if matches!(event, CallPanelEvent::Retry | CallPanelEvent::OpenAccess | CallPanelEvent::OpenOwnSettings) {
                        if recovery_kind(this.call.as_ref()) != fix { return }
                        this.call_details = event != CallPanelEvent::Retry;
                        cx.notify();
                    }
                    this.call_pressed(event.clone(), window, cx);
                }).ok();
            }
        };
        let mut ways: Vec<Way> = ways.into_iter().filter_map(|pressing| {
            let say = tell(pressing.event?);
            let stop = self.stop_handle(pressing.probe, cx);
            let press = move |_: &ClickEvent, window: &mut Window, cx: &mut App| say(window, cx);
            let way = if matches!(pressing.probe, "call-end" | "call-direct-end" | "call-not-now") {
                Way::icon(pressing.probe, assets::CLOSE, pressing.label, press)
            } else {
                Way::new(pressing.probe, pressing.label, press)
            }.stop(stop);
            Some(if pressing.main { way.main() } else { way })
        }).collect();
        #[cfg(any(target_os = "macos", windows))]
        if account_settings {
            let view = cx.entity().downgrade();
            ways.insert(0, Way::new("call-codex-settings", tr!("Open settings"), move |_, _, cx| {
                let _ = view.update(cx, |this, cx| {
                    if this.call.as_ref().and_then(direct_stamp) == displayed {
                        cx.emit(ChatEvent::AgentSettings(crate::vendors::VendorId::Codex));
                    }
                });
            }).stop(self.stop_handle("call-codex-settings", cx)));
        }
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
        let gear = if active { None } else { self.call_gear_way(cx) };
        ways.splice(at..at, download.into_iter().chain(gear));
        let on = width >= 340.0 && !levels.is_empty();
        let chart = on.then(|| {
            let bars = meter(&levels, BARS, live, theme);
            crate::probe::named(bars, || "chat-call-chart".to_string())
        });
        // What stands before the head's sentence takes room that the shape of the head does not count: the card is told it is narrower by so much.
        let chart_room = if on { BARS as f32 * dictation_bar::BAR_WIDTH + (BARS - 1) as f32 * dictation_bar::BAR_GAP + thread_card::GAP } else { 0.0 };
        let mut card = FootCard::new(theme, if active { "chat-call-recovery" } else { "chat-call" }, sign, title).ways(ways).width((width - chart_room).max(0.0));
        if !note.is_empty() {
            card = card.note(note).note_named("chat-call-note");
        }
        if let Some(chart) = chart {
            card = card.before(chart);
        }
        if sharing { card = card.also_named("chat-screen-hud"); }
        Some(if warn { card } else { card.one_line() })
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod screen_hud_tests;
