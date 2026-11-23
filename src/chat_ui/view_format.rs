//! The formatting of the field: the commands that put marks and lists on its words, the keys that run them, and the bar that stands over the words that are
//! selected, with a button for each command. What the commands are is `format_bar.rs`, and the words they write are `prompt_marks.rs`.

use gpui_kit::{Bounds, Keystroke, Pixels, anchored, deferred, point};
use std::ops::Range;

use super::cursor::bar_frame;
use super::format_bar::{self, Action, Words};
use super::prompt_marks;
use super::*;

/// What a frame that wanted the bar measured: a number for the words of the field, the selection, and where the field said that those words stand.
type Measured = (u64, Range<usize>, Option<Bounds<Pixels>>);

/// What the bar over the field keeps from one frame to the next.
#[derive(Default)]
pub(super) struct FormatBar {
    /// The selection of the field, and whether the keyboard was in it, when the Thread was last told of a change (`format_follows`).
    seen: Option<Range<usize>>,
    in_field: bool,
    /// The selection that Escape took the bar away from: the same words do not bring it back, others do.
    dismissed: Option<Range<usize>>,
    /// A button of the pointer is down in the field, so that the selection may still be dragged: the bar waits for it to be let go.
    pressing: bool,
    /// The buttons of the bar as the last frame drew them, which is what the arrows walk along; none where it was not drawn.
    drawn: Vec<Action>,
    /// What the last frame that wanted the bar measured: a number for the words of the field, the selection, and where the field said that those words stand.
    measured: std::cell::RefCell<Option<Measured>>,
}

impl ChatView {
    // ---- the commands

    /// Runs one formatting command on the words of the field: the marks round the selection, or the lead of its lines, or a link. It is ONE step of undo, with the
    /// words that it wrote selected afterwards, so that the same command again undoes it. Whether anything was changed.
    pub(super) fn format_field(&mut self, action: Action, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let (text, selection) = {
            let field = self.composer.read(cx);
            (field.value().to_string(), field.selected_range())
        };
        let edit = match (action.mark(), action.block()) {
            (Some(mark), _) => prompt_marks::toggle_mark(&text, selection, mark),
            (_, Some(block)) => prompt_marks::toggle_block(&text, selection, block),
            _ => self.format_link(&text, selection, cx),
        };
        let Some(edit) = edit else { return false };
        self.composer.update(cx, |field, cx| {
            field.set_selected_range(edit.range.clone(), cx);
            field.replace(edit.insert.clone(), window, cx);
            field.set_selected_range(edit.select.clone(), cx);
        });
        true
    }

    /// The link command: the words that are in a link are taken out of it, and any other are put in one whose address is the one that was copied, if it is only a web
    /// address or a mail address; with no such address the link is written with its parentheses empty and the caret in them.
    fn format_link(&self, text: &str, selection: Range<usize>, cx: &App) -> Option<prompt_marks::Edit> {
        if prompt_marks::link_at(text, &selection).is_some() {
            return prompt_marks::unlink(text, selection);
        }
        let address = cx.read_from_clipboard().and_then(|item| item.text()).and_then(|copied| prompt_marks::url_of(&copied)).unwrap_or_default();
        prompt_marks::set_link(text, selection, &address)
    }

    /// A press that is the key of a formatting command, while the keyboard is in the field and no list of offers is open over it. The keys are the ones
    /// `Action::for_press` reads for this system, and none of them is a key that the window takes for something else. Whether the press was one.
    pub(super) fn format_by_key(&mut self, press: &Keystroke, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.offering.is_some() || !self.focus.is_focused(window) {
            return false;
        }
        let Some(action) = Action::for_press(press, crate::keymap::windows::windows_keys()) else { return false };
        // The press is the command's whether or not there was something to do (words inside a block of code have no marks): it is not the field's to type.
        self.format_field(action, window, cx);
        true
    }

    /// A button of the bar was used, by the pointer or by Enter or Space: the command is run, and the keyboard is the field's again where a key had put it on the button.
    fn format_pressed(&mut self, action: Action, window: &mut Window, cx: &mut Context<Self>) {
        self.format_field(action, window, cx);
        window.focus(&self.focus, cx);
        cx.notify();
    }

    // ---- what the bar follows

    /// The field has told that it changed (a caret that moves, words that are selected, the keyboard that comes or goes): the Thread is drawn again when the bar may come,
    /// go or move, and not for a caret that only types or moves through its words, which has no bar before or after, nor for the blink of the caret, which tells the same.
    pub(super) fn format_follows(&mut self, window: &Window, cx: &mut Context<Self>) {
        let (selection, in_field) = (self.composer.read(cx).selected_range(), self.focus.is_focused(window));
        let before = self.format.seen.replace(selection.clone()).map(|range| (range, self.format.in_field));
        self.format.in_field = in_field;
        let could = |range: &Range<usize>, here: bool| here && !range.is_empty();
        let was = before.as_ref().is_some_and(|(range, here)| could(range, *here));
        let moved = before.as_ref().is_none_or(|(range, here)| *range != selection || *here != in_field);
        // While the pointer is down in the field there is no bar and none is wanted: `format_press` draws the Thread again when it is let go.
        if moved && !self.format.pressing && (was || could(&selection, in_field)) {
            cx.notify();
        }
    }

