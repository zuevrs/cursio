//! What the user said, as plain data and plain functions, so that it is tested without a window (`chat_ui::user_row` draws it). A past
//! message of his words is a card with the box's FILL and no edge (his A930b: build306 took the whole box off, and he said that the card stays,
//! with its fill and without the line round it): the words stand at the text edge in the prose's ink on `ground`, and the pointer on one that can
//! be edited lights the card to `card_pointed`. The box's edge (`edge`) is for the cards that still have a line round them: the box that edits and the card of
//! the files changed. The card that sticks to the top of the Thread is this same box, with its fill and no line, cut at two lines (`pinned`). Here also:
//! how his words are cut when they are too long to be shown whole (`Cut`), the room that the corner (the time, Copy and the arrow back)
//! takes from the last line of the words. (A conversation that is taken back lets go of the
//! boxes that were opened, as it does of every disclosure: the list takes it for one that began again, see `ChatView::sync`.)

use super::{PROSE, PROSE_LINE_DRAWN, READABLE, S2, S3, column_cap, dim};
use crate::design::{self, Tone};
use crate::theme::{Appearance, HOVER_STEP, Theme, contrast, mix, over};
use gpui_kit::Hsla;

/// How many lines of his words a message shows while it is cut: three and a half, as Cursor's does. The half line, faded into the pane,
/// is what says that there is more (where the pane has a colour to fade into, `Cut::Fade`).
pub(super) const CUT_LINES: f32 = 3.5;

/// How high his words are while the message is cut and fades: three and a half lines as they are drawn (GPUI draws a line at whole points: 24
/// for the prose's 24), 84 points. It was 77 for the 14-point prose and 68 for the 13-point one.
pub(super) const CUT_HEIGHT: f32 = PROSE_LINE_DRAWN * CUT_LINES;

/// How high his words are while the message is cut at its whole third line (`Cut::Foot`): three lines as they are drawn, 72 points.
pub(super) const CUT_WHOLE: f32 = PROSE_LINE_DRAWN * 3.0;

/// What a message cut at its whole third line gives to its foot over the room that every message keeps under its words: the half line that
/// is not shown (`CUT_HEIGHT` less `CUT_WHOLE`, 12 points), so that it stands as high as the one that fades, 100 points, and the row of
/// `Show more` and the corner (`STRIP` high) stands in that room and the padding.
pub(super) const FOOT: f32 = CUT_HEIGHT - CUT_WHOLE;

/// The room that such a message keeps at the bottom of its words: the padding that every message has (`S2`) and the foot.
pub(super) const FOOT_ROOM: f32 = S2 + FOOT;

/// How tall the words of a message that is open are at the most: 300 points, which is what Cursor's expanded message scrolls inside. A message that has more lines than that holds
/// is a box that scrolls its own lines (`open_box`), and not a card as tall as all of them.
pub(super) const OPEN_MOST: f32 = 300.0;

/// How high the soft edges are, over the top and the bottom of the box of an open message where there are more lines past them: 16 points, as Cursor's are.
pub(super) const OPEN_FADE: f32 = 16.0;

/// The name by which a script knows the soft edge over the top (`below` false) or the bottom of the box of the open message `ix` while it is drawn.
pub(super) fn open_fade_name(ix: usize, below: bool) -> String {
    format!("msg-open-fade-{ix}-{}", if below { "below" } else { "above" })
}

/// How high the fade is, in the words, above the place where they are cut: a line of the prose and two points, 26 (it was 24 over a line of
/// 22, the same share of a line). The padding of the message below it is the pane's own colour, whole.
pub(super) const FADE: f32 = PROSE_LINE_DRAWN + 2.0;

/// How far in from the column's edge the words of every row stand: the padding that the box of his message has at its sides, and the room that the
/// field's card keeps round its text (`field::SIDE`), so that the words of an answer, of his message and of the field begin at ONE edge, the text edge.
/// The boxes themselves (his message, the card of a Thread that went on with another agent, the field) stand at the column's own edge, left and right:
/// his box was 32 points short of it at the left, which made the left edge of the Thread four edges (the head's, the rows', his box's and the field's).
pub(super) const TEXT_IN: f32 = S3;

/// How far a plate of the column stands out of the words' edge: the one number for every thing that has a ground or a tone of its own (his box, the field, the card of a turn's changes, the plate
/// of a row of work and what it opens to, the hunks), so that they stand on ONE left edge and end on ONE right edge, and the words in each stand at the text edge because the plate pads
/// them by the same number. It is the box's padding (`TEXT_IN`), which is the number that his box and the field have always had. (The row of chips over the field keeps its own 8, `foot_chips::STRIP_SIDE`.)
pub(super) const OUTDENT: f32 = TEXT_IN;

