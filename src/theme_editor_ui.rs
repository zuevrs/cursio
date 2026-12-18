//! The sheet that edits a colour scheme (build185, e1). It opens from Settings, Appearance (`Edit...` and `+ New`), and it is a
//! card at the right of the window with a name and five colours: each colour is a swatch and a field for its `#rrggbb`. Under them are the sixteen colours of
//! the terminal (b3355), in two rows of eight swatches, ANSI Standard and ANSI Bright: the one that is pressed has a field under the rows, which is how it is
//! typed in, and what is typed in it is worn by the window like the rest. A swatch that is pressed, of the five or of the sixteen, also opens a picker under its
//! row: a plane of hue and chroma and two bars, Lightness and Chroma (b3356, `picker.rs`); and a swatch of the sixteen that is carried onto another changes places
//! with it. Beside the background the sheet says whether the colours make a light or a dark look
//! (the background decides it, and the word follows the field as the colour is typed), and beside every other colour of the five the number it reads at and
//! whether that is enough (b2773). There is no preview of its own: the window is the preview. Every colour that is whole is put on the window
//! as it is typed (the shell does it, `shell/theme_editor.rs`), the sheet itself is drawn in them, and a card that stood in a corner would hide what
//! it is for, so it has no scrim and takes the right of the window only.
//!
//! The rules and the words are `theme::custom::edit` (`Draft`: the texts of the twenty-one colours, the colours they make, the name, what is said under each);
//! this file draws a `Draft` and hands what was typed to it. `Revert` puts back everything the sheet began with, and closing without a save puts the window
//! back in the look it wore.

use crate::assets;
use crate::controls;
use crate::design::{self, Surface as _};
use crate::field::{Field, FieldEvent};
use crate::import;
use crate::probe::{self, named};
use crate::theme::custom::edit::{self, Draft, Pair, Reading, Slot, Well};
use crate::theme::custom::save;
use crate::theme::{Appearance, Scheme, Theme, names, to_hsla};
use crate::widgets::{self, Kind};
use crate::window_spots;
use crate::workspace::{BAR_HEIGHT, glyph, round_button};
use gpui_kit::base::FocusTrapElement as _;
use gpui_kit::component::Disableable as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, AppContext as _, ClickEvent, Context, Div, Entity, EventEmitter, FocusHandle, Focusable, InteractiveElement, IntoElement, KeyDownEvent,
    MouseButton, MouseDownEvent, MouseMoveEvent, ParentElement, Render, ScrollHandle, SharedString, Stateful, StatefulInteractiveElement, Styled, Subscription, Window, div,
    px,
};

mod from_window;
mod picker;
mod review;

use crate::theme::custom::pick::Pick;
use picker::{Carried, Ghost, Seen};
use crate::design::{Form, Shaped};

/// What the sheet asks of the window.
pub enum ThemeEditorEvent {
    /// The window is to wear these colours while the sheet is open. Nothing is kept anywhere.
    Preview(Scheme),
    /// The sheet is to be put away, and the window put back in the look it wore.
    Close,
    /// The look was written as a file of the folder of looks, under this id. The window is to read the folder, keep the look as its own and put the sheet away.
    Saved(String),
}

impl EventEmitter<ThemeEditorEvent> for ThemeEditorView {}

/// What a colour of the terminal is called, in the words of the window: `Red`, `Bright Red`.
fn ansi_label(at: usize) -> &'static str {
    match at {
        0 => tr!("Black"),
        1 => tr!("Red"),
        2 => tr!("Green"),
        3 => tr!("Yellow"),
        4 => tr!("Blue"),
        5 => tr!("Magenta"),
        6 => tr!("Cyan"),
        7 => tr!("White"),
        8 => tr!("Bright Black"),
        9 => tr!("Bright Red"),
        10 => tr!("Bright Green"),
        11 => tr!("Bright Yellow"),
        12 => tr!("Bright Blue"),
        13 => tr!("Bright Magenta"),
        14 => tr!("Bright Cyan"),
        _ => tr!("Bright White"),
    }
}

/// What the number beside a colour is the number of, in words: the pair of colours that it reads (`edit::Pair`).
fn pair_words(pair: Pair) -> &'static str {
    match pair {
        Pair::TextOnPane => tr!("Text on the background"),
        Pair::WindowInks => tr!("The window's own text on its surfaces"),
        Pair::AccentOnSurface => tr!("The accent as words on a surface"),
        Pair::OnAccentFill => tr!("Words on a button in the accent"),
        Pair::AccentOnChip => tr!("The accent as words on a chip"),
        Pair::CursorOnPane => tr!("The cursor on the background"),
        Pair::LetterOnCursor => tr!("The letter under the cursor"),
        Pair::SelectionOnPane => tr!("A selection against the background"),
        Pair::TextInSelection => tr!("Text inside a selection"),
    }
}

/// How wide the card is, in points: the five colours, their fields and the column of numbers at the right of them, and eight swatches of the terminal in a
/// row, with room to spare.
const WIDTH: f32 = 432.0;

/// How much of the window's edge is left round the card.
const MARGIN: f32 = 12.0;

