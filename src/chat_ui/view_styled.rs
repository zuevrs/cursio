//! The draft drawn as what it says: the window's side of `draft_styles.rs`, which reads the words.
//!
//! The field's text stays the Markdown that is sent. After every change of the words, of the look or of the theme the text is read again (`DraftLook::read`) and the field is given what
//! to leave out of its drawing, what to draw the words with and the grounds to lay behind whole lines (`kit::give`).
//! The app packages use tools/textarea/build.py to provide the extra APIs. Stock
//! Cargo builds without those APIs keep the source view and omit the switch.
//!
//! `kit::give` calls three methods that the locked kit (`gpui-base` 0.8.1) has on no `TextareaState`: `set_hidden_ranges` (a byte range that takes no width in the wrapper and in the rows),
//! `set_decorations` (the looks of the words) and `set_range_decorations` (a band behind whole lines, in a `RangeDecorationStyle` that has `Fill` and `Frame` and no band or bar). The kit has
//! the two decorations only as `create_decorations_collection` and `create_range_decorations_collection` of an `EditorMode`, and nothing that hides a range. `gpui-base` 0.10.0 has
//! `set_decorations` for the textarea and still neither of the others, and it needs `gpui-pre` 0.3.12 where this program is locked to 0.3.10: no release of the kit is enough on its own.
//!
//! A drawing of the program's own on the locked kit was worked out against the kit's source and is not safe, so it is not here. A layer over the field (`view_spell.rs` lays the spell
//! marks so, from `range_to_bounds`) can only add to what the field draws: the stars keep their width, so the wrapping, the caret and the selection would stand on gaps that the layer
//! hides. Making each mark an inline token takes its width, but every token is a step of undo and a change of the words that a person did not make, an input method refuses while a word is
//! being made up, and a token has no way to give the words beside it a look. What the field has to have is what `kit::give` asks for: a range that its wrapper, its measure, its caret, its
//! selection, its click and the `bounds_for_range` of the input method all count as no width, a look for a range of the words of a textarea, and a band or a bar behind whole lines.
//!
//! The keys that go by a letter or a word go by what is seen. The field steps by one `char`, so a step may end inside the stars of a mark, or on the offset that stands at the place where
//! the caret began: it is let go on to the field's own handler and, once it has run, sent again in this turn of the window until the end stands at another place of the screen
//! (`draft_hop`, the way `whole_letters` goes on over a letter of several chars). Backspace and Delete select the one letter that is seen, with the stars of a mark that it was the last
//! letter of, and the field's own key takes what is selected, as one step of undo (`draft_take`); Copy and Cut take the stars of every mark whose words are all selected (`draft_whole`). Where
//! the draft hides nothing, or an input method is making up a word, none of this acts and every key is the field's own.

use super::draft_styles::{Look, MOST, Styled};
use super::*;
use gpui_kit::base::actions::{SelectLeft, SelectRight};
use gpui_kit::component::input::{Backspace, Delete, MoveLeft, MoveRight, MoveToNextWord, MoveToPreviousWord, SelectToNextWordEnd, SelectToPreviousWordStart, TextareaState};
use gpui_kit::{Action, InteractiveElement};
use std::ops::Range;

/// Whether this build's text field can leave characters out of its drawing and give words their looks (the feature `kit-styles`).
pub(super) const DRAWS: bool = cfg!(feature = "kit-styles");

/// The look that is chosen for the draft, and the reading of the words that the field was last given.
#[derive(Default)]
pub(super) struct DraftLook {
    pub(super) look: Look,
    /// The words, the look, the theme and the chips that `styled` is the reading for.
    text: SharedString,
    read_in: Look,
    theme: Option<Theme>,
    chips: Vec<Range<usize>>,
    pub(super) styled: Styled,
    /// A key that moves the caret by a letter or a word is being sent on over characters that are not drawn (`ChatView::draft_hop`): a caret that stands inside them meanwhile is left
    /// where it is, as it is the key's own step and not a place that was chosen.
    hopping: bool,
}

impl DraftLook {
    /// The words read again where they, the look, the theme or the chips in them are not what the last reading was made for. Whether they were.
    fn read(&mut self, text: &SharedString, chips: Vec<Range<usize>>, theme: Theme) -> bool {
        if self.text == *text && self.read_in == self.look && self.theme == Some(theme) && self.chips == chips {
            return false;
        }
        self.styled = Styled::of(text, self.look, &chips);
        self.text = text.clone();
        self.read_in = self.look;
        self.theme = Some(theme);
        self.chips = chips;
        true
    }

