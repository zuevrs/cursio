//! The listening strip over a Thread's field (b3286). While dictation is on, the card of the field has a strip over it, as Cursor's voice input has: a live chart of the
//! microphone, the words heard so far, and the buttons that end the talk (`Cancel recording`, `Stop recording`, `Send voice input`); while the last words are awaited it says
//! `Processing voice input…`, and where there was no way to listen it says `Voice input unavailable` and why. The talk itself is the window's (`voice.rs`, `dictation.rs`): this
//! only shows what is pushed to the Thread that has the keyboard (`Workspace::dictation_bar`), and a press on a button is a command of the window (`summon::Command`), as the
//! microphone's own press is.

use super::foot_card::{FootCard, Sign, Way, letters_in};
use super::thread_card;
use super::*;
use crate::dictation::{Bar, Stage};
use crate::summon::{Command, send};

/// The chart: how many bars it draws, how wide each is, how far apart two are, and how high the least and the most of them are.
const BARS: usize = 30;
pub(super) const BAR_WIDTH: f32 = 2.0;
pub(super) const BAR_GAP: f32 = 2.0;
const BAR_LEAST: f32 = 2.0;
pub(super) const BAR_MOST: f32 = 16.0;

/// How high a bar is for a level of the microphone (from 0 to 1, which `speech` has already stretched to what a voice reaches): a quiet room is still seen to move.
fn height(level: f32) -> f32 {
    BAR_LEAST + (BAR_MOST - BAR_LEAST) * level.clamp(0.0, 1.0)
}

/// The bars of the chart, `BARS` of them and oldest first: the last levels, and in front of them, while a talk is young, the least bar, so that the chart is as wide at the
/// first word as at the last and the buttons beside it do not move.
pub(super) fn chart(levels: &[f32]) -> Vec<f32> {
    chart_of(levels, BARS)
}

/// The same chart for `count` bars: the strip of a spoken conversation has a shorter one, in the same bars.
pub(super) fn chart_of(levels: &[f32], count: usize) -> Vec<f32> {
    let kept = &levels[levels.len().saturating_sub(count)..];
    let mut bars = vec![BAR_LEAST; count - kept.len()];
    bars.extend(kept.iter().map(|level| height(*level)));
    bars
}

/// How much of the card's line the words have: the card's width less the room of the mark, the chart, the ways that end the talk and the gaps between them.
fn words_room(width: f32) -> f32 {
    let around = 2.0 * thread_card::SIDE + thread_card::SIGN + thread_card::GAP + 2.0 * thread_card::ROOM;
    let chart = BARS as f32 * BAR_WIDTH + (BARS - 1) as f32 * BAR_GAP;
    let ways = 3.0 * crate::controls::ICON_BUTTON + 2.0 * thread_card::CLOSE;
    width - around - chart - 2.0 * thread_card::GAP - ways
}

/// The words heard, from as far back as `room` points of the card's line hold to their end: a person who talks wants to see the newest words, and the line cuts what has no room at its end,
/// so the oldest are the ones given up (`…` stands for them). The cut is at a space and never in a letter's accents or in a family of emoji; the count is the guess that every card makes.
pub(super) fn latest(words: &str, room: f32) -> String {
    let most = letters_in(room).max(2);
    if words.chars().count() <= most {
        return words.to_string();
    }
    let kept = crate::graphemes::tail(words, most - 1);
    let begins_a_word = words[..words.len() - kept.len()].ends_with(char::is_whitespace) || kept.starts_with(char::is_whitespace);
    let whole = if begins_a_word { kept } else { kept.split_once(char::is_whitespace).map_or(kept, |(_, rest)| rest) };
    // A last word (and the space after it) that is longer than the line has no whole word to begin at: the cut lands in it and gives up the front of it, as a talk that goes on in one long word
    // is read from its end, and the line is never a lone `…` (b4925).
    let kept = if whole.trim().is_empty() { kept } else { whole };
    format!("\u{2026}{}", kept.trim_start())
}