/// The most characters of the prose that a line of the box holds, in the widest column there is: `COLUMN` less the box's padding of `S3` on each
/// side is 756 points (the box is as wide as the column: it had a 32-point inset at the left, and was 724), and the narrowest characters of the
/// prose font (an `i`, a `t`, a space) are 0.4 of the size (5.2 points at 13, 5.6 at 14, 6 at 15), so no line holds more than 756 / 6 = 126: 127,
/// a character more than it can hold, so that the count of lines that `user_fold` makes is never more than the lines that are drawn. It was 121 with
/// the inset, 130 for the 14-point prose and 140 for the 13-point one. See `user_fold`.
#[cfg(test)]
const LINE_CHARS: usize = ((super::COLUMN - 2.0 * S3) / (0.4 * PROSE)) as usize + 1;

/// `LINE_CHARS` for the widest column that is chosen now (`thread_width`): the most letters that a line of the box can hold is as many as the column holds, so the count of
/// lines that `user_fold` makes is never more than the lines that are drawn at any step.
fn line_chars() -> usize {
    ((column_cap() - 2.0 * S3) / (0.4 * PROSE)) as usize + 1
}

/// How many lines his words take, at the least: each line that he ended by hand is one, and a line of more than `line_chars()` characters
/// takes as many as it needs.
fn lines_at_least(words: &str) -> usize {
    let room = line_chars();
    words.trim_end().lines().map(|line| line.chars().count().div_ceil(room).max(1)).sum()
}

/// Whether his words are too long to be shown whole: more than three and a half lines (`CUT_LINES`), so that the box is cut and a press
/// on it opens it.
///
/// A rule of the words alone, and not a measure of the text as it is laid out, on purpose. The list builds a row before it knows how wide
/// the column is, and what is decided here changes what is drawn (the cut, the fade, what a press does), so it has to be the same in every
/// pane. It is made never to say "long" of words that the widest column shows in fewer than four lines (`LINE_CHARS` is the most that such
/// a line holds), so a box is never faded that has nothing under its fade. The words that a narrow pane wraps into more lines than are
/// counted here are not cut there: they are shown whole, as every message of his was before.
pub(super) fn user_fold(words: &str) -> bool {
    lines_at_least(words) as f32 > CUT_LINES
}

/// The most characters of a message of his that are laid out (b3260; Cursor's `text.length > 1e5`). A message of more is not set at all: its card says that it is too long
/// (`too_long`) and holds none of the words, which Copy and the menu of the message still have whole.
pub(super) const TOO_LONG: usize = 100_000;

/// Whether his words are more than `TOO_LONG` characters. The count stops at the first character past the limit, so that a text of a hundred megabytes is not counted to its end, and the
/// length in bytes settles every text that cannot be near it (a character is at least one byte and at most four): the words of every ordinary message are not counted at all.
pub(super) fn too_long(words: &str) -> bool {
    if words.len() <= TOO_LONG {
        return false;
    }
    words.len() > TOO_LONG * 4 || words.chars().nth(TOO_LONG).is_some()
}

/// The name by which the open state of the box at `ix` is kept among what the user opened (`ChatView::toggle`), and by which a script
/// knows its press target.
pub(super) fn key(ix: usize) -> String {
    format!("user-{ix}")
}

// ---- the card that sticks to the top of the Thread ---------------------------------------------------------------------------------

/// How many lines of his message the card that sticks to the top of the Thread shows while it is shut: two. The card is a quiet head over the answer that is read under it, and a message
/// of more lines says so with `more`, which opens the rest in the card; a press on the card itself goes to the message where it stands.
pub(super) const PINNED_LINES: usize = 2;

/// How many lines the card is as tall as once it is open. Past them its words scroll inside it, so that a message of forty lines is never a card of forty lines (b562).
pub(super) const PINNED_OPEN_LINES: usize = 10;

/// How many lines of the prose the open card has room for: `PINNED_OPEN_LINES` and half a line over, so that a message of more lines is cut through its next line, which says that the words
/// go on and scroll (nothing is faded over the cut, and a message of `PINNED_OPEN_LINES` or fewer is whole).
pub(super) const PINNED_OPEN_ROOM: f32 = PINNED_OPEN_LINES as f32 + 0.5;

/// How many lines of a message an open card lays out at the most: what is past them is read where the message stands, which a press on the card goes to. A message is laid out whole
/// in the Thread, but this card is drawn again in every frame that the list moves, and a message of a hundred thousand characters is no cost to carry in it.
const PINNED_LAID_OUT: usize = 200;

