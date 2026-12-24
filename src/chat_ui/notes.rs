//! A note of the conversation (`Item::Note`): what the window or the agent says besides the answer, in the chat's own small words, so that
//! it can be selected and copied as everything else that is said is. A note has ONE look: a small grey line (red only for a failure) of
//! plain words, with no mark of Markdown, no longer than a line of the narrowest pane; what more it said is behind `Details`. The one note that is
//! drawn another way is the change of a setting, which is an event of the Thread and stands between two hairlines (`event_rule`).

use super::*;
use crate::design::{Form, Lit, Shaped};

/// How many letters of a note stand on one line of a pane that is 360 points wide, in `THREAD_META` size, with the room that `Details` takes:
/// the line is about 265 points there, and a letter of a font that is wide for its size is 6.6, so that 36 are a line in any font. It is
/// what a note is cut by until the list has said how wide it is (the first frame), and in the tests of the cut.
pub(super) const ONE_LINE: usize = 36;

/// The room left over when a line is measured: the library sets the words in a font of its own, and a line that fills the room to the
/// last point would wrap for one letter.
const SLACK: f32 = 6.0;

/// The word of the button that opens what a note said besides its line, and shuts it (its chevron says which: `chat_states::details_trigger`).
const DETAILS: &str = tr_const!("Details");

/// What a note shows: its line, and under `Details` what it said besides (the lines after the first, or the rest of a first line that
/// is longer than a line). Nothing that it said is lost.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Look {
    pub(super) line: String,
    pub(super) more: Option<String>,
}

/// What says whether some words stand on one line of the pane: the words, and whether `Details` stands at the end of that line.
type Fits<'a> = &'a dyn Fn(&str, bool) -> bool;

/// The look of a note's words when a line is `ONE_LINE` letters (a cut's own mark, and the mark that closes a quotation after it, are not counted).
pub(super) fn look_of(text: &str) -> Look {
    look_in(text, &|line, _| {
        let marks = if line.ends_with("\u{2026}\u{201d}") { 2 } else { usize::from(line.ends_with('\u{2026}')) };
        line.chars().count() <= ONE_LINE + marks
    })
}

/// The mark that closes a quotation that a cut of `words` left open: a closing `”` where the words have more `“` than `”`, and nothing where every
/// quotation is shut or there is none. A note of what a helper said is the sentence and, in curly quotes, its words (`manager::wake_note`); cut
/// in the middle of them, its line would end on a mark that opens a quotation nothing closes.
fn closing(words: &str) -> &'static str {
    let (opened, shut) = (words.matches('\u{201c}').count(), words.matches('\u{201d}').count());
    if opened > shut { "\u{201d}" } else { "" }
}

/// The look of a note's words: its first line, in plain words, when that is one line long; else the first sentence of it, when that is;
/// else as many whole words of it as stand on a line, and then all of it is behind `Details`.
fn look_in(text: &str, fits: Fits) -> Look {
    let mut lines = text.lines().map(str::trim).filter(|line| !line.is_empty()).map(unmarked).peekable();
    let first = lines.next().unwrap_or_default();
    let mut more: Vec<String> = Vec::new();
    // `Details` is at the end of the line when a second line is behind it.
    let line = if fits(&first, lines.peek().is_some()) {
        first
    } else if let Some((sentence, rest)) = first_sentence(&first, fits) {
        more.push(rest);
        sentence
    } else {
        more.push(first.clone());
        cut_at_a_word(&first, fits)
    };
    more.extend(lines);
    Look { line, more: (!more.is_empty()).then(|| more.join("\n")) }
}