/// The way that lets go of the sound that a failed talk left, which is the window's `DictateCancel`.
fn discard() -> Way {
    Way::new("chat-dictation-discard", tr!("Discard"), move |_: &ClickEvent, _, _| send(Command::DictateCancel))
}

impl ChatView {
    /// The strip follows dictation: it is shown while the talk is on (or could not begin) and none when it is over. The window pushes it to the Thread that has the keyboard and
    /// to no other.
    pub fn set_dictation(&mut self, bar: Option<Bar>, cx: &mut Context<Self>) {
        if self.dictation != bar {
            #[cfg(test)]
            if bar.as_ref().is_some_and(|bar| bar.stage == Stage::Listening) {
                let options = crate::dictation::TranscriptOptions::from_voice(&config_of_the_thread().voice);
                crate::dictation::FILLER_LANGUAGE.set(options.filler_language);
            }
            self.dictation = bar;
            cx.notify();
        }
    }

    /// What the strip shows now, for a test of the window that pushes it.
    #[cfg(test)]
    pub fn dictation(&self) -> Option<&Bar> {
        self.dictation.as_ref()
    }

    /// Whether the strip stands where the row of the empty Thread (the folder and where it runs, `newroom::room_row`) stands. Where the field is in the middle of the pane there is no list
    /// over it to give the strip room, so it hangs from the top edge of the card (`render.rs`), and that is the place of the row; the card lets the desktop through on the Glass, so the chips
    /// showed through its chart and its words. While the strip is up it is the one owner of the place: the row keeps its room, so that the card does not move, and is not drawn, so that nothing of it
    /// shows and no press reaches it. It holds for every stage of the strip, a talk that could not begin included, and the row is back the moment the strip goes.
    pub(super) fn dictation_over_the_row(&self) -> bool {
        self.attach.audio.is_some() || self.dictation.is_some() || self.dictation_is_kept() || self.term_offer_stands()
    }

