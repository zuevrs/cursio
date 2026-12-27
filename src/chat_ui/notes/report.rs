//! The row of a helper's report (`Item::Report`): what an agent that this Thread started says when it stops for the person, is done or has
//! failed. It is the note it used to be (`manager::wake_note`: `builder is done: “Settings page written”`), in the same small words, with three
//! things more: the helper's own mark at the front, its name as a button that opens its pane (`ChatEvent::FamilyOpen`, the door that the roster's
//! `Open` is), and a chevron that unfolds the whole of what it said where the line holds only the first of it. A helper whose pane is gone has its
//! name as words: nothing is offered that cannot be done. The words are set as every note's are (a drag selects them and they are copied with the
//! rest), and a failure is red as a note of failure is.

use super::*;
use crate::agent_row;
use crate::wire::AgentState;
use crate::design::{Form, Lit, Shaped};

/// The room between the name and the words after it: the width of the space that stood there as one string.
const SPACE: f32 = 4.0;

/// The name, the mark and the chevron of a row are known to a script as `chat-report-name-N`, `chat-report-mark-N` and `chat-report-more-N`, and its
/// words as `chat-report-N` (the whole of them while the row is open).
fn key(ix: usize) -> String {
    format!("report-{ix}")
}

/// The words after the name, without the space that the sentence has there: what `manager::wake_note` says after the name of a helper that
/// said `said`, with all of what it said and in the lines it said it (`manager::report_after_name`): the note is one line that is cut at a word,
/// and what the chevron unfolds is the whole. A report of an agent at work says nothing (it is never told).
pub(super) fn tail_of(state: AgentState, said: &str) -> String {
    crate::manager::report_after_name(state, Some(said)).map(|tail| tail.trim_start().to_string()).unwrap_or_default()
}

/// What a report shows in the room `line_room` leaves for its words after the name (measured by `fits` in the same way a note's line is): its
/// line, and whether it said more than that line, which the chevron opens. Where the list has not said how wide it is yet (`room` 0), a line is as
/// long as a note's of a pane of 360 points less the name.
pub(super) fn look_of_report(name: &str, state: AgentState, said: &str, fits: Option<Fits>) -> Look {
    let tail = tail_of(state, said);
    match fits {
        Some(fits) => look_in(&tail, fits),
        None => {
            let room = ONE_LINE.saturating_sub(name.chars().count() + 1).max(ONE_LINE / 2);
            look_in(&tail, &|line, _| line.chars().count() <= room + usize::from(line.ends_with('\u{2026}')))
        }
    }
}

/// The row of the report of helper `pane`, which is `name`, as it stands (`state`) and what it said. `ix` is the row's place in the list.
#[allow(clippy::too_many_arguments)]
pub(in crate::chat_ui) fn row(ix: usize, pane: u32, name: &str, state: AgentState, said: &str, theme: Theme, view: &WeakEntity<ChatView>, window: &Window, cx: &App) -> AnyElement {
    let bad = state == AgentState::Error;
    let ink = ink_of(bad, theme);
    // The helper, while this Thread still has its pane among the ones it started (the roster over the field says so): its name opens the pane and its
    // mark is the one the roster draws. A report that is read after the pane went (a window that comes later, a pane that was closed) has neither.
    let kin = view.read_with(cx, |this, cx| this.family_member(pane, cx)).ok().flatten();
    let (open, room, seen) = view.read_with(cx, |this, _| (this.is_open(&key(ix), false), this.note_room.get(), this.note_room.clone())).unwrap_or_default();
    let name_room = measured(window, name);
    let tail_room = (room - agent_row::MARK - S2 - name_room - SPACE).max(60.0);
    // The chevron stands at the end of the line where something is behind it: it takes its room from the words.
    let chevron_room = PILL + S2;
    let fits = |line: &str, more: bool| measured(window, line) + SLACK <= tail_room - if more { chevron_room } else { 0.0 };
    let look = look_of_report(name, state, said, (room > 0.0).then_some(&fits as Fits));
    let folds = look.more.is_some();
    // Open, the words are all of what the helper said, in the room right of the name; shut, the first of them. Each is a view of its own: the library
    // reads words that begin with the words it had as more of them coming in, and sets the added ones a moment later, so one view for both would draw
    // the press in two frames.
    let all = open && folds;
    let shown = if all { tail_of(state, said) } else { look.line.clone() };
    let words = div()
        .flex_1()
        .min_w_0()
        .text_size(px(THREAD_META))
        .text_color(ink)
        .line_height(relative(1.5))
        .child(prose_view_inked(("chat-note", part_id(ix, usize::from(all))), SharedString::from(markdown_of(&shown)), theme, Some(ink), view));
    let line = div()
        .w_full()
        .flex()
        .items_start()
        .child(name_button(ix, pane, name, bad, kin.is_some(), theme, view, cx))
        .child(named(words, move || format!("chat-report-{ix}")));
    let chevron = folds.then(|| fold_button(ix, open, theme, view, cx));
    if !folds {
        forget_named(&format!("chat-report-more-{ix}"));
    }
    // What the window made of the task that the helper did stands under the words: the files, the checks that were seen to end and where the result no longer stands (`evidence.rs`).
    let evidence = view.read_with(cx, |this, cx| this.evidence_block(ix, pane, said, state, theme, view, cx)).ok().flatten();
    let reply = view.read_with(cx, |this, cx| {
        let source = this.follow_source(ix, cx)?;
        source.report.as_ref()?;
        let probe = format!("chat-report-follow-{ix}");
        let handle = this.stop_handle(&probe, cx);
        let on = view.clone();
        let button = div()
            .id(("report-follow", ix))
            .flex_none()
            .cursor_pointer()
            .text_size(px(THREAD_META))
            .text_color(ink)
            .hover(move |style| style.text_color(theme.text))
            .child(tr!("Follow up"))
            .on_click(move |_: &ClickEvent, _, cx| {
                on.update(cx, |_, cx| cx.emit(ChatEvent::FollowItem(source.clone()))).ok();
            });
        let name = probe.clone();
        Some(named(crate::controls::key_stop(button, &handle, probe, &theme), move || name.clone()))
    }).ok().flatten();
    if reply.is_none() {
        forget_named(&format!("chat-report-follow-{ix}"));
    }
    div()
        .w_full()
        .relative()
        .flex()
        .items_start()
        .gap(px(S2))
        .child(width_mark(&seen, view))
        .child(named(mark_of(name, kin.as_ref().and_then(|kin| kin.mark.clone()), theme), move || format!("chat-report-mark-{ix}")))
        .child(div().flex_1().min_w_0().flex().flex_col().child(line).children(evidence))
        .children(reply)
        .children(chevron)
        .into_any_element()
}

