//! The governor against the profiles of a stream, as tables: what is shown never passes what came or goes back, it ends in time, it catches
//! up as measured, it asks for no frame when all is shown and its steps are bounded. Nothing here opens a window.

use super::*;
use crate::chat_ui::reveal::cut;

/// A text of words of 2 to 9 letters, with the odd comma and full stop and a paragraph now and then, of at least `n` characters. The words are
/// made up here: no text of a real log is used or kept.
fn prose(n: usize, seed: u64) -> String {
    let mut state = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
    let mut next = move || {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (state >> 33) as usize
    };
    let mut text = String::new();
    let mut words = 0;
    while text.chars().count() < n {
        let len = 2 + next() % 8;
        for at in 0..len {
            text.push((b'a' + ((next() + at) % 26) as u8) as char);
        }
        words += 1;
        match next() % 17 {
            0 => text.push_str(". "),
            1 => text.push_str(", "),
            _ => text.push(' '),
        }
        if words % 60 == 59 {
            text.push_str("\n\n");
        }
    }
    text
}

/// The pieces of a stream: the time since the one before, in milliseconds, and the characters.
type Profile = Vec<(u64, usize)>;

fn steady() -> Profile {
    // Three words of a fast agent every 30 ms.
    vec![(30, 18); 240]
}

fn paragraphs() -> Profile {
    vec![(1500, 600); 12]
}

fn wall() -> Profile {
    vec![(0, 4000)]
}

/// Points of the distribution of a thing: the share of pieces that are this small or smaller, and its value. They are the numbers of
/// `measure/arrivals.tsv` (400 logs, 1.6 million bursts).
fn quantile(table: &[(f64, f64)], at: f64) -> f64 {
    for pair in table.windows(2) {
        let ((p0, v0), (p1, v1)) = (pair[0], pair[1]);
        if at <= p1 {
            return v0 + (v1 - v0) * ((at - p0) / (p1 - p0));
        }
    }
    table.last().map_or(0.0, |last| last.1)
}

const SIZES: &[(f64, f64)] =
    &[(0.0, 1.0), (0.1, 4.0), (0.25, 9.0), (0.5, 18.0), (0.75, 40.0), (0.9, 93.0), (0.95, 150.0), (0.99, 300.0), (0.999, 520.0), (1.0, 520.0)];
const GAPS: &[(f64, f64)] = &[(0.0, 1.0), (0.25, 16.0), (0.5, 48.0), (0.75, 150.0), (0.842, 250.0), (0.9, 409.0), (0.95, 900.0), (0.99, 3500.0), (1.0, 3500.0)];

/// A stream that is as the logs say, of at least `seconds`: a pseudo-random draw from the table of sizes and the table of gaps.
fn real_like(seconds: u64, seed: u64) -> Profile {
    let mut state = seed.wrapping_mul(2862933555777941757).wrapping_add(3037000493);
    let mut draw = move || {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((state >> 11) as f64) / ((1u64 << 53) as f64)
    };
    let (mut total, mut out) = (0, Vec::new());
    while total < seconds * 1000 {
        let gap = quantile(GAPS, draw()) as u64;
        let size = quantile(SIZES, draw()).round().max(1.0) as usize;
        total += gap;
        out.push((gap, size));
    }
    out
}

/// What a frame showed.
#[derive(Clone, Copy, Debug)]
struct Sample {
    t: u64,
    arrived: usize,
    shown: usize,
    next: Option<u64>,
}

