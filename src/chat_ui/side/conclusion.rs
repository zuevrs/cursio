//! A conclusion carried out of a side's answer: the words that are selected in an answer, offered to the Thread's own draft with where they come from. The side is for
//! asking while the Thread goes on, and what it answers is often one sentence of a longer text; `Add to the Thread` under the answer takes all of it, and this takes
//! only what the person picked. The bar that offers it is the one small bar of the family (`bar_frame`) over the end of the selection, in the card of a fork's side
//! and in the card of omp's own side question alike. It adds to the Thread's draft and does nothing else: no message is sent, no agent is started, the Thread's
//! file chips and text stay as they were (`ChatView::add_text`), and the draft is what the person reads and sends.

use super::*;
use crate::chat_ui::cursor::bar_frame;
use crate::chat_ui::selection;
use crate::design::{self, Lit, Tone};
use gpui_kit::base::TextSelection;
use gpui_kit::{MouseDownEvent, MouseUpEvent, Pixels, Point, anchored, deferred, point};

/// How much of the question the line that says where the words are from holds: the first line of it, cut at a letter.
const QUESTION_SHOWN: usize = 120;

/// The line that stands under the quoted words, still inside the quote: that they are from a question asked on the side, and which. None of the question's words are
/// left out but its blanks (one line), and a long one is cut.
fn source_line(question: Option<&str>) -> String {
    let one_line = question.map(|question| question.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|question| !question.is_empty());
    let from = match one_line {
        Some(question) => {
            let shown = crate::graphemes::head(&question, QUESTION_SHOWN);
            let shown = if shown.len() < question.len() { format!("{shown}\u{2026}") } else { shown.to_string() };
            tr_f!("From a side question: {question}", question = shown)
        }
        None => tr!("From a side question").to_string(),
    };
    format!("\u{2014} {from}")
}

/// What goes into the Thread's field for a conclusion: the words quoted as an answer is (`chat_msgs::quote`), then, as part of the same quote, the line that says where they
/// are from, and a blank line after, for the person's own words to be written there.
pub(in crate::chat_ui) fn quoted(words: &str, question: Option<&str>) -> String {
    let quote = chat_msgs::quote(words);
    format!("{}\n>\n> {}\n\n", quote.trim_end(), source_line(question))
}