/// How wide the words of a row are, so that the swatches and the fields stand in two columns: wide enough for `ANSI Standard`.
const LABEL: f32 = 96.0;

/// The side of a swatch, in points: the height of a field.
const SWATCH: f32 = 28.0;

/// How wide the column at the right of the fields is: the word beside the background (`Light`, `Dark`) and, beside every other colour, the number it reads at
/// with the mark of whether that is enough (b2773). The same for every row, so that the fields stand in one column and none moves as a word or a number changes.
const RIGHT: f32 = 84.0;

/// The space between the swatches of a row of the terminal's colours.
const SWATCH_GAP: f32 = 6.0;

/// The line under a row keeps its height when it has nothing to say, so that the card does not move as a colour is typed.
const NOTE_HEIGHT: f32 = 16.0;

/// The line over the buttons keeps its height too.
const LINE_HEIGHT: f32 = 22.0;

/// What the sheet asks when it is left with a change that was not saved (b4268).
const LEAVE_QUESTION: &str = tr_const!("Discard unsaved theme changes?");

pub struct ThemeEditorView {
    focus: FocusHandle,
    theme: Theme,
    draft: Draft,
    /// `(id, name)` of every look there is, as it was when the sheet opened: what a name is asked against.
    others: Vec<(String, String)>,
    name: Entity<Field>,
    /// The field of each well, in the order of `Well::ALL`.
    hex: Vec<Entity<Field>>,
    /// The colour whose swatch was pressed last, a well or one of the terminal: the picker (b3356) stands under its row, and where it is one of the terminal
    /// `ansi_hex` is the field of it. None until one is pressed, and again when the one that is picked is pressed.
    picked: Option<Slot>,
    /// The one field that the colours of the terminal are typed in: sixteen fields would be the height of the sheet again, and a colour is typed in one
    /// at a time. It says the text of `picked` when that is one of the terminal.
    ansi_hex: Entity<Field>,
    /// The colour that the picker made last, as it holds it: the lightness, the chroma and the hue of it, which the eight-bit colour in the field does not keep
    /// (a grey has no hue). It is the colour of the picked slot only while that has the colour that this makes (`held`).
    hold: Pick,
    /// Where the plane and the two bars were drawn last, in the order of `picker::Part`.
    seen: [Seen; 3],
    /// What the window was last asked to wear, so that a keystroke that changes no colour asks for nothing.
    shown: Scheme,
    /// Why the last press of Save wrote nothing, in words; what is typed takes it away.
    refusal: Option<SharedString>,
    /// The place of the walk of made-up names (`theme::names`) that the dice at the end of the name's field comes to at its next press.
    dice: usize,
    scroll: ScrollHandle,
    /// Whether the sheet asks `Discard unsaved theme changes?`: a way out was pressed while there was a change that was not saved (b4268). Typing is the answer Keep editing.
    asking: bool,
    /// What the file that the colours came from gave and did not give, in lines, when the sheet is the review of a theme of VS Code (`review.rs`); none otherwise.
    review_lines: Vec<String>,
    /// The parts of the window under the sheet as the last frame painted them, for a press on the window beside the card (`from_window.rs`).
    parts: from_window::Parts,
    /// What the pointer is over in the window under the sheet.
    over: Option<from_window::Over>,
    /// What the last press on the window found that it cannot pick (a colour that is kept, one that a program chose), as the words that the line over the buttons says.
    found: Option<&'static str>,
    /// While the sheet is open the parts of the window say what they are drawn with.
    _watch: window_spots::Watch,
    _typing: Vec<Subscription>,
}

impl ThemeEditorView {
    /// The sheet over `base`: the look the window is in. `in_place` changes that look where it stands (a look of the person's own); otherwise the
    /// colours begin as its and are a new look's.
    pub fn new(base: Scheme, in_place: bool, theme: Theme, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let others = edit::looks_there_are();
        let draft = Draft::new(&base, in_place, &others);
        let name = cx.new(|cx| Field::new(tr!("Name of the scheme"), theme, 13.0, window, cx));
        name.update(cx, |field, cx| field.preset(draft.name(), window, cx));
        let hex: Vec<Entity<Field>> = Well::ALL
            .iter()
            .map(|well| {
                let field = cx.new(|cx| Field::new("#rrggbb", theme, 13.0, window, cx));
                field.update(cx, |field, cx| field.preset(draft.text(*well), window, cx));
                field
            })
            .collect();
        let ansi_hex = cx.new(|cx| Field::new("#rrggbb", theme, 13.0, window, cx));
        let typing = std::iter::once(&name)
            .chain(hex.iter())
            .chain(std::iter::once(&ansi_hex))
            .map(|field| cx.subscribe(field, |this, _, _: &FieldEvent, cx| this.typed(cx)))
            .collect();
        let view = ThemeEditorView {
            focus: cx.focus_handle(),
            theme,
            shown: draft.preview(),
            refusal: None,
            // The number of looks there are moves the first name of the dice along with each look that is saved, and a sheet opened again does not begin on the same one.
            dice: others.len(),
            draft,
            others,
            name,
            hex,
            picked: None,
            ansi_hex,
            hold: Pick { l: 0.5, c: 0.0, h: 0.0 },
            seen: Default::default(),
            scroll: ScrollHandle::new(),
            asking: false,
            review_lines: Vec::new(),
            parts: Default::default(),
            over: None,
            found: None,
            _watch: window_spots::Watch::begin(),
            _typing: typing,
        };
        window.focus(&view.focus, cx);
        view
    }

