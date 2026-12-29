//! Dictation is a separate choice from the live call offer. A saved cloud
//! reference must never silently become active when leaving local recognition.
use super::*;
use crate::config::{VoiceConfig, VoiceRecognizer, voice_provider::{Cloud, CloudInput, KeyName}};
use crate::config_edit::{Change, Setting};
use toml_edit::{DocumentMut, InlineTable, Value};

// These are the vendor's product and environment identifiers in every locale.
macro_rules! provider {
    ($brand:ident, $id:literal, $reference:ident) => {
        (Cloud::$brand, $id, stringify!($brand), stringify!($reference))
    };
}

const PROVIDERS: [(Cloud, &str, &str, &str); 4] = [
    provider!(OpenAI, "openai", OPENAI_API_KEY),
    provider!(Grok, "grok", GROK_API_KEY),
    provider!(ElevenLabs, "elevenlabs", ELEVENLABS_API_KEY),
    provider!(OpenRouter, "openrouter", OPENROUTER_API_KEY),
];

fn details(provider: Cloud) -> (&'static str, &'static str, &'static str) {
    let (_, id, name, reference) = PROVIDERS.iter().find(|row| row.0 == provider).unwrap();
    (id, name, reference)
}

#[derive(Clone, PartialEq, Eq)]
enum Choice {
    System,
    Local,
    External(CloudInput),
    Idle(Option<u32>),
}

fn external(provider: Cloud, reference: &str, model: &str) -> Option<CloudInput> {
    let key_env = KeyName::try_from(reference.trim().to_owned()).ok()?;
    let model = model.trim();
    let model = if provider == Cloud::OpenRouter {
        if model.is_empty() || model.len() > 128 || !model.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_./:".contains(&b)) {
            return None;
        }
        Some(model.to_owned())
    } else { None };
    Some(CloudInput { provider, key_env, model })
}

fn edit(before: &str, expected: &VoiceConfig, choice: &Choice) -> Result<String, String> {
    let invalid = || tr!("Try again").to_owned();
    let current = Config::parse(before).map_err(|_| invalid())?.voice;
    if current.cloud_input != expected.cloud_input || current.recognizer != expected.recognizer
        || current.model_idle_seconds != expected.model_idle_seconds {
        return Err(tr!("Try again").into());
    }
    let changes = match choice {
        Choice::Idle(Some(n)) => vec![Change::Set { table: "voice", key: "model_idle_seconds", value: Setting::Int((*n).into()) }],
        Choice::Idle(None) => vec![Change::Unset { table: "voice", key: "model_idle_seconds" }],
        _ => {
            let kind = if matches!(choice, Choice::Local) { VoiceRecognizer::Local } else { VoiceRecognizer::System };
            let mut changes = Pick::DictationRecognizer(kind).changes();
            changes.push(Change::Unset { table: "voice", key: "cloud_input" });
            changes
        }
    };
    let mut after = crate::config_edit::apply(before, &changes).map_err(|_| invalid())?;
    if let Choice::External(input) = choice {
        let mut table = InlineTable::new();
        table.insert("provider", Value::from(details(input.provider).0));
        table.insert("key_env", Value::from(input.key_env.name()));
        if let Some(model) = &input.model {
            table.insert("model", Value::from(model.as_str()));
        }
        let mut doc = after.parse::<DocumentMut>().map_err(|_| invalid())?;
        let voice = doc.get_mut("voice").and_then(toml_edit::Item::as_table_like_mut).ok_or_else(invalid)?;
        voice.insert("cloud_input", toml_edit::value(table));
        after = doc.to_string();
    }
    Config::parse(&after).map_err(|_| invalid())?;
    Ok(after)
}

pub(super) struct ProviderForm {
    selected: Option<Cloud>,
    reference: Entity<Field>,
    model: Entity<Field>,
    _subscriptions: Vec<Subscription>,
    saving: bool,
}

impl ProviderForm {
    pub(super) fn new(theme: Theme, window: &mut Window, cx: &mut Context<SettingsView>) -> Self {
        let [reference, model] = [tr!("environment variable"), tr!("Model ID")]
            .map(|hint| cx.new(|cx| Field::new(hint, theme, 13.0, window, cx)));
        let subscriptions = [&reference, &model].into_iter().map(|field| {
            cx.subscribe(field, |_, _, _: &FieldEvent, cx| cx.notify())
        }).collect();
        Self { selected: None, reference, model, _subscriptions: subscriptions, saving: false }
    }

