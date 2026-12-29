//! The list of corrected words on the Dictation page (`[[voice_term]]`, `config::voice_terms`): one line for each entry that is kept, with the words that dictation heard, the words typed in their place and where
//! they are used, found by a search; a press on a line opens it to change the two sets of words or to take the entry out; and what was done last has `Undo` over the list, which writes what the file said
//! before (`TermEdit::undone`) and stands until the next change. An entry is written the way every other pick of the page is (`Pick::VoiceTerm`, the shell's one door to the file), held to the rule that the
//! reader of the file holds (`voice_terms::admit`): what the rule would refuse is said in the hint of the line and not written. What a press changes in the block (the line that stays open or shuts, the
//! `Undo` that is offered or used up) is changed once the file has taken it (`voice_terms_saved`), and a write that is refused leaves the block, the typed words and the way back from the change before as they
//! were (`voice_terms_refused`, `voice_terms_undo`). An `Undo` is weighed against the file first, so that it never writes over what another hand wrote for the same words. Where the project of an entry is, and the computer it is on, is not changed here: an entry is moved by taking it out and keeping it again from the Thread
//! where the words were said. The words of a person are shown, and never sent anywhere.

use super::diagnostics_page::kept;
use super::voice_terms_undo::{Back, Held};
use super::*;
use crate::config::voice_terms::{admit, same_place, same_words, Admitted, Refusal, VoiceTerm};
use crate::config_edit::Change;
use crate::dictation::terms::book;
use crate::dictation::terms::learn::refusal_words;

/// The name of the block, and what a search finds it by.
pub(super) const TERMS_TITLE: &str = tr_const!("Corrected words");
pub(super) const TERMS_WORDS: &str = "dictation voice corrected words heard spelling name vocabulary dictionary replace term terms project";
/// What stands in the block while there is no entry.
const NONE_YET: &str = tr_const!("None yet: put a dictated word right in a Thread and Cursio offers to keep it");

/// What the block keeps while the page is open.
pub(super) struct Terms {
    /// The search over the list.
    pub(super) search: Entity<Field>,
    /// The words heard and the words typed, of the line that is open.
    pub(super) heard: Entity<Field>,
    pub(super) text: Entity<Field>,
    /// The line that is open, and the way back from the last change that was written.
    pub(super) held: Held,
    piper: std::cell::RefCell<routing::Check>,
    _listening: Vec<Subscription>,
}

impl Terms {
    pub(super) fn new(theme: Theme, window: &mut Window, cx: &mut Context<SettingsView>) -> Self {
        let search = cx.new(|cx| Field::new(tr!("Find corrected words"), theme, 13.0, window, cx));
        let heard = cx.new(|cx| Field::new(tr!("Words heard"), theme, 13.0, window, cx));
        let text = cx.new(|cx| Field::new(tr!("Words to type"), theme, 13.0, window, cx));
        let listening = [&search, &heard, &text].into_iter().map(|field| cx.subscribe(field, |_, _, _: &FieldEvent, cx| cx.notify())).collect();
        Terms { search, heard, text, piper: Default::default(), held: Held::default(), _listening: listening }
    }

    /// The fields of the block, for the colours that turn with the theme and for the keyboard to be looked for in.
    pub(super) fn fields(&self) -> [&Entity<Field>; 3] {
        [&self.search, &self.heard, &self.text]
    }

    /// Whether the keyboard is in one of the fields of the block.
    pub(super) fn has_keyboard(&self, window: &Window, cx: &gpui_kit::App) -> bool {
        self.fields().into_iter().any(|field| field.read(cx).focus.is_focused(window))
    }

    /// Whether the keyboard is in one of the two fields of the line that is open, and not in the search.
    pub(super) fn editing(&self, window: &Window, cx: &gpui_kit::App) -> bool {
        [&self.heard, &self.text].into_iter().any(|field| field.read(cx).focus.is_focused(window))
    }
}

impl SettingsView {
    /// Where an entry is used, in the words of the page: every project, or the project by the name the window gives it, and the computer when it is not this one.
    fn voice_term_place(&self, term: &VoiceTerm) -> String {
        match (&term.project, &term.machine) {
            (None, _) => tr!("All projects").to_string(),
            (Some(folder), None) => self.config.project_label(std::path::Path::new(folder)),
            (Some(folder), Some(machine)) => format!("{} \u{b7} {machine}", self.config.project_label(std::path::Path::new(folder))),
        }
    }

