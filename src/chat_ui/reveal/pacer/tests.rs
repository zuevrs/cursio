//! The pacer against the shapes in which an agent's words arrive, as tables: what is shown never passes what came or goes back, a wall is spread
//! at one speed and a stream is not held back, the end of a turn shows what is left in time, a stop in a word waits for it, and the steps are
//! bounded. Nothing here opens a window.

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

/// Three words of a fast agent every 30 ms: 600 characters a second.
fn steady() -> Profile {
    vec![(30, 18); 240]
}

/// A token at a time, 25 ms apart.
fn tokens() -> Profile {
    vec![(25, 4); 400]
}

/// A clause of two lines every 600 ms, as the agents that stream by the sentence do.
fn chunks() -> Profile {
    vec![(600, 120); 14]
}

fn paragraphs() -> Profile {
    vec![(1500, 600); 12]
}

fn wall() -> Profile {
    vec![(0, 4000)]
}

/// A short run, a silence of two seconds, and a wall of forty lines in eight pieces within 100 ms.
fn pause_then_wall() -> Profile {
    let mut profile: Profile = vec![(25, 4); 60];
    profile.push((2000, 300));
    profile.extend(vec![(12, 300); 7]);
    profile.extend(vec![(25, 4); 40]);
    profile
}

/// One piece of 16,000 characters after two seconds: the agents that say a whole message at once.
fn one_piece() -> Profile {
    vec![(2000, 16_000)]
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

/// Tells the pacer that the first `chars` characters of `text` are what came, at `at`.
fn arrive(pacer: &mut Pacer, at: u64, text: &str, chars: usize) {
    pacer.arrive(at, &text[..cut::byte_of(text, chars)]);
}

/// Plays a profile at 60 Hz: a frame every 16 ms, the pieces coming at their times (between frames: the pacer is told the time of each), the
/// turn ending `end_after` ms after the last piece (never: none), and `settle` ms more of frames after that.
fn play(profile: &Profile, text: &str, end_after: Option<u64>, settle: u64) -> Vec<Sample> {
    let mut pacer = Pacer::begin(0, 0);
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
    let mut ended = false;
    while t <= last + end_after.unwrap_or(0) + settle {
        while came < pieces.len() && pieces[came].0 <= t {
            arrived = pieces[came].1;
            arrive(&mut pacer, pieces[came].0, text, arrived);
            came += 1;
        }
        if !ended && end_at.is_some_and(|end| t >= end) {
            pacer.end(end_at.unwrap_or(t));
            ended = true;
        }
        let heard = &text[..cut::byte_of(text, arrived)];
        let frame = pacer.show(t, heard);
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
    vec![
        ("steady", steady()),
        ("tokens", tokens()),
        ("chunks", chunks()),
        ("paragraphs", paragraphs()),
        ("wall", wall()),
        ("pause then wall", pause_then_wall()),
        ("one piece", one_piece()),
        ("real", real_like(70, 1)),
        ("real2", real_like(70, 2)),
    ]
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
fn a_stream_is_never_further_behind_than_the_drain_time() {
    // The reader is never made to wait for more than the time that a backlog is given, and a stream is not slower than its source on average: at every moment the
    // text that came `DRAIN_MS` and two steps ago is in view, but for the word that the stream is in the middle of.
    let limit = DRAIN_MS as u64 + 2 * STEP_MS + 16;
    for (name, profile) in all_profiles() {
        let text = prose(40_000, 9);
        let samples = play(&profile, &text, None, 4_000);
        for sample in &samples {
            let then = samples.iter().rev().find(|before| before.t + limit <= sample.t).map_or(0, |before| before.arrived);
            let heard = &text[..cut::byte_of(&text, then)];
            let whole_words = cut::snap(heard, then);
            assert!(sample.shown >= whole_words, "{name} at {} ms: {} in view, and {whole_words} came {limit} ms before", sample.t, sample.shown);
        }
    }
}

#[test]
fn a_stream_that_is_steady_is_a_fifth_of_a_second_behind_and_no_more() {
    // 600 characters a second is faster than the floor of the speed: it is shown at its own speed, a fifth of a second behind and a little for the steps.
    let text = prose(10_000, 3);
    let samples = play(&steady(), &text, Some(300), 1_000);
    let slack = SOFT_LAG_MS as u64 + 3 * STEP_MS + 16;
    for sample in &samples {
        let then = samples.iter().rev().find(|before| before.t + slack <= sample.t).map_or(0, |before| before.arrived);
        let heard = &text[..cut::byte_of(&text, then)];
        assert!(sample.shown >= cut::snap(heard, then), "at {} ms: {} in view, and {then} came {slack} ms before", sample.t, sample.shown);
    }
}

#[test]
fn a_slow_stream_is_shown_as_it_comes() {
    // A token at a time, 160 characters a second: under the floor of the speed, so it is in view in the step after it came, but for the word it is in the middle of.
    let text = prose(4_000, 5);
    let samples = play(&tokens(), &text, Some(300), 1_000);
    for sample in &samples {
        let then = samples.iter().rev().find(|before| before.t + 2 * STEP_MS + 16 <= sample.t).map_or(0, |before| before.arrived);
        let heard = &text[..cut::byte_of(&text, then)];
        assert!(sample.shown >= cut::snap(heard, then), "at {} ms: {} in view, and {then} came 100 ms before", sample.t, sample.shown);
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
    // A stream that stops inside a word holds the word's rest for `HOLD_MS` (the one frame that is asked for in such a pause is the one at the end of the hold, never sooner),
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
fn a_wall_flows_into_view_at_one_speed_and_is_over_in_the_drain_time() {
    let text = prose(6000, 17);
    let samples = play(&wall(), &text, None, 3_000);
    // Never a frame that is a large share of the wall: 4,000 characters in a second and a half is 100 in a frame of 40 ms; allow the ramp of the speed.
    let jump = largest_jump(&samples);
    assert!(jump < 4000 / 12, "a wall of 4,000 characters moved {jump} in one frame");
    let done = samples.iter().find(|s| s.shown >= 3990).map(|s| s.t).unwrap();
    assert!(done <= DRAIN_MS as u64 + 2 * STEP_MS + 16 + HOLD_MS, "it took {done} ms");
    // And it takes its time: it is not a wipe of a third of a second.
    let half = samples.iter().find(|s| s.shown >= 2000).map(|s| s.t).unwrap();
    assert!(half >= 500, "half of it was in view after {half} ms");
    // The speed of the flow is the same from a quarter of the way to three quarters of it: the largest frame is not more than twice the smallest.
    let steps: Vec<usize> = samples.windows(2).filter(|pair| pair[0].shown > 1000 && pair[1].shown < 3000).map(|pair| pair[1].shown - pair[0].shown).filter(|&n| n > 0).collect();
    let (least, most) = (steps.iter().min().copied().unwrap_or(0), steps.iter().max().copied().unwrap_or(0));
    assert!(most <= least * 2 + 12, "the flow went from {least} to {most} characters a frame");
}

#[test]
fn a_wall_after_a_pause_is_spread_and_the_pause_is_left_alone() {
    let text = prose(8000, 41);
    let samples = play(&pause_then_wall(), &text, None, 3_000);
    let jump = largest_jump(&samples);
    assert!(jump < 3000 / 10, "the wall moved {jump} in one frame");
    let quiet_from = 60 * 25 + 400;
    let quiet_to = 60 * 25 + 2000;
    let first = samples.iter().find(|s| s.t >= quiet_from).unwrap().shown;
    let mut in_pause: Vec<usize> = samples.iter().filter(|s| s.t >= quiet_from && s.t < quiet_to).map(|s| s.shown).collect();
    in_pause.dedup();
    // The only change in a pause is the word that the stream stopped in, shown whole when its wait is over: nothing else is made up.
    assert!(in_pause.len() <= 2 && in_pause.last().unwrap() - first <= cut::MOST_WORD, "something was made up in a pause: {in_pause:?}");
}

#[test]
fn the_end_of_a_turn_shows_what_is_left_within_the_flush_time() {
    for (name, profile) in all_profiles() {
        let text = prose(40_000, 19);
        let last: u64 = profile.iter().map(|&(gap, _)| gap).sum();
        for after in [0u64, 20, 77, 300] {
            let samples = play(&profile, &text, Some(after), 1_000);
            let end = last + after;
            let done = samples.iter().find(|s| s.t >= end && s.shown == s.arrived).map(|s| s.t).unwrap();
            assert!(done - end <= FLUSH_MS + 2 * STEP_MS, "{name}, the turn ended {after} ms after the last piece: all in view {} ms after the end", done - end);
        }
    }
}

#[test]
fn the_end_that_comes_while_a_wall_is_still_on_its_way_is_a_flush_and_never_a_stop() {
    // A wall of 4,000 characters, and the turn ends 60 ms after it: all is in view within the flush time, and it came in more than one frame.
    let text = prose(6000, 23);
    let samples = play(&wall(), &text, Some(60), 1_000);
    let done = samples.iter().find(|s| s.shown == s.arrived).map(|s| s.t).unwrap();
    assert!(done <= 60 + FLUSH_MS + 2 * STEP_MS, "{done}");
    let moves = samples.windows(2).filter(|pair| pair[1].shown != pair[0].shown).count();
    assert!(moves >= 4, "the flush came in {moves} frames");
}

#[test]
fn the_end_at_once_shows_all_that_came_in_the_next_step() {
    // A reader who is not looking (a window that is not shown, a list scrolled away from the end): no pace is kept for nobody.
    let text = prose(6000, 43);
    let mut pacer = Pacer::begin(0, 0);
    arrive(&mut pacer, 0, &text, 4000);
    let early = pacer.show(40, &text[..cut::byte_of(&text, 4000)]);
    assert!(early.chars < 2000);
    pacer.end_at_once(100);
    let frame = pacer.show(100 + STEP_MS, &text[..cut::byte_of(&text, 4000)]);
    assert_eq!(frame.chars, 4000);
    assert_eq!(frame.next, None);
}

#[test]
fn half_a_word_waits_for_its_rest_and_does_not_flash() {
    // "hello wor" comes, and 60 ms later "ld ": "hello wor" is never in view.
    let mut pacer = Pacer::begin(0, 0);
    pacer.arrive(0, "hello wor");
    let seen: Vec<usize> = (0..4).map(|k| pacer.show(k * 16, "hello wor").chars).collect();
    assert!(seen.iter().all(|&chars| chars <= 5), "half a word flashed: {seen:?}");
    pacer.arrive(60, "hello world ");
    let at = |pacer: &mut Pacer, t| pacer.show(t, "hello world ").chars;
    assert!(at(&mut pacer, 64) >= 5, "the step after the rest came shows the whole word");
    assert_eq!(at(&mut pacer, 200), 12, "the whole of it, later");
    // The stream stops in the middle of a word: the word is in view when the hold is over.
    let mut pacer = Pacer::begin(0, 0);
    pacer.arrive(0, "hello wor");
    assert!(pacer.show(100, "hello wor").chars <= 5);
    let frame = pacer.show(HOLD_MS + STEP_MS, "hello wor");
    assert_eq!(frame.chars, 9, "the word that the stream stopped in is shown as it is after the hold");
    assert_eq!(frame.next, None);
    // Not when the turn is over: the last word is the answer's last, and it is shown at once.
    let mut pacer = Pacer::begin(0, 0);
    pacer.arrive(0, "hello wor");
    pacer.end(10);
    assert_eq!(pacer.show(10 + FLUSH_MS + 2 * STEP_MS, "hello wor").chars, 9);
}

#[test]
fn a_stop_inside_a_word_shows_the_words_before_it_and_waits_for_the_rest_of_it() {
    // "the quick brown fo" comes and the stream stops: "the quick brown" is in view and "fo" is not, however long the stop is until the hold is over.
    let text = "the quick brown fox jumps ";
    let mut pacer = Pacer::begin(0, 0);
    pacer.arrive(0, &text[..18]);
    let mut seen = Vec::new();
    for t in (0..HOLD_MS - STEP_MS).step_by(16) {
        seen.push(pacer.show(t, &text[..18]).chars);
    }
    assert!(seen.iter().all(|&chars| chars <= 15), "half a word was in view during the stop: {seen:?}");
    assert!(seen.contains(&15), "the words before the half word came into view: {seen:?}");
    // The rest of the word comes a moment later: the word is in view whole, and never as half of itself.
    pacer.arrive(400, &text[..20]);
    for t in (400..700).step_by(16) {
        let chars = pacer.show(t, &text[..20]).chars;
        assert!(chars <= 15 || chars == 19 || chars == 20, "{t} ms: {chars}, in the middle of the word 'fox'");
    }
    // A stream that really stopped is left with its last word as it is, after the hold and not before.
    let mut pacer = Pacer::begin(0, 0);
    pacer.arrive(0, &text[..18]);
    assert!(pacer.show(HOLD_MS - 2 * STEP_MS, &text[..18]).chars <= 15);
    assert_eq!(pacer.show(HOLD_MS + STEP_MS, &text[..18]).chars, 18);
}

#[test]
fn a_word_that_a_mark_ends_is_not_waited_at() {
    // "He said so." has no space after it, and a stop there is the end of a sentence (a call follows it, or a pause): its last word is in view at once and not after a hold.
    let text = "He said so.";
    for total in [11usize, 6] {
        let mut pacer = Pacer::begin(0, 0);
        pacer.arrive(0, &text[..total]);
        let whole = pacer.show(2 * STEP_MS, &text[..total]);
        if total == 11 {
            assert_eq!(whole.chars, 11, "the sentence is in view in its first steps");
            assert_eq!(whole.next, None);
        } else {
            assert!(whole.chars <= 6, "'He sai' is not a whole word");
        }
    }
    let mut pacer = Pacer::begin(0, 0);
    let long = "A first line with some words in it that ends here.";
    pacer.arrive(0, &long[..24]);
    pacer.arrive(40, long);
    let frame = pacer.show(40 + 2 * SOFT_LAG_MS as u64 + 2 * STEP_MS, long);
    assert_eq!(frame.chars, cut::chars_of(long), "the last word of the paragraph is in view when the piece is");
}

#[test]
fn the_text_does_not_stand_still_while_whole_words_wait_for_a_turn() {
    // Whole words that came and are not in view are not left waiting while the pace has time to give: the text moves at least every `STEP_MS` while a backlog is drained, and after
    // a pause it is never held longer than the due time of what came.
    let bound = DRAIN_MS as u64 + 2 * STEP_MS;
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
        let samples = play(&profile, &text, None, 4_000);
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
fn the_speed_changes_gently_and_never_by_more_than_its_limits() {
    let text = prose(40_000, 47);
    let profile = pause_then_wall();
    let mut pacer = Pacer::begin(0, 0);
    let (mut at, mut came, mut arrived) = (0u64, 0usize, 0usize);
    let mut pieces = Vec::new();
    let mut total = 0;
    for &(gap, chars) in &profile {
        at += gap;
        total += chars;
        pieces.push((at, total));
    }
    let mut last_speed = pacer.speed();
    let mut t = 0u64;
    while t < at + 3000 {
        while came < pieces.len() && pieces[came].0 <= t {
            arrived = pieces[came].1;
            arrive(&mut pacer, pieces[came].0, &text, arrived);
            came += 1;
        }
        pacer.show(t, &text[..cut::byte_of(&text, arrived)]);
        let speed = pacer.speed();
        // Only a speed that moves the text is looked at: with nothing left to show, the speed is the floor again.
        let limit = SPEED_UP.max(SPEED_DOWN) * (2 * STEP_MS) as f64 / 1000.0;
        if pacer.waiting() > 0 {
            assert!((speed - last_speed).abs() <= limit + 1.0, "at {t} ms the speed went from {last_speed} to {speed}");
        }
        last_speed = speed;
        t += 16;
    }
}

#[test]
fn a_text_that_is_not_an_extension_is_seen() {
    let mut pacer = Pacer::begin(0, 0);
    assert!(pacer.extends("anything"), "a pace that knows nothing yet takes any text");
    pacer.arrive(0, "the quick brown fox ");
    assert!(pacer.extends("the quick brown fox jumps"));
    assert!(pacer.extends("the quick brown fox "));
    assert!(!pacer.extends("the quick brown"), "a text that was cut is not an extension");
    assert!(!pacer.extends("a quick brown fox jumps over"), "another text of the same start and more is not");
    assert!(!pacer.extends(""), "an empty text is not");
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
    let mut pacer = Pacer::begin(0, 0);
    let total = cut::chars_of(&text);
    let mut sent = 0;
    for t in (0..3000).step_by(16) {
        // Pieces of 61 characters, cut where they fall: the middle of a family is where some of them end.
        while sent < total && (sent / 61) as u64 * 40 <= t {
            sent = (sent + 61).min(total);
            arrive(&mut pacer, t, &text, sent);
        }
        let heard = &text[..cut::byte_of(&text, sent)];
        let frame = pacer.show(t, heard);
        assert!(heard.is_char_boundary(frame.bytes), "at {t} ms: not a char boundary");
        assert!(cut::is_whole(heard, frame.bytes) || frame.bytes == heard.len(), "at {t} ms: the cut at byte {} tears a cluster", frame.bytes);
    }
}

#[test]
fn the_first_words_of_an_answer_are_in_view_as_they_come_and_never_nothing() {
    // A piece of some words: its first characters are in view in the frame it came in.
    let text = "one two three four five six seven eight nine ten ";
    let mut pacer = Pacer::begin(0, 0);
    pacer.arrive(0, text);
    let frame = pacer.show(0, text);
    assert!(frame.chars > 0 && frame.chars <= FIRST_CHARS, "{}", frame.chars);
    // A first piece that is the beginning of one word is shown as it is: a row is never drawn with nothing in it.
    let mut pacer = Pacer::begin(0, 0);
    pacer.arrive(0, "Thi");
    assert_eq!(pacer.show(0, "Thi").chars, 3);
    // A first piece that is a wall: the first words at once, the rest as a wall comes.
    let text = prose(6000, 37);
    let mut pacer = Pacer::begin(0, 0);
    arrive(&mut pacer, 0, &text, 4000);
    let heard = &text[..cut::byte_of(&text, 4000)];
    let first = pacer.show(0, heard).chars;
    assert!(first > 0 && first <= FIRST_CHARS, "{first}");
    assert!(pacer.show(34, heard).chars < 600, "a wall is a flow, and its first step is not the half of it");
}

#[test]
fn text_that_is_not_ascii_is_counted_in_characters_and_cut_in_bytes() {
    let text = "\u{43f}\u{440}\u{438}\u{432}\u{435}\u{442} \u{43c}\u{438}\u{440} \u{43a}\u{430}\u{43a} \u{434}\u{435}\u{43b}\u{430} ";
    let mut pacer = Pacer::begin(0, 0);
    pacer.arrive(0, text);
    let frame = pacer.show(400, text);
    assert_eq!(frame.bytes, text.len());
    assert_eq!(frame.chars, cut::chars_of(text));
    assert!(frame.bytes > frame.chars, "two bytes a letter");
}

/// The rows of a table, each a line of its own.
fn rows(n: usize) -> String {
    (0..n).map(|at| format!("| r{at:03} | {:>5} |\n", at * 7)).collect()
}

/// A few words are in view; `table` comes whole at 100 ms and the turn goes on (or ends at `end_at`): what each frame of 17 ms showed until `until`, as the time, the lines in view
/// and the characters in view.
fn lines_after_a_wall(table: &str, end_at: Option<u64>, until: u64) -> Vec<(u64, usize, usize)> {
    let head = "Here are the rows:\n\n";
    let text = format!("{head}{table}");
    let mut pacer = Pacer::begin(0, 0);
    arrive(&mut pacer, 0, &text, head.chars().count());
    let (mut out, mut ended) = (Vec::new(), false);
    let mut t = 0;
    while t <= until {
        if t == 102 {
            pacer.arrive(t, &text);
        }
        if !ended && end_at.is_some_and(|at| t >= at) {
            pacer.end(t);
            ended = true;
        }
        let heard = if t >= 102 { text.as_str() } else { &text[..head.len()] };
        let frame = pacer.show(t, heard);
        out.push((t, heard[..frame.bytes].matches('\n').count(), frame.chars));
        t += 17;
    }
    out
}

/// The most lines that one frame added after the wall came, and the time at which all of it was in view (none if it never was).
fn lines_added_and_the_time_of_all(run: &[(u64, usize, usize)], total_chars: usize) -> (usize, Option<u64>) {
    let most = run.windows(2).filter(|pair| pair[0].0 >= 102).map(|pair| pair[1].1 - pair[0].1).max().unwrap_or(0);
    (most, run.iter().find(|sample| sample.2 == total_chars).map(|sample| sample.0))
}

#[test]
fn a_table_that_comes_whole_is_let_in_a_line_to_a_step_and_is_all_in_view_in_the_drain_time() {
    let table = rows(30);
    let total = "Here are the rows:\n\n".chars().count() + table.chars().count();
    let run = lines_after_a_wall(&table, None, 4_000);
    let (most, all_at) = lines_added_and_the_time_of_all(&run, total);
    assert_eq!(most, 1, "a step lets in no more than a line of a table that is short");
    let all_at = all_at.expect("all of the table is in view");
    assert!(all_at <= 102 + DRAIN_MS as u64 + 2 * STEP_MS, "all of it is in view in the drain time, it was at {all_at} ms");
}

#[test]
fn many_lines_are_let_in_a_few_to_a_step_and_never_more_than_the_most() {
    let table = rows(400);
    let total = "Here are the rows:\n\n".chars().count() + table.chars().count();
    let run = lines_after_a_wall(&table, None, 8_000);
    let (most, all_at) = lines_added_and_the_time_of_all(&run, total);
    assert!(most > 1 && most <= MOST_BREAKS, "a long column of lines goes a few to a step, and {most} came in one");
    let all_at = all_at.expect("all of it is in view");
    let by = 102 + (400 / MOST_BREAKS as u64 + 4) * STEP_MS;
    assert!(all_at <= by, "{all_at} ms against {by} ms");
}

#[test]
fn the_end_of_a_turn_shows_a_long_column_of_lines_within_the_flush_time_whatever_the_limit_was() {
    let table = rows(200);
    let total = "Here are the rows:\n\n".chars().count() + table.chars().count();
    let run = lines_after_a_wall(&table, Some(400), 2_000);
    let shown_at_end = run.iter().rev().find(|sample| sample.0 <= 400).map_or(0, |sample| sample.2);
    assert!(shown_at_end < total, "the lines were not in view when the turn ended: the limit held them back");
    let all_at = run.iter().find(|sample| sample.2 == total).map(|sample| sample.0).expect("all of it is in view");
    assert!(all_at <= 400 + FLUSH_MS + 2 * STEP_MS, "all is in view within the flush time of the end: {all_at} ms");
    assert!(run.windows(2).all(|pair| pair[1].2 >= pair[0].2), "and nothing goes back on the way");
}

#[test]
fn a_blank_line_is_no_line_of_its_own() {
    assert_eq!(line_ends("a\nb\n\nc\n\n\nd").collect::<Vec<_>>(), vec![2, 5, 9]);
    assert_eq!(line_ends("no break at all").count(), 0);
    assert_eq!(line_ends("one\n").collect::<Vec<_>>(), vec![4]);
}

/// Sections as an agent writes them: a heading, a long paragraph, a few short lines of a list and a block of code with short lines in it.
fn sections(n: usize) -> String {
    let mut text = String::new();
    for k in 0..n {
        text.push_str(&format!("## Part {k}\n\n{}\n\n", prose(300, k as u64 + 1).trim_end()));
        for line in 0..4 {
            text.push_str(&format!("- item {k} {line}\n"));
        }
        text.push_str("\n```rust\n");
        for line in 0..6 {
            text.push_str(&format!("    let value_{k}_{line} = {line};\n"));
        }
        text.push_str("```\n\n");
    }
    text
}

#[test]
fn a_paragraph_that_follows_short_lines_is_not_let_in_by_the_debt_of_the_lines_in_one_lunge() {
    let text = sections(6);
    let chars = text.chars().count();
    let samples = play(&vec![(0, chars)], &text, None, 6_000);
    let last = samples.last().expect("a run has frames");
    assert_eq!(last.shown, chars, "all of the wall is in view in the end");
    let most = largest_jump(&samples);
    assert!(most <= LEAST_STEP + 24, "no step adds more than a step and a half of the speed (at least {LEAST_STEP}): {most}");
    let done = samples.iter().find(|sample| sample.shown == chars).map_or(u64::MAX, |sample| sample.t);
    assert!(done <= 3_200, "and the wall is in view in a moment still: {done} ms");
}