/// The widest that a glyph of the prose is, in ems, for estimating the lines that his words take where nothing can be laid out (`pinned_estimate`): over the half that the face averages.
const PINNED_EM: f32 = 0.6;

/// The narrowest that a glyph of the prose is, in ems: how many characters a line can hold at the very most, which bounds how much of a long line is worth looking at.
pub(super) const PINNED_NARROW_EM: f32 = 0.3;

/// How many cells of the prose one line of the card holds in `width` points, at the widest glyph (`PINNED_EM`), and never fewer than one.
fn pinned_per_line(width: f32) -> usize {
    if width.is_finite() { ((width / (PINNED_EM * PROSE)).floor() as usize).max(1) } else { 1 }
}

/// How many characters of one line of his words can be seen in the card at the most, in `width` points: all the lines it has when it is open (`PINNED_OPEN_LINES`) and one more, at the narrowest
/// glyph. Past it a line says nothing that the card shows, so a line of twenty megabytes is read as far as this and no further.
fn pinned_reach(width: f32) -> usize {
    let per_line = if width.is_finite() { ((width / (PINNED_NARROW_EM * PROSE)).floor() as usize).max(1) } else { 1 };
    per_line.saturating_mul(PINNED_OPEN_LINES + 1)
}

/// How many lines of the card a line of his words takes, as a rule of the words and the width where nothing can be laid out (the tests, and a window that cannot say): counted at the widest glyph,
/// so that a message is never counted shorter than it is, and a glyph that is two cells wide (a wide script, an emoji) as two. A line that he ended by hand is one at the least.
pub(super) fn pinned_estimate(width: f32) -> impl Fn(&str) -> usize {
    let per_line = pinned_per_line(width);
    move |line| unicode_width::UnicodeWidthStr::width(line).div_ceil(per_line).max(1)
}

/// Whether a line only opens or closes a block of code (three backticks, and a name of the language after the first of them): it is the syntax of his message and none of what he said, so
/// the card does not spend one of its two lines on it. A block that is written on one line (`` ```a = 1``` ``) is words.
fn is_fence(line: &str) -> bool {
    let line = line.trim();
    line.strip_prefix("```").is_some_and(|rest| !rest.contains("```"))
}

/// What the card that sticks to the top of the Thread says of his words, in a card whose words are `width` points wide.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Pinned {
    /// The words to draw: the lines that say something (a line that only fences a block of code is left out, and a blank line is left out while the card is shut), cut at the lines that the
    /// card shows, which are `PINNED_LINES` while it is shut and, while it is open, all of them up to `PINNED_LAID_OUT`.
    pub shown: String,
    /// Whether there are more lines than the shut card shows, so that the card has a `more` (and, open, a `less`).
    pub more: bool,
}

/// The words of the card for his message `words` at `width` points of prose. `lines_of` says how many lines of the card a line of his words takes: the card asks the window's own face, which
/// lays the line out as the card is laid out (`cursor::wrapped_lines`), so that `more` is there when the card cuts and never when it does not; where nothing can be laid out, the estimate of
/// the words and the width (`pinned_estimate`). The answer is the same shut and open, as it is a rule of the line and the width alone. It reads no further than the lines that it keeps and
/// the one that tells there are more, and no further into a line than the card can show of it, so a message of twenty megabytes costs what its first lines cost.
pub(super) fn pinned(words: &str, width: f32, open: bool, lines_of: &dyn Fn(&str) -> usize) -> Pinned {
    let reach = pinned_reach(width);
    let room = if open { PINNED_LAID_OUT } else { PINNED_LINES };
    let (mut total, mut kept) = (0usize, Vec::new());
    for line in words.lines().filter(|line| !is_fence(line)) {
        let blank = line.trim().is_empty();
        // Air between his paragraphs is kept where the card is open and is no line of a card that has two.
        if blank && !open {
            continue;
        }
        let line = crate::graphemes::head(line, reach);
        if !blank {
            total += lines_of(line).max(1);
        }
        if kept.len() < room {
            kept.push(line);
        }
        if kept.len() >= room && total > PINNED_LINES {
            break;
        }
    }
    if kept.is_empty() {
        kept.push(crate::graphemes::head(words.trim(), reach));
    }
    Pinned { shown: kept.join("\n"), more: total > PINNED_LINES }
}

#[cfg(test)]
mod pinned_tests;

// ---- the tone of the box --------------------------------------------------------------------------------------------------------