    /// The block: the way back from the last change, the search where there is a list to search, and the list, or the line that says what it is for while there is none.
    pub(super) fn voice_terms_items(&self, window: &Window, cx: &mut Context<Self>) -> Vec<Item> {
        let terms = &self.config.voice_terms;
        let mut items = Vec::new();
        if let Some(undo) = &self.voice_terms.held.undo {
            let button = named(
                widgets::button("voice-term-undo", tr!("Undo"), Kind::Quiet, self.theme).on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.undo_voice_term(cx))),
                || "voice-term-undo".to_string(),
            );
            items.push(drawn(self.row_told(kept(&undo.said), None, TERMS_WORDS, button)));
        }
        let add = named(widgets::button("voice-term-add", tr!("Add"), Kind::Secondary, self.theme)
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                if this.voice_terms.held.open.as_ref().is_none_or(|term| !term.heard.is_empty()) {
                    this.toggle_voice_term(VoiceTerm { heard: String::new(), text: String::new(), project: None, machine: None }, window, cx);
                }
                window.focus(&this.voice_terms.heard.read(cx).focus.clone(), cx);
            })), || "voice-term-add".to_string());
        items.push(drawn(self.row_told(tr!("All projects"), None, TERMS_WORDS, add)));
        if let Some(term) = self.voice_terms.held.open.as_ref().filter(|term| term.heard.is_empty()) {
            items.push(Item::Block { label: "", #[cfg(test)] words: "", body: self.voice_term_detail(term, window, cx).into_any_element() });
        }
        if terms.is_empty() {
            let line = div().w_full().px(px(controls::MD)).py(px(controls::SM)).text_size(px(13.0)).text_color(self.theme.text_dim).child(tr!(NONE_YET));
            items.push(Item::Block { label: tr!(TERMS_TITLE), #[cfg(test)] words: TERMS_WORDS, body: named(line, || "voice-terms-none".to_string()).into_any_element() });
            return items;
        }
        let query = self.voice_terms.search.read(cx).text().to_string();
        let found = book::find(terms, &query, |term| self.voice_term_place(term));
        let lines: Vec<calm::ListLine> = found
            .iter()
            .filter_map(|&at| terms.get(at).map(|term| self.voice_term_line(at, term, window, cx)))
            .collect();
        let search = self.text_box("voice-terms-search", &self.voice_terms.search, false, window, cx).flex_1().min_w_0();
        let none_found = lines.is_empty().then(|| {
            named(div().w_full().px(px(controls::XS)).text_size(px(12.5)).text_color(self.theme.text_dim).child(tr!("No corrected word matches")), || "voice-terms-no-match".to_string())
        });
        let head = div().w_full().flex().flex_col().gap(px(controls::XS)).child(div().w_full().flex().items_center().child(search)).children(none_found);
        // While the list is drawn it is what a search of the page lists by the name, and the search over it has none, so that the page is not listed twice; with no line to show the block is the one listed.
        let alone = lines.is_empty();
        items.push(Item::Block {
            label: if alone { tr!(TERMS_TITLE) } else { "" },
            #[cfg(test)]
            words: if alone { TERMS_WORDS } else { "" },
            body: head.into_any_element(),
        });
        if !lines.is_empty() {
            items.push(self.calm_list(tr!(TERMS_TITLE), TERMS_WORDS, lines));
        }
        items
    }

    /// One entry: the words heard and the words typed in their place, where it is used under them, and the chevron that says whether the line is open.
    fn voice_term_line(&self, at: usize, term: &VoiceTerm, window: &Window, cx: &mut Context<Self>) -> calm::ListLine {
        let theme = self.theme;
        let open = self.voice_terms.held.open.as_ref().is_some_and(|held| same_words(held, term) && same_place(held, term));
        let title = kept(&format!("{} \u{2192} {}", term.heard, term.text));
        let place = self.voice_term_place(term);
        let control = div().flex_none().flex().items_center().child(glyph(if open { assets::CHEVRON_UP } else { assets::CHEVRON_DOWN }, controls::ICON, theme.text_faint));
        let (this, target) = (cx.entity(), term.clone());
        let flip: Flip = Rc::new(move |_: &ClickEvent, window: &mut Window, cx: &mut gpui_kit::App| {
            let target = target.clone();
            this.update(cx, |this, cx| this.toggle_voice_term(target, window, cx))
        });
        let row = match drawn(self.row_told(title, Some((SharedString::from(calm::cut_hint(&place)), theme.text_dim)), TERMS_WORDS, control)) {
            Item::Row(row) => Item::Row(super::Row { calm: true, flip: Some(flip), ..row }),
            other => other,
        };
        let under = open.then(|| named(self.voice_term_detail(term, window, cx), move || format!("voice-term-detail-{at}")).into_any_element());
        calm::ListLine::new(row).probe(format!("voice-term-line-{at}")).under(under)
    }

    /// What stands under an open line: the two sets of words, with `Reset` and `Use` inside the field of the words to type, what is wrong with them as the line under the first, and `Remove`.
    fn voice_term_detail(&self, term: &VoiceTerm, window: &Window, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let typed = self.voice_term_typed(term, cx);
        let adding = term.heard.is_empty();
        let fault = self.voice_term_fault(term, &typed).err().filter(|_| !adding || !typed.heard.is_empty() || !typed.text.is_empty());
        let live = fault.is_none() && (typed.heard != term.heard || typed.text != term.text);
        let acts = vec![
            self.form_act("voice-term-reset", tr!("Reset"), form::Act::Reset, false, Self::reset_voice_term, cx),
            self.form_act("voice-term-use", tr!("Use"), form::Act::Use, live, Self::use_voice_term, cx),
        ];
        let heard_well = self.form_well("voice-term-heard", &self.voice_terms.heard, fault.is_some(), Vec::new(), window, cx);
        let text_well = self.form_well("voice-term-text", &self.voice_terms.text, fault.is_some(), acts, window, cx);
        let hint = fault.map(|why| (refusal_words(why).to_string(), theme.danger));
        let original = term.clone();
        let remove = named(
            widgets::button("voice-term-remove", if adding { tr!("Cancel") } else { tr!("Remove") }, Kind::Quiet, theme)
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    if this.voice_terms.held.open.as_ref() != Some(&original) { return }
                    if adding {
                        this.voice_terms.held.open = None;
                        cx.notify();
                    } else {
                        this.remove_voice_term(cx);
                    }
                })),
            || "voice-term-remove".to_string(),
        );
        div()
            .flex_none()
            .flex()
            .flex_col()
            .pb(px(controls::MD))
            .child(self.field_line("voice-term-heard-row", self.field_row(tr!("Words heard"), hint, TERMS_WORDS, heard_well)))
            .child(self.field_line("voice-term-text-row", self.field_row(tr!("Words to type"), None, TERMS_WORDS, text_well)))
            .child(div().px(px(controls::MD)).flex().child(remove))
    }

    /// The entry as the two fields say it now, in the place of the entry that is open.
    fn voice_term_typed(&self, term: &VoiceTerm, cx: &gpui_kit::App) -> VoiceTerm {
        VoiceTerm { heard: self.voice_terms.heard.read(cx).text().trim().to_string(), text: self.voice_terms.text.read(cx).text().trim().to_string(), ..term.clone() }
    }

    /// Whether the reader of the file would keep `now` in the place of `was`: the entry as it would be kept, or the reason that it is not. It is held against the other entries and not against itself.
    fn voice_term_fault(&self, was: &VoiceTerm, now: &VoiceTerm) -> Result<VoiceTerm, Refusal> {
        let others: Vec<VoiceTerm> = self.config.voice_terms.iter().filter(|one| !(same_words(one, was) && same_place(one, was))).cloned().collect();
        match admit(&others, now.clone(), &self.config.voice.send_words)? {
            Admitted::New(kept) => Ok(kept),
            Admitted::Held => Err(Refusal::Conflict),
        }
    }

    /// A press on a line: it opens, with its words in the two fields, or it shuts if it was the one that was open.
    fn toggle_voice_term(&mut self, term: VoiceTerm, window: &mut Window, cx: &mut Context<Self>) {
        let shut = self.voice_terms.held.open.as_ref().is_some_and(|held| same_words(held, &term) && same_place(held, &term));
        if shut {
            self.voice_terms.held.open = None;
        } else {
            self.voice_terms.heard.update(cx, |field, cx| field.preset(&term.heard, window, cx));
            self.voice_terms.text.update(cx, |field, cx| field.preset(&term.text, window, cx));
            self.voice_terms.held.open = Some(term);
        }
        cx.notify();
    }

    /// `Reset`: the two fields say what the entry says.
    fn reset_voice_term(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(term) = self.voice_terms.held.open.clone() else { return };
        self.voice_terms.heard.update(cx, |field, cx| field.preset(&term.heard, window, cx));
        self.voice_terms.text.update(cx, |field, cx| field.preset(&term.text, window, cx));
        cx.notify();
    }

    /// `Use` (or Return in a field): the entry says what the two fields say, if the reader of the file would keep that. The change is the way back that `Undo` has once the file has taken it; a write that
    /// is refused leaves the line open on the entry as the file has it, the two fields as they were typed, and the way back from the change before.
    pub(super) fn use_voice_term(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(was) = self.voice_terms.held.open.clone() else { return };
        let typed = self.voice_term_typed(&was, cx);
        if typed.heard == was.heard && typed.text == was.text {
            return;
        }
        let Ok(now) = self.voice_term_fault(&was, &typed) else { return };
        let said = tr_f!("Changed to {text} for {heard}", text = now.text, heard = now.heard);
        let edit = if was.heard.is_empty() {
            self.voice_terms.held.add(now, said)
        } else {
            self.voice_terms.held.change(was, now, said)
        };
        window.focus(&self.focus, cx);
        self.pick(Pick::VoiceTerm(edit), cx);
    }

    /// `Remove`: the entry is taken out of the list, and `Undo` puts it back. The line shuts once the file has taken it, and stays open where the write is refused.
    fn remove_voice_term(&mut self, cx: &mut Context<Self>) {
        let Some(term) = self.voice_terms.held.open.clone() else { return };
        let said = tr_f!("Took out {text} for {heard}", text = term.text, heard = term.heard);
        let edit = self.voice_terms.held.take_out(term, said);
        self.pick(Pick::VoiceTerm(edit), cx);
    }

    /// `Undo`: the list is as it was before the last change made here. It is weighed against the file as it is now, as the `Undo` of the strip is (`changed::settings_text`): where another hand or another
    /// window wrote other words for the same words and place since, the way back is not taken, what the file says is not written over, and the strip says so in the words it has for it. It is used up once
    /// the file has taken it, so that a write that is refused can be asked again by the same press.
    fn undo_voice_term(&mut self, cx: &mut Context<Self>) {
        let in_file = Config::parse_keeping_the_good_keys(&changed::settings_text()).ok().map(|(config, _)| config.voice_terms);
        match self.voice_terms.held.put_back(in_file.as_deref()) {
            Back::Nothing => {}
            Back::Moved(heard) => self.changed_kept(heard, cx),
            Back::Ask(edit) => {
                self.pick(Pick::VoiceTerm(edit), cx);
                cx.notify();
            }
        }
    }

    /// The writer took a save: if it is what the block asked for, the block is as the press said it would be (the line open on the entry that is written, or shut; the way back that is offered, or used up).
    /// Told by `saved`, which the shell calls for the view whose choice the save was and never for a save that failed.
    pub(super) fn voice_terms_saved(&mut self, changes: &[Change]) {
        let edits = changes.iter().filter_map(|change| match change {
            Change::VoiceTerm(edit) => Some(edit),
            _ => None,
        });
        self.voice_terms.held.written(edits);
    }

    /// The writer refused a save: what the block asked for is not written, so the line, the typed words and the way back stay as they were, and the same press asks again. Told by `fail`.
    pub(super) fn voice_terms_refused(&mut self) {
        self.voice_terms.held.refused();
    }

    /// What a script reads of the block: how many entries there are, the one that is open, what is wrong with what is typed in it and what the last change says.
    pub(super) fn voice_terms_describe(&self, cx: &gpui_kit::App) -> String {
        let mut out = format!("  corrected words: {} kept\n", self.config.voice_terms.len());
        if let Some(term) = &self.voice_terms.held.open {
            out.push_str(&format!("    open: {:?} -> {:?} ({})\n", term.heard, term.text, self.voice_term_place(term)));
            if let Err(why) = self.voice_term_fault(term, &self.voice_term_typed(term, cx)) {
                out.push_str(&format!("    refused: {}\n", refusal_words(why)));
            }
        }
        if let Some(undo) = &self.voice_terms.held.undo {
            out.push_str(&format!("    undo: {}\n", undo.said));
        }
        out
    }

    /// Types into the fields of the block, each in place of what was there. Only the window tests type into them: no script step names them, so they are not built into the app (a method
    /// nobody calls there is a fault of `clippy -D warnings`).
    #[cfg(all(test, feature = "offscreen"))]
    pub fn type_voice_term(&mut self, search: Option<&str>, heard: Option<&str>, text: Option<&str>, window: &mut Window, cx: &mut Context<Self>) {
        for (field, words) in [(&self.voice_terms.search, search), (&self.voice_terms.heard, heard), (&self.voice_terms.text, text)] {
            if let Some(words) = words {
                field.update(cx, |field, cx| {
                    field.clear(window, cx);
                    field.type_text(words, window, cx);
                });
            }
        }
    }
}

