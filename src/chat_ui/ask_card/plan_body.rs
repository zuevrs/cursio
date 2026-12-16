//! The plan of an agent, in the card that asks to approve it (`t2` of `fix183_thread_plans_and_files`): set as the Thread sets an answer
//! (`prose_view_shared`, so a heading is a heading, a list a list and a fence a block) in a well of the card, and cut to its first screenful
//! until `show all` is pressed. It was the lines of the plan in the card's block of code, mono, with no heading or list and cut after six
//! lines. What the plan is does not depend on the agent: `acp::ask::plan_of` reads it from the call, whoever made the call, and this is the one
//! place that draws it.
//!
//! Whether the plan is cut is a rule of its words and of the room, not a measure of the text as it is laid out, for the reason `user_box::user_fold`
//! gives: the card is built before the library has laid the words out, and what is decided here changes what is drawn (the cut, the fade, the
//! button). It is made never to say `long` of a plan that is shown in fewer lines than the cut keeps, so a button never stands under words
//! that were not cut, and the words that a narrow pane wraps into more lines than are counted are not cut there: they are shown whole, where the
//! card's own middle scrolls (`card`), as every plan was before.
//!
//! A plan that reads as steps (`plan_steps::read`: a numbered or bulleted list, with a heading over it, notes under each step and words after it) is not
//! set as words but as numbered rows on a thin rail, with the count in the head of the card (`count`) and the notes under each step in the quiet ink. It
//! is cut at the same first screenful and has the same `show all`; anything that is not read as steps is the well it always was.
//!
//! Either way the plan can be shown as the Markdown it was written in (b3657; Cursor's plan editor has `Preview` and `Markdown` and a key between them): its lines as they are, in the mono face, in the
//! same well, cut at the same first screenful with the same `show all`. The word in the head of the card (`mode`) and Shift-Command-V with the keyboard on the card go from one to the other
//! (`Draft::plan_source`).

use super::plan_steps::{Step, Steps};
use super::*;
use crate::chat_ui::rows::{Folded, fold_whole};
use crate::design::{Form, Shaped};

/// How many lines of the Thread's prose the first screenful of a plan is, as they are drawn (24 points each): twelve, a screen of a small window
/// and not so many that the card's own buttons are a scroll away.
pub(super) const FOLD_LINES: f32 = 12.0;

/// The least the first screenful is, in points: a short window gives the card less room than twelve lines (`fold_height`), and the plan is still
/// readable in five.
const FOLD_LEAST: f32 = 120.0;

/// How tall the shortest line of a plan is when it is drawn, in points: a line of prose is 24, a line of a fence 22 and a heading, a cell of a
/// table or an item of a list more. The count of lines of `height_at_least` is made of lines that are no shorter than this.
const LINE_LEAST: f32 = 20.0;

/// How high the fade is, over the words at the cut: a line of the prose and two points, as the cut box of the user's own words (`user_box::FADE`).
const FADE: f32 = PROSE_LINE_DRAWN + 2.0;

/// How tall the first screenful of the plan is in a card that may be `cap` points tall (`cap_of`): twelve lines, and in a window that leaves the
/// card less than that, the half of what it leaves.
pub(in crate::chat_ui) fn fold_height(cap: f32) -> f32 {
    (cap * 0.5).clamp(FOLD_LEAST, FOLD_LINES * PROSE_LINE_DRAWN)
}

/// The most characters of the prose that a line of the plan holds, in a card in a window of this width (in points): the card is the column at
/// the widest (`column_cap`), with its padding and the well's on each side, and the narrowest characters of the prose font (an `i`, a `t`, a space)
/// are 0.4 of the size, so no line holds more, and the pane is never wider than the window it is in. A count that is too large is the safe way.
fn line_chars(wide: f32) -> usize {
    let room = wide.min(column_cap()) - 2.0 * anatomy::PAD - 2.0 * design::MD;
    ((room / (0.4 * PROSE)).max(1.0)) as usize + 1
}

/// How tall the plan is when it is drawn, at the least, in points: each line that has words is as many lines as its characters need at the most
/// that a line holds, and is no shorter than `LINE_LEAST`; the blank lines are nothing (the gap between two blocks is not counted).
pub(super) fn height_at_least(plan: &str, wide: f32) -> f32 {
    let chars = line_chars(wide);
    let lines: usize = plan.lines().filter(|line| !line.trim().is_empty()).map(|line| line.trim().chars().count().div_ceil(chars).max(1)).sum();
    lines as f32 * LINE_LEAST
}

