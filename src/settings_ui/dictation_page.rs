//! Everyday voice controls stay visible even when keyboard dictation is off.
use super::*;

#[cfg(all(windows, target_arch = "x86_64"))]
#[path = "voice_download/windows.rs"]
mod pc_packs;

/// The fold of the page. Its name to the scripts is `settings-advanced-dictation-more`, and the settings keep it open from one opening to the next.
pub(super) const MORE_ID: &str = "dictation-more";

/// The row of how the key is held (`voice.mode`), and the words that find it.
pub(super) const KEY_MODE_TITLE: &str = tr_const!("Key mode");
pub(super) const KEY_MODE_WORDS: &str = "hold toggle push to talk press mode tap";
/// The row of the Return that is pressed after the words (`voice.send`).
pub(super) const SEND_TITLE: &str = tr_const!("Send with Return");
pub(super) const SEND_WORDS: &str = "enter send submit return press after the words";
/// The row of how the next call begins (`voice.call_mode`): hands-free listens by itself, hold to talk waits for the key or the button. The wave of a Thread and the gear of a call write the same
/// key, so the way that was chosen last, there or here, is the way that the next call begins; a call that is going on keeps the way it has. Its two words are the gear's own.
pub(super) const CALL_MODE_TITLE: &str = tr_const!("Call mode");
const CALL_MODE_ABOUT: &str = tr_const!("Listen automatically or hold the key or button.");
const CALL_MODE_ABOUT_PC: &str = tr_const!("Listen automatically or hold the button.");
pub(super) const CALL_MODE_WORDS: &str = "call hands free hold talk push to talk wave voice start";
/// The row of the recognition that stays on the computer (`voice.on_device`): its name cannot say what it keeps, so its line is drawn. The Mac's words are these, and a PC's are `On this PC`
/// and the line beside it (`device_title`, `device_about`), which are also the name that the words of a language that Windows cannot hear here give the setting.
pub(super) const DEVICE_TITLE: &str = tr_const!("On this Mac");
pub(super) const DEVICE_ABOUT: &str = tr_const!("Your voice stays here if the language is installed");
const DEVICE_ABOUT_PC: &str = tr_const!("Keep audio on this PC. Online recognition requires permission.");
pub(super) const DEVICE_WORDS: &str = "offline privacy on device recognize recognise local private";
/// The row of the second try at a talk that failed (`voice.keep_failed`): off, drawn only where a recognizer that runs on this computer is there to hear the sound again (`local_speech_shown`), and
/// said in the words of what it does with the sound: how long, and where.
pub(super) const KEEP_TITLE: &str = tr_const!("Retry failed dictation");
pub(super) const KEEP_ABOUT: &str = tr_const!("Keeps audio in memory for two minutes.");
pub(super) const KEEP_WORDS: &str = "retry again failed error repeat try second sound audio memory keep";
/// The preferred connected input, with a local playback test.
pub(super) const MICROPHONE_TITLE: &str = tr_const!("Microphone input");
/// The line under the title of the row of the language, which is drawn for the same reason.
pub(super) const LANGUAGE_TITLE: &str = tr_const!("Language");
/// The line under the switch of the page: on a Mac the key types the words in a pane, on a PC it talks in the conversation of a Thread and types nowhere.
const MAIN_ABOUT: &str = tr_const!("Hold the shortcut to dictate into the pane.");
const MAIN_ABOUT_PC: &str = tr_const!("Hold the call button to speak in a Thread.");

/// The name of the setting that keeps the voice on the computer, as the page says it and as the search is matched against it (the English, which the caller asks the table for).
pub(super) fn device_title() -> &'static str {
    crate::os_words::system_words_as(mac_only::windows_here(), DEVICE_TITLE)
}

/// The line under that row.
pub(super) fn device_about() -> &'static str {
    if mac_only::windows_here() { DEVICE_ABOUT_PC } else { DEVICE_ABOUT }
}

