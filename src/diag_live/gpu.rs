//! The GPU share of the Diagnostics page (b1708; Rex's Open Diagnostics has a GPU view): of the last second, how much of the GPU each program used. The registry is read in
//! `loadmeter::gpu`; two readings a second apart give the time each program used in between, and its share is that time over the second. The shipped code reads on this Mac only:
//! another system has no registry, and says so.

use std::time::Duration;

pub use crate::loadmeter::gpu::Reading;
// Only what stands in for the registry (`stand_in`, a picture or a script) and the tests make a `Client`: the shipped program reads whole readings (`loadmeter::gpu`), and on Windows this was an unused import.
#[cfg(any(feature = "offscreen", test))]
pub use crate::loadmeter::gpu::Client;

/// How many programs a sample lists: the ones that used the most.
pub const MOST_LISTED: usize = 8;

/// One program's part of a second.
#[derive(Clone, Debug, PartialEq)]
pub struct Share {
    pub pid: u32,
    pub name: String,
    /// From 0 to 1: the time it used over the time that passed.
    pub share: f32,
}

/// How a second of the GPU was shared: the device's own number and the programs that used the most of it, the biggest first.
#[derive(Clone, Debug, PartialEq)]
pub struct Sample {
    pub busy: Option<u32>,
    pub shares: Vec<Share>,
}

/// The programs' shares between two readings. A program that is in `after` only has used all it has since it began, and is counted from the time of `before`; one that used nothing is not listed;
/// a count that went down (a program began again under the same number) is no use; and a program with more than one connection says its sum. The time between the readings must be long enough to
/// divide by, and a share is never more than the whole.
pub fn shares_between(before: &Reading, after: &Reading) -> Vec<Share> {
    let passed = after.at.saturating_duration_since(before.at);
    if passed < Duration::from_millis(100) {
        return Vec::new();
    }
    let passed = passed.as_nanos() as f64;
    let mut sums: Vec<(u32, String, u64)> = Vec::new();
    for client in &after.clients {
        let was = before.clients.iter().filter(|old| old.pid == client.pid && old.name == client.name).map(|old| old.nanos).sum::<u64>();
        let now = after.clients.iter().filter(|new| new.pid == client.pid && new.name == client.name).map(|new| new.nanos).sum::<u64>();
        let used = now.saturating_sub(was);
        if used > 0 && !sums.iter().any(|(pid, name, _)| *pid == client.pid && *name == client.name) {
            sums.push((client.pid, client.name.clone(), used));
        }
    }
    let mut shares: Vec<Share> =
        sums.into_iter().map(|(pid, name, used)| Share { pid, name, share: ((used as f64 / passed).min(1.0)) as f32 }).collect();
    shares.sort_by(|a, b| b.share.total_cmp(&a.share).then_with(|| a.pid.cmp(&b.pid)));
    shares.truncate(MOST_LISTED);
    shares
}

/// A second of the GPU, from two readings.
pub fn sample(before: &Reading, after: &Reading) -> Sample {
    Sample { busy: after.busy, shares: shares_between(before, after) }
}

/// Whether this system has a registry to ask: a Mac has, and no other system is asked.
pub fn available() -> bool {
    cfg!(target_os = "macos")
}

/// How many seconds of samples the card keeps.
pub const HISTORY: usize = 60;

/// What the card keeps of the readings: the one before (a share needs two), and the last minute of samples.
#[derive(Default)]
pub struct Trail {
    last: Option<Reading>,
    samples: std::collections::VecDeque<Sample>,
    silent: bool,
}

impl Trail {
    /// A reading came in, or none: the system said nothing, and the card says so until one comes.
    pub fn take(&mut self, now: Option<Reading>) {
        let Some(now) = now else {
            self.silent = true;
            return;
        };
        self.silent = false;
        if let Some(before) = &self.last {
            if self.samples.len() >= HISTORY {
                self.samples.pop_front();
            }
            self.samples.push_back(sample(before, &now));
        }
        self.last = Some(now);
    }

    /// The sample of the last second: none until two readings are in.
    pub fn latest(&self) -> Option<&Sample> {
        self.samples.back()
    }

