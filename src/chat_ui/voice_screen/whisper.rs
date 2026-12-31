//! A caption belongs to one call and never takes space from the Thread.
use super::*;
use crate::voice::turns::Phase;

const QUIET: Duration = Duration::from_millis(2500);

#[derive(Default)]
struct Whisper {
    words: String,
    user: bool,
    speaking: bool,
    visible: bool,
    incoming: bool,
    quiet_since: Option<Instant>,
}

fn voicing(snapshot: Option<&crate::voice::turns::Snapshot>, direct: bool) -> bool {
    snapshot.map_or(direct, |s| s.phase == Phase::Speaking && s.last.as_ref().is_some_and(|last| last.voicing))
}

impl Whisper {
    // A snapshot can repeat the last exchange indefinitely. Only new words
    // or a speech transition restart the clock, never a repaint or mic level.
    fn follow(&mut self, phrase: Option<(&str, bool)>, speaking: bool, now: Instant) -> bool {
        let changed = phrase.is_some_and(|(words, user)| !self.incoming || self.words != words || self.user != user);
        if (changed || (speaking && !self.speaking)) && let Some((words, user)) = phrase {
            self.words = words.to_owned();
            self.user = user;
            self.visible = true;
        }
        self.incoming = phrase.is_some();
        let was_speaking = std::mem::replace(&mut self.speaking, speaking);
        let arm = self.visible && !speaking && (changed || was_speaking);
        if speaking {
            self.quiet_since = None;
        } else if arm {
            self.quiet_since = Some(now);
        } else if self.quiet_since.is_some_and(|start| now.saturating_duration_since(start) >= QUIET) {
            self.visible = false;
        }
        arm
    }
}

