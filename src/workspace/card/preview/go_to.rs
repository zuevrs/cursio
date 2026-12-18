//! The field that asks for a line of the file in the viewer (`Go to line`, Control-G, and the row of the palette): a bar under the head with the number typed in it. Enter picks that
//! line and brings it into view, and Escape puts the bar away before it puts the file away. The line is worked out by `line_of` (a number, a line past the end is the last one, anything
//! else is no line), and the picking and the bringing into view are `Preview::go_to_line`'s, which a click on a path in a terminal and a line that the one search found already use.

use super::*;
use crate::field::{Field, FieldEvent};
use gpui_kit::{Entity, Subscription};

/// The height of the bar: the one of the bar that the find of a change has under its head.
const BAR: f32 = 32.0;

/// The field and the listening to it, kept while the file is looked at.
pub(super) struct GoTo {
    field: Entity<Field>,
    _typing: Subscription,
    /// Enter was pressed on words that name no line: the bar says what it takes until something else is typed.
    refused: bool,
}

/// The line, counted from one, that what was typed names in a file of `count` lines: a number, with a `L` or a `:` before it and a `:` and a column after it let go (`L12`, `:12`,
/// `12:5`); a line past the end is the last one. None for nothing, for a number that is not a line (0) and for anything that is not a number.
pub(super) fn line_of(typed: &str, count: usize) -> Option<usize> {
    let typed = typed.trim();
    let typed = typed.strip_prefix(['L', 'l', ':']).unwrap_or(typed);
    let (line, _column) = typed.split_once(':').unwrap_or((typed, ""));
    let line = line.trim();
    if count == 0 || line.is_empty() || !line.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    // A number longer than a `usize` is a line past the end too.
    let line = line.parse::<usize>().unwrap_or(usize::MAX);
    (line >= 1).then(|| line.min(count))
}

impl Preview {
    /// The lines of the file as the viewer counts them: what the bar can go to. None where the viewer shows no text (a picture, a table, a file that is not read yet, a file with no line).
    pub(super) fn line_count(&self) -> Option<usize> {
        match self.file() {
            Shown::Text { rows, .. } if self.on_file() && self.edit.is_none() && !rows.is_empty() => Some(rows.len()),
            _ => None,
        }
    }
}

impl Workspace {
    /// The row of the palette and Control-G: the bar opens under the head of the file with the keyboard in its field; where it is open already the keyboard comes back to it, with what was
    /// typed taken. False where there is no text to ask a line of, so that the key can go on.
    pub(in crate::workspace) fn preview_go_to_open(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let theme = self.theme;
        let Some(preview) = self.files.card.preview.as_ref() else { return false };
        let Some(count) = preview.line_count() else { return false };
        if preview.aids.go.is_none() {
            let field = cx.new(|cx| Field::new(tr_f!("Go to line (1 to {count})", count = count), theme, 12.5, window, cx));
            let typing = cx.subscribe(&field, |this, _, _: &FieldEvent, cx| {
                if let Some(go) = this.files.card.preview.as_mut().and_then(|preview| preview.aids.go.as_mut()) {
                    go.refused = false;
                    cx.notify();
                }
            });
            if let Some(preview) = self.files.card.preview.as_mut() {
                preview.aids.go = Some(GoTo { field, _typing: typing, refused: false });
            }
        }
        let Some(field) = self.files.card.preview.as_ref().and_then(|preview| preview.aids.go.as_ref()).map(|go| go.field.clone()) else { return false };
        let focus = field.read(cx).focus.clone();
        window.focus(&focus, cx);
        field.update(cx, |field, cx| field.select_all(window, cx));
        cx.notify();
        true
    }

    /// Whether the file that is looked at has lines to ask for (the palette lists `Go to line` while it has).
    pub(in crate::workspace) fn preview_has_lines(&self) -> bool {
        self.files.card.preview.as_ref().is_some_and(|preview| preview.line_count().is_some())
    }

    /// Whether the bar is open over the file that is looked at.
    pub(in crate::workspace) fn preview_go_to_is_open(&self) -> bool {
        self.files.card.preview.as_ref().is_some_and(|preview| preview.aids.go.is_some())
    }

    /// Whether the keyboard is in the field of the bar: what is typed there is not a key of the file (a space is a space in it, and an arrow moves the caret).
    pub(in crate::workspace) fn preview_go_to_has_keyboard(&self, window: &Window, cx: &gpui_kit::App) -> bool {
        self.files.card.preview.as_ref().and_then(|preview| preview.aids.go.as_ref()).is_some_and(|go| go.field.read(cx).focus.is_focused(window))
    }

