//! A Thread whose agent has asked to be woken later is not let go of (`asleep.rs`, `busy`). Claude Code makes its `/loop` and its session crons with tools that the agent calls:
//! `ScheduleWakeup` (one turn, after a delay that the agent chooses; a loop that sets its own pace asks again at the end of each turn), `CronCreate` (a job that repeats, or one that
//! fires once) and `CronDelete`. What they make lives in the program that was asked, so a program that is let go of takes it along, and the turn that it was to begin never comes. What the
//! engine learns of them from the calls, as the adapter says them, is therefore a reason to stay: a wakeup until it is due and has had its grace, a job until the agent deletes it or Claude
//! Code lets it go, and all of it until the connection ends (`initialize`: a new program has none of the old one's).
//!
//! Whether a firing begins the quiet time again is the window's (`workspace/asleep_watch.rs`, `Watch::see`): a firing is a turn, it is told in the Thread, and what is told begins the quiet
//! time again. It is between two firings that this stands in: a loop that wakes every hour is quiet for longer than the half hour that a Thread waits for, and only the engine knows what the
//! agent has asked of itself.
//!
//! The names are the ones that Claude Code gives its tools, read from the adapter's own word for the call (`dialect::tool_name_of`) and, failing that, from the title of a call that has no
//! kind. Little is read of the rest: a number of seconds, whether a job repeats, an id. A word that is not what was expected makes the call one that is waited for by the most that is
//! believed, and a stranger's calls keep no more than `MOST_JOBS` jobs and `MOST_CALLS` calls in flight.
//!
//! Grok's `/loop` is a schedule that lives in the program too, and it makes no call that is read here: each fire of it is a NOTICE, and the helper that the fire runs is told right after it. The
//! engine keeps the session that a fire was told on until that helper begins (`Wakeups::note_fire`), and a helper that the card says is such a turn (`is_scheduled_turn`) and that begins on
//! that session is the fire's own turn and no helper of the person's: it has no row and no count. What the Thread shows of the turn is what it shows of every turn that an agent begins itself.

use super::*;

/// How long past its time a wakeup is waited for: the agent begins its turn at the time, and a turn is work that the engine sees by itself, so this is only for the adapter to say that it began.
const GRACE: Duration = Duration::from_secs(120);

/// How long a wakeup is waited for when the call does not say its delay in words that can be read: the most that the tool allows.
const MOST_DELAY: Duration = Duration::from_secs(3600);

/// The longest delay that is believed: a day. A number beyond it is a mistake or a stranger's, and is waited for no longer.
const LONGEST_DELAY: Duration = Duration::from_secs(24 * 3600);

/// How long a job that repeats stands: Claude Code lets it go by itself after a week.
const REPEATS_FOR: Duration = Duration::from_secs(7 * 24 * 3600);

/// How long a job that fires once is waited for: its time is a day and an hour of the calendar, which the engine has no clock to read, so it is waited for as long as a day.
const ONCE_FOR: Duration = Duration::from_secs(24 * 3600);

/// The most jobs that are kept: a session has no use for more, and a call beyond that is a stranger's and makes none.
const MOST_JOBS: usize = 50;

/// The most calls of these tools that are in flight at once (begun, not ended).
const MOST_CALLS: usize = 64;

/// The most of a job's result that is kept to find its id in.
const MOST_SAID: usize = 2000;

/// The most fires of the agent's own schedule that are held for the helper that each one runs: the helper is told right after its fire, so a stranger who tells a thousand fires and starts no helper is
/// kept to this many, and the oldest is let go of.
const MOST_FIRES: usize = 16;

/// The tools of the schedule that make or end something.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Tool {
    /// `ScheduleWakeup`: one turn, later.
    Wakeup,
    /// `CronCreate`: a job.
    Create,
    /// `CronDelete`: a job ends.
    Delete,
}

impl Tool {
    /// The tool that a name is, by its letters: the case and the marks between words are how an adapter or a stranger spells it, and tell one tool from another by nothing.
    fn named(name: &str) -> Option<Tool> {
        let letters: String = name.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect();
        match letters.as_str() {
            "schedulewakeup" => Some(Tool::Wakeup),
            "croncreate" => Some(Tool::Create),
            "crondelete" => Some(Tool::Delete),
            _ => None,
        }
    }