/// The helper's mark: the tile its pane has in its tab where the roster still has the pane, else the one its name gives (the agent's mark where
/// the name says which agent it is, its initials in a colour of their own where not), as the head over a helper's Thread draws it.
fn mark_of(name: &str, mark: Option<(widgets::Tint, widgets::Face)>, theme: Theme) -> Div {
    let tile = match mark {
        Some((tint, face)) => widgets::disc(agent_row::MARK, tint, face, None, theme),
        None => widgets::disc(agent_row::MARK, crate::mark::auto_rgb(name), rows::face_of(name), None, theme),
    };
    // The tile is 16 points in a line of 18.75: a point and a half under the top puts it in the middle of the first line.
    div().flex_none().mt(px(1.5)).child(tile)
}

/// The name of the helper at the front of the words: a button that opens its pane where it is still there (underlined, as the one thing in the
/// words that is pressed), and the same words with no press where it is not.
#[allow(clippy::too_many_arguments)]
fn name_button(ix: usize, pane: u32, name: &str, bad: bool, there: bool, theme: Theme, view: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
    let ink = ink_of(bad, theme);
    let label = SharedString::from(name.to_string());
    let words = div()
        .id(("chat-report-name", ix))
        .flex_none()
        .mr(px(SPACE))
        .text_size(px(THREAD_META))
        .font_weight(crate::theme::medium())
        .line_height(relative(1.5))
        .text_color(ink)
        .child(label);
    if !there {
        forget_named(&format!("chat-report-name-{ix}"));
        return words.into_any_element();
    }
    let probe = format!("chat-report-name-{ix}");
    let handle = view.read_with(cx, |this, cx| this.stop_handle(&probe, cx)).unwrap_or_else(|_| cx.focus_handle());
    let asked = view.clone();
    let lit = if bad { theme.danger } else { theme.text };
    let button = words
        .cursor_pointer()
        .underline()
        .shaped(Form::Chip)
        .hover(move |style| style.text_color(lit))
        .tooltip(widgets::tip_of(tr_f!("Open {name}", name = name), None, theme))
        .on_click(move |_: &ClickEvent, _, cx| {
            asked.update(cx, |_, cx| cx.emit(ChatEvent::FamilyOpen(pane))).ok();
        });
    let shown = probe.clone();
    named(crate::controls::key_stop(button, &handle, probe, &theme), move || shown.clone()).into_any_element()
}

