//! What a place that has nothing to show draws: ONE sentence that says what is missing, and under it ONE action that is the next step, as a quiet chip with the key of the same thing at its
//! end. There is no picture over the sentence, no second line under it and no card round it (the picture of the chip is the only one); where nothing can be done from the window (a folder of
//! another computer that is in no repository) the sentence stands alone. The pairs of sentence and action are kept in one table (`crate::empty_steps`), which the places draw from and the
//! test of that file reads, so that a place that says `No X` and offers nothing is a row to find there, not a thing to find by looking at windows.

use super::{Room, STATE_LEADING, STATE_PAGE_BLOCK, STATE_PAGE_INLINE, STATE_TEXT, chip};
use crate::design::Tone;
use crate::theme::Theme;
use gpui_kit::{App, ClickEvent, ElementId, IntoElement, ParentElement, RenderOnce, SharedString, StatefulInteractiveElement, Styled, Window, div};
use crate::scale::px;

/// The key at the end of the chip: a size under the words that it stands after, in the faintest ink, as the buttons of the empty window say theirs.
const KEY_TEXT: f32 = 11.0;
/// The room between the sentence and the action under it.
const GAP: f32 = crate::design::XS;

/// What a press on the action does.
type OnClick = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

/// The one thing that can be done: the name a scripted run knows it by, its words, the picture before them, the key of the same thing where it has one, and what a press does.
struct Action {
    name: SharedString,
    label: SharedString,
    icon: &'static str,
    keys: Option<&'static str>,
    tip: Option<SharedString>,
    on_click: OnClick,
}

/// An empty place: its sentence, and the action under it when there is one.
#[derive(IntoElement)]
pub struct NextStep {
    room: Room,
    theme: Theme,
    says: SharedString,
    action: Option<Action>,
    tone: Tone,
    inset: f32,
    flush: bool,
    name: Option<SharedString>,
}

/// An empty place of `room` that says `says`. The sentence is one whole sentence with no full stop (as every title of a state is); what it asks of the person is the action's.
pub fn next_step(room: Room, says: impl Into<SharedString>, theme: &Theme) -> NextStep {
    NextStep { room, theme: *theme, says: says.into(), action: None, tone: Tone::Panel, inset: 0.0, flush: false, name: None }
}

impl NextStep {
    /// The one action of the place, known to the scripted runs as `name`: `label` with `icon` before it and, where the same thing has a key (`keymap::live::hint`), the key after it.
    /// What a press does is what that key does.
    pub fn action(
        mut self,
        name: impl Into<SharedString>,
        label: impl Into<SharedString>,
        icon: &'static str,
        keys: Option<&'static str>,
        on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.action = Some(Action { name: name.into(), label: label.into(), icon, keys, tip: None, on_click: Box::new(on_click) });
        self
    }

    /// What the action says when it is rested on, where there is more to know than its words (already in the language of the window): the way a second line is kept without standing under the
    /// sentence.
    pub fn tip(mut self, tip: Option<String>) -> Self {
        if let Some(action) = self.action.as_mut() {
            action.tip = tip.map(SharedString::from);
        }
        self
    }

    /// The sentence the place says, in place of the one it was made with: for a place whose words are the disk's own (a folder that did not open and the reason it gave).
    pub fn says(mut self, says: impl Into<SharedString>) -> Self {
        self.says = says.into();
        self
    }

    /// The tone the place stands on, which the fill of the chip under the pointer is a step of: a panel beside the panes unless it is said.
    pub fn on(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// How far in from the edge of its room the words begin, over the room's own: a list whose names are in a step (a tree of files) has the sentence level with them.
    pub fn inset(mut self, points: f32) -> Self {
        self.inset = points;
        self
    }

    /// The place with no room round it: its words and its action begin at the edge of what holds them (a Thread's field above it has the room), for a place that is a line under something and not
    /// a page of its own.
    pub fn flush(mut self) -> Self {
        self.flush = true;
        self
    }

    /// The whole place known to the scripted runs by this name.
    pub fn named(mut self, name: impl Into<SharedString>) -> Self {
        self.name = Some(name.into());
        self
    }
}

impl RenderOnce for NextStep {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let theme = self.theme;
        let page = self.room == Room::Page;
        let flush = self.flush;
        // The sentence is the one thing the place says: the type of every line of a state (13 on 18), and in the secondary ink, for it is a note and not a heading.
        let says_nothing = self.says.is_empty();
        let sentence = div().max_w_full().min_w_0().text_size(px(STATE_TEXT)).line_height(px(STATE_LEADING)).text_color(theme.text_dim).child(self.says);
        let tone = self.tone;
        let action = self.action.map(|Action { name, label, icon, keys, tip, on_click }| {
            let known = name.to_string();
            // The action is what the person is to do, so its words are the text's own ink over the sentence's quieter one; in a panel it has the quiet room of its own box round it, which the sentence does not, so
            // it steps back by that room and its picture stands under the first letter of the sentence.
            let step = chip(ElementId::from(name), label, theme)
                .icon(icon)
                .bright(true)
                .on(tone)
                .on_click(move |event, window, cx| on_click(event, window, cx))
                .children(keys.map(|keys| div().flex_none().text_size(px(KEY_TEXT)).text_color(theme.text_faint).child(keys)));
            let step = if page || flush { step } else { step.ml(px(-crate::design::SM)) };
            let step = match tip {
                Some(tip) => step.tooltip(crate::widgets::tip_of(tip.to_string(), None, theme)),
                None => step,
            };
            crate::probe::named(step, move || known)
        });
        // The chip is as wide as its words, whatever the room: a panel starts it at the left, under the sentence, and a page centres it.
        let block = if page {
            div()
                .flex_1()
                .w_full()
                .min_h(px(96.0))
                .px(px(STATE_PAGE_INLINE))
                .py(px(STATE_PAGE_BLOCK))
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(GAP))
                .text_center()
        } else {
            let (side, block) = if self.flush { (0.0, 0.0) } else { (crate::design::MD, crate::design::SM) };
            div()
                .flex_none()
                .w_full()
                .pl(px(side + if self.flush { 0.0 } else { self.inset }))
                .pr(px(side))
                .py(px(block))
                .flex()
                .flex_col()
                .items_start()
                .gap(px(GAP))
        }
        .children((!says_nothing).then_some(sentence))
        .children(action);
        match self.name {
            Some(name) => crate::probe::named(block, move || name.to_string()),
            None => block,
        }
    }
}
