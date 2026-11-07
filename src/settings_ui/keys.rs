//! The keyboard of the settings: which controls the Tab key stops at, where the arrows go inside the list of pages and inside a
//! row of choices, and the ring that says where the keyboard is.
//!
//! The libraries' own controls (a switch) are stops by themselves. What Cursio draws itself (the list of pages, a row of choices,
//! the pictures to choose a look by, a stepper, the link to the file) is made a stop here, with a handle that is kept from one frame
//! to the next so that the keyboard stays where it was put, and with the one ring that says where the keyboard is
//! (`controls::focus_ring`): drawn when a key put it there, never for the pointer.

use super::*;
use std::cell::{Cell, RefCell};

/// What the way to the config file is called: the link at the foot of the list of pages.
pub(super) const FILE_LINK: &str = "Open config file";

/// A key on the list of pages: the page that it goes to from the one at `at` of `count`, or nothing when the key is not the
/// list's. The arrows go round (the last page is followed by the first, as they always have), Home and End go to the ends: the one
/// rule of the arrows, `controls::walk`.
pub(super) fn page_key(key: &str, at: usize, count: usize, held: bool) -> Option<usize> {
    controls::walk(key, at, count, held)
}

/// A key on a row of choices: the choice it goes to from the one at `at` of `count`, by the one rule of the arrows (`controls::walk`):
/// they go round, Home and End go to the ends, and a key that is held stops at an end, so that a finger that stays on it does not
/// choose and save the choices again and again. A key that is the row's and goes nowhere gives the same choice again, so that it is
/// taken and does not go on to turn the page.
pub(super) fn choice_key(key: &str, at: usize, count: usize, held: bool) -> Option<usize> {
    controls::walk(key, at, count, held)
}

/// A key on a stepper: whether it goes up, or nothing when the key is not the stepper's.
pub(super) fn step_key(key: &str) -> Option<bool> {
    match key {
        "up" | "right" => Some(true),
        "down" | "left" => Some(false),
        _ => None,
    }
}