    /// The tool that an update of a call is of: by the name that the adapter gives the call, or by its title where the call has no kind of its own (a command's title is its line, and is
    /// never taken for a tool).
    fn of(update: &Value) -> Option<Tool> {
        let by_name = dialect::tool_name_of(update).and_then(|name| Tool::named(&name));
        by_name.or_else(|| {
            let kindless = text(update, "kind").is_none_or(|kind| kind == "other");
            text(update, "title").filter(|_| kindless).and_then(Tool::named)
        })
    }
}

/// What a call that ended well changed in what the agent holds, for the person to be told: a loop that repeats is a thing that goes on after the message that made it has scrolled away,
/// and nothing else of the Thread says that it is there or that it goes with the session.
#[derive(Debug, PartialEq, Eq)]
enum News {
    /// A job that repeats was made: when it fires, in the tool's own words where it said them, and whether it lives only as long as the session.
    LoopRuns { every: Option<String>, session_only: bool },
    /// A job that repeats and that was seen made is ended.
    LoopStopped,
}

impl News {
    /// The note of it, one plain line.
    fn words(&self) -> String {
        match self {
            News::LoopRuns { every, session_only } => {
                let when = every.as_deref().map(|every| format!(" {every}")).unwrap_or_default();
                let end = if *session_only { ", and it stops when this session ends" } else { "" };
                format!("a loop runs{when}{end}")
            }
            News::LoopStopped => "the loop was stopped".to_string(),
        }
    }
}

/// When a job fires, as the tool said it in the parentheses of its result (`Scheduled recurring job 65166f3d (Every 5 minutes). Next run: ...`): one short line, with the first letter in
/// lower case, and none where the result has no such words.
fn every_of(said: &str) -> Option<String> {
    let (before, rest) = said.split_once('(')?;
    if !before.to_ascii_lowercase().contains("job") {
        return None;
    }
    let inside = crate::wire::tidy_message(rest.split_once(')')?.0)?;
    if inside.chars().count() > 60 {
        return None;
    }
    let mut letters = inside.chars();
    let first = letters.next()?;
    let lowered = if letters.next().is_some_and(char::is_lowercase) { first.to_lowercase().chain(inside.chars().skip(1)).collect() } else { inside };
    Some(lowered)
}

/// A call of one of them that has begun and not ended.
struct Call {
    tool: Tool,
    /// What it was given, as far as the adapter has said: the first word of a call has none, and a later one has the whole.
    input: Option<Value>,
}

/// A job that the agent made.
struct Job {
    /// When, by the engine's clock.
    made: Duration,
    repeats: bool,
    /// What the tool said when it made the job (its id is in it), as far as the adapter said anything.
    said: String,
}

impl Job {
    /// How long it is waited for.
    fn stands(&self) -> Duration {
        if self.repeats { REPEATS_FOR } else { ONCE_FOR }
    }
}

/// What the engine keeps of the agent's own schedule.
#[derive(Default)]
pub(super) struct Wakeups {
    /// The calls of these tools that are in flight, by the id of the call.
    calls: HashMap<String, Call>,
    /// What the last wakeup that the agent asked for is waited for until, by the engine's clock: its time, and the grace.
    wake_until: Option<Duration>,
    /// The time of the latest wakeup that the agent asked for, by the engine's clock, with no grace: after it the turn has begun, or is about to.
    wake_due: Option<Duration>,
    jobs: Vec<Job>,
    /// The sessions that a fire of the agent's own schedule was told on and whose helper has not begun: the oldest first, one for each fire.
    fired: Vec<String>,
}

impl Wakeups {
    /// Whether something that the agent asked of itself is still to come at `now`.
    pub(super) fn pending(&self, now: Duration) -> bool {
        self.wake_until.is_some_and(|until| now < until) || self.jobs.iter().any(|job| now.saturating_sub(job.made) < job.stands())
    }

