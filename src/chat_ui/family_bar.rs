//! The roster over a chat's field of the panes that the chat started (`cursio agent start` from its agent): a head that says how many were
//! started and what of them wants the person, and a row for each pane with how it stands, what it does, the way to it (Open) and the way
//! to stop it (Stop). A pane that asks has its question under its row and a place to answer it where it stands; what is written there is
//! typed into that pane, as an answer in the rail is. A start that the caps refused is one line over the list.
//!
//! What the panes are, and who started them, is the window's to say (`family::Source`): the chat knows no panes. It draws what it is
//! told and tells the window what the person pressed (`ChatEvent::FamilyOpen|FamilyStop|FamilyAnswer`).

use super::*;
use crate::controls::{self, FieldState};
use crate::family::{self, Bar, Kin};
use crate::rail::Look;

/// How tall the list is at most before it scrolls: six panes fit when one of them asks.
const MOST_HEIGHT: f32 = 230.0;

/// What the chat keeps of the roster between frames.
#[derive(Default)]
pub(super) struct Roster {
    /// What the window tells of the panes that the chat started.
    source: Option<family::Source>,
    /// Whether the person shut the list under the head. It stands open until then.
    shut: bool,
    /// The field of the answer to each pane that asks: made when the pane begins to ask, let go of when it does not.
    fields: HashMap<u32, Entity<Field>>,
    /// The panes whose rows were drawn the last time, to forget the names of the rows that went.
    shown: Vec<u32>,
}

/// The names of the controls of one row, which a script clicks.
fn names(pane: u32) -> [String; 5] {
    ["row", "open", "stop", "answer", "field"].map(|what| format!("chat-family-{what}-{pane}"))
}

impl ChatView {
    /// What the roster lists is given by the window, which knows the panes and who started them.
    pub fn set_family_source(&mut self, source: family::Source) {
        self.family.source = Some(source);
    }

    /// The place to answer a pane that has the keyboard, if one has it: what is typed is for it, and not for the message.
    pub(super) fn family_field_in_use(&self, window: &Window, cx: &App) -> Option<Entity<Field>> {
        self.family.fields.values().find(|field| field.read(cx).focus.is_focused(window)).cloned()
    }

    fn toggle_family(&mut self, cx: &mut Context<Self>) {
        self.family.shut = !self.family.shut;
        cx.notify();
    }

    /// What was written in the answer to a pane goes to the window to be typed into that pane, and the field is empty again.
    fn family_answer(&mut self, pane: u32, window: &mut Window, cx: &mut Context<Self>) {
        let Some(field) = self.family.fields.get(&pane).cloned() else {
            return;
        };
        let words = field.read(cx).text().trim().to_string();
        if words.is_empty() {
            return;
        }
        field.update(cx, |field, cx| field.clear(window, cx));
        cx.emit(ChatEvent::FamilyAnswer(pane, words));
        cx.notify();
    }

    /// The roster over the field: the panes that this chat started, when it started any (or a start was refused).
    pub(super) fn family_bar(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let bar = self.family.source.as_ref().map(|source| source(cx)).unwrap_or_default();
        let shown: Vec<u32> = bar.kids.iter().map(|kin| kin.pane).collect();
        for gone in self.family.shown.iter().filter(|pane| !shown.contains(pane)) {
            names(*gone).iter().for_each(|name| forget_named(name));
        }
        self.family.shown = shown;
        if bar.is_empty() {
            self.family.fields.clear();
            forget_named("chat-family-");
            return None;
        }
        let theme = self.theme;
        // A place to answer for each pane that asks, and none for a pane that does not.
        self.family.fields.retain(|pane, _| bar.kids.iter().any(|kin| kin.pane == *pane && kin.look == Look::Waiting));
        for kin in bar.kids.iter().filter(|kin| kin.look == Look::Waiting) {
            self.family.fields.entry(kin.pane).or_insert_with(|| cx.new(|cx| Field::new("Answer\u{2026}", theme, 12.5, window, cx)));
        }
        let open = !self.family.shut && !bar.kids.is_empty();
        if !open {
            for kin in &bar.kids {
                names(kin.pane).iter().for_each(|name| forget_named(name));
            }
        }
        let view = cx.entity().downgrade();
        let rows = open.then(|| {
            let answers: Vec<(u32, Entity<Field>, bool)> = self
                .family
                .fields
                .iter()
                .map(|(pane, field)| (*pane, field.clone(), field.read(cx).focus.is_focused(window)))
                .collect();
            let refusal = bar.refused.as_ref().filter(|_| !bar.kids.is_empty()).map(|note| refusal_line(note, theme));
            let list = div()
                .id("chat-family-list")
                .w_full()
                .max_h(px(MOST_HEIGHT))
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .gap(px(S2))
                .px(px(S3))
                .py(px(S2))
                .children(refusal)
                .children(bar.kids.iter().map(|kin| {
                    let answer = answers.iter().find(|(pane, ..)| *pane == kin.pane).map(|(_, field, focused)| (field.clone(), *focused));
                    kin_row(kin, answer, theme, &view)
                }));
            named(list, || "chat-family-list".to_string())
        });
        let head = head_of(&bar, open, theme, &view);
        // A card of the card's own tone and radius, as the roster of the agents of the chat itself is: the head and the list are of one
        // tone, so a line of one point stands between them.
        Some(
            named(div(), || "chat-family-card".to_string())
                .w_full()
                .min_w_0()
                .mb(px(S1))
                .flex()
                .flex_col()
                .overflow_hidden()
                .rounded(px(design::R_PANEL))
                .bg(field_ground(theme))
                .child(head)
                .children(rows.is_some().then(|| dock_divider(theme)))
                .children(rows)
                .into_any_element(),
        )
    }
}

