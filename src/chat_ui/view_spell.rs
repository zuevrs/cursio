//! The spell check of the field of a Thread (`spelling`): which of its words have a line under them, and the line. It is off until the switch `spell_check` of the settings is on: while it is
//! off nothing is asked of the system for the lines and nothing is drawn. The words that the menu of the right button offers (`chat_ui/spelling.rs`) are the words that have a line, by the
//! same rule, and they are offered with the switch on or off.

use super::*;

use std::ops::Range;

use crate::spelling;

/// How far above the foot of the box of a word the line under it starts: the wave is three of its own thicknesses high, and the foot of the box is the foot of the line of text,
/// below the tails of the letters.
const LIFT: f32 = 3.0;

/// What the field remembers of its spell check.
pub(super) struct Spell {
    /// The switch `spell_check`.
    on: bool,
    /// What the system said of the words of the field last.
    said: spelling::Said,
}

impl Spell {
    pub(super) fn new(on: bool) -> Spell {
        if on {
            spelling::warm();
        }
        Spell { on, said: spelling::Said::default() }
    }
}

/// The places of the chips of the field, in its text: what was chosen from the list of an `@` stands there as one piece, and it is no word.
pub(super) fn chips_of(field: &gpui_kit::component::input::TextareaState) -> Vec<Range<usize>> {
    field.tokens().iter().map(|span| span.range()).collect()
}

impl ChatView {
    /// The switch `spell_check` of the settings, as it tells a Thread that is open: the lines come or go at once, with no restart.
    pub fn set_spell_check(&mut self, on: bool, cx: &mut Context<Self>) {
        if self.spell.on == on {
            return;
        }
        self.spell.on = on;
        self.spell.said.forget();
        if on {
            spelling::warm();
        }
        cx.notify();
    }

    /// Whether the check is switched on for this Thread, as the settings last told it: what the tests of the window around it read. Only those tests ask: a method that nobody calls in a
    /// build without them is a fault of `clippy -D warnings`.
    #[cfg(all(test, feature = "offscreen"))]
    pub fn shows_spell_check(&self) -> bool {
        self.spell.on
    }

    /// The words of the field that the system calls wrong and that are worth a line: not a word of code, a name, a chip or a word that is not one (`spelling::flagged`). Where the
    /// caret stands is left to `spell_marks`.
    fn spell_flagged(&mut self, cx: &App) -> Vec<Range<usize>> {
        if !self.spell.on {
            return Vec::new();
        }
        let Some(dictionary) = spelling::dictionary() else { return Vec::new() };
        let field = self.composer.read(cx);
        let text = field.value().to_string();
        let chips = chips_of(field);
        let wrong = self.spell.said.wrong(&*dictionary, &text).to_vec();
        spelling::flagged(&text, &wrong, &chips)
    }

    /// The words to draw a line under now: the flagged ones, except the one that is being typed, which has the caret at its end while the keyboard is in the field.
    fn spell_marks(&mut self, window: &Window, cx: &App) -> Vec<Range<usize>> {
        let mut marks = self.spell_flagged(cx);
        if marks.is_empty() {
            return marks;
        }
        let field = self.composer.read(cx);
        let caret = (self.focus.is_focused(window) && field.selected_range().is_empty()).then(|| field.cursor());
        marks.retain(|word| !spelling::being_typed(word, caret));
        marks
    }

    /// The lines under the words that are spelled wrong, painted over the field from where the field says it drew them. They take no press (a canvas has no hit of its own), so the
    /// field is used as it always was. None where there is nothing to draw.
    pub(super) fn spell_layer(&mut self, usable: bool, window: &Window, cx: &App) -> Option<AnyElement> {
        let marks = if usable { self.spell_marks(window, cx) } else { Vec::new() };
        if marks.is_empty() {
            crate::probe::forget_named("chat-spell-");
            return None;
        }
        let field = self.composer.clone();
        let style = gpui_kit::UnderlineStyle { thickness: px(1.0), color: Some(self.theme.danger), wavy: true };
        let layer = gpui_kit::canvas(
            |_, _, _| {},
            move |bounds, _, window, cx| {
                crate::probe::forget_named("chat-spell-");
                window.with_content_mask(Some(gpui_kit::ContentMask { bounds }), |window| {
                    for (n, word) in marks.iter().enumerate() {
                        // The field says where a word stands by its last layout, and says nothing of one that is out of its sight.
                        let Some(place) = field.read(cx).range_to_bounds(word) else { continue };
                        // A word that the field has broken over two lines has no one line to put under it.
                        if place.size.height > px(field::LINE * 1.5) {
                            continue;
                        }
                        let origin = gpui_kit::point(place.origin.x, place.bottom() - px(LIFT));
                        window.paint_underline(origin, place.size.width, &style);
                        crate::probe::note(&format!("chat-spell-{n}"), gpui_kit::Bounds::new(origin, gpui_kit::size(place.size.width, px(LIFT))));
                    }
                });
            },
        );
        Some(layer.absolute().top_0().left_0().size_full().into_any_element())
    }
}