    /// Whether the agent holds something that will begin a turn of its own and has not begun it yet: a wakeup whose time has not come, or a job that repeats (until the agent ends it, or a week). This is
    /// what the window is told as the Thread idling until its next run, so it is narrower than `pending`, which only keeps the agent from being let go of: the grace after a wakeup's time is left out
    /// (the turn began, or it never will), and so is a job that fires once, whose time of day the engine does not read, so that no moment says that it is over and a moon would stay for a day after its run.
    pub(super) fn next_run(&self, now: Duration) -> bool {
        self.wake_due.is_some_and(|due| now < due) || self.jobs.iter().any(|job| job.repeats && now.saturating_sub(job.made) < job.stands())
    }

    /// What a new connection has of the old one's: nothing.
    pub(super) fn forget(&mut self) {
        *self = Wakeups::default();
    }

    /// A fire of the agent's own schedule was told on `session`: held for the helper that it runs, and no more than `MOST_FIRES` of them.
    pub(super) fn note_fire(&mut self, session: &str) {
        if self.fired.len() >= MOST_FIRES {
            self.fired.remove(0);
        }
        self.fired.push(session.to_string());
    }

    /// Whether a fire that was told on `session` is held; if it is, it is used up, for a fire is the turn of one helper only.
    pub(super) fn take_fire(&mut self, session: &str) -> bool {
        let Some(at) = self.fired.iter().position(|fired| fired == session) else {
            return false;
        };
        self.fired.remove(at);
        true
    }

    /// A call that ended well did what it was given to do; what a person is to be told of it, if anything, is returned.
    fn done(&mut self, call: Call, said: String, now: Duration) -> Option<News> {
        let input = call.input.unwrap_or(Value::Null);
        match call.tool {
            Tool::Wakeup => {
                let delay = input
                    .get("delaySeconds")
                    .and_then(Value::as_f64)
                    .filter(|secs| *secs >= 0.0)
                    .map_or(MOST_DELAY, |secs| Duration::from_secs_f64(secs.min(LONGEST_DELAY.as_secs_f64())));
                let until = now + delay + GRACE;
                // A second wakeup does not take the first back: both are to come, and the later of the two is the one that is waited for.
                self.wake_until = Some(self.wake_until.map_or(until, |was| was.max(until)));
                let due = now + delay;
                self.wake_due = Some(self.wake_due.map_or(due, |was| was.max(due)));
                None
            }
            Tool::Create => {
                if self.jobs.len() >= MOST_JOBS {
                    return None;
                }
                let repeats = input.get("recurring").and_then(Value::as_bool).unwrap_or(true);
                let news = repeats.then(|| News::LoopRuns { every: every_of(&said), session_only: said.to_ascii_lowercase().contains("session-only") });
                self.jobs.push(Job { made: now, repeats, said });
                news
            }
            Tool::Delete => {
                let id = input.get("id").and_then(Value::as_str).map(str::trim).filter(|id| !id.is_empty());
                // By the id, where the result of the job said it; a job whose result said nothing is told by its order, which is all that is left of it. A delete of an id that
                // is none of the jobs seen made ends none: the agent knows jobs that this program did not see made (an earlier day's, a helper's).
                let ended = id
                    .and_then(|id| self.jobs.iter().position(|job| job.said.contains(id)))
                    .or_else(|| self.jobs.iter().position(|job| job.said.is_empty()));
                let at = ended?;
                self.jobs.remove(at).repeats.then_some(News::LoopStopped)
            }
        }
    }
}

impl Engine {
    /// Tells the window whether the Thread is idle until its next run (`Event::NextRun`): nothing is at work or waits to be, and the agent holds a wakeup or a loop that begins a turn of its own
    /// (`Wakeups::next_run`). Said only when it changes, so the beats and the turns of a Thread that goes on are no news; asked at the end of every event, for the end of a turn, the
    /// beginning of the next and the time of a wakeup coming are what change it.
    pub(super) fn tell_next_run(&mut self, out: &mut Vec<Out>) {
        let on = self.phase == Phase::Idle && self.queue.is_empty() && self.wakeups.next_run(self.now);
        let told = matches!(self.chat.next_run, Some(chat::Event::NextRun { on: true }));
        if on != told {
            self.window(out, chat::Event::NextRun { on });
        }
    }