/// Plays a profile at 60 Hz: a frame every 16 ms, the pieces coming at their times (between frames: the governor is told the time of each),
/// the turn ending `end_after` ms after the last piece (never: none), and `settle` ms more of frames after that.
fn play(profile: &Profile, text: &str, end_after: Option<u64>, settle: u64) -> Vec<Sample> {
    let mut gov = Governor::begin(0, 0);
    let mut at = 0;
    let mut pieces = Vec::new();
    let mut total = 0;
    for &(gap, chars) in profile {
        at += gap;
        total += chars;
        pieces.push((at, total.min(cut::chars_of(text))));
    }
    let last = at;
    let end_at = end_after.map(|after| last + after);
    let (mut out, mut came, mut t) = (Vec::new(), 0, 0u64);
    let mut arrived = 0;
    while t <= last + end_after.unwrap_or(0) + settle {
        while came < pieces.len() && pieces[came].0 <= t {
            arrived = pieces[came].1;
            gov.arrive(pieces[came].0, arrived);
            came += 1;
        }
        if end_at.is_some_and(|end| t >= end) {
            gov.end(end_at.unwrap_or(t));
        }
        let heard = &text[..cut::byte_of(text, arrived)];
        let frame = gov.show(t, heard);
        out.push(Sample { t, arrived, shown: frame.chars, next: frame.next });
        t += 16;
    }
    out
}

/// The most that one frame added to what was shown.
fn largest_jump(samples: &[Sample]) -> usize {
    samples.windows(2).map(|pair| pair[1].shown - pair[0].shown).max().unwrap_or(0)
}

/// How many frames in a second of the run changed what is shown, at most.
fn most_changes_in_a_second(samples: &[Sample]) -> usize {
    let changed: Vec<u64> = samples.windows(2).filter(|pair| pair[1].shown != pair[0].shown).map(|pair| pair[1].t).collect();
    changed.iter().map(|&from| changed.iter().filter(|&&at| at >= from && at < from + 1000).count()).max().unwrap_or(0)
}

fn all_profiles() -> Vec<(&'static str, Profile)> {
    vec![("steady", steady()), ("paragraphs", paragraphs()), ("wall", wall()), ("real", real_like(70, 1)), ("real2", real_like(70, 2))]
}

#[test]
fn what_is_shown_never_passes_what_came_and_never_goes_back() {
    for (name, profile) in all_profiles() {
        let text = prose(40_000, 7);
        let samples = play(&profile, &text, Some(500), 2_000);
        let mut last = 0;
        for sample in &samples {
            assert!(sample.shown <= sample.arrived, "{name} at {} ms: shown {} past arrived {}", sample.t, sample.shown, sample.arrived);
            assert!(sample.shown >= last, "{name} at {} ms: went back from {last} to {}", sample.t, sample.shown);
            last = sample.shown;
        }
        let end = samples.last().unwrap();
        assert_eq!(end.shown, end.arrived, "{name}: all of it is in view at the end");
    }
}

#[test]
fn a_stream_that_is_steady_is_not_held_back() {
    let text = prose(10_000, 3);
    let samples = play(&steady(), &text, Some(300), 1_000);
    for sample in &samples {
        // What came 100 ms ago is in view, but for the word that the stream is in the middle of.
        let then = samples.iter().rev().find(|before| before.t + 100 <= sample.t).map_or(0, |before| before.arrived);
        assert!(sample.shown + 10 >= then, "at {} ms: {} in view, and {then} came 100 ms before", sample.t, sample.shown);
    }
}

#[test]
fn what_is_shown_changes_at_most_thirty_times_a_second() {
    for (name, profile) in all_profiles() {
        let text = prose(40_000, 5);
        let samples = play(&profile, &text, Some(500), 2_000);
        let most = most_changes_in_a_second(&samples);
        assert!(most <= 30, "{name}: {most} changes in a second");
    }
}

