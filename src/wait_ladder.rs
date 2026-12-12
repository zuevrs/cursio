//! The ladder of a wait of the Thread: what a person sees, and can do, as a wait gets older.
//!
//! A Thread has a few states in which nothing moves and the person can only sit: the agent is starting, a session is being read, a link to a Computer or to the server is being made again, the agent
//! is at work and says nothing. Each of them used to have its own thresholds in its own place (the start line from six seconds, the card of a session that loads with no clock at all, the pill of
//! a link that was lost with neither a clock nor a button), and a hang was a state with no word, no clock and no way out. They climb the same three rungs now:
//!
//! - from `WORD_AT` the state says its own first word (`Starting Claude Code`, `Loading the Thread`, `Reconnecting`);
//! - from `STILL_AT` a quiet second line says what is still waited for and for how long (`still waiting for Claude Code · 12s`);
//! - from `WAYS_AT` the ways out stand beside it: the ones that belong to this wait (`Wait::ways`) and no others.
//!
//! What is here is arithmetic of a duration and one table of which ways belong to which wait. It reads no clock (whoever draws is told how old the wait is), draws nothing and says no word of its
//! own: the window words each rung in its own vocabulary and draws a way as the pill that the card of a failure has (`cards::error_button`), so there is no new kind of control. A table test
//! pins every wait at every rung, so that a new wait cannot be added without a way out.
//!
//! The silence of an agent at work is counted here too (`Silence`), for the engine: when the agent has said nothing for as long as it may (`SILENT_WITHIN`, or what its card says), when `Keep waiting`
//! doubles that time, and that any sign of life begins the count again. The engine reads the clock it was told and the window reads the words that the engine tells; neither keeps a count of its own.

use std::time::Duration;

/// From how old a wait is it says its own first word. A wait that is over in less than this is no wait that a person could read, and says nothing: it is 400 ms, as long as the page of a
/// session that loads is quiet (`quiet_start::LOADING_AFTER` is this number, so that the page and the ladder have one first rung).
pub const WORD_AT: Duration = Duration::from_millis(400);
/// From how old a wait is the second line, which says what is still waited for and for how long. (The page of a session that loads takes it as the moment to say `Still opening`
/// and keeps its seconds for `WAYS_AT`: a count is shown there only beside something to do about it.)
pub const STILL_AT: Duration = Duration::from_secs(10);
/// From how old a wait are the ways out beside it.
pub const WAYS_AT: Duration = Duration::from_secs(30);

/// How long an agent at work may say nothing before the Thread says so: two minutes. A model that thinks without telling it and a stream that went dead look alike from outside, and neither is a
/// failure that the engine may act on, so the Thread says it and leaves the choice (`Stop`, `Keep waiting`, `Open in Terminal`) to the person. A card may say another number
/// (`VendorAcpQuirks::silent_within_secs`).
pub const SILENT_WITHIN: Duration = Duration::from_secs(120);
/// The longest that `Keep waiting` may make the time of the silence: an hour, as no wait of the app may stand longer than that without a word.
pub const SILENT_MOST: Duration = Duration::from_secs(60 * 60);
/// The shortest time that a card may ask for: below it a pause of a model between two words would be said as a silence.
pub const SILENT_LEAST: Duration = Duration::from_secs(30);

/// A wait that a person can sit in front of with nothing moving.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Wait {
    /// The agent's program is being started: a first start, a return to a session, a swap of the session that is open. Its age is that of the start.
    Starting,
    /// The rows of a session are being read or told again (`Loading N of M`). Its age is that of the wait for the session.
    Loading,
    /// The link to a Computer, or to the server of this one, was lost and is being made again. Its age is the time since it was lost.
    Reconnecting,
    /// The agent is at work and has said nothing for as long as it may (`Silence`). Its age is how long it has said nothing, so every rung is there when the engine says it.
    Silent,
}

/// What a person can do about a wait: the same words as the cards of the Thread that have them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Way {
    /// End what is being waited for (`Stop`): a start that is given up, a turn that is stopped.
    Stop,
    /// Go on waiting, and be told again after twice the time (`Keep waiting`).
    KeepWaiting,
    /// Ask for the same again (`Try again`): the session is read anew.
    TryAgain,
    /// Go to the agent's own screen with the same session (`Open in Terminal`).
    OpenInTerminal,
    /// Try the link now and not after the pause (`Reconnect now`).
    ReconnectNow,
}

/// What a wait is waited on, in the words of `still waiting for ...`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum For {
    /// The agent, by its name.
    Agent,
    /// The link: no name, a computer is named by the card that stands over it.
    Link,
}

impl Wait {
    /// Every wait, so that a table can walk them and a new one cannot be left out of it.
    #[cfg(test)]
    pub const ALL: [Wait; 4] = [Wait::Starting, Wait::Loading, Wait::Reconnecting, Wait::Silent];