    pub(super) fn fields(&self) -> [&Entity<Field>; 2] { [&self.reference, &self.model] }

    fn draft(&self, cx: &gpui_kit::App) -> Option<CloudInput> {
        external(self.selected?, self.reference.read(cx).text(), self.model.read(cx).text())
    }
}

impl SettingsView {
    // The existing scalar Picks cannot express an inline table. Use the same
    // locked writer as config_edit and let the shell's config watcher apply it.
    fn save_provider(&mut self, choice: Choice, cx: &mut Context<Self>) {
        if self.voice_models.1.saving { return }
        self.voice_models.1.saving = true;
        self.problem = None;
        let expected = self.config.voice.clone();
        let write = cx.background_executor().spawn(async move {
            crate::install::rewrite_keeping_first(&config::config_path(), |old| {
                edit(old.unwrap_or(config::TEMPLATE), &expected, &choice).map(Some)
            }).map(|_| matches!(choice, Choice::Idle(_)))
        });
        cx.spawn(async move |view, cx| {
            let result = write.await;
            view.update(cx, |view, cx| {
                view.voice_models.1.saving = false;
                match result {
                    Ok(false) => view.voice_models.1.selected = None,
                    Ok(true) => {}
                    Err(reason) => view.problem = Some(reason),
                }
                cx.notify();
            }).ok();
        }).detach();
        cx.notify();
    }

    fn provider_button(&self, id: &'static str, label: impl Into<SharedString>, choice: Choice, cx: &mut Context<Self>) -> AnyElement {
        let button = widgets::button(id, label, Kind::Secondary, self.theme)
            .on_click(cx.listener(move |view, _: &ClickEvent, _, cx| view.save_provider(choice.clone(), cx)));
        named(button, move || id.to_string()).into_any_element()
    }

    /// Realtime uses system speech recognition. A configured external provider
    /// stays explicit until the person selects a replacement.
    pub(in crate::settings_ui) fn primary_engine_row(&self, cx: &mut Context<Self>) -> Item {
        use crate::speech::providers::{Provider, input};
        let active = input(&self.config.voice);
        let mut track = controls::segmented(self.theme);
        for (id, label, selected, choice, tip) in [
            ("voice-engine-realtime", tr!("Realtime"), active == Provider::System, Choice::System, tr!("Live system recognition")),
            ("voice-engine-local", tr!("Local"), active == Provider::Parakeet, Choice::Local, tr!("Recognize speech on this computer")),
        ] {
            let segment = controls::segment(id, label, selected, self.theme)
                .tooltip(widgets::tip_of(tip.to_owned(), None, self.theme))
                .on_click(cx.listener(move |view, _: &ClickEvent, window, cx| {
                    if choice == Choice::Local && !view.local_speech_shown() {
                        if !view.expanded_advanced.contains(dictation_page::MORE_ID) {
                            view.toggle_advanced(dictation_page::MORE_ID, window, cx);
                        }
                        view.problem = Some(tr!("Local speech is unavailable").to_string());
                    } else if !selected {
                        view.save_provider(choice.clone(), cx);
                    }
                }));
            track = track.child(named(segment, move || id.to_string()));
        }
        let hint = if let Provider::External(provider) = active {
            Some((details(provider).1.to_owned(), self.theme.text_dim))
        } else { None };
        self.calm_drawn(tr!("Engine"), hint, WORDS, track)
    }