/// How plainly his box must stand out from the pane by its tone alone, at the desktop that a window is mostly seen over, as the web counts
/// contrast. The box is the Card tone of the design (`design::Tone::Card`, one `HOVER_STEP` towards the text: 1.14 to 1 of the pane in
/// Cursio Dark, where the step of 10 per cent that it had was 1.28), and it has the edge (`edge`) to tell it as well, so a step that the eye
/// finds is all that the tone has to be. In a light scheme the pane is not its paper (the card lets a quarter of the desktop through, under
/// the shadow of the card), it is darker, and a box that was darker still than the paper was no step from it (measured in the pictures of the
/// app: Cursio Light, a box of e8e8e9 on a pane of ebeced, 1.02 to 1): there the box is the paper itself.
#[cfg(test)]
const TOLD: f32 = 1.10;

/// The scheme's paper, solid (the card lets the desktop through the pane, and the box lets none through).
fn base_of(theme: &Theme) -> Hsla {
    Hsla { a: 1.0, ..design::fill(theme, Tone::Raised) }
}

/// How far towards the text the box is lit from the scheme's paper. In a dark scheme the paper is the pane's own colour, and the one step
/// that every card has (`HOVER_STEP`, the Card tone of the design) lifts the box out of it. In a light scheme the pane is the paper
/// darkened, so the box is the paper itself, as light as the field under the chat: lit the other way, a step of the same size towards the
/// text lay in the grey that the pane already was.
pub(super) fn step(theme: &Theme) -> f32 {
    match theme.appearance {
        Appearance::Dark => HOVER_STEP,
        Appearance::Light => 0.0,
    }
}

/// What the box is filled with.
pub(super) fn ground(theme: &Theme) -> Hsla {
    mix(base_of(theme), theme.text, step(theme))
}

/// What a button in the corner of a message is lit with while the pointer is on it: the one wash of the window (`design::wash`), see-through, so that the button is
/// lit over whatever the card under it is, at rest or lit. (Since his A930b the message's own card is filled with `ground` and lit with `card_pointed`, one solid
/// colour each; a wash that lets the pane through would be laid on a fill that is whole.)
pub(super) fn pointed(theme: &Theme) -> Hsla {
    design::wash(theme)
}

/// What a card is filled with while it is pointed at: the one wash of the window over the box's own fill (`design::hover_over`), one solid colour. A past
/// message of his words that can be edited is lit with it, and so is the pinned prompt while its arrow is pointed at.
pub(super) fn card_pointed(theme: &Theme) -> Hsla {
    design::hover_over(theme, ground(theme))
}

/// How a message of more than three and a half lines ends, which is a question of what the pane is made of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Cut {
    /// The pane has one colour of its own (`Theme::pane_is_see_through` says no): three and a half lines, the half line fading into the pane's
    /// colour (`fade`), a press on the message opens it (or edits it, where it can be edited).
    Fade,
    /// The pane lets the desktop through, which is every plain look (the card is 0.74 or 0.78 of itself) and the glass: no colour of the Thread's
    /// own can be laid on it without showing as a patch, so there is nothing to fade into. The message is cut at its whole third line, and
    /// `Show more` stands under it (a button of the row, which opens it in its place and says `Show less` then).
    Foot,
}

/// How a message is cut in a window of this look: the fade where the pane has a colour to fade into, else the foot (`Cut::Foot`).
pub(super) fn cut_of(theme: &Theme) -> Cut {
    if theme.pane_is_see_through() { Cut::Foot } else { Cut::Fade }
}

impl Cut {
    /// How high his words are while the message is cut this way.
    pub(super) fn height(self) -> f32 {
        match self {
            Cut::Fade => CUT_HEIGHT,
            Cut::Foot => CUT_WHOLE,
        }
    }
}

/// The edge of the box: the outline of the Thread (`Theme::outline_of`) of the box's own fill, in one solid colour (the design's 7 per cent of
/// the text in a Dark look, a line darker than the pane in a Light one), drawn as a point just inside the box that takes no room
/// (`Surface::edged`). The card of a pane lets the desktop through, so that the pane is lighter over a light
/// desktop and darker over a dark one, and a box that is a step of tone from it over one desktop is none over another (a dark box on a
/// middle grey desktop): the edge is the same over every desktop. The box, the box that is edited, the card of the pinned prompt and the card
/// of the files changed all have it, as one card.
pub(super) fn edge(theme: &Theme) -> Hsla {
    theme.outline_of(ground(theme))
}

/// The colours that the fade of a cut message runs between (`Cut::Fade`): the card's own fill, clear and whole, so that it ends where the
/// message goes on. (Mended to the new fact, his A930b: it ended in the pane's own colour while the message had no box; the box's fill is back.)
pub(super) fn fade(theme: &Theme) -> (Hsla, Hsla) {
    let fill = ground(theme);
    (design::fade(fill, 0.0), fill)
}