    /// A button of the pointer went down in the field, or came up: the bar is not over a selection that is being dragged, and is drawn again when the drag is over.
    pub(super) fn format_press(&mut self, down: bool, cx: &mut Context<Self>) {
        if self.format.pressing != down {
            self.format.pressing = down;
            cx.notify();
        }
    }

    /// Escape takes the bar away from the words that are selected, and the same words do not bring it back. Whether there was a bar.
    pub(super) fn close_format_bar(&mut self, cx: &mut Context<Self>) -> bool {
        if self.format.drawn.is_empty() {
            return false;
        }
        self.format.dismissed = Some(self.composer.read(cx).selected_range());
        cx.notify();
        true
    }

    // ---- the keyboard on the bar

    /// The focus handle of a button of the bar. The buttons are stops that Tab walks past (the bar comes and goes with a selection, and a Tab that stopped on it would
    /// lose its place), and the keyboard is put on them by Alt and F10, as it is on a toolbar.
    fn format_handle(&self, id: &str, cx: &App) -> FocusHandle {
        self.stops.borrow_mut().entry(id.to_string()).or_insert_with(|| cx.focus_handle()).clone()
    }

    /// The button of the bar that has the keyboard, when it is on one. The handles of the buttons that the last frame drew say it: the contexts of the window (`controls::stop_here`)
    /// need a frame that has been drawn, and the first frame of a window, in which a Thread is drawn too, has none.
    fn format_focused(&self, window: &Window, cx: &App) -> Option<Action> {
        self.format.drawn.iter().copied().find(|action| self.format_handle(action.id(), cx).is_focused(window))
    }

    /// Alt and F10 put the keyboard on the first button of the bar, from the field; on a button the left and right arrows walk along the buttons, as they walk every
    /// row of choices (`controls::walk`; Home and End are the Thread's own keys, to its start and its end). Whether the key was one of these.
    pub(super) fn format_walk(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let keys = &event.keystroke;
        let Some(on) = self.format_focused(window, cx) else {
            let alone = !keys.modifiers.control && !keys.modifiers.platform && !keys.modifiers.shift;
            if keys.key != "f10" || !keys.modifiers.alt || !alone || !self.focus.is_focused(window) {
                return false;
            }
            let Some(first) = self.format.drawn.first().copied() else { return false };
            let handle = self.format_handle(first.id(), cx);
            window.focus(&handle, cx);
            cx.notify();
            return true;
        };
        if keys.modifiers.modified() {
            return false;
        }
        let Some(at) = self.format.drawn.iter().position(|action| *action == on) else { return false };
        let Some(next) = crate::controls::walk(&keys.key, at, self.format.drawn.len(), event.is_held) else { return false };
        let handle = self.format_handle(self.format.drawn[next].id(), cx);
        window.focus(&handle, cx);
        true
    }

    // ---- the bar

    /// The words that the bar is over now, if there is to be a bar: the text of the field, the selection, and where the words stand in the window (the middle of them, and
    /// the top and the bottom). There is one while words that are not blank, and not inside a block of code, are selected in the field and the keyboard is in the field or on
    /// the bar, and not while a list of offers is open, a button of the pointer is down in the field, Escape has sent it away from these very words, or the field has not drawn
    /// them yet.
    fn format_wanted(&self, window: &Window, cx: &App) -> Option<(String, Range<usize>, Words)> {
        if self.offering.is_some() || self.format.pressing {
            return None;
        }
        if !self.focus.is_focused(window) && self.format_focused(window, cx).is_none() {
            return None;
        }
        let field = self.composer.read(cx);
        let selection = field.selected_range();
        if selection.is_empty() || self.format.dismissed.as_ref() == Some(&selection) {
            return None;
        }
        let text = field.value().to_string();
        if !prompt_marks::allows(&text, selection.clone()) {
            return None;
        }
        // The field says where words stand by the layout of the frame before: in the frame after its words changed (a command, an undo) or it moved them, the place is the
        // old one. One more frame follows while what this frame measured is not what the one before measured, and none once it is, as the bar of the field does (`slots/row.rs`).
        let bounds = field.range_to_bounds(&selection);
        let now = (fingerprint(&text), selection.clone(), bounds);
        let before = self.format.measured.replace(Some(now.clone()));
        if before.is_some_and(|(words, was, place)| words != now.0 || (was == selection && place != bounds)) {
            window.request_animation_frame();
        }
        let bounds = bounds?;
        let (x, y) = (f32::from(bounds.origin.x), f32::from(bounds.origin.y));
        let (wide, high) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
        let (left, right) = (x.min(x + wide), x.max(x + wide));
        let (top, bottom) = (y.min(y + high), y.max(y + high));
        Some((text, selection, Words { centre: (left + right) / 2.0, top, bottom }))
    }