pub(crate) mod engine;
mod routing;

pub(crate) fn reply_engine(voice: &config::VoiceConfig) -> engine::Engine {
    let model = crate::speech::providers::packs::selected(&voice.piper_model);
    engine::engine(cfg!(target_os = "macos"), voice.piper_disabled, &voice.piper_binary, &model)
}

#[cfg(target_os = "macos")]
fn check_local_files(binary: &str, model: &str) -> routing::Files {
    use crate::voice::turns::{piper_model, piper_program, sample_rate};
    let path = crate::speech::providers::packs::selected(model);
    routing::inspect(binary, &path, |path| piper_program(path.as_ref()), |path| piper_model(path.as_ref()),
        |path| sample_rate(path.as_ref()).is_some())
}

#[cfg(not(target_os = "macos"))]
fn check_local_files(_: &str, _: &str) -> routing::Files {
    routing::Files::MissingProgram
}

pub(crate) fn local_voice_ready(binary: &str, model: &str) -> bool {
    check_local_files(binary, model) == routing::Files::Ready
}

pub(super) const SERVICE_TITLE: &str = tr_const!("Local speech service");
pub(super) const ENGINE_TITLE: &str = tr_const!("Reading and reply engine");
pub(super) const ENGINE_WORDS: &str = "call reply speech voice engine synthesis tts system local piper subscription";