impl ChatView {
    pub(in crate::chat_ui) fn whisper(&self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let model = self.call.as_ref()?;
        let call = self.screen_call()?;
        let (snapshot, direct) = match &model.what {
            What::Call { snapshot } => (Some(snapshot.as_ref()), false),
            #[cfg(any(target_os = "macos", windows))]
            What::Direct { mic, .. } => (None, mic.playing),
            _ => return None,
        };
        let transcript = if snapshot.is_none() {
            self.terminal.read(cx).chat().and_then(|log| self.last_exchange(log, call))
        } else { None };
        let [now, _] = call_strip::captions(snapshot, transcript);
        let speaking = voicing(snapshot, direct);
        let hearing = snapshot.is_some_and(|s| matches!(s.phase, Phase::Listening | Phase::Finalizing | Phase::Pending)
            && !s.words.trim().is_empty());
        // A local reply only becomes a caption when voiced. Direct calls
        // deliver both sides as transcript rows without a local snapshot.
        let phrase = if speaking {
            // Never promote the question to the answering speaker during
            // an inter-sentence gap or a delayed Direct transcript.
            snapshot.and_then(|s| s.saying.as_deref().filter(|s| !s.trim().is_empty())
                .or_else(|| s.last.as_ref()?.reply.as_deref()))
                .or_else(|| transcript?.1).map(str::trim).filter(|s| !s.is_empty())
                .map(|words| (words.to_owned(), false))
        } else if hearing {
            now.map(|words| (words.to_owned(), true))
        } else if snapshot.is_none() {
            now.map(|words| (words.to_owned(), transcript.is_some_and(|(_, reply)| reply.is_none())))
        } else { None };
        let key = (if snapshot.is_some() { "voice-local-caption" } else { "voice-direct-caption" }, call);
        let state = window.use_keyed_state(key, cx, |_, _| (Whisper::default(), None::<gpui_kit::Task<()>>));
        let enabled = call_gear::captions_enabled(cx) && !model.is_paused();
        state.update(cx, |(line, timer), cx| {
            if !enabled {
                *line = Whisper::default();
                *timer = None;
                return
            }
            if speaking && line.user && phrase.is_none() { line.visible = false; }
            let arm = line.follow(phrase.as_ref().map(|(words, user)| (words.as_str(), *user)), speaking, widgets::now());
            if !line.visible || speaking {
                *timer = None;
            } else if arm && !widgets::step_mode() {
                *timer = Some(cx.spawn(async move |state, cx| {
                    cx.background_executor().timer(QUIET).await;
                    let _ = state.update(cx, |_, cx| cx.notify());
                }));
            }
        });
        let line = &state.read(cx).0;
        if !line.visible { return None }
        let theme = self.theme;
        let name = if line.user { tr!("You").to_owned() } else {
            self.addressee(cx).filter(|one| !one.name.trim().is_empty()).map_or_else(|| model.agent.clone(), |one| one.name)
        };
        let words = dictation_bar::latest(&line.words.replace(['\r', '\n', '\t'], " "), self.foot_width().min(400.0) - 100.0);
        let speaker = named(div().max_w(px(88.0)).truncate().text_color(theme.text_dim).child(name), || "chat-call-previous".into());
        let words = named(div().min_w_0().truncate().child(words), || if line.user { "chat-call-you".into() } else { "chat-call-reply".into() });
        let caption = div().max_w_full().min_w_0().h(px(30.0)).rounded_full().border_1().border_color(theme.overlay_border)
            .bg(theme.overlay.opacity(0.86)).px(px(S3)).flex().items_center().gap(px(S2))
            .text_size(px(12.5)).text_color(theme.text).child(speaker).child(words);
        let caption = named(caption, || "chat-call-lines".into()).when(speaking, |el| named(el, || "chat-call-voicing".into()));
        let float = div().absolute().left_0().w_full().bottom(relative(1.0)).pb(px(S2)).flex().justify_center()
            .child(div().max_w(px(400.0)).min_w_0().flex().child(caption));
        Some(widgets::eased(widgets::moves() && !widgets::step_mode(), float, "voice-whisper", widgets::Dur::FAST,
            |el, t| el.opacity(widgets::settle(t))))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::call_panel::Model;
    use crate::chat_ui::voice_orb::Signal;
    use crate::voice::turns::{Agent, Binding, Call, CutIn, Last, Mode, Pause, Snapshot};

    #[test]
    fn only_a_new_caption_or_the_end_of_speech_starts_a_quiet_period() {
        let mut line = Whisper::default();
        let now = Instant::now();
        assert!(!line.follow(None, false, now));
        assert!(line.follow(Some(("question", true)), false, now));
        assert!(!line.follow(Some(("question", true)), false, now + QUIET));
        assert!(!line.visible, "unchanged snapshots do not prolong speech");
        assert!(!line.follow(Some(("answer", false)), true, now + QUIET));
        assert!(line.follow(None, false, now + QUIET * 3));
        assert!(line.visible, "speech lasts until playback stops");
        assert!(!line.follow(None, false, now + QUIET * 4));
        assert!(!line.visible);
        assert!(line.follow(Some(("answer", false)), false, now + QUIET * 5));
        assert!(line.visible, "a later turn may say the same words");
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
    fn missing_sentence_text_and_direct_playout_hold_the_answer_until_quiet() {
        let mut s = snapshot();
        s.phase = Phase::Speaking;
        s.last = Some(Last { said: "question".into(), reply: Some("answer".into()), voicing: true });
        for speaking in [voicing(Some(&s), false), voicing(None, true)] {
            let mut line = Whisper::default();
            let start = Instant::now();
            assert!(!line.follow(Some(("answer", false)), speaking, start));
            assert!(!line.follow(None, speaking, start + QUIET * 3));
            assert!(line.visible && !line.user);
            assert!(line.follow(None, false, start + QUIET * 4));
            line.follow(None, false, start + QUIET * 5);
            assert!(!line.visible);
        }
        s.phase = Phase::Listening;
        assert!(!voicing(Some(&s), true));
        assert!(!voicing(None, false));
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
