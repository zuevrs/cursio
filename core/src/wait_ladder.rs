//! The ladder of a wait of the Thread: what a person sees, and can do, as a wait gets older.
//!
//! A Thread has a few states in which nothing moves and the person can only sit: the agent is starting, a session is being read, a link to a Computer or to the server is being made again, the agent
//! is at work and says nothing. Each of them used to have its own thresholds in its own place (the start line from six seconds, the card of a session that loads with no clock at all, the pill of
//! a link that was lost with neither a clock nor a button), and a hang was a state with no word, no clock and no way out. They climb the same three rungs now:
//!
//! - from `WORD_AT` the state says its own first word (`Starting Claude Code`, `Loading the Thread`, `Reconnecting`);
//! - from `STILL_AT` a quiet second line says what is still waited for and for how long (`still waiting for Claude Code · 12s`);
//! - from `Wait::ways_at` the ways out stand beside it: the ones that belong to this wait (`Wait::ways`) and no others, from `DOOR_AT` for a start and `WAYS_AT` for the rest.
//!
//! The making of a worktree for the first message of a Thread (`Wait::Making`) is the last of them: its way out, `Cancel`, stands from its first frame (the button is there as soon as the line is), and
//! its line counts its seconds from `COUNT_AT`, as the line of a start does.
//!
//! A session that is being opened is a START, and it takes the rungs that the line of a new Thread's start has: a spinner from `WORD_AT`, its first words from `SAYS_AT`, its seconds from
//! `COUNT_AT` and its way out, `Stop waiting` (and the agent's own screen beside it, for a start that is not a session), from `DOOR_AT`. The line under the field, the pill, the line over the rows and the page read
//! these constants and not numbers of their own.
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
/// From how old a wait is the second line, which says what is still waited for and for how long. (The page of a session that opens has no second line: it is a start, and a start
/// climbs the rungs below, which the line of a new Thread's start has too.)
pub const STILL_AT: Duration = Duration::from_secs(10);
/// From how old a wait are the ways out beside it (a start has its door earlier, at `DOOR_AT`).
pub const WAYS_AT: Duration = Duration::from_secs(30);

// The rungs of a START. The line under the field of a new Thread and the page of a session that opens both read them from here, so that one wait has one clock. They are told the age of
// the start (`Terminal::start_age`) and keep none of their own.
/// From how old the page of a session that opens says its first words: a spinner stands alone before it, as it does in Cursor, whose one line comes at the third second.
pub const SAYS_AT: Duration = Duration::from_secs(3);
/// From how old a start says its seconds: before it a start is only a start, and a counter that reads `2s` is noise (his A998d). An agent whose first start is a minute long has the count from
/// the first second (`chat_ui::cards::count_from_of`).
pub const COUNT_AT: Duration = Duration::from_secs(6);
/// From how old a start has its way out, `Stop waiting`: the engine ends the wait for the agent's first answers at the press (`chat::Input::StopWaiting`) and the Thread can be started again.
pub const DOOR_AT: Duration = Duration::from_secs(10);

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
    /// The agent signs itself in, in the browser, and the Thread waits for the page to be gone through (`Event::SignInByAgent`). It is a part of the start, and its age is that of the start.
    SigningIn,
    /// A worktree is being made for the first message of a Thread: git makes it, and then the project's setup runs. Its age is the time since the message was sent.
    Making,
}

/// What a person can do about a wait: the same words as the cards of the Thread that have them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Way {
    /// End the turn that is at work (`Stop`): the word of the key and of the button at the field.
    Stop,
    /// Go on waiting, and be told again after twice the time (`Keep waiting`).
    KeepWaiting,
    /// Go to the agent's own screen with the same session (`Open in Terminal`).
    OpenInTerminal,
    /// Try the link now and not after the pause (`Reconnect now`).
    ReconnectNow,
    /// Give a start up (`Stop waiting`): the first start of an agent, a session that opens, a sign-in that is waited for. It is one act with one word wherever its door stands, and `Stop` is left to what ends a
    /// turn that runs.
    StopWaiting,
    /// Stop making what was begun (`Cancel`): the button of the line of a worktree in the making. Git is let finish what it began and the setup is ended, so that no half of a worktree is left.
    Cancel,
}