/// The same while the pointer is on the message: it ends in the fill as the wash lights it (`card_pointed`), so that the fade stays invisible.
pub(super) fn fade_lit(theme: &Theme) -> (Hsla, Hsla) {
    let lit = card_pointed(theme);
    (design::fade(lit, 0.0), lit)
}

/// The theme that the corner of a message is set in: its quiet words are moved towards the text as far as they must be to read on the card's fill,
/// at rest and as the wash of the pointer lights it (the corner is shown where the pointer is, on every message: his A933g took away the one that stood for good).
pub(super) fn corner_theme(theme: Theme) -> Theme {
    let (rest, lit) = (ground(&theme), card_pointed(&theme));
    let quiet = dim(theme);
    let reads = |ink: Hsla| [rest, lit].into_iter().all(|ground| contrast(over(ink, ground), ground) >= READABLE);
    let ink = (0..=10).map(|n| mix(quiet, theme.text, n as f32 / 10.0)).find(|ink| reads(*ink)).unwrap_or(theme.text);
    Theme { text_dim: ink, ..theme }
}

#[cfg(test)]
mod tests {
    use super::super::{COLUMN, S2, S4, STRIP};
    use super::*;

    fn lines(count: usize) -> String {
        (1..=count).map(|n| format!("line {n}")).collect::<Vec<_>>().join("\n")
    }

    #[test]
    fn words_are_cut_when_they_take_more_than_three_and_a_half_lines() {
        assert!(!user_fold(""));
        assert!(!user_fold("fix the build"));
        assert!(!user_fold(&lines(3)), "three lines are shown whole");
        assert!(user_fold(&lines(4)), "a fourth line is more than the half line that the cut leaves");
        assert!(user_fold(&lines(40)));
        // Blank lines are lines too, and the ones at the end are not: they are let go.
        assert!(user_fold("a\n\n\nb"));
        assert!(!user_fold("a\nb\nc\n\n\n"));
        assert!(!user_fold("a\nb\nc\n   \n"));
    }

    #[test]
    fn a_line_longer_than_a_line_of_the_widest_column_counts_as_the_lines_it_needs() {
        let line = |chars: usize| "word ".repeat(chars / 5 + 1).chars().take(chars).collect::<String>();
        assert!(!user_fold(&line(LINE_CHARS)), "one full line is one line");
        assert!(!user_fold(&line(LINE_CHARS * 3)), "three full lines are three");
        assert!(user_fold(&line(LINE_CHARS * 3 + 1)), "a character past the third is a fourth");
        assert!(user_fold(&format!("{}\nand then\nthis", line(LINE_CHARS * 2 + 1))), "a hard line break is a line of its own");
    }

    #[test]
    fn a_line_of_the_column_that_is_chosen_holds_as_many_letters_as_that_column_does() {
        use super::super::column;
        use crate::config::ThreadWidth;
        let line = |chars: usize| "word ".repeat(chars / 5 + 1).chars().take(chars).collect::<String>();
        assert_eq!(line_chars(), LINE_CHARS, "the column that nothing chooses is the one that the count was made for");
        // Three lines of the narrow column (103 letters to a line) and a letter past them are a fourth line there, and three lines of the usual one (the first of the two
        // extra characters is a space, which the end of a text drops, so the second is the letter).
        let words = line(103 * 3 + 2);
        assert!(!user_fold(&words), "at the usual column these words are three lines");
        column::take(ThreadWidth::Narrow, false);
        assert!(user_fold(&words), "a narrower column sets them over a fourth");
        // With no cap a line may hold more than the usual column's, so only the lines that were ended by hand make the box long.
        column::take(ThreadWidth::Wide, false);
        assert!(!user_fold(&line(LINE_CHARS * 3 + 1)), "a box is never said to be long of words that the column shows in fewer than four lines");
        assert!(user_fold(&lines(4)));
        column::take(ThreadWidth::Normal, false);
    }

    #[test]
    fn what_is_counted_is_characters_and_not_bytes() {
        // 140 characters of 3 bytes each are one line of the box; counted by bytes they would be three.
        assert!(!user_fold(&"\u{3042}".repeat(LINE_CHARS)));
        assert!(!user_fold("\u{1F600}\n\u{1F600}\n\u{1F600}"));
    }