impl SettingsView {
    pub(super) fn speech_service_row(&self, cx: &mut Context<Self>) -> Item {
        let voice = &self.config.voice;
        let hint = if voice.speech_service_port == 0 || voice.speech_service_model.trim().is_empty() || voice.speech_service_voice.trim().is_empty() {
            tr!("Set speech_service_port, speech_service_model and speech_service_voice in [voice] before enabling").to_string()
        } else {
            let port = voice.speech_service_port;
            if reply_engine(voice) == engine::Engine::System || cfg!(windows) {
                tr_f!("Send replies in new calls to 127.0.0.1:{port} for speech. Turning off stops speech and restores System", port = port)
            } else {
                tr_f!("Send replies in new calls to 127.0.0.1:{port} for speech. Turn off to stop and return to Piper, or select System afterward", port = port)
            }
        };
        let told = Some((SharedString::from(hint), self.theme.text_dim));
        self.row_told(tr!(SERVICE_TITLE), told, ENGINE_WORDS, self.switch("voice-speech-service", voice.speech_service_enabled, Pick::SpeechService, cx))
    }

    pub(super) fn reset_piper_check(&self) {
        *self.voice_terms.piper.borrow_mut() = routing::Check::default();
    }

    fn piper_files(&self, cx: &mut Context<Self>) -> routing::Files {
        use routing::Files;
        let voice = &self.config.voice;
        let mut check = self.voice_terms.piper.borrow_mut();
        if voice.piper_binary.is_empty() || voice.piper_model.is_empty() {
            *check = routing::Check::default();
        }
        if let Some(result) = check.status(&voice.piper_binary, &voice.piper_model) {
            return result;
        }
        let paths = std::sync::Arc::new((voice.piper_binary.clone(), voice.piper_model.clone()));
        check.begin(paths.clone());
        let work = cx.background_executor().spawn(async move {
            let result = check_local_files(&paths.0, &paths.1);
            (paths, result)
        });
        cx.spawn(async move |this, cx| {
            let (paths, result) = work.await;
            let _ = this.update(cx, |this, cx| {
                if this.voice_terms.piper.borrow_mut().finish(&paths, result) {
                    cx.notify();
                }
            });
        }).detach();
        Files::Checking
    }

