//! The data of a side (`build48_side_thread`): who may have one, what starts it and what it goes through. Pure: no pane, no window, no program.

use super::line::{start_line, tokens};
use super::*;
use crate::chat::{AskKind, ChatLog, Event, Shape};
use crate::vendors::power::{Level, asked_by};
use crate::vendors::side::Held;
use crate::vendors::{VendorId, VendorSpec};
use std::time::Duration;

/// The command that a Thread of this card would have been started with.
fn command_of(card: &VendorSpec) -> String {
    let agent = card.default_acp_command.unwrap_or(card.tui_binary);
    format!("\"$CURSIO_BIN\" acp --name \"{}\" -- {agent}", card.display_name)
}

/// A Thread that is up, that can fork, and in which something was said.
fn thread_log(who: &str) -> ChatLog {
    let mut log = ChatLog::default();
    log.apply(Event::Hello { who: who.into(), cwd: "/work".into(), ready: true, session: Some("s1".into()) });
    log.apply(Event::Forkable { can: true });
    log.apply(Event::User { text: "what does main do?".into(), queued: false, files: vec![] });
    log
}

fn offered(log: &ChatLog, command: Option<&str>, session: Option<&str>) -> Result<Plan, Why> {
    offer(&Thread { log: Some(log), command, session, folder: Some(Path::new("/work")), local: true, pane: true })
}

#[test]
fn every_card_is_offered_a_side_or_said_not_to_have_a_way_and_the_line_is_that_of_its_card() {
    for vendor in VendorId::ALL {
        let card = vendor.spec();
        let log = thread_log(card.key);
        let command = command_of(card);
        let got = offered(&log, Some(&command), Some("s1"));
        match card.side {
            None => assert_eq!(got, Err(Why::NoWay), "{}: an agent with no mode that only reads has no side", card.key),
            Some(way) => {
                let plan = got.unwrap_or_else(|why| panic!("{}: no side: {}", card.key, why.words(card.key)));
                assert_eq!((plan.way, plan.card.key, plan.session.as_str()), (way, card.key, "s1"));
                let words = tokens(&plan.line);
                assert!(plan.line.contains(&format!(" --fork s1 --side {}={} -- ", way.setting, way.value)), "{}: {}", card.key, plan.line);
                assert!(plan.line.contains(" --approve ask --tools none "), "{}: {}", card.key, plan.line);
                assert_eq!(words.first().map(String::as_str), Some("\"$CURSIO_BIN\""), "{}: {}", card.key, plan.line);
                assert!(matches!(asked_by(&plan.line), Level::Safe | Level::Unknown), "{}: {}", card.key, plan.line);
            }
        }
    }
}