    /// How busy the whole device was in each of the samples, the oldest first: none where the device did not say.
    pub fn history(&self) -> Vec<Option<u32>> {
        self.samples.iter().map(|sample| sample.busy).collect()
    }

    /// Whether the last reading was none.
    pub fn silent(&self) -> bool {
        self.silent
    }

    /// Lets everything go, as a card that is closed does.
    pub fn forget(&mut self) {
        *self = Trail::default();
    }
}

/// What a picture or a script says the GPU does: the device is `busy` percent busy, and each program uses its part of every second from `since` on.
#[cfg(feature = "offscreen")]
struct Steady {
    since: std::time::Instant,
    busy: Option<u32>,
    parts: Vec<(String, f32)>,
}

#[cfg(feature = "offscreen")]
static STAND_IN: std::sync::Mutex<Option<Steady>> = std::sync::Mutex::new(None);

/// A picture or a script says what the GPU does (a name and its part of a second, from 0 to 1, for each program), so that the page shows a GPU that is the same on every Mac and not what this
/// one happens to be doing: the readings `read` gives grow by those parts in the time that really passes between them, so a share comes out as the part that was said whatever the pace of the ticks.
/// The shipped program has no such door.
#[cfg(feature = "offscreen")]
pub fn stand_in(busy: Option<u32>, parts: Vec<(String, f32)>) {
    *STAND_IN.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(Steady { since: std::time::Instant::now(), busy, parts });
}