/// The chevron at the end of the row, which opens the whole of what the helper said and shuts it again: as high as the other small buttons
/// of a row, so that a thumb finds it.
fn fold_button(ix: usize, open: bool, theme: Theme, view: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
    let name = format!("chat-report-more-{ix}");
    let handle = view.read_with(cx, |this, cx| this.stop_handle(&name, cx)).unwrap_or_else(|_| cx.focus_handle());
    let toggled = view.clone();
    let toggle = div()
        .id(("chat-report-more", ix))
        .flex_none()
        .size(px(PILL))
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .lit(&theme, Lit::IconButton)
        .child(rich::chevron(open, None, ("chat-report-chevron", ix), theme))
        .tooltip(widgets::tip_of(if open { tr!("Show less") } else { tr!("Show all of it") }.to_string(), None, theme))
        .on_click(move |_: &ClickEvent, _, cx| {
            toggled.update(cx, |this, cx| this.toggle(&key(ix), ix, cx)).ok();
        });
    let shown = name.clone();
    named(crate::controls::key_stop(toggle, &handle, name, &theme), move || shown.clone()).into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_row_reads_the_words_that_the_note_read() {
        // What stands after the name is what `wake_note` put after it: the one sentence, said in one place (`manager::sentence_after_name`).
        for (state, said) in [
            (AgentState::Done, "Settings page written"),
            (AgentState::Done, ""),
            (AgentState::Waiting, "Run the tests before I merge?"),
            (AgentState::Waiting, ""),
            (AgentState::Error, "Build failed: missing semicolon in settings.rs"),
            (AgentState::Error, ""),
        ] {
            let note = crate::manager::wake_note("builder", state, Some(said)).expect("a report of an agent that stopped");
            assert_eq!(format!("builder {}", tail_of(state, said)), note, "{state:?} {said:?}");
        }
        assert_eq!(tail_of(AgentState::Working, "anything"), "", "an agent at work has nothing to report");
    }

    #[test]
    fn what_the_chevron_unfolds_is_all_that_the_helper_said_in_the_lines_it_said_it() {
        // The note is one line that is cut at a word (`manager::WAKE_SAID_MOST`); the row has the whole of the words, for its chevron opens all of them.
        let said = format!("First of the lines\nSecond of the lines\n{}", "word ".repeat(100).trim());
        assert!(said.chars().count() > 240, "more than a note carries");
        for state in [AgentState::Done, AgentState::Waiting, AgentState::Error] {
            let note = crate::manager::wake_note("builder", state, Some(&said)).expect("a note");
            let tail = tail_of(state, &said);
            assert!(tail.contains("First of the lines\nSecond of the lines\nword word"), "its lines are kept: {tail:?}");
            assert!(tail.trim_end_matches('\u{201d}').ends_with("word word"), "nothing of the end is cut: {tail:?}");
            assert_eq!(tail.matches("word").count(), 100, "{state:?}: all hundred words are in it");
            assert!(!note.contains('\n') && note.chars().count() < tail.chars().count(), "the note is the one line, and cut: {note:?}");
        }
    }

    #[test]
    fn a_short_report_is_its_line_and_has_nothing_to_unfold() {
        // Where the list has not said its width, a line is as long as a note's of a pane of 360 points less the name: this one is under it.
        let look = look_of_report("builder", AgentState::Done, "Settings done", None);
        assert_eq!(look, Look { line: "is done: \u{201c}Settings done\u{201d}".into(), more: None });
        // Where it has, what the pane measures decides, and a line that fits there is whole.
        let wide = |_: &str, _: bool| true;
        let look = look_of_report("builder", AgentState::Done, "Settings page written and its tests pass", Some(&wide as Fits));
        assert_eq!(look, Look { line: "is done: \u{201c}Settings page written and its tests pass\u{201d}".into(), more: None });
        let look = look_of_report("reviewer", AgentState::Waiting, "", None);
        assert_eq!(look, Look { line: "needs you".into(), more: None });
    }

    #[test]
    fn a_report_of_more_than_a_line_shows_its_first_words_and_keeps_the_rest_for_the_chevron() {
        // Three hundred letters in one line are cut at a word, and all of them are behind the chevron.
        let long = "word ".repeat(60);
        let look = look_of_report("builder", AgentState::Done, long.trim(), None);
        // Mended in r235 to the new fact: a cut that leaves a quotation open closes it after the mark of the cut (`notes::closing`), so the line ends in `…”`.
        assert!(look.line.ends_with("\u{2026}\u{201d}") && look.line.chars().count() <= ONE_LINE + 2, "the line is one line of a note: {look:?}");
        assert!(look.more.is_some_and(|more| more.contains("word word word")), "what the line leaves out is not lost");
        // Mended in r239 to the new fact: the row keeps the lines that the helper said (`manager::report_after_name`), so the first line stands whole where it fits and the lines after it are behind the chevron.
        let look = look_of_report("fixer", AgentState::Error, "Build failed\nmissing semicolon in settings.rs\nthird line", None);
        assert_eq!(look.line, "failed: Build failed");
        assert_eq!(look.more.as_deref(), Some("missing semicolon in settings.rs\nthird line"));
    }

    #[test]
    fn a_name_with_marks_of_markdown_is_drawn_and_searched_as_it_was_written() {
        // The name is a button and its words are not read as Markdown; a report whose helper is called `a_b *c*` says it as it is.
        assert_eq!(markdown_of("is done: \u{201c}x_y\u{201d}"), "is done: \u{201c}x\\_y\u{201d}");
        let look = look_of_report("a_b *c*", AgentState::Done, "ok", None);
        assert_eq!(look.line, "is done: \u{201c}ok\u{201d}");
    }
}