/// The line under the row of how a call begins: a PC holds no key for talking (`hotkey::holds_the_talk_key`), so only the button of the call is named there.
pub(super) fn call_mode_about() -> &'static str {
    if mac_only::windows_here() { CALL_MODE_ABOUT_PC } else { CALL_MODE_ABOUT }
}

/// The line under the switch of the page.
pub(super) fn main_about() -> &'static str {
    if mac_only::windows_here() { MAIN_ABOUT_PC } else { MAIN_ABOUT }
}

/// The pane where the input is chosen: the Sound settings of the Mac, or of Windows.
fn input_pane() -> &'static str {
    #[cfg(any(windows, test))]
    {
        if mac_only::windows_here() {
            return crate::voice::call::WINDOWS_SOUND_PANE;
        }
    }
    crate::screen::SOUND_PANE
}

fn runtime() -> voice_health::RuntimeBadges {
    crate::speech::local::live::health_snapshot().into()
}

fn summary(state: &voice_health::VoiceHealthState) -> String {
    use crate::speech::local::bundle_health::{ModelHealth, ProgramHealth};
    let health = match &state.summary {
        None => return tr!("Checking…").to_owned(),
        Some(Err(_)) => return tr!("Unavailable").to_owned(),
        Some(Ok(health)) => health,
    };
    match (&health.program, &health.model) {
        (ProgramHealth::Ready, ModelHealth::Installed) => match runtime().phase {
            voice_health::Phase::Prewarming => tr!("Prewarming"),
            voice_health::Phase::Warm => tr!("Warm"),
            voice_health::Phase::Idle => tr!("Idle"),
        },
        (ProgramHealth::Missing, _) | (_, ModelHealth::Missing) => tr!("Missing"),
        (_, ModelHealth::Partial { .. }) => tr!("Incomplete"),
        _ => tr!("Needs attention"),
    }.to_owned()
}

impl SettingsView {
    pub(super) fn inspect_voice_health(&mut self, cx: &mut Context<Self>) {
        if self.page != Page::Dictation || cfg!(test) || crate::flavour::offscreen() { return }
        let scan = self.voice_health.inspect_in_background(cx.background_executor());
        cx.spawn(async move |view, cx| {
            let result = scan.await;
            let _ = view.update(cx, |view, cx| {
                view.voice_health.finish(result);
                cx.notify();
            });
        }).detach();
    }

    pub(super) fn sync_voice_health(&mut self, cx: &mut Context<Self>) {
        self.voice_runtime_watch = None;
        self.voice_models.stop_mic_test();
        #[cfg(target_os = "macos")]
        self.voice_download.stop_preview();
        #[cfg(all(windows, target_arch = "x86_64"))]
        pc_packs::leave(cx);
        // Page navigation restores customized folds after this hook. Leave
        // advanced options closed on ordinary entry, but honor search targets.
        if self.page == Page::Dictation {
            let view = cx.weak_entity();
            cx.defer(move |cx| {
                let _ = view.update(cx, |view, cx| {
                    if view.page == Page::Dictation && view.flash.is_none() && view.expanded_advanced.remove(MORE_ID) {
                        cx.notify();
                    }
                });
            });
        }
        if self.page != Page::Dictation || cfg!(test) || crate::flavour::offscreen() { return }
        self.inspect_voice_health(cx);
        #[cfg(target_os = "macos")]
        self.refresh_voice_packs(cx);
        // Watch only the in-memory state while this page is open. Never hash assets on a timer.
        let mut last = runtime();
        self.voice_runtime_watch = Some(cx.spawn(async move |view, cx| {
            loop {
                let devices = cx.background_executor().spawn(async { voice_models::microphones() }).await;
                if view.update(cx, |view, cx| view.voice_models.refresh_mics(devices, cx)).is_err() { break }
                cx.background_executor().timer(std::time::Duration::from_secs(1)).await;
                let next = runtime();
                if last.phase == next.phase && last.backend == next.backend && last.idle_unloaded == next.idle_unloaded {
                    continue;
                }
                last = next;
                if view.update(cx, |view, cx| {
                    view.voice_health.refresh_runtime();
                    cx.notify();
                }).is_err() { break }
            }
        }));
    }