    /// What the second line says that it is still waited for.
    pub fn waits_for(self) -> For {
        match self {
            Wait::Reconnecting => For::Link,
            Wait::Starting | Wait::Loading | Wait::Silent => For::Agent,
        }
    }

    /// The ways out of this wait, in the order they stand, and only the ones that do something here: a start has no `Keep waiting` (it has its own longer clocks), a link has no `Stop`
    /// (there is nothing that it was started for), and a silence has no `Try again` (the turn is at work, and what it was asked is not asked twice).
    pub fn ways(self) -> &'static [Way] {
        match self {
            Wait::Starting => &[Way::Stop, Way::OpenInTerminal],
            Wait::Loading => &[Way::TryAgain, Way::OpenInTerminal],
            Wait::Reconnecting => &[Way::ReconnectNow],
            Wait::Silent => &[Way::Stop, Way::KeepWaiting, Way::OpenInTerminal],
        }
    }
}

/// The second line of a wait: what it is still waited for, and the whole seconds of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Still {
    pub what: For,
    pub secs: u64,
}

/// What a wait of a given age shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rung {
    /// The state says its own first word.
    pub word: bool,
    /// The quiet second line, once the wait is old enough.
    pub still: Option<Still>,
    /// The ways out that stand beside it: none before `WAYS_AT`.
    pub ways: &'static [Way],
}

/// What a wait that is `age` old shows: the first word from `WORD_AT`, the second line from `STILL_AT`, the ways out from `WAYS_AT`.
pub fn wait_ladder(wait: Wait, age: Duration) -> Rung {
    Rung {
        word: age >= WORD_AT,
        still: (age >= STILL_AT).then(|| Still { what: wait.waits_for(), secs: age.as_secs() }),
        ways: if age >= WAYS_AT { wait.ways() } else { &[] },
    }
}

/// The clock of the silence of an agent at work. It is begun with a turn, begins again with every sign of life and with everything that excuses a silence (a call that runs, a question that waits for the person),
/// says once when the time is up, and is doubled by `Keep waiting`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Silence {
    /// When the agent last gave a sign of life, or when what excused its silence ended.
    since: Duration,
    /// How long it may say nothing before it is said.
    within: Duration,
    /// Whether it was said and has not been taken back.
    said: bool,
}

impl Silence {
    /// A clock begun at `now` that says its silence after `within`, kept between `SILENT_LEAST` and `SILENT_MOST`.
    pub fn begins(now: Duration, within: Duration) -> Silence {
        Silence { since: now, within: within.clamp(SILENT_LEAST, SILENT_MOST), said: false }
    }

    /// A sign of life, or the end of what excused the silence: the count begins again from `now`. True where the silence had been said, so that whoever was told of it is told that it is over.
    pub fn alive(&mut self, now: Duration) -> bool {
        self.since = now;
        std::mem::take(&mut self.said)
    }

    /// The whole seconds of silence, once, in the tick at which the time is up; none before, and none again until a sign of life has begun the count anew.
    pub fn due(&mut self, now: Duration) -> Option<u64> {
        let silent = now.saturating_sub(self.since);
        if self.said || silent < self.within {
            return None;
        }
        self.said = true;
        Some(silent.as_secs())
    }

    /// The seconds of silence now, where it was said and has not been taken back: what a window that comes late is told.
    pub fn said_for(&self, now: Duration) -> Option<u64> {
        self.said.then(|| now.saturating_sub(self.since).as_secs())
    }

    /// `Keep waiting`: the time is doubled (never past `SILENT_MOST`) and counted from `now`. True where the silence had been said.
    pub fn keep_waiting(&mut self, now: Duration) -> bool {
        self.within = (self.within * 2).min(SILENT_MOST);
        self.alive(now)
    }