    /// The bar over the selected words of the field: a button for each command, in three groups (the marks and the link, the lists, the blocks) with a hairline between them,
    /// each lit while it is on for all of the words. It is one list of step 1 like the bar over a selection of the Thread (`bar_frame`), over the words, and under them where
    /// there is no room above; it stays inside the pane that the field is in, and gives up its last groups where the pane is too narrow for all three (their keys stay).
    pub(super) fn format_bar(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        // Words that are no longer selected are forgotten by Escape too, as soon as a frame is drawn with a caret: the same words, selected again after it, have their bar.
        if self.composer.read(cx).selected_range().is_empty() {
            self.format.dismissed = None;
        }
        let Some((text, chosen, words)) = self.format_wanted(window, cx) else {
            self.format.drawn.clear();
            // A script that is told the controls is told what was drawn last, and a bar that is gone is not where it was.
            crate::probe::forget_named("chat-format-");
            return None;
        };
        let theme = self.theme;
        let now = prompt_marks::active(&text, chosen);
        // The pane that the field is in gives the bar its room, as it does for the bar over a selection of the Thread.
        let pane = self.spans.borrow().sides();
        let room = pane.map(|(left, right)| crate::scale::design(right - left) - 2.0 * S2);
        let groups = format_bar::groups_in(room);
        let actions: Vec<Action> = Action::ALL.into_iter().filter(|action| action.group() < groups).collect();
        self.format.drawn = actions.clone();
        let bar = (crate::scale::lens(format_bar::width(groups)), crate::scale::lens(format_bar::height()));
        let place = format_bar::place(words, bar, pane, crate::scale::lens(S2), crate::scale::lens(format_bar::GAP));
        let view = cx.entity().downgrade();
        let stops: Vec<FocusHandle> = actions.iter().map(|action| self.format_handle(action.id(), cx)).collect();
        let mut drawn: Vec<AnyElement> = Vec::new();
        let mut group = 0;
        for (action, stop) in actions.into_iter().zip(stops) {
            if action.group() != group {
                group = action.group();
                drawn.push(div().flex_none().w(px(1.0)).h(px(selection::HAIR_H)).mx(px(selection::HAIR_GAP)).bg(design::line(&theme, Tone::Floating)).into_any_element());
            }
            let on = match (action.mark(), action.block()) {
                (Some(mark), _) => now.mark(mark),
                (_, Some(block)) => now.block(block),
                _ => now.link().is_some(),
            };
            let (id, keys, view) = (action.id(), action.keys(), view.clone());
            drawn.push(
                named(
                    crate::controls::icon_button(id, action.icon(), theme)
                        .on(Tone::Floating)
                        .selected(on)
                        .tip(action.label(on), keys.as_deref())
                        .track_focus(&stop)
                        .key_context(crate::controls::stop_context(id))
                        .focus_visible(move |style| style.shadow(design::focus_ring(&theme)))
                        // A press of the pointer does not move the keyboard: the field keeps it, and with it the selection that the command is about.
                        .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
                        .on_click(move |_: &ClickEvent, window, cx| {
                            view.update(cx, |this, cx| this.format_pressed(action, window, cx)).ok();
                        }),
                    move || id.to_string(),
                )
                .into_any_element(),
            );
        }
        let card = bar_frame(&theme)
            .occlude()
            // A press on the bar's own room is not a press on the Thread: it moves neither the keyboard nor the pane.
            .on_mouse_down(MouseButton::Left, |_, window, cx| {
                window.prevent_default();
                cx.stop_propagation();
            })
            .children(drawn);
        let corner = if place.below { Anchor::TopLeft } else { Anchor::BottomLeft };
        Some(
            deferred(
                anchored()
                    .position(point(crate::scale::raw(place.left), crate::scale::raw(place.line)))
                    .anchor(corner)
                    .snap_to_window_with_margin(px(S2))
                    .child(named(card, || "chat-format-bar".to_string())),
            )
            .with_priority(2)
            .into_any_element(),
        )
    }
}

/// A number that tells whether the words of the field are the same words as the last time (not a secret, and not stored: it is never read back from anywhere).
fn fingerprint(text: &str) -> u64 {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut hasher = DefaultHasher::new();
    text.hash(&mut hasher);
    hasher.finish()
}
