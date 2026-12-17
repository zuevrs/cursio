//! The Dictation page of the settings, in the calm shape (`calm.rs`): the switch, its key, the language and the microphone stand before the fold, and what a person sets once (how the key
//! works, whether Return is pressed after the words, whether the voice stays on the Mac, and the words that send) is behind `More`. When the switch is off nothing stands under it
//! (`calm::dependents`): a key, a language and a microphone of a thing that is off were rows that could do nothing.

use super::*;

/// The fold of the page. Its name to the scripts is `settings-advanced-dictation-more`, and the settings keep it open from one opening to the next.
pub(super) const MORE_ID: &str = "dictation-more";

/// The row of how the key is held (`voice.mode`), and the words that find it.
pub(super) const KEY_MODE_TITLE: &str = tr_const!("Key mode");
pub(super) const KEY_MODE_WORDS: &str = "hold toggle push to talk press mode tap";
/// The row of the Return that is pressed after the words (`voice.send`).
pub(super) const SEND_TITLE: &str = tr_const!("Send with Return");
pub(super) const SEND_WORDS: &str = "enter send submit return press after the words";
/// The row of the recognition that stays on the Mac (`voice.on_device`): its name cannot say what it keeps, so its line is drawn.
pub(super) const DEVICE_TITLE: &str = tr_const!("On this Mac");
pub(super) const DEVICE_ABOUT: &str = tr_const!("Your voice stays here if the language is installed");
pub(super) const DEVICE_WORDS: &str = "offline privacy on device recognize recognise local private";
/// The row of the microphone: the Mac chooses it in its Sound settings, and the row is the door to that pane. Its line is drawn, since a button that says `Open sound settings` does not say why.
pub(super) const MICROPHONE_TITLE: &str = tr_const!("Microphone input");
/// The line under the title of the row of the language, which is drawn for the same reason.
pub(super) const LANGUAGE_TITLE: &str = tr_const!("Language");

impl SettingsView {
    /// The page: `Dictation` and, when it is on and this is a Mac, its key, what macOS says of the microphone when it is not yes, the language, the microphone and the voice that reads a reply (its pace and a sample); behind `More` the four that
    /// are set once. On Windows the page is the one row with its line in place of the switch, and no key, mode or language under it would do anything (`mac_only`; the entries of the search
    /// say the same, `searchable_of`).
    pub(super) fn dictation_items(&self, window: &Window, cx: &mut Context<Self>) -> Vec<Item> {
        let voice = &self.config.voice;
        let told = Some((SharedString::from(tr!("Hold the key, speak, let go: the words are typed in the pane")), self.theme.text_dim));
        let main = self.row_mac_only(mac_only::MacOnly::Dictation, told, "voice talk microphone speech", || {
            self.switch("dictation", voice.enabled, Pick::Dictation, cx)
        });
        let main = calm::drawn(vec![main]);
        let on = voice.enabled && !mac_only::windows_here();
        let mut items = main;
        items.extend(calm::dependents(on, || self.dictation_rows(cx)));
        if on {
            // The recognizer that runs on this computer, where one is offered, chosen or has a model on the disk: nothing else is drawn for it.
            items.extend(self.local_speech_items(cx));
            // A card that tries the microphone, the language and the recognizer before they are trusted in a Thread; a Mac has the recognizer, no other system here has one.
            if dictation_test::offered() {
                items.extend(self.dictation_test_items(cx));
            }
            let more = self.dictation_more(window, cx);
            items.push(self.calm_more(calm::MoreFold { id: MORE_ID }, more, cx));
        }
        items
    }

    /// The rows under the switch: the key, what macOS says of the microphone (only when it is not yes), the language and the microphone.
    fn dictation_rows(&self, cx: &mut Context<Self>) -> Vec<Item> {
        let voice = &self.config.voice;
        let mut rows = calm::calmed_all(vec![self.row_told(
            shortcut_name(Shortcut::Dictation),
            self.shortcut_detail(Shortcut::Dictation, ""),
            "hotkey global voice talk microphone speech",
            self.shortcut(Shortcut::Dictation, cx),
        )]);
        // What macOS says is told when it is not yes, and it is told in words: the row stands where the person looks first.
        rows.splice(0..0, calm::drawn(self.access_row(cx).into_iter().collect()));
        let languages = {
            let mut options: Vec<(SharedString, String)> =
                LANGUAGES.iter().map(|(label, code)| (SharedString::from(tr!(*label)), code.to_string())).collect();
            // A language that was written in the file is shown as it is.
            if !options.iter().any(|(_, code)| *code == voice.language) {
                options.push((SharedString::from(voice.language.clone()), voice.language.clone()));
            }
            self.choices("voice-language", options, voice.language.clone(), Pick::DictationLanguage, cx)
        };
        // The Mac chooses the microphone, in its Sound settings: the row is the way there (nothing is written, and nothing is asked of the Mac).
        let input_door = named(
            widgets::button("voice-input-open", tr!("Open sound settings"), Kind::Secondary, self.theme)
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.open_pane(crate::screen::SOUND_PANE, cx))),
            || "voice-input-open".to_string(),
        );
        rows.push(self.calm_row(calm::Row::new(LANGUAGE_TITLE).hint(LANGUAGE_DETAIL).words(LANGUAGE_WORDS), languages));
        rows.push(self.calm_row(calm::Row::new(MICROPHONE_TITLE).hint(INPUT_DETAIL).words(INPUT_WORDS), input_door));
        // The voice that reads a reply and its pace stand with the language and the microphone: one place for what a spoken conversation is set by.
        rows.extend(self.speech_rows(cx));
        rows
    }

    /// What is behind `More`: how the key is held, the Return after the words, the voice that stays on the Mac, and which spoken words send (a block of its own, `send_words_row.rs`).
    fn dictation_more(&self, window: &Window, cx: &mut Context<Self>) -> Vec<Item> {
        let voice = &self.config.voice;
        let voice_mode = self.segments(
            "voice-mode",
            &[(tr!("Hold"), config::VoiceMode::Hold), (tr!("Toggle"), config::VoiceMode::Toggle)],
            voice.mode,
            Pick::DictationMode,
            cx,
        );
        let voice_send = self.switch("voice-send", voice.send, Pick::DictationSend, cx);
        let voice_device = self.switch("voice-device", voice.on_device, Pick::DictationOnDevice, cx);
        let mut rows = calm::calmed_all(vec![
            self.row(tr!(KEY_MODE_TITLE), "", KEY_MODE_WORDS, voice_mode),
            self.row(tr!(SEND_TITLE), tr!(page_words::SENDS_DICTATED), SEND_WORDS, voice_send),
        ]);
        rows.push(self.calm_row(calm::Row::new(DEVICE_TITLE).hint(DEVICE_ABOUT).words(DEVICE_WORDS), voice_device));
        rows.push(self.send_words_row(window, cx));
        rows
    }
}