    /// The window is in other colours: the sheet and its fields are drawn in them.
    pub fn set_theme(&mut self, theme: Theme, cx: &mut Context<Self>) {
        if self.theme == theme {
            return;
        }
        self.theme = theme;
        for field in std::iter::once(&self.name).chain(self.hex.iter()).chain(std::iter::once(&self.ansi_hex)) {
            field.update(cx, |field, cx| field.set_theme(theme, cx));
        }
        cx.notify();
    }

    pub fn take_keyboard(&self, window: &mut Window, cx: &mut gpui_kit::App) {
        window.focus(&self.focus, cx);
    }

    /// Something was typed in a field: the draft reads every field again, and the window is asked to wear the colours when they are different.
    fn typed(&mut self, cx: &mut Context<Self>) {
        self.refusal = None;
        self.found = None;
        // A person who types again has answered the question: Keep editing.
        self.asking = false;
        let name = self.name.read(cx).text().to_string();
        if name != self.draft.name() {
            self.draft.set_name(&name);
        }
        for (well, field) in Well::ALL.iter().zip(self.hex.iter()) {
            let text = field.read(cx).text();
            if text != self.draft.text(*well) {
                self.draft.set_text(*well, text);
            }
        }
        if let Some(slot @ Slot::Ansi(_)) = self.picked {
            let text = self.ansi_hex.read(cx).text();
            if text != self.draft.slot_text(slot) {
                self.draft.set_slot_text(slot, text);
            }
        }
        self.ask_for_preview(cx);
        cx.notify();
    }

    fn ask_for_preview(&mut self, cx: &mut Context<Self>) {
        let wanted = self.draft.preview();
        if wanted != self.shown {
            self.shown = wanted;
            cx.emit(ThemeEditorEvent::Preview(wanted));
        }
    }

    /// Everything is put back as the sheet found it: the fields, the name, and the window.
    fn revert(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.refusal = None;
        self.draft.revert();
        let name = self.draft.name().to_string();
        self.name.update(cx, |field, cx| field.preset(&name, window, cx));
        for (well, field) in Well::ALL.iter().zip(self.hex.iter()) {
            let text = self.draft.text(*well).to_string();
            field.update(cx, |field, cx| field.preset(&text, window, cx));
        }
        self.show_picked(window, cx);
        self.ask_for_preview(cx);
        cx.notify();
    }

    /// The dice was pressed: the name's field says a made-up name that no look has and that is not what it said a moment ago, and the draft has it too. It is put in the
    /// field as typed text is, so the field stays one to type in, and the keyboard is in it.
    fn make_up_name(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let held = self.name.read(cx).text().to_string();
        let name = names::made_up(self.dice, &|name| edit::same_name(name, &held) || self.others.iter().any(|(_, other)| edit::same_name(other, name)));
        self.dice = self.dice.wrapping_add(1);
        self.refusal = None;
        // The dice is editing, as typing is: a person who throws it has answered the question that was over the buttons.
        self.asking = false;
        self.draft.set_name(&name);
        self.name.update(cx, |field, cx| field.preset(&name, window, cx));
        let focus = self.name.read(cx).focus.clone();
        window.focus(&focus, cx);
        cx.notify();
    }

    /// The swatch of a colour was pressed: the picker stands under its row, and the keyboard goes to the field that it is typed in (the row's own for a well, the
    /// one under the rows for a colour of the terminal). Pressed again, the colour is put away, and its picker and field with it.
    fn pick(&mut self, slot: Slot, window: &mut Window, cx: &mut Context<Self>) {
        if self.picked == Some(slot) {
            self.picked = None;
            window.focus(&self.focus, cx);
        } else {
            self.pick_only(slot, window, cx);
            let focus = self.field_of(slot).read(cx).focus.clone();
            window.focus(&focus, cx);
        }
        cx.notify();
    }

    /// This colour is the one that the picker is for, whether it was or not.
    fn pick_only(&mut self, slot: Slot, window: &mut Window, cx: &mut Context<Self>) {
        self.picked = Some(slot);
        self.show_picked(window, cx);
    }

    /// The field that a colour is typed in: the well's own, and for the sixteen of the terminal the one that is shared.
    fn field_of(&self, slot: Slot) -> &Entity<Field> {
        match slot {
            Slot::Well(well) => Well::ALL.iter().zip(&self.hex).find(|(each, _)| **each == well).map_or(&self.ansi_hex, |(_, field)| field),
            Slot::Ansi(_) => &self.ansi_hex,
        }
    }

    /// The field of this colour says the text that the draft has for it.
    fn show_text(&mut self, slot: Slot, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.draft.slot_text(slot).to_string();
        let field = self.field_of(slot).clone();
        field.update(cx, |field, cx| field.preset(&text, window, cx));
    }

