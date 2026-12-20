//! The formatting of the field: the commands that put marks and lists on its words, the keys that run them, and the bar that stands over the words that are
//! selected, with a button for each command. What the commands are is `format_bar.rs`, and the words they write are `prompt_marks.rs`.

use gpui_kit::{Bounds, Keystroke, Pixels, anchored, deferred, point};
use std::ops::Range;

use super::cursor::bar_frame;
use super::format_bar::{self, Action, Button, Words};
use super::prompt_marks;
use super::*;

/// What a frame that wanted the bar measured: a number for the words of the field, the selection, and where the field said that those words stand.
type Measured = (u64, Range<usize>, Option<Bounds<Pixels>>);

/// How wide the box of a link is, in design points, and how big the words of its line are.
const LINK_BOX: f32 = 280.0;
const LINK_TEXT: f32 = 13.0;

/// The box of a link that is open over the words, in the place of the bar: the words that it is for (where they stand in the field, and what they said when the box was opened, for
/// words that come into the draft while it is open move them: `link_editor_apply` puts a link on those words and on no others) and the line that the address is typed in.
/// It holds the subscriptions that keep the button that applies it in step with the line, and put the box away when the keyboard leaves the line.
pub(super) struct LinkEditor {
    words: Range<usize>,
    was: String,
    field: Entity<Field>,
    _watch: Vec<Subscription>,
}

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
    drawn: Vec<Button>,
    /// What the last frame that wanted the bar measured: a number for the words of the field, the selection, and where the field said that those words stand.
    measured: std::cell::RefCell<Option<Measured>>,
    /// The box of a link that stands in the bar's place while an address is typed for the selected words (`open_link_editor`).
    link: Option<LinkEditor>,
}

impl ChatView {
    // ---- the commands

    /// Whether an input method has letters marked in the field now: letters that are being made up are not words of the draft yet. The field writes what it is given over them before it
    /// writes over the selection (`replace` takes the marked range first), so an edit that a command made for the selection would land on the letters and take them out of the system's
    /// hands. The flag `composing` is what the field last told of; a key can come before that is heard, so the field is asked as well. The commands of this file that are run on what is
    /// selected or at the caret (`format_field`, `list_on_enter`, `paste_link`) ask this first.
    fn letters_are_marked(&self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        self.composing.get() || self.composer.update(cx, |field, cx| field.marked_text_range(window, cx)).is_some()
    }

    /// Runs one formatting command on the words of the field: the marks round the selection, or the lead of its lines, or a link. It is ONE step of undo, with the
    /// words that it wrote selected afterwards, so that the same command again undoes it. Whether anything was changed. Nothing is while letters are marked (`letters_are_marked`):
    /// the key of a command is the command's all the same, so it is not typed into the field either.
    pub(super) fn format_field(&mut self, action: Action, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.letters_are_marked(window, cx) {
            return false;
        }
        let (text, selection) = {
            let field = self.composer.read(cx);
            (field.value().to_string(), field.selected_range())
        };
        // A command that was typed (`!ls *.md`, `/model fast`) is run as it stands: no mark goes into it.
        if super::shell_line::typed_command(&text) {
            return false;
        }
        let edit = match (action.mark(), action.block()) {
            (Some(mark), _) => prompt_marks::toggle_mark(&text, selection, mark),
            (_, Some(block)) => prompt_marks::toggle_block(&text, selection, block),
            _ => self.format_link(&text, selection, window, cx),
        };
        let Some(edit) = edit else { return false };
        self.write_edit(&edit, window, cx);
        true
    }