    /// The reading and the words it was made of let go, as a draft that is too long to be read at every key has none.
    fn forget(&mut self) {
        self.text = SharedString::default();
        self.styled = Styled::default();
        self.chips.clear();
    }

    /// The other look.
    fn flip(&mut self) {
        self.look = match self.look {
            Look::Formatted => Look::Markdown,
            Look::Markdown => Look::Formatted,
        };
    }
}

/// The calls that need the text field of the kit that can leave characters out and give a text area decorations; a build without it gives the field nothing and finds nothing in it.
#[cfg(feature = "kit-styles")]
mod kit {
    use super::*;
    use gpui_kit::component::input::{RangeDecoration, RangeDecorationStyle, TextDecoration};
    use gpui_kit::{FontStyle, HighlightStyle, StrikethroughStyle, UnderlineStyle};

    /// Whether a run is code, which the field draws on a ground of its own: a highlight's background is not painted by the text field.
    fn is_code(run: &Run) -> bool {
        run.ink.has(Ink::CODE)
    }

    /// The ranges of the grounds that a reading is given as: those of the code, then those of whole lines.
    fn ground_ranges(styled: &Styled) -> impl Iterator<Item = &Range<usize>> + '_ {
        styled.runs.iter().filter(|run| is_code(run)).map(|run| &run.range).chain(styled.bands.iter().map(|band| &band.range))
    }

    /// Whether the field holds exactly this reading, each range of it. How many there are is not enough: a field that is given its own words again moves them all to the places of the
    /// new words, and may be left with as many as there were, in places where none of them belongs.
    pub(super) fn holds(field: &TextareaState, styled: &Styled) -> bool {
        field.hidden_ranges() == styled.hidden.as_slice()
            && field.decorations().iter().map(|decoration| &decoration.range).eq(styled.runs.iter().map(|run| &run.range))
            && field.range_decorations().iter().map(|ground| ground.range()).eq(ground_ranges(styled))
    }

    /// How many of each the field holds now: a change of its words moves them and drops those that were taken, and a field that is given new words lets all of them go.
    pub(super) fn held(field: &TextareaState) -> (usize, usize, usize) {
        (field.decorations().len(), field.hidden_ranges().len(), field.range_decorations().len())
    }

    /// The reading, in the colours of the theme: bold and italic are the font's own, a link has the colour of what can be pressed, code has the chip that the Thread gives it, and what only
    /// writes a structural marker gives its place to a bar or dot.
    pub(super) fn give(field: &mut TextareaState, styled: &Styled, theme: Theme, cx: &mut Context<TextareaState>) {
        let decorations = styled
            .runs
            .iter()
            .map(|run| {
                let mut style = HighlightStyle::default();
                if run.ink.has(Ink::BOLD) {
                    style.font_weight = Some(FontWeight::BOLD);
                }
                if run.ink.has(Ink::ITALIC) {
                    style.font_style = Some(FontStyle::Italic);
                }
                if run.ink.has(Ink::UNDERLINE) || run.ink.has(Ink::LINK) {
                    style.underline = Some(UnderlineStyle { thickness: px(1.0), color: None, wavy: false });
                }
                if run.ink.has(Ink::STRIKE) {
                    style.strikethrough = Some(StrikethroughStyle { thickness: px(1.0), color: None });
                }
                if run.ink.has(Ink::LINK) {
                    style.color = Some(crate::widgets::action_ink(theme));
                }
                if run.ink.has(Ink::MARKER) {
                    style.fade_out = Some(1.0);
                }
                TextDecoration::new(run.range.clone(), style)
            })
            .collect();
        let chip = mix(crate::design::block_fill(&theme), theme.text, 0.12);
        let mut grounds: Vec<RangeDecoration> = styled
            .runs
            .iter()
            .filter(|run| is_code(run))
            .map(|run| RangeDecoration::new(run.range.clone()).with_style(RangeDecorationStyle::Fill).with_color(chip))
            .collect();
        grounds.extend(styled.bands.iter().map(|band| match band.shape {
            Shape::Block => RangeDecoration::new(band.range.clone()).with_style(RangeDecorationStyle::Band).with_color(mix(crate::design::block_fill(&theme), theme.text, 0.06)),
            Shape::Quote => RangeDecoration::new(band.range.clone()).with_style(RangeDecorationStyle::Bar).with_color(theme.text_faint),
            Shape::Bullet => RangeDecoration::new(band.range.clone()).with_style(RangeDecorationStyle::Bullet).with_color(theme.text),
            Shape::Stop => RangeDecoration::new(band.range.clone()).with_style(RangeDecorationStyle::Stop).with_color(theme.text),
        }));
        field.set_hidden_ranges(styled.hidden.clone(), cx);
        field.set_decorations(decorations, cx);
        field.set_range_decorations(grounds, cx);
    }
}