/// The registry as it stands now; none where there is none to ask or it says nothing.
pub fn read() -> Option<Reading> {
    #[cfg(feature = "offscreen")]
    {
        let kept = STAND_IN.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(steady) = kept.as_ref() {
            let at = std::time::Instant::now();
            let passed = at.saturating_duration_since(steady.since).as_nanos() as f64;
            let clients = steady.parts.iter().enumerate().map(|(place, (name, part))| Client { pid: 100 + place as u32, name: name.clone(), nanos: (passed * f64::from(*part)) as u64 }).collect();
            return Some(Reading { at, busy: steady.busy, clients });
        }
    }
    crate::loadmeter::gpu::read()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    fn client(pid: u32, name: &str, nanos: u64) -> Client {
        Client { pid, name: name.to_string(), nanos }
    }

    fn reading(at: Instant, clients: Vec<Client>) -> Reading {
        Reading { at, busy: Some(30), clients }
    }

    #[test]
    fn a_share_is_the_gpu_time_a_program_used_over_the_time_that_passed() {
        let start = Instant::now();
        let before = reading(start, vec![client(1, "a", 1_000_000_000), client(2, "b", 0)]);
        let after = reading(start + Duration::from_secs(1), vec![client(1, "a", 1_500_000_000), client(2, "b", 250_000_000)]);
        let shares = shares_between(&before, &after);
        assert_eq!(shares.len(), 2);
        assert_eq!((shares[0].pid, shares[0].name.as_str()), (1, "a"), "the biggest first");
        assert!((shares[0].share - 0.5).abs() < 0.001, "{}", shares[0].share);
        assert!((shares[1].share - 0.25).abs() < 0.001, "{}", shares[1].share);
    }

    #[test]
    fn a_program_that_used_nothing_a_count_that_went_down_and_a_share_over_the_whole_are_handled() {
        let start = Instant::now();
        let before = reading(start, vec![client(1, "idle", 5), client(2, "again", 9_000_000_000), client(3, "busy", 0)]);
        let after = reading(start + Duration::from_secs(1), vec![client(1, "idle", 5), client(2, "again", 100), client(3, "busy", 4_000_000_000)]);
        let shares = shares_between(&before, &after);
        assert_eq!(shares.len(), 1, "a program that used nothing and one whose count went down are not listed: {shares:?}");
        assert_eq!(shares[0].name, "busy");
        assert_eq!(shares[0].share, 1.0, "four seconds of work in one second is the whole GPU, not four times it");
    }

    #[test]
    fn a_program_that_is_new_is_counted_from_the_first_reading_and_one_with_two_connections_says_its_sum() {
        let start = Instant::now();
        let before = reading(start, vec![client(1, "two", 100), client(1, "two", 200)]);
        let after = reading(start + Duration::from_secs(2), vec![client(1, "two", 100_000_100), client(1, "two", 200), client(9, "new", 500_000_000)]);
        let shares = shares_between(&before, &after);
        assert_eq!(shares.len(), 2);
        let two = shares.iter().find(|share| share.pid == 1).expect("two");
        assert!((two.share - 0.05).abs() < 0.001, "one connection used 0.1 s of 2 s: {}", two.share);
        let new = shares.iter().find(|share| share.pid == 9).expect("new");
        assert!((new.share - 0.25).abs() < 0.001, "{}", new.share);
    }

    #[test]
    fn no_time_between_two_readings_gives_no_shares_and_a_clock_that_went_back_gives_none_either() {
        let start = Instant::now();
        let before = reading(start, vec![client(1, "a", 0)]);
        let same = reading(start, vec![client(1, "a", 999)]);
        assert!(shares_between(&before, &same).is_empty());
        let earlier = reading(start, vec![client(1, "a", 999)]);
        assert!(shares_between(&reading(start + Duration::from_secs(1), vec![]), &earlier).is_empty());
    }

    #[test]
    fn a_sample_lists_the_most_listed_programs_and_keeps_the_device_number() {
        let start = Instant::now();
        let many: Vec<Client> = (1..=12).map(|pid| client(pid, &format!("p{pid}"), 0)).collect();
        let used: Vec<Client> = (1..=12).map(|pid| client(pid, &format!("p{pid}"), pid as u64 * 10_000_000)).collect();
        let sampled = sample(&reading(start, many), &reading(start + Duration::from_secs(1), used));
        assert_eq!(sampled.busy, Some(30));
        assert_eq!(sampled.shares.len(), MOST_LISTED);
        assert_eq!(sampled.shares[0].pid, 12, "the biggest first");
        assert!(sampled.shares.windows(2).all(|pair| pair[0].share >= pair[1].share));
    }

    #[test]
    fn the_trail_needs_two_readings_for_a_sample_and_keeps_the_last_minute() {
        let start = Instant::now();
        let mut trail = Trail::default();
        trail.take(Some(reading(start, vec![client(1, "a", 0)])));
        assert!(trail.latest().is_none(), "one reading is no second");
        for second in 1..=(HISTORY as u64 + 5) {
            trail.take(Some(reading(start + Duration::from_secs(second), vec![client(1, "a", second * 100_000_000)])));
        }
        assert_eq!(trail.history().len(), HISTORY, "a minute is kept");
        let latest = trail.latest().expect("a sample");
        assert_eq!(latest.shares.len(), 1);
        assert!((latest.shares[0].share - 0.1).abs() < 0.001, "{}", latest.shares[0].share);
    }

    #[test]
    fn a_trail_that_was_told_nothing_says_so_until_a_reading_comes_and_forgets_all_when_let_go() {
        let start = Instant::now();
        let mut trail = Trail::default();
        trail.take(None);
        assert!(trail.silent() && trail.latest().is_none());
        trail.take(Some(reading(start, vec![])));
        assert!(!trail.silent());
        trail.take(Some(reading(start + Duration::from_secs(1), vec![])));
        assert!(trail.latest().is_some());
        trail.forget();
        assert!(trail.latest().is_none() && !trail.silent() && trail.history().is_empty());
    }

    #[cfg(feature = "offscreen")]
    #[test]
    fn a_stand_in_gives_the_parts_it_was_told_whatever_the_time_between_two_readings() {
        stand_in(Some(41), vec![("Window".to_string(), 0.5), ("Term".to_string(), 0.125)]);
        let before = read().expect("a reading");
        std::thread::sleep(Duration::from_millis(150));
        let after = read().expect("a reading");
        *STAND_IN.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = None;
        let sampled = sample(&before, &after);
        assert_eq!(sampled.busy, Some(41));
        assert_eq!(sampled.shares.len(), 2);
        assert!((sampled.shares[0].share - 0.5).abs() < 0.01 && sampled.shares[0].name == "Window", "{sampled:?}");
        assert!((sampled.shares[1].share - 0.125).abs() < 0.01, "{sampled:?}");
    }

}
