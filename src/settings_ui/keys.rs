//! The keyboard of the settings: which controls the Tab key stops at, where the arrows go inside the list of pages and inside a
//! row of choices, and the ring that says where the keyboard is.
//!
//! The libraries' own controls (a switch) are stops by themselves. What Cursio draws itself (the list of pages, a row of choices,
//! the pictures to choose a look by, a stepper, the link to the file) is made a stop here, with a handle that is kept from one frame
//! to the next so that the keyboard stays where it was put, and with the one ring that says where the keyboard is
//! (`controls::focus_ring`): drawn when a key put it there, never for the pointer.

use super::*;
use std::cell::{Cell, RefCell};

/// What the way to the config file is called, in the list of pages and on the Automations page alike.
pub(super) const FILE_LINK: &str = "Open config file";

/// The stops that Cursio makes, and where the keyboard was when the last frame was laid out.
#[derive(Default)]
pub(super) struct Stops {
    /// The handle of each stop, by the name that a script knows the control by.
    handles: RefCell<HashMap<String, FocusHandle>>,
    /// Who had the keyboard when the frame was laid out, and whether a key put it there (a click is no reason for a ring).
    on: RefCell<Option<FocusHandle>>,
    by_key: Cell<bool>,
    /// The name of who had it, for the scripts.
    name: RefCell<String>,
    /// The row of pages of a low window, which scrolls: it brings the page that is open into view.
    pub(super) chips: ScrollHandle,
    /// The page that row was last brought to.
    pub(super) chips_at: Cell<Option<usize>>,
}

impl SettingsView {
    /// The stop of this name: its handle is made once, and kept.
    pub(super) fn stop(&self, name: &str, cx: &mut Context<Self>) -> FocusHandle {
        self.stops.handles.borrow_mut().entry(name.to_string()).or_insert_with(|| cx.focus_handle()).clone()
    }

    /// Whether the ring is drawn on this stop: the keyboard is on it, and a key put it there.
    pub(super) fn ringed(&self, stop: &FocusHandle) -> bool {
        self.stops.by_key.get() && self.stops.on.borrow().as_ref() == Some(stop)
    }

    /// At the start of a frame: where the keyboard is, and whether a key put it there.
    pub(super) fn note_keyboard(&self, window: &Window, cx: &gpui_kit::App) {
        let on = window.focused(cx);
        self.stops.by_key.set(window.last_input_was_keyboard());
        *self.stops.name.borrow_mut() = match &on {
            None => "none".to_string(),
            Some(handle) => self.name_of(handle, cx),
        };
        *self.stops.on.borrow_mut() = on;
    }

    /// What a stop is called to the scripts.
    fn name_of(&self, handle: &FocusHandle, cx: &gpui_kit::App) -> String {
        if *handle == self.focus {
            return "settings".to_string();
        }
        if *handle == self.search.read(cx).focus {
            return "search".to_string();
        }
        let handles = self.stops.handles.borrow();
        handles.iter().find(|(_, stop)| *stop == handle).map_or_else(|| "other".to_string(), |(name, _)| name.clone())
    }

    /// For the scripts: who has the keyboard, by the name the control has in `controls` (`pages` is the list of pages), and
    /// whether its ring is drawn.
    pub(super) fn describe_keyboard(&self) -> String {
        format!("  keyboard: {}{}\n", self.stops.name.borrow(), if self.stops.by_key.get() { " (ring)" } else { "" })
    }

    /// The way to the config file, the same wherever it stands: a file and its name, quiet until it is pointed at or has the
    /// keyboard. `on` is the tone of what it stands on, `id` what a script calls it.
    pub(super) fn config_link(&self, id: &'static str, on: Tone, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let stop = self.stop(id, cx);
        let ring = self.ringed(&stop);
        named(
            div()
                .id(id)
                .h(px(controls::CONTROL))
                .flex_none()
                .px(px(controls::MD))
                .flex()
                .items_center()
                .gap(px(controls::SM))
                .rounded(px(controls::RADIUS_CARD))
                .cursor_pointer()
                .text_size(px(12.5))
                .text_color(theme.text_dim)
                .hover_tone(&theme, on)
                .pressed_tone(&theme, on)
                .hover(move |link| link.text_color(theme.text))
                .track_focus(&stop.tab_stop(true))
                .when(ring, move |link| link.shadow(controls::focus_ring(&theme)))
                .on_key_down(cx.listener(|_, event: &KeyDownEvent, _, cx| {
                    if matches!(event.keystroke.key.as_str(), "enter" | "space") {
                        cx.emit(SettingsEvent::OpenFile);
                        cx.stop_propagation();
                    }
                }))
                .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(SettingsEvent::OpenFile)))
                .child(glyph(assets::FILE_CONFIG, controls::ICON, theme.text_dim))
                .child(FILE_LINK),
            move || id.to_string(),
        )
        .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One name for one thing: the way to the file reads `FILE_LINK` wherever it stands, and no page spells it another way.
    #[test]
    fn the_config_file_has_one_name_in_the_settings() {
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut files = vec![src.join("settings_ui.rs")];
        files.extend(std::fs::read_dir(src.join("settings_ui")).unwrap().map(|entry| entry.unwrap().path()));
        files.retain(|file| file.extension().is_some_and(|ext| ext == "rs"));
        assert!(files.len() > 5, "the sources of the settings are found");
        let old = [concat!("Open config", ".toml"), concat!("Open the config", " file"), concat!("Open the", " config.toml")];
        for file in files {
            let text = std::fs::read_to_string(&file).unwrap();
            for name in old {
                assert!(!text.contains(name), "{} still says {name:?}; the one name is {FILE_LINK:?}", file.display());
            }
        }
        assert_eq!(FILE_LINK, "Open config file");
    }
}