/// Whether the plan is too tall to be shown whole: it is cut at `fold` and has a button to show all of it.
pub(super) fn is_long(plan: &str, wide: f32, fold: f32) -> bool {
    height_at_least(plan, wide) > fold
}

/// Whether the agent said the plan in its own words before it asked about it, so that the Thread already has it as an answer and the card
/// need not set it again: a message of the turn before the ask is the plan, or ends with it (the calls, the thoughts and the words that the agent said after it
/// are passed over, and a message of the person ends the search). Codex says its plan as a message and then asks `Implement this plan?`, and Antigravity says the
/// plan that it saved as a file and then, in words of its own, that it can be approved; a card that set it again would show sixty lines twice.
pub(in crate::chat_ui) fn said_above(items: &[Item], ix: usize, plan: &str) -> bool {
    let plan = plan.trim();
    if plan.is_empty() {
        return false;
    }
    for item in items[..ix.min(items.len())].iter().rev() {
        match item {
            Item::Tool(_) | Item::Thought(_) | Item::Plan(_) => continue,
            Item::Said(said) => {
                let said = said.trim();
                if said == plan || said.ends_with(plan) {
                    return true;
                }
            }
            _ => return false,
        }
    }
    false
}

/// `show all` under a plan that is cut, and `show less` under one that is whole: `chat-ask-N-plan-all`, as the block of code has its `-all`.
fn show_all(id: u64, look: &Look<'_>, whole: bool) -> AnyElement {
    let (theme, on) = (look.theme, look.on.clone());
    named(
        div()
            .id(("ask-plan-more", id as usize))
            .w_full()
            .cursor_pointer()
            .px(px(design::SM))
            .text_size(px(THREAD_META))
            .text_color(dim(theme))
            .child(if whole { tr!("show less") } else { tr!("show all") })
            .on_click(move |_: &ClickEvent, window, cx| on(Act::WholePlan(!whole), window, cx)),
        move || format!("chat-ask-{id}-plan-all"),
    )
    .into_any_element()
}

/// The plan of the card, cut at the fold where it is long, with the button that shows all of it: `block` of `chat-ask-N-plan`. Steps where the plan reads as
/// steps (`steps`, which the card read once for its head), the well of words where it does not.
pub(super) fn block(spec: &Spec, draft: &Draft, look: &Look<'_>, plan: &str, steps: Option<&Steps>) -> AnyElement {
    if draft.plan_source {
        return well_block(spec, draft, look, plan, true);
    }
    match steps {
        Some(steps) => steps_block(spec, draft, look, steps),
        None => well_block(spec, draft, look, plan, false),
    }
}

/// What lets the words that run on past the cut go (b3411): a fade into `ground` over the last line that shows, as clear as `strength` says (all of it where the words are cut, less as the fold opens).
fn fade(ground: gpui_kit::Hsla, strength: f32) -> Div {
    div()
        .absolute()
        .left_0()
        .right_0()
        .bottom_0()
        .h(px(FADE))
        .bg(gpui_kit::linear_gradient(180.0, gpui_kit::linear_color_stop(design::fade(ground, 0.0), 0.0), gpui_kit::linear_color_stop(ground, 1.0)))
        .when(strength < 1.0, |this| this.opacity(strength))
}

/// The words, or the rows, of a plan that is long, in the box that holds them (`held`), in the state that the fold is in (b3411): cut at the height that `cut` is where it is shut, whole where it is open, and on its
/// way between the two, over `Tempo::OPEN`, while it moves (`Look::plan_moving`, which is none where motion is not wanted: the fold is at its end at once). A plan that is not long has no fold, and is whole.
fn fold_view(look: &Look<'_>, id: u64, long: bool, whole: bool, cut: f32, body: AnyElement, held: impl Fn(AnyElement, Folded) -> AnyElement + 'static) -> AnyElement {
    match look.plan_moving.filter(|_| long) {
        Some(moving) => fold_whole(body, ("ask-plan-fold", id as usize), moving, cut, held),
        None => held(body, if long && !whole { Folded::Shut } else { Folded::Whole }),
    }
}

