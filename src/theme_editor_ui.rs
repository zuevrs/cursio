//! The sheet that edits a colour scheme (build185, e1). It opens from Settings, Appearance (`Edit...` and `New scheme...`), and it is a
//! card at the right of the window with a name and five colours: each colour is a swatch and a field for its `#rrggbb`, and there is no wheel and no
//! palette of swatches to choose from. Beside the background it says whether the colours make a light or a dark look (the background decides it, and the word
//! follows the field as the colour is typed). There is no preview of its own: the window is the preview. Every colour that is whole is put on the window
//! as it is typed (the shell does it, `shell/theme_editor.rs`), the sheet itself is drawn in them, and a card that stood in a corner would hide what
//! it is for, so it has no scrim and takes the right of the window only.
//!
//! The rules and the words are `theme::custom::edit` (`Draft`: the five texts, the colours they make, the name, what is said under each); this file
//! draws a `Draft` and hands what was typed to it. `Revert` puts back everything the sheet began with, and closing without a save puts the window
//! back in the look it wore.

use crate::assets;
use crate::controls;
use crate::design::{self, Surface as _};
use crate::field::{Field, FieldEvent};
use crate::import;
use crate::probe::{self, named};
use crate::theme::custom::edit::{self, Draft, Well};
use crate::theme::custom::save;
use crate::theme::{Appearance, Scheme, Theme, to_hsla};
use crate::widgets::{self, Kind};
use crate::workspace::{BAR_HEIGHT, round_button};
use gpui_kit::base::FocusTrapElement as _;
use gpui_kit::component::Disableable as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AppContext as _, ClickEvent, Context, Div, Entity, EventEmitter, FocusHandle, Focusable, InteractiveElement, IntoElement, KeyDownEvent, MouseButton,
    MouseDownEvent, ParentElement, Render, ScrollHandle, SharedString, Stateful, StatefulInteractiveElement, Styled, Subscription, Window, div, px,
};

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

/// How wide the card is, in points: the five colours and their fields with room to spare, and the half of a window of 700 points.
const WIDTH: f32 = 380.0;

/// How much of the window's edge is left round the card.
const MARGIN: f32 = 12.0;

/// How wide the words of a row are, so that the swatches and the fields stand in two columns.
const LABEL: f32 = 84.0;

/// The side of a swatch, in points: the height of a field.
const SWATCH: f32 = 28.0;

/// How wide the word beside the background is (`Light`, `Dark`), so that the field does not move as the word changes. The Russian words are the wider.
const FAMILY: f32 = 56.0;

/// The line under a row keeps its height when it has nothing to say, so that the card does not move as a colour is typed.
const NOTE_HEIGHT: f32 = 16.0;

/// The line over the buttons keeps its height too.
const LINE_HEIGHT: f32 = 22.0;

pub struct ThemeEditorView {
    focus: FocusHandle,
    theme: Theme,
    draft: Draft,
    /// `(id, name)` of every look there is, as it was when the sheet opened: what a name is asked against.
    others: Vec<(String, String)>,
    name: Entity<Field>,
    /// The field of each well, in the order of `Well::ALL`.
    hex: Vec<Entity<Field>>,
    /// What the window was last asked to wear, so that a keystroke that changes no colour asks for nothing.
    shown: Scheme,
    /// Why the last press of Save wrote nothing, in words; what is typed takes it away.
    refusal: Option<SharedString>,
    scroll: ScrollHandle,
    _typing: Vec<Subscription>,
}

