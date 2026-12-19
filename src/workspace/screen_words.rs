//! The words of a talk that began on a program's own screen and could not be typed there when they came: kept over that screen, for the person to put in.
//!
//! The words of a talk are typed only where the talk began and only while nothing about the place has changed since (`dictation_target.rs`): the tab, the pane, the program's screen, and the keyboard,
//! which has not been in another pane since, not even to come back. What a shell holds on its line, half typed, is the person's, and so is Return: the words are never typed into another pane, and
//! never into this one behind the person's back. Where the place changed they are held in THIS pane, as a Thread holds the words of its own (`chat_ui/dictation_kept.rs`), and shown in one quiet
//! line over the foot of its screen: the words, `Insert` and a cross. `Insert` pastes them at the program's cursor, as a paste does, with no Return after them whatever was said (a send word is not
//! among them); the cross lets them go. They wait in the pane until one of the two is pressed, whatever the person does in the meantime, and go with the pane when it closes. The line takes no
//! setting and no key: the keys are the program's. While the line to the program is cut or the program has ended the words are kept just the same and are not drawn: a paste is sent nowhere and
//! kept nowhere then (`Terminal::input_typed`), so they wait for the line to be back, and that holds for words that come in that time for the very place the talk began in.

use super::thread_offer;
use super::*;
use crate::design::{self, Surface as _, Tone};

/// What the line is called to a script and to the tests, and what its words, its button and its cross are called: each is followed by `-N`, `N` the pane.
pub(super) const NAME: &str = "terminal-dictation-kept";
pub(super) const WORDS: &str = "terminal-dictation-kept-words";
pub(super) const INSERT: &str = "terminal-dictation-kept-insert";
pub(super) const DISMISS: &str = "terminal-dictation-kept-dismiss";

/// How far from the left edge and from the foot of the text it stands: where the line that offers a Thread has its place (`thread_offer::EDGE`), which this one is raised over where both are there.
const EDGE: f32 = 12.0;

/// About how tall it is (its button and the room of its frame), for the arithmetic of whether the strip of chips of the floats that are put away stands over it (`lift_over_strip`).
const HEIGHT: f32 = 32.0;

/// The size of its words: the one of the floating lines of a Terminal (`thread_offer::TEXT_SIZE`).
const TEXT_SIZE: f32 = 11.0;

/// The room between its sign, its words, its button and its cross.
const GAP: f32 = 8.0;

/// The most letters of the words that the line shows: it is a line, and what `Insert` pastes is all of them.
const SHOWN: usize = 160;

/// The words as the line says them: on one line, and cut short with dots where they are longer than `SHOWN`.
fn shown(words: &str) -> String {
    if words.chars().count() <= SHOWN {
        return words.to_string();
    }
    format!("{}\u{2026}", crate::graphemes::head(words, SHOWN - 1).trim_end())
}

impl Workspace {
    /// The words of a talk that could not be typed on the screen of the pane `id` are kept there (see the top of this file), after those that were kept before. They are kept on ONE line, whatever the
    /// recognizer put in them, so that no line break of theirs can ever be pasted as a Return. Whether there was anything to keep: a send word said alone has no words, and Return is not pressed for it.
    pub(super) fn keep_screen_words(&mut self, id: PaneId, words: &str, cx: &mut Context<Self>) -> bool {
        let words = words.split_whitespace().collect::<Vec<_>>().join(" ");
        if words.is_empty() {
            return false;
        }
        let Some(pane) = self.panes.get_mut(&id) else { return false };
        match pane.screen_words.as_mut() {
            Some(kept) => {
                kept.push(' ');
                kept.push_str(&words);
            }
            None => pane.screen_words = Some(words),
        }
        cx.notify();
        true
    }

    /// Whether the program of the pane `id` can be pasted into now: it has not ended and the line to it is not cut. A paste on a cut line is sent nowhere and kept nowhere (`Terminal::input_typed`), so
    /// words that were put there would be lost: they are kept over the screen instead, out of sight, until the line is back.
    pub(super) fn screen_takes_words(&self, id: PaneId, cx: &gpui_kit::App) -> bool {
        self.panes.get(&id).is_some_and(|pane| {
            let terminal = pane.terminal.read(cx);
            terminal.exited.is_none() && !terminal.lost && !terminal.reconnecting
        })
    }

    /// The words that the Terminal pane `id` keeps, when its screen is the one that shows them: not a Thread (the words were not said for it), not a Browser or a page, and not a program that has
    /// ended or whose line is cut (the pane says that itself then, and a paste has nowhere to go).
    fn screen_words_shown(&self, id: PaneId, cx: &gpui_kit::App) -> Option<String> {
        let pane = self.panes.get(&id)?;
        let words = pane.screen_words.clone()?;
        if pane.page || pane.browser.is_some() || pane.shows_chat() {
            return None;
        }
        self.screen_takes_words(id, cx).then_some(words)
    }

