//! Voice has one place at a time. Decisions, shared windows and work take
//! precedence over the full stage, without unmounting the Thread composer.

use super::*;
use crate::call_panel::{CallPanelEvent as Event, Model};
use crate::chat::filed_rows::RowId;
use crate::chat_ui::voice_orb::{Signal, timer};
use crate::speech::providers::Provider;
use crate::voice::turns::{Fix, Pause, Phase};
use gpui_kit::{Animation, AnimationExt as _};

const FULL: f32 = 132.0;
const DOCK: f32 = 28.0;

pub(super) fn takes_middle(phase: Phase, ask_waits: bool, reading: bool) -> bool {
    !ask_waits && !reading && !matches!(phase, Phase::Ended(_) | Phase::Paused(_) | Phase::Editing)
}

/// There is one live call per app. Row names are process-unique. Dismissing a
/// work item must never suppress a later item or a question, even in this turn.
#[derive(Default)]
struct Dismissed(Option<RowId>);
impl gpui_kit::Global for Dismissed {}

fn error_words(model: &Model) -> &str {
    match &model.what {
        What::Intro { lack: Some(lack), .. } => match lack.fix {
            Fix::Microphone => tr!("No microphone access"),
            Fix::Sound => tr!("Microphone unavailable"),
            _ => lack.words.lines().next().unwrap_or_else(|| tr!("Voice unavailable")),
        },
        What::Call { snapshot } if snapshot.phase == Phase::Paused(Pause::Permission) => tr!("No microphone access"),
        What::Call { .. } => tr!("Microphone unavailable"),
        #[cfg(target_os = "macos")]
        What::Direct { stage, .. } => {
            use crate::codex_bridge::subscription::Stage;
            match stage {
                Stage::DeviceUnavailable => tr!("Microphone unavailable"),
                Stage::WindowLost => tr!("Shared window unavailable"),
                Stage::AccountChanged => tr!("Account changed"),
                _ => tr!("Voice unavailable"),
            }
        }
        _ => tr!("Voice unavailable"),
    }
}

fn caption(text: &str, room: f32) -> String {
    let line = text.trim().replace(['\r', '\n', '\t'], " ");
    dictation_bar::latest(&line, room)
}

impl ChatView {
    pub(super) fn call_work(&self, cx: &App) -> Option<RowId> {
        let log = self.terminal.read(cx).chat()?;
        let from = self.call_rows_from(log)?;
        let at = (*log.items.memo_for("voice-work", from, |rows| layout::work(rows, from)))?;
        let id = log.items.id_of(at)?;
        (cx.try_global::<Dismissed>().and_then(|state| state.0) != Some(id)).then_some(id)
    }

    fn needs_thread(&self, cx: &App) -> bool {
        self.call_transcript_open() || self.find.is_open() || self.link_ask.is_some()
            || self.terminal.read(cx).chat().is_none_or(|log| log.asked().is_some())
            || self.ask_now(cx).is_some()
            || matches!(self.call.as_ref().map(|m| &m.what), Some(What::Call { snapshot })
                if snapshot.ask_waits || self.call_shown.contains(&snapshot.call.0))
    }

    fn docks(&self, cx: &Context<Self>) -> bool {
        let start = self.states.read(cx).start(cx);
        (start.covers && !start.plain_fresh) || self.needs_thread(cx) || self.call_work(cx).is_some()
            || self.foot_width() < 260.0
            || self.rest.marks.pane_height().map(crate::scale::design).is_some_and(|height| height < 400.0)
            || (self.local && share::connected() && share::with(|ui| ui.is_of(&self.share_owner(cx))
                && matches!(ui.step(), share::Step::Preview(_) | share::Step::Starting(_) | share::Step::Live(_))))
    }

    fn voice_lines(&self, model: &Model, signal: Signal, room: f32, cx: &App) -> (String, Option<String>) {
        if signal == Signal::Error { return (error_words(model).to_owned(), None) }
        let status = signal.status(model);
        let (call, snapshot) = match &model.what {
            What::Call { snapshot } => (snapshot.call.0, Some(snapshot.as_ref())),
            #[cfg(target_os = "macos")]
            What::Direct { call, stage: crate::codex_bridge::subscription::Stage::Listening, .. } => (*call, None),
            _ => return (status.to_owned(), None),
        };
        let transcript = self.terminal.read(cx).chat().and_then(|log| self.last_exchange(log, call));
        let [now, previous] = call_strip::captions(snapshot, transcript);
        if signal == Signal::Muted {
            return (status.to_owned(), now.map(|words| caption(words, room)));
        }
        (now.map_or_else(|| status.to_owned(), |words| caption(words, room)), previous.map(|words| caption(words, room)))
    }