    fn voice_health_row(&self, cx: &mut Context<Self>) -> Item {
        let mut actions = div().flex().flex_wrap().gap(px(controls::SM));
        let phase = runtime().phase;
        let ready = matches!(&self.voice_health.summary, Some(Ok(health))
            if health.program == crate::speech::local::bundle_health::ProgramHealth::Ready
                && health.model == crate::speech::local::bundle_health::ModelHealth::Installed);
        if ready && self.config.voice.model_idle_seconds != Some(0) && phase == voice_health::Phase::Idle {
            let warm = widgets::button("voice-warm", tr!("Warm up"), Kind::Secondary, self.theme)
                .on_click(cx.listener(|view, _: &ClickEvent, _, cx| {
                    view.voice_health.trigger_prewarm(view.config.voice.model_idle_seconds);
                    cx.notify();
                }));
            actions = actions.child(named(warm, || "voice-warm".to_string()));
        } else if phase != voice_health::Phase::Idle {
            let unload = widgets::button("voice-unload", tr!("Unload now"), Kind::Secondary, self.theme)
                .on_click(cx.listener(|view, _: &ClickEvent, _, cx| {
                    view.voice_health.trigger_unload();
                    cx.notify();
                }));
            actions = actions.child(named(unload, || "voice-unload".to_string()));
        }
        self.calm_drawn(tr!("Local speech"), Some((summary(&self.voice_health), self.theme.text_dim)), voice_models::WORDS, actions)
    }

