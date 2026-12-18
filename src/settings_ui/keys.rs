//! The keyboard of the settings: which controls the Tab key stops at, where the arrows go inside the list of pages and inside a
//! row of choices, and the ring that says where the keyboard is.
//!
//! The libraries' own controls (a switch) are stops by themselves. What Cursio draws itself (the list of pages, a row of choices,
//! the pictures to choose a look by, a stepper, the link to the file) is made a stop here, with a handle that is kept from one frame
//! to the next so that the keyboard stays where it was put, and with the one ring that says where the keyboard is
//! (`controls::focus_ring`): drawn when a key put it there, never for the pointer.

use super::*;
use std::cell::{Cell, RefCell};
use crate::design::{Form, Shaped};

/// What the way to the settings file is called: the link at the foot of the list of pages.
pub(super) const FILE_LINK: &str = tr_const!("Open settings file");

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
pub(super) fn ring_over(theme: &Theme, corner: crate::design::Corner) -> Div {
    div().absolute().top_0().left_0().size_full().rounded_by(corner).shadow(controls::focus_ring(theme))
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
    /// Whether a screen reader reads this window, as the frame was laid out (`reader::reading`): what is made only for a reader is made by it.
    pub(super) reading: Cell<bool>,
    /// What a reader has been told of a search that found nothing, and since when it has stood so (`reader::Quiet`).
    pub(super) quiet: reader::Quiet,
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
        self.stops.reading.set(reader::reading(window));
        *self.stops.name.borrow_mut() = self.name_of(window, cx);
        *self.stops.on.borrow_mut() = on;
    }

    /// What the one who has the keyboard is called to the scripts: a stop holds it when it is the one or a control inside it is.
    fn name_of(&self, window: &Window, cx: &gpui_kit::App) -> String {
        if self.search.read(cx).focus.is_focused(window) {
            return "search".to_string();
        }
        // The stop that has the keyboard itself, then one that holds what has it. The box of the row that a key found holds a whole row of stops (`arrival.rs`), so it is named only where no
        // other stop does, and not by the luck of the order in which the stops are listed.
        let handles = self.stops.handles.borrow();
        if let Some((name, _)) = handles.iter().find(|(_, stop)| stop.is_focused(window)) {
            return name.clone();
        }
        if let Some((name, _)) = handles.iter().find(|(name, stop)| name.as_str() != arrival::ANCHOR && stop.contains_focused(window, cx)) {
            return name.clone();
        }
        if handles.get(arrival::ANCHOR).is_some_and(|stop| stop.contains_focused(window, cx)) {
            return arrival::ANCHOR.to_string();
        }
        drop(handles);
        let name = if self.focus.is_focused(window) { "settings" } else if window.focused(cx).is_some() { "other" } else { "none" };
        name.to_string()
    }

    /// For the scripts: who has the keyboard, by the name the control has in `controls` (`pages` is the list of pages), and
    /// whether its ring is drawn.
    pub(super) fn describe_keyboard(&self) -> String {
        format!("  keyboard: {}{}\n", self.stops.name.borrow(), if self.stops.by_key.get() { " (ring)" } else { "" })
    }

    /// The control that had the keyboard is not drawn any more, which GPUI says once the frame without it is laid out: a button that went with its own press (the Reset of a row that is
    /// back at its default, an answer that was given), a row that the box `Filter` no longer lists. A window with no keyboard reaches none of its keys (Tab, Esc, Back and Forward), so it goes to the
    /// closest place that held the control and is still drawn: the box of the row that a jump brought it to, or else the window, as it does where a page is left (`go_to`). A place of
    /// another view does not count: where these settings are the sheet of the first window, a control of the window's own that goes is not ours to take the keyboard for.
    pub(super) fn keyboard_lost(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(place) = window.focus_lost_restore_target(cx).filter(|place| self.focus.contains(place, window)) else { return };
        window.focus(&place, cx);
    }

    /// What is drawn as one stop of the Tab key (`stop_of`): it has the keyboard when Tab comes to it, `on_key` is given the keys while it has
    /// (whether it took one), and the ring is drawn round it all, over what it holds (which has a fill of its own), when a key put
    /// the keyboard there.
    pub(super) fn stop_of(
        &self,
        name: &str,
        corner: crate::design::Corner,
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
            .when(ring, move |stop| stop.child(ring_over(&theme, corner)))
    }

    /// The press of a line that opens when it is pressed (a computer's line, an automation's line, a template to start from)
    /// made a stop of the Tab key, so that a hand that stays on the keyboard reaches it, and with the one ring round the line, drawn
    /// when a key put the keyboard there. `name` is what the scripts call the stop, the line's own name (`machine-row-0`). Enter and Space
    /// press it as they press a button: GPUI makes a click of the key coming up on the element that has the keyboard, so the line has no
    /// key listener of its own (one that opened it on the key going down would shut it again on the key coming up). What is beside the
    /// press (a switch, a button) is a stop of its own and is not inside the ring.
    pub(super) fn row_stop(&self, press: Stateful<Div>, name: &str, cx: &mut Context<Self>) -> Stateful<Div> {
        self.row_stop_in(press, name, None, cx)
    }

    /// `row_stop` for a line of a LIST, where `list` is the names of its lines in order and whether this one is the list's stop of the Tab key: the arrows, Home and End take the keyboard to the
    /// line they go to (`walk_rows`), and only one line, the one the keyboard was last on, is where the Tab key stops, so that it goes through a list in one press and not one for each line.
    pub(super) fn row_stop_in(&self, press: Stateful<Div>, name: &str, list: Option<(Rc<Vec<String>>, bool)>, cx: &mut Context<Self>) -> Stateful<Div> {
        let theme = self.theme;
        let stop = self.stop(name, cx);
        let ring = self.ringed(&stop);
        let tab = list.as_ref().is_none_or(|(_, tab)| *tab);
        let line = press
            .relative()
            .shaped(Form::Control)
            .track_focus(&stop.tab_stop(tab))
            .when(ring, move |line| line.child(ring_over(&theme, Form::Control.corner())));
        match list {
            Some((names, _)) => line.on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                if this.walk_rows(&names, event, window, cx) {
                    cx.stop_propagation();
                }
            })),
            None => line,
        }
    }

    /// The keys of the list of pages when it has the keyboard: the arrows, Home and End open the page they go to (the page that
    /// is open is what is lit, so the keyboard needs no other mark), Enter and Space leave a search for the page that is lit.
    pub(super) fn pages_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let held = &event.keystroke.modifiers;
        if held.control || held.alt || held.platform || held.shift {
            return;
        }
        let key = event.keystroke.key.as_str();
        // The arrows walk what the list shows: the nine entries, and the pages behind `Advanced` while it is open (it is open for a page that is behind it).
        let open = self.pages_advanced || self.page.cluster() == calm::Cluster::Advanced;
        if let Some((to, opened)) = calm::walk(self.page, key, open, event.is_held) {
            self.pages_advanced = opened || self.pages_advanced;
            self.go(to, window, cx);
        } else if matches!(key, "enter" | "space") {
            self.go(self.page, window, cx);
        } else {
            return;
        }
        cx.stop_propagation();
    }

    /// The way to the settings file, the same wherever it stands: a file and its name, quiet until it is pointed at or has the
    /// keyboard. `on` is the tone of what it stands on, `id` what a script calls it. `shared` is for the row of the wide list,
    /// where the way to the docs stands beside it: the same words with less room round them. `shown` is what is written where the whole name is more than the room that the way to the docs
    /// leaves (`rail_label::foot_words`: the start of its whole words and an ellipsis); the tip says the whole name then.
    pub(super) fn config_link(&self, id: &'static str, on: Tone, shared: bool, shown: Option<String>, cx: &mut Context<Self>) -> AnyElement {
        let link = FootLink { id, on, picture: assets::FILE_CONFIG, name: tr!(FILE_LINK), shown, hint: None, word: true, leaves: false, shared };
        self.foot_link(link, |cx| cx.emit(SettingsEvent::OpenFile), cx)
    }

    /// The way to the docs (b3523, after Rex Beta's `Docs` at the foot of its list): a book, the word and the small arrow that
    /// says that the press leaves the window, because the guide opens where the links of the app open (`guide::open`). In the
    /// row of the wide list (`shared`) it stands beside the way to the file, and the biggest card has no room for a row of its
    /// own, so it is the book with its arrow and the word is on its tooltip; a narrow window has the word.
    pub(super) fn docs_link(&self, id: &'static str, on: Tone, shared: bool, cx: &mut Context<Self>) -> AnyElement {
        let hint = Some(tr!("Opens the guide outside the window"));
        let link = FootLink { id, on, picture: assets::BOOK, name: tr!("Docs"), shown: None, hint, word: !shared, leaves: true, shared };
        self.foot_link(link, |cx| crate::guide::open(cx), cx)
    }

    /// A link of the foot of the list: a picture, its name and, when the press leaves the window, the arrow that says so. It is
    /// a stop of the Tab key with the one ring, and Enter and Space press it as a click does.
    fn foot_link(&self, link: FootLink, press: fn(&mut Context<Self>), cx: &mut Context<Self>) -> AnyElement {
        let FootLink { id, on, picture, name, shown, hint, word, leaves, shared } = link;
        // The words as they are written: the name, or the start of it that a row too short for it was cut to (the tip then says the whole name).
        let cut = shown.as_deref().is_some_and(|shown| shown != name);
        let written = SharedString::from(shown.unwrap_or_else(|| name.to_string()));
        let theme = self.theme;
        let stop = self.stop(id, cx);
        let ring = self.ringed(&stop);
        // A link with no word is the picture alone, in a square the height of a control, with its arrow at the corner of the picture and its name on the tooltip.
        let mark = if word {
            glyph(picture, controls::ICON, theme.text_dim).into_any_element()
        } else {
            div()
                .relative()
                .size(px(controls::ICON))
                .child(glyph(picture, controls::ICON, theme.text_dim))
                .when(leaves, |mark| {
                    mark.child(div().absolute().top(px(-4.0)).right(px(-5.0)).child(glyph(assets::OPEN, controls::ICON_SMALL, theme.text_faint)))
                })
                .into_any_element()
        };
        named(
            div()
                .id(id)
                .h(px(controls::CONTROL))
                .flex_none()
                .when(word, |link| link.px(px(if shared { controls::SM } else { controls::MD })))
                .when(!word, |link| link.w(px(controls::CONTROL)).justify_center())
                .flex()
                .items_center()
                .gap(px(controls::SM))
                .shaped(Form::Control)
                .cursor_pointer()
                .text_size(px(12.5))
                .text_color(theme.text_dim)
                .eased_hover_press_tone(&theme, on)
                .hover(move |link| link.text_color(theme.text))
                .track_focus(&stop.tab_stop(true))
                .when(ring, move |link| link.shadow(controls::focus_ring(&theme)))
                .when(!word || cut, |link| link.tooltip(widgets::tip(name, hint, None, theme)))
                .on_key_down(cx.listener(move |_, event: &KeyDownEvent, _, cx| {
                    if matches!(event.keystroke.key.as_str(), "enter" | "space") {
                        // A held key repeats, and a repeat is nobody's second press: the file, or the guide, is asked for once.
                        if !event.is_held {
                            press(cx);
                        }
                        cx.stop_propagation();
                    }
                }))
                .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| press(cx)))
                .child(mark)
                .when(word, |link| link.child(written))
                .when(leaves && word, |link| link.child(glyph(assets::OPEN, controls::ICON_SMALL, theme.text_faint))),
            move || id.to_string(),
        )
        .into_any_element()
    }
}