    /// The field under the rows says the text of the colour of the terminal that is picked.
    fn show_picked(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(slot @ Slot::Ansi(_)) = self.picked {
            self.show_text(slot, window, cx);
        }
    }

    /// Save was pressed: the look is written as a file of the folder of looks and the window is told its id, or the reason that nothing was written is
    /// said over the buttons. A pair of colours that is hard to read is no reason: it is told (`Some text is hard to read`) and saved.
    fn save(&mut self, cx: &mut Context<Self>) {
        let dir = import::schemes_dir();
        match save::plan(&self.draft, &dir).and_then(|plan| save::write(&dir, &plan).map(|_| plan.id)) {
            Ok(id) => cx.emit(ThemeEditorEvent::Saved(id)),
            Err(said) => {
                self.refusal = Some(said.into());
                cx.notify();
            }
        }
    }

    /// Types into a field of the sheet, as a script does (the harness step `themeeditor`): `name`, the word of a well (`background`, `text`, `accent`,
    /// `cursor`, `selection`), or the word of a colour of the terminal (`red`, `bright_red`; its swatch is pressed first, as a person's hand would, so that the
    /// field under the rows is its own). What the field held is selected and replaced, as a person's typing does it. Whether there is such a field.
    pub fn type_field(&mut self, which: &str, text: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let field = match which {
            "name" => self.name.clone(),
            other => match Well::ALL.iter().position(|well| well.word() == other) {
                Some(at) => self.hex[at].clone(),
                None => match Slot::of_word(other) {
                    Some(slot @ Slot::Ansi(_)) => {
                        self.pick_only(slot, window, cx);
                        self.ansi_hex.clone()
                    }
                    _ => return false,
                },
            },
        };
        field.update(cx, |field, cx| {
            if text.is_empty() {
                field.clear(window, cx);
            } else {
                field.select_all(window, cx);
                field.type_text(text, window, cx);
            }
        });
        // The field has the text now and the sheet hears of it when this is done; the one field of the colours of the terminal is typed in for another colour
        // by the next word, so the sheet reads it here, before that.
        self.typed(cx);
        true
    }

    /// A person typing a name, as a test does it.
    #[cfg(test)]
    pub(crate) fn type_name(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        assert!(self.type_field("name", text, window, cx));
    }

    /// A press of Save, as a test does it.
    #[cfg(test)]
    pub(crate) fn press_save(&mut self, cx: &mut Context<Self>) {
        self.save(cx);
    }

    /// A person typing a colour into the field of a well, as a test does it: what the field held is selected and replaced.
    #[cfg(test)]
    pub(crate) fn type_in(&mut self, well: Well, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        assert!(self.type_field(well.word(), text, window, cx), "a well of the sheet");
    }

    /// A press of Revert, as a test does it.
    #[cfg(test)]
    pub(crate) fn press_revert(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.revert(window, cx);
    }

    /// Every way out of the sheet (the cross, Close, Escape, the key that closes a pane) comes here: the sheet goes at once where nothing was changed since it opened, and asks first where
    /// something was (b4268). A way out pressed again while the question is open is not an answer to it.
    fn leave(&mut self, cx: &mut Context<Self>) {
        if self.draft.changed() {
            self.asking = true;
            cx.notify();
        } else {
            cx.emit(ThemeEditorEvent::Close);
        }
    }

    /// Keep editing: the question is put away and everything stays where it was.
    fn keep_editing(&mut self, cx: &mut Context<Self>) {
        self.asking = false;
        cx.notify();
    }

    /// Discard: the sheet goes, and the window is put back in the look it wore (the shell does that on `Close`). Nothing was written.
    fn discard(&mut self, cx: &mut Context<Self>) {
        self.asking = false;
        cx.emit(ThemeEditorEvent::Close);
    }

    fn key_down(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        if event.keystroke.key.as_str() == "escape" {
            // Escape on the question is Keep editing, as it is the way out of everything else that asks.
            if self.asking {
                self.keep_editing(cx);
            } else {
                self.leave(cx);
            }
            cx.stop_propagation();
        }
    }