    /// Writes an edit of the words of the field as ONE step of undo: the range that it replaces is selected, the new words take its place, and the selection that it asks for is
    /// made. Where a picture stands in the replaced words it is left where it stands and only what lies between the chips is written (`chip_gaps`), which takes a step of undo for
    /// each piece, since the field cannot write words with a chip between them as one. A chip that an end of the range stands inside is taken whole by the field, and the words of
    /// it that the edit does not reach are written back as they were (`chips_whole`).
    pub(super) fn write_edit(&mut self, edit: &prompt_marks::Edit, window: &mut Window, cx: &mut Context<Self>) {
        let gaps = self.chip_gaps(edit, cx);
        let (range, words) = self.chips_whole(edit, cx);
        self.composer.update(cx, |field, cx| {
            match gaps {
                // From the end, so that the places of the pieces before are still the places that they were asked for at.
                Some(pieces) => {
                    for (range, words) in pieces.into_iter().rev() {
                        field.set_selected_range(range, cx);
                        field.replace(words, window, cx);
                    }
                }
                None => {
                    field.set_selected_range(range, cx);
                    field.replace(words, window, cx);
                }
            }
            field.set_selected_range(edit.select.clone(), cx);
        });
    }

    /// What `edit` writes as the range that it replaces and the words that take its place, with no chip torn: where an end of the range stands inside a chip the field takes the chip whole,
    /// so the range reaches the end of it and the words of the chip that the edit does not touch are written back as they were. A mention ends with a space that is no word of those that
    /// are formatted, so a selection that ends at a mention would take that space with it, and the words after the mention would come a space closer. The edit as it is where no chip is cut.
    fn chips_whole(&self, edit: &prompt_marks::Edit, cx: &App) -> (Range<usize>, String) {
        let field = self.composer.read(cx);
        let (mut from, mut to) = (edit.range.start, edit.range.end);
        // A caret is no range: the field puts it after the chip that it stands in, and writes there.
        if from < to {
            for chip in field.tokens().iter().map(|span| span.range()) {
                if chip.start < from && from < chip.end {
                    from = chip.start;
                }
                if chip.start < to && to < chip.end {
                    to = chip.end;
                }
            }
        }
        let words = field.value();
        match (words.get(from..edit.range.start), words.get(edit.range.end..to)) {
            (Some(head), Some(tail)) if (from, to) != (edit.range.start, edit.range.end) => (from..to, format!("{head}{}{tail}", edit.insert)),
            _ => (edit.range.clone(), edit.insert.clone()),
        }
    }

    /// What `edit` writes where it does not reach the chips that stand in the words it replaces, as the places in the field and the words for each (`inline_media::pieces_around`). None where
    /// no picture stands in them (the chip of a file or a mention is written over with the rest, and Undo gives it back), or one is cut by them, or the chips are not found again in the new
    /// words: the whole range is replaced then.
    fn chip_gaps(&self, edit: &prompt_marks::Edit, cx: &App) -> Option<Vec<(Range<usize>, String)>> {
        let field = self.composer.read(cx);
        let spans: Vec<_> = field.tokens().iter().filter(|span| span.range().start < edit.range.end && edit.range.start < span.range().end).collect();
        if !spans.iter().any(|span| crate::inline_media::path_of(span.token().id()).is_some()) {
            return None;
        }
        let chips: Vec<Range<usize>> = spans.iter().map(|span| span.range()).collect();
        if chips.iter().any(|chip| chip.start < edit.range.start || edit.range.end < chip.end) {
            return None;
        }
        let words = field.value();
        let old = words.get(edit.range.clone())?;
        let kept: Vec<Range<usize>> = chips.iter().map(|chip| chip.start - edit.range.start..chip.end - edit.range.start).collect();
        let pieces = crate::inline_media::pieces_around(old, &edit.insert, &kept)?;
        Some(pieces.into_iter().map(|(range, words)| (range.start + edit.range.start..range.end + edit.range.start, words)).collect())
    }