    /// Whether `helper`, which began with the notice `params`, is the turn that a fire of the agent's own schedule runs and no helper of the person's: the card says that its words are the schedule's
    /// (`is_scheduled_turn`) AND a fire was told on the session of the notice before it, which the helper uses up. Words that only look like the schedule's, with no fire before them, are an ordinary
    /// helper's, and so is a helper that comes for a fire that another session had. A helper that is over, a notice with no session and a card that has no such turn leave the held fires as they were.
    pub(super) fn is_scheduled_turn(&mut self, helper: &crate::acp::plan::Subagent, params: &Value) -> bool {
        if helper.status.is_over() || self.wakeups.fired.is_empty() {
            return false;
        }
        let Some(session) = params.get("sessionId").and_then(Value::as_str) else {
            return false;
        };
        if !self.vendor().is_some_and(|card| card.acp_quirks.is_scheduled_turn(&helper.description)) {
            return false;
        }
        self.wakeups.take_fire(session)
    }

    /// An update of a call: whether it is of one of the tools of the schedule, and what it adds to the word of the call so far. A call that ended well made (or ended) what it was given; one that
    /// failed made nothing. What is told again of a session that is gone back to is not now, and a Thread that no window shows has no sleep to be kept from.
    pub(super) fn learn_wakeups(&mut self, update: &Value, out: &mut Vec<Out>) {
        if !self.chat.on || self.is_replaying() {
            return;
        }
        let Some(id) = text(update, "toolCallId").filter(|id| !id.is_empty()) else {
            return;
        };
        let known = self.wakeups.calls.get(id).map(|call| call.tool);
        let Some(tool) = known.or_else(|| Tool::of(update)) else {
            return;
        };
        if known.is_none() && self.wakeups.calls.len() >= MOST_CALLS {
            return;
        }
        let call = self.wakeups.calls.entry(id.to_string()).or_insert(Call { tool, input: None });
        if let Some(input) = update.get("rawInput").filter(|input| !input.is_null() && input.as_object().is_none_or(|map| !map.is_empty())) {
            call.input = Some(input.clone());
        }
        match text(update, "status") {
            Some("completed") => {
                if let Some(call) = self.wakeups.calls.remove(id)
                    && let Some(news) = self.wakeups.done(call, said_of(update), self.now)
                {
                    self.window(out, chat::Event::Note { text: news.words(), bad: false });
                }
            }
            Some("failed") => {
                self.wakeups.calls.remove(id);
            }
            _ => {}
        }
    }
}

/// What a tool said in its result, as plain words: the text of each block of the update's content, and what is in its raw output. Where the adapter says nothing, none.
fn said_of(update: &Value) -> String {
    let mut said = String::new();
    let mut add = |piece: &str| {
        if !piece.is_empty() {
            if !said.is_empty() {
                said.push('\n');
            }
            said.push_str(piece);
        }
    };
    for block in update.get("content").and_then(Value::as_array).into_iter().flatten() {
        if let Some(words) = block.get("content").and_then(|inner| text(inner, "text")).or_else(|| text(block, "text")) {
            add(words);
        }
    }
    match update.get("rawOutput") {
        Some(Value::String(words)) => add(words),
        Some(Value::Null) | None => {}
        Some(other) => add(&other.to_string()),
    }
    bounded(said)
}