    /// The badge opens the existing voice menu, keeping the three call
    /// actions together and the microphone configuration available by Tab.
    fn stage_badge(&self, model: &Model, compact: bool, cx: &mut Context<Self>) -> AnyElement {
        let direct = match &model.what {
            #[cfg(target_os = "macos")]
            What::Direct { .. } => true,
            _ => false,
        };
        let realtime = direct || matches!(self.call_input, Some(Provider::Live(_) | Provider::External(_)));
        let name = self.addressee(cx).filter(|one| !one.name.trim().is_empty()).map_or_else(|| model.agent.clone(), |one| one.name);
        let label = if compact {
            timer(model.elapsed.map_or(0, |time| time.as_secs()))
        } else {
            format!("{} · {}", name, if realtime { tr!("Realtime") } else { tr!("Local") })
        };
        let theme = self.theme;
        let badge = div().min_w_0().max_w_full().truncate().text_size(px(THREAD_META)).text_color(theme.text_dim)
            .when(!compact, |badge| badge.rounded_full().bg(theme.chip).px(px(S3)).py(px(S1)))
            .child(label);
        let gear = match &model.what {
            What::Call { .. } => self.call_gear.is_some(),
            #[cfg(target_os = "macos")]
            What::Direct { stage, .. } => *stage == crate::codex_bridge::subscription::Stage::Listening,
            _ => false,
        };
        if !gear { return badge.into_any_element() }
        let owner = self.screen_call();
        let button = crate::controls::key_stop(badge.id("call-settings").cursor_pointer(), &self.stop_handle("call-settings", cx), "call-settings", &theme)
            .tooltip(widgets::tip(tr!("Call settings"), None, None, theme))
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                if this.screen_call() != owner { return }
                if direct {
                    this.call_pressed(Event::OpenOwnSettings, window, cx);
                } else {
                    this.call_gear_open(event.position(), window, cx);
                }
            }));
        named(button, || "call-settings".into()).into_any_element()
    }

    pub(in crate::chat_ui) fn call_stage(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        for name in ["chat-call-stage", "chat-call-wave", "chat-call-status", "chat-call-dock", "chat-call-previous"] {
            crate::probe::forget_exact(name);
        }
        if !self.has_voice_stage(cx) || self.docks(cx) { return None }
        let model = self.call.as_ref()?;
        let theme = self.theme;
        let signal = Signal::of(model);
        let (current, previous) = self.voice_lines(model, signal, self.foot_width() - 2.0 * S3, cx);
        let wave = named(div().flex_none().child(signal.orb(FULL, theme)), || "chat-call-wave".into());
        let line = div().max_w_full().truncate().text_color(theme.text).child(current);
        let lines = div().w_full().flex().flex_col().items_center().gap(px(S1))
            .child(named(named(line, || "chat-call-status".into()), || "chat-call-title".into()))
            .child(named(div().max_w_full().truncate().text_size(px(THREAD_META)).text_color(theme.text_dim)
                .child(previous.unwrap_or_default()), || "chat-call-previous".into()));
        let body = div().w_full().min_h_0().flex_1().flex().flex_col().items_center().justify_center().gap(px(S3))
            .child(self.stage_badge(model, false, cx))
            .child(named(wave, || "chat-call-chart".into()))
            .child(named(lines, || "chat-call-lines".into()));
        let stage = div().w_full().min_h_0().flex_1().px(px(S3)).pb(px(S3)).overflow_hidden()
            .flex().flex_col().items_center().child(body).child(self.call_capsule(model, false, cx));
        Some(named(named(stage, || "chat-call-stage".into()), || "chat-call".into()).into_any_element())
    }

    pub(super) fn call_dock(&self, margin: f32, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.has_voice_stage(cx) || !self.docks(cx) { return None }
        let model = self.call.as_ref()?;
        let theme = self.theme;
        let signal = Signal::of(model);
        let (current, _) = self.voice_lines(model, signal, (self.foot_width() - 204.0).max(0.0), cx);
        let work = self.call_work(cx).filter(|_| !self.needs_thread(cx) && !self.has_live_share(cx));
        let animate = self.foot_width() >= 400.0 && (work.is_some() || self.needs_thread(cx));
        let orb = if widgets::moves() && !widgets::step_mode() && animate {
            let enter = Animation::new(Duration::from_millis(220));
            div().with_animation("voice-docking", enter, move |root, t| {
                let size = DOCK + (FULL - DOCK) * (1.0 - t).powi(3);
                root.child(signal.orb(size, theme))
            }).into_any_element()
        } else { signal.orb(DOCK, theme) };
        let mut orb = div().flex_none().child(orb);
        if let Some(id) = work {
            let button = crate::controls::key_stop(orb.id("call-restore").cursor_pointer(), &self.stop_handle("call-restore", cx), "call-restore", &theme)
                .tooltip(widgets::tip(tr!("Back to call"), None, None, theme))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    if this.call_work(cx) == Some(id) && !this.needs_thread(cx) {
                        cx.default_global::<Dismissed>().0 = Some(id);
                        cx.notify();
                    }
                }));
            orb = div().child(named(button, || "call-restore".into()));
        }
        let orb = named(named(orb, || "chat-call-wave".into()), || "chat-call-chart".into());
        let line = div().min_w_0().flex_1().truncate().text_color(theme.text).child(current);
        let dock = div().w_full().min_w_0().flex_none().flex().items_center().gap(px(S2)).px(px(margin)).py(px(S1))
            .text_size(px(THREAD_META)).child(orb).child(self.stage_badge(model, true, cx))
            .child(named(named(line, || "chat-call-title".into()), || "chat-call-status".into()))
            .child(self.call_capsule(model, true, cx));
        let dock = named(named(dock, || "chat-call-dock".into()), || "chat-call".into());
        Some(dock.into_any_element())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::voice::turns::{Agent, Binding, Call, CutIn, End, Last, Mode, Snapshot};

    #[test]
    fn the_thread_stays_visible_for_an_answer_or_the_transcript() {
        assert!(!takes_middle(Phase::Waiting, true, false));
        assert!(!takes_middle(Phase::Speaking, false, true));
        assert!(takes_middle(Phase::Speaking, false, false));
    }

    #[test]
    fn a_lost_target_and_an_ended_call_leave_recovery_in_the_thread() {
        assert!(!takes_middle(Phase::Paused(Pause::Target), false, false));
        assert!(!takes_middle(Phase::Editing, false, false));
        assert!(takes_middle(Phase::Idle, false, false));
        assert!(!takes_middle(Phase::Ended(End::Person), false, false));
    }

    fn snapshot() -> Snapshot {
        Snapshot {
            call: Call(1),
            binding: Binding { thread: 1, host: String::new(), agent: Agent::Codex, account: String::new(), generation: 0 },
            phase: Phase::Listening, mode: Mode::HandsFree, armed: true, muted: false, listening: true,
            words: String::new(), saying: None, grace_left: None, levels: vec![0.5], notice: None,
            kept: None, ask_waits: false, reply_held: false, cut_in: CutIn::Off, kept_ways: Default::default(),
            message: None, message_caret: 0, message_blocked: None, last: None,
        }
    }

    #[test]
    fn live_words_replace_the_previous_reply_without_echoing_the_same_turn() {
        let mut s = snapshot();
        let log = Some(("question", Some("answer")));
        assert_eq!(call_strip::captions(Some(&s), log), [Some("answer"), Some("question")]);
        s.words = "next".into();
        assert_eq!(call_strip::captions(Some(&s), log), [Some("next"), Some("answer")]);
        s.phase = Phase::Speaking;
        s.saying = Some("reply".into());
        s.last = Some(Last { said: s.words.clone(), reply: s.saying.clone(), voicing: true });
        assert_eq!(call_strip::captions(Some(&s), None), [Some("reply"), Some("next")]);
        s.last = None;
        assert_eq!(call_strip::captions(Some(&s), None), [None, None], "a voice preview is not a reply");
    }

    #[test]
    fn transcript_only_calls_keep_routing_instructions_out_of_captions() {
        let request = format!("{}question", crate::control::VOICE_PREFIX);
        assert_eq!(call_strip::captions(None, Some((&request, Some("answer")))), [Some("answer"), Some("question")]);
        assert_eq!(call_strip::captions(None, None), [None, None]);
    }

    #[test]
    fn silence_and_barge_in_do_not_turn_speech_into_a_mic_reading() {
        let signal = |s: Snapshot| Signal::of(&Model {
            agent: String::new(), thread: String::new(), computer: String::new(), key: String::new(),
            toggles: false, elapsed: None, what: What::Call { snapshot: Box::new(s) },
        });
        let mut s = snapshot();
        assert!(matches!(signal(s.clone()), Signal::Listening(level) if level > 0.0));
        s.phase = Phase::Waiting;
        assert_eq!(signal(s.clone()), Signal::Thinking);
        s.phase = Phase::Speaking;
        assert_eq!(signal(s.clone()), Signal::Speaking);
        s.muted = true;
        assert_eq!(signal(s.clone()), Signal::Muted);
        s.phase = Phase::Paused(Pause::Permission);
        assert_eq!(signal(s.clone()), Signal::Error);
        s.phase = Phase::Idle;
        s.listening = false;
        s.muted = false;
        assert_eq!(signal(s), Signal::Idle);
    }
}