    /// What the sheet says of itself, for a script (`describe`): the mode, the name, each colour as its field says it and as the window wears it, and
    /// what is said under each.
    pub fn describe(&self) -> String {
        let mut out = String::from("theme editor: open\n");
        out.push_str(&format!("  mode: {}\n", if self.draft.is_in_place() { "edit" } else { "new" }));
        out.push_str(&format!("  name: {}\n", self.draft.name()));
        if let Some(trouble) = self.draft.name_trouble(&self.others) {
            out.push_str(&format!("  name says: {trouble}\n"));
        }
        for well in Well::ALL {
            out.push_str(&format!("  {}: {} (worn {})\n", well.word(), self.draft.text(well), edit::hex(self.draft.tokens().get(well))));
            if let Some(trouble) = self.draft.trouble(well) {
                out.push_str(&format!("    says: {trouble}\n"));
            }
            if let Some(worry) = self.draft.worry(well) {
                out.push_str(&format!("    worry: {worry}\n"));
            }
            if let Some(reading) = self.draft.reading(well) {
                let verdict = if reading.passes() { "pass" } else { "fail" };
                out.push_str(&format!("    reads: {} {verdict} (needs {}), {}\n", reading.text(), reading.floor_text(), pair_words(reading.pair).to_lowercase()));
            }
        }
        for slot in Slot::ansi() {
            out.push_str(&format!("  ansi {}: {} (worn {})\n", slot.word(), self.draft.slot_text(slot), edit::hex(self.draft.slot_colour(slot))));
            if let Some(trouble) = self.draft.slot_trouble(slot) {
                out.push_str(&format!("    says: {trouble}\n"));
            }
        }
        if let Some(picked) = self.picked {
            out.push_str(&format!("  picked: {}\n", picked.word()));
        }
        out.push_str(&self.describe_window());
        for line in &self.review_lines {
            out.push_str(&format!("  review: {line}\n"));
        }
        out.push_str(&format!("  family: {}\n", self.draft.family().name().to_lowercase()));
        out.push_str(&format!("  hard to read: {}\n", if self.draft.hard_to_read() { "yes" } else { "no" }));
        out.push_str(&format!("  changed: {}\n", if self.draft.changed() { "yes" } else { "no" }));
        if self.asking {
            out.push_str(&format!("  asking: {}\n", tr!(LEAVE_QUESTION)));
        }
        if let Some(refusal) = &self.refusal {
            out.push_str(&format!("  save says: {refusal}\n"));
        }
        out
    }

    // ---- drawing --------------------------------------------------------------------------------------------------------------

    /// A line under a row, of its own: it says what is wrong (in the colour of a refusal) or what is hard to read (in the colour of a warning), and when
    /// nothing is wrong it is as tall and empty. The `bool` is whether it is a refusal.
    fn note(&self, said: Option<(SharedString, bool)>) -> Div {
        let tone = if said.as_ref().is_some_and(|(_, refused)| *refused) { self.theme.danger } else { self.theme.warn };
        div()
            .h(px(NOTE_HEIGHT))
            .flex_none()
            .pl(px(LABEL + controls::MD))
            .text_size(px(11.5))
            .text_color(tone)
            .when_some(said, |note, (said, _)| note.child(said))
    }

    /// The line over the buttons: the question that the sheet asks before it goes with a change that was not saved (in the colour of the text, b4268), or why Save wrote nothing (in the
    /// colour of a refusal), or else that some text is hard to read (in the colour of a warning, and Save still saves). It keeps its height when it has nothing to say, so that the
    /// buttons do not move as a colour is typed, and a refusal that needs two lines makes it taller.
    fn footer_line(&self) -> Div {
        let (said, tone) = match &self.refusal {
            _ if self.asking => (Some(SharedString::from(tr!(LEAVE_QUESTION))), self.theme.text),
            Some(refusal) => (Some(refusal.clone()), self.theme.danger),
            None if self.found.is_some() => (self.found_words(), self.theme.text_dim),
            None if self.draft.hard_to_read() => (Some(SharedString::from(tr!(edit::HARD_TO_READ))), self.theme.warn),
            None => (None, self.theme.warn),
        };
        div()
            .min_h(px(LINE_HEIGHT))
            .flex_none()
            .px(px(24.0))
            .py(px(2.0))
            .text_right()
            .text_size(px(12.0))
            .text_color(tone)
            .when_some(said, |line, said| line.child(said))
    }

