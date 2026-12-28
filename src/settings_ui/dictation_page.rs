//! The Dictation page of the settings, in the calm shape (`calm.rs`): the switch, its key, the language and the microphone stand before the fold, and what a person sets once (how the key
//! works, whether Return is pressed after the words, how the next call begins, whether the voice stays on the Mac, and the words that send) is behind `More`. When the switch is off nothing stands under it
//! (`calm::dependents`): a key, a language and a microphone of a thing that is off were rows that could do nothing.
//!
//! A PC has the page too, since a spoken conversation of a Thread is heard through the recognizers that Windows lists (`pc_voice`): the same switch, language and microphone, the voice that
//! reads a reply, the card that tries what the conversation would hear in, how the next call begins, and the switch that keeps the voice on this PC. What only typed dictation reads (the key, how the key is held, the Return
//! after the words, the words that send) is not drawn there (`mac_only::ABSENT`): no recognizer of Windows types into a pane, and a PC holds no key for talking (`hotkey::holds_the_talk_key`), so a
//! conversation there is talked in by the button of its strip.

use super::*;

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
const CALL_MODE_ABOUT: &str = tr_const!("How the next call listens: by itself, or while you hold the key or the button");
const CALL_MODE_ABOUT_PC: &str = tr_const!("How the next call listens: by itself, or while you hold the button");
pub(super) const CALL_MODE_WORDS: &str = "call hands free hold talk push to talk wave voice start";
/// The row of the recognition that stays on the computer (`voice.on_device`): its name cannot say what it keeps, so its line is drawn. The Mac's words are these, and a PC's are `On this PC`
/// and the line beside it (`device_title`, `device_about`), which are also the name that the words of a language that Windows cannot hear here give the setting.
pub(super) const DEVICE_TITLE: &str = tr_const!("On this Mac");
pub(super) const DEVICE_ABOUT: &str = tr_const!("Your voice stays here if the language is installed");
const DEVICE_ABOUT_PC: &str = tr_const!("Turned on, your voice never leaves this PC. Turned off, a language it cannot hear may go online, after your yes");
pub(super) const DEVICE_WORDS: &str = "offline privacy on device recognize recognise local private";
/// The row of the second try at a talk that failed (`voice.keep_failed`): off, drawn only where a recognizer that runs on this computer is there to hear the sound again (`local_speech_shown`), and
/// said in the words of what it does with the sound: how long, and where.
pub(super) const KEEP_TITLE: &str = tr_const!("Retry failed dictation");
pub(super) const KEEP_ABOUT: &str = tr_const!("Keeps the sound for two minutes, in memory only, to hear it again here");
pub(super) const KEEP_WORDS: &str = "retry again failed error repeat try second sound audio memory keep";
/// The row of the microphone: the Mac chooses it in its Sound settings, and the row is the door to that pane. Its line is drawn, since a button that says `Open sound settings` does not say why.
pub(super) const MICROPHONE_TITLE: &str = tr_const!("Microphone input");
/// The line under the title of the row of the language, which is drawn for the same reason.
pub(super) const LANGUAGE_TITLE: &str = tr_const!("Language");
/// The line under the switch of the page: on a Mac the key types the words in a pane, on a PC it talks in the conversation of a Thread and types nowhere.
const MAIN_ABOUT: &str = tr_const!("Hold the key, speak, let go: the words are typed in the pane");
const MAIN_ABOUT_PC: &str = tr_const!("Talk to an agent in a Thread: hold the button of its call. Typing the words into a pane is not available on Windows");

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
    let program = match health.program {
        ProgramHealth::Ready => tr!("Ready"),
        ProgramHealth::Missing => tr!("Missing"),
        ProgramHealth::Unsupported | ProgramHealth::SystemTooOld | ProgramHealth::SystemUnknown => tr!("Unavailable"),
        _ => tr!("Needs attention"),
    };
    let model = match health.model {
        ModelHealth::Installed => tr!("Ready"),
        ModelHealth::Partial { .. } => tr!("Incomplete"),
        ModelHealth::Missing => tr!("Missing"),
        _ => tr!("Needs attention"),
    };
    tr_f!("Engine {program} · Notices {ready}/{total} · Parakeet {model} · Piper {verified} verified, {partial} incomplete, {bad} damaged",
        program = program, ready = health.notices_ready, total = health.notices_total, model = model,
        verified = health.verified, partial = health.incomplete, bad = health.tampered)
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
        if self.page != Page::Dictation || cfg!(test) || crate::flavour::offscreen() { return }
        self.inspect_voice_health(cx);
        // Watch only the in-memory state while this page is open. Never hash assets on a timer.
        let mut last = runtime();
        self.voice_runtime_watch = Some(cx.spawn(async move |view, cx| {
            loop {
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

    /// The page: `Dictation` and, when it is on, its key, what the system says of the microphone when it is not yes, the language, the microphone and the voice that reads a reply (its pace and a
    /// sample), the card that tries them, and behind `More` what is set once: how the key is held, the Return after the words, the voice that stays on the computer, and which spoken words send (a
    /// block of its own, `send_words_row.rs`). On Windows the rows that only typed dictation reads, and the key, are not drawn (`mac_only::ABSENT`; the entries of the search say the same,
    /// `searchable_of`).
    pub(super) fn dictation_items(&self, window: &Window, cx: &mut Context<Self>) -> Vec<Item> {
        let voice = &self.config.voice;
        let told = Some((SharedString::from(tr!(main_about())), self.theme.text_dim));
        let main = self.row_told(tr!("Dictation"), told, "voice talk microphone speech", self.switch("dictation", voice.enabled, Pick::Dictation, cx));
        let main = calm::drawn(vec![main]);
        let on = voice.enabled;
        let mut items = main;
        items.extend(calm::dependents(on, || self.dictation_rows(cx)));
        if !on {
            let languages = self.choices("voice-language", language_options(&voice.language), voice.language.clone(), Pick::DictationLanguage, cx);
            items.push(self.calm_row(calm::Row::new(LANGUAGE_TITLE).hint(LANGUAGE_DETAIL).words(LANGUAGE_WORDS), languages));
            if cfg!(any(target_os = "macos", windows)) { items.push(self.speech_service_row(cx)); }
            items.push(self.reply_engine_row(cx));
            #[cfg(target_os = "macos")]
            items.push(self.piper_files_row(cx));
            items.extend(self.speech_rows(cx));
            if cfg!(target_os = "macos") { items.push(self.subscription_voice_row(cx)); }
        }
        if on {
            // The recognizer that runs on this computer, where one is offered, chosen or has a model on the disk: nothing else is drawn for it.
            items.extend(self.local_speech_items(cx));
            if self.local_speech_shown() {
                items.push(self.voice_health_row(cx));
            }
            // A card that tries the microphone, the language and the recognizer before they are trusted in a Thread: a Mac's recognizer hears it, and so do the recognizers that Windows lists.
            if dictation_test::offered() {
                items.extend(self.dictation_test_items(cx));
            }
            let more = self.dictation_more(window, cx);
            items.push(self.calm_more(calm::MoreFold { id: MORE_ID }, more, cx));
        }
        if cfg!(any(target_os = "macos", windows)) { items.extend(self.voice_model_rows(window, cx)); }
        items
    }

    /// The rows under the switch: the key, what the system says of the microphone (only when it is not yes), the language and the microphone.
    fn dictation_rows(&self, cx: &mut Context<Self>) -> Vec<Item> {
        let voice = &self.config.voice;
        // The key is not made where the page is a PC's: no key of the system reaches a conversation there, and a control that is not drawn leaves nothing of the Tab key behind it.
        let mut rows = if mac_only::hides_rows() {
            Vec::new()
        } else {
            calm::calmed_all(vec![self.row_told(
                shortcut_name(Shortcut::Dictation),
                self.shortcut_detail(Shortcut::Dictation, ""),
                "hotkey global voice talk microphone speech",
                self.shortcut(Shortcut::Dictation, cx),
            )])
        };
        // What the system says is told when it is not yes, and it is told in words: the row stands where the person looks first.
        rows.splice(0..0, calm::drawn(self.access_row(cx).into_iter().collect()));
        let languages = self.choices("voice-language", language_options(&voice.language), voice.language.clone(), Pick::DictationLanguage, cx);
        // The system chooses the microphone, in its Sound settings: the row is the way there (nothing is written, and nothing is asked of the system).
        let input_door = named(
            widgets::button("voice-input-open", tr!("Open sound settings"), Kind::Secondary, self.theme)
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.open_pane(input_pane(), cx))),
            || "voice-input-open".to_string(),
        );
        rows.push(self.calm_row(calm::Row::new(LANGUAGE_TITLE).hint(LANGUAGE_DETAIL).words(LANGUAGE_WORDS), languages));
        rows.push(self.calm_row(calm::Row::new(MICROPHONE_TITLE).hint(INPUT_DETAIL).words(INPUT_WORDS), input_door));
        // The voice that reads a reply and its pace stand with the language and the microphone: one place for what a spoken conversation is set by.
        if cfg!(any(target_os = "macos", windows)) { rows.push(self.speech_service_row(cx)); }
        rows.push(self.reply_engine_row(cx));
        #[cfg(target_os = "macos")]
        rows.push(self.piper_files_row(cx));
        rows.extend(self.speech_rows(cx));
        if cfg!(target_os = "macos") { rows.push(self.subscription_voice_row(cx)); }
        rows
    }

    /// What is behind `More`: how the key is held, the Return after the words, how the next call begins, the voice that stays on the computer, and which spoken words send (a block of its own, `send_words_row.rs`) and the corrected words (`voice_terms_page.rs`). The three
    /// that only typed dictation reads are not made where the page is a PC's: a control that is not drawn leaves nothing of the Tab key behind it.
    fn dictation_more(&self, window: &Window, cx: &mut Context<Self>) -> Vec<Item> {
        let voice = &self.config.voice;
        let typed = !mac_only::hides_rows();
        let mut rows = Vec::new();
        if typed {
            let voice_mode = self.segments(
                "voice-mode",
                &[(tr!("Hold"), config::VoiceMode::Hold), (tr!("Toggle"), config::VoiceMode::Toggle), (tr!("Auto"), config::VoiceMode::Auto)],
                voice.mode,
                Pick::DictationMode,
                cx,
            );
            let voice_send = self.switch("voice-send", voice.send, Pick::DictationSend, cx);
            rows.extend(calm::calmed_all(vec![
                self.row(tr!(KEY_MODE_TITLE), "", KEY_MODE_WORDS, voice_mode),
                self.row(tr!(SEND_TITLE), tr!(page_words::SENDS_DICTATED), SEND_WORDS, voice_send),
            ]));
        }
        // How a call begins stands with the key and the Return, and a PC has it too: the recognizers of Windows hear a call, and its button is held (or not) by the way that is chosen here.
        let call_mode = self.segments_said(
            "voice-call-mode",
            &[(tr_const!("Hands-free"), config::CallMode::HandsFree), (tr_const!("Hold to talk"), config::CallMode::Hold)],
            voice.call_mode,
            Pick::CallMode,
            cx,
        );
        rows.push(self.calm_row(calm::Row::new(CALL_MODE_TITLE).hint(call_mode_about()).words(CALL_MODE_WORDS), call_mode));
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
        rows
    }
}