#[test]
fn a_pause_is_a_pause_and_asks_for_no_frame() {
    let text = prose(10_000, 11);
    // A burst, two seconds of nothing, a burst.
    let mut profile: Profile = vec![(30, 18); 10];
    profile.push((2000, 18));
    profile.extend(vec![(30, 18); 10]);
    let samples = play(&profile, &text, None, 500);
    let gap_from = 10 * 30 + 400;
    let gap_to = 10 * 30 + 2000;
    let quiet: Vec<&Sample> = samples.iter().filter(|s| s.t >= gap_from && s.t < gap_to).collect();
    assert!(quiet.len() > 80);
    // MENDED to the new fact: a stream that stops inside a word holds the word's rest for `HOLD_MS` (the one frame that is asked for in such a pause is the one at the end of the hold, never sooner),
    // and then shows the word as it is; a stream that stops at the end of a word asks for nothing at all.
    let heard = &text[..cut::byte_of(&text, 10 * 18)];
    let held_until = if cut::may_go_on(heard) { Some((10 * 30 + HOLD_MS).div_ceil(STEP_MS) * STEP_MS) } else { None };
    let first = quiet[0].shown;
    for sample in &quiet {
        let holding = held_until.is_some_and(|until| sample.t < until);
        if holding || held_until.is_none() {
            assert_eq!(sample.shown, first, "at {} ms: something was shown in a pause", sample.t);
        }
        let asked = if holding { held_until } else { None };
        assert_eq!(sample.next, asked, "at {} ms: a frame is asked for in a pause", sample.t);
    }
}

#[test]
fn a_piece_comes_into_view_in_the_time_of_its_size_and_a_step() {
    for size in [10usize, 23, 24, 50, 93, 140, 210, 301, 517, 4000] {
        let text = prose(6000, 13);
        // After a first piece, which is in view as it comes (`FIRST_CHARS`).
        let samples = play(&vec![(10, 30), (90, size)], &text, None, HOLD_MS + 1_000);
        let total = 30 + size;
        let spread = (size as u64 * 1000 / SPEED).clamp(SPREAD_MIN_MS, SPREAD_MAX_MS);
        let full = samples.iter().find(|s| s.shown == total.min(s.arrived) && s.t > 100).expect("it comes into view");
        // The piece may end in a half word that waits for its rest, which is longer than a step.
        let ends_in_word = cut::may_go_on(&text[..cut::byte_of(&text, total)]);
        let allowed = spread + STEP_MS + 16 + if ends_in_word { HOLD_MS + STEP_MS } else { 0 };
        assert!(full.t - 100 <= allowed, "{size} chars: in view after {} ms, allowed {allowed}", full.t - 100);
    }
    // A small piece is in view at its first step: as quick as if it was shown as it came.
    let text = "one two three four five ".to_string();
    let samples = play(&vec![(100, 23)], &text, None, 500);
    let at = samples.iter().find(|s| s.shown > 0).map(|s| s.t).unwrap();
    assert!(at <= 100 + STEP_MS + 16, "{at}");
}

#[test]
fn a_wall_of_words_is_a_quick_wipe_and_not_a_frame() {
    let text = prose(6000, 17);
    let samples = play(&wall(), &text, None, 1_000);
    let jump = largest_jump(&samples);
    assert!(jump <= 4000 * (STEP_MS as usize + 16) / SPREAD_MAX_MS as usize + 80, "a wall of 4,000 characters moved {jump} in one frame");
    assert!(jump < 4000 / 5, "{jump}");
    let done = samples.iter().find(|s| s.shown >= 3990).map(|s| s.t).unwrap();
    assert!(done <= SPREAD_MAX_MS + STEP_MS + 16 + HOLD_MS + STEP_MS, "it took {done} ms");
}

#[test]
fn the_end_of_a_turn_shows_what_is_left_within_a_hundred_and_fifty_milliseconds() {
    for (name, profile) in all_profiles() {
        let text = prose(40_000, 19);
        let last: u64 = profile.iter().map(|&(gap, _)| gap).sum();
        for after in [0u64, 20, 77, 300] {
            let samples = play(&profile, &text, Some(after), 1_000);
            let end = last + after;
            let done = samples.iter().find(|s| s.t >= end && s.shown == s.arrived).map(|s| s.t).unwrap();
            assert!(done - end <= 150, "{name}, the turn ended {after} ms after the last piece: all in view {} ms after the end", done - end);
        }
    }
    // The end that comes while a wall is still on its way: it is in view in the hundred.
    let text = prose(6000, 23);
    let samples = play(&wall(), &text, Some(60), 1_000);
    let done = samples.iter().find(|s| s.shown == s.arrived).map(|s| s.t).unwrap();
    assert!(done <= 60 + 150, "{done}");
}