#[test]
fn a_thread_that_cannot_be_asked_beside_says_why_in_the_order_a_person_would_meet_it() {
    let card = VendorId::Claude.spec();
    let command = command_of(card);
    let log = thread_log("claude");
    assert!(offered(&log, Some(&command), Some("s1")).is_ok());
    // No Thread at all: a Terminal pane.
    assert_eq!(offer(&Thread { log: None, command: Some(&command), session: Some("s1"), folder: Some(Path::new("/work")), local: true, pane: true }).err(), Some(Why::NoThread));
    // An agent on another computer, and a window that cannot start the pane.
    let thread = Thread { log: Some(&log), command: Some(&command), session: Some("s1"), folder: Some(Path::new("/work")), local: false, pane: true };
    assert_eq!(offer(&thread).err(), Some(Why::Far));
    assert_eq!(offer(&Thread { local: true, pane: false, ..thread }).err(), Some(Why::NoPane));
    // A folder that is not there, or that the agent did not say (the window looked: `Thread::folder` is none): a side with no place to start in is not offered, b713.
    assert_eq!(offer(&Thread { local: true, folder: None, ..thread }).err(), Some(Why::NoFolder));
    assert_eq!(offer(&Thread { local: true, ..thread }).map(|plan| plan.folder), Ok(PathBuf::from("/work")), "the side is started in the folder that the Thread has");
    // Starting, and a session that is still being told again.
    let mut starting = ChatLog::default();
    starting.apply(Event::Hello { who: "claude".into(), cwd: "/work".into(), ready: false, session: None });
    assert_eq!(offered(&starting, Some(&command), Some("s1")).err(), Some(Why::Loading));
    let mut loading = thread_log("claude");
    loading.apply(Event::Loading { total: 40 });
    assert_eq!(offered(&loading, Some(&command), Some("s1")).err(), Some(Why::Loading));
    // Over: it ended, or it never opened.
    let mut ended = thread_log("claude");
    ended.apply(Event::Over);
    assert_eq!(offered(&ended, Some(&command), Some("s1")).err(), Some(Why::Ended));
    let mut failed = ChatLog::default();
    failed.apply(Event::Hello { who: "claude".into(), cwd: "/work".into(), ready: false, session: Some("s1".into()) });
    failed.apply(Event::Over);
    assert_eq!(offered(&failed, Some(&command), Some("s1")).err(), Some(Why::DidNotOpen));
    // Nothing said (a fork of no turn is a fork of nothing), and a queued line is not said yet.
    let mut empty = ChatLog::default();
    empty.apply(Event::Hello { who: "claude".into(), cwd: "/work".into(), ready: true, session: Some("s1".into()) });
    empty.apply(Event::Forkable { can: true });
    assert_eq!(offered(&empty, Some(&command), Some("s1")).err(), Some(Why::NothingSaid));
    empty.apply(Event::User { text: "waits".into(), queued: true, files: vec![] });
    assert_eq!(offered(&empty, Some(&command), Some("s1")).err(), Some(Why::NothingSaid));
    // The agent did not say that it can fork.
    let mut cannot = thread_log("claude");
    cannot.apply(Event::Forkable { can: false });
    assert_eq!(offered(&cannot, Some(&command), Some("s1")).err(), Some(Why::CannotFork));
    // An agent that is not one of the cards.
    let stranger = thread_log("Some Other Agent");
    assert_eq!(offered(&stranger, Some("\"$CURSIO_BIN\" acp -- /opt/fake/agent"), Some("s1")).err(), Some(Why::NoWay));
    // A session that is none, or not an id that can be typed into a line.
    assert_eq!(offered(&log, Some(&command), None).err(), Some(Why::NoSession));
    assert_eq!(offered(&log, Some(&command), Some("  ")).err(), Some(Why::NoSession));
    assert_eq!(offered(&log, Some(&command), Some("a;rm -rf")).err(), Some(Why::NoSession));
    // A line that is not a chat's.
    assert_eq!(offered(&log, None, Some("s1")).err(), Some(Why::NoLine));
    assert_eq!(offered(&log, Some("claude --resume"), Some("s1")).err(), Some(Why::NoLine));
}

#[test]
fn why_it_is_not_offered_is_said_in_plain_words_that_name_the_agent() {
    // MENDED to the new fact (`build162_agent_list_plain`): the refusal says `has no side questions`, as the tip of the agent's row in the list of agents does
    // (it said `has no mode in which it only reads`, which is how the card knows it and not what a person asked for).
    assert_eq!(Why::NoWay.words("Pi"), "Pi has no side questions");
    assert_eq!(Why::CannotFork.words("  "), "this agent did not say it can fork a session");
    for why in [
        Why::NoThread,
        Why::Loading,
        Why::Ended,
        Why::DidNotOpen,
        Why::NothingSaid,
        Why::CannotFork,
        Why::NoWay,
        Why::NoSession,
        Why::NoLine,
        Why::Far,
        Why::NoPane,
        Why::NoFolder,
    ] {
        let words = why.words("Codex");
        let first = words.chars().next().expect("some words");
        assert!(!words.ends_with('.') && (first.is_lowercase() || words.starts_with("Codex")), "{why:?}: {words}");
    }
}

#[test]
fn the_line_of_a_side_has_only_what_a_side_may_have_of_the_line_of_its_thread() {
    let card = VendorId::Claude.spec();
    let way = card.side.unwrap();
    // A folder with a blank in its name is one word the way the shell of the system holds it: a backslash holds the blank in a Unix shell, and on Windows (where a backslash is a part of a path) the
    // double quotes do, which is how a line that starts a Thread there is written.
    let cwd = if cfg!(windows) { "\"/work/my app\"" } else { "/work/my\\ app" };
    let thread = format!("\"$CURSIO_BIN\" acp --name \"Claude Code\" --thoughts --tools all --approve all --model sonnet --cwd {cwd} --auth oauth --resume old-1 -- claude-agent-acp --dangerously-skip-permissions --verbose");
    let line = start_line(Some(&thread), "s9", &way, card).expect("a line");
    assert_eq!(
        line,
        // `--name` is kept since fix176 (t6): the side says the Thread's own words for its agent.
        format!("\"$CURSIO_BIN\" acp --name \"Claude Code\" --cwd {cwd} --auth oauth --approve ask --tools none --fork s9 --side mode=plan -- claude-agent-acp --verbose")
    );
    assert_eq!(asked_by(&thread), Level::Full, "the line of the Thread asks for everything");
    assert!(matches!(asked_by(&line), Level::Safe | Level::Unknown));
    // An older fork in the Thread's own line is not carried on; the quotes of a name that has a space in it hold it whole.
    let forked = "\"$CURSIO_BIN\" acp --name \"A B\" --fork old-2 -- claude-agent-acp";
    assert_eq!(
        start_line(Some(forked), "s9", &way, card).unwrap(),
        "\"$CURSIO_BIN\" acp --name \"A B\" --approve ask --tools none --fork s9 --side mode=plan -- claude-agent-acp"
    );
    // Cursio's own words that are no ones of a side are not carried on, whatever they are called.
    let odd = "\"$CURSIO_BIN\" acp --prompt \"do it\" --once --future-flag x -- claude-agent-acp";
    assert!(!start_line(Some(odd), "s9", &way, card).unwrap().contains("--prompt"));
    assert!(!start_line(Some(odd), "s9", &way, card).unwrap().contains("--future-flag"));
}