/// A line with its pairs of backticks taken away: the words between them stay, as they were not a mark but the way a name was set in code.
/// A backtick that has no partner is a backtick.
fn unmarked(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut rest = line;
    while let Some(open) = rest.find('`') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        match after.find('`') {
            Some(close) if close > 0 => {
                out.push_str(&after[..close]);
                rest = &after[close + 1..];
            }
            _ => {
                out.push('`');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// The first sentence of a line, with its full stop, when it is one line long and something follows it, and what follows. A sentence that ends
/// inside a quotation closes it (`closing`), and what stands behind `Details` is then the whole line, so that the two marks of a quotation are never
/// one on the line and the other behind a button.
fn first_sentence(line: &str, fits: Fits) -> Option<(String, String)> {
    let end = ['.', '!', '?'].into_iter().filter_map(|stop| line.find(&format!("{stop} "))).min()?;
    let (sentence, rest) = (&line[..=end], line[end + 1..].trim());
    let shut = closing(sentence);
    let shown = format!("{sentence}{shut}");
    (fits(&shown, true) && !rest.is_empty()).then(|| {
        let more = if shut.is_empty() { rest.to_string() } else { line.to_string() };
        (shown, more)
    })
}

/// As many whole words of a line as stand on one line, and the mark that there is more, inside the quotation that the cut falls in (`closing`).
/// A word that is longer than the line (an address) is cut where the line ends, for there is no space to cut it at.
fn cut_at_a_word(line: &str, fits: Fits) -> String {
    use unicode_segmentation::UnicodeSegmentation;
    const MORE: char = '\u{2026}';
    let ending = |cut: &str| format!("{cut}{MORE}{}", closing(cut));
    let fitting = |cut: &&str| !cut.is_empty() && fits(&ending(cut), true);
    let ends = line.match_indices(' ').map(|(at, _)| at).chain(std::iter::once(line.len())).rev();
    let by_words = ends.map(|end| line[..end].trim_end_matches([' ', ',', ';', ':', '-', '.'])).find(fitting);
    // The cut by letters is the last edge of a whole cluster that fits, never inside a family of emoji or between a letter and its accent.
    let by_letters = || line.grapheme_indices(true).map(|(at, _)| &line[..at]).rev().find(fitting);
    ending(by_words.or_else(by_letters).unwrap_or_default())
}

/// The words of a note as the library's Markdown has them: nothing in them is a mark, and a note shows none (a pair of backticks is the
/// words between them, a path is as it is written, and no word is set in code); an address is a link, and every other mark stays what
/// it was written as. A line that was ended by hand is ended there.
pub(super) fn markdown_of(text: &str) -> String {
    text.split('\n').map(line_of).collect::<Vec<_>>().join("\\\n")
}

/// One line of a note: the room before it dropped (four spaces would make it code), what looks like the start of a list not one.
fn line_of(line: &str) -> String {
    let line = line.trim();
    let mut out = String::with_capacity(line.len() + 8);
    if line.starts_with("- ") || line.starts_with("+ ") {
        out.push('\\');
    }
    let digits = line.bytes().take_while(u8::is_ascii_digit).count();
    let numbered = digits > 0 && matches!(line.as_bytes().get(digits), Some(b'.' | b')')) && line.as_bytes().get(digits + 1) == Some(&b' ');
    let rest = if numbered {
        out.push_str(&line[..digits]);
        out.push('\\');
        &line[digits..]
    } else {
        line
    };
    inline(rest, &mut out);
    out
}

/// A line with its pairs of backticks taken away (the words between them are plain words, set by `plain` as the others are); a backtick
/// that has no partner on the line, or none that holds anything, is said as a backtick.
fn inline(line: &str, out: &mut String) {
    let mut rest = line;
    while let Some(open) = rest.find('`') {
        plain(&rest[..open], out);
        let after = &rest[open + 1..];
        match after.find('`') {
            Some(close) if close > 0 => {
                plain(&after[..close], out);
                rest = &after[close + 1..];
            }
            _ => {
                out.push_str("\\`");
                rest = after;
            }
        }
    }
    plain(rest, out);
}

/// Plain words: each word is set by `word_of`, with the spaces between them as they were.
fn plain(words: &str, out: &mut String) {
    for (at, word) in words.split(' ').enumerate() {
        if at > 0 {
            out.push(' ');
        }
        word_of(word, out);
    }
}

/// One word: an address is a link (what a full stop or a comma after it is not part of), and the marks of any other word, a path too,
/// are said as they were written.
fn word_of(word: &str, out: &mut String) {
    let stem = word.trim_end_matches(['.', ',', ';', ':', ')', '!', '?']);
    let tail = &word[stem.len()..];
    if is_address(stem) {
        out.push('<');
        out.push_str(stem);
        out.push('>');
    } else {
        escape(stem, out);
    }
    escape(tail, out);
}

/// Whether a word is the address of a page.
fn is_address(word: &str) -> bool {
    (word.starts_with("http://") || word.starts_with("https://")) && word.len() > "https://".len() && !word.contains(['<', '>', '`'])
}

/// The marks of Markdown said as the characters that they are.
fn escape(words: &str, out: &mut String) {
    for ch in words.chars() {
        if "\\*_[]<>~#|".contains(ch) {
            out.push('\\');
        }
        out.push(ch);
    }
}

/// The row of a note: its line at the edge of the column, in the small words of what is said beside the answer (the quiet ones for a note,
/// red for a failure), set by the library as the answer is, so that a drag selects them and they are copied with the rest; and, when it
/// said more than the line, `Details` at the end of the line, which opens the rest under it. The line is as long as the list is wide, and
/// no longer: a note that said a sentence of a child agent stands whole in a wide pane and is cut in a narrow one.
pub(super) fn row(ix: usize, text: &str, bad: bool, theme: Theme, view: &WeakEntity<ChatView>, window: &Window, cx: &App) -> AnyElement {
    if !bad && let Some(number) = crate::chat::queue_join::earlier_file(text).or_else(|| draft_owner::earlier(text)) {
        let local_draft = draft_owner::earlier(text).is_some();
        let words = if local_draft { tr!(draft_owner::EARLIER) } else { tr!(crate::chat::queue_join::EARLIER) };
        if local_draft || view.read_with(cx, |this, _| this.agent_is_here()).unwrap_or(false) {
            let offer = button::Offer {
                label: tr!(crate::os_words::file_words(tr_const!("Show in Finder"))),
                words: "chat-note-earlier-queue",
                button: "chat-note-earlier-queue-show",
                bad: false,
                press: |this, ix, cx| {
                    let Some(log) = this.terminal.read(cx).chat() else { return };
                    let Some(crate::chat::Item::Note { text, bad: false }) = log.items.get(ix) else { return };
                    let path = if let Some(number) = crate::chat::queue_join::earlier_file(text).filter(|_| this.agent_is_here()) {
                        crate::scrollsave::queues_folder(&crate::config::data_dir()).join(format!("{number}.queue.json"))
                    } else if let Some(path) = draft_owner::reveal(text) {
                        path
                    } else { return };
                    crate::links::clicked(&crate::acp::file_uri(&path), cx);
                },
            };
            return button::row(ix, words, offer, theme, view, cx);
        }
        let remote = tr_f!("{words} On that computer, see {file}", words = words, file = format!("queues/{number}.queue.json"));
        return button::plain_row(ix, &remote, "chat-note-earlier-queue", theme, view);
    }
    // The line that a spoken call leaves when it ends has a row of its own: how long it went, and `Replies`, the way to what was said in it (`call_end.rs`).
    if !bad && let Some(ended) = crate::chat::call_note::read(text) {
        return call_end::row(ix, ended, theme, view, cx);
    }
    // The note that says an instruction file changed has a row of its own: its words whole, and the button of a new Thread (`instruction.rs`).
    if !bad && crate::chat::is_instruction_note(text) {
        return instruction::row(ix, text, theme, view, cx);
    }
    // The note that says a session cannot be opened in this Thread and that a new tab opens it has the button of that tab, while the window knows which
    // session it asked for (`new_tab.rs`).
    if bad && crate::chat::is_new_tab_note(text) && view.read_with(cx, |this, _| this.refused_for(ix).is_some()).unwrap_or(false) {
        return new_tab::row(ix, text, theme, view, cx);
    }
    // The note that says macOS keeps the folder from the app has the button that opens the pane where the folder is allowed, in a Thread on this Mac (`closed_folder.rs`).
    if bad && crate::chat::closed_folder::is_kept_by_macos(text) && view.read_with(cx, |this, _| this.agent_is_here()).unwrap_or(false) {
        return closed_folder::row(ix, text, theme, view, cx);
    }
    // The refusal of a change (`mode did not change to default: ...`, the agent's own ids) is drawn in the names that the menu of the setting shows (`setting_notes::refusal_drawn`).
    let refused = bad
        .then(|| view.read_with(cx, |this, cx| this.terminal.read(cx).chat().and_then(|log| crate::chat::setting_notes::refusal_drawn(text, &log.settings))).ok().flatten())
        .flatten();
    let text = refused.as_deref().unwrap_or(text);
    // The change of a setting (`Thinking set to Default.`) is an event of the Thread, drawn as one (`event_rule`), with its short words.
    if !bad && let Some(short) = crate::chat::setting_notes::drawn(text) {
        return event_rule(ix, &short, theme, window, view);
    }
    // A compaction has a row of its own: a hairline with its numbers on it when it was done, one warm line with `Try again` when it could not be (`compaction.rs`).
    if let Some(kind) = compaction::kind_of(text, bad) {
        return compaction::row(ix, kind, theme, view, window, cx);
    }
    // The line that says the model or the effort changed, which the Thread wrote itself, has a row of its own (`model_line.rs`).
    if !bad && let Some(line) = model_line::row(ix, text, theme, view, window, cx) {
        return line;
    }
    // The note of a switch is kept in English (`Continued with Codex · Summary`) and is drawn in the language of the window (`carried::note_shown`).
    let spoken = if bad { None } else { super::carried::note_shown(text) };
    let text = spoken.as_deref().unwrap_or(text);
    // What the note said besides its line is shut, until `Details` is pressed.
    let (expanded, room, seen) = view
        .read_with(cx, |this, _| (this.is_open(&format!("note-{ix}"), false), this.note_room.get(), this.note_room.clone()))
        .unwrap_or_default();
    let look = look_at(text, window, room);
    let ink = ink_of(bad, theme);
    let words = move |at: usize, said: &str| {
        div()
            .w_full()
            .min_w_0()
            .text_size(px(THREAD_META))
            .text_color(ink)
            .line_height(relative(1.5))
            .child(prose_view_inked(("chat-note", part_id(ix, at)), SharedString::from(markdown_of(said)), theme, Some(ink), view))
    };
    let toggle = look.more.is_some().then(|| details_toggle(ix, expanded, theme, view, cx));
    // `Details` follows the words as one word follows another, and does not stand at the far edge of a wide pane: the cell of the words is as wide as
    // they are (measured as the cut measured them, with twice the slack, which the cut had for the library's own font) and may shrink, so that the
    // button is a gap after them. A note that has no button, or whose row the list has not measured yet, has a cell that takes the room, as it did.
    let width = (toggle.is_some() && room > 0.0).then(|| measured(window, &look.line) + 2.0 * SLACK);
    let cell = div().min_w_0();
    let cell = match width {
        Some(width) => cell.flex_initial().w(px(width)),
        None => cell.flex_1(),
    };
    let line = div()
        .w_full()
        .flex()
        .items_center()
        .gap(px(S2))
        .child(cell.child(named(words(0, &look.line), move || format!("chat-note-{ix}"))))
        .children(toggle.map(out_of_the_line));
    let more = look.more.as_deref().filter(|_| expanded).map(|more| named(words(1, more), move || format!("chat-note-{ix}-more")));
    // The line that ends the rows of an earlier session (`carry_summary::EARLIER_SESSION`) has a hairline across the column over its words:
    // where one session stops and the next begins. Any other note is its words alone.
    let rule = (!bad && text == tr!(super::carry_summary::EARLIER_SESSION))
        .then(|| named(design::divider(&theme, Tone::Ground).mb(px(S2)), move || format!("chat-earlier-rule-{ix}")));
    div().w_full().relative().flex().flex_col().child(width_mark(&seen, view)).children(rule).child(line).children(more).into_any_element()
}

/// The note of a change of a setting as an event of the Thread (the owner's A933b: `Thinking set to Default.` stood among the words of the Thread as a stray grey sentence): a hairline,
/// the short words (`setting_notes::drawn`, `Thinking: Default`) in the middle of the line, a hairline. The words are as wide as they measure and the hairlines share the rest
/// evenly, so the words are in the middle; they are set by the library as every note's words are, so a drag selects them, in the ink and the size of the other notes (`ink_of`: since b2898 the quiet ink,
/// the one that `Continued with omp` is in; the faintest ink it was drawn in made the two notes of one role two greys, and on the Glass the faintest is a step under the quiet one). The line
/// is `chat-note-rule-{ix}` and the words are `chat-note-{ix}`.
fn event_rule(ix: usize, short: &str, theme: Theme, window: &Window, view: &WeakEntity<ChatView>) -> AnyElement {
    let hairline = || div().flex_1().min_w_0().child(design::divider(&theme, Tone::Ground));
    let ink = ink_of(false, theme);
    let words = div()
        .flex_initial()
        .min_w_0()
        .w(px(measured(window, short) + 2.0 * SLACK))
        .text_size(px(THREAD_META))
        .text_color(ink)
        .line_height(relative(1.5))
        .child(prose_view_inked(("chat-note", part_id(ix, 0)), SharedString::from(markdown_of(short)), theme, Some(ink), view));
    let line = div().w_full().flex().items_center().gap(px(S2)).child(hairline()).child(named(words, move || format!("chat-note-{ix}"))).child(hairline());
    named(line, move || format!("chat-note-rule-{ix}")).into_any_element()
}

/// What a note shows in a pane whose line is `room` points wide, the words measured in the window's own font (b474: a test reads what the line
/// of a note says at a width, which is what `row` draws). Until the list has said how wide it is (`room` is 0), a line is as long as one of a
/// pane of 360 points. `Details` is as wide as its word (and the room at its two sides), and the gap before it.
pub(super) fn look_at(text: &str, window: &Window, room: f32) -> Look {
    if room <= 0.0 {
        return look_of(text);
    }
    let button = (measured(window, tr!(DETAILS)) + S1 + crate::chat_states::DETAILS_CHEVRON + 2.0 * S1).max(PILL) + S2;
    look_in(text, &|line, details| measured(window, line) + SLACK <= room - if details { button } else { 0.0 })
}

/// The colour of a note's words: the quiet ink of the theme, and red only for a failure.
fn ink_of(bad: bool, theme: Theme) -> gpui_kit::Hsla {
    if bad { red(theme) } else { dim(theme) }
}

/// How wide some words are in a line of a note: set in the window's own font, in `THREAD_META` size.
fn measured(window: &Window, words: &str) -> f32 {
    let run = window.text_style().to_run(words.len());
    f32::from(window.text_system().shape_line(SharedString::from(words.to_string()), px(THREAD_META), &[run], None).width)
}

/// A mark at the corner of a note's row, with nothing to see, that says how wide the row is, so that the next frame cuts its line to that.
/// A list that was made wider or narrower asks for the frame at once.
fn width_mark(seen: &std::rc::Rc<std::cell::Cell<f32>>, view: &WeakEntity<ChatView>) -> AnyElement {
    let (seen, view) = (seen.clone(), view.clone());
    gpui_kit::canvas(
        move |bounds, _, cx| {
            let wide = f32::from(bounds.size.width);
            if (seen.get() - wide).abs() >= 1.0 {
                seen.set(wide);
                let view = view.clone();
                cx.defer(move |cx| {
                    view.update(cx, |_, cx| cx.notify()).ok();
                });
            }
        },
        |_, _, _, _| {},
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
    .into_any_element()
}

/// The button stands out of the line that it ends, as the box of a row of work stands out of its words: it is as high as the other small buttons of a
/// row and the line is not made higher by it, so that a note is as high with `Details` as without (in a narrow pane, where the line is cut and the button
/// comes, the note was 5.5 points taller, the rows under it that much lower, and its words 2.5 under the top of its row). It hangs from the top of the
/// line by a whole number of points (`LIFT`) and is not centred on it: the line is 19.5 high (the small print is 13 on a line of 1.5; it was 18.75 for 12.5) and the
/// button 24, so centring puts both its edges on a fraction of a point (2.25 above the line; 2.625 for the line of 18.75, which was a half point), and a box that the
/// window snaps to the pixel grid from the corner of its own row (the list lays a row out as a root of its own) is moved toward that corner at each fraction.
/// Below the first row of the Thread both edges are inside the row and move the same way, and above it the top edge, a fraction above the corner, moved down
/// and the bottom edge up: the button was 23 high (23.5 where the screen is 2 to the point), and `thread_calm_gui` said so.
pub(super) fn out_of_the_line(button: AnyElement) -> Div {
    div().flex_none().h(px(0.0)).self_start().flex().items_start().child(button)
}

/// How far the button stands above the top of its line, in whole points: the 2.25 that centring it on the line of 19.5 needs, down to the whole point, which leaves it a
/// quarter of a point under the middle of the words (it was 3, the 2.625 that the line of 18.75 needed, up to the next whole point, and 3/8 over the middle: the
/// small print is 13 now, `THREAD_META`, and the line is 0.75 higher).
pub(super) const LIFT: f32 = 2.0;

/// The button at the end of a note's line that opens what the note said besides, and shuts it (`chat-note-more-N`): as high as the
/// other small buttons of a row, so that a thumb finds it.
fn details_toggle(ix: usize, expanded: bool, theme: Theme, view: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
    let name = format!("chat-note-more-{ix}");
    let handle = view.read_with(cx, |this, cx| this.stop_handle(&name, cx)).unwrap_or_else(|_| cx.focus_handle());
    let view = view.clone();
    let toggle = div()
        .id(("chat-note-more", ix))
        .flex_none()
        .h(px(PILL))
        .min_w(px(PILL))
        .mt(px(-LIFT))
        .px(px(S1))
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .shaped(Form::Chip)
        .text_size(px(THREAD_META))
        .text_color(dim(theme))
        .lit_shaped(&theme, Lit::Link)
        .child(crate::chat_states::details_trigger(expanded, theme.text_faint))
        .on_click(move |_: &ClickEvent, _, cx| {
            view.update(cx, |this, cx| this.toggle(&format!("note-{ix}"), ix, cx)).ok();
        });
    let shown = name.clone();
    named(crate::controls::key_stop(toggle, &handle, name, &theme), move || shown.clone()).into_any_element()
}

mod button;
mod call_end;
mod closed_folder;
mod failure;
mod instruction;
mod new_tab;
mod report;
pub(super) mod compaction;
mod model_line;

pub(super) use compaction::wears_a_time;
pub(super) use new_tab::{ON_ITS_WAY, Refusal};
pub(super) use failure::{row as failure_row, words_of as failure_words};
pub(super) use report::row as report_row;

#[cfg(test)]
mod hostile_tests;
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_without_a_mark_are_the_words_and_a_pair_of_backticks_is_the_words_between_them() {
        let plain = "This folder has more than 50000 files, which is too many for undo to keep.";
        assert_eq!(markdown_of(plain), plain);
        let said = "Open the thread in a folder that exists. Run `git init` in it to turn it on.";
        assert_eq!(markdown_of(said), "Open the thread in a folder that exists. Run git init in it to turn it on.");
    }

    #[test]
    fn a_mark_that_was_not_meant_as_one_is_said_as_what_it_was_written() {
        assert_eq!(markdown_of("a_b *c* [d] <e> & ~f~ #g | h"), r"a\_b \*c\* \[d\] \<e\> & \~f\~ \#g \| h");
        // A backtick with no partner is a backtick, and so is an empty pair.
        assert_eq!(markdown_of("it's a ` alone"), "it's a \\` alone");
        assert_eq!(markdown_of("two `` together"), "two \\`\\` together");
        // What looks like the start of a list is not one.
        assert_eq!(markdown_of("- not a list"), "\\- not a list");
        assert_eq!(markdown_of("+ not a list"), "\\+ not a list");
        assert_eq!(markdown_of("1. not a list"), "1\\. not a list");
        assert_eq!(markdown_of("2) not a list"), "2\\) not a list");
        assert_eq!(markdown_of("10 files changed"), "10 files changed");
    }

    #[test]
    fn a_line_that_was_ended_by_hand_is_ended_there_and_the_room_before_a_line_is_dropped() {
        assert_eq!(markdown_of("one\ntwo"), "one\\\ntwo");
        assert_eq!(markdown_of("one\n    four spaces are not code"), "one\\\nfour spaces are not code");
    }

    #[test]
    fn a_path_is_plain_words_and_an_address_is_a_link_and_the_full_stop_after_it_is_not_part_of_it() {
        assert_eq!(markdown_of("Saved /Users/me/a_b.png."), "Saved /Users/me/a\\_b.png.");
        assert_eq!(markdown_of("Saved ~/notes/x_y.txt, then ./z"), "Saved \\~/notes/x\\_y.txt, then ./z");
        assert_eq!(markdown_of("Try /compact now"), "Try /compact now");
        assert_eq!(markdown_of("See https://example.dev/a_b."), "See <https://example.dev/a_b>.");
        assert_eq!(markdown_of("and/or a / b"), "and/or a / b");
        assert_eq!(markdown_of("Saved `/x/y_z`"), "Saved /x/y\\_z");
    }

    fn look(line: &str, more: Option<&str>) -> Look {
        Look { line: line.into(), more: more.map(str::to_string) }
    }

    #[test]
    fn a_note_of_one_short_line_is_that_line_and_has_nothing_behind_details() {
        assert_eq!(look_of("Handed off to Codex"), look("Handed off to Codex", None));
        assert_eq!(look_of("  compacted: 120k -> 20k \n"), look("compacted: 120k -> 20k", None));
        assert_eq!(look_of(""), look("", None));
        // Exactly a line is a line.
        let full = "x".repeat(ONE_LINE);
        assert_eq!(look_of(&full), look(&full, None));
    }

    #[test]
    fn what_a_note_says_after_its_first_line_is_behind_details_and_none_of_it_is_lost() {
        let said = "This turn cannot be undone\nThe folder is too big.\n\nTo keep more, raise a key.";
        assert_eq!(look_of(said), look("This turn cannot be undone", Some("The folder is too big.\nTo keep more, raise a key.")));
    }

    #[test]
    fn a_first_line_that_is_longer_than_a_line_is_cut_at_its_first_sentence_or_at_a_word_and_all_of_it_is_behind_details() {
        // A long first line of two sentences: the first, when it fits, and the rest.
        let restart = "Went back to before this message. The agent was started again and told what was said before it";
        assert_eq!(look_of(restart), look("Went back to before this message.", Some("The agent was started again and told what was said before it")));
        // One long sentence is cut at a word, with the mark that there is more, and says all of itself behind `Details`.
        let long = "codex finished: the build of the whole workspace in release mode and every test of it";
        let seen = look_of(long);
        assert!(seen.line.ends_with('\u{2026}') && seen.line.chars().count() <= ONE_LINE + 1, "{seen:?}");
        assert!(long.starts_with(seen.line.trim_end_matches('\u{2026}')), "a cut is a beginning: {seen:?}");
        assert!(!seen.line.trim_end_matches('\u{2026}').ends_with(' '), "{seen:?}");
        assert_eq!(seen.more.as_deref(), Some(long));
        // A word with no space in it is cut where the line ends.
        let word = "x".repeat(ONE_LINE + 10);
        assert_eq!(look_of(&word).line.chars().count(), ONE_LINE + 1);
    }

    /// The room that `Details` takes in the font of `six_a_letter`.
    const BUTTON: f32 = 56.0;

    /// What a pane of `room` points says of a font in which every letter is 6 points wide: some words stand on its line, less the room
    /// that `Details` takes when it is at the end of the line.
    fn six_a_letter(room: f32) -> impl Fn(&str, bool) -> bool {
        move |words, details| 6.0 * words.chars().count() as f32 <= room - if details { BUTTON } else { 0.0 }
    }

    #[test]
    fn a_note_is_in_the_quiet_ink_of_the_theme_and_only_a_failure_is_red() {
        for appearance in [crate::theme::Appearance::Dark, crate::theme::Appearance::Light] {
            let theme = Theme::new(appearance);
            assert_eq!(ink_of(false, theme), dim(theme), "a note that tells what happened is quiet");
            assert_eq!(ink_of(true, theme), red(theme), "and one of a failure is red");
            assert_ne!(ink_of(false, theme), theme.text, "and is not the ink of the answer");
            assert_ne!(ink_of(false, theme), ink_of(true, theme));
        }
    }

    /// One role, one ink (b2898, the owner's A1023): the note of a change of a setting (`Thinking: Xhigh`, in the middle of a hairline) is drawn in the very ink of every other note (`Continued with omp`), which is the
    /// quiet one; it was the faintest, and the two notes of one kind stood in two greys. A window test cannot read the colour of a word (GPUI keeps it), so the body of `event_rule` is read.
    #[test]
    fn the_note_of_a_change_of_a_setting_is_in_the_ink_of_every_other_note() {
        let source = include_str!("notes.rs");
        let from = source.find("fn event_rule(").expect("the note of a change of a setting");
        let body = &source[from..from + source[from..].find("\n}\n").expect("the end of it")];
        assert!(body.contains("ink_of(false, theme)"), "the note of a change of a setting takes the ink of the notes:\n{body}");
        assert!(!body.contains("text_faint"), "and not the faintest, which is the ink of what is only there:\n{body}");
    }

    #[test]
    fn a_note_stands_whole_in_a_pane_that_is_wide_enough_and_is_cut_behind_details_in_a_narrower_one() {
        let said = "reviewer needs you: Run the tests before I merge?";
        assert_eq!(look_in(said, &six_a_letter(600.0)), look(said, None), "a wide pane has the whole line and no `Details`");
        let narrow = look_in(said, &six_a_letter(290.0));
        assert!(narrow.line.ends_with('\u{2026}') && said.starts_with(narrow.line.trim_end_matches('\u{2026}')), "a cut is a beginning: {narrow:?}");
        assert!(6.0 * narrow.line.chars().count() as f32 <= 290.0 - BUTTON, "and the line leaves the room of `Details`: {narrow:?}");
        assert_eq!(narrow.more.as_deref(), Some(said), "and none of the words is lost");
        // The cut goes where the words end: a pane that is a little wider shows more of them, never less.
        let wider = look_in(said, &six_a_letter(330.0));
        assert!(wider.line.chars().count() >= narrow.line.chars().count(), "{wider:?} {narrow:?}");
    }

    #[test]
    fn details_takes_room_from_the_line_only_when_something_is_behind_it() {
        let line = "x".repeat(40);
        // 240 points stand on a line of 250 points: alone, the line is whole.
        assert_eq!(look_in(&line, &six_a_letter(250.0)), look(&line, None));
        // With a second line, `Details` stands at the end of the first and the line has the room of the button less.
        let seen = look_in(&format!("{line}\nsecond"), &six_a_letter(250.0));
        assert!(seen.line.ends_with('\u{2026}') && seen.line.chars().count() < 40, "{seen:?}");
        assert_eq!(seen.more.as_deref(), Some(format!("{line}\nsecond").as_str()));
        // And a first line that fits with `Details` is whole, with the second one behind it.
        assert_eq!(look_in(&format!("short\n{line}"), &six_a_letter(250.0)), look("short", Some(&line)));
    }

    #[test]
    fn a_pane_where_nothing_stands_still_says_a_note_is_there() {
        let seen = look_in("some words", &six_a_letter(10.0));
        assert_eq!(seen, look("\u{2026}", Some("some words")));
    }

    #[test]
    fn the_marks_of_a_note_are_taken_out_of_its_line_and_out_of_what_is_behind_details() {
        let seen = look_of("Run `git init` here\nthen `git add .` and /tmp/a_b");
        assert_eq!(seen, look("Run git init here", Some("then git add . and /tmp/a_b")));
        assert!(!look_of("`a` `b`").line.contains('`'));
    }
}