/// The plan as words, in its well; as the lines it was written in, in the same well, where `source` is true (b3657).
fn well_block(spec: &Spec, draft: &Draft, look: &Look<'_>, plan: &str, source: bool) -> AnyElement {
    let theme = look.theme;
    let id = spec.id;
    let fold = fold_height(look.cap);
    let long = is_long(plan, look.wide, fold);
    let whole = draft.whole_plan;
    let well = design::fill(&theme, Tone::Sunken);
    // The box that holds the words is the same box cut, whole or on its way between. The words that run on past the cut are not cut off at its edge but let go of: they fade into the well.
    let held = move |inside: AnyElement, at: Folded| -> AnyElement {
        let frame = div()
            .id(("ask-plan-words", id as usize))
            .relative()
            .w_full()
            .py(px(design::SM))
            .px(px(design::MD))
            .shaped(Form::Control)
            .overflow_hidden()
            .tone(&theme, Tone::Sunken)
            .text_size(px(PROSE))
            .line_height(relative(PROSE_LINE))
            .text_color(theme.text)
            .child(inside);
        let framed = match at {
            Folded::Whole => frame,
            Folded::Shut => frame.max_h(px(fold)).child(fade(well, 1.0)),
            Folded::Between(way) => frame.child(fade(well, 1.0 - way)),
        };
        framed.into_any_element()
    };
    let prose = if source {
        // Where the plan is cut and not on its way to whole, only the lines that can show in its first screenful are made: a card is made again for each frame.
        let cut = long && !whole && look.plan_moving.is_none();
        source_lines(plan, look, id, if cut { lines_that_show(fold) } else { usize::MAX })
    } else {
        div().w_full().child(prose_view_shared(("ask-plan", id as usize), SharedString::from(plan.to_string()), theme, &look.door)).into_any_element()
    };
    // The box has the room of the well over and under the words, so the words are cut where the box is.
    let words = fold_view(look, id, long, whole, fold - 2.0 * design::SM, prose, held);
    let block = div().w_full().flex().flex_col().gap(px(design::XS)).child(words).when(long, |this| this.child(show_all(id, look, whole)));
    named(block, move || format!("chat-ask-{id}-plan")).into_any_element()
}

/// How many lines of the source can show in a first screenful of `fold` points, and one more for the half line at the cut: no line is drawn shorter than `LINE_LEAST`.
fn lines_that_show(fold: f32) -> usize {
    (fold / LINE_LEAST).ceil() as usize + 1
}

/// The plan as the lines it was written in (b3657), one under the other in the mono face, with the marks of its headings, lists and fences as they are: what Cursor's `Markdown` mode shows. No line is drawn
/// shorter than `LINE_LEAST`, which is what `height_at_least` counts them by, so the first screenful never has a button under lines that fit in it; a blank line is a line, as it is in the file, and a
/// line that is wider than the card goes on in the next. `chat-ask-plan-source-N` (a name that is no part of the family `chat-ask-N-*` that the layout lint holds apart). Only the first `most` lines are made.
fn source_lines(plan: &str, look: &Look<'_>, id: u64, most: usize) -> AnyElement {
    let theme = look.theme;
    let size = code_text_size();
    let line = (size * 1.45).max(LINE_LEAST);
    let lines = plan.lines().take(most).map(|text| div().w_full().min_h(px(line)).child(SharedString::from(text.replace('\t', "    "))));
    named(
        div().w_full().flex().flex_col().font_family(look.mono.clone()).text_size(px(size)).line_height(px(line)).text_color(theme.text).children(lines),
        move || format!("chat-ask-plan-source-{id}"),
    )
    .into_any_element()
}

/// The key that does the same as the word of the head from the keyboard, in the words of the system: Shift, Command and V on a Mac, Control, Shift and V on a PC (`ChatView::ask_key`).
pub(crate) fn source_key() -> &'static str {
    crate::keymap::live::chord_or("\u{21e7}\u{2318}V", "ctrl-shift-v")
}

