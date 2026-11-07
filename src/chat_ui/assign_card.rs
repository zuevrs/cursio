//! The card that opens over the row of a child agent when the pointer rests on it: what the child was sent to do, in the words it was sent in
//! (`t2` of `build97_p3_threads_browser_computers`). The row says the first line of it and no more (`acp::child::about_of`); to read the rest a person had
//! to open the helper's own Thread. The words are set as the Thread sets its prose (`prose_style`), at most `MOST_LINES` lines of them and then a line that
//! says how many more there are. The card is a tooltip of GPUI's: it comes after `REST` of the pointer's rest on the row, goes when the pointer leaves it,
//! and the pointer is never on it, so nothing in it can be selected or pressed. A row of a call that was sent no words has none.

use super::*;
use gpui_kit::AnyView;
use std::rc::Rc;

/// How long the pointer rests on the row before its card comes: 400 ms, quicker than the 500 of a control's tip, because a person who points at the row of a
/// helper is there to read it.
pub(super) const REST: Duration = Duration::from_millis(400);
/// How many lines of what the child was sent the card sets: the blank line between two paragraphs counts, as it takes the room of a line.
pub(super) const MOST_LINES: usize = 24;
/// The most characters the card sets, so that a few very long lines do not make a card that is taller than its 24 lines (some 60 characters fill a line).
const MOST_CHARS: usize = 1_400;
/// How wide the card is at most, and the room it keeps from the edges of the window.
const WIDTH: f32 = 440.0;
const MARGIN: f32 = 8.0;

/// What the card sets of the words, and how many lines it leaves out: the first `MOST_LINES` lines that fit in `MOST_CHARS`, a line that does not fit
/// cut at its last whole word with an ellipsis. None for words that are nothing but blanks (a call that was sent nothing has no card).
pub(super) fn shown(words: &str) -> Option<(String, usize)> {
    let words = words.trim();
    if words.is_empty() {
        return None;
    }
    let lines: Vec<&str> = words.lines().collect();
    let mut kept: Vec<String> = Vec::new();
    let mut room = MOST_CHARS;
    for line in &lines {
        if kept.len() == MOST_LINES || room == 0 {
            break;
        }
        let size = line.chars().count();
        if size <= room {
            kept.push((*line).to_string());
            room -= size;
            continue;
        }
        // A line that does not fit is cut at the last word that does, and what follows it is left out with the lines after it.
        let head = crate::graphemes::head(line, room);
        let head = head.rsplit_once(char::is_whitespace).map_or(head, |(before, _)| before).trim_end();
        kept.push(format!("{head}\u{2026}"));
        break;
    }
    let left = lines.len() - kept.len();
    Some((kept.join("\n"), left))
}

/// The last line of a card that left lines out.
pub(super) fn more_words(left: usize) -> String {
    format!("and {left} more {}", if left == 1 { "line" } else { "lines" })
}

/// What a card is built from, as a row holds it between frames.
pub(super) type Build = Rc<dyn Fn(&mut Window, &mut App) -> AnyView>;

/// The card of the row of `tool`, to hang on the header of the row, when the call started a child that was sent words (`ChatLog::assigned`).
pub(super) fn of(tool: &Tool, view: &WeakEntity<ChatView>, theme: Theme, cx: &App) -> Option<Build> {
    if !chat_tools::starts_child(tool) {
        return None;
    }
    let sent = view.read_with(cx, |this, cx| this.terminal.read(cx).chat().and_then(|log| log.assigned.get(&tool.id).cloned())).ok().flatten()?;
    let (words, left) = shown(&sent)?;
    let words = SharedString::from(words);
    let rest = (left > 0).then(|| SharedString::from(more_words(left)));
    let door = view.clone();
    let build: Build = Rc::new(move |_: &mut Window, cx: &mut App| -> AnyView { cx.new(|_| Card { words: words.clone(), rest: rest.clone(), theme, door: door.clone() }).into() });
    Some(build)
}

/// The card itself, as GPUI holds it while it is up.
struct Card {
    words: SharedString,
    rest: Option<SharedString>,
    theme: Theme,
    /// The Thread the row belongs to: the way the prose sets a link's menu (`prose_view_shared`, build98 t2). The pointer is never on the card, so no link in it is pressed,
    /// but the prose is set the one way everywhere.
    door: WeakEntity<ChatView>,
}

/// What the card is made of: a box `wide` points across, its parts one over the other, as a frame of step 1 (`design::POP`: a control's corner, 12 across and `HALF` above and
/// below, the one ring and the tight shadow, its parts the step's `gap` apart). It was a tip's corner with the room of a card, 14 and 10 (build168, s8).
fn frame(theme: &Theme, wide: f32) -> gpui_kit::Div {
    div().w(px(wide)).flex().flex_col().gap(px(crate::design::POP.gap)).elevated(theme, crate::design::POP)
}