    /// How long the agent may say nothing before it is said.
    #[cfg(test)]
    pub fn within(&self) -> Duration {
        self.within
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MS: fn(u64) -> Duration = Duration::from_millis;
    const SECS: fn(u64) -> Duration = Duration::from_secs;

    /// A row of the table below: the wait, its age, whether it says its first word, the seconds of the second line and the ways out.
    type Row = (Wait, Duration, bool, Option<u64>, &'static [Way]);

    /// Every wait at every rung: what is on screen at 0.4 s, 2 s, 10 s, 30 s and a long while after. (Mended to the new fact: the first word comes at 400 ms, as the page of a session
    /// that loads does, where it came at 300 ms and that page at 250.)
    #[test]
    fn the_ladder_of_every_wait_is_one_table() {
        let all_ways = |wait: Wait| wait.ways();
        let rows: Vec<Row> = {
            let mut rows = Vec::new();
            for wait in Wait::ALL {
                rows.push((wait, Duration::ZERO, false, None, &[][..]));
                rows.push((wait, MS(399), false, None, &[][..]));
                rows.push((wait, MS(400), true, None, &[][..]));
                rows.push((wait, SECS(2), true, None, &[][..]));
                rows.push((wait, MS(9_999), true, None, &[][..]));
                rows.push((wait, SECS(10), true, Some(10), &[][..]));
                rows.push((wait, MS(12_400), true, Some(12), &[][..]));
                rows.push((wait, MS(29_999), true, Some(29), &[][..]));
                rows.push((wait, SECS(30), true, Some(30), all_ways(wait)));
                rows.push((wait, SECS(60), true, Some(60), all_ways(wait)));
                rows.push((wait, SECS(3600), true, Some(3600), all_ways(wait)));
            }
            rows
        };
        for (wait, age, word, still, ways) in rows {
            let rung = wait_ladder(wait, age);
            assert_eq!(rung.word, word, "{wait:?} at {age:?}");
            assert_eq!(rung.still.map(|still| still.secs), still, "{wait:?} at {age:?}");
            assert_eq!(rung.ways, ways, "{wait:?} at {age:?}");
            if let Some(still) = rung.still {
                assert_eq!(still.what, wait.waits_for(), "{wait:?} at {age:?}");
            }
        }
    }

    /// The point of the ladder: there is no wait that has no way out. A wait added to the list that says no way is a hang again.
    #[test]
    fn every_wait_has_a_way_out_and_each_way_once() {
        for wait in Wait::ALL {
            let ways = wait.ways();
            assert!(!ways.is_empty(), "{wait:?} has no way out");
            for (at, way) in ways.iter().enumerate() {
                assert!(!ways[..at].contains(way), "{wait:?} lists {way:?} twice");
            }
        }
    }

    #[test]
    fn the_silent_agent_is_offered_exactly_the_three_ways_of_its_card() {
        assert_eq!(Wait::Silent.ways(), [Way::Stop, Way::KeepWaiting, Way::OpenInTerminal]);
        // It is said only when it is old, so all three stand the moment it is said.
        assert_eq!(wait_ladder(Wait::Silent, SILENT_WITHIN).ways.len(), 3);
    }

    #[test]
    fn a_link_is_waited_for_and_an_agent_is_named() {
        assert_eq!(Wait::Reconnecting.waits_for(), For::Link);
        for wait in [Wait::Starting, Wait::Loading, Wait::Silent] {
            assert_eq!(wait.waits_for(), For::Agent, "{wait:?}");
        }
    }

    /// The clock of the silence: said once, at the time, never before, and begun again by a sign of life.
    #[test]
    fn silence_is_said_once_when_its_time_is_up_and_not_before() {
        let mut silence = Silence::begins(SECS(5), SECS(120));
        assert_eq!(silence.due(SECS(124)), None);
        assert_eq!(silence.said_for(SECS(124)), None);
        assert_eq!(silence.due(SECS(125)), Some(120));
        assert_eq!(silence.due(SECS(126)), None, "it is said once");
        assert_eq!(silence.said_for(SECS(140)), Some(135));
        // A sign of life takes it back, and tells that it was said.
        assert!(silence.alive(SECS(141)));
        assert_eq!(silence.said_for(SECS(142)), None);
        assert!(!silence.alive(SECS(143)), "nothing was said now");
        // And the count is from the sign: the time is up 120 s after it, not after the beginning.
        assert_eq!(silence.due(SECS(262)), None);
        assert_eq!(silence.due(SECS(263)), Some(120));
    }

    #[test]
    fn keep_waiting_doubles_the_time_counts_from_now_and_stops_at_an_hour() {
        let mut silence = Silence::begins(SECS(0), SECS(120));
        assert_eq!(silence.due(SECS(120)), Some(120));
        assert!(silence.keep_waiting(SECS(130)), "it had been said");
        assert_eq!(silence.within(), SECS(240));
        assert_eq!(silence.due(SECS(369)), None);
        assert_eq!(silence.due(SECS(370)), Some(240));
        for _ in 0..10 {
            silence.keep_waiting(SECS(400));
        }
        assert_eq!(silence.within(), SILENT_MOST, "never past an hour");
        assert!(!silence.keep_waiting(SECS(401)), "nothing was said now");
    }

    #[test]
    fn a_card_may_not_ask_for_a_time_that_would_say_a_pause_as_a_silence() {
        assert_eq!(Silence::begins(SECS(0), SECS(1)).within(), SILENT_LEAST);
        assert_eq!(Silence::begins(SECS(0), SECS(24 * 3600)).within(), SILENT_MOST);
        assert_eq!(Silence::begins(SECS(0), SECS(300)).within(), SECS(300));
    }
}