    pub(super) fn reply_engine_row(&self, cx: &mut Context<Self>) -> Item {
        use engine::Engine;
        use routing::Files;
        let voice = &self.config.voice;
        let state = reply_engine(voice);
        let files = if cfg!(target_os = "macos") { Some(self.piper_files(cx)) } else { None };
        let service = cfg!(any(target_os = "macos", windows)) && voice.speech_service_enabled;
        let hint = match files {
            Some(Files::MissingProgram) if voice.piper_model.is_empty() => tr!("Choose a program and model to use Piper"),
            Some(Files::MissingProgram) => tr!("Model saved. Choose the Piper program, then select Piper"),
            Some(Files::MissingModel) => tr!("Choose a model file or use a voice pack, then select Piper"),
            Some(Files::Checking) => tr!("Checking Piper files…"),
            Some(Files::Program) => tr!("Choose a local Piper program with execute permission"),
            Some(Files::Model) => tr!("Choose a nonempty local .onnx file or replace the voice pack"),
            Some(Files::Metadata) => tr!("Restore the matching .onnx.json file with a valid audio sample rate"),
            Some(Files::Ready) if state == Engine::System => tr!("System is active. Select Piper to try the saved model"),
            Some(Files::Ready) => tr!("Piper is active. System restores your installed voice"),
            None if state == Engine::Unsupported => tr!("Piper requires macOS. Select System to use installed voices"),
            None => tr!("System reads replies aloud"),
        };
        use super::speech_rows::{RealtimeHint, realtime_hint};
        let (route, refused) = match realtime_hint(voice) {
            RealtimeHint::Detail(hint, warn) => (hint, warn),
            RealtimeHint::Live if service => (tr!("Try and Read aloud only. Calls use the service or the direct model’s voice").to_string(), false),
            RealtimeHint::Live => (tr!("Try, Read aloud and spoken replies. Direct calls use the model’s voice").to_string(), false),
            RealtimeHint::Off if service => (tr!("Try and Read aloud only. The local service speaks call replies").to_string(), false),
            RealtimeHint::Off => (tr!("Try, Read aloud and spoken replies. Dictation uses speech recognition").to_string(), false),
        };
        let mut control = div().flex().flex_wrap().items_center().gap(px(controls::SM));
        if files == Some(Files::Ready) {
            control = control.child(self.segments_said("voice-engine", &[(tr_const!("System"), true), (tr_const!("Piper"), false)],
                voice.piper_disabled, Pick::PiperDisabled, cx));
        } else if state != Engine::System {
            let system = widgets::button("voice-engine-system", tr!("System"), Kind::Secondary, self.theme)
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.pick(Pick::PiperDisabled(true), cx)));
            control = control.child(named(system, || "voice-engine-system".to_owned()));
        } else {
            control = control.child(named(div().child(tr!("System")), || "voice-engine-current-system".to_owned()));
        }
        if matches!(files, Some(Files::Program | Files::Model | Files::Metadata)) {
            let retry = widgets::button("voice-engine-recheck", tr!("Retry"), Kind::Secondary, self.theme)
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.reset_piper_check();
                    cx.notify();
                }));
            control = control.child(named(retry, || "voice-engine-recheck".to_owned()));
        }
        let warning = refused || matches!(state, Engine::Incomplete | Engine::Unsupported)
            || matches!(files, Some(Files::Program | Files::Model | Files::Metadata));
        let hint = if state == Engine::System && files != Some(Files::Ready) && files.is_some() {
            format!("{} · {hint}", tr!("System is active"))
        } else if matches!(state, Engine::Piper | Engine::Incomplete) && files != Some(Files::Ready) {
            format!("{} · {hint}", tr!("Piper selected"))
        } else {
            hint.to_string()
        };
        let color = if warning { self.theme.warn } else { self.theme.text_dim };
        self.calm_told(ENGINE_TITLE, Some((format!("{hint} · {route}"), color)), ENGINE_WORDS, control)
    }
}