/// The head: a branch, how many panes the chat started and what of them wants the person, and the chevron that opens or shuts the list.
/// With no pane started and a start refused, it is the refusal.
fn head_of(bar: &Bar, open: bool, theme: Theme, view: &WeakEntity<ChatView>) -> AnyElement {
    let toggle = view.clone();
    let dim = dim(theme);
    let refused_only = bar.kids.is_empty();
    let ink = if refused_only {
        legible(theme.danger, theme)
    } else if bar.asking() > 0 {
        legible(theme.waiting, theme)
    } else {
        theme.text
    };
    let lead = if refused_only { theme.danger } else if bar.asking() > 0 { theme.waiting } else { dim };
    let head = div()
        .id("chat-family-pill")
        .w_full()
        .flex()
        .items_center()
        .gap(px(S2))
        .px(px(S3))
        .py(px(S1 + 2.0))
        .when(!refused_only, |this| {
            this.cursor_pointer().hover(|style| style.bg(theme.pill_hover)).on_click(move |_: &ClickEvent, _, cx| {
                toggle.update(cx, |this, cx| this.toggle_family(cx)).ok();
            })
        })
        .child(glyph(assets::GIT_BRANCH, 12.0, lead))
        .child(
            div()
                .min_w_0()
                .truncate()
                .text_size(px(META))
                .font_weight(FontWeight::MEDIUM)
                .text_color(ink)
                .child(SharedString::from(bar.head())),
        )
        .child(div().flex_1())
        .when(!refused_only, |this| this.child(glyph(if open { assets::CHEVRON_DOWN } else { assets::CHEVRON_UP }, 12.0, theme.text_faint)));
    named(head, || "chat-family-pill".to_string()).into_any_element()
}

/// The line of a start that was refused, over the list, in the colour of what went wrong.
fn refusal_line(note: &str, theme: Theme) -> AnyElement {
    div()
        .w_full()
        .min_w_0()
        .truncate()
        .text_size(px(META))
        .text_color(legible(theme.danger, theme))
        .child(SharedString::from(note.to_string()))
        .into_any_element()
}

/// A small word in a box with an edge: Open, Stop, Send.
pub(super) fn word_button(
    what: &'static str,
    pane: u32,
    label: &'static str,
    ink: gpui_kit::Hsla,
    edge: gpui_kit::Hsla,
    theme: Theme,
    on: impl Fn(&mut Window, &mut App) + 'static,
) -> AnyElement {
    let button = div()
        .id((what, pane as usize))
        .flex_none()
        .px(px(S1 + 2.0))
        .py(px(1.0))
        .rounded(px(crate::design::R_SMALL))
        .border_1()
        .border_color(theme.card_border)
        .cursor_pointer()
        .hover(move |style| style.bg(theme.pill_hover).border_color(edge))
        .text_size(px(META))
        .text_color(ink)
        .child(label)
        .on_click(move |_: &ClickEvent, window, cx| on(window, cx));
    named(button, move || format!("{what}-{pane}")).into_any_element()
}