/// At most `MOST_SAID` bytes of it, ending where a letter does.
fn bounded(mut said: String) -> String {
    let mut end = said.len().min(MOST_SAID);
    while !said.is_char_boundary(end) {
        end -= 1;
    }
    said.truncate(end);
    said
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::acp::tests::{Talk, chatty};

    fn secs(seconds: u64) -> Duration {
        Duration::from_secs(seconds)
    }

    fn call(tool: Tool, input: Value) -> Call {
        Call { tool, input: Some(input) }
    }

    #[test]
    fn the_names_of_the_tools_are_read_by_their_letters_and_no_other_name_is_one() {
        for name in ["ScheduleWakeup", "schedule_wakeup", "Schedule Wakeup", "SCHEDULEWAKEUP\r"] {
            assert_eq!(Tool::named(name), Some(Tool::Wakeup), "{name:?}");
        }
        assert_eq!(Tool::named("CronCreate"), Some(Tool::Create));
        assert_eq!(Tool::named("cron-delete"), Some(Tool::Delete));
        for name in ["CronList", "Bash", "", "ScheduleWakeups", "mcp__x__CronCreate", "grep -r ScheduleWakeup src"] {
            assert_eq!(Tool::named(name), None, "{name:?}");
        }
    }

    #[test]
    fn a_title_is_the_name_of_a_call_only_where_the_call_has_no_kind_but_other() {
        let titled = |kind: Option<&str>| {
            let mut update = json!({"sessionUpdate": "tool_call", "toolCallId": "t1", "title": "ScheduleWakeup"});
            if let Some(kind) = kind {
                update["kind"] = json!(kind);
            }
            Tool::of(&update)
        };
        assert_eq!(titled(None), Some(Tool::Wakeup));
        assert_eq!(titled(Some("other")), Some(Tool::Wakeup));
        assert_eq!(titled(Some("execute")), None, "a command whose line is that word is a command");
    }

    #[test]
    fn what_a_new_connection_is_given_of_the_old_ones_is_nothing() {
        let mut wakeups = Wakeups::default();
        wakeups.done(call(Tool::Wakeup, json!({"delaySeconds": 600})), String::new(), secs(10));
        wakeups.done(call(Tool::Create, json!({"cron": "* * * * *"})), "job 1".into(), secs(10));
        assert!(wakeups.pending(secs(20)));
        wakeups.forget();
        assert!(!wakeups.pending(secs(20)));
        assert!(wakeups.calls.is_empty() && wakeups.jobs.is_empty() && wakeups.wake_until.is_none());
    }

    #[test]
    fn a_thread_that_is_greeted_by_a_new_program_has_none_of_the_wakeups_of_the_one_before() {
        let mut talk = Talk::new(Options { command: vec!["/opt/fake/claude".into(), "--acp".into()], ..chatty() });
        talk.up();
        talk.engine.wakeups.done(call(Tool::Create, json!({"cron": "* * * * *"})), "job 1".into(), secs(10));
        talk.engine.wakeups.done(call(Tool::Wakeup, json!({"delaySeconds": 600})), String::new(), secs(10));
        assert!(talk.engine.wakeups.pending(secs(20)));
        // The account was switched, the agent woke, a sign-in ended: whichever it is, the program that was asked is a new one and is greeted again.
        talk.engine.initialize(&mut Vec::new());
        assert!(!talk.engine.wakeups.pending(secs(20)), "the job and the wakeup lived in the program that is gone");
    }

    #[test]
    fn a_fire_is_held_for_the_helper_that_it_runs_and_used_up_by_it_and_a_new_connection_holds_none() {
        let mut wakeups = Wakeups::default();
        assert!(!wakeups.take_fire("s1"), "nothing was told");
        wakeups.note_fire("s1");
        wakeups.note_fire("s1");
        wakeups.note_fire("s2");
        assert!(!wakeups.pending(secs(1)), "a fire is no reason to stay: the turn that it runs is work that the engine sees by itself");
        assert!(wakeups.take_fire("s1") && wakeups.take_fire("s1"), "two fires, two helpers");
        assert!(!wakeups.take_fire("s1"), "and no third");
        wakeups.forget();
        assert!(!wakeups.take_fire("s2"), "the fire of the old program is not the new one's");
    }

    #[test]
    fn a_stranger_who_tells_a_thousand_fires_is_kept_to_the_most_and_the_oldest_are_let_go_of() {
        let mut wakeups = Wakeups::default();
        for ix in 0..1000 {
            wakeups.note_fire(&format!("s{ix}"));
        }
        assert_eq!(wakeups.fired.len(), MOST_FIRES);
        assert!(!wakeups.take_fire("s0"), "the oldest is gone");
        assert!(wakeups.take_fire("s999"), "the newest is held");
        assert!(wakeups.take_fire(&format!("s{}", 1000 - MOST_FIRES)), "and the oldest that is kept");
    }

    #[test]
    fn a_stranger_who_makes_a_thousand_jobs_is_kept_to_the_most_and_the_ends_of_the_ones_kept_end_them() {
        let mut wakeups = Wakeups::default();
        for ix in 0..1000 {
            wakeups.done(call(Tool::Create, json!({"cron": "* * * * *"})), format!("job {ix:08x}"), secs(0));
        }
        assert_eq!(wakeups.jobs.len(), MOST_JOBS);
        for ix in 0..1000 {
            wakeups.done(call(Tool::Delete, json!({"id": format!("{ix:08x}")})), String::new(), secs(1));
        }
        assert!(!wakeups.pending(secs(2)), "every job that was kept was ended by its own id");
    }

    #[test]
    fn the_words_of_a_schedule_are_a_short_line_of_the_tools_own_in_its_parentheses_or_none() {
        for (said, every) in [
            ("Scheduled recurring job 65166f3d (Every 5 minutes). Next run", Some("every 5 minutes")),
            ("Scheduled recurring job 1 (UTC midnight daily). x", Some("UTC midnight daily")),
            ("Scheduled recurring job 1 (every\nhour). x", Some("every hour")),
            ("Scheduled recurring job 1 ()", None),
            ("Scheduled recurring job 1 (no end", None),
            ("Next run (Every 5 minutes)", None),
            ("", None),
        ] {
            assert_eq!(every_of(said).as_deref(), every, "{said}");
        }
        let long = format!("Scheduled recurring job 1 ({})", "x".repeat(61));
        assert_eq!(every_of(&long), None, "a line that long is not a schedule");
    }

    #[test]
    fn a_loop_is_news_when_it_repeats_and_ends_news_only_when_it_was_seen_made() {
        let mut wakeups = Wakeups::default();
        let runs = News::LoopRuns { every: Some("every 5 minutes".into()), session_only: true };
        assert_eq!(wakeups.done(call(Tool::Create, json!({"recurring": true})), "Scheduled recurring job 7f3a9c21 (Every 5 minutes). Session-only".into(), secs(1)), Some(runs));
        assert_eq!(wakeups.done(call(Tool::Create, json!({"recurring": false})), "job 2b2b2b2b".into(), secs(2)), None, "a job that fires once is no loop");
        assert_eq!(wakeups.done(call(Tool::Delete, json!({"id": "9d9d9d9d"})), String::new(), secs(3)), None, "an id that was never seen made ends none");
        assert_eq!(wakeups.done(call(Tool::Delete, json!({"id": "2b2b2b2b"})), String::new(), secs(3)), None, "the end of a job that fired once is no loop's end");
        assert_eq!(wakeups.done(call(Tool::Delete, json!({"id": "7f3a9c21"})), String::new(), secs(4)), Some(News::LoopStopped));
        assert!(!wakeups.pending(secs(5)));
    }

    #[test]
    fn the_result_of_a_call_is_read_as_plain_words_from_the_content_and_from_the_raw_output_and_is_cut_at_a_letter() {
        let blocks = json!({"content": [{"type": "content", "content": {"type": "text", "text": "Scheduled job 7f3a9c21."}}, {"type": "text", "text": "Session only."}]});
        assert_eq!(said_of(&blocks), "Scheduled job 7f3a9c21.\nSession only.");
        assert_eq!(said_of(&json!({"rawOutput": "Scheduled job 1a2b3c4d."})), "Scheduled job 1a2b3c4d.");
        assert!(said_of(&json!({"rawOutput": {"id": "5e5e5e5e"}})).contains("5e5e5e5e"), "an object says its id in its own words");
        assert_eq!(said_of(&json!({"content": [{"type": "content", "content": {"type": "text", "text": ""}}], "rawOutput": null})), "", "nothing said is no words");
        // A letter of two bytes stands across the limit (the first byte is one letter's, and every letter after it begins at an odd place): the cut is before it.
        let long = format!("a{}", "\u{e9}".repeat(MOST_SAID));
        let kept = said_of(&json!({"rawOutput": long}));
        assert_eq!(kept.len(), MOST_SAID - 1, "it ends where a letter does");
        assert!(kept.chars().skip(1).all(|c| c == '\u{e9}'), "and no letter is cut in two");
    }
}
