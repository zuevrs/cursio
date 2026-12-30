use super::*;
use crate::call_panel::{CallPanelEvent as Event, Gear, Model, What};
use crate::voice::turns::{CutIn, Phase};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Owner {
    Intro,
    Thread(u64, u64, u64),
    #[cfg(any(target_os = "macos", windows))]
    Direct(u64),
}

pub(super) fn owner(model: &Model) -> Owner {
    match &model.what {
        What::Intro { .. } => Owner::Intro,
        What::Call { snapshot } => Owner::Thread(snapshot.binding.thread, snapshot.binding.generation, snapshot.call.0),
        #[cfg(any(target_os = "macos", windows))]
        What::Direct { call, .. } => Owner::Direct(*call),
    }
}

fn badge(model: &Model, gear: Option<&Gear>) -> String {
    match &model.what {
        What::Intro { .. } => tr!("Voice call").to_owned(),
        What::Call { snapshot } => {
            let voice = gear.and_then(|gear| gear.voices.iter().find(|(_, id)| id == &gear.voice))
                .map(|(name, _)| crate::graphemes::head(name, 32)).unwrap_or(tr!("Voice call"));
            let state = if !snapshot.muted && snapshot.phase == Phase::Speaking && matches!(snapshot.cut_in, CutIn::On(_)) {
                tr!("The microphone listens while the reply is read. Speak to cut in")
            } else { crate::call_panel::stage_word(snapshot) };
            format!("{voice} · {state}")
        }
        #[cfg(any(target_os = "macos", windows))]
        What::Direct { .. } => {
            use crate::codex_bridge::presets::{self, State};
            if let State::Ready(list) = presets::view().state && !list.selected.is_empty() {
                format!("{} · {}", tr!("Codex Voice"), crate::graphemes::head(&list.label(&list.selected), 32))
            } else { tr!("Codex Voice").to_owned() }
        }
    }
}

fn actions(model: &Model) -> Vec<(&'static str, &'static str, Event)> {
    // Reuse the strip's permissions. No menu entry may submit a message,
    // start a share or grant access to the microphone on a recovery path.
    call_strip::plan(model, 0.0).ways.into_iter().filter_map(|way| {
        let event = way.event?;
        match event {
            Event::StopSpeaking | Event::Listen | Event::StopListening | Event::Resume |
            Event::End | Event::Close | Event::Retry | Event::NotNow |
            Event::Choose(crate::call_panel::CallChoice::SoundSettings) => {}
            #[cfg(any(target_os = "macos", windows))]
            Event::DirectMute { .. } => {}
            _ => return None,
        }
        Some((way.probe, way.label, event))
    }).collect()
}

pub(super) struct Active {
    owner: Owner,
    badge: String,
    actions: Vec<(&'static str, &'static str, Event)>,
}

impl Active {
    pub(super) fn of(view: &ChatView) -> Option<Self> {
        let model = view.call.as_ref()?;
        Some(Self { owner: owner(model), badge: badge(model, view.call_gear.as_ref()), actions: actions(model) })
    }

    pub(super) fn rows(&self, mut menu: PopupMenu, view: &WeakEntity<ChatView>, theme: Theme) -> PopupMenu {
        let label = self.badge.clone();
        menu = menu.item(crate::controls::menu_item(move |_, _| {
            named(crate::controls::menu_line(label.clone(), Default::default(), false, theme), || "chat-voice-status".into())
        }).disabled(true));
        for (probe, label, event) in self.actions.iter().cloned() {
            let view = view.clone();
            let shown = self.owner;
            menu = menu.item(crate::controls::menu_item(move |_, _| {
                named(crate::controls::menu_line(label.to_owned(), Default::default(), true, theme), move || format!("chat-voice-{probe}"))
            }).on_click(move |_, window, cx| {
                view.update(cx, |this, cx| {
                    this.close_small_menu(window, cx);
                    if let Some(model) = &this.call && owner(model) == shown
                        && actions(model).iter().any(|(_, _, current)| current == &event) {
                        this.call_pressed(event.clone(), window, cx);
                    }
                }).ok();
            }));
        }
        menu.min_w(px(MENU_LEAST))
    }
}

pub(super) fn tooltip(view: &ChatView, words: String) -> String {
    view.call.as_ref().map_or_else(|| words.clone(), |model| format!("{} · {words}", badge(model, view.call_gear.as_ref())))
}

#[cfg(test)]
mod tests;