#[test]
fn a_line_that_cannot_be_made_safely_is_not_made() {
    let card = VendorId::Claude.spec();
    let way = card.side.unwrap();
    let good = "\"$CURSIO_BIN\" acp -- claude-agent-acp";
    assert!(start_line(Some(good), "s1", &way, card).is_some());
    for session in ["", "a b", "a;b", "$(x)", "../x", "a\nb"] {
        assert_eq!(start_line(Some(good), session, &way, card), None, "{session:?}");
    }
    for command in [None, Some(""), Some("claude-agent-acp"), Some("\"$CURSIO_BIN\" acp"), Some("\"$CURSIO_BIN\" hooks -- claude"), Some("\"$CURSIO_BIN\" acp --cwd")] {
        assert_eq!(start_line(command, "s1", &way, card), None, "{command:?}");
    }
    // A quote that is never closed is a line that a shell waits on, and so is a backslash at the end.
    for command in ["\"$CURSIO_BIN\" acp --name \"open -- claude-agent-acp", "\"$CURSIO_BIN\" acp -- claude-agent-acp 'open", "\"$CURSIO_BIN\" acp -- claude-agent-acp \\"] {
        assert_eq!(start_line(Some(command), "s1", &way, card), None, "{command:?}");
    }
}

#[test]
fn whatever_power_words_a_card_names_none_is_in_the_line_of_a_side_and_it_asks_for_no_more_than_reading() {
    for vendor in VendorId::ALL {
        let card = vendor.spec();
        let Some(way) = card.side else { continue };
        let raising: Vec<_> = card.power.words.iter().filter(|word| word.level.above(Level::Safe)).collect();
        let mut agent = vec![card.default_acp_command.unwrap_or(card.tui_binary).to_string()];
        for word in &raising {
            agent.push(word.flags[0].to_string());
            if let Some(value) = word.value {
                agent.push(value.to_string());
            }
        }
        let thread = format!("\"$CURSIO_BIN\" acp --approve all -- {}", agent.join(" "));
        let line = start_line(Some(&thread), "s1", &way, card).unwrap_or_else(|| panic!("{}: no line for {thread}", card.key));
        let words = tokens(&line);
        for word in &raising {
            for flag in word.flags {
                assert!(!words.iter().any(|given| given == flag), "{}: {flag} is in {line}", card.key);
            }
        }
        assert!(matches!(asked_by(&line), Level::Safe | Level::Unknown), "{}: {line} asks for {:?}", card.key, asked_by(&line));
        assert!(line.contains("--approve ask"), "{line}");
        // The power of a Thread of that card that has the words is not the power of its side.
        // Mended to the new fact, over the line: a card whose way is held by what its agent is started with (`SideWay::flags`) may be `Full` by its floor with no word to take out. pi has no approval step
        // and no word that raises it, and its side only reads because its start has the tools that look and no other.
        assert!(!raising.is_empty() || card.power.floor == Level::Safe || !card.power.is_known() || !way.flags.is_empty(), "{}", card.key);
    }
}

#[test]
fn a_mode_that_a_card_picks_for_a_side_is_one_that_the_chip_of_the_mode_calls_careful() {
    // The window words each mode as it likes (`cards::risk_of`); a side whose way that classifier read as free or as editing would be a card that
    // does not know what it picked.
    for vendor in VendorId::ALL {
        let card = vendor.spec();
        if let Some(way) = card.side {
            assert_eq!(super::super::cards::risk_of(way.value, way.setting), super::super::cards::Risk::Careful, "{}: {}", card.key, way.value);
        }
    }
    // And the one agent that asks first is held by the refusal of every ask, which is the window's: it is in the table as that.
    let asks: Vec<&str> = VendorId::ALL.iter().filter(|vendor| vendor.spec().side.is_some_and(|way| way.held == Held::AsksFirst)).map(|vendor| vendor.spec().key).collect();
    assert_eq!(asks, ["codex"]);
}