    /// The way in for a feature that quotes words into the reply (`prompt_marks::quote_in`): they go in as a quote at the end of the selection of the field, or at the end of the draft
    /// while the field has not the keyboard, as ONE step of undo, and the field takes the keyboard with the caret where the comment is written. Whether anything was written.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn quote_into_draft(&mut self, words: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let (text, selection) = {
            let field = self.composer.read(cx);
            (field.value().to_string(), field.selected_range())
        };
        let at = if self.focus.is_focused(window) { selection.end } else { text.len() };
        let Some(edit) = prompt_marks::quote_in(&text, at, words) else { return false };
        self.write_edit(&edit, window, cx);
        window.focus(&self.focus, cx);
        true
    }

    /// The link command: the words that are in a link are taken out of it, and any other are put in one whose address is the one that was copied, if it is only a web
    /// address or a mail address; with no such address a box opens over the words for one to be typed or pasted (`open_link_editor`) and nothing is written until it is applied.
    fn format_link(&mut self, text: &str, selection: Range<usize>, window: &mut Window, cx: &mut Context<Self>) -> Option<prompt_marks::Edit> {
        if prompt_marks::link_at(text, &selection).is_some() {
            return prompt_marks::unlink(text, selection);
        }
        let copied = cx.read_from_clipboard().and_then(|item| item.text()).and_then(|copied| prompt_marks::url_of(&copied));
        let Some(address) = copied else {
            // Words that a link cannot be put on (blank ones, a block of code, more than a line) get no box either.
            if prompt_marks::set_link(text, selection.clone(), "").is_some() {
                self.open_link_editor(selection, window, cx);
            }
            return None;
        };
        prompt_marks::set_link(text, selection, &address)
    }

    /// ⌘V with only a web address or a mail address on the clipboard, over words that are selected in the field: the words become a link to it, as Cursor's field does, as ONE
    /// step of undo with the words selected afterwards. At a caret, over words that are an address themselves, over words that a link cannot be put on, or in a command that was typed
    /// (`shell_line::typed_command`), the paste is the field's own. Whether the key was this one's. An address that carries hidden characters (`graphemes::without_tags`) is the address without them, and a line says how many went.
    pub(super) fn paste_link(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        // Letters that an input method has marked take the paste as the field makes it (`letters_are_marked`): a clause of them that is selected is no words to make a link of.
        if self.letters_are_marked(window, cx) {
            return false;
        }
        let (text, selection) = {
            let field = self.composer.read(cx);
            (field.value().to_string(), field.selected_range())
        };
        // An address pasted over a word of a command that was typed (`!curl -I URL`) is the address and not a link: the command runs as it stands.
        if super::shell_line::typed_command(&text) {
            return false;
        }
        let copied = cx.read_from_clipboard().and_then(|item| item.text()).and_then(|copied| {
            let (clean, gone) = crate::graphemes::without_tags(&copied);
            prompt_marks::url_of(&clean).map(|address| (address, gone))
        });
        let Some((address, gone)) = copied else { return false };
        if selection.is_empty() || text.get(selection.clone()).is_none_or(|words| prompt_marks::url_of(words).is_some()) {
            return false;
        }
        let Some(edit) = prompt_marks::set_link(&text, selection, &address) else { return false };
        self.write_edit(&edit, window, cx);
        if gone > 0 {
            self.quiet_once(&super::paste_chip::hidden_words(gone), cx);
        }
        true
    }

    // ---- the box of a link

    /// The box of a link opens over the selected words, in the bar's place, with the keyboard in its line. What it applies is the typed address (`link_editor_apply`).
    fn open_link_editor(&mut self, words: Range<usize>, window: &mut Window, cx: &mut Context<Self>) {
        let theme = self.theme;
        let field = cx.new(|cx| Field::new(tr!("Paste or type a link\u{2026}"), theme, LINK_TEXT, window, cx));
        let focus = field.read(cx).focus.clone();
        // The button that applies is lit while the line holds an address; and the keyboard that goes anywhere else (a press in the field, another tab) puts the box away.
        let watch = vec![cx.subscribe(&field, |_, _, _: &FieldEvent, cx| cx.notify()), cx.on_blur(&focus, window, |this, window, cx| _ = this.close_link_editor(false, window, cx))];
        let was = self.composer.read(cx).value().to_string().get(words.clone()).unwrap_or_default().to_string();
        self.format.link = Some(LinkEditor { words, was, field, _watch: watch });
        window.focus(&focus, cx);
        cx.notify();
    }

    /// The box of a link is put away, with the words still selected, and the keyboard goes back to the field unless it has gone somewhere else already. Whether a box was open.
    pub(super) fn close_link_editor(&mut self, refocus: bool, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.format.link.take().is_none() {
            return false;
        }
        crate::probe::forget_named("chat-link-");
        if refocus {
            window.focus(&self.focus, cx);
        }
        cx.notify();
        true
    }

    /// Enter in the box, or its button: the typed address goes behind the words as a link, as ONE step of undo, and the box is put away. A line with no address in it
    /// leaves the box as it is. Where the words at the place that the box remembers are not the ones it was opened for (a dictation, or a message taken back, wrote into the draft
    /// since), no link is made: the box is put away and the draft is as it is.
    fn link_editor_apply(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(link) = self.format.link.as_ref() else { return };
        let Some(address) = prompt_marks::typed_address(link.field.read(cx).text()) else { return };
        let text = self.composer.read(cx).value().to_string();
        let edit = (text.get(link.words.clone()) == Some(link.was.as_str())).then(|| prompt_marks::set_link(&text, link.words.clone(), &address)).flatten();
        self.close_link_editor(true, window, cx);
        if let Some(edit) = edit {
            self.write_edit(&edit, window, cx);
        }
    }

    /// What is typed in the box of a link while it is open, for a test to read.
    #[cfg(test)]
    pub fn link_box(&self, cx: &App) -> Option<String> {
        self.format.link.as_ref().map(|link| link.field.read(cx).text().to_string())
    }

    /// The box of a link: a line for the address and the button that applies it, in a card like the bar's, over the words that it is for (under them where there is no room above),
    /// as wide as `LINK_BOX`. Enter applies and Escape puts it away. It takes the bar's place while it is open.
    fn link_editor_card(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let theme = self.theme;
        let (words, field) = self.format.link.as_ref().map(|link| (link.words.clone(), link.field.clone()))?;
        // The words are where the field drew them; where it has not drawn them there is nothing for the box to stand over.
        let Some(bounds) = self.composer.read(cx).range_to_bounds(&words) else {
            self.close_link_editor(true, window, cx);
            return None;
        };
        let (x, y) = (f32::from(bounds.origin.x), f32::from(bounds.origin.y));
        let (wide, high) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
        let (left, right) = (x.min(x + wide), x.max(x + wide));
        let (top, bottom) = (y.min(y + high), y.max(y + high));
        let over = Words { centre: (left + right) / 2.0, top, bottom };
        let pane = self.bar_room(crate::scale::lens(S2), cx);
        let size = (crate::scale::lens(LINK_BOX), crate::scale::lens(format_bar::height()));
        let place = format_bar::place(over, size, pane, crate::scale::lens(S2), crate::scale::lens(format_bar::GAP), &self.tops_over_field(cx));
        let address = prompt_marks::typed_address(field.read(cx).text());
        let view = cx.entity().downgrade();
        let apply = named(
            crate::controls::icon_button("chat-link-apply", assets::CHECK, theme)
                .on(Tone::Floating)
                .disabled(address.is_none())
                .tip(tr!("Apply link"), Some(tr!("Enter")))
                // A press of the pointer does not move the keyboard: the line keeps it, and the address that is typed in it.
                .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
                .on_click(move |_: &ClickEvent, window, cx| {
                    view.update(cx, |this, cx| this.link_editor_apply(window, cx)).ok();
                }),
            || "chat-link-apply".to_string(),
        );
        let line = named(
            div()
                .id("chat-link-input")
                .flex_1()
                .min_w_0()
                .px(px(S1))
                .child(field)
                .tooltip(widgets::tip_rows_of(vec![(SharedString::from(tr!("Link URL")), None)], None, theme)),
            || "chat-link-input".to_string(),
        );
        let card = bar_frame(&theme)
            .occlude()
            .w(px(LINK_BOX))
            .gap(px(S1))
            // A press on the box's own room is not a press on the Thread: it moves neither the keyboard nor the pane.
            .on_mouse_down(MouseButton::Left, |_, window, cx| {
                window.prevent_default();
                cx.stop_propagation();
            })
            // Enter and Escape are left to whoever holds the line (`Field`), as the find bar's are.
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                match event.keystroke.key.as_str() {
                    "enter" => this.link_editor_apply(window, cx),
                    "escape" => _ = this.close_link_editor(true, window, cx),
                    _ => return,
                }
                cx.stop_propagation();
            }))
            .child(line)
            .child(apply);
        let corner = if place.below { Anchor::TopLeft } else { Anchor::BottomLeft };
        Some(
            deferred(
                anchored()
                    .position(point(crate::scale::raw(place.left), crate::scale::raw(place.line)))
                    .anchor(corner)
                    .snap_to_window_with_margin(px(S2))
                    .child(named(card, || "chat-link-editor".to_string())),
            )
            .with_priority(crate::layers::Layer::Menu.level())
            .into_any_element(),
        )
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

    /// A key that begins another line (Shift and Return, and Return where the settings send with Command and Return), with the caret at the end of an item of a list in the
    /// field: the next item begins, or an item with no words ends the list (`prompt_marks::continue_list`), as ONE step of undo. Whether the key was the list's; where it was
    /// not, the field writes its plain line break as it always did, and the Return that sends is none of this.
    pub(super) fn list_on_enter(&mut self, action: &Enter, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let makes_a_line = action.shift || (!action.secondary && self.send_choice.with == crate::config::SendWith::CommandReturn);
        if !makes_a_line || self.offering.is_some() || self.letters_are_marked(window, cx) {
            return false;
        }
        let (text, selection) = {
            let field = self.composer.read(cx);
            (field.value().to_string(), field.selected_range())
        };
        let Some(edit) = prompt_marks::continue_list(&text, selection) else { return false };
        self.write_edit(&edit, window, cx);
        true
    }

    /// A button of the bar was used, by the pointer or by Enter or Space: the command is run, and the keyboard is the field's again where a key had put it on the button.
    fn format_pressed(&mut self, action: Action, window: &mut Window, cx: &mut Context<Self>) {
        self.format_field(action, window, cx);
        // The box of a link has the keyboard when this press opened it: it is not taken back for the field.
        if self.format.link.is_none() {
            window.focus(&self.focus, cx);
        }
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
    fn format_focused(&self, window: &Window, cx: &App) -> Option<Button> {
        self.format.drawn.iter().copied().find(|button| self.format_handle(button.id(), cx).is_focused(window))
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
        let Some(at) = self.format.drawn.iter().position(|button| *button == on) else { return false };
        let Some(next) = crate::controls::walk(&keys.key, at, self.format.drawn.len(), event.is_held) else { return false };
        let handle = self.format_handle(self.format.drawn[next].id(), cx);
        window.focus(&handle, cx);
        true
    }

    // ---- the bar

    /// The words that the bar is over now, if there is to be a bar: the text of the field, the selection, and where the words stand in the window (the middle of them, and
    /// the top and the bottom). There is one while words that are not blank, and not inside a block of code, are selected in the field (and the field is not a command that was typed, `shell_line::typed_command`)
    /// and the keyboard is in the field or on the bar, and not while a list of offers is open, the card of a plugin's line stands, a button of the pointer is down in the field, Escape has sent it away from these
    /// very words, or the field has not drawn them yet.
    fn format_wanted(&self, window: &Window, cx: &App) -> Option<(String, Range<usize>, Words)> {
        // Words that are being composed (an input method's) are not selected words: they are not the bar's yet.
        if self.offering.is_some() || self.format.pressing || self.composing.get() {
            return None;
        }
        // The card of a plugin's line stands on the field's top edge, where the bar does, and is about the very words that are selected: the bar waits until the card is done with.
        if self.plugin_card_stands() {
            return None;
        }
        // The menu of the rest has the keyboard while it is open, and the bar stays over the words that it is about.
        if !self.focus.is_focused(window) && self.format_focused(window, cx).is_none() && !self.format_menu_open() {
            return None;
        }
        let field = self.composer.read(cx);
        let selection = field.selected_range();
        if selection.is_empty() || self.format.dismissed.as_ref() == Some(&selection) {
            return None;
        }
        let text = field.value().to_string();
        if super::shell_line::typed_command(&text) || !prompt_marks::allows(&text, selection.clone()) {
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

    /// The tops of what the bar may stand over, outside the field, in the window's points and the highest first (`format_bar::place`): the row over the field of an empty Thread, which holds
    /// controls that the bar would half cover, where one is drawn, and the card of the field, once the field has drawn its words. The bar over the card covers no line of the draft. Its words
    /// stand `field::TOP` under the top edge of the card, in the card of one row too.
    fn tops_over_field(&self, cx: &App) -> Vec<f32> {
        let Some(words) = self.composer.read(cx).text_bounds() else { return Vec::new() };
        let card = f32::from(words.origin.y) - crate::scale::lens(super::field::TOP);
        self.row_top().filter(|row| *row < card).into_iter().chain([card]).collect()
    }

    /// The room that the bar keeps to sideways, as `format_bar::place` takes it: the pane that the field is in, narrowed to the field's card, which stands as far from each side of the pane as it
    /// does from the left one (the column is in the middle). A bar over words near an end of a line is flush with the card and does not stand out past it. `margin` is what the place keeps
    /// inside the room, so the room is the card and a margin at each side. None where the pane is not known yet.
    fn bar_room(&self, margin: f32, cx: &App) -> Option<(f32, f32)> {
        let (left, right) = self.spans.borrow().sides()?;
        let words = self.composer.read(cx).text_bounds();
        let card = words.map(|words| f32::from(words.origin.x) - crate::scale::lens(super::field::TEXT_INSET));
        Some(match card {
            Some(card) if card > left && right - (card - left) > card => (card - margin, right - (card - left) + margin),
            _ => (left, right),
        })
    }

    /// Whether the menu of the rest, which the bar's last button opens, is open.
    fn format_menu_open(&self) -> bool {
        self.small_menu.as_ref().is_some_and(|menu| menu.is(format_bar::MENU_ID))
    }

    /// The last button of the bar was used, by the pointer or by Enter or Space: the commands that the bar has no button for stand in a menu at `at`, each with its picture and its
    /// keys, and the ones that are on for the selected words checked. A line runs its command as a button does (`format_pressed`), and the keyboard goes back to where it was.
    fn format_more(&mut self, at: gpui_kit::Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let (text, selection) = {
            let field = self.composer.read(cx);
            (field.value().to_string(), field.selected_range())
        };
        let lines = text.get(selection.clone()).is_some_and(|words| words.contains('\n'));
        let now = prompt_marks::active(&text, selection);
        let rest: Vec<(Action, bool)> = format_bar::rest(lines, &self.format.drawn).into_iter().map(|action| (action, is_on(&now, action))).collect();
        let markdown = self.draft_look.look == super::draft_styles::Look::Markdown;
        self.open_popup(
            format_bar::MENU_ID,
            at,
            move |mut menu, view, theme| {
                menu = menu.min_w(px(196.0));
                for (action, on) in rest {
                    let (short, view) = (action.short(), view.clone());
                    let look = crate::controls::MenuLook { icon: Some(action.icon()), keys: action.keys().map(Into::into), ..Default::default() };
                    let label = action.label(on);
                    menu = menu.item(
                        crate::controls::menu_item(move |_, _| named(crate::controls::menu_line(label, look.clone(), true, theme), move || format!("{}-{short}", format_bar::MENU_ID)))
                            .checked(on)
                            .on_click(move |_, window, cx| {
                                view.update(cx, |this, cx| {
                                    this.close_small_menu(window, cx);
                                    this.format_pressed(action, window, cx);
                                })
                                .ok();
                            }),
                    );
                }
                // Where the field can draw the marks as what they say (`view_styled::DRAWS`), the last line of the menu draws the words as they are written, in the same field, and back.
                if super::view_styled::DRAWS {
                    let (label, view) = (if markdown { tr!("Show formatting") } else { tr!("Show Markdown") }, view.clone());
                    menu = menu.separator().item(
                        crate::controls::menu_item(move |_, _| named(crate::controls::menu_line(label, Default::default(), true, theme), move || format!("{}-look", format_bar::MENU_ID)))
                            .on_click(move |_, window, cx| {
                                view.update(cx, |this, cx| {
                                    this.close_small_menu(window, cx);
                                    this.draft_look_flip(cx);
                                })
                                .ok();
                            }),
                    );
                }
                menu
            },
            window,
            cx,
        );
    }

    /// The bar over the selected words of the field: the buttons of the commands that are used most (`format_bar::buttons`: for words of one line the marks and the link, for words
    /// of several lines the marks and the two blocks that are about lines) and the button of the rest, each lit while it is on for all of the words; the button of the rest is lit
    /// while one of the commands in its menu is. It is one list of step 1 like the bar over a selection of the Thread (`bar_frame`), over the row over the field of an empty Thread and over the
    /// field's card, outside the field (`tops_over_field`), over the words where those have no room above, and under them where the words have none either; it stays inside the card of the
    /// field (`bar_room`), and gives up its last buttons where that is too narrow (the menu of the rest has their commands, and the keys of all of them stay).
    pub(super) fn format_bar(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        // The box of a link takes the bar's place while it is open.
        if self.format.link.is_some() {
            self.format.drawn.clear();
            crate::probe::forget_named("chat-format-");
            return self.link_editor_card(window, cx);
        }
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
        let lines = text.get(chosen.clone()).is_some_and(|words| words.contains('\n'));
        let now = prompt_marks::active(&text, chosen);
        // The pane that the field is in, as far as its card, gives the bar its room, as the pane does for the bar over a selection of the Thread.
        let pane = self.bar_room(crate::scale::lens(S2), cx);
        let room = pane.map(|(left, right)| crate::scale::design(right - left) - 2.0 * S2);
        let buttons = format_bar::buttons(lines, room);
        let more_on = self.format_menu_open() || format_bar::rest(lines, &buttons).into_iter().any(|action| is_on(&now, action));
        self.format.drawn = buttons.clone();
        let bar = (crate::scale::lens(format_bar::width(&buttons)), crate::scale::lens(format_bar::height()));
        let place = format_bar::place(words, bar, pane, crate::scale::lens(S2), crate::scale::lens(format_bar::GAP), &self.tops_over_field(cx));
        let view = cx.entity().downgrade();
        let stops: Vec<FocusHandle> = buttons.iter().map(|button| self.format_handle(button.id(), cx)).collect();
        let mut drawn: Vec<AnyElement> = Vec::new();
        let mut group = 0;
        for (button, stop) in buttons.into_iter().zip(stops) {
            if button.group() != group {
                group = button.group();
                drawn.push(div().flex_none().w(px(1.0)).h(px(selection::HAIR_H)).mx(px(selection::HAIR_GAP)).bg(design::line(&theme, Tone::Floating)).into_any_element());
            }
            let (icon, label, keys, on) = match button {
                Button::Do(action) => {
                    let on = is_on(&now, action);
                    (action.icon(), action.label(on), action.keys(), on)
                }
                Button::More => (assets::MORE, tr!("More commands"), None, more_on),
            };
            let (id, view) = (button.id(), view.clone());
            drawn.push(
                named(
                    crate::controls::icon_button(id, icon, theme)
                        .on(Tone::Floating)
                        .selected(on)
                        .tip(label, keys.as_deref())
                        .track_focus(&stop)
                        .key_context(crate::controls::stop_context(id))
                        .focus_visible(move |style| style.shadow(design::focus_ring(&theme)))
                        // A press of the pointer does not move the keyboard: the field keeps it, and with it the selection that the command is about.
                        .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
                        .on_click(move |event: &ClickEvent, window, cx| {
                            let at = event.position();
                            view.update(cx, |this, cx| match button {
                                Button::Do(action) => this.format_pressed(action, window, cx),
                                Button::More => this.format_more(at, window, cx),
                            })
                            .ok();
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
            .with_priority(crate::layers::Layer::Menu.level())
            .into_any_element(),
        )
    }
}

/// Whether a command is on for the words that were selected: the mark is on for all of them, the block holds all their lines, or they are in a link.
fn is_on(now: &prompt_marks::Active, action: Action) -> bool {
    match (action.mark(), action.block()) {
        (Some(mark), _) => now.mark(mark),
        (_, Some(block)) => now.block(block),
        _ => now.link().is_some(),
    }
}

/// A number that tells whether the words of the field are the same words as the last time (not a secret, and not stored: it is never read back from anywhere).
fn fingerprint(text: &str) -> u64 {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut hasher = DefaultHasher::new();
    text.hash(&mut hasher);
    hasher.finish()
}