impl ThemeEditorView {
    /// The sheet over `base`: the look the window is in. `in_place` changes that look where it stands (a look of the person's own); otherwise the
    /// colours begin as its and are a new look's.
    pub fn new(base: Scheme, in_place: bool, theme: Theme, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let others = edit::looks_there_are();
        let draft = Draft::new(&base, in_place, &others);
        let name = cx.new(|cx| Field::new("Name of the scheme", theme, 13.0, window, cx));
        name.update(cx, |field, cx| field.preset(draft.name(), window, cx));
        let hex: Vec<Entity<Field>> = Well::ALL
            .iter()
            .map(|well| {
                let field = cx.new(|cx| Field::new("#rrggbb", theme, 13.0, window, cx));
                field.update(cx, |field, cx| field.preset(draft.text(*well), window, cx));
                field
            })
            .collect();
        let typing = std::iter::once(&name)
            .chain(hex.iter())
            .map(|field| cx.subscribe(field, |this, _, _: &FieldEvent, cx| this.typed(cx)))
            .collect();
        let view = ThemeEditorView {
            focus: cx.focus_handle(),
            theme,
            shown: draft.preview(),
            refusal: None,
            draft,
            others,
            name,
            hex,
            scroll: ScrollHandle::new(),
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
        for field in std::iter::once(&self.name).chain(self.hex.iter()) {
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
        self.ask_for_preview(cx);
        cx.notify();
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

    /// Types into a field of the sheet, as a script does (the harness step `themeeditor`): `name`, or the word of a well (`background`, `text`, `accent`,
    /// `cursor`, `selection`). What the field held is selected and replaced, as a person's typing does it. Whether there is such a field.
    pub fn type_field(&mut self, which: &str, text: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let field = match which {
            "name" => self.name.clone(),
            other => match Well::ALL.iter().position(|well| well.word() == other) {
                Some(at) => self.hex[at].clone(),
                None => return false,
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

    fn key_down(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        if event.keystroke.key.as_str() == "escape" {
            cx.emit(ThemeEditorEvent::Close);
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
        }
        out.push_str(&format!("  family: {}\n", self.draft.family().name().to_lowercase()));
        out.push_str(&format!("  hard to read: {}\n", if self.draft.hard_to_read() { "yes" } else { "no" }));
        out.push_str(&format!("  changed: {}\n", if self.draft.changed() { "yes" } else { "no" }));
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

    /// The line over the buttons: why Save wrote nothing (in the colour of a refusal), or else that some text is hard to read (in the colour of a warning,
    /// and Save still saves). It keeps its height when it has nothing to say, so that the buttons do not move as a colour is typed, and a refusal that
    /// needs two lines makes it taller.
    fn footer_line(&self) -> Div {
        let (said, tone) = match &self.refusal {
            Some(refusal) => (Some(refusal.clone()), self.theme.danger),
            None if self.draft.hard_to_read() => (Some(SharedString::from(edit::HARD_TO_READ)), self.theme.warn),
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

    /// The row of a name: the words, and the field.
    fn name_row(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let trouble = self.draft.name_trouble(&self.others).map(SharedString::from);
        let field = self.well_of("theme-editor-name".into(), &self.name, trouble.is_some(), window, cx);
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
                    .child(div().w(px(LABEL)).flex_none().text_size(px(12.5)).text_color(theme.text).child("Name"))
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
                            .rounded(px(design::R_SMALL))
                            .bg(colour)
                            .edged(design::edge_on(&theme, colour)),
                        move || swatch_name,
                    ))
                    .child(field)
                    .when(well == Well::Background, |row| row.child(self.family_word())),
            )
            .child(self.note(said))
    }

    /// What the background makes of the look, said beside it: `Light` or `Dark`, as `Draft::family` has it, in the words of the window's language.
    fn family_word(&self) -> Div {
        let word = match self.draft.family() {
            Appearance::Light => tr!("Light"),
            Appearance::Dark => tr!("Dark"),
        };
        named(div().w(px(FAMILY)).flex_none().text_size(px(12.0)).text_color(self.theme.text_dim).child(word), || "theme-editor-family".to_string())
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
                    .child("The window shows each colour as you type it. Revert puts back what the sheet began with, and closing puts the window back."),
            )
            .child(self.name_row(window, cx))
            .children(rows)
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
            .on_mouse_down(MouseButton::Left, |_: &MouseDownEvent, _, cx| cx.stop_propagation())
            .child(
                widgets::card(theme)
                    .w(px(WIDTH))
                    .max_w_full()
                    .max_h(px(height))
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
                                            .child("APPEARANCE"),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(18.0))
                                            .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                            .text_color(theme.text)
                                            .child(if self.draft.is_in_place() { "Edit this scheme" } else { "New scheme" }),
                                    ),
                            )
                            .child(named(
                                round_button("theme-editor-x", assets::CLOSE, theme, 28.0)
                                    .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(ThemeEditorEvent::Close))),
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
                            .child(named(
                                widgets::button("theme-editor-revert", "Revert", Kind::Quiet, theme)
                                    .disabled(!changed)
                                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.revert(window, cx))),
                                || "theme-editor-revert".to_string(),
                            ))
                            .child(named(
                                widgets::button("theme-editor-close", "Close", Kind::Secondary, theme)
                                    .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(ThemeEditorEvent::Close))),
                                || "theme-editor-close".to_string(),
                            ))
                            .child(named(
                                widgets::button("theme-editor-save", "Save", Kind::Primary, theme)
                                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.save(cx))),
                                || "theme-editor-save".to_string(),
                            )),
                    ),
            )
    }
}

#[cfg(all(test, feature = "offscreen"))]
mod window_tests;