/// Words with their blanks run together, for finding what was selected in what was written: the window sets an answer's lines as it likes, and the selection reads them
/// back with the breaks of the lines it saw.
fn squashed(words: &str) -> String {
    words.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The question that the answer holding `words` answers, among `answers` (each a question and the Markdown of its answer, oldest first): the newest answer whose words (as the
/// person reads them) hold what was selected, or the newest answer where none does. None where the question is not known.
pub(in crate::chat_ui) fn question_among<'a>(answers: impl IntoIterator<Item = (&'a str, &'a str)>, words: &str) -> Option<String> {
    let wanted = squashed(words);
    let (mut newest, mut holding) = (None, None);
    for (question, answer) in answers {
        if answer.trim().is_empty() {
            continue;
        }
        newest = Some(question);
        if !wanted.is_empty() && squashed(&chat_msgs::plain_of(answer)).contains(&wanted) {
            holding = Some(question);
        }
    }
    holding.or(newest).filter(|question| !question.trim().is_empty()).map(str::to_string)
}

/// The same among the items of a side's log: each answer has the message that stands before it, as the card shows it (the brief that went with the first question is not part
/// of it).
pub(super) fn question_of(items: &[Item], words: &str) -> Option<String> {
    let mut question = "";
    let mut answers = Vec::new();
    for item in items {
        match item {
            Item::User { text, queued: false, .. } => question = crate::chat_restart::displayed_user_text(text),
            Item::Said(text) => answers.push((question, text.as_str())),
            _ => {}
        }
    }
    question_among(answers, words)
}

/// Whether a Thread that stands as `now` takes a conclusion into its draft: its agent is up. It may be at work, for what goes in is a draft that the person sends when they
/// choose, and a side is asked while the Thread goes on; the button under a whole answer keeps its own rule (`add_to_thread`).
pub(in crate::chat_ui) fn thread_takes(now: chat_msgs::Now) -> bool {
    now.open
}

/// The words of a selection that is on the screen, and whether the person is pressing on the bar that offers them: what a card holds of it between two frames.
#[derive(Default)]
pub(in crate::chat_ui) struct Conclusion {
    /// A press began in the card's answers, so that what is let go next is a selection made there and not the Thread's under the card.
    inside: bool,
    picked: Option<Pick>,
}

struct Pick {
    /// Where the pointer was let go: the bar floats over it.
    at: Point<Pixels>,
    /// What is selected, as the last frame read it: the kit has not painted the end of a drag when it is let go, so the words come with the frames.
    text: String,
    /// A frame has seen the selection: from then on, a selection that is gone takes the bar with it.
    seen: bool,
    /// A press is on the bar: the press that clears the selection is the one that begins its click, and the bar waits for it.
    pressed: bool,
}

impl Conclusion {
    /// A press in the card's answers begins another selection: the bar of the one before it goes, and what is let go next is looked at.
    pub(in crate::chat_ui) fn press(&mut self) {
        self.inside = true;
        self.picked = None;
    }

    /// The pointer is let go. Where it was pressed in the card's answers, the bar is asked for once the text has had its say in the matter (the window's selection is made
    /// when the release has been heard by all), and the card is drawn again.
    pub(in crate::chat_ui) fn release<T: 'static>(&mut self, at: Point<Pixels>, card: WeakEntity<T>, of: fn(&mut T) -> &mut Conclusion, window: &mut Window, cx: &mut App) {
        if !std::mem::take(&mut self.inside) {
            return;
        }
        window.defer(cx, move |window, cx| {
            card.update(cx, |card, cx| {
                of(card).picked = TextSelection::has_selection(window, cx).then(|| Pick { at, text: String::new(), seen: false, pressed: false });
                cx.notify();
            })
            .ok();
        });
    }

    /// The frame reads what is selected now, while the bar has a selection to hold: a selection that is gone, or one that may not be offered now (`allowed`: an answer that is
    /// being written moves under the pointer), takes the bar away.
    pub(in crate::chat_ui) fn refresh(&mut self, allowed: bool, window: &mut Window, cx: &mut App) {
        let Some(pick) = self.picked.as_mut() else { return };
        if !allowed {
            self.picked = None;
            return;
        }
        if TextSelection::has_selection(window, cx) {
            pick.seen = true;
            if let Some(words) = selection::words(&TextSelection::selected_text(window, cx)) {
                pick.text = words;
            }
        } else if pick.seen && !pick.pressed {
            self.picked = None;
        }
    }

    /// The words that the bar holds, while it is up.
    pub(in crate::chat_ui) fn words(&self) -> Option<&str> {
        self.picked.as_ref().map(|pick| pick.text.as_str()).filter(|text| !text.is_empty())
    }

    /// Whether the bar is up.
    pub(in crate::chat_ui) fn is_up(&self) -> bool {
        self.words().is_some()
    }

    /// The bar goes and the selection stays (a turn of the wheel moves the words from under it; Escape). Whether there was a bar.
    pub(in crate::chat_ui) fn put_away(&mut self) -> bool {
        let was_up = self.is_up();
        self.picked = None;
        was_up
    }

    /// The words were taken: nothing is selected and the bar is gone.
    pub(in crate::chat_ui) fn let_go(&mut self, window: &mut Window, cx: &mut App) {
        TextSelection::clear(window, cx);
        self.picked = None;
    }

    /// The bar over the end of the selection: one action, `Add to the Thread`, with the key of the Thread's own quote as small key caps (the card's root has the bar's key context
    /// while it is up, `KEY_CONTEXT`). It keeps `S2` from the window's edges and gives up its key before it is cut. `room` is the pane's width in design points, `add` is what
    /// the action does to the card.
    pub(in crate::chat_ui) fn bar<T: 'static>(
        &self,
        theme: Theme,
        room: f32,
        card: WeakEntity<T>,
        of: fn(&mut T) -> &mut Conclusion,
        add: fn(&mut T, &mut Window, &mut Context<T>),
        window: &Window,
    ) -> Option<AnyElement> {
        let pick = self.picked.as_ref().filter(|pick| !pick.text.is_empty())?;
        let (label, keys) = (tr!("Add to the Thread"), selection::quote_keys());
        let word = crate::scale::design(selection::measure(window, label, THREAD_ROW, FontWeight::NORMAL));
        let parts = [(word, keys.map_or(0, |keys| crate::controls::key_caps(keys).len()))];
        let room = room - 2.0 * S2;
        let caps = selection::keys_fit(&parts, Some(room));
        let (cap_fill, cap_lit) = (design::hover(&theme, Tone::Floating), design::selected(&theme, Tone::Floating));
        let caps_drawn = keys.filter(|_| caps).map(crate::controls::key_caps).unwrap_or_default();
        let (id, menu) = ("chat-conclusion-add", "chat-conclusion-menu");
        let button = div()
            .id(id)
            .group(id)
            .h(px(selection::ACTION_H))
            .px(px(selection::ACTION_PAD))
            .flex()
            .flex_none()
            .items_center()
            .gap(px(selection::ACTION_GAP))
            .shaped(Form::Chip)
            .text_size(px(THREAD_ROW))
            .text_color(theme.text)
            .cursor_pointer()
            .lit_shaped(&theme, Lit::Menu)
            .on_click({
                let card = card.clone();
                move |_: &ClickEvent, window, cx| {
                    card.update(cx, |card, cx| add(card, window, cx)).ok();
                }
            })
            .child(label)
            .when(!caps_drawn.is_empty(), |this| {
                this.child(div().flex().flex_none().items_center().gap(px(selection::CAPS_GAP)).children(
                    caps_drawn.into_iter().map(|key| crate::controls::key_cap_over(key, theme.text_faint, cap_fill).group_hover(id, move |style| style.bg(cap_lit))),
                ))
            });
        let wide = selection::bar_width(&parts, caps);
        let left = selection::left_edge(f32::from(pick.at.x), crate::scale::lens(wide), None, crate::scale::lens(S2));
        let bar = bar_frame(&theme)
            .when(wide > room, |this| this.max_w(px(room)).overflow_hidden())
            // The press that clears the selection is the one that begins the click on the action: the bar waits for it, and takes nothing under it.
            .occlude()
            .on_mouse_down(MouseButton::Left, {
                let card = card.clone();
                move |_: &MouseDownEvent, _, cx| {
                    card.update(cx, |card, _| {
                        if let Some(pick) = of(card).picked.as_mut() {
                            pick.pressed = true;
                        }
                    })
                    .ok();
                    cx.stop_propagation();
                }
            })
            .on_mouse_up_out(MouseButton::Left, move |_: &MouseUpEvent, _, cx| {
                card.update(cx, |card, cx| {
                    if let Some(pick) = of(card).picked.as_mut() {
                        pick.pressed = false;
                    }
                    cx.notify();
                })
                .ok();
            })
            .child(named(button, move || id.to_string()));
        Some(
            deferred(
                anchored()
                    .position(point(crate::scale::raw(left), pick.at.y - px(selection::LIFT)))
                    .anchor(Anchor::BottomLeft)
                    .snap_to_window_with_margin(px(S2))
                    .child(named(bar, move || menu.to_string())),
            )
            .with_priority(crate::layers::Layer::Menu.level())
            .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(text: &str) -> Item {
        Item::Said(text.to_string())
    }

    fn asked(text: &str) -> Item {
        Item::User { text: text.to_string(), queued: false, files: Vec::new() }
    }

    #[test]
    fn a_conclusion_is_quoted_with_the_question_it_answers_inside_the_same_quote() {
        let quoted = quoted("Use the second lock.", Some("Which lock is it?"));
        assert_eq!(quoted, "> Use the second lock.\n>\n> \u{2014} From a side question: Which lock is it?\n\n");
    }

    #[test]
    fn a_long_or_many_lined_question_is_one_short_line() {
        let long = format!("what\nis\n{}", "x".repeat(300));
        let line = source_line(Some(&long));
        assert!(!line.contains('\n') && line.ends_with('\u{2026}'), "{line:?}");
        assert!(line.chars().count() < 160, "{}", line.chars().count());
        assert_eq!(source_line(Some("  \n ")), "\u{2014} From a side question");
        assert_eq!(source_line(None), "\u{2014} From a side question");
    }

    #[test]
    fn several_lines_of_a_conclusion_are_all_quoted_and_the_source_comes_once_after_them() {
        let quoted = quoted("one\n\ntwo", Some("why"));
        assert_eq!(quoted, "> one\n>\n> two\n>\n> \u{2014} From a side question: why\n\n");
    }

    #[test]
    fn the_question_is_that_of_the_answer_that_holds_the_words() {
        let items = vec![asked("first?"), said("The **first** answer says alpha."), asked("second?"), said("The second one says beta.")];
        assert_eq!(question_of(&items, "says alpha").as_deref(), Some("first?"));
        assert_eq!(question_of(&items, "says\nbeta").as_deref(), Some("second?"), "a line that the window broke is one space");
    }

    #[test]
    fn words_that_no_answer_holds_come_from_the_newest_answer() {
        let items = vec![asked("first?"), said("alpha"), asked("second?"), said("beta")];
        assert_eq!(question_of(&items, "gamma").as_deref(), Some("second?"));
        assert_eq!(question_of(&[], "gamma"), None);
    }

    #[test]
    fn the_brief_that_went_with_the_first_question_is_not_the_source() {
        let wire = format!("{}\n\nwhy does it hang?", crate::chat_restart::side_prelude("the brief of the Thread"));
        let items = vec![asked(&wire), said("a lock")];
        assert_eq!(question_of(&items, "a lock").as_deref(), Some("why does it hang?"));
    }
}