#[cfg(not(feature = "kit-styles"))]
mod kit {
    use super::*;

    pub(super) fn holds(_: &TextareaState, _: &Styled) -> bool {
        true
    }

    pub(super) fn held(_: &TextareaState) -> (usize, usize, usize) {
        (0, 0, 0)
    }

    pub(super) fn give(_: &mut TextareaState, _: &Styled, _: Theme, _: &mut Context<TextareaState>) {}
}

#[cfg(feature = "kit-styles")]
use super::draft_styles::{Ink, Run, Shape};

impl ChatView {
    /// The words of the field, their look or the theme changed: the words are read again, and the field is given the reading where it does not hold it. A caret that was left standing in
    /// a character that is not drawn goes to the edge of it that is nearer, but not in the middle of a key that is being sent on over it (`draft_hop`, which does it when it is done). Nothing
    /// is done while an input method is making up a word: its letters are not read until it is done.
    pub(super) fn restyle(&mut self, cx: &mut Context<Self>) {
        if !DRAWS || self.composing.get() {
            return;
        }
        let theme = self.theme;
        let (len, held) = {
            let field = self.composer.read(cx);
            (field.text().len(), kit::held(field))
        };
        // A draft that is too long is drawn as written, and is not read at every key and every blink of the caret.
        if len > MOST {
            if held != (0, 0, 0) || self.draft_look.styled != Styled::default() {
                self.draft_look.forget();
                self.composer.update(cx, |field, cx| kit::give(field, &self.draft_look.styled, theme, cx));
            }
            return;
        }
        let (text, chips) = {
            let field = self.composer.read(cx);
            (field.value(), field.tokens().iter().map(|chip| chip.range()).collect::<Vec<_>>())
        };
        let fresh = self.draft_look.read(&text, chips, theme);
        if fresh || !kit::holds(self.composer.read(cx), &self.draft_look.styled) {
            self.composer.update(cx, |field, cx| kit::give(field, &self.draft_look.styled, theme, cx));
        }
        let caret = self.composer.read(cx).selected_range();
        if !self.draft_look.hopping && caret.is_empty() && self.draft_look.styled.inside(caret.start).is_some() {
            let at = self.draft_look.styled.out_of(caret.start);
            self.composer.update(cx, |field, cx| field.set_selected_range(at..at, cx));
        }
    }

    /// The draft is drawn as it is written, or as what it says. Only where the field can draw that (`DRAWS`).
    pub(super) fn draft_look_flip(&mut self, cx: &mut Context<Self>) {
        self.draft_look.flip();
        self.restyle(cx);
        cx.notify();
    }

    /// The words of the field and what is selected in them, when the draft hides characters and its reading is of these very words, and no input method is making up a word; else none.
    pub(super) fn draft_read(&self, cx: &App) -> Option<(SharedString, Range<usize>)> {
        if !DRAWS || self.composing.get() || self.draft_look.styled.is_plain() {
            return None;
        }
        let field = self.composer.read(cx);
        let text = field.value();
        (text == self.draft_look.text).then(|| (text, field.selected_range()))
    }

    /// Backspace (`back`) or Delete: the field's own key takes what is selected, so the letter that is seen next to the caret is selected first (`draft_styles::Styled::cut`), and a selection
    /// is made of what is seen (`settled`). A caret at the start of the words that are seen is put at the start of the text, where the keys of the chips before the field know it.
    pub(super) fn draft_take(&mut self, back: bool, cx: &mut Context<Self>) {
        let Some((text, selected)) = self.draft_read(cx) else { return };
        let styled = &self.draft_look.styled;
        let wanted = if selected.is_empty() { styled.cut(&text, selected.start, back) } else { styled.settled(selected.clone()) };
        if wanted != selected {
            self.composer.update(cx, |field, cx| field.set_selected_range(wanted, cx));
        }
    }