#[test]
fn half_a_word_waits_for_its_rest_and_does_not_flash() {
    // "hello wor" comes, and 60 ms later "ld ": "hello wor" is never in view.
    let mut gov = Governor::begin(0, 0);
    gov.arrive(0, 9);
    let seen: Vec<usize> = (0..4).map(|k| gov.show(k * 16, "hello wor").chars).collect();
    assert!(seen.iter().all(|&chars| chars <= 5), "half a word flashed: {seen:?}");
    gov.arrive(60, 12);
    let at = |gov: &mut Governor, t| gov.show(t, "hello world ").chars;
    assert_eq!(at(&mut gov, 64), 5, "the step after the rest came is mid-way");
    assert_eq!(at(&mut gov, 128), 12, "the whole of it, later");
    // The stream stops in the middle of a word: the word is in view when the hold is over.
    let mut gov = Governor::begin(0, 0);
    gov.arrive(0, 9);
    assert!(gov.show(100, "hello wor").chars <= 5);
    let frame = gov.show(HOLD_MS + STEP_MS, "hello wor");
    assert_eq!(frame.chars, 9, "the word that the stream stopped in is shown as it is after the hold");
    assert_eq!(frame.next, None);
    // Not when the turn is over: the last word is the answer's last, and it is shown at once.
    let mut gov = Governor::begin(0, 0);
    gov.arrive(0, 9);
    gov.end(10);
    assert_eq!(gov.show(10 + END_MS + STEP_MS, "hello wor").chars, 9);
}

#[test]
fn a_stop_inside_a_word_shows_the_words_before_it_and_waits_for_the_rest_of_it() {
    // "the quick brown fo" comes and the stream stops: "the quick brown" is in view and "fo" is not, however long the stop is until the hold is over.
    let text = "the quick brown fox jumps ";
    let mut gov = Governor::begin(0, 0);
    gov.arrive(0, 18);
    let mut seen = Vec::new();
    for t in (0..HOLD_MS - STEP_MS).step_by(16) {
        seen.push(gov.show(t, &text[..18]).chars);
    }
    assert!(seen.iter().all(|&chars| chars <= 15), "half a word was in view during the stop: {seen:?}");
    assert!(seen.iter().any(|&chars| chars == 15), "the words before the half word came into view: {seen:?}");
    // The rest of the word comes a moment later: the word is in view whole, and never as half of itself.
    gov.arrive(400, 20);
    for t in (400..700).step_by(16) {
        let chars = gov.show(t, &text[..20]).chars;
        assert!(chars <= 15 || chars == 19 || chars == 20, "{t} ms: {chars}, in the middle of the word 'fox'");
    }
    // A stream that really stopped is left with its last word as it is, after the hold and not before.
    let mut gov = Governor::begin(0, 0);
    gov.arrive(0, 18);
    assert!(gov.show(HOLD_MS - 2 * STEP_MS, &text[..18]).chars <= 15);
    assert_eq!(gov.show(HOLD_MS + STEP_MS, &text[..18]).chars, 18);
}

#[test]
fn a_word_that_a_mark_ends_is_not_waited_at() {
    // "He said so." has no space after it, and a stop there is the end of a sentence (a call follows it, or a pause): its last word is in view at once and not after a hold.
    let text = "He said so.";
    for total in [11usize, 6] {
        let mut gov = Governor::begin(0, 0);
        gov.arrive(0, total.min(24));
        let whole = gov.show(2 * STEP_MS, &text[..total]);
        if total == 11 {
            assert_eq!(whole.chars, 11, "the sentence is in view in its first steps");
            assert_eq!(whole.next, None);
        } else {
            assert!(whole.chars <= 6, "'He sai' is not a whole word");
        }
    }
    let mut gov = Governor::begin(0, 0);
    gov.arrive(0, 24);
    let long = "A first line with some words in it that ends here.";
    gov.arrive(40, cut::chars_of(long));
    let frame = gov.show(40 + SPREAD_MAX_MS + 2 * STEP_MS, long);
    assert_eq!(frame.chars, cut::chars_of(long), "the last word of the paragraph is in view when the piece is");
}