    #[test]
    fn a_message_of_more_than_a_hundred_thousand_characters_is_too_long_to_be_laid_out_and_the_count_is_of_characters() {
        assert_eq!(TOO_LONG, 100_000, "Cursor's limit, `text.length > 1e5`");
        assert!(!too_long(""));
        assert!(!too_long("fix the build"));
        assert!(!too_long(&"a".repeat(TOO_LONG)), "a hundred thousand characters are laid out");
        assert!(too_long(&"a".repeat(TOO_LONG + 1)), "one more is not");
        // Characters and not bytes, at every size of a character: 60,000 letters of two bytes are 120,000 bytes, and 100,000 emoji of four bytes are 400,000.
        assert!(!too_long(&"\u{e9}".repeat(60_000)));
        assert!(!too_long(&"\u{3042}".repeat(TOO_LONG)));
        assert!(too_long(&"\u{3042}".repeat(TOO_LONG + 1)));
        assert!(!too_long(&"\u{1F600}".repeat(TOO_LONG)));
        assert!(too_long(&"\u{1F600}".repeat(TOO_LONG + 1)));
        // A text that is far past it, in bytes alone, is settled without a count.
        assert!(too_long(&"a".repeat(TOO_LONG * 10)));
    }

    #[test]
    fn the_words_of_every_row_stand_where_the_words_of_his_box_and_of_the_field_stand_and_his_box_is_as_wide_as_the_column() {
        // Mended to the new fact: his box had an inset of 32 points at its left (`INSET`) while the words of the rows stood at the
        // column's edge, so the words of an answer and of his message began 44 points apart. The box stands at the column's edge now, and the words of every row
        // begin where its own begin: the padding of the box, which is the room the field's card keeps round its text.
        assert_eq!(TEXT_IN, 12.0);
        assert_eq!(TEXT_IN, S3, "the padding of his box at its sides");
        assert_eq!(TEXT_IN, super::super::field::SIDE, "the room that the field's card keeps round its text");
        // The narrowest pane that is looked at is 360 points; its column is 360 less the margin on each side, and the box is all of it.
        const { assert!(COLUMN > 360.0 - 2.0 * S4) }
    }

    #[test]
    fn the_key_of_an_open_box_is_by_the_place_of_its_message() {
        assert_eq!(key(12), "user-12");
        assert_ne!(key(1), key(11));
    }

    #[test]
    fn the_two_soft_edges_of_the_box_of_an_open_message_have_a_name_each_by_the_message_and_the_side() {
        assert_eq!(open_fade_name(7, false), "msg-open-fade-7-above");
        assert_eq!(open_fade_name(7, true), "msg-open-fade-7-below");
        assert_ne!(open_fade_name(1, true), open_fade_name(11, true));
    }

    use crate::theme::schemes;
    use gpui_kit::{black, rgb, white};

    fn hex(color: Hsla) -> String {
        let rgb = color.to_rgb();
        let part = |value: f32| (value * 255.0).round().clamp(0.0, 255.0) as u8;
        format!("{:02x}{:02x}{:02x}", part(rgb.r), part(rgb.g), part(rgb.b))
    }

    /// Every look that there is: each of the schemes as it is and in a window that is see-through.
    fn looks() -> Vec<(String, Theme)> {
        schemes::all()
            .iter()
            .flat_map(|scheme| {
                let theme = Theme::from_scheme(scheme);
                [(scheme.name.to_string(), theme), (format!("{} (glass)", scheme.name), theme.glassy())]
            })
            .collect()
    }

    /// The desktops that a pane may lie over: black, a middle grey, white.
    fn desktops() -> [Hsla; 3] {
        [black(), mix(black(), white(), 0.5), white()]
    }

    /// The desktop that a window of this look is mostly seen over, and that the pictures of the golden scenes are laid over.
    fn typical(theme: &Theme) -> Hsla {
        match theme.appearance {
            Appearance::Dark => rgb(0x0f1014).into(),
            Appearance::Light => rgb(0xe8eaef).into(),
        }
    }

    /// How dark the desktop is under the card of a light look: the shadow of the card, drawn under a card that is not solid. Measured in
    /// the pictures of the app (`pictures/panes.md`): the pane of Cursio Light over a black, a middle grey and a white desktop was bdbdbd,
    /// d7d7d7 and f0f0f0, and that of Cursio Dark (while its pane was 131313) 0f0f0f, 2b2b2b and 474747, which a card that lets 26 and 22 per cent through gives
    /// to the digit with this shade for the light card and none for the dark.
    const SHADE: f32 = 0.226;

    /// The pane over a desktop, as it is seen: its card over the desktop, which a light card's shadow darkens (or not, `shaded`).
    fn pane_over(theme: &Theme, desktop: Hsla, shaded: bool) -> Hsla {
        let shade = if shaded && theme.card_shadow.a > 0.0 { SHADE } else { 0.0 };
        over(theme.card, mix(desktop, black(), shade))
    }