    /// The line over the foot of the Terminal pane `id`, `width` points wide with `side` and `foot` of room round its text (`pane_body`), or none. A pane that keeps no words has its names let go,
    /// so that a script does not find a line that is not drawn.
    pub(super) fn screen_words_line(&self, id: PaneId, width: f32, side: f32, foot: f32, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        let Some(words) = self.screen_words_shown(id, cx) else {
            for each in [format!("{NAME}-{id}"), format!("{WORDS}-{id}"), format!("{INSERT}-{id}"), format!("{DISMISS}-{id}")] {
                probe::forget_exact(&each);
            }
            return None;
        };
        let theme = self.theme;
        // The place is the one of the line that offers a Thread, over the foot of the text at the left: this one is raised over the line of the pane's size where that is there, over the offer where
        // that is, and over the strip of chips where it is drawn over this corner, so that the words are never hidden under what stands at the same place.
        let ceded = if self.panes.get(&id).is_some_and(|pane| pane.view.read(cx).ceded.is_some()) { thread_offer::LIFT } else { 0.0 };
        let offered = if self.thread_offered(id, cx).is_some() && width >= thread_offer::NARROWEST { thread_offer::HEIGHT + GAP } else { 0.0 };
        let lift = ceded + offered + self.lift_over_strip(id, side + EDGE, foot + EDGE + ceded + offered, HEIGHT);
        let insert = probe::named(
            controls::chip((INSERT, id as usize), tr!("Insert"), theme)
                .on(Tone::Floating)
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.insert_screen_words(id, window, cx))),
            move || format!("{INSERT}-{id}"),
        );
        let close = probe::named(
            controls::small_button((DISMISS, id as usize), assets::CLOSE, theme)
                .on(Tone::Floating)
                .tip(tr!("Dismiss"), None)
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.dismiss_screen_words(id, cx);
                })),
            move || format!("{DISMISS}-{id}"),
        );
        let said = probe::named(
            div().flex_1().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().child(SharedString::from(shown(&words))),
            move || format!("{WORDS}-{id}"),
        );
        let line = div()
            .elevated(&theme, design::POP.small())
            .id((NAME, id as usize))
            .absolute()
            .left(px(side + EDGE))
            .bottom(px(foot + EDGE + lift))
            .max_w(gpui_kit::relative(0.8))
            .flex()
            .items_center()
            .gap(px(GAP))
            .text_size(px(TEXT_SIZE))
            .text_color(theme.text_dim)
            // A press on the line is the line's own: the pane under it does not begin a selection.
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(div().flex_none().child(glyph(assets::MIC, controls::ICON_SMALL, theme.text_faint)))
            .child(said)
            .child(insert)
            .child(close);
        Some(probe::named(line, move || format!("{NAME}-{id}")).into_any_element())
    }

    /// `Insert`: the words are pasted at the cursor of the program, as a paste would be, with a space after them for what is typed next, and the pane has the keyboard after them. No Return follows:
    /// what the shell holds on its line is the person's, and so is the press that runs it. While the line to the program is cut nothing is pasted and the words stay (`screen_takes_words`).
    fn insert_screen_words(&mut self, id: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        if !self.screen_takes_words(id, cx) {
            return;
        }
        let Some(pane) = self.panes.get_mut(&id) else { return };
        let Some(words) = pane.screen_words.take() else { return };
        pane.terminal.update(cx, |terminal, _| terminal.paste(&format!("{words} ")));
        self.focus_pane(id, window, cx);
        cx.notify();
    }

    /// The cross: the words are let go of. Whether there were some.
    fn dismiss_screen_words(&mut self, id: PaneId, cx: &mut Context<Self>) -> bool {
        let had = self.panes.get_mut(&id).is_some_and(|pane| pane.screen_words.take().is_some());
        if had {
            cx.notify();
        }
        had
    }
}

#[cfg(all(test, feature = "offscreen"))]
impl Workspace {
    /// The words that the Terminal pane `id` keeps over its screen, for the tests of the window.
    pub(crate) fn screen_words_for_test(&self, id: PaneId) -> Option<String> {
        self.panes.get(&id).and_then(|pane| pane.screen_words.clone())
    }

    /// `Insert`, as the button does it.
    pub(crate) fn insert_screen_words_for_test(&mut self, id: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        self.insert_screen_words(id, window, cx);
    }

    /// The cross, as the button does it.
    pub(crate) fn dismiss_screen_words_for_test(&mut self, id: PaneId, cx: &mut Context<Self>) -> bool {
        self.dismiss_screen_words(id, cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_that_fit_are_said_as_they_are_and_a_long_line_is_cut_short_with_dots() {
        assert_eq!(shown("git status"), "git status");
        let said = shown(&"word ".repeat(SHOWN));
        assert!(said.ends_with('\u{2026}'), "{said:?}");
        assert!(said.chars().count() <= SHOWN, "{} letters", said.chars().count());
    }
}