    pub(super) fn provider_rows(&self, window: &Window, cx: &mut Context<Self>) -> Vec<Item> {
        let voice = &self.config.voice;
        let form = &self.voice_models.1;
        let local = self.local_speech_shown()
            && matches!(crate::speech::local::catalogue::Platform::this(),
                crate::speech::local::catalogue::Platform::MacArm | crate::speech::local::catalogue::Platform::WindowsX64);
        let active = if voice.recognizer == VoiceRecognizer::Local {
            if local { tr!("On this computer").to_owned() } else { tr!("Unavailable").to_owned() }
        } else if let Some(input) = &voice.cloud_input {
            format!("{} · {}", details(input.provider).1, input.key_env.name())
        } else { tr!("System").to_owned() };
        let buttons = || div().flex().flex_wrap().gap(px(controls::SM));
        let mut modes = buttons().child(self.provider_button("voice-source-system", tr!("System"), Choice::System, cx));
        if local {
            modes = modes.child(self.provider_button("voice-source-local", tr!("On this computer"), Choice::Local, cx));
        }
        let mut rows = vec![self.calm_drawn(tr!("Recognition"), Some((active, self.theme.text_dim)), WORDS, modes)];
        #[cfg(target_os = "macos")]
        {
            let hint = if crate::codex_bridge::subscription::available() {
                tr!("Codex receives audio. Control shares window actions and task status.")
            } else { tr!("Unavailable here") };
            rows.push(self.calm_drawn(tr!("Codex Voice"), Some((hint.to_owned(), self.theme.text_dim)), WORDS, div()));
            let mut providers = buttons();
            for (provider, id, label, reference) in PROVIDERS {
                let kind = if form.selected == Some(provider) { Kind::Primary } else { Kind::Secondary };
                let button = widgets::button(id, label, kind, self.theme)
                    .on_click(cx.listener(move |view, _: &ClickEvent, window, cx| {
                        let form = &mut view.voice_models.1;
                        if form.saving || form.selected == Some(provider) { return }
                        let saved = view.config.voice.cloud_input.as_ref().filter(|input| input.provider == provider);
                        let name = saved.map_or(reference, |input| input.key_env.name());
                        let model = saved.and_then(|input| input.model.as_deref()).unwrap_or_default();
                        form.reference.update(cx, |field, cx| field.preset(name, window, cx));
                        form.model.update(cx, |field, cx| field.preset(model, window, cx));
                        form.selected = Some(provider);
                        cx.notify();
                    }));
                providers = providers.child(named(button, move || format!("voice-provider-{id}")));
            }
            rows.push(self.calm_drawn(tr!("Provider"), Some((tr!("Send voice input").to_owned(), self.theme.text_dim)), WORDS, providers));
            if let Some(provider) = form.selected {
                if provider == Cloud::OpenRouter {
                    let model = self.form_well("voice-provider-model", &form.model, false, Vec::new(), window, cx);
                    rows.push(self.field_row(tr!("Model ID"), None, WORDS, model));
                }
                let valid = form.draft(cx).is_some();
                let apply = self.form_act("voice-provider-enable", tr!("Enable"), form::Act::Use, valid && !form.saving,
                    move |view, window, cx| {
                        if let Some(input) = view.voice_models.1.draft(cx).filter(|input| input.provider == provider) {
                            window.focus(&view.focus, cx);
                            view.save_provider(Choice::External(input), cx);
                        }
                    }, cx);
                let cancel = self.form_act("voice-provider-cancel", tr!("Cancel"), form::Act::Reset, false, |view, window, cx| {
                    view.voice_models.1.selected = None;
                    window.focus(&view.focus, cx);
                    cx.notify();
                }, cx);
                let field = self.form_well("voice-provider-reference", &form.reference, !valid, vec![cancel, apply], window, cx);
                let hint = tr!("Variables it reads, like MY_API_KEY (names only)");
                rows.push(self.field_row(tr!("Environment"), Some((hint.to_owned(), self.theme.text_dim)), WORDS, field));
            }
        }
        #[cfg(windows)]
        rows.push(self.calm_drawn(tr!("Codex Voice"), Some((tr!("Not available on Windows").to_owned(), self.theme.text_dim)), WORDS, div()));
        if local {
            let mut idle = buttons();
            for (id, title, seconds) in [
                ("voice-idle-now", tr!("Now").to_owned(), Some(0)), ("voice-idle-short", crate::elapsed::span(300), Some(300)),
                ("voice-idle-long", crate::elapsed::span(1800), Some(1800)), ("voice-idle-never", tr!("Never").to_owned(), None),
            ] {
                idle = idle.child(self.provider_button(id, title, Choice::Idle(seconds), cx));
            }
            let delay = voice.model_idle_seconds.map_or_else(|| tr!("Never").to_owned(), crate::elapsed::span);
            use voice_health::{BackendBadge, Phase, RuntimeBadges};
            let runtime = RuntimeBadges::from(crate::speech::local::live::health_snapshot());
            let backend = match runtime.backend {
                BackendBadge::CpuFallback => tr!("CPU fallback"),
                BackendBadge::Auto => tr!("Auto"),
            };
            let phase = match runtime.phase {
                Phase::Prewarming => tr!("Prewarming"),
                Phase::Warm => tr!("Warm"),
                Phase::Idle if runtime.idle_unloaded => tr!("Unloaded"),
                Phase::Idle => tr!("Idle"),
            };
            let hint = format!("{backend} · {phase} · {delay}");
            rows.push(self.calm_drawn(tr!("Memory"), Some((hint, self.theme.text_dim)), WORDS, idle));
        }
        rows
    }
}

#[cfg(test)]
mod tests;
