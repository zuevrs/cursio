//! Each call route owns its draft. Only an explicit action writes both keys together.
use super::*;
mod input;
mod provider;
use self::input::{Invalid, validate};

pub(super) const WORDS: &str = "voice provider external api secret local gpu cpu idle spoken conversation controlled window local model port loopback button labels";
pub(super) const CONVERSATION: &str = tr_const!("Voice call port");
pub(super) const WINDOW: &str = tr_const!("Controlled window port");
pub(super) const QUESTIONS: &str = tr_const!("Voice call model");
pub(super) const BUTTONS: &str = tr_const!("Controlled window model");

#[derive(Clone, Copy)]
enum Route {
    Conversation,
    Window,
}

impl Route {
    fn saved(self, voice: &config::VoiceConfig) -> (u16, &str) {
        match self {
            Self::Conversation => (voice.conversation_port, &voice.conversation_model),
            Self::Window => (voice.window_port, &voice.window_model),
        }
    }

    fn pick(self, port: u16, model: String) -> Pick {
        match self {
            Self::Conversation => Pick::ConversationEndpoint(port, model),
            Self::Window => Pick::WindowEndpoint(port, model),
        }
    }
}

struct Editor {
    route: Route,
    port: Entity<Field>,
    model: Entity<Field>,
    saved: (u16, String),
    refused: bool,
    _subscriptions: Vec<Subscription>,
}

fn port_text(port: u16) -> String {
    if port == 0 { String::new() } else { port.to_string() }
}

impl Editor {
    fn new(route: Route, config: &Config, theme: Theme, window: &mut Window, cx: &mut Context<SettingsView>) -> Self {
        let (number, name) = route.saved(&config.voice);
        let mut field = |hint: &'static str, value: &str| cx.new(|cx| {
            let mut field = Field::new(hint, theme, 13.0, window, cx);
            field.preset(value, window, cx);
            field
        });
        let port = field(tr!("Local port"), &port_text(number));
        let model = field(tr!("Model ID"), name);
        let subscriptions = [&port, &model].into_iter().map(|field| {
            cx.subscribe(field, |_, _, _: &FieldEvent, cx| cx.notify())
        }).collect();
        Self { route, port, model, saved: (number, name.to_owned()), refused: false, _subscriptions: subscriptions }
    }

    fn restore(&mut self, window: &mut Window, cx: &mut Context<SettingsView>) {
        self.port.update(cx, |field, cx| field.preset(&port_text(self.saved.0), window, cx));
        self.model.update(cx, |field, cx| field.preset(&self.saved.1, window, cx));
        self.refused = false;
    }

    fn draft(&self, cx: &gpui_kit::App) -> Result<(u16, String), Invalid> {
        validate(self.port.read(cx).text(), self.model.read(cx).text())
    }
}

pub(super) struct Models([Editor; 2], provider::ProviderForm);

impl Models {
    pub(super) fn new(config: &Config, theme: Theme, window: &mut Window, cx: &mut Context<SettingsView>) -> Self {
        Self([Route::Conversation, Route::Window].map(|route| Editor::new(route, config, theme, window, cx)), provider::ProviderForm::new(theme, window, cx))
    }

    pub(super) fn fields(&self) -> impl Iterator<Item = &Entity<Field>> {
        self.0.iter().flat_map(|editor| [&editor.port, &editor.model]).chain(self.1.fields())
    }

    pub(super) fn has_keyboard(&self, window: &Window, cx: &gpui_kit::App) -> bool {
        self.fields().any(|field| field.read(cx).focus.is_focused(window))
    }

    // Only a changed pair replaces its own draft. Failed writes leave the text ready for retry.
    pub(super) fn sync(&mut self, voice: &config::VoiceConfig, window: &mut Window, cx: &mut Context<SettingsView>) {
        for editor in &mut self.0 {
            let (port, model) = editor.route.saved(voice);
            if editor.saved.0 != port || editor.saved.1 != model {
                editor.saved = (port, model.to_owned());
                editor.restore(window, cx);
            }
        }
    }
}

impl SettingsView {
    pub(super) fn voice_model_rows(&self, window: &Window, cx: &mut Context<Self>) -> Vec<Item> {
        let mut rows = self.provider_rows(window, cx);
        for editor in &self.voice_models.0 {
            let route = editor.route;
            let (id, port_title, model_title, detail, port_id, model_id) = match route {
                Route::Conversation => ("voice-conversation", tr!(CONVERSATION), tr!(QUESTIONS),
                    tr!("A local server gets spoken questions and the last exchange as text and may forward them"),
                    "voice-conversation-port", "voice-conversation-model"),
                Route::Window => ("voice-window", tr!(WINDOW), tr!(BUTTONS),
                    tr!("A local server may forward the spoken task as text and current and past button labels"),
                    "voice-window-port", "voice-window-model"),
            };
            let draft = editor.draft(cx);
            let error = if editor.refused { draft.as_ref().err() } else { None };
            let configured = editor.saved.0 != 0 || !editor.saved.1.is_empty();
            let active = validate(&port_text(editor.saved.0), &editor.saved.1).is_ok();
            let status = if active { tr!("On") } else if configured { tr!("Incomplete") } else { tr!("Off") };
            let port_hint = if error == Some(&Invalid::Port) {
                (tr!("Enter a port from 1 to 65535").to_string(), self.theme.danger)
            } else {
                (tr_f!("{status} · Use only a trusted server on 127.0.0.1", status = status), self.theme.text_dim)
            };
            let reset = self.form_act(format!("{id}-reset"), tr!("Reset"), form::Act::Reset, false, move |view, window, cx| {
                view.voice_models.0[route as usize].restore(window, cx);
                window.focus(&view.focus, cx);
                cx.notify();
            }, cx);
            let mut acts = vec![reset];
            if configured {
                acts.push(self.form_act(format!("{id}-disable"), tr!("Disable"), form::Act::Reset, false, move |view, window, cx| {
                    window.focus(&view.focus, cx);
                    view.pick(route.pick(0, String::new()), cx);
                }, cx));
            }
            let port = self.form_well(port_id, &editor.port, error == Some(&Invalid::Port), acts, window, cx);
            rows.push(self.field_row(port_title, Some(port_hint), WORDS, port));
            let live = draft.as_ref().is_ok_and(|pair| pair != &editor.saved);
            let apply = self.form_act(format!("{id}-apply"), if active { tr!("Update") } else { tr!("Enable") }, form::Act::Use, live,
                move |view, window, cx| {
                    let editor = &mut view.voice_models.0[route as usize];
                    match editor.draft(cx) {
                        Ok((port, model)) => {
                            editor.refused = false;
                            window.focus(&view.focus, cx);
                            view.pick(route.pick(port, model), cx);
                        }
                        Err(problem) => {
                            editor.refused = true;
                            let field = if problem == Invalid::Port { &editor.port } else { &editor.model };
                            let focus = field.read(cx).focus.clone();
                            window.focus(&focus, cx);
                            cx.notify();
                        }
                    }
                }, cx);
            let model = self.form_well(model_id, &editor.model, error == Some(&Invalid::Model), vec![apply], window, cx);
            let hint = if error == Some(&Invalid::Model) {
                (tr!("Enter a model ID of up to 256 bytes without control characters").to_string(), self.theme.danger)
            } else {
                (detail.to_string(), self.theme.text_dim)
            };
            rows.push(self.field_row(model_title, Some(hint), WORDS, model));
        }
        rows
    }
}