pub(super) const PLAN_TITLE: &str = tr_const!("Codex subscription voice");

impl SettingsView {
    pub(super) fn subscription_voice_row(&self, cx: &mut Context<Self>) -> Item {
        use crate::codex_bridge::presets::{self, State};
        let shown = presets::view();
        self.subscription_watch.get_or_init(|| {
            let mut last = shown.clone();
            cx.spawn(async move |this, cx| loop {
                cx.background_executor().timer(std::time::Duration::from_millis(300)).await;
                let next = presets::view();
                if next != last {
                    last = next;
                    if this.update(cx, |_, cx| cx.notify()).is_err() { break }
                }
            })
        });
        // Only a checked local requirement goes through Pick. ChatGPT owns the
        // account change because the experimental write cannot pin its owner.
        let saved = &self.config.voice.subscription_voice;
        let mut control = div().flex().flex_wrap().items_center().gap(px(controls::SM));
        let mut warning = shown.state == State::Failed;
        let review = self.subscription_review.as_ref().filter(|r| shown.current(r, saved));
        let mut hint = match &shown.state {
            State::Offline => tr!("Start a Codex call to check the ChatGPT voice").to_owned(),
            State::Connected => tr!("Refresh to check the ChatGPT voice during this call").to_owned(),
            State::Loading => tr!("Checking Codex voices…").to_owned(),
            State::Failed => tr!("Voice check failed. Retry during the call").to_owned(),
            State::Ready(list) => {
                let current = if list.selected.is_empty() {
                    tr!("Service default").to_owned()
                } else {
                    list.label(&list.selected)
                };
                let mismatch = !routing::requirement_matches(saved, &list.selected, &list.voices);
                warning = mismatch;
                let mut detail = if self.subscription_review.as_ref().is_some_and(|r| shown.removed(r, saved)) {
                    warning = true;
                    tr!("Voice unavailable. Choose again from the current list").to_owned()
                } else if mismatch {
                    tr_f!("Codex calls blocked. ChatGPT uses {current}. Clear or change the requirement", current = current)
                } else if saved.is_empty() {
                    tr_f!("ChatGPT uses {current}. Change voices in ChatGPT, then check here", current = current)
                } else {
                    tr_f!("Required voice verified in ChatGPT · {current}", current = current)
                };
                if let Some(review) = review {
                    let target = list.label(&review.target);
                    let expected = review.clone();
                    if shown.verified(review, saved) {
                        // Keep the full id and consequence in the compact hint even for a long label.
                        let target = if target.chars().count() > 28 { review.target.clone() } else { target };
                        detail = tr_f!("Block other Codex voices · {target}", target = target);
                        let confirm = widgets::button("voice-subscription-require", tr!("Require locally"), Kind::Secondary, self.theme)
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                if this.subscription_review.as_ref() == Some(&expected)
                                    && presets::view().verified(&expected, &this.config.voice.subscription_voice)
                                {
                                    this.subscription_review = None;
                                    this.pick(Pick::SubscriptionVoice(expected.target.clone()), cx);
                                }
                            }));
                        control = control.child(named(confirm, || "voice-subscription-require".to_owned()));
                    } else {
                        detail = if review.checked && list.selected != review.target {
                            warning = true;
                            tr_f!("Still {current}. Set {target} in ChatGPT and check again", current = current, target = target)
                        } else if list.selected == review.target {
                            tr_f!("Check {target} before requiring it for future Codex calls", target = target)
                        } else {
                            tr_f!("Set {target} in ChatGPT for future account calls. Current · {current}", current = current, target = target)
                        };
                        let snapshot = shown.clone();
                        let check = widgets::button("voice-subscription-check", tr!("Check"), Kind::Secondary, self.theme)
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                if this.subscription_review.as_ref() == Some(&expected) {
                                    this.subscription_review = snapshot.verify(&expected, &this.config.voice.subscription_voice);
                                    cx.notify();
                                }
                            }));
                        control = control.child(named(check, || "voice-subscription-check".to_owned()));
                    }
                    let pending = review.clone();
                    let cancel = widgets::button("voice-subscription-cancel", tr!("Cancel"), Kind::Secondary, self.theme)
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                            if this.subscription_review.as_ref() == Some(&pending) {
                                this.subscription_review = None;
                                cx.notify();
                            }
                        }));
                    control = control.child(named(cancel, || "voice-subscription-cancel".to_owned()));
                } else {
                    let id = "voice-subscription-choice";
                    let labels = list.voices.iter().map(|voice| SharedString::from(list.label(voice))).collect();
                    // The checkmark describes the local requirement. With none saved,
                    // the keyboard can still choose the current account voice.
                    let selected = list.voices.iter().position(|voice| voice == saved);
                    let snapshot = shown.clone();
                    let this = cx.entity();
                    let original = saved.clone();
                    let select = controls::select(id, labels, selected, self.theme, move |index, _, cx| {
                        this.update(cx, |this, cx| {
                            let saved = &this.config.voice.subscription_voice;
                            if *saved == original && let Some(review) = snapshot.choose(index, saved) {
                                this.subscription_review = Some(review);
                            }
                            cx.notify();
                        });
                    }).empty(tr!("Choose")).within(self.scroll.bounds()).stop(self.stop(id, cx));
                    control = if saved.is_empty() {
                        control.child(named(div().child(select), || "voice-subscription".to_owned()))
                    } else {
                        control.child(select)
                    };
                }
                detail
            }
        };
        let reviewing = review.is_some();
        if !saved.is_empty() && !reviewing {
            if !matches!(&shown.state, State::Ready(_)) {
                hint.push_str(" · ");
                hint.push_str(tr!("Clear to follow ChatGPT"));
            }
            let expected = saved.clone();
            let clear = widgets::button("voice-subscription", tr!("Clear requirement"), Kind::Secondary, self.theme)
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    if this.config.voice.subscription_voice == expected {
                        this.subscription_review = None;
                        this.pick(Pick::SubscriptionVoice(String::new()), cx);
                    }
                }));
            control = control.child(named(clear, || "voice-subscription".to_owned()));
        } else if !matches!(&shown.state, State::Ready(_)) {
            control = control.child(named(div().child(tr!("Read only")), || "voice-subscription".to_owned()));
        }
        let color = if warning { self.theme.warn } else { self.theme.text_dim };
        if !reviewing && !matches!(&shown.state, State::Loading | State::Offline) {
            let label = if shown.state == State::Failed { tr!("Retry") } else { tr!("Refresh") };
            let refresh = widgets::button("voice-subscription-refresh", label, Kind::Secondary, self.theme)
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.subscription_review = None;
                    presets::refresh(&shown);
                    cx.notify();
                }));
            control = control.child(named(refresh, || "voice-subscription-refresh".to_owned()));
        }
        self.calm_told(PLAN_TITLE, Some((hint, color)), ENGINE_WORDS, control)
    }
}

