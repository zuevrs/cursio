//! The controls of a row that holds more than one (`Highlight active pane`, `Fade inactive panes`, `Padding`, `Sheet lines`): what said one thing over several lines of the page is one row, with
//! the small controls side by side at its right edge. Each control keeps the name and the key it had. A control that needs one of its neighbours (the thickness of a line that is off) is left
//! out by the page while it has nothing to do, and a second control has the quiet word before it that says what it sets.

use super::*;

/// The most room that the controls of a merged row take together: what is wider goes on to the next line, so that the title of the row keeps its words.
const MOST: f32 = 470.0;

/// The same for a row whose controls stand one under another, each with its own word before it: narrower, so that the title of the row stays at the left of the whole stack.
const MOST_STACKED: f32 = 360.0;

impl SettingsView {
    /// The quiet word before a control that says what it sets; `tip` is what the word says when it is rested on.
    fn caption_word(&self, caption: &'static str, tip: Option<&'static str>) -> AnyElement {
        let theme = self.theme;
        let word = div().flex_none().text_size(px(12.5)).text_color(theme.text_dim).child(caption);
        match tip {
            Some(words) => word.id(SharedString::from(format!("settings-tip-{caption}"))).tooltip(widgets::tip_of(words.to_string(), None, theme)).into_any_element(),
            None => word.into_any_element(),
        }
    }

    /// One control of a merged row, with the quiet word before it that says what it sets.
    pub(super) fn captioned(&self, caption: &'static str, tip: Option<&'static str>, control: impl IntoElement) -> AnyElement {
        div().flex_none().flex().items_center().gap(px(controls::SM)).child(self.caption_word(caption, tip)).child(control).into_any_element()
    }

    /// One line of a stack of controls: the word at the left of the stack and the control at its right, so that the words stand in one column and the controls end at one edge.
    pub(super) fn stacked(&self, caption: &'static str, tip: Option<&'static str>, control: impl IntoElement) -> AnyElement {
        div().w(px(MOST_STACKED)).flex_none().flex().items_center().justify_between().gap(px(controls::SM)).child(self.caption_word(caption, tip)).child(control).into_any_element()
    }

    /// The controls of a merged row: each line is a run of controls at the right edge, the lines one under another. A line that is too long for the room goes on to the next, and a line with
    /// nothing in it is not drawn.
    pub(super) fn control_lines(&self, lines: Vec<Vec<AnyElement>>) -> Div {
        Self::control_lines_within(MOST, lines)
    }

    /// `control_lines` for controls that stand one under another (each line is one captioned control): the room is the narrow one.
    pub(super) fn control_stack(&self, lines: Vec<Vec<AnyElement>>) -> Div {
        Self::control_lines_within(MOST_STACKED, lines)
    }

    fn control_lines_within(most: f32, lines: Vec<Vec<AnyElement>>) -> Div {
        div().max_w(px(most)).flex().flex_col().items_end().gap(px(controls::XS)).children(lines.into_iter().filter(|line| !line.is_empty()).map(|line| {
            div().flex().flex_wrap().justify_end().items_center().gap_x(px(controls::MD)).gap_y(px(controls::XS)).children(line)
        }))
    }
}

/// A control that stands for a switch of `switches.rs` (a word of a choice that says it, as `Off` of the line round the pane does) is told to the test that holds the table of the palette to what the
/// pages draw: the switch is drawn, in a word. `drawn` is what the page shows of it.
#[cfg(all(test, feature = "offscreen"))]
pub(super) fn stands_for_switch(name: &str, on: Pick, off: Pick, drawn: bool) {
    BUILT_SWITCHES.with(|switches| switches.borrow_mut().push((name.to_string(), on, off, drawn)));
}

#[cfg(not(all(test, feature = "offscreen")))]
pub(super) fn stands_for_switch(_name: &str, _on: Pick, _off: Pick, _drawn: bool) {}