    /// The buttons of the footer at rest: Revert, Close and Save.
    fn buttons(&self, changed: bool, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let theme = self.theme;
        vec![
            named(
                widgets::button("theme-editor-revert", tr!("Revert"), Kind::Quiet, theme)
                    .disabled(!changed)
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.revert(window, cx))),
                || "theme-editor-revert".to_string(),
            )
            .into_any_element(),
            named(
                widgets::button("theme-editor-close", tr!("Close"), Kind::Secondary, theme).on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.leave(cx))),
                || "theme-editor-close".to_string(),
            )
            .into_any_element(),
            named(
                widgets::button("theme-editor-save", tr!("Save"), Kind::Primary, theme).on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.save(cx))),
                || "theme-editor-save".to_string(),
            )
            .into_any_element(),
        ]
    }

    /// The two answers to the question that is asked before the sheet goes with a change that was not saved (b4268): Discard, and Keep editing, which is the one that is lit.
    fn leave_buttons(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let theme = self.theme;
        vec![
            named(
                controls::destructive_button("theme-editor-discard", tr!("Discard"), false, theme).on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.discard(cx))),
                || "theme-editor-discard".to_string(),
            )
            .into_any_element(),
            named(
                widgets::button("theme-editor-keep", tr!("Keep editing"), Kind::Primary, theme).on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.keep_editing(cx))),
                || "theme-editor-keep".to_string(),
            )
            .into_any_element(),
        ]
    }

    /// A field in its well: a click puts the keyboard in it, and the keyboard being there is seen.
    fn well_of(&self, id: SharedString, field: &Entity<Field>, refused: bool, window: &Window, cx: &mut Context<Self>) -> Stateful<Div> {
        let theme = self.theme;
        let focus = field.read(cx).focus.clone();
        let state = if refused {
            controls::FieldState::Refused
        } else if focus.is_focused(window) {
            controls::FieldState::Focused
        } else {
            controls::FieldState::Rest
        };
        let probe_name = id.to_string();
        named(
            controls::field_well(&theme, state)
                .id(id)
                .relative()
                .flex_1()
                .min_w_0()
                .cursor_text()
                .on_mouse_down(MouseButton::Left, move |_: &MouseDownEvent, window, cx| {
                    window.focus(&focus, cx);
                    cx.stop_propagation();
                })
                .child(div().flex_1().min_w_0().child(field.clone())),
            move || probe_name,
        )
    }

    /// The row of a name: the words, and the field, with the dice at the right end of it, inside its well, which makes up a name.
    fn name_row(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let trouble = self.draft.name_trouble(&self.others).map(SharedString::from);
        let dice = named(
            controls::small_button("theme-editor-name-dice", assets::DICE, theme)
                .on(design::Tone::Well)
                .tip(tr!("Make up a name"), None)
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                    cx.stop_propagation();
                    this.make_up_name(window, cx);
                })),
            || "theme-editor-name-dice".to_string(),
        );
        let field = self.well_of("theme-editor-name".into(), &self.name, trouble.is_some(), window, cx).child(dice);
        div()
            .flex_none()
            .flex()
            .flex_col()
            .child(
                div()
                    .h(px(controls::CONTROL))
                    .flex()
                    .items_center()
                    .gap(px(controls::MD))
                    .child(div().w(px(LABEL)).flex_none().text_size(px(12.5)).text_color(theme.text).child(tr!("Name")))
                    .child(field),
            )
            .child(self.note(trouble.map(|said| (said, true))))
    }

    /// The row of a colour: its words, a swatch of what the window wears for it, and the field of its `#rrggbb`.
    fn well_row(&self, at: usize, well: Well, window: &Window, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let colour = to_hsla(self.draft.tokens().get(well));
        let trouble = self.draft.trouble(well).map(SharedString::from);
        let field = self.well_of(format!("theme-editor-{}-hex", well.word()).into(), &self.hex[at], trouble.is_some(), window, cx);
        // A colour that is not whole is a refusal and is told first; a whole one that is hard to read is only told.
        let said = trouble.map(|said| (said, true)).or_else(|| self.draft.worry(well).map(|said| (SharedString::from(said), false)));
        let swatch_name = format!("theme-editor-{}-swatch", well.word());
        let slot = Slot::Well(well);
        let picked = self.picked == Some(slot);
        div()
            .flex_none()
            .flex()
            .flex_col()
            .child(
                div()
                    .h(px(controls::CONTROL))
                    .flex()
                    .items_center()
                    .gap(px(controls::MD))
                    .child(div().w(px(LABEL)).flex_none().text_size(px(12.5)).text_color(theme.text).child(well.label()))
                    .child(named(
                        div()
                            .id(SharedString::from(swatch_name.clone()))
                            .size(px(SWATCH))
                            .flex_none()
                            .shaped(Form::Mark)
                            .bg(colour)
                            .when(picked, |swatch| swatch.shadow(controls::focus_ring(&theme)))
                            .edged(design::edge_on(&theme, colour))
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.pick(slot, window, cx))),
                        move || swatch_name,
                    ))
                    .child(field)
                    .child(self.right_cell(well)),
            )
            .child(self.note(said))
            .children(picked.then(|| self.picker(slot, cx)))
    }

    /// What the background makes of the look, said beside it: `Light` or `Dark`, as `Draft::family` has it, in the words of the window's language.
    fn family_word(&self) -> Div {
        let word = match self.draft.family() {
            Appearance::Light => tr!("Light"),
            Appearance::Dark => tr!("Dark"),
        };
        named(div().w(px(RIGHT)).flex_none().text_size(px(12.0)).text_color(self.theme.text_dim).child(word), || "theme-editor-family".to_string())
    }

    /// The column at the right of a field: the word of the family beside the background, and beside every other colour the number it reads at.
    fn right_cell(&self, well: Well) -> AnyElement {
        match self.draft.reading(well) {
            _ if well == Well::Background => self.family_word().into_any_element(),
            Some(reading) => self.reading_cell(well, reading).into_any_element(),
            None => div().w(px(RIGHT)).flex_none().into_any_element(),
        }
    }

    /// The number a colour reads at, to 1, and a tick when that reaches the floor of its pair or a cross when it does not (b2773). The pair is told when the pointer
    /// rests on it, with the floor, so that a number that stands alone is read for what it is of.
    fn reading_cell(&self, well: Well, reading: Reading) -> Stateful<Div> {
        let theme = self.theme;
        let (passes, floor) = (reading.passes(), reading.floor_text());
        let tone = if passes { theme.ok } else { theme.danger };
        let hint = if passes { tr_f!("Reaches the {floor} that it needs", floor = floor) } else { tr_f!("Under the {floor} that it needs", floor = floor) };
        let name = format!("theme-editor-{}-contrast", well.word());
        named(
            div()
                .id(SharedString::from(name.clone()))
                .w(px(RIGHT))
                .flex_none()
                .flex()
                .items_center()
                .gap(px(6.0))
                .text_size(px(12.0))
                .text_color(theme.text_dim)
                .child(reading.text())
                .child(glyph(if passes { assets::CHECK } else { assets::CLOSE }, controls::ICON_SMALL, tone))
                .tooltip(widgets::tip_with(pair_words(reading.pair).to_string(), hint, theme)),
            move || name,
        )
    }

    /// A swatch of a colour of the terminal, in the colour it has as the sheet stands: pressed, it picks the colour, and the field under the rows is its own. The
    /// one that is picked has the ring that the keyboard has. Carried onto another swatch it changes places with it (b3356), and the one it is over has the ring
    /// while it is.
    fn ansi_swatch(&self, at: usize, cx: &mut Context<Self>) -> Stateful<Div> {
        let theme = self.theme;
        let slot = Slot::Ansi(at);
        let colour = to_hsla(self.draft.slot_colour(slot));
        let name = format!("theme-editor-ansi-{}", slot.word());
        let picked = self.picked == Some(slot);
        named(
            div()
                .id(SharedString::from(name.clone()))
                .size(px(SWATCH))
                .flex_none()
                .shaped(Form::Chip)
                .bg(colour)
                .when(picked, |swatch| swatch.shadow(controls::focus_ring(&theme)))
                .edged(design::edge_on(&theme, colour))
                .cursor_pointer()
                .tooltip(widgets::tip_with(ansi_label(at).to_string(), edit::hex(self.draft.slot_colour(slot)), theme))
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.pick(slot, window, cx)))
                .on_drag(Carried(at), move |_, grab, _, cx| cx.new(|_| Ghost::of(colour, theme, grab)))
                .drag_over::<Carried>(move |style, carried, _, _| if carried.0 == at { style } else { style.shadow(controls::focus_ring(&theme)) })
                .on_drop(cx.listener(move |this, carried: &Carried, window, cx| {
                    cx.stop_propagation();
                    this.swap_swatches(carried.0, at, window, cx);
                })),
            move || name,
        )
    }

    /// A line under a row of swatches that says what can be done with them, in the quiet colour; as tall and empty when it has nothing to say.
    fn hint(&self, said: Option<&'static str>) -> Div {
        div()
            .h(px(NOTE_HEIGHT))
            .flex_none()
            .pl(px(LABEL + controls::MD))
            .text_size(px(11.5))
            .text_color(self.theme.text_dim)
            .when_some(said, |line, said| line.child(said))
    }

    /// A row of eight colours of the terminal: the words of the row and the swatches, and under them a line that says what else can be done with them, if it is
    /// given one.
    fn ansi_row(&self, label: &'static str, first: usize, hint: Option<&'static str>, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        div()
            .flex_none()
            .flex()
            .flex_col()
            .child(
                div()
                    .h(px(controls::CONTROL))
                    .flex()
                    .items_center()
                    .gap(px(controls::MD))
                    .child(div().w(px(LABEL)).flex_none().text_size(px(12.5)).text_color(theme.text).child(label))
                    .child(div().flex().items_center().gap(px(SWATCH_GAP)).children((first..first + 8).map(|at| self.ansi_swatch(at, cx)))),
            )
            .child(self.hint(hint))
    }

    /// The row of the colour of the terminal that is picked, when one is: its words, its colour and the field that it is typed in. It is what a well's row
    /// is, so the field stands where the others do.
    fn ansi_picked_row(&self, window: &Window, cx: &mut Context<Self>) -> Option<Div> {
        let slot @ Slot::Ansi(at) = self.picked? else { return None };
        let theme = self.theme;
        let colour = to_hsla(self.draft.slot_colour(slot));
        let trouble = self.draft.slot_trouble(slot).map(SharedString::from);
        let field = self.well_of("theme-editor-ansi-hex".into(), &self.ansi_hex, trouble.is_some(), window, cx);
        Some(
            div()
                .flex_none()
                .flex()
                .flex_col()
                .child(
                    div()
                        .h(px(controls::CONTROL))
                        .flex()
                        .items_center()
                        .gap(px(controls::MD))
                        .child(div().w(px(LABEL)).flex_none().truncate().text_size(px(12.5)).text_color(theme.text).child(ansi_label(at)))
                        .child(div().size(px(SWATCH)).flex_none().shaped(Form::Mark).bg(colour).edged(design::edge_on(&theme, colour)))
                        .child(field)
                        .child(div().w(px(RIGHT)).flex_none()),
                )
                .child(self.note(trouble.map(|said| (said, true))))
                .child(self.picker(slot, cx)),
        )
    }

    /// The sixteen colours of the terminal, standard and bright, with the row of the one that is picked under them.
    fn ansi_rows(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        div()
            .flex_none()
            .flex()
            .flex_col()
            .mt(px(controls::MD))
            .child(self.ansi_row(tr!("ANSI Standard"), 0, None, cx))
            .child(self.ansi_row(tr!("ANSI Bright"), 8, Some(tr!("Drag one onto another to swap them")), cx))
            .children(self.ansi_picked_row(window, cx))
    }

    fn body(&self, window: &Window, cx: &mut Context<Self>) -> Stateful<Div> {
        let rows: Vec<Div> = Well::ALL.iter().enumerate().map(|(at, well)| self.well_row(at, *well, window, cx)).collect();
        div()
            .id("theme-editor-body")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .px(px(24.0))
            .pb(px(12.0))
            .flex()
            .flex_col()
            .child(
                div()
                    .flex_none()
                    .pb(px(controls::MD))
                    .text_size(px(12.0))
                    .text_color(self.theme.text_dim)
                    .child(tr!("The window shows each color as you type it. Revert puts back what the sheet began with, and closing puts the window back."))
                    .child(div().pt(px(4.0)).child(tr!("Press a part of the window to pick its color. The parts that share it are outlined."))),
            )
            .children(self.review_block().map(|block| named(block, || "theme-editor-review".to_string())))
            .child(self.name_row(window, cx))
            .children(rows)
            .child(self.ansi_rows(window, cx))
    }
}