#[test]
fn the_text_does_not_stand_still_while_whole_words_wait_for_a_turn() {
    // Whole words that came and are not in view are not left waiting for more than the longest spread of a piece and two steps: the pace never stops the text while there is something to show.
    let bound = SPREAD_MAX_MS + 2 * STEP_MS;
    for (name, profile) in all_profiles() {
        let text = prose(40_000, 13);
        let samples = play(&profile, &text, Some(500), 2_000);
        let mut stuck: Option<(u64, usize)> = None;
        for pair in samples.windows(2) {
            let (before, now) = (pair[0], pair[1]);
            let heard = &text[..cut::byte_of(&text, now.arrived)];
            let waiting = cut::snap(heard, now.arrived) > now.shown;
            if waiting && now.shown == before.shown {
                let (since, _) = *stuck.get_or_insert((before.t, before.shown));
                assert!(now.t - since <= bound, "{name}: the text stood at {} for {} ms with whole words waiting (came {})", now.shown, now.t - since, now.arrived);
            } else {
                stuck = None;
            }
        }
    }
}

#[test]
fn it_asks_for_a_frame_only_while_something_is_to_come() {
    let text = prose(10_000, 29);
    for (name, profile) in all_profiles() {
        let samples = play(&profile, &text, None, 3_000);
        let last = samples.last().unwrap();
        assert_eq!(last.next, None, "{name}: a frame is asked for after all is shown");
        for sample in &samples {
            if sample.next.is_none() && sample.t != last.t {
                // No frame is asked for: so nothing may come to be shown before something arrives.
                let later_change = samples.iter().filter(|s| s.t > sample.t && s.arrived == sample.arrived).any(|s| s.shown != sample.shown);
                assert!(!later_change, "{name} at {} ms: no frame is asked for and yet more is shown with nothing new", sample.t);
            }
        }
    }
}

#[test]
fn the_largest_jump_of_a_frame_in_the_real_profile_is_half_of_todays_or_less() {
    for seed in [1u64, 2, 3, 4] {
        let profile = real_like(90, seed);
        let text = prose(60_000, 31);
        let samples = play(&profile, &text, Some(300), 2_000);
        // Today a piece is in view in the frame after it came: the jump is the largest piece, or the pieces of one frame together.
        let mut today = 0;
        let mut at = 0;
        let mut frames = std::collections::BTreeMap::<u64, usize>::new();
        for &(gap, chars) in &profile {
            at += gap;
            *frames.entry(at.div_ceil(16)).or_default() += chars;
        }
        for chars in frames.values() {
            today = today.max(*chars);
        }
        let jump = largest_jump(&samples);
        assert!(jump * 2 <= today, "seed {seed}: the largest jump is {jump} and today's is {today}");
    }
}

#[test]
fn a_cut_of_a_hostile_text_is_never_torn_while_it_is_paced() {
    let family = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}\u{200D}\u{1F466}";
    let flag = "\u{1F1F7}\u{1F1FA}";
    let accents = "e\u{301}\u{302}";
    let mut text = String::new();
    for round in 0..120 {
        text.push_str(&format!("{family}{round} {flag}{flag} {accents}{accents}x \u{43f}\u{440}\u{438}\u{432}\u{435}\u{442} "));
        if round % 7 == 0 {
            text.push_str(&family.repeat(20));
            text.push(' ');
        }
    }
    let mut gov = Governor::begin(0, 0);
    let total = cut::chars_of(&text);
    let mut sent = 0;
    for t in (0..3000).step_by(16) {
        // Pieces of 61 characters, cut where they fall: the middle of a family is where some of them end.
        while sent < total && (sent / 61) as u64 * 40 <= t {
            sent = (sent + 61).min(total);
            gov.arrive(t, sent);
        }
        let heard = &text[..cut::byte_of(&text, sent)];
        let frame = gov.show(t, heard);
        assert!(heard.is_char_boundary(frame.bytes), "at {t} ms: not a char boundary");
        assert!(cut::is_whole(heard, frame.bytes) || frame.bytes == heard.len(), "at {t} ms: the cut at byte {} tears a cluster", frame.bytes);
    }
}