    #[test]
    fn his_box_is_told_from_the_pane_by_its_tone_in_every_scheme() {
        // Mended to the new fact (his A930b): a past message of his words is filled with this tone again (build306 had left it none), as are the places that kept it (the
        // pinned prompt, the box that edits, the card of the files changed), so the numbers stand as they were. A past message has no edge, so its tone is all that tells it.
        for (name, theme) in looks().iter().filter(|(_, theme)| !theme.glass) {
            let seen = contrast(ground(theme), pane_over(theme, typical(theme), true));
            assert!(seen >= TOLD, "{name}: the box is {seen:.3} to 1 of the pane, under {TOLD}");
            assert!(seen < 1.6, "{name}: a step, and no slab: {seen:.3}");
        }
    }

    #[test]
    fn the_box_of_a_dark_look_is_the_card_tone_and_the_box_of_a_light_look_is_the_paper_so_that_there_is_one_card() {
        for (name, theme) in looks() {
            match theme.appearance {
                Appearance::Dark => assert_eq!(ground(&theme), design::fill(&theme, Tone::Card), "{name}: the Card tone of the design"),
                Appearance::Light => assert_eq!(ground(&theme), base_of(&theme), "{name}: the paper itself, lighter than the pane"),
            }
            assert_eq!(step(&theme) == 0.0, theme.appearance == Appearance::Light, "{name}: a dark look is lit one step, a light one is not");
            assert_eq!(super::super::card_ground(theme), ground(&theme), "{name}: the card of the files changed has the box's own tone");
        }
    }

    #[test]
    fn over_every_desktop_the_box_or_its_edge_is_told_from_the_pane_in_every_look() {
        for (name, theme) in looks() {
            for desktop in desktops() {
                for shaded in [true, false] {
                    let pane = pane_over(&theme, desktop, shaded);
                    let tone = contrast(ground(&theme), pane);
                    let edge = contrast(over(edge(&theme), ground(&theme)), pane);
                    assert!(
                        tone.max(edge) >= TOLD_EVERYWHERE,
                        "{name}: over {} (shaded: {shaded}) the tone is {tone:.3} and the edge {edge:.3}, under {TOLD_EVERYWHERE}",
                        hex(desktop)
                    );
                }
            }
        }
    }

    /// The least that the box or its edge is told by over any desktop, the worst of them, which is a middle one.
    const TOLD_EVERYWHERE: f32 = 1.10;

    #[test]
    fn the_edge_is_the_outline_of_the_thread_of_the_boxs_own_fill_in_every_look() {
        for (name, theme) in looks() {
            let edge = edge(&theme);
            assert_eq!(edge.a, 1.0, "{name}: one solid colour, so that nothing of the pane shines through the line");
            assert_eq!(edge, theme.outline_of(ground(&theme)), "{name}: the line that the field and every card of the Thread has");
            if theme.appearance == crate::theme::Appearance::Dark {
                assert_eq!(edge, design::edge_on(&theme, ground(&theme)), "{name}: in a Dark look it is the edge of the design");
                let seen = contrast(edge, ground(&theme));
                assert!((1.10..=1.30).contains(&seen), "{name}: the edge is {seen:.3} to 1 of the box: a line the eye finds, and no frame");
            } else {
                // A Light look: a line darker than the pane, 1.3 to 1 of it (T2-10).
                let pane = crate::theme::to_hsla(theme.term.bg);
                let seen = contrast(edge, pane);
                assert!(seen >= crate::theme::OUTLINE_LEAST, "{name}: the outline is {seen:.3} to 1 of the pane");
                assert!(crate::theme::luminance(edge) < crate::theme::luminance(pane), "{name}: and darker than it");
            }
        }
    }

    #[test]
    fn the_card_that_is_pointed_at_is_lit_past_its_rest_in_every_look() {
        // Mended to the new fact (his A930b): this was `pointed`, and build306 made `pointed` the see-through wash and left `card_pointed` to the pinned prompt's arrow; the box of
        // every message is lit with `card_pointed` again, and the same number holds for it.
        for (name, theme) in looks() {
            let seen = contrast(card_pointed(&theme), ground(&theme));
            assert!(seen >= 1.04, "{name}: pointed at it is {seen:.3} to 1 of what it was");
        }
    }

    #[test]
    fn a_message_is_filled_with_the_boxs_tone_at_rest_and_with_the_wash_laid_over_it_when_pointed_at_and_a_button_of_its_corner_is_lit_by_the_see_through_wash_in_every_look() {
        // Mended to the new fact (his A930b): this said that a message has no fill at rest and is lit by the see-through wash over the pane. It is a card with the box's fill again, one solid
        // colour, and the pointer lights it to the solid tone that the wash makes of that fill (`card_pointed`); the see-through wash (`pointed`) is what a button of its corner is lit with.
        for (name, theme) in looks() {
            assert_eq!(ground(&theme).a, 1.0, "{name}: the fill is one solid colour, so that nothing of the pane shines through the card");
            let lit = card_pointed(&theme);
            assert_eq!(lit, design::hover_over(&theme, ground(&theme)), "{name}: pointed at, the one wash laid over the fill");
            assert_eq!(lit.a, 1.0, "{name}: and solid, so that the fill is replaced and not lain on");
            assert_eq!(pointed(&theme), design::wash(&theme), "{name}: a button of the corner is lit with the one wash, see-through");
            assert!(pointed(&theme).a > 0.0 && pointed(&theme).a < 0.5, "{name}: a wash lets the card and the words through");
        }
    }