/// The word in the head of the card that goes from the plan as it is set to the Markdown it was written in, and back (b3657): `Markdown` while the plan is set and `Preview` while the lines are the source,
/// the two modes of Cursor's plan editor. A quiet word beside the count, a button with the key in its tip. `chat-ask-plan-mode-N` (a name that is no part of the family `chat-ask-N-*`).
pub(super) fn mode(id: u64, theme: Theme, source: bool, on: On) -> AnyElement {
    let (word, tip) = if source { (tr!("Preview"), tr!("Show the formatted plan")) } else { (tr!("Markdown"), tr!("Show the plan as it was written")) };
    let button = div()
        .id(("ask-plan-mode", id as usize))
        .flex_none()
        .h(px(anatomy::HEAD_LINE))
        .px(px(design::XS))
        .flex()
        .items_center()
        .shaped(Form::Chip)
        .cursor_pointer()
        .map(|button| controls::fade_fill(button, controls::hover_fill(&theme)))
        .text_size(px(THREAD_META))
        .text_color(dim(theme))
        .tooltip(widgets::tip(tip, None, Some(source_key().to_string()), theme))
        .child(SharedString::from(word))
        .on_click(move |_: &ClickEvent, window, cx| on(Act::PlanSource(!source), window, cx));
    named(button, move || format!("chat-ask-plan-mode-{id}")).into_any_element()
}

// ---- the plan as steps -------------------------------------------------------------------------------------------------

/// The tile that the number of a step stands in: a key's size (`controls::CAP`), a rectangle of the family (`Form::Mark`), as the badge in the head of the card is.
const TILE: f32 = controls::CAP;

/// How far the words of a step stand from the left edge of the block: the tile and the room after it.
const GUTTER: f32 = TILE + design::SM;

/// The room under a step, where the rail runs on to the tile of the next one.
const STEP_GAP: f32 = design::MD;

/// How far the rail stands from the tile it comes from and the tile it goes to.
const RAIL_GAP: f32 = 3.0;

/// How tall the shortest line of a note is when it is drawn, in points (12.5 on a line of 1.4 is 17.5): the notes are counted in lines no shorter than this.
const NOTE_LEAST: f32 = 16.0;

/// What the count in the head of the card says: `1 step`, `3 steps`.
pub(super) fn count_words(count: usize) -> String {
    tr_n!(count, "{n} step", "{n} steps")
}

/// The count of the steps, quiet, at the right of the head of the card, on the line of its first words. `chat-ask-plan-count-N` (a name that is no part of the
/// family `chat-ask-N-*` that the layout lint holds apart: it is in the head, over the plan's own block).
pub(super) fn count(id: u64, theme: Theme, steps: usize) -> AnyElement {
    named(
        div()
            .flex_none()
            .h(px(anatomy::HEAD_LINE))
            .flex()
            .items_center()
            .text_size(px(THREAD_META))
            .text_color(dim(theme))
            .child(SharedString::from(count_words(steps))),
        move || format!("chat-ask-plan-count-{id}"),
    )
    .into_any_element()
}

/// The most characters that a line of `size` holds in a card in a window of this width, when `gutter` of its width is taken: the same count as `line_chars`, and as
/// safe, for words of another size and for rows that have a gutter.
fn steps_line_chars(wide: f32, size: f32, gutter: f32) -> usize {
    let room = wide.min(column_cap()) - 2.0 * anatomy::PAD - gutter;
    ((room / (0.4 * size)).max(1.0)) as usize + 1
}

/// How tall the steps are when they are drawn, at the least, in points: the heading, each step and each note, in as many lines as their characters need at
/// the most that a line holds, no line shorter than `LINE_LEAST` (a note's `NOTE_LEAST`), and none of the room between them. Never more than is drawn, so that
/// it never says `long` of steps that are shown in fewer lines than the cut keeps.
pub(super) fn steps_height_at_least(steps: &Steps, wide: f32) -> f32 {
    let lines = |text: &str, chars: usize| text.trim().chars().count().div_ceil(chars).max(1) as f32;
    let (words, small) = (steps_line_chars(wide, PROSE, GUTTER), steps_line_chars(wide, THREAD_META, GUTTER));
    let whole = steps_line_chars(wide, PROSE, 0.0);
    let heading = steps.title.as_deref().map_or(0.0, |title| lines(title, whole) * LINE_LEAST);
    let rows: f32 = steps.steps.iter().map(|step| lines(&step.text, words) * LINE_LEAST + step.notes.iter().map(|note| lines(note, small) * NOTE_LEAST).sum::<f32>()).sum();
    let said_after = steps_line_chars(wide, THREAD_META, 0.0);
    heading + rows + steps.after.iter().map(|note| lines(note, said_after) * NOTE_LEAST).sum::<f32>()
}

