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

use super::*;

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
/// the widest (`COLUMN`), with its padding and the well's on each side, and the narrowest characters of the prose font (an `i`, a `t`, a space)
/// are 0.4 of the size, so no line holds more, and the pane is never wider than the window it is in. A count that is too large is the safe way.
fn line_chars(wide: f32) -> usize {
    let room = wide.min(COLUMN) - 2.0 * anatomy::PAD - 2.0 * design::MD;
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

/// Whether the agent said the plan in its own words just before it asked about it, so that the Thread already has it as an answer and the card
/// need not set it again: the last thing the agent said before the ask (the calls and the thoughts between are passed over) is the plan, or ends
/// with it. Codex says its plan as a message and then asks `Implement this plan?`; a card that set it again would show sixty lines twice.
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
                return said == plan || said.ends_with(plan);
            }
            _ => return false,
        }
    }
    false
}

/// The plan of the card, in its well, cut at the fold where it is long, with the button that shows all of it. `block` of `chat-ask-N-plan`, and
/// `chat-ask-N-plan-all` for the button, as the block of code has its `-code` and `-all`.
pub(super) fn block(spec: &Spec, draft: &Draft, look: &Look<'_>, plan: &str) -> AnyElement {
    let theme = look.theme;
    let id = spec.id;
    let fold = fold_height(look.cap);
    let long = is_long(plan, look.wide, fold);
    let whole = draft.whole_plan;
    let shut = long && !whole;
    let well = design::fill(&theme, Tone::Sunken);
    // The words that run on past the cut are not cut off at its edge but let go of: they fade into the well.
    let fade = div().absolute().left_0().right_0().bottom_0().h(px(FADE)).bg(gpui_kit::linear_gradient(
        180.0,
        gpui_kit::linear_color_stop(design::fade(well, 0.0), 0.0),
        gpui_kit::linear_color_stop(well, 1.0),
    ));
    let words = div()
        .id(("ask-plan-words", id as usize))
        .relative()
        .w_full()
        .py(px(design::SM))
        .px(px(design::MD))
        .rounded(px(R_CONTROL))
        .overflow_hidden()
        .tone(&theme, Tone::Sunken)
        .text_size(px(PROSE))
        .line_height(relative(PROSE_LINE))
        .text_color(theme.text)
        .when(shut, |this| this.max_h(px(fold)))
        .child(div().w_full().child(prose_view_shared(("ask-plan", id as usize), SharedString::from(plan.to_string()), theme, &look.door)))
        .when(shut, |this| this.child(fade));
    let on = look.on.clone();
    let block = div().w_full().flex().flex_col().gap(px(design::XS)).child(words).when(long, |this| {
        this.child(named(
            div()
                .id(("ask-plan-more", id as usize))
                .w_full()
                .cursor_pointer()
                .px(px(design::SM))
                .text_size(px(THREAD_META))
                .text_color(dim(theme))
                .child(if whole { "show less" } else { "show all" })
                .on_click(move |_: &ClickEvent, window, cx| on(Act::WholePlan(!whole), window, cx)),
            move || format!("chat-ask-{id}-plan-all"),
        ))
    });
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
        assert!(!said_above(&[], 0, plan));
        // And a plan of no words is never said.
        assert!(!said_above(&[said("anything")], 1, "  \n"));
    }

    #[test]
    fn nothing_is_counted_of_words_that_are_not_there() {
        assert_eq!(height_at_least("", 700.0), 0.0);
        assert_eq!(height_at_least("\n  \n\n", 700.0), 0.0);
    }
}