/// The ring over a control that has a fill of its own (a ring on the control itself would be under what it holds): a layer the size
/// of its box, with the one ring of the app.
pub(super) fn ring_over(theme: &Theme, radius: f32) -> Div {
    div().absolute().top_0().left_0().size_full().rounded(px(radius)).shadow(controls::focus_ring(theme))
}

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
    /// The frames the row has been laid out in since the window last came down to a low one: its first frame knows neither its own room
    /// nor its overflow, so a request to bring a page into view that is made in it is spent for nothing.
    pub(super) chips_frames: Cell<u8>,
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

    /// Whether the keyboard is on this stop, however it came there (a press of the pointer too): what the `+` of a command waits for.
    pub(super) fn held(&self, stop: &FocusHandle) -> bool {
        self.stops.on.borrow().as_ref() == Some(stop)
    }

    /// At the start of a frame: where the keyboard is, and whether a key put it there.
    pub(super) fn note_keyboard(&self, window: &Window, cx: &gpui_kit::App) {
        let on = window.focused(cx);
        self.stops.by_key.set(window.last_input_was_keyboard());
        *self.stops.name.borrow_mut() = self.name_of(window, cx);
        *self.stops.on.borrow_mut() = on;
    }

    /// What the one who has the keyboard is called to the scripts: a stop holds it when it is the one or a control inside it is.
    fn name_of(&self, window: &Window, cx: &gpui_kit::App) -> String {
        if self.search.read(cx).focus.is_focused(window) {
            return "search".to_string();
        }
        if let Some((name, _)) = self.stops.handles.borrow().iter().find(|(_, stop)| stop.contains_focused(window, cx)) {
            return name.clone();
        }
        let name = if self.focus.is_focused(window) { "settings" } else if window.focused(cx).is_some() { "other" } else { "none" };
        name.to_string()
    }

    /// For the scripts: who has the keyboard, by the name the control has in `controls` (`pages` is the list of pages), and
    /// whether its ring is drawn.
    pub(super) fn describe_keyboard(&self) -> String {
        format!("  keyboard: {}{}\n", self.stops.name.borrow(), if self.stops.by_key.get() { " (ring)" } else { "" })
    }

    /// What is drawn as one stop of the Tab key (`stop_of`): it has the keyboard when Tab comes to it, `on_key` is given the keys while it has
    /// (whether it took one), and the ring is drawn round it all, over what it holds (which has a fill of its own), when a key put
    /// the keyboard there.
    pub(super) fn stop_of(
        &self,
        name: &str,
        radius: f32,
        on_key: impl Fn(&mut Self, &KeyDownEvent, &mut Window, &mut Context<Self>) -> bool + 'static,
        inner: impl IntoElement,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let theme = self.theme;
        let stop = self.stop(name, cx);
        let ring = self.ringed(&stop);
        div()
            .id((ElementId::from(SharedString::from(name.to_string())), "stop"))
            .relative()
            .flex_none()
            .track_focus(&stop.tab_stop(true))
            .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                let held = &event.keystroke.modifiers;
                if !held.control && !held.alt && !held.platform && !held.shift && on_key(this, event, window, cx) {
                    cx.stop_propagation();
                }
            }))
            .child(inner)
            .when(ring, move |stop| stop.child(ring_over(&theme, radius)))
    }

    /// The press of a line that opens when it is pressed (a computer's line, an automation's line, a template to start from, `Name it`)
    /// made a stop of the Tab key, so that a hand that stays on the keyboard reaches it, and with the one ring round the line, drawn
    /// when a key put the keyboard there. `name` is what the scripts call the stop, the line's own name (`machine-row-0`). Enter and Space
    /// press it as they press a button: GPUI makes a click of the key coming up on the element that has the keyboard, so the line has no
    /// key listener of its own (one that opened it on the key going down would shut it again on the key coming up). What is beside the
    /// press (a switch, a button) is a stop of its own and is not inside the ring.
    pub(super) fn row_stop(&self, press: Stateful<Div>, name: &str, cx: &mut Context<Self>) -> Stateful<Div> {
        let theme = self.theme;
        let stop = self.stop(name, cx);
        let ring = self.ringed(&stop);
        press
            .relative()
            .rounded(px(controls::RADIUS_CARD))
            .track_focus(&stop.tab_stop(true))
            .when(ring, move |line| line.child(ring_over(&theme, controls::RADIUS_CARD)))
    }

    /// The keys of the list of pages when it has the keyboard: the arrows, Home and End open the page they go to (the page that
    /// is open is what is lit, so the keyboard needs no other mark), Enter and Space leave a search for the page that is lit.
    pub(super) fn pages_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let held = &event.keystroke.modifiers;
        if held.control || held.alt || held.platform || held.shift {
            return;
        }
        let key = event.keystroke.key.as_str();
        let listed = Page::listed_pages();
        let at = listed.iter().position(|page| *page == self.page).unwrap_or(0);
        if let Some(to) = page_key(key, at, listed.len(), event.is_held) {
            self.go(listed[to], window, cx);
        } else if matches!(key, "enter" | "space") {
            self.go(self.page, window, cx);
        } else {
            return;
        }
        cx.stop_propagation();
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

    #[test]
    fn the_list_of_pages_is_walked_by_the_arrows_and_goes_round() {
        // (key, from, to) with twelve pages.
        for (key, at, to) in [
            ("down", 0, Some(1)),
            ("right", 4, Some(5)),
            ("up", 5, Some(4)),
            ("left", 1, Some(0)),
            // Round the ends, as the arrows always went.
            ("down", 11, Some(0)),
            ("up", 0, Some(11)),
            ("home", 7, Some(0)),
            ("end", 3, Some(11)),
            // Keys that are not the list's are nobody's here.
            ("tab", 3, None),
            ("enter", 3, None),
            ("a", 3, None),
        ] {
            assert_eq!(page_key(key, at, 12, false), to, "{key} from page {at}");
        }
        assert_eq!(page_key("down", 0, 0, false), None, "no pages, no move");
    }

    #[test]
    fn a_row_of_choices_is_walked_by_the_one_rule_of_the_arrows_it_goes_round_and_a_held_key_stops() {
        for (key, at, held, to) in [
            ("right", 0, false, Some(1)),
            ("down", 1, false, Some(2)),
            ("left", 2, false, Some(1)),
            ("up", 1, false, Some(0)),
            // Round, as every list of the app goes: a press at an end comes to the other end.
            ("left", 0, false, Some(2)),
            ("right", 2, false, Some(0)),
            // A key that is held stops at the end: it is taken, and stays where it was, so that it does not choose again and again.
            ("left", 0, true, Some(0)),
            ("right", 2, true, Some(2)),
            ("right", 1, true, Some(2)),
            ("home", 2, false, Some(0)),
            ("end", 0, false, Some(2)),
            ("tab", 1, false, None),
            ("enter", 1, false, None),
            ("space", 1, false, None),
        ] {
            assert_eq!(choice_key(key, at, 3, held), to, "{key} from choice {at}, held {held}");
        }
        assert_eq!(choice_key("right", 0, 0, false), None, "no choices, no move");
        assert_eq!(choice_key("right", 9, 3, true), Some(2), "a choice that is not in the row counts as its last");
    }

    #[test]
    fn a_stepper_goes_up_and_down_with_the_arrows() {
        assert_eq!(step_key("up"), Some(true));
        assert_eq!(step_key("right"), Some(true));
        assert_eq!(step_key("down"), Some(false));
        assert_eq!(step_key("left"), Some(false));
        assert_eq!(step_key("tab"), None);
        assert_eq!(step_key("enter"), None);
    }
}
