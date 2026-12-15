//! The guard: an Automation whose runs fail `GUARD_AFTER` times one after another is switched off, here and in the config, and its history says so in a line of its own. The host is a
//! stand-in that cannot start anything when it is told so, and whose seats are over when it is told so; no real agent.

use super::*;

/// The time the Engine begins at; any time will do.
const T0: Unix = 1_760_000_000;

#[derive(Default)]
struct Starts {
    /// Every start fails with this.
    failing: Option<String>,
    started: usize,
    /// What every seat is doing; working until it is said.
    look: Option<Look>,
}

impl Host for Starts {
    fn refresh(&mut self, _: &[Option<String>]) {}

    fn look(&mut self, _: u64, seats: &[Seat], _: i64) -> Vec<Look> {
        seats.iter().map(|_| self.look.clone().unwrap_or(Look::Working)).collect()
    }

    fn turns(&mut self) -> Vec<String> {
        Vec::new()
    }

    fn start(&mut self, job: &Job) -> Result<Vec<Seat>, String> {
        if let Some(error) = &self.failing {
            return Err(error.clone());
        }
        self.started += 1;
        Ok(vec![Seat { pane: 100 + job.run as u32, name: job.name.clone(), machine: None, watch: true }])
    }

    fn close(&mut self, _: &[Seat]) {}

    fn changed(&mut self, _: &str) -> bool {
        false
    }

    fn notes(&mut self) -> Vec<(u64, String)> {
        Vec::new()
    }
}

/// A host whose starts all fail.
fn broken() -> Starts {
    Starts { failing: Some("no seat came up".into()), ..Starts::default() }
}

/// An Automation called `tests` that is due every ten minutes, with `more` lines in its entry.
fn engine(more: &str) -> Engine {
    let text = format!("[[schedule]]\nname = \"tests\"\nwhen = \"every 10m\"\ntz = \"UTC\"\ncommand = \"cargo test\"\nproject = \"/tmp\"\n{more}\n");
    let config = Config::parse(&text).unwrap();
    assert_eq!(config.schedules.problems, Vec::<String>::new());
    Engine::new(config, Vec::new(), T0).0
}

#[test]
fn three_failures_in_a_row_switch_the_automation_off_and_nothing_more_of_it_starts() {
    let mut host = broken();
    let mut engine = engine("");
    for round in 1..=2 {
        engine.step(T0 + 600 * round, &mut host);
        assert!(engine.take_switched_off().is_empty(), "{round} failures are not three");
    }
    assert_eq!(engine.wanted(), 1, "it is on");
    engine.step(T0 + 1800, &mut host);
    assert_eq!(engine.take_switched_off(), ["tests"]);
    let history: Vec<(Status, &str)> = engine.runs().iter().map(|run| (run.status, run.why.as_str())).collect();
    assert_eq!(
        history,
        [(Status::Failed, "schedule"), (Status::Failed, "schedule"), (Status::Failed, "schedule"), (Status::Skipped, runs::GUARD)]
    );
    assert!(engine.runs()[3].is_guard() && engine.runs()[3].read && engine.runs()[3].seats.is_empty(), "the line of the guard is no news and has no pane");
    assert_eq!(engine.wanted(), 0, "an Automation that is off does not keep the server up");
    host.failing = None;
    engine.step(T0 + 2400, &mut host);
    engine.step(T0 + 3000, &mut host);
    assert_eq!((engine.runs().len(), host.started), (4, 0), "it is off: nothing starts of its own accord");
    assert!(engine.take_switched_off().is_empty(), "and the switch-off is told once");
}

#[test]
fn a_run_that_went_well_ends_the_count() {
    let mut host = broken();
    let mut engine = engine("");
    engine.step(T0 + 600, &mut host);
    engine.step(T0 + 1200, &mut host);
    // The third comes up and its agent says that it is done.
    host.failing = None;
    host.look = Some(Look::Done);
    engine.step(T0 + 1800, &mut host);
    engine.step(T0 + 1802, &mut host);
    assert_eq!(engine.runs()[2].status, Status::Done);
    host.failing = Some("no seat came up".into());
    engine.step(T0 + 2400, &mut host);
    engine.step(T0 + 3000, &mut host);
    assert!(engine.take_switched_off().is_empty(), "two failures after a run that went well are two");
    engine.step(T0 + 3600, &mut host);
    assert_eq!(engine.take_switched_off(), ["tests"], "and the third is three");
}

#[test]
fn a_run_that_timed_out_counts_as_a_failure() {
    let mut host = Starts::default();
    let mut engine = engine("max_minutes = 1");
    for round in 1..=3 {
        let at = T0 + 600 * round;
        engine.step(at, &mut host);
        // Still at work a minute later: its time is out.
        engine.step(at + 60, &mut host);
        // The newest run, not the newest line: the third failure is followed by the line of the guard.
        assert_eq!(runs::last_run(engine.runs(), "tests").map(|run| run.status), Some(Status::TimedOut));
    }
    assert_eq!(engine.take_switched_off(), ["tests"]);
}

#[test]
fn a_run_by_hand_of_one_that_is_off_may_fail_and_it_is_not_switched_off_twice() {
    let mut host = broken();
    let mut engine = engine("");
    for round in 1..=3 {
        engine.step(T0 + 600 * round, &mut host);
    }
    assert_eq!(engine.take_switched_off(), ["tests"]);
    let run = engine.run_now("tests", T0 + 2000, &mut host).unwrap();
    assert_eq!((run.status, run.why.as_str()), (Status::Failed, "manual"));
    engine.step(T0 + 2001, &mut host);
    assert!(engine.take_switched_off().is_empty());
    assert_eq!(engine.runs().iter().filter(|run| run.is_guard()).count(), 1, "one line of the guard");
}

