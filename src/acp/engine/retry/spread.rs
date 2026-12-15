//! The waits before a failed turn is sent again, moved a little from one Thread to another. The Threads of one agent that meet the same overload at the same moment (a service says it is busy to
//! all of them at once) would each wait the table's 8 s, then 16 s, then 32 s, and ask the service again in one burst at each step, which is what made it busy. A wait moved by up to a fifth
//! either way, by something that is each Thread's own (the id of its session), puts those asks apart. The move is a function of the try and the session alone: one Thread waits the same each
//! time it asks for the same try, and a test needs no random number.

use std::time::Duration;

/// How far a wait is moved, either way, as a share of it: one in this many, a fifth.
const SHARE: u64 = 5;

/// A number that is a session's own, the same for the same id in every run of the program: FNV-1a over its bytes. (`DefaultHasher` is no choice: what it makes is not promised to stay the same from
/// one version of the compiler to the next.)
pub(super) fn seed_of(session: &str) -> u64 {
    session.bytes().fold(0xcbf2_9ce4_8422_2325, |hash, byte| (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3))
}

/// `wait` moved by up to a fifth either way: the wait before the try that follows `tried` earlier ones (from 0), for the Thread whose seed is `seed`. Never less than four fifths of `wait` and
/// never more than six fifths, in whole milliseconds. Where in that span it lands comes from `seed` and `tried` alone, so another try of the same Thread lands in another place of its span.
pub(super) fn spread(wait: Duration, tried: u32, seed: u64) -> Duration {
    let ms = u64::try_from(wait.as_millis()).unwrap_or(u64::MAX);
    let room = ms / SHARE;
    let step = mixed(seed, tried) % (2 * room + 1);
    Duration::from_millis((ms - room).saturating_add(step))
}

/// The finish of SplitMix64 over the seed and the try: a number whose every bit differs when either differs, so that the ids of two sessions that are alike (`s1`, `s2`) are far apart in their spans.
fn mixed(seed: u64, tried: u32) -> u64 {
    let mut z = seed.wrapping_add((u64::from(tried) + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15));
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

#[cfg(test)]
mod tests {
    use super::super::{TRIES, WAITS};
    use super::*;
    use std::collections::BTreeSet;

    /// The ids of `count` sessions, written as an agent writes them: alike, and ending in a number.
    fn sessions(count: usize) -> Vec<String> {
        (0..count).map(|n| format!("session-{n}")).collect()
    }

    /// The least and the most that the table's wait before the try `tried` may become: four fifths and six fifths of it.
    fn span(tried: u32) -> (Duration, Duration) {
        let wait = WAITS[tried as usize];
        (wait * 4 / 5, wait * 6 / 5)
    }

    #[test]
    fn the_seed_of_a_session_is_fnv_1a_whatever_the_compiler_and_the_run() {
        // The published test values of 64-bit FNV-1a, so that the same id is the same number in every build and the next.
        assert_eq!(seed_of(""), 0xcbf2_9ce4_8422_2325);
        assert_eq!(seed_of("a"), 0xaf63_dc4c_8601_ec8c);
        assert_eq!(seed_of("foobar"), 0x8594_4171_f739_67e8);
    }

    #[test]
    fn ids_that_differ_by_one_letter_are_other_seeds() {
        let seeds: BTreeSet<u64> = sessions(100).iter().map(|id| seed_of(id)).collect();
        assert_eq!(seeds.len(), 100, "no two of a hundred alike ids share a seed");
    }

    #[test]
    fn a_wait_is_moved_by_a_fifth_at_the_most_either_way_for_every_try_and_every_seed() {
        let mut seeds: Vec<u64> = sessions(2000).iter().map(|id| seed_of(id)).collect();
        seeds.extend([0, 1, 2, u64::MAX, u64::MAX - 1, 0x8000_0000_0000_0000, 0xdead_beef]);
        for tried in 0..TRIES {
            let (least, most) = span(tried);
            for &seed in &seeds {
                let moved = spread(WAITS[tried as usize], tried, seed);
                assert!(least <= moved && moved <= most, "try {tried}, seed {seed:#x}: {moved:?} is not between {least:?} and {most:?}");
            }
        }
    }

    #[test]
    fn the_moves_go_both_ways_and_reach_near_both_ends_of_the_span() {
        let seeds: Vec<u64> = sessions(5000).iter().map(|id| seed_of(id)).collect();
        for tried in 0..TRIES {
            let (least, most) = span(tried);
            let table = WAITS[tried as usize];
            let moved: Vec<Duration> = seeds.iter().map(|&seed| spread(table, tried, seed)).collect();
            let (shorter, longer) = (moved.iter().filter(|wait| **wait < table).count(), moved.iter().filter(|wait| **wait > table).count());
            // A fair coin over five thousand ids lands within a few of a hundredth of the half; these bounds are wide.
            assert!(shorter > seeds.len() * 4 / 10 && longer > seeds.len() * 4 / 10, "try {tried}: {shorter} shorter and {longer} longer of {}", seeds.len());
            let tenth = (most - least) / 10;
            assert!(moved.iter().any(|wait| *wait < least + tenth), "try {tried}: some wait is in the first tenth of the span");
            assert!(moved.iter().any(|wait| *wait > most - tenth), "try {tried}: some wait is in the last tenth of the span");
        }
    }

    #[test]
    fn one_thread_waits_the_same_each_time_it_asks_for_the_same_try() {
        for id in sessions(50) {
            let seed = seed_of(&id);
            for tried in 0..TRIES {
                assert_eq!(spread(WAITS[tried as usize], tried, seed), spread(WAITS[tried as usize], tried, seed), "{id}, try {tried}");
            }
        }
    }

    #[test]
    fn threads_of_one_agent_that_failed_together_do_not_wait_in_step() {
        for tried in 0..TRIES {
            let waits: BTreeSet<Duration> = sessions(40).iter().map(|id| spread(WAITS[tried as usize], tried, seed_of(id))).collect();
            // Forty ids over thousands of milliseconds: a few may meet, most do not.
            assert!(waits.len() >= 30, "try {tried}: forty Threads wait {} different times", waits.len());
        }
    }

    #[test]
    fn the_tries_of_one_thread_do_not_all_land_in_the_same_place_of_their_spans() {
        // Where in its span a wait is, from nothing (the least) to one (the most): a Thread that is always early or always late in its spans would still keep its asks apart from the others', but a
        // move that is one number for every try is not what is meant.
        let place = |tried: u32, seed: u64| {
            let (least, most) = span(tried);
            (spread(WAITS[tried as usize], tried, seed) - least).as_secs_f64() / (most - least).as_secs_f64()
        };
        let apart = sessions(200).iter().filter(|id| (place(0, seed_of(id)) - place(1, seed_of(id))).abs() > 0.01).count();
        assert!(apart >= 180, "only {apart} of 200 Threads are in another place of the span for their second try");
    }

    #[test]
    fn no_wait_stays_no_wait_and_a_huge_one_does_not_fail() {
        assert_eq!(spread(Duration::ZERO, 0, 12345), Duration::ZERO);
        assert_eq!(spread(Duration::from_millis(4), 0, u64::MAX), Duration::from_millis(4), "less than five milliseconds has no fifth to move by");
        let long = Duration::from_secs(u64::MAX / 1000);
        assert!(spread(long, 2, 99) >= long * 4 / 5);
    }
}