    /// Copy and Cut: what is selected takes the stars of every mark whose words it holds all of, so that what is copied reads as it was written and what is cut leaves no stars behind.
    pub(super) fn draft_whole(&mut self, cx: &mut Context<Self>) {
        let Some((_, selected)) = self.draft_read(cx) else { return };
        if selected.is_empty() {
            return;
        }
        let wanted = self.draft_look.styled.settled(selected.clone());
        if wanted != selected {
            self.composer.update(cx, |field, cx| field.set_selected_range(wanted, cx));
        }
    }

    /// A key that moves the caret, or an end of the selection, by a letter or a word. It is let go on to the field, and once the field has moved the end, which stands inside the stars of a
    /// mark or at the place where it began (`Styled::class`), the same key is sent again in this turn of the window, until the end stands at another place of the screen. A key that moved
    /// nothing is not sent again, so a field that holds the end where it is (the start or the end of the words) is never asked for ever.
    pub(super) fn draft_hop(&mut self, key: Box<dyn Action>, window: &mut Window, cx: &mut Context<Self>) {
        if self.draft_read(cx).is_none() {
            return;
        }
        let before = self.composer.read(cx).cursor();
        self.draft_look.hopping = true;
        let view = cx.weak_entity();
        window.defer(cx, move |window, cx| {
            // The key is sent again outside of the update of the Thread, whose own handlers of the key update it.
            let again = view
                .update(cx, |this, cx| {
                    this.draft_look.hopping = false;
                    if this.draft_read(cx).is_none() {
                        return false;
                    }
                    let now = this.composer.read(cx).cursor();
                    this.draft_look.styled.hop_on(before, now)
                })
                .unwrap_or(false);
            if again {
                window.dispatch_action(key, cx);
            } else {
                // The last step of the key: a caret that stands inside what is not drawn, as at the end of the words, goes out of it.
                view.update(cx, |this, cx| this.restyle(cx)).ok();
            }
        });
    }
}

/// The keys of the draft that go by what is seen, for the element that holds the field: it stands before the keys of the chips and of whole letters in the chain of the element, so that
/// what they read is what is seen.
pub(super) trait DraftKeys: InteractiveElement + Sized {
    fn draft_keys(self, cx: &mut Context<ChatView>) -> Self {
        self.capture_action(cx.listener(|this, _: &Backspace, _, cx| this.draft_take(true, cx)))
            .capture_action(cx.listener(|this, _: &Delete, _, cx| this.draft_take(false, cx)))
            .capture_action(cx.listener(|this, _: &gpui_kit::component::input::Copy, _, cx| this.draft_whole(cx)))
            .capture_action(cx.listener(|this, _: &gpui_kit::component::input::Cut, _, cx| this.draft_whole(cx)))
            .capture_action(cx.listener(|this, key: &MoveLeft, window, cx| this.draft_hop(key.boxed_clone(), window, cx)))
            .capture_action(cx.listener(|this, key: &MoveRight, window, cx| this.draft_hop(key.boxed_clone(), window, cx)))
            .capture_action(cx.listener(|this, key: &SelectLeft, window, cx| this.draft_hop(key.boxed_clone(), window, cx)))
            .capture_action(cx.listener(|this, key: &SelectRight, window, cx| this.draft_hop(key.boxed_clone(), window, cx)))
            .capture_action(cx.listener(|this, key: &MoveToNextWord, window, cx| this.draft_hop(key.boxed_clone(), window, cx)))
            .capture_action(cx.listener(|this, key: &MoveToPreviousWord, window, cx| this.draft_hop(key.boxed_clone(), window, cx)))
            .capture_action(cx.listener(|this, key: &SelectToNextWordEnd, window, cx| this.draft_hop(key.boxed_clone(), window, cx)))
            .capture_action(cx.listener(|this, key: &SelectToPreviousWordStart, window, cx| this.draft_hop(key.boxed_clone(), window, cx)))
    }
}

impl<E: InteractiveElement> DraftKeys for E {}
