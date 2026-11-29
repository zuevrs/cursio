//! The two small pieces of words that the page of one agent (`agent_page`) draws in its frames: a line of words in the dim ink (`card_line`) and the quiet block that holds some
//! of them (`card_block`). They were the pieces of the open card under a row of the old list, which is gone: the page of the agent is the one place for what that card held, and
//! these are what its frames and its foot are made of.
//!
//! A help text is ONE line at 12.5 pt in the dim ink, cut with an ellipsis where it has no room, and its whole sentence is its tooltip; what is a reason or a fault (why a
//! check failed, what Set up could not do) wraps, for it must be read to the end.

use super::*;
use crate::design::{Form, Shaped};

/// A help text: its size and the height of its line.
const HELP: f32 = 12.5;
const HELP_LINE: f32 = 17.0;

/// How a line of words is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::settings_ui) enum Fit {
    /// A reason or a fault: it wraps, for it must be read to the end.
    Wraps,
    /// A help text of one line, cut with an ellipsis where it has no room, whose tooltip is the whole sentence.
    OneWith(&'static str),
}

#[cfg(all(test, feature = "offscreen"))]
thread_local! {
    /// What a test reads of the lines of words: the name each was given and its words, in the order they were drawn.
    pub(in crate::settings_ui) static SAID: std::cell::RefCell<Vec<(String, String)>> = const { std::cell::RefCell::new(Vec::new()) };
}

impl SettingsView {
    /// A line of words, drawn as `fit` says.
    pub(in crate::settings_ui) fn card_line(&self, probe: String, words: impl Into<SharedString>, tone: Hsla, fit: Fit) -> AnyElement {
        let (theme, words) = (self.theme, words.into());
        #[cfg(all(test, feature = "offscreen"))]
        SAID.with(|said| said.borrow_mut().push((probe.clone(), words.to_string())));
        let line = div().id(SharedString::from(probe.clone())).min_w_0().text_size(px(HELP)).line_height(px(HELP_LINE)).text_color(tone);
        match fit {
            Fit::Wraps => named(line.child(words), move || probe).into_any_element(),
            Fit::OneWith(whole) => {
                named(line.overflow_hidden().whitespace_nowrap().text_ellipsis().tooltip(widgets::tip_of(whole.to_string(), None, theme)).child(words), move || probe)
                    .into_any_element()
            }
        }
    }

    /// A quiet block under a row, which a disclosure shows: a sunken box with its lines in the dim ink.
    pub(super) fn card_block(&self, probe: String, lines: Vec<AnyElement>) -> AnyElement {
        let theme = self.theme;
        named(
            div()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .px(px(controls::MD))
                .py(px(controls::SM))
                .shaped(Form::Card)
                .tone(&theme, Tone::Sunken)
                .children(lines),
            move || probe,
        )
        .into_any_element()
    }
}