#[test]
fn the_first_words_of_an_answer_are_in_view_as_they_come_and_never_nothing() {
    // A piece of some words: its first characters are in view in the frame it came in.
    let text = "one two three four five six seven eight nine ten ";
    let mut gov = Governor::begin(0, 0);
    gov.arrive(0, cut::chars_of(text));
    let frame = gov.show(0, text);
    assert!(frame.chars > 0 && frame.chars <= FIRST_CHARS, "{}", frame.chars);
    // A first piece that is the beginning of one word is shown as it is: a row is never drawn with nothing in it.
    let mut gov = Governor::begin(0, 0);
    gov.arrive(0, 3);
    assert_eq!(gov.show(0, "Thi").chars, 3);
    // A first piece that is a wall: the first words at once, the rest as a wall comes.
    let text = prose(6000, 37);
    let mut gov = Governor::begin(0, 0);
    gov.arrive(0, 4000);
    let heard = &text[..cut::byte_of(&text, 4000)];
    let first = gov.show(0, heard).chars;
    assert!(first > 0 && first <= FIRST_CHARS, "{first}");
    assert!(gov.show(34, heard).chars < 1500, "a wall is a wipe, and its first step is not the half of it");
}

#[test]
fn text_that_is_not_ascii_is_counted_in_characters_and_cut_in_bytes() {
    let text = "\u{43f}\u{440}\u{438}\u{432}\u{435}\u{442} \u{43c}\u{438}\u{440} \u{43a}\u{430}\u{43a} \u{434}\u{435}\u{43b}\u{430} ";
    let mut gov = Governor::begin(0, 0);
    gov.arrive(0, cut::chars_of(text));
    let frame = gov.show(200, text);
    assert_eq!(frame.bytes, text.len());
    assert_eq!(frame.chars, cut::chars_of(text));
    assert!(frame.bytes > frame.chars, "two bytes a letter");
}

#[test]
fn a_pace_that_is_ended_at_once_shows_all_that_came_at_the_next_look_whatever_the_clock_says() {
    // A wall that is only begun to come into view: with the clock where it was, `end` shows no more than that, and `end_at_once` all of it (`fix222`).
    let text = prose(4000, 31);
    let total = cut::chars_of(&text);
    let mut gov = Governor::begin(0, 0);
    gov.arrive(0, total);
    let begun = gov.show(40, &text);
    assert!(begun.chars > 0 && begun.chars < total / 2, "{}", begun.chars);
    gov.end(40);
    let waits = gov.show(40, &text);
    assert!(waits.chars < total / 2 && waits.next.is_some(), "the end that waits for the clock shows {} of {total} when the clock does not move", waits.chars);
    gov.end_at_once();
    assert!(gov.is_ending());
    let all = gov.show(40, &text);
    assert_eq!((all.chars, all.bytes, all.next), (total, text.len(), None), "all of it, at the same time of the clock");
    // Asked first, the same; and what is shown never goes back.
    let mut gov = Governor::begin(0, 0);
    gov.arrive(0, total);
    gov.end_at_once();
    assert_eq!(gov.show(0, &text).chars, total);
    // What came is shown whole, and no more than came: half a word that the stream stopped in is not held back any more.
    let mut gov = Governor::begin(0, 0);
    gov.arrive(0, 9);
    assert!(gov.show(0, "hello wor").chars <= 5, "the half word waits for its rest");
    gov.end_at_once();
    let frame = gov.show(0, "hello wor");
    assert_eq!((frame.chars, frame.bytes, frame.next), (9, 9, None));
    // What comes after that is in view at once too: a pace that ended keeps no wait.
    gov.arrive(0, 12);
    assert_eq!(gov.show(0, "hello world ").chars, 12);
}