#[cfg(test)]
mod call_preferences_tests {
    use crate::config::Config;
    use crate::config_edit::{Pick, apply};

    #[test]
    fn speech_consent_round_trips_independently_of_the_endpoint_and_piper() {
        let original = "[voice]\nspeech_service_port = 6133\nspeech_service_model = 'desktop'\nspeech_service_voice = 'low'\npiper_disabled = true\n";
        let before = Config::parse(original).unwrap().voice;
        assert!(!before.speech_service_enabled);
        let saved = apply(original, &Pick::SpeechService(true).changes()).unwrap();
        let mut enabled = before.clone();
        enabled.speech_service_enabled = true;
        assert_eq!(Config::parse(&saved).unwrap().voice, enabled);
        let disabled = apply(&saved, &Pick::SpeechService(false).changes()).unwrap();
        assert_eq!(Config::parse(&disabled).unwrap().voice, before);
    }

    #[test]
    fn changing_the_call_engine_preserves_the_model_and_the_two_voice_identities() {
        let original = "[voice]\npiper_binary = '/opt/piper'\npiper_model = '/voices/a.onnx'\nspeech_voice = 'missing.id'\n";
        let saved = apply(original, &Pick::PiperFile(true, "/voices/a.onnx".into()).changes()).unwrap();
        let saved = apply(&saved, &Pick::SubscriptionVoice("cove".into()).changes()).unwrap();
        let profile = Config::parse(&saved).unwrap().voice;
        assert!(profile.piper_disabled);
        assert_eq!(profile.speech_voice, "missing.id");
        assert_eq!(profile.subscription_voice, "cove");
        let restored = apply(&saved, &Pick::PiperDisabled(false).changes()).unwrap();
        let profile = Config::parse(&restored).unwrap().voice;
        assert!(!profile.piper_disabled);
        assert_eq!(profile.piper_model, "/voices/a.onnx");
        assert_eq!(profile.piper_binary, "/opt/piper");
        let cleared = apply(&restored, &Pick::PiperFile(true, String::new()).changes()).unwrap();
        let recovered = Config::parse(&cleared).unwrap().voice;
        let mut expected = profile;
        expected.piper_disabled = true;
        expected.piper_model.clear();
        assert_eq!(recovered, expected);
    }
}