/// The row of a pane: how it stands, its name, what it does, and Open and Stop; under it, for a pane that asks, the question and the
/// place to answer it (`answer` is the field, and whether the keyboard is in it).
fn kin_row(kin: &Kin, answer: Option<(Entity<Field>, bool)>, theme: Theme, view: &WeakEntity<ChatView>) -> AnyElement {
    let pane = kin.pane;
    let dim = dim(theme);
    let tone = crate::rail_ui::tone(kin.look, &theme);
    let asking = kin.look == Look::Waiting;
    let live = matches!(kin.look, Look::Working | Look::Waiting);
    let words_ink = match kin.look {
        Look::Waiting => legible(theme.waiting, theme),
        Look::Error => legible(theme.danger, theme),
        _ => dim,
    };
    let (go, stop) = (view.clone(), view.clone());
    let open = word_button("chat-family-open", pane, "Open", legible(theme.accent, theme), theme.accent.opacity(0.6), theme, move |_, cx| {
        go.update(cx, |_, cx| cx.emit(ChatEvent::FamilyOpen(pane))).ok();
    });
    let stop = live.then(|| {
        word_button("chat-family-stop", pane, "Stop", legible(theme.danger, theme), theme.danger.opacity(0.6), theme, move |_, cx| {
            stop.update(cx, |_, cx| cx.emit(ChatEvent::FamilyStop(pane))).ok();
        })
    });
    let line = div()
        .w_full()
        .flex()
        .items_center()
        .gap(px(S2))
        .text_size(px(META))
        .child(div().w(px(14.0)).flex_none().flex().items_center().justify_center().child(widgets::dot(tone, 6.0)))
        .child(
            div()
                .flex_none()
                .max_w(px(200.0))
                .truncate()
                .font_weight(FontWeight::MEDIUM)
                .text_color(if live { theme.text } else { dim })
                .child(SharedString::from(kin.name.clone())),
        )
        .child(div().flex_1().min_w_0().truncate().text_color(words_ink).child(SharedString::from(family::kin_words(kin))))
        .child(open)
        .children(stop);
    let under = asking.then(|| ask_under(kin, answer, theme, view));
    named(div().w_full().flex().flex_col().gap(px(S1)).child(line).children(under), move || names(pane)[0].clone()).into_any_element()
}

/// What stands under the row of a pane that asks: its question, and the well to answer it in with the button that sends the answer. Enter
/// sends it as well, and Escape gives the keyboard back to the field of the chat.
fn ask_under(kin: &Kin, answer: Option<(Entity<Field>, bool)>, theme: Theme, view: &WeakEntity<ChatView>) -> AnyElement {
    let pane = kin.pane;
    let question = kin.said.as_deref().map(str::trim).filter(|said| !said.is_empty()).map(|said| {
        div()
            .w_full()
            .min_w_0()
            .line_clamp(3)
            .text_size(px(META + 1.0))
            .text_color(theme.text)
            .child(SharedString::from(said.to_string()))
    });
    let place = answer.map(|(field, focused)| {
        let (send, keyed, shut) = (view.clone(), view.clone(), view.clone());
        let state = if focused { FieldState::Focused } else { FieldState::Rest };
        let well = div()
            .flex_1()
            .min_w_0()
            .on_key_down(move |event: &KeyDownEvent, window, cx| match event.keystroke.key.as_str() {
                "enter" => {
                    cx.stop_propagation();
                    keyed.update(cx, |this, cx| this.family_answer(pane, window, cx)).ok();
                }
                "escape" => {
                    cx.stop_propagation();
                    shut.update(cx, |this, cx| window.focus(&this.focus, cx)).ok();
                }
                _ => {}
            })
            .child(controls::field_well(&theme, state).child(div().flex_1().min_w_0().child(field)));
        let well = named(well, move || names(pane)[4].clone());
        let button = word_button("chat-family-answer", pane, "Send", legible(theme.accent, theme), theme.accent.opacity(0.6), theme, move |window, cx| {
            send.update(cx, |this, cx| this.family_answer(pane, window, cx)).ok();
        });
        div().w_full().flex().items_center().gap(px(S2)).child(well).child(button)
    });
    // In line with the name, past the mark of the row.
    div().w_full().flex().flex_col().gap(px(S1)).pl(px(14.0 + S2)).children(question).children(place).into_any_element()
}