    /// The strip over the card while dictation is on, or nothing.
    pub(super) fn dictation_strip(&self) -> Option<AnyElement> {
        // The names of one frame: a strip that is gone leaves none of them.
        for name in [
            "chat-dictation",
            "chat-dictation-cancel",
            "chat-dictation-stop",
            "chat-dictation-send",
            "chat-dictation-chart",
            "chat-dictation-words",
            "chat-dictation-retry",
            "chat-dictation-discard",
        ] {
            crate::probe::forget_exact(name);
        }
        let bar = self.dictation.as_ref()?;
        let theme = self.theme;
        // The family's one card (`foot_card.rs`): the microphone, the chart that keeps its place, the words heard so far as its sentence, and the ways that end the talk as pictures at the right
        // (a person who talks does not read words).
        let end = |probe: &'static str, icon: &'static str, tip: &'static str, command: Command| Way::icon(probe, icon, tip, move |_: &ClickEvent, _, _| send(command));
        let card = match bar.stage {
            Stage::Listening => {
                let filtered = crate::dictation::FILLER_LANGUAGE.with_borrow(|language| language.as_deref()
                    .map(|language| crate::dictation::cleanup::strip_fillers(&bar.words, language)));
                let words = filtered.as_deref().unwrap_or(&bar.words);
                let heard = if words.is_empty() { tr!("Listening…").to_string() } else { latest(words, words_room(self.foot_width())) };
                let bars = div().flex_none().h(px(BAR_MOST)).flex().items_center().gap(px(BAR_GAP)).children(
                    chart(&bar.levels).into_iter().map(|high| div().w(px(BAR_WIDTH)).h(px(high)).flex_none().bg(dim(theme))),
                );
                // The words grow while the person talks: the ways stay where they are and the end of the sentence is cut (`one_line`), so that the card never changes its height in mid-talk.
                FootCard::new(theme, "chat-dictation", Sign::Mic, heard).one_line().title_also_named("chat-dictation-words").before(crate::probe::named(bars, || "chat-dictation-chart".to_string())).ways([
                    end("chat-dictation-cancel", assets::CLOSE, tr!("Cancel recording"), Command::DictateCancel),
                    // The stop of a recording keeps the words in the field: a check. (The one square is what stops a turn, `controls::stop_mark`.)
                    end("chat-dictation-stop", assets::CHECK, tr!("Stop recording"), Command::Dictate),
                    end("chat-dictation-send", assets::SEND, tr!("Send voice input"), Command::DictateSend),
                ])
            }
            Stage::Processing => FootCard::new(theme, "chat-dictation", Sign::Mic, tr!("Processing voice input…"))
                .one_line()
                .title_also_named("chat-dictation-words")
                .ways([end("chat-dictation-cancel", assets::CLOSE, tr!("Cancel recording"), Command::DictateCancel)]),
            Stage::Unavailable => FootCard::new(theme, "chat-dictation", Sign::Warn, tr!("Voice input unavailable"))
                .note(bar.words.clone())
                .note_named("chat-dictation-words")
                .ways([Way::new("chat-dictation-cancel", tr!("Close"), move |_: &ClickEvent, _, _| send(Command::DictateCancel))]),
            // A talk that failed and whose sound is held for a second try (`dictation::keep`): what failed, `Discard` and `Retry` the main one. `Discard` is the window's `DictateCancel`, which lets the sound go.
            Stage::Retry => FootCard::new(theme, "chat-dictation", Sign::Warn, tr!("Voice input failed"))
                .note(bar.words.clone())
                .note_named("chat-dictation-words")
                .ways([discard(), Way::new("chat-dictation-retry", tr!("Retry"), move |_: &ClickEvent, _, _| send(Command::DictateRetry)).main()]),
            Stage::Retrying => FootCard::new(theme, "chat-dictation", Sign::Working, tr!("Hearing it again on this computer\u{2026}"))
                .one_line()
                .title_also_named("chat-dictation-words")
                .ways([discard()]),
            Stage::NoRetry => FootCard::new(theme, "chat-dictation", Sign::Warn, tr!("Voice input failed"))
                .note(bar.words.clone())
                .note_named("chat-dictation-words")
                .ways([discard()]),
        };
        Some(card.width(self.foot_width()).element())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_chart_is_always_as_many_bars_and_the_last_levels_are_at_its_end() {
        assert_eq!(chart(&[]), vec![BAR_LEAST; BARS], "a talk that has not made a sound is a flat chart of the whole width");
        let young = chart(&[0.5]);
        assert_eq!(young.len(), BARS);
        assert!(young[..BARS - 1].iter().all(|bar| *bar == BAR_LEAST), "the room in front is the least bar");
        assert_eq!(young[BARS - 1], height(0.5));
        let long: Vec<f32> = (0..BARS * 3).map(|step| step as f32 / (BARS * 3) as f32).collect();
        let kept = chart(&long);
        assert_eq!(kept.len(), BARS);
        assert_eq!(kept[BARS - 1], height(long[long.len() - 1]), "the newest is last");
        assert_eq!(kept[0], height(long[long.len() - BARS]), "and the oldest of those kept is first");
    }

    #[test]
    fn a_bar_is_between_the_least_and_the_most_whatever_the_microphone_says() {
        assert_eq!(height(0.0), BAR_LEAST);
        assert_eq!(height(1.0), BAR_MOST);
        assert_eq!((height(-3.0), height(7.0)), (BAR_LEAST, BAR_MOST));
        assert!(height(0.25) < height(0.5) && height(0.5) < height(0.75), "louder is higher");
    }

    /// The words that are heard are shown from their end: what fits is kept whole, and a talk that has outgrown the line loses its oldest words, at a space, and says so with `…`.
    #[test]
    fn the_words_heard_show_their_newest_end_and_are_cut_at_a_space_and_never_in_a_letter() {
        let room = 300.0;
        let most = letters_in(room);
        assert_eq!(latest("Make the parser keep going", room), "Make the parser keep going", "words that fit are kept whole");
        let talk = "Make the parser keep going after a bad row and then add a test for the case where the file has no header row at all";
        assert!(talk.chars().count() > most);
        let shown = latest(talk, room);
        assert!(shown.starts_with('\u{2026}') && shown.chars().count() <= most, "the oldest words are given up and the line is not longer than it holds: {shown:?}");
        assert!(talk.ends_with(&shown['\u{2026}'.len_utf8()..]), "what is kept is the end of the talk: {shown:?}");
        let kept = &shown['\u{2026}'.len_utf8()..];
        assert!(!kept.starts_with(' ') && talk[..talk.len() - kept.len()].ends_with(' '), "and it begins at a word, not in the middle of one: {shown:?}");
        let one_word = "x".repeat(most * 3);
        let long_word = latest(&one_word, room);
        assert!(long_word.starts_with('\u{2026}') && long_word.chars().count() <= most, "a word that is longer than the line is cut where it must be: {long_word:?}");
        let family = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}";
        let crowd = family.repeat(most);
        let torn = latest(&crowd, room);
        let rest = &torn['\u{2026}'.len_utf8()..];
        assert!(rest.chars().count().is_multiple_of(family.chars().count()) && rest.chars().count() < most, "a family of emoji is whole or not there: {} chars", rest.chars().count());
        assert_eq!(latest("", room), "", "no words, none shown");
    }