fn seen(ready: bool, over: bool, busy: bool, secs: u64) -> Seen {
    Seen { heard: true, ready, over, busy, reason: None, waited: Duration::from_secs(secs) }
}

#[test]
fn a_side_goes_from_starting_to_ready_to_asking_and_back() {
    use Phase::*;
    assert_eq!(step(&Starting, &seen(false, false, false, 3)), Starting);
    assert_eq!(step(&Starting, &Seen::default()), Starting, "a program that has told nothing yet is still starting");
    assert_eq!(step(&Starting, &seen(true, false, false, 3)), Ready);
    assert_eq!(step(&Starting, &seen(true, false, true, 3)), Asking, "a question that was typed while it opened is on its way");
    assert_eq!(step(&Ready, &seen(true, false, true, 9)), Asking);
    assert_eq!(step(&Asking, &seen(true, false, true, 9)), Asking);
    assert_eq!(step(&Asking, &seen(true, false, false, 9)), Ready);
    assert_eq!(step(&Ready, &seen(true, false, false, 9)), Ready);
}

#[test]
fn a_side_that_ends_or_does_not_open_has_failed_with_a_reason_and_stays_so() {
    use Phase::*;
    let mut over = seen(true, true, false, 5);
    assert_eq!(step(&Ready, &over), Failed("it ended before it could be asked".into()));
    over.reason = Some("Claude Code did not take `plan` for its `mode`: it cannot be asked on the side, which only reads".into());
    assert_eq!(step(&Asking, &over), Failed(over.reason.clone().unwrap()));
    assert_eq!(step(&Starting, &over), Failed(over.reason.clone().unwrap()));
    let late = seen(false, false, false, STARTS_WITHIN.as_secs());
    assert_eq!(step(&Starting, &late), Failed("it did not open within a minute".into()));
    assert_eq!(step(&Starting, &seen(false, false, false, STARTS_WITHIN.as_secs() - 1)), Starting);
    // A failed side stays failed whatever it says after: the card is how it goes.
    let failed = Failed("no".into());
    assert_eq!(step(&failed, &seen(true, false, false, 9)), failed);
    assert!(Ready.takes_questions() && Asking.takes_questions());
    assert!(!Starting.takes_questions() && !failed.takes_questions());
    assert_eq!([Starting.word(), Ready.word(), Asking.word(), failed.word()], ["starting", "ready", "asking", "failed"]);
}

#[test]
fn what_is_seen_of_a_side_is_read_from_its_log_and_the_reason_is_the_last_bad_note() {
    assert_eq!(Seen::of(None, Duration::from_secs(2)), Seen { waited: Duration::from_secs(2), ..Seen::default() });
    let mut log = ChatLog::default();
    log.apply(Event::Hello { who: "x".into(), cwd: "/w".into(), ready: true, session: Some("s2".into()) });
    let now = Seen::of(Some(&log), Duration::from_secs(1));
    assert_eq!((now.heard, now.ready, now.over, now.busy, now.reason), (true, true, false, false, None));
    log.apply(Event::Note { text: "first".into(), bad: true });
    log.apply(Event::Note { text: "quiet".into(), bad: false });
    log.apply(Event::Note { text: "second".into(), bad: true });
    log.apply(Event::Over);
    let now = Seen::of(Some(&log), Duration::from_secs(1));
    assert_eq!((now.over, now.reason.as_deref()), (true, Some("second")));
    log.apply(Event::Started);
    assert!(!Seen::of(Some(&thread_log("x")), Duration::ZERO).busy);
}

#[test]
fn every_question_that_the_agent_of_a_side_asks_is_answered_with_no_and_nothing_is_answered_that_was_not_asked() {
    let mut log = thread_log("claude");
    assert_eq!(refusal(&log), None);
    log.apply(Event::Started);
    log.apply(Event::Ask { id: 7, what: AskKind::Permission, title: "Edit src/main.rs".into(), details: vec![], offers: vec!["Allow once".into(), "Reject".into()], shape: Shape::default() });
    assert_eq!(refusal(&log), Some(crate::chat::Input::Answer { ask: 7, choice: None }));
    log.apply(Event::Answered { id: 7, label: None, ok: false });
    assert_eq!(refusal(&log), None);
    // A question of another kind is refused the same: a side takes no one's word, and offers the agent nothing to choose.
    log.apply(Event::Ask { id: 8, what: AskKind::Question, title: "Which file?".into(), details: vec![], offers: vec!["a".into(), "b".into()], shape: Shape::default() });
    assert_eq!(refusal(&log), Some(crate::chat::Input::Answer { ask: 8, choice: None }));
}