impl Focusable for ThemeEditorView {
    fn focus_handle(&self, _: &gpui_kit::App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for ThemeEditorView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        probe::forget();
        // What the sheet is made of is no part of the window under it: its own buttons say nothing of what they are drawn with (`window_spots`).
        let _quiet = window_spots::Quiet::begin();
        let theme = self.theme;
        let viewport = window.viewport_size();
        let top = BAR_HEIGHT + MARGIN;
        let height = (f32::from(viewport.height) - top - MARGIN).max(240.0);
        let body = self.body(window, cx);
        let changed = self.draft.changed();
        // Tab walks the stops of the sheet and no others: the ones of the window under it are not to be reached from it.
        div()
            .id("theme-editor")
            .focus_trap("theme-editor-trap", &self.focus)
            .key_context("ThemeEditor")
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .occlude()
            .flex()
            .justify_end()
            .items_start()
            .pt(px(top))
            .px(px(MARGIN))
            .on_key_down(cx.listener(Self::key_down))
            // The key that closes a pane is a way out of the sheet like the others: it asks where a change was not saved, and is no answer to the question (b4268).
            .on_action(cx.listener(|this, _: &crate::actions::ClosePane, _, cx| {
                this.leave(cx);
                cx.stop_propagation();
            }))
            // The window beside the card is what a colour is picked from: a press on it is no press on what is under the sheet, and finds the colour that the part is drawn with (`from_window.rs`).
            .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, window, cx| this.point_at(event, window, cx)))
            .on_mouse_down(MouseButton::Left, cx.listener(|this, event: &MouseDownEvent, window, cx| this.press_window(event, window, cx)))
            .child(self.outlines())
            .child(
                widgets::card(theme)
                    .w(px(WIDTH))
                    .max_w_full()
                    .max_h(px(height))
                    .on_mouse_move(cx.listener(|this, _: &MouseMoveEvent, _, cx| {
                        this.point_at_the_card(cx);
                        cx.stop_propagation();
                    }))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _: &MouseDownEvent, window, cx| {
                            window.focus(&this.focus, cx);
                            cx.stop_propagation();
                        }),
                    )
                    .child(
                        div()
                            .flex_none()
                            .px(px(24.0))
                            .pt(px(18.0))
                            .pb(px(12.0))
                            .flex()
                            .items_start()
                            .gap(px(12.0))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .gap(px(4.0))
                                    .child(
                                        div()
                                            .text_size(px(11.5))
                                            .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                            .text_color(theme.text_dim)
                                            .child(tr!("APPEARANCE")),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(18.0))
                                            .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                            .text_color(theme.text)
                                            .child(if self.draft.is_in_place() { tr!("Edit this scheme") } else { tr!("New scheme") }),
                                    ),
                            )
                            .child(named(
                                round_button("theme-editor-x", assets::CLOSE, theme, 28.0).on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.leave(cx))),
                                || "theme-editor-x".to_string(),
                            )),
                    )
                    .child(div().h(px(1.0)).flex_none().bg(theme.overlay_border))
                    .child(widgets::scrolling(body, &self.scroll))
                    .child(div().h(px(1.0)).flex_none().bg(theme.overlay_border))
                    .child(self.footer_line())
                    .child(
                        div()
                            .h(px(56.0))
                            .flex_none()
                            .px(px(24.0))
                            .flex()
                            .items_center()
                            .justify_end()
                            .gap(px(10.0))
                            .children(if self.asking { self.leave_buttons(cx) } else { self.buttons(changed, cx) }),
                    ),
            )
    }
}

#[cfg(all(test, feature = "offscreen"))]
mod window_tests;
#[cfg(all(test, feature = "offscreen"))]
mod readings_window_tests;
#[cfg(all(test, feature = "offscreen"))]
mod ansi_window_tests;
#[cfg(all(test, feature = "offscreen"))]
mod picker_window_tests;
#[cfg(all(test, feature = "offscreen"))]
mod dice_window_tests;
// Leaving the sheet with a change that was not saved asks first (b4268).
#[cfg(all(test, feature = "offscreen"))]
mod leave_window_tests;
#[cfg(all(test, feature = "offscreen"))]
mod from_window_window_tests;
#[cfg(all(test, feature = "offscreen"))]
mod review_window_tests;