    /// Words that take the whole line and no more are shown whole: the cut is for a talk that has outgrown it, by one letter or by many.
    #[test]
    fn words_that_just_fill_the_line_are_shown_whole_and_one_letter_more_is_cut() {
        let room = 300.0;
        let most = letters_in(room).max(2);
        let fits: String = "ab ".repeat(most).chars().take(most).collect();
        assert_eq!(fits.chars().count(), most);
        assert_eq!(latest(&fits, room), fits, "as long as the line holds");
        let over = format!("{fits}c");
        assert!(latest(&over, room).starts_with('\u{2026}'), "one letter more is cut: {:?}", latest(&over, room));
    }

    /// A talk whose last word, with the space after it, is longer than the whole line has no word to begin at: the line is that word's end, and never a lone ellipsis (b4925).
    #[test]
    fn a_last_word_that_is_longer_than_the_line_is_read_from_its_end_and_never_as_a_lone_ellipsis() {
        let room = 300.0;
        let most = letters_in(room).max(2);
        let talk = format!("so then {} ", "x".repeat(most * 2));
        let shown = latest(&talk, room);
        assert!(shown.starts_with('\u{2026}') && shown.chars().count() <= most, "cut to the line: {shown:?}");
        assert!(shown.ends_with("xx "), "what stands is the end of the word that is being said, not nothing: {shown:?}");
        assert!(shown.chars().count() > 1, "{shown:?}");
        // The same word with no space after it was cut where it had to be already.
        let open = latest(&talk[..talk.len() - 1], room);
        assert!(open.starts_with('\u{2026}') && open.ends_with('x') && open.chars().count() > 1, "{open:?}");
    }

    /// What the words have of the line is what the card has less the room of what stands with them; it is none where the card is narrower than that.
    #[test]
    fn the_words_have_what_the_chart_and_the_ways_leave_them_of_the_line() {
        let wide = words_room(780.0);
        assert!(wide > words_room(478.0) && wide < 780.0, "a wide card leaves more of the line to the words than a narrow one, and never more than the card has: {wide}");
        assert!(((wide - words_room(478.0)) - (780.0 - 478.0)).abs() < 0.5, "the room is the card's width less what stands with the words, which does not depend on the width");
        assert!(words_room(100.0) < 0.0 && letters_in(words_room(100.0)) == 0, "a card with no room shows no letters, and never a number below zero");
    }
}