/// Whether the steps are too tall to be shown whole: they are cut at `fold` and have a button to show all of them.
pub(super) fn steps_are_long(steps: &Steps, wide: f32, fold: f32) -> bool {
    steps_height_at_least(steps, wide) > fold
}

/// What a view of one line of the plan is called to the library: the ask, the step and the line's place under it.
fn key(id: u64, step: usize, line: usize) -> usize {
    (id as usize).wrapping_mul(1_000).wrapping_add(step).wrapping_mul(1_000).wrapping_add(line)
}

/// The lines of notes, one under the other, each its own view of words in the quiet ink.
fn quiet_lines(id: u64, step: usize, look: &Look<'_>, lines: &[String]) -> Div {
    let theme = look.theme;
    div().w_full().flex().flex_col().gap(px(2.0)).text_size(px(THREAD_META)).line_height(relative(1.4)).children(lines.iter().enumerate().map(|(n, line)| {
        prose_view_inked(("ask-plan-note", key(id, step, n)), SharedString::from(plan_steps::plain(line)), theme, Some(dim(theme)), &look.door)
    }))
}

/// One step: its number in a tile on the rail, its words, and its notes under them in the quiet ink. The rail runs from under the tile to the next one, and
/// the last step has none. `chat-ask-plan-step-N-M` for the Mth step.
fn step_row(id: u64, look: &Look<'_>, ix: usize, total: usize, step: &Step) -> AnyElement {
    let theme = look.theme;
    let last = ix + 1 == total;
    // The tile is centred on the first line of the words.
    let tile_top = (PROSE_LINE_DRAWN - TILE) / 2.0;
    let tile = div()
        .mt(px(tile_top))
        .w(px(TILE))
        .h(px(TILE))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .shaped(Form::Chip)
        .bg(design::fill(&theme, Tone::Sunken))
        .text_size(px(11.0))
        .text_color(dim(theme))
        .child(SharedString::from((ix + 1).to_string()));
    let rail = ring(theme);
    let gutter = div().w(px(TILE)).flex_none().relative().child(tile).when(!last, |this| {
        this.child(div().absolute().left(px((TILE - 1.0) / 2.0)).top(px(tile_top + TILE + RAIL_GAP)).bottom_0().w(px(1.0)).bg(rail))
    });
    let words = div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(px(2.0))
        .pb(px(if last { 0.0 } else { STEP_GAP }))
        .text_size(px(PROSE))
        .line_height(relative(PROSE_LINE))
        .text_color(theme.text)
        .child(prose_view_shared(("ask-plan-step", key(id, ix, 0)), SharedString::from(plan_steps::plain(&step.text)), theme, &look.door))
        .when(!step.notes.is_empty(), |this| this.child(quiet_lines(id, ix, look, &step.notes)));
    named(div().w_full().flex_none().flex().gap(px(design::SM)).child(gutter).child(words), move || format!("chat-ask-plan-step-{id}-{}", ix + 1)).into_any_element()
}