    pub(super) fn dictation_items(&self, window: &Window, cx: &mut Context<Self>) -> Vec<Item> {
        let voice = &self.config.voice;
        let [picker, speed] = self.speech_rows(cx);
        let live = if mac_only::windows_here() {
            tr!("No verified Codex Live host. Use Windows speech")
        } else {
            tr!("Talk in real time through your Codex account.")
        };
        let local = if mac_only::windows_here() {
            tr!("Use Windows speech, voice packs or a custom HTTP voice service.")
        } else {
            tr!("Use on-device speech and voice packs, or a custom OpenAI or HTTP service.")
        };
        let mut items = vec![Item::Heading(tr!("Codex Live")), Item::About(live), self.microphone_row(cx)];
        if let Some(mut access) = self.access_row(cx) {
            if matches!(self.access, Access::Undecided) && let Item::Row(row) = &mut access {
                row.detail = Some((tr!("Allow now or when you first dictate.").into(), self.theme.text_dim));
            }
            items.push(calm::drawn_if(access, true));
        }
        items.extend([Item::Heading(tr!("Local Voice")), Item::About(local), picker]);
        let mut rows = vec![self.primary_engine_row(cx)];
        let typed = !mac_only::hides_rows();
        if typed {
            let enabled = self.switch("dictation", voice.enabled, Pick::Dictation, cx);
            let flip = enabled.flip.clone();
            let shortcut = div().flex().flex_wrap().items_center().gap(px(controls::SM))
                .when(voice.enabled, |line| line.child(self.shortcut(Shortcut::Dictation, cx)))
                .child(enabled);
            let detail = self.shortcut_detail(Shortcut::Dictation, "").map(|(words, ink)| {
                if self.refused.is_some() { (words, ink) }
                else { (SharedString::from(tr!("Press keys. Esc cancels. Backspace disables.")), ink) }
            });
            items.push(self.row_control(tr!("Dictation"), detail, "hotkey global voice talk microphone speech",
                shortcut.into_any_element(), Some(flip)));
            if voice.enabled {
                let key = self.segments("voice-mode", &[(tr!("Hold"), config::VoiceMode::Hold),
                    (tr!("Toggle"), config::VoiceMode::Toggle), (tr!("Auto"), config::VoiceMode::Auto)],
                    voice.mode, Pick::DictationMode, cx);
                rows.push(self.calm_row(calm::Row::new(KEY_MODE_TITLE).words(KEY_MODE_WORDS), key));
            }
        }
        let call = self.segments_said("voice-call-mode", &[(tr_const!("Hands-free"), config::CallMode::HandsFree),
            (tr_const!("Push-to-talk"), config::CallMode::Hold)], voice.call_mode, Pick::CallMode, cx);
        let mode = self.calm_row(calm::Row::new(CALL_MODE_TITLE).words(CALL_MODE_WORDS), call);
        if typed { rows.push(mode); } else { items.push(mode); }
        #[cfg(target_os = "macos")]
        items.push(self.voice_pack_grid(cx));
        #[cfg(all(windows, target_arch = "x86_64"))]
        items.push(pc_packs::grid(self, cx));

        let languages = self.choices("voice-language", language_options(&voice.language), voice.language.clone(), Pick::DictationLanguage, cx);
        rows.push(self.calm_row(calm::Row::new(LANGUAGE_TITLE).words(LANGUAGE_WORDS), languages));
        rows.extend([speed, self.input_mode_row(cx), self.output_mode_row(cx), self.voice_health_row(cx)]);
        if cfg!(any(target_os = "macos", windows)) {
            rows.extend(self.voice_model_rows(window, cx));
            rows.push(self.speech_service_row(cx));
        }
        if cfg!(windows) && reply_engine(voice) == ReplyEngine::Piper && !voice.speech_service_enabled {
            let switch = self.segments_said("voice-engine", &[(tr_const!("System"), true), (tr_const!("Piper"), false)],
                false, Pick::PiperDisabled, cx);
            rows.push(self.calm_told(voice_terms_page::ENGINE_TITLE,
                Some((tr!("Piper is active. System restores your installed voice").to_string(), self.theme.text_dim)),
                voice_terms_page::ENGINE_WORDS, switch));
        } else {
            rows.push(self.reply_engine_row(cx));
        }
        #[cfg(target_os = "macos")]
        rows.push(self.piper_files_row(cx));
        if cfg!(target_os = "macos") { rows.push(self.subscription_voice_row(cx)); }
        rows.extend(self.local_speech_items(cx));
        let door = widgets::button("voice-input-open", tr!("Open sound settings"), Kind::Secondary, self.theme)
            .on_click(cx.listener(|view, _: &ClickEvent, _, cx| view.open_pane(input_pane(), cx)));
        rows.push(self.calm_row(calm::Row::new(MICROPHONE_TITLE).words(INPUT_WORDS), named(door, || "voice-input-open".into())));
        if dictation_test::offered() { rows.extend(self.dictation_test_items(cx)); }
        if typed {
            let send = self.switch("voice-send", voice.send, Pick::DictationSend, cx);
            rows.push(self.row(tr!(SEND_TITLE), tr!(page_words::SENDS_DICTATED), SEND_WORDS, send));
        }
        let raw = self.switch("voice-raw-audio", voice.raw_audio, Pick::VoiceRawAudio, cx);
        rows.push(self.calm_row(calm::Row::new(tr_const!("Raw audio")).words("voice recording microphone audio"), raw));
        let voice_device = self.switch("voice-device", voice.on_device, Pick::DictationOnDevice, cx);
        rows.push(self.calm_row(calm::Row::new(device_title()).hint(device_about()).words(DEVICE_WORDS), voice_device));
        // A second try needs a recognizer on this computer, and a switch for it is drawn only where there is one to be had.
        if typed && self.local_speech_shown() {
            let voice_keep = self.switch("voice-keep", voice.keep_failed, Pick::DictationKeepFailed, cx);
            rows.push(self.calm_row(calm::Row::new(KEEP_TITLE).hint(KEEP_ABOUT).words(KEEP_WORDS), voice_keep));
        }
        if typed {
            rows.push(self.send_words_row(window, cx));
            // The words that a person put right in a Thread are kept and changed here (`voice_terms_page.rs`), where the words that send are.
            rows.extend(self.voice_terms_items(window, cx));
        }
        items.push(self.advanced_titled(MORE_ID, tr!("Advanced voice options"), "", rows, cx));
        items
    }
}