/// What a wait is waited on, in the words of `still waiting for ...`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum For {
    /// The agent, by its name.
    Agent,
    /// The link: no name, a computer is named by the card that stands over it.
    Link,
    /// The worktree that is made: no name either, the line that says it stands under the field of the Thread that waits for it.
    Worktree,
}

impl Wait {
    /// Every wait, so that a table can walk them and a new one cannot be left out of it.
    #[cfg(any(test, test_support))]
    pub const ALL: [Wait; 6] = [Wait::Starting, Wait::Loading, Wait::Reconnecting, Wait::Silent, Wait::SigningIn, Wait::Making];

    /// What the second line says that it is still waited for.
    pub fn waits_for(self) -> For {
        match self {
            Wait::Reconnecting => For::Link,
            Wait::Starting | Wait::Loading | Wait::Silent | Wait::SigningIn => For::Agent,
            Wait::Making => For::Worktree,
        }
    }

    /// The ways out of this wait, in the order they stand, and only the ones that do something here: a start has no `Keep waiting` (it has its own longer clocks), a link has no `Stop`
    /// (there is nothing that it was started for), and none of them has `Try again`, which is the card's once a start is over. A start is given up with `StopWaiting` and a turn that is at
    /// work is ended with `Stop`: no wait has both, so that one act is never said with two words.
    pub fn ways(self) -> &'static [Way] {
        match self {
            Wait::Starting => &[Way::StopWaiting, Way::OpenInTerminal],
            // One door, and it is `Stop waiting`: a press of `Try again` was refused while the program that opens the session ran in front of the pane (`Terminal::resume_refusal`), so that
            // door did nothing. The press ends the wait, and the card that stands in its place has `Try again` and the agent's own screen (the Thread is over, and they work then).
            Wait::Loading => &[Way::StopWaiting],
            Wait::Reconnecting => &[Way::ReconnectNow],
            Wait::Silent => &[Way::Stop, Way::KeepWaiting, Way::OpenInTerminal],
            // The page is the person's and the terminal is offered beside it by the card of the agent (`Input::SignInAtTerminal`); what the ladder adds is the end of the wait itself, which the engine
            // takes for the stop of a start while it waits in the sign-in (`Input::Cancel`).
            Wait::SigningIn => &[Way::StopWaiting],
            // The person asked for this wait by sending the message, and the line that says it has had its `Cancel` from its first frame.
            Wait::Making => &[Way::Cancel],
        }
    }

    /// From how old the ways of this wait stand beside it: a start, and a session that opens (which is a start), have their door from `DOOR_AT` wherever their line stands (under the field of an
    /// empty Thread, in the pill over the field, or over the rows), and the other waits from `WAYS_AT`. The engine gives a start up by itself at thirty seconds, so a door that waited for the
    /// thirtieth second would come at the moment that the card of a failed start takes its place.
    pub fn ways_at(self) -> Duration {
        match self {
            Wait::Starting | Wait::Loading => DOOR_AT,
            Wait::Reconnecting | Wait::Silent | Wait::SigningIn => WAYS_AT,
            // The way out of the making of a worktree is not a rescue from a hang but the other half of the message that was sent: it stands from the first frame.
            Wait::Making => Duration::ZERO,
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
    /// The ways out that stand beside it: none before `Wait::ways_at`.
    pub ways: &'static [Way],
}

/// What a wait that is `age` old shows: the first word from `WORD_AT`, the second line from `STILL_AT`, the ways out from `Wait::ways_at` (`WAYS_AT`, and `DOOR_AT` for a session that opens).
pub fn wait_ladder(wait: Wait, age: Duration) -> Rung {
    Rung {
        word: age >= WORD_AT,
        still: (age >= STILL_AT).then(|| Still { what: wait.waits_for(), secs: age.as_secs() }),
        ways: if age >= wait.ways_at() { wait.ways() } else { &[] },
    }
}

/// How long a word that has come stays at least: as long as it took to come (`WORD_AT`). A word that comes and goes in less than that is a flash that nobody can read, and it is taken for a fault;
/// one that has stood this long has been read. A wait that goes on keeps its word for as long as it goes on, so this only ever cuts a flash (`word_stands`).
pub const WORD_HOLD: Duration = WORD_AT;

/// How much longer the first word of a wait that was over at the age `over` stays after the wait is over: the rest of `WORD_HOLD` for a wait that ended in the moments after its word came, and nothing for
/// a wait that ended before the word was due (it never came, and a wait that short says nothing) or one that went on past `WORD_AT + WORD_HOLD` (its word stood as long as it did).
pub fn word_stays_for(over: Duration) -> Duration {
    if over <= WORD_AT { Duration::ZERO } else { (WORD_AT + WORD_HOLD).saturating_sub(over) }
}

/// Whether the first word of a wait is up when the wait is `age` old, and `over` is the age at which it ended (none while it goes on): from `WORD_AT` for as long as the wait goes on, and for a wait
/// that is over for the rest of `WORD_HOLD` after the end (`word_stays_for`), so that a word is never up for less than `WORD_HOLD` and a wait too short to be read never has one. The ladder keeps no
/// clock (whoever draws is told the ages), so the caller says when the wait ended, on the clock that it counts the wait's age by.
pub fn word_stands(age: Duration, over: Option<Duration>) -> bool {
    age >= WORD_AT && over.is_none_or(|over| age < over.saturating_add(word_stays_for(over)))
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
    #[cfg(any(test, test_support))]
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
    /// that loads does, where it came at 300 ms and that page at 250. And mended again: the ways of a session that opens stand from the start's tenth second, not the thirtieth.)
    #[test]
    fn the_ladder_of_every_wait_is_one_table() {
        // The age from which the ways of a wait stand: the door of a start for a start and for a session that opens, thirty seconds for every other wait.
        // (Mended to the new fact: the making of a worktree has its way out from the first frame.)
        let ways_from = |wait: Wait| match wait {
            Wait::Starting | Wait::Loading => MS(10_000),
            Wait::Making => MS(0),
            Wait::Reconnecting | Wait::Silent | Wait::SigningIn => MS(30_000),
        };
        let all_ways = |wait: Wait, age: Duration| if age >= ways_from(wait) { wait.ways() } else { &[][..] };
        let rows: Vec<Row> = {
            let mut rows = Vec::new();
            for wait in Wait::ALL {
                rows.push((wait, Duration::ZERO, false, None, all_ways(wait, Duration::ZERO)));
                rows.push((wait, MS(399), false, None, all_ways(wait, MS(399))));
                rows.push((wait, MS(400), true, None, all_ways(wait, MS(400))));
                rows.push((wait, SECS(2), true, None, all_ways(wait, SECS(2))));
                rows.push((wait, MS(9_999), true, None, all_ways(wait, MS(9_999))));
                rows.push((wait, SECS(10), true, Some(10), all_ways(wait, SECS(10))));
                rows.push((wait, MS(12_400), true, Some(12), all_ways(wait, MS(12_400))));
                rows.push((wait, MS(29_999), true, Some(29), all_ways(wait, MS(29_999))));
                rows.push((wait, SECS(30), true, Some(30), all_ways(wait, SECS(30))));
                rows.push((wait, SECS(60), true, Some(60), all_ways(wait, SECS(60))));
                rows.push((wait, SECS(3600), true, Some(3600), all_ways(wait, SECS(3600))));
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

    /// The page of a session that opens has the start's door at the start's second, and it is the one way that does something there (mended to the new fact: the ways were `Try again`
    /// and `Open in Terminal` at thirty seconds, and the press of `Try again` was refused while the program that opens the session ran in front of the pane; and mended again: the one way is
    /// `StopWaiting`, which is where `Stop` stood, for a start is given up with its own word and `Stop` is left to a turn).
    #[test]
    fn the_page_of_a_session_that_opens_has_one_door_at_the_second_that_the_line_of_a_start_has_it() {
        assert_eq!(Wait::Loading.ways(), [Way::StopWaiting]);
        assert_eq!(DOOR_AT, SECS(10));
        assert!(wait_ladder(Wait::Loading, DOOR_AT - MS(1)).ways.is_empty(), "no door before it");
        assert_eq!(wait_ladder(Wait::Loading, DOOR_AT).ways, [Way::StopWaiting]);
        assert_eq!(wait_ladder(Wait::Loading, SECS(3600)).ways, [Way::StopWaiting], "and it stays as long as the wait does");
    }

    /// A start has one door clock wherever its line stands: the room, the pill and the line over the rows all read `wait_ladder`, and it opens the door at the tenth second, not at the thirtieth
    /// at which the engine gives the start up by itself (mended to the new fact: the line over the rows kept its Stop and `Open in Terminal` until the thirtieth second, while the line of an
    /// empty Thread had `Stop waiting` at the tenth; and mended again: the door of a start is `StopWaiting` in the line over the rows as in the others, not `Stop`).
    #[test]
    fn a_start_has_its_door_at_the_tenth_second_wherever_its_line_stands() {
        assert_eq!(Wait::Starting.ways(), [Way::StopWaiting, Way::OpenInTerminal]);
        assert_eq!(Wait::Starting.ways_at(), DOOR_AT);
        assert!(wait_ladder(Wait::Starting, DOOR_AT - MS(1)).ways.is_empty());
        assert_eq!(wait_ladder(Wait::Starting, DOOR_AT).ways, [Way::StopWaiting, Way::OpenInTerminal]);
        assert!(DOOR_AT < SECS(30), "the door is there before the engine gives the start up");
    }

    /// One act, one word: every door that gives a START up is the same way (`StopWaiting`), the door that ends a turn at work is another (`Stop`), and no wait has both. The `match` has an arm for each
    /// wait, so a wait that is added has to say which of the two it is before this compiles.
    #[test]
    fn a_start_is_given_up_with_stop_waiting_and_a_turn_at_work_is_ended_with_stop() {
        for wait in Wait::ALL {
            let is_a_start = match wait {
                Wait::Starting | Wait::Loading | Wait::SigningIn => true,
                Wait::Reconnecting | Wait::Silent | Wait::Making => false,
            };
            let ways = wait.ways();
            assert!(!(ways.contains(&Way::Stop) && ways.contains(&Way::StopWaiting)), "{wait:?} ends with two words");
            assert_eq!(ways.contains(&Way::StopWaiting), is_a_start, "{wait:?}: a start is given up with `StopWaiting` and nothing else is");
            assert!(!(is_a_start && ways.contains(&Way::Stop)), "{wait:?} is a start, and a start is not stopped like a turn");
        }
        assert!(Wait::Silent.ways().contains(&Way::Stop), "a turn that says nothing is ended with `Stop`");
    }

    /// A person meets the rungs of a start in this order: the spinner, the first words, the seconds, the door.
    #[test]
    fn the_rungs_of_a_start_climb_in_the_order_that_a_person_meets_them() {
        assert!(WORD_AT < SAYS_AT && SAYS_AT < COUNT_AT && COUNT_AT < DOOR_AT, "{WORD_AT:?} {SAYS_AT:?} {COUNT_AT:?} {DOOR_AT:?}");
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
        assert_eq!(Wait::Making.waits_for(), For::Worktree);
    }

    /// The making of a worktree has `Cancel` and nothing else, from the first frame and for as long as it goes on; it is no start (no `Stop waiting`) and no turn (no `Stop`); and the second
    /// at which its line counts is the clock of a start.
    #[test]
    fn the_making_of_a_worktree_has_cancel_from_its_first_frame_and_counts_from_the_clock_of_a_start() {
        assert_eq!(Wait::Making.ways(), [Way::Cancel]);
        assert_eq!(Wait::Making.ways_at(), Duration::ZERO);
        for age in [Duration::ZERO, MS(1), COUNT_AT, SECS(3600)] {
            assert_eq!(wait_ladder(Wait::Making, age).ways, [Way::Cancel], "{age:?}");
        }
        assert!(COUNT_AT > WORD_AT && COUNT_AT < STILL_AT, "the seconds of a line that has no second line come between its first word and the second line that the ladder gives the others");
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

    /// The word of a wait on a clock that is walked a millisecond at a time: for each age at which the wait ended (none: it goes on), the ages from which and until which the word is up (none: it is never up).
    #[test]
    fn the_word_of_a_wait_comes_at_400_ms_stays_while_the_wait_does_and_a_wait_that_ended_just_after_it_came_keeps_it_for_400_ms() {
        const FOREVER: u64 = u64::MAX;
        let table: [(Option<u64>, Option<(u64, u64)>); 13] = [
            (None, Some((400, FOREVER))),
            // Over before the word was due, or as it was due: it never came.
            (Some(0), None),
            (Some(100), None),
            (Some(399), None),
            (Some(400), None),
            // Over in the moments after it came: it has stood 400 ms before it goes.
            (Some(401), Some((400, 800))),
            (Some(500), Some((400, 800))),
            (Some(799), Some((400, 800))),
            (Some(800), Some((400, 800))),
            // Over later: it stood as long as the wait did, and not a moment more.
            (Some(801), Some((400, 801))),
            (Some(3_000), Some((400, 3_000))),
            (Some(60_000), Some((400, 60_000))),
            (Some(3_600_000), Some((400, 3_600_000))),
        ];
        assert_eq!(WORD_HOLD, MS(400));
        for (over, up) in table {
            // A wait that goes on is walked to a minute: the word is up at every step of it.
            let walk = over.map_or(60_000, |over| (over + 2_000).min(3_602_000));
            let step = if walk > 100_000 { 7 } else { 1 };
            for age in (0..=walk).step_by(step) {
                let expected = up.is_some_and(|(from, until)| age >= from && age < until);
                assert_eq!(word_stands(MS(age), over.map(MS)), expected, "a wait that ended at {over:?} ms, at {age} ms");
            }
        }
    }

    /// The law that the table is made of: whatever age a wait ends at, its word is up for none of the clock or for at least `WORD_HOLD` of it, in one stretch that begins at `WORD_AT`: it never flashes.
    #[test]
    fn a_word_is_never_up_for_less_than_the_hold_whatever_age_the_wait_ends_at() {
        for over in (0..4_000u64).step_by(3) {
            let ages: Vec<u64> = (0..6_000u64).filter(|age| word_stands(MS(*age), Some(MS(over)))).collect();
            let Some((first, last)) = ages.first().zip(ages.last()) else {
                assert!(over <= 400, "a wait that ended at {over} ms, after its word was due, has its word");
                continue;
            };
            assert_eq!(*first, 400, "the word comes at 400 ms (the wait ended at {over} ms)");
            assert_eq!(ages.len() as u64, last - first + 1, "one stretch and no gap (the wait ended at {over} ms)");
            assert!(ages.len() as u64 >= 400, "the word stood {} ms (the wait ended at {over} ms)", ages.len());
            assert_eq!(*last + 1, over.max(800), "it goes when the wait is over, or at the end of its hold (the wait ended at {over} ms)");
        }
    }

    #[test]
    fn what_is_left_of_the_hold_after_a_wait_is_over() {
        for (over, left) in [(0, 0), (400, 0), (401, 399), (500, 300), (799, 1), (800, 0), (801, 0), (5_000, 0)] {
            assert_eq!(word_stays_for(MS(over)), MS(left), "a wait that ended at {over} ms");
        }
    }
}