/// The plan as steps on a rail: the heading over them, each step, and what was said after the last. Cut at the first screenful where it is long, as the well is.
fn steps_block(spec: &Spec, draft: &Draft, look: &Look<'_>, steps: &Steps) -> AnyElement {
    let theme = look.theme;
    let id = spec.id;
    let fold = fold_height(look.cap);
    let long = steps_are_long(steps, look.wide, fold);
    let whole = draft.whole_plan;
    let card = ground(theme);
    let title = steps.title.as_ref().map(|title| {
        div()
            .w_full()
            .flex_none()
            .pb(px(design::SM))
            .font_weight(crate::theme::medium())
            .text_size(px(PROSE))
            .line_height(relative(PROSE_LINE))
            .text_color(theme.text)
            .child(prose_view_shared(("ask-plan-title", id as usize), SharedString::from(plan_steps::plain(title)), theme, &look.door))
    });
    let rows = steps.steps.iter().enumerate().map(|(ix, step)| step_row(id, look, ix, steps.steps.len(), step));
    // What was said after the steps stands at the card's edge, in the column of the heading and not in the steps' own, so that it is not read as a note of the last one.
    let after = (!steps.after.is_empty()).then(|| div().w_full().flex_none().pt(px(design::MD)).child(quiet_lines(id, steps.steps.len(), look, &steps.after)));
    // The box that holds the rows is the same box cut, whole or on its way between, as the well of the words is. The rows that run on past the cut are let go of as the words are: they fade into the card.
    let held = move |inside: AnyElement, at: Folded| -> AnyElement {
        let frame = div().id(("ask-plan-words", id as usize)).relative().w_full().flex().flex_col().child(inside);
        let framed = match at {
            Folded::Whole => frame,
            Folded::Shut => frame.max_h(px(fold)).overflow_hidden().child(fade(card, 1.0)),
            Folded::Between(way) => frame.overflow_hidden().child(fade(card, 1.0 - way)),
        };
        framed.into_any_element()
    };
    let content = div().w_full().flex_none().flex().flex_col().children(title).children(rows).children(after).into_any_element();
    let words = fold_view(look, id, long, whole, fold, content, held);
    let block = div().w_full().flex().flex_col().gap(px(design::XS)).child(words).when(long, |this| this.child(show_all(id, look, whole)));
    named(block, move || format!("chat-ask-{id}-plan")).into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A plan of `count` lines of `size` letters each, with a blank line after every third, as a person writes one.
    fn numbered(count: usize, size: usize) -> String {
        (1..=count).map(|n| format!("{n}. {}{}", "x".repeat(size), if n % 3 == 0 { "\n" } else { "" })).collect::<Vec<_>>().join("\n")
    }

    #[test]
    fn the_source_makes_the_lines_that_fill_the_first_screenful_and_one_more() {
        for fold in [FOLD_LEAST, 250.0, FOLD_LINES * PROSE_LINE_DRAWN] {
            let made = lines_that_show(fold);
            assert!(made as f32 * LINE_LEAST >= fold, "{made} lines of at least {LINE_LEAST} fill {fold}");
            assert!((made - 1) as f32 * LINE_LEAST < fold + LINE_LEAST, "and not many more than that: {made}");
        }
    }

    #[test]
    fn the_first_screenful_is_twelve_lines_and_less_in_a_short_window() {
        assert_eq!(fold_height(900.0), FOLD_LINES * PROSE_LINE_DRAWN);
        assert_eq!(fold_height(500.0), 250.0);
        assert_eq!(fold_height(100.0), FOLD_LEAST);
    }

    #[test]
    fn a_plan_of_nine_short_lines_is_shown_whole_and_one_of_sixty_is_cut() {
        let fold = fold_height(500.0);
        assert!(!is_long(&numbered(9, 40), 700.0, fold), "nine lines of forty letters are not cut");
        assert!(is_long(&numbered(60, 40), 700.0, fold), "sixty are");
        assert!(is_long(&numbered(60, 40), 410.0, fold), "and in a narrow window too");
    }

    #[test]
    fn a_narrow_window_counts_the_lines_that_a_long_line_wraps_into() {
        let fold = fold_height(500.0);
        // Nine lines of 90 letters are nine lines at 780 points and, at the least, two each at 410.
        assert!(!is_long(&numbered(9, 90), 1200.0, fold));
        assert!(is_long(&numbered(9, 90), 410.0, fold));
    }

    #[test]
    fn the_count_never_says_long_of_a_plan_that_the_widest_column_shows_in_fewer_lines_than_the_cut_keeps() {
        // The widest line that the widest column holds, in the narrowest letters: twelve of them are not more than the cut.
        let widest = line_chars(10_000.0);
        let plan = (0..12).map(|_| "i".repeat(widest)).collect::<Vec<_>>().join("\n");
        assert!(!is_long(&plan, 10_000.0, FOLD_LINES * PROSE_LINE_DRAWN), "{widest} letters a line, twelve lines");
        // And blank lines are nothing: a plan of two lines with a hundred blank lines between is two lines.
        let spread = format!("one\n{}two", "\n".repeat(100));
        assert_eq!(height_at_least(&spread, 700.0), 2.0 * LINE_LEAST);
    }

    fn said(words: &str) -> Item {
        Item::Said(words.to_string())
    }

    fn user(words: &str) -> Item {
        Item::User { text: words.to_string(), queued: false, files: Vec::new() }
    }

    #[test]
    fn a_plan_that_was_just_said_is_not_set_again_and_one_that_was_not_is() {
        let plan = "1. Look\n2. Change\n";
        // Said as it stands, with the call that asks between the message and the ask, and the way Codex words it.
        let items = vec![user("plan it"), said(plan), Item::Thought("thinking".into())];
        assert!(said_above(&items, items.len(), plan));
        // The words of the message may lead up to the plan, which is its end.
        let led = vec![said(&format!("Here is the plan:\n\n{plan}"))];
        assert!(said_above(&led, 1, plan));
        // A message that only mentions it, one that came before the person spoke, and none at all are not it.
        assert!(!said_above(&[said("I will look, then change it.")], 1, plan));
        assert!(!said_above(&[said(plan), user("and then?")], 2, plan));
        // The words that the agent says after its plan do not take it back (Antigravity says the plan it saved, and then that it can be approved); a message of the person between them does.
        assert!(said_above(&[user("plan it"), said(plan), said("You can hit Proceed on the plan.")], 3, plan));
        assert!(!said_above(&[said(plan), user("and then?"), said("Sure.")], 3, plan));
        assert!(!said_above(&[], 0, plan));
        // And a plan of no words is never said.
        assert!(!said_above(&[said("anything")], 1, "  \n"));
    }

    #[test]
    fn nothing_is_counted_of_words_that_are_not_there() {
        assert_eq!(height_at_least("", 700.0), 0.0);
        assert_eq!(height_at_least("\n  \n\n", 700.0), 0.0);
    }

    /// The steps that a plan reads as.
    fn steps_of(plan: &str) -> Steps {
        plan_steps::read(plan).expect("a numbered list is steps")
    }

    #[test]
    fn the_count_says_one_step_and_then_steps() {
        assert_eq!(count_words(1), "1 step");
        assert_eq!(count_words(3), "3 steps");
        assert_eq!(count_words(12), "12 steps");
    }

    #[test]
    fn nine_steps_are_shown_whole_and_sixty_are_cut_where_the_well_cut_them() {
        let fold = fold_height(500.0);
        assert!(!steps_are_long(&steps_of(&numbered(9, 40)), 700.0, fold), "nine steps of forty letters are not cut");
        assert!(steps_are_long(&steps_of(&numbered(60, 40)), 700.0, fold), "sixty are");
        assert!(steps_are_long(&steps_of(&numbered(60, 40)), 410.0, fold), "and in a narrow window too");
    }

    #[test]
    fn a_narrow_window_counts_the_lines_that_a_long_step_wraps_into() {
        let fold = fold_height(500.0);
        // Nine steps of 90 letters are nine lines at 780 points and, at the least, two each at 410.
        assert!(!steps_are_long(&steps_of(&numbered(9, 90)), 1200.0, fold));
        assert!(steps_are_long(&steps_of(&numbered(9, 90)), 410.0, fold));
    }

    #[test]
    fn the_count_never_says_long_of_steps_that_the_widest_column_shows_in_fewer_lines_than_the_cut_keeps() {
        // The most that a line of a step holds in the widest column, in the narrowest letters: twelve steps of them are not more than the cut.
        let widest = steps_line_chars(10_000.0, PROSE, GUTTER);
        let plan = (1..=12).map(|n| format!("{n}. {}", "i".repeat(widest))).collect::<Vec<_>>().join("\n");
        assert!(!steps_are_long(&steps_of(&plan), 10_000.0, FOLD_LINES * PROSE_LINE_DRAWN), "{widest} letters a line, twelve steps");
    }

    #[test]
    fn the_notes_and_the_words_around_the_steps_are_lines_too() {
        assert_eq!(steps_height_at_least(&steps_of("1. one\n2. two"), 700.0), 2.0 * LINE_LEAST);
        // A title, two steps, a note under the first and a line said after them: three lines of the plan's size and two of the notes'.
        let rich = steps_of("# Plan\n\n1. one\n   - a note\n2. two\n\n- said after");
        assert_eq!(steps_height_at_least(&rich, 700.0), 3.0 * LINE_LEAST + 2.0 * NOTE_LEAST);
    }
}