impl Render for Card {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let wide = WIDTH.min(f32::from(crate::scale::viewport(window).width) - 2.0 * (widgets::TIP_GAP + MARGIN)).max(160.0);
        // GPUI puts what it is given a point from the pointer and flips it at the window's edge: the gap is part of what it is given, as a control's tip has it.
        div().p(px(widgets::TIP_GAP)).child(named(
            frame(&theme, wide)
                .child(div().w_full().child(prose_view_shared(("assign-card-words", 0), self.words.clone(), theme, &self.door)))
                .when_some(self.rest.clone(), |this, rest| {
                    this.child(named(div().text_size(px(THREAD_META)).text_color(dim(theme)).child(rest), || "assign-card-more".to_string()))
                }),
            || "assign-card".to_string(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(count: usize) -> String {
        (1..=count).map(|n| format!("line {n}")).collect::<Vec<_>>().join("\n")
    }

    /// build168 s8: the card is a frame of step 1 (`design::POP`: a control's corner, 12 across and `HALF` above and below), as a tip is but for its corner, with the one ring and
    /// the tight shadow, in every scheme; it had a tip's corner with the padding of a card, 14 and 10.
    #[test]
    fn the_card_is_a_frame_of_step_one_in_every_scheme() {
        use crate::design::frame_check::{assert_frame, assert_room, themes, told};
        for (name, theme) in themes() {
            let style = told(&mut frame(&theme, WIDTH));
            assert_frame(&style, &theme, crate::design::POP, name);
            assert_room(&style, (12.0, 12.0, 6.0, 6.0), name);
        }
    }

    #[test]
    fn words_that_fit_are_shown_whole_and_say_nothing_is_left() {
        assert_eq!(shown("Read src/ and say which module owns the chat."), Some(("Read src/ and say which module owns the chat.".to_string(), 0)));
        let paragraphs = "First paragraph.\n\nSecond one,\nin two lines.";
        assert_eq!(shown(paragraphs), Some((paragraphs.to_string(), 0)), "the blank line is kept: it is the gap between paragraphs");
        assert_eq!(shown("  \n  one  \n\n"), Some(("one".to_string(), 0)), "blanks round the words are not words");
    }

    #[test]
    fn words_that_are_blanks_have_no_card() {
        for nothing in ["", " ", "\n\n", " \t \r\n "] {
            assert_eq!(shown(nothing), None, "{nothing:?}");
        }
    }

    #[test]
    fn a_long_brief_shows_twenty_four_lines_and_counts_the_rest() {
        let (shown_words, left) = shown(&lines(40)).unwrap();
        assert_eq!(shown_words.lines().count(), MOST_LINES);
        assert_eq!(left, 16);
        assert_eq!(shown_words.lines().last(), Some("line 24"));
        let (_, one_left) = shown(&lines(MOST_LINES + 1)).unwrap();
        assert_eq!(one_left, 1);
        assert_eq!(more_words(1), "and 1 more line");
        assert_eq!(more_words(16), "and 16 more lines");
        let (exact, none) = shown(&lines(MOST_LINES)).unwrap();
        assert_eq!((exact.lines().count(), none), (MOST_LINES, 0), "exactly the most is no more");
    }

    #[test]
    fn a_line_that_is_too_long_is_cut_at_a_whole_word_with_an_ellipsis() {
        let long = "word ".repeat(1_000);
        let (words, left) = shown(&long).unwrap();
        assert!(words.chars().count() <= MOST_CHARS + 1, "{} characters", words.chars().count());
        assert!(words.ends_with("word\u{2026}"), "cut at the end of a word: {:?}", &words[words.len().saturating_sub(12)..]);
        assert_eq!(left, 0, "it was one line, and the line is the card's last");
        // A word with no blank in it is cut where it must be, and never in the middle of a letter with its accents or a family of emoji.
        let family = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}".repeat(600);
        let (cut, _) = shown(&family).unwrap();
        assert!(cut.ends_with('\u{2026}'));
        assert!(cut.trim_end_matches('\u{2026}').chars().count() <= MOST_CHARS);
        let unbroken = "x".repeat(5_000);
        let (cut, _) = shown(&unbroken).unwrap();
        assert_eq!(cut.chars().count(), MOST_CHARS + 1);
    }

    #[test]
    fn a_few_long_lines_do_not_make_a_card_of_more_than_the_room() {
        let paragraph = format!("{}\n", "sentence of the brief. ".repeat(40));
        let many = paragraph.repeat(30);
        let (words, left) = shown(&many).unwrap();
        assert!(words.chars().count() <= MOST_CHARS + 24, "{} characters", words.chars().count());
        assert!(left >= 20, "the lines that did not fit are counted: {left}");
    }

    #[test]
    fn crlf_and_a_thousand_lines_are_cut_in_the_same_place() {
        let crlf = lines(40).replace('\n', "\r\n");
        assert_eq!(shown(&crlf).map(|(_, left)| left), Some(16));
        let (words, left) = shown(&lines(1_000)).unwrap();
        assert_eq!((words.lines().count(), left), (MOST_LINES, 1_000 - MOST_LINES));
    }
}