    /// Escape and the cross: the bar is put away and the keyboard goes back to the viewer.
    pub(in crate::workspace) fn preview_go_to_close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(preview) = self.files.card.preview.as_mut() else { return };
        if preview.aids.go.take().is_none() {
            return;
        }
        let focus = self.peek_focus.clone();
        window.focus(&focus, cx);
        cx.notify();
    }

    /// Enter: the line that was typed is picked and brought into view, and the bar is put away. Words that name no line leave the bar open, and it says what it takes.
    fn preview_go_to_apply(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(preview) = self.files.card.preview.as_mut() else { return };
        let (Some(go), Some(count)) = (preview.aids.go.as_ref(), preview.line_count()) else { return };
        let typed = go.field.read(cx).text().to_string();
        match line_of(&typed, count) {
            Some(line) => {
                preview.line = Some(line);
                preview.go_to_line();
                self.preview_go_to_close(window, cx);
            }
            None => {
                if let Some(go) = preview.aids.go.as_mut() {
                    go.refused = true;
                }
                cx.notify();
            }
        }
    }

    /// The bar under the head: the field, what it takes once Enter was pressed on what it does not take, and the way to put it away.
    pub(super) fn preview_go_to_bar(&self, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        let preview = self.files.card.preview.as_ref()?;
        let go = preview.aids.go.as_ref()?;
        let count = preview.line_count()?;
        let theme = self.theme;
        let takes = go.refused.then(|| {
            div().flex_none().px(px(controls::SM)).text_size(px(11.5)).text_color(theme.warn).child(SharedString::from(tr_f!("A line from 1 to {count}", count = count)))
        });
        Some(
            probe::named(
                div()
                    .id("preview-go-bar")
                    .flex_none()
                    .h(px(BAR))
                    .pl(px(controls::MD))
                    .pr(px(controls::SM))
                    .flex()
                    .items_center()
                    .gap(px(controls::SM))
                    .border_b_1()
                    .border_color(theme.overlay_border)
                    // The field leaves Enter and Escape to whoever holds it, and neither gets on to the keys of the viewer while the bar has the keyboard.
                    .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                        match event.keystroke.key.as_str() {
                            "enter" => this.preview_go_to_apply(window, cx),
                            "escape" => this.preview_go_to_close(window, cx),
                            _ => return,
                        }
                        cx.stop_propagation();
                    }))
                    .child(probe::named(div().flex_1().min_w_0().child(go.field.clone()), || "preview-go-input".to_string()))
                    .children(takes.map(|takes| probe::named(takes, || "preview-go-takes".to_string())))
                    .child(probe::named(
                        widgets::round_button("preview-go-close", assets::CLOSE, theme, 22.0)
                            .tooltip(widgets::tip(tr!("Close"), None, Some(tr!("Esc").to_string()), theme))
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.preview_go_to_close(window, cx))),
                        || "preview-go-close".to_string(),
                    )),
                || "preview-go-bar".to_string(),
            )
            .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::line_of;

    #[test]
    fn a_number_is_the_line_and_one_past_the_end_is_the_last() {
        assert_eq!(line_of("7", 30), Some(7));
        assert_eq!(line_of("  12  ", 30), Some(12));
        assert_eq!(line_of("1", 30), Some(1));
        assert_eq!(line_of("30", 30), Some(30));
        assert_eq!(line_of("31", 30), Some(30));
        assert_eq!(line_of("99999999999999999999999999", 30), Some(30));
    }

    #[test]
    fn the_marks_that_a_line_is_written_with_are_let_go() {
        assert_eq!(line_of("L12", 30), Some(12));
        assert_eq!(line_of("l12", 30), Some(12));
        assert_eq!(line_of(":12", 30), Some(12));
        assert_eq!(line_of("12:5", 30), Some(12));
        assert_eq!(line_of("12:", 30), Some(12));
        assert_eq!(line_of(" L 12 ", 30), Some(12), "a space after the mark is let go too");
    }

    #[test]
    fn no_number_is_no_line() {
        for typed in ["", " ", "0", "00", "-3", "+3", "1.5", "1e3", "abc", "12abc", "L", ":", "::5", "\u{663}"] {
            assert_eq!(line_of(typed, 30), None, "{typed:?}");
        }
        assert_eq!(line_of("5", 0), None, "a file with no lines has none");
    }
}