/// What a link of the foot of the list is made of (`foot_link`).
struct FootLink {
    id: &'static str,
    on: Tone,
    picture: &'static str,
    /// What it is called.
    name: &'static str,
    /// What is written of the name where a row too short for it cut it (`rail_label::foot_words`), none where the name is written whole.
    shown: Option<String>,
    /// What the tooltip says under the name, for a link whose name is not written.
    hint: Option<&'static str>,
    /// Whether the name is written beside the picture; if not, the picture stands for it and the tooltip says it.
    word: bool,
    /// Whether the press leaves the window, which the small arrow says.
    leaves: bool,
    /// Whether the row of the link is shared with another link (the wide list): less room round the words.
    shared: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One name for one thing: the way to the file reads `FILE_LINK` wherever it stands, and no page spells it another way.
    #[test]
    fn the_settings_file_has_one_name_in_the_settings() {
        let src = crate::testkit::tree::root().join("src");
        let mut files = vec![src.join("settings_ui.rs")];
        files.extend(std::fs::read_dir(src.join("settings_ui")).unwrap().map(|entry| entry.unwrap().path()));
        files.retain(|file| file.extension().is_some_and(|ext| ext == "rs"));
        assert!(files.len() > 5, "the sources of the settings are found");
        let old = [concat!("Open config", ".toml"), concat!("Open the config", " file"), concat!("Open the", " config.toml"), concat!("Open config", " file"), concat!("Open Config", " File")];
        for file in files {
            let text = std::fs::read_to_string(&file).unwrap();
            for name in old {
                assert!(!text.contains(name), "{} still says {name:?}; the one name is {FILE_LINK:?}", file.display());
            }
        }
        // MENDED to the new fact: the one name of the file is `settings file` (the palette, the Help menu, the foot of the pages and the toast say it so).
        assert_eq!(FILE_LINK, "Open settings file");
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