#[test]
fn what_one_automation_failed_is_not_counted_for_another() {
    let text = "[[schedule]]\nname = \"a\"\nwhen = \"every 10m\"\ntz = \"UTC\"\ncommand = \"false\"\n\n[[schedule]]\nname = \"b\"\nwhen = \"every 10m\"\ntz = \"UTC\"\ncommand = \"false\"\n";
    let mut engine = Engine::new(Config::parse(text).unwrap(), Vec::new(), T0).0;
    let mut host = broken();
    // Both fail every ten minutes: after two rounds that is four failures, and two for each.
    for round in 1..=2 {
        engine.step(T0 + 600 * round, &mut host);
    }
    assert!(engine.take_switched_off().is_empty(), "four failures between two Automations are two of each");
    engine.step(T0 + 1800, &mut host);
    let mut off = engine.take_switched_off();
    off.sort();
    assert_eq!(off, ["a", "b"], "each by its own third");
    let lines: Vec<&str> = engine.runs().iter().filter(|run| run.is_guard()).map(|run| run.schedule.as_str()).collect();
    assert_eq!(lines.len(), 2, "and each has a line of the guard");
}

#[test]
fn the_switch_off_is_written_into_the_config_where_the_page_and_the_command_write_it() {
    let dir = std::env::temp_dir().join(format!("cursio-guard-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("config.toml");
    let text = "# mine\n[[schedule]]\nname = \"nightly\"   # the one\nwhen = \"daily 03:00\"\ncommand = \"make\"\n\n[[schedule]]\nname = \"tests\"\nwhen = \"every 30m\"\ncommand = \"cargo test\"\n";
    std::fs::write(&path, text).unwrap();
    switch_off_in(&path, "nightly").unwrap();
    let written = std::fs::read_to_string(&path).unwrap();
    assert!(written.contains("# mine") && written.contains("# the one"), "what the file says around it stays: {written}");
    let read = Config::parse(&written).unwrap().schedules.list;
    assert_eq!((read[0].enabled, read[1].enabled), (false, true), "{written}");
    assert!(switch_off_in(&path, "nobody").is_err(), "an entry that is not there is a refusal");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), written, "which leaves the file as it is");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A host whose seats all say that the agent failed with `said`, as an agent does when its provider or a limit stops it.
fn failing_agent(said: &str) -> Starts {
    Starts { look: Some(Look::Failed(said.into())), ..Starts::default() }
}

/// One round of an Automation that is due every ten minutes: it starts, and a moment later the host says how its seat is.
fn round(engine: &mut Engine, host: &mut Starts, number: i64) {
    let at = T0 + 600 * number;
    engine.step(at, host);
    engine.step(at + 3, host);
}

#[test]
fn failures_of_the_provider_a_limit_and_the_network_do_not_switch_the_automation_off() {
    let said = [
        "API Error: 529 {\"type\":\"error\",\"error\":{\"type\":\"overloaded_error\",\"message\":\"Overloaded\"}}",
        "You've hit your usage limit. Upgrade to Pro or try again in 4 days.",
        "Error: getaddrinfo ENOTFOUND api.anthropic.com",
    ];
    for said in said {
        let mut host = failing_agent(said);
        let mut engine = engine("");
        for number in 1..=6 {
            round(&mut engine, &mut host, number);
            assert!(engine.take_switched_off().is_empty(), "{said}: run {number}");
        }
        let failed = engine.runs().iter().filter(|run| run.status == Status::Failed).count();
        assert_eq!(failed, 6, "{said}: every run is told as a failure, and none is counted toward the switch-off");
        assert_eq!(engine.wanted(), 1, "{said}: it is still on");
        assert!(engine.runs().iter().all(|run| !run.is_guard()), "{said}: no line of the guard");
    }
}

#[test]
fn three_failures_of_its_own_switch_it_off_whatever_the_provider_did_between_them() {
    let (own, outage) = ("tests/run ended with code 2", "API Error: 529 overloaded_error");
    let mut host = Starts::default();
    let mut engine = engine("");
    // Its own, an outage, its own, a lost connection, an outage, its own: the third of its own is the sixth run.
    for (number, said) in [own, outage, own, "fetch failed", outage, own].into_iter().enumerate() {
        host.look = Some(Look::Failed(said.into()));
        round(&mut engine, &mut host, number as i64 + 1);
        let off = engine.take_switched_off();
        assert_eq!(off.is_empty(), number < 5, "run {}: {off:?}", number + 1);
    }
    assert_eq!(engine.runs().iter().filter(|run| run.is_guard()).count(), 1);
    assert_eq!(engine.wanted(), 0);
}

#[test]
fn an_outage_does_not_end_the_count_of_the_failures_that_came_before_it() {
    let (own, outage) = ("tests/run ended with code 2", "Request timed out.");
    let mut host = Starts::default();
    let mut engine = engine("");
    for (number, said) in [own, own, outage, outage, outage].into_iter().enumerate() {
        host.look = Some(Look::Failed(said.into()));
        round(&mut engine, &mut host, number as i64 + 1);
        assert!(engine.take_switched_off().is_empty(), "run {}", number + 1);
    }
    host.look = Some(Look::Failed(own.into()));
    round(&mut engine, &mut host, 6);
    assert_eq!(engine.take_switched_off(), ["tests"], "two of its own, then its third after the outage");
}