    #[test]
    fn the_fade_of_a_cut_message_ends_in_the_fill_of_its_card_and_starts_clear_and_as_the_wash_lights_it_while_pointed_at() {
        // Mended to the new fact (his A930b): the fade ended in the pane's own colour while the message had no box; it ends in the card's fill, which is where the words go on,
        // and while the card is pointed at in that fill as the wash lights it.
        for (name, theme) in looks() {
            let (from, to) = fade(&theme);
            assert_eq!(to, ground(&theme), "{name}: it ends in the card's fill");
            assert_eq!((from.h, from.s, from.l, from.a), (to.h, to.s, to.l, 0.0), "{name}: it starts as the same colour, clear");
            let (from, to) = fade_lit(&theme);
            assert_eq!(to, card_pointed(&theme), "{name}: lit, it ends in the fill as the wash lights it");
            assert_eq!((from.h, from.s, from.l, from.a), (to.h, to.s, to.l, 0.0), "{name}: and starts clear");
        }
    }

    #[test]
    fn the_quiet_words_of_the_corner_read_on_the_fill_at_rest_and_as_the_wash_lights_it_in_every_look() {
        // Mended to the new fact (his A930b): they were read on the pane while the message had no box; the corner stands on the card's fill again, as it did before build306, and
        // on the fill as the pointer lights it, which is where the corner is shown.
        for (name, theme) in looks() {
            let ink = super::super::dim(corner_theme(theme));
            for (on, fill) in [("at rest", ground(&theme)), ("lit", card_pointed(&theme))] {
                let seen = contrast(over(ink, fill), fill);
                assert!(seen >= super::super::READABLE, "{name}: the words of the corner are {seen:.2} to 1 of the fill {on}");
            }
        }
    }

    /// A look whose card is one solid colour: the pane has a colour of its own, which no plain look has (the card is 0.74 or 0.78 of itself).
    fn solid_card(theme: Theme) -> Theme {
        Theme { card: Hsla { a: 1.0, ..theme.card }, ..theme }
    }

    #[test]
    fn a_cut_message_fades_into_its_fill_where_the_pane_has_a_colour_of_its_own_and_is_cut_at_its_whole_third_line_with_show_more_where_it_has_none() {
        // Both ways end on the card's own fill (his A930b); the pane says which of the two, as it did while the message had no box.
        for (name, theme) in looks() {
            let see_through = theme.pane_is_see_through();
            assert_eq!(cut_of(&theme), if see_through { Cut::Foot } else { Cut::Fade }, "{name}: the foot where the pane lets the desktop through");
            // What a plain look is (every scheme's card is a part of itself) is told by the table of the theme, and the app draws the foot in all of them.
            let solid = solid_card(Theme { glass: false, ..theme });
            assert_eq!(cut_of(&solid), Cut::Fade, "{name}: a pane with a colour of its own gets the fade");
            assert_eq!(cut_of(&solid.glassy()), Cut::Foot, "{name}: and the glass over it is none again");
        }
        // A look that a person has today is see-through in every scheme (`Theme::pane_is_see_through`), so it is the foot that the window draws; the fade is for a card that is whole.
        for (name, theme) in looks().iter().filter(|(_, theme)| !theme.glass) {
            assert_eq!(cut_of(theme), Cut::Foot, "{name}: a plain look's card is a part of itself, 0.74 or 0.78");
        }
        assert_eq!(Cut::Fade.height(), CUT_HEIGHT);
        assert_eq!(Cut::Foot.height(), CUT_WHOLE);
        assert_eq!(CUT_WHOLE, 72.0, "three whole lines of 24");
        assert_eq!(FOOT, 12.0, "the half line that the cut gives up");
        assert_eq!(CUT_WHOLE + FOOT, CUT_HEIGHT, "a message cut either way is as high as it was: 3.5 lines of words and the padding, 100 points");
        assert_eq!(FOOT_ROOM, S2 + FOOT);
        const { assert!(FOOT_ROOM < STRIP, "the row of Show more is a button of STRIP and stands over the third line's own leading by the difference") };
    }
}