pub(super) const PIPER_TITLE: &str = tr_const!("Local Piper files");

#[cfg(target_os = "macos")]
impl SettingsView {
    pub(super) fn piper_files_row(&self, cx: &mut Context<Self>) -> Item {
        let choose = |id: &'static str, label: &'static str, model: bool, cx: &mut Context<Self>| {
            named(
                widgets::button(id, label, Kind::Secondary, self.theme)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.choose_piper_file(model, cx))),
                move || id.to_string(),
            )
        };
        let mut buttons = div().flex().flex_wrap().gap(px(controls::SM))
            .child(choose("voice-piper-program", tr!("Program"), false, cx))
            .child(choose("voice-piper-model", tr!("Model file"), true, cx))
            .child(self.pack_toggle(cx));
        // A selected pack is protected from removal. Forget its path first,
        // even if its model has already disappeared outside the application.
        if !self.config.voice.piper_model.is_empty() {
            let expected = self.config.voice.piper_model.clone();
            let forget = widgets::button("voice-piper-forget", tr!("Forget model"), Kind::Secondary, self.theme)
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    if this.config.voice.piper_model == expected {
                        this.pick(Pick::PiperFile(true, String::new()), cx);
                    }
                }));
            buttons = buttons.child(named(forget, || "voice-piper-forget".to_owned()));
        }
        let hint = tr!("Choose a trusted executable and .onnx model with its .onnx.json file. Then select Piper");
        let row = self.calm_told(PIPER_TITLE, Some((hint.to_string(), self.theme.text_dim)), ENGINE_WORDS, buttons);
        self.pack_panel(row, cx)
    }

    fn choose_piper_file(&mut self, model: bool, cx: &mut Context<Self>) {
        let voice = &self.config.voice;
        let before = (voice.piper_binary.clone(), voice.piper_model.clone(), voice.piper_disabled);
        let asked = cx.prompt_for_paths(gpui_kit::PathPromptOptions {
            files: true, directories: false, multiple: false, prompt: Some(tr!("Choose").into()),
        });
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = asked.await else { return };
            let Some(path) = paths.into_iter().next() else { return };
            let Some(text) = path.to_str().filter(|_| path.is_absolute()) else { return };
            // Picking a file never enables execution. The profile keeps its
            // other path and the explicit System override in the same write.
            let _ = this.update(cx, |this, cx| {
                let current = &this.config.voice;
                if (&current.piper_binary, &current.piper_model, current.piper_disabled) == (&before.0, &before.1, before.2) {
                    this.reset_piper_check();
                    this.pick(Pick::PiperFile(model, text.to_owned()), cx);
                }
            });
        }).detach();
    }
}
