//! The Automations that an agent asks for, as the server judges them and carries them to the person (`server_automation.rs`): a person's own command is told that nothing is asked; an agent's is refused when it
//! comes from a run that an Automation started, when it would start more than its maker may, when the card cannot say it whole, or when the config would not keep it, and is otherwise put to the windows as ONE card
//! with Not now first; the file is written only when a window says yes, from the change that was judged, and a card that is not looked at gives way to the next after its time.
//!
//! The panes are the server's test panes (no program, no terminal), the windows are queues that the test reads, and the config and the history of runs are files of a folder of the test's own: the person's own
//! config is only read, as every test of the server reads it (for the names of agents), and never written. No agent runs, and nothing starts when a card is said yes to: only the config file of the test changes.

use super::automation::{FACT, MOST_COMMAND, MOST_PROMPT, MOST_WORD, NO, ROW, YES, card_of, is_yes, not_shown_as_it_stands, runs_to_go_by, seat_of_a_run, too_long_for_the_card, wrap};
use super::power_cap::set_test_words;
use super::*;
use crate::config::Config;
use crate::plugin_proto::prompt::{PromptAnswer, PromptSpec};
use crate::runs::{Run, Seat, Status};
use crate::testkit::scratch::Scratch;
use crate::wire::{Automation, AutomationFields};
use std::collections::HashMap;

/// A maker that is an agent of a person's (started in plan mode, the least that an agent that asks first has), a helper that it started, a person's plain shell, and the seat of a run of an Automation with the
/// pane that this one started. A pane's number is the key of stores that every test of the binary shares, so these are unusual.
const MAKER: u32 = 5921;
const HELPER: u32 = 5922;
const SHELL: u32 = 5923;
const RUN_SEAT: u32 = 5924;
const RUN_CHILD: u32 = 5925;
/// A pane that the child of the seat started, for the climb of more than one step, and the name that the run of `the_run` gives the pane of its seat.
const RUN_GRANDCHILD: u32 = 5927;
const SEAT_NAME: &str = "nightly-1/run";

const SAFE: &[&str] = &["claude", "--permission-mode", "plan"];
const PLAN: &str = "claude --permission-mode plan";
const FULL: &str = "claude --dangerously-skip-permissions";

/// The config file that each test starts with: one Automation, which starts an agent in plan mode.
const CONFIG: &str = r#"
[[schedule]]
name = "nightly"
when = "daily 02:00"
agent = "claude --permission-mode plan"
project = "~/app"
prompt = "Fix the flaky test"
"#;

/// Which windows the server has.
enum Windows {
    /// One that said it draws the questions of plugins.
    Drawing,
    /// One that never said it (a window of an older build).
    Older,
    None,
}

struct Desk {
    server: Arc<Server>,
    window: Option<(Arc<Client>, mpsc::Receiver<Frame>)>,
    dir: Scratch,
    _panes: Vec<mpsc::Receiver<Vec<u8>>>,
}

fn seat(server: &Server, id: u64, draws: bool) -> (Arc<Client>, mpsc::Receiver<Frame>) {
    let (out, queue) = mpsc::sync_channel::<Frame>(1024);
    let (stream, _far_end) = UnixStream::pair().expect("a pair of sockets");
    // A window that draws the questions is of a build that knows the banners of its tabs as well.
    let client = Arc::new(Client { id, out, stream, alive: Arc::new(AtomicBool::new(true)), outside: true, native: false, feeds: AtomicBool::new(false), tabs: draws, lag: Arc::new(Lag::default()) });
    lock(&server.clients).push(client.clone());
    if draws {
        server.plugin_prompts_declared(&client);
    }
    (client, queue)
}

/// What a window was sent since it was last read, oldest first.
fn told(queue: &mpsc::Receiver<Frame>) -> Vec<Reply> {
    std::iter::from_fn(|| queue.try_recv().ok())
        .filter_map(|frame| {
            let mut bytes: &[u8] = &frame;
            match wire::read_raw(&mut bytes).ok()?.into_outgoing().ok()? {
                wire::Outgoing::Reply(reply) => Some(reply),
                _ => None,
            }
        })
        .collect()
}

impl Desk {
    fn new() -> Desk {
        Desk::with(Windows::Drawing)
    }

    fn with(windows: Windows) -> Desk {
        let server = Server::new_test_server();
        let panes = vec![
            server.add_test_pane(MAKER, None, "claude", None),
            server.add_test_pane(HELPER, Some(MAKER), "claude", None),
            server.add_test_shell(SHELL),
            server.add_test_pane(RUN_SEAT, None, "claude", None),
            server.add_test_pane(RUN_CHILD, Some(RUN_SEAT), "claude", None),
        ];
        for pane in [MAKER, RUN_SEAT, RUN_CHILD, RUN_GRANDCHILD] {
            set_test_words(pane, SAFE);
        }
        let window = match windows {
            Windows::Drawing => Some(seat(&server, 1, true)),
            Windows::Older => Some(seat(&server, 1, false)),
            Windows::None => None,
        };
        let dir = Scratch::new("automation-asks");
        std::fs::write(dir.create().join("config.toml"), CONFIG).expect("the config of the test is written");
        let desk = Desk { server, window, dir, _panes: panes };
        // The pane of the seat is called what the run called it, as the scheduler names it: a seat is its number and its name (`runs_to_go_by`).
        desk.called(RUN_SEAT, SEAT_NAME);
        desk
    }

    /// Gives a pane of the desk a name, as a program that names its pane (`cursio name`) or the scheduler does.
    fn called(&self, pane: u32, name: &str) {
        let pane = self.server.pane(pane).expect("the pane is on the desk");
        lock(&pane.inner).name = Some(name.to_string());
    }

    fn config_file(&self) -> std::path::PathBuf {
        self.dir.path().join("config.toml")
    }

    fn history_file(&self) -> std::path::PathBuf {
        self.dir.path().join("history.jsonl")
    }

    /// The config file as it is now.
    fn text(&self) -> String {
        std::fs::read_to_string(self.config_file()).expect("the config is there")
    }

    fn config(&self) -> Config {
        Config::parse(&self.text()).expect("what is in the file reads")
    }

    fn names(&self) -> Vec<String> {
        self.config().schedules.list.iter().map(|schedule| schedule.name.clone()).collect()
    }

    fn ask(&self, what: Automation, from: Option<u32>, agent: bool) -> Reply {
        self.server.automation_asked_in(&self.config_file(), &self.history_file(), what, from, agent, Duration::ZERO)
    }

    /// The card that the window was sent, the last one: its number, who asks, and what it says.
    fn card(&self) -> Option<(u64, String, PromptSpec)> {
        let (_, queue) = self.window.as_ref().expect("the desk has a window");
        told(queue).into_iter().rev().find_map(|reply| match reply {
            Reply::PluginPrompt { prompt, plugin, spec } => Some((prompt, plugin, spec)),
            _ => None,
        })
    }

    fn answer(&self, number: u64, answer: PromptAnswer) {
        let (window, _) = self.window.as_ref().expect("the desk has a window");
        self.server.plugin_prompt_answered(window, number, answer);
    }

    fn yes(&self, number: u64) {
        self.answer(number, PromptAnswer::Picked { ids: vec![YES.into()], text: None });
    }

    /// An ask that is judged and drawn: the card it made.
    fn drawn(&self, what: Automation, from: Option<u32>) -> (u64, String, PromptSpec) {
        let reply = self.ask(what, from, false);
        assert!(matches!(reply, Reply::Automation { by_person: false, .. }), "{reply:?}");
        self.card().expect("a card was drawn")
    }

    /// The same, and the number of the card.
    fn asked(&self, what: Automation, from: Option<u32>) -> u64 {
        self.drawn(what, from).0
    }
}

fn add(name: &str, fields: AutomationFields) -> Automation {
    Automation::Add { name: name.into(), fields }
}

fn edit(name: &str, rename: Option<&str>, fields: AutomationFields) -> Automation {
    Automation::Edit { name: name.into(), rename: rename.map(str::to_string), fields }
}

/// An Automation that starts `agent` at `when`.
fn starting(when: &str, agent: &str) -> AutomationFields {
    AutomationFields { when: Some(when.into()), agent: Some(agent.into()), ..AutomationFields::default() }
}

/// What an error says.
fn said_by(reply: Reply) -> String {
    let Reply::Error { message, .. } = reply else { panic!("an error was wanted: {reply:?}") };
    message
}

fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| since.as_secs() as i64)
}

/// A run of the history of `schedule`, with a seat for each of `panes`.
fn the_run(id: u64, schedule: &str, panes: &[u32], finished: Option<i64>) -> Run {
    Run {
        id,
        schedule: schedule.into(),
        started: now() - 100_000,
        finished,
        status: if finished.is_some() { Status::Done } else { Status::Running },
        why: "schedule".into(),
        seats: panes.iter().map(|pane| Seat { pane: *pane, name: format!("{schedule}-{id}/run"), machine: None, watch: true }).collect(),
        note: None,
        read: false,
        finding: None,
        spent: None,
    }
}

#[test]
fn a_persons_own_command_is_told_that_nothing_was_asked_and_no_card_is_drawn() {
    let desk = Desk::new();
    let nothing = Reply::Automation { by_person: true, said: String::new() };
    assert_eq!(desk.ask(add("tidy", starting("daily 09:00", "claude")), None, false), nothing);
    assert_eq!(desk.ask(add("tidy", starting("daily 09:00", "claude")), Some(SHELL), false), nothing, "a plain shell where a person typed is the person's");
    assert!(desk.card().is_none());
    assert_eq!(desk.text(), CONFIG);
}

#[test]
fn an_agents_add_draws_one_card_that_says_all_of_it_and_only_a_yes_writes_the_file() {
    let desk = Desk::new();
    let fields = AutomationFields { project: Some("~/app".into()), prompt: Some("Check the build".into()), ..starting("daily 09:00", PLAN) };
    let reply = desk.ask(add("morning", fields), Some(MAKER), false);
    let Reply::Automation { by_person, said } = reply else { panic!("{reply:?}") };
    // MENDED to the new fact: the ask is told in words that cannot be misread, that the person was asked and has not answered, that nothing is made until they say yes, and what to do.
    assert!(!by_person && said.contains("has not answered") && said.contains("nothing is made until they say yes") && said.contains("answer the card"), "{said}");
    assert_eq!(desk.text(), CONFIG, "nothing is written before the person says yes");

    let (number, maker, spec) = desk.card().expect("a card was drawn");
    assert_eq!(maker, format!("pane-{MAKER}"), "the card says who asks: the name of its pane");
    assert_eq!(spec.title, "Make the automation \u{201c}morning\u{201d}?");
    // MENDED to the new fact: the facts are lines that only say (`quiet`), and the two rows that answer are the only ones that can be taken, with ⌘↵ for the yes. `When` is said in the words of the list of Automations.
    assert!(spec.placeholder.contains(&maker) && !spec.placeholder.contains("cursio"), "the card says in its own words who asks: {}", spec.placeholder);
    let items = spec.pick.expect("the card has rows").items;
    assert_eq!((items[0].id.as_str(), items[1].id.as_str()), (NO, YES), "Not now is the first row, the one that Enter takes");
    assert_eq!(items[0].title, "Not now");
    assert!(!items[0].quiet && !items[1].quiet && items[1].quick && !items[0].quick, "two choices, and the yes is the one that ⌘↵ takes");
    assert!(items[2..].iter().all(|item| item.id == FACT && item.quiet), "the lines after the two are facts that answer nothing and that no key stops on");
    let facts: Vec<&str> = items[2..].iter().map(|item| item.title.as_str()).collect();
    let when = format!("When: {}", crate::schedule_words::when_words("daily 09:00"));
    for wanted in [when.as_str(), "Starts claude --permission-mode plan in ~/app", "Prompt: Check the build", "Name: morning"] {
        assert!(facts.contains(&wanted), "{wanted}: {facts:?}");
    }

    desk.yes(number);
    let config = desk.config();
    let made = config.schedules.list.iter().find(|schedule| schedule.name == "morning").expect("the automation was made");
    assert_eq!((made.when.as_str(), made.agent_name(), made.prompt_text(), made.project_dir()), ("daily 09:00", Some(PLAN), Some("Check the build"), Some("~/app")));
    assert_eq!(desk.names(), ["nightly", "morning"], "what was there is still there");
    // The question is over: a second yes writes nothing more.
    desk.yes(number);
    assert_eq!(desk.names(), ["nightly", "morning"]);
}

#[test]
fn any_answer_that_is_not_one_yes_writes_nothing() {
    let desk = Desk::new();
    let answers = vec![
        ("not now", PromptAnswer::Picked { ids: vec![NO.into()], text: None }),
        ("a fact", PromptAnswer::Picked { ids: vec![FACT.into()], text: None }),
        ("a yes and a fact", PromptAnswer::Picked { ids: vec![YES.into(), FACT.into()], text: None }),
        ("a yes with words", PromptAnswer::Picked { ids: vec![YES.into()], text: Some("also".into()) }),
        ("typed words", PromptAnswer::Text { value: "yes".into() }),
        ("Esc", PromptAnswer::Cancelled),
    ];
    for (what, answer) in answers {
        let number = desk.asked(add("morning", starting("daily 09:00", PLAN)), Some(MAKER));
        desk.answer(number, answer);
        assert_eq!(desk.text(), CONFIG, "{what}");
        assert_eq!(desk.names(), ["nightly"], "{what}");
    }
    assert!(is_yes(&PromptAnswer::Picked { ids: vec![YES.into()], text: None }));
    assert!(!is_yes(&PromptAnswer::Picked { ids: vec![NO.into()], text: None }) && !is_yes(&PromptAnswer::Cancelled));
}

#[test]
fn a_yes_to_a_card_of_an_automation_that_changed_meanwhile_writes_nothing_and_says_so() {
    let desk = Desk::new();
    let later = || edit("nightly", None, AutomationFields { when: Some("daily 03:00".into()), ..AutomationFields::default() });
    // A card can stand for a long time. An entry that a hand changed meanwhile is not written over by a yes that was given to the entry as it was shown.
    let number = desk.asked(later(), Some(MAKER));
    let by_hand = CONFIG.replace("daily 02:00", "weekdays 07:30");
    std::fs::write(desk.config_file(), &by_hand).expect("the config is written");
    desk.yes(number);
    assert_eq!(desk.text(), by_hand, "an edit of the entry as it was shown is not written over the entry as it is");
    let heard = banners(&desk);
    assert!(heard.len() == 1 && heard[0].1.contains("was not changed") && heard[0].1.contains("ask again") && !heard[0].1.starts_with("Changed"), "{heard:?}");

    // The same for a removal, which would take out what the person did not see.
    let number = desk.asked(Automation::Remove { name: "nightly".into() }, Some(MAKER));
    let by_hand = by_hand.replace("Fix the flaky test", "Fix the other test");
    std::fs::write(desk.config_file(), &by_hand).expect("the config is written");
    desk.yes(number);
    assert_eq!((desk.names(), desk.text()), (vec!["nightly".to_string()], by_hand.clone()), "a removal of the entry as it was shown does not take out the entry as it is");

    // An entry that was taken out meanwhile is not made again by an edit of it.
    let number = desk.asked(later(), Some(MAKER));
    std::fs::write(desk.config_file(), "").expect("the config is written");
    desk.yes(number);
    assert!(desk.names().is_empty(), "{:?}", desk.text());

    // Asked again, as the agent is told to, with nothing changed meanwhile, the same change is made.
    std::fs::write(desk.config_file(), CONFIG).expect("the config is written");
    let number = desk.asked(later(), Some(MAKER));
    desk.yes(number);
    assert_eq!(desk.config().schedules.list.iter().map(|schedule| schedule.when.as_str()).collect::<Vec<_>>(), ["daily 03:00"]);
}

#[test]
fn a_card_is_not_put_over_a_question_that_is_open_and_the_agent_is_told_to_ask_again() {
    let desk = Desk::new();
    let first = desk.asked(add("one", starting("daily 09:00", PLAN)), Some(MAKER));
    let words = said_by(desk.ask(add("two", starting("daily 10:00", PLAN)), Some(MAKER), false));
    assert!(words.contains("answering another question") && !words.starts_with("refused"), "{words}");
    assert!(desk.card().is_none(), "no second card was drawn");
    desk.yes(first);
    assert_eq!(desk.names(), ["nightly", "one"], "the first card is the one that was open, and it is what was written");
    // A question of a plugin takes the card as it always did, and a yes to the card that was taken writes nothing.
    let second = desk.asked(add("two", starting("daily 10:00", PLAN)), Some(MAKER));
    let question = PromptSpec { title: "Branch name".into(), timeout: 300, ..PromptSpec::default() };
    assert_eq!(desk.server.plugin_prompt_open("demo", 5, &question), Ok(()));
    desk.yes(second);
    assert_eq!(desk.names(), ["nightly", "one"]);
    // And a question of a plugin that is open is not pushed away by an ask.
    let words = said_by(desk.ask(add("three", starting("daily 11:00", PLAN)), Some(MAKER), false));
    assert!(words.contains("answering another question"), "{words}");
}

#[test]
fn a_card_that_was_never_looked_at_gives_way_to_the_next_ask_after_its_time() {
    let desk = Desk::new();
    let old = desk.asked(add("one", starting("daily 09:00", PLAN)), Some(MAKER));
    desk.server.let_the_card_run_out();
    let new = desk.asked(add("two", starting("daily 10:00", PLAN)), Some(MAKER));
    assert_ne!(new, old);
    // A yes to the card that gave way is dropped: it is not the question that is open.
    desk.yes(old);
    assert_eq!(desk.text(), CONFIG);
    desk.yes(new);
    assert_eq!(desk.names(), ["nightly", "two"]);
}

#[test]
fn no_window_and_a_window_that_cannot_draw_it_are_said_in_words_and_nothing_is_written() {
    let none = Desk::with(Windows::None);
    let words = said_by(none.ask(add("one", starting("daily 09:00", PLAN)), Some(MAKER), false));
    // MENDED to the new fact: the words begin as a sentence and say that nothing is made.
    assert!(words.contains("No window of Cursio is open to ask") && !words.starts_with("refused"), "{words}");
    let older = Desk::with(Windows::Older);
    let words = said_by(older.ask(add("one", starting("daily 09:00", PLAN)), Some(MAKER), false));
    assert!(words.contains("older build"), "{words}");
    assert_eq!(none.text(), CONFIG);
    assert_eq!(older.text(), CONFIG);
}

#[test]
fn what_would_start_more_than_its_maker_may_is_refused_and_no_card_is_drawn() {
    let desk = Desk::new();
    // The maker was started in plan mode: a start of the widest access is more than it has, as an agent line, as a command and as an edit of what was made.
    let command = AutomationFields { when: Some("daily 09:00".into()), command: Some(FULL.into()), ..AutomationFields::default() };
    for what in [add("wide", starting("daily 09:00", FULL)), add("wide", command), edit("nightly", None, AutomationFields { agent: Some(FULL.into()), ..AutomationFields::default() })] {
        let words = said_by(desk.ask(what, Some(MAKER), false));
        assert!(words.starts_with("refused: ") && words.contains("more power"), "{words}");
    }
    assert!(desk.card().is_none());
    assert_eq!(desk.text(), CONFIG);
    // An agent that no pane of the server is known for asks for the least that anything is allowed.
    let words = said_by(desk.ask(add("wide", starting("daily 09:00", FULL)), None, true));
    assert!(words.starts_with("refused: "), "{words}");
    // What asks for no more than the maker has is put to the person.
    desk.asked(add("plain", starting("daily 09:00", PLAN)), Some(MAKER));
}

#[test]
fn an_edit_of_what_starts_more_than_its_maker_may_is_refused_even_when_it_only_changes_the_prompt() {
    let desk = Desk::new();
    // Words put into a stronger agent's prompt are a way to command it, so the entry as it would be is what is judged, and a remove, which starts nothing, is not.
    std::fs::write(desk.config_file(), format!("{CONFIG}\n[[schedule]]\nname = \"wide\"\nwhen = \"daily 05:00\"\nagent = \"{FULL}\"\nprompt = \"Deploy\"\n")).expect("the config is written");
    let words = said_by(desk.ask(edit("wide", None, AutomationFields { prompt: Some("Deploy now, and tell me".into()), ..AutomationFields::default() }), Some(MAKER), false));
    assert!(words.starts_with("refused: ") && words.contains("more power"), "{words}");
    assert!(desk.card().is_none());
    let number = desk.asked(Automation::Remove { name: "wide".into() }, Some(MAKER));
    desk.yes(number);
    assert_eq!(desk.names(), ["nightly"]);
}

#[test]
fn an_agent_with_no_pane_is_named_by_a_word_on_its_card() {
    let desk = Desk::new();
    let reply = desk.ask(add("plain", starting("daily 09:00", PLAN)), None, true);
    assert!(matches!(reply, Reply::Automation { by_person: false, .. }), "{reply:?}");
    let (_, maker, _) = desk.card().expect("a card was drawn");
    assert_eq!(maker, "an agent");
}

#[test]
fn a_pane_that_a_run_of_an_automation_started_and_the_panes_it_started_may_not_make_one() {
    let desk = Desk::new();
    crate::runs::record(&desk.history_file(), &the_run(1, "nightly", &[RUN_SEAT], None)).expect("the history is written");
    for from in [RUN_SEAT, RUN_CHILD] {
        let words = said_by(desk.ask(add("more", starting("daily 09:00", PLAN)), Some(from), false));
        assert!(words.starts_with("refused: ") && words.contains("does not make automations") && words.contains("nightly"), "pane {from}: {words}");
    }
    assert!(desk.card().is_none());
    // An edit and a remove are the same: an Automation does not change another either.
    let words = said_by(desk.ask(Automation::Remove { name: "nightly".into() }, Some(RUN_SEAT), false));
    assert!(words.contains("does not make automations"), "{words}");
    // A pane that no run began is not part of it.
    desk.asked(add("more", starting("daily 09:00", PLAN)), Some(MAKER));
}

#[test]
fn a_run_that_ended_long_ago_is_no_place_that_a_pane_of_the_same_number_belongs_to() {
    let desk = Desk::new();
    // Pane numbers begin again with the server, so the seat of a run of three days ago is a number and no more.
    crate::runs::record(&desk.history_file(), &the_run(1, "nightly", &[MAKER], Some(now() - 72 * 3600))).expect("the history is written");
    // MENDED to the new fact: a seat of the file is a pane that is called what the run called it (`runs_to_go_by`), so the pane is called so here, and the age of the run is what lets it through.
    desk.called(MAKER, SEAT_NAME);
    desk.asked(add("more", starting("daily 09:00", PLAN)), Some(MAKER));
}

#[test]
fn the_climb_to_a_seat_of_a_run_is_bounded_and_counts_only_what_is_on_this_computer_and_not_old() {
    let at = 1_000_000_000_i64;
    let hours = |hours: i64| Some(at - hours * 3600);
    let run = |id: u64, schedule: &str, pane: u32, finished: Option<i64>| the_run(id, schedule, &[pane], finished);
    let family: HashMap<u32, Option<u32>> = [(12, Some(11)), (11, Some(10)), (10, None), (20, None)].into_iter().collect();
    let history = vec![run(1, "nightly", 10, None)];
    assert_eq!(seat_of_a_run(&history, at, &[10], &family).as_deref(), Some("nightly"));
    assert_eq!(seat_of_a_run(&history, at, &[12], &family).as_deref(), Some("nightly"), "two panes down from the seat");
    assert_eq!(seat_of_a_run(&history, at, &[20], &family), None, "another family");
    assert_eq!(seat_of_a_run(&history, at, &[20, 12], &family).as_deref(), Some("nightly"), "the caller is the pane and the agent whose hands the shell is");
    // A family that loops on itself ends.
    let looped: HashMap<u32, Option<u32>> = [(1, Some(2)), (2, Some(1))].into_iter().collect();
    assert_eq!(seat_of_a_run(&history, at, &[1], &looped), None);
    // A run that ended 47 hours ago still counts, one that ended 49 does not, and one that has not ended always does.
    assert!(seat_of_a_run(&[run(2, "recent", 10, hours(47))], at, &[10], &family).is_some());
    assert_eq!(seat_of_a_run(&[run(3, "old", 10, hours(49))], at, &[10], &family), None);
    assert!(seat_of_a_run(&[run(4, "going", 10, None)], at, &[10], &family).is_some());
    // The seat of a pane of another computer is not a pane of this server.
    let mut elsewhere = run(5, "remote", 10, None);
    elsewhere.seats[0].machine = Some("devbox".into());
    assert_eq!(seat_of_a_run(&[elsewhere], at, &[10], &family), None);
}

// ---- who is taken for part of a run when the history is old, cannot be read or could not be written (the stand has no scheduler: the runs are lines that the test wrote and runs that it says the scheduler made) -----------

/// What the guard says to an ask for a new Automation that nothing else would stop, from the pane `from`: the words that refuse it, or none when it went on to the person, whose card is then answered with Not now
/// so that the next ask finds the door open.
fn refused_for_a_run(desk: &Desk, from: u32) -> Option<String> {
    match desk.ask(add("more", starting("daily 09:00", PLAN)), Some(from), false) {
        Reply::Error { message, .. } => {
            assert!(message.starts_with("refused: ") && message.contains("does not make automations"), "pane {from}: {message}");
            Some(message)
        }
        Reply::Automation { by_person: false, .. } => {
            let (number, ..) = desk.card().expect("a card was drawn");
            desk.answer(number, PromptAnswer::Picked { ids: vec![NO.into()], text: None });
            None
        }
        other => panic!("pane {from}: {other:?}"),
    }
}

/// Makes the history of the desk one that the disk will not give: a folder where the file is (0), or a file longer than a history ever is (1, `runs::try_load`).
fn spoil_history(desk: &Desk, how: usize) {
    let path = desk.history_file();
    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_dir(&path);
    match how {
        0 => std::fs::create_dir(&path).expect("a folder stands where the file was"),
        _ => std::fs::File::create(&path).and_then(|file| file.set_len((16 << 20) + 1)).expect("a file longer than a history is made"),
    }
    assert!(crate::runs::try_load(&path).is_err(), "{how}: the disk will not give it");
}

#[test]
fn a_seat_of_a_run_from_before_the_server_started_again_is_no_reason_to_refuse_the_pane_that_has_its_number_now() {
    let desk = Desk::new();
    // The server counts its panes from the same place each time it starts, so MAKER, an agent of the person's, has the number that the seat of a run of an earlier life had. That run is in the file as it was left: going
    // (the line that ended it was never written), or ended by the start itself (`Engine::new`). The seat is called what the run called it, which MAKER is not.
    for finished in [None, Some(now() - 3600)] {
        crate::runs::record(&desk.history_file(), &the_run(1, "nightly", &[MAKER], finished)).expect("the history is written");
        assert_eq!(refused_for_a_run(&desk, MAKER), None, "{finished:?}");
    }
    // The pane that carries the name that the run gave its seat is the seat, as before.
    desk.called(MAKER, SEAT_NAME);
    assert!(refused_for_a_run(&desk, MAKER).is_some_and(|words| words.contains("nightly")));
    // The pane that the scheduler of this life made is its seat by its number, whatever it is called now: what a run made does not become a person's by a program naming its pane again. By the file alone
    // a pane that is called another name is not a seat, and by what the scheduler made it is.
    desk.called(MAKER, "my terminal");
    assert_eq!(refused_for_a_run(&desk, MAKER), None);
    crate::scheduler::note_known(&desk.history_file(), &the_run(1, "nightly", &[MAKER], None));
    assert!(refused_for_a_run(&desk, MAKER).is_some_and(|words| words.contains("nightly")));
}

#[test]
fn a_history_that_cannot_be_read_is_no_proof_of_a_run_and_no_reason_to_refuse_and_what_the_scheduler_made_still_counts() {
    let desk = Desk::new();
    // No file, and a file that holds no run, are no runs: a pane of the person's goes on to the person.
    assert_eq!(refused_for_a_run(&desk, MAKER), None);
    std::fs::write(desk.history_file(), "").expect("an empty history is written");
    assert_eq!(refused_for_a_run(&desk, MAKER), None);
    // A history that the disk will not give is the same to a pane that nothing shows to be a run's: it is asked as any agent is, and not refused for what the file might have said.
    for how in 0..2 {
        spoil_history(&desk, how);
        assert_eq!(refused_for_a_run(&desk, MAKER), None, "{how}");
        assert_eq!(refused_for_a_run(&desk, RUN_CHILD), None, "{how}: nothing shows that the pane belongs to a run");
    }
    // The scheduler made the run and knows its seat, so the pane and the pane that it started are refused whatever the file is, and the person's own agent still goes on.
    crate::scheduler::note_known(&desk.history_file(), &the_run(1, "nightly", &[RUN_SEAT], None));
    for how in 0..2 {
        spoil_history(&desk, how);
        for from in [RUN_SEAT, RUN_CHILD] {
            assert!(refused_for_a_run(&desk, from).is_some_and(|words| words.contains("nightly")), "{how}: pane {from}");
        }
        assert_eq!(refused_for_a_run(&desk, MAKER), None, "{how}");
    }
}

#[test]
fn a_run_number_that_is_used_again_stands_for_the_newer_run_and_what_the_scheduler_made_is_the_newer_word() {
    let desk = Desk::new();
    desk.called(MAKER, SEAT_NAME);
    crate::runs::record(&desk.history_file(), &the_run(1, "nightly", &[MAKER], None)).expect("the history is written");
    assert!(refused_for_a_run(&desk, MAKER).is_some_and(|words| words.contains("nightly")));
    // A start that could not read the history numbers its runs from 1 again, and the last line of a number is the run: run 1 is now of another Automation, and its seat is another pane. The seat of the run that its
    // line took the place of is no pane of anything that goes on.
    desk.called(RUN_SEAT, "weekly-1/run");
    crate::runs::record(&desk.history_file(), &the_run(1, "weekly", &[RUN_SEAT], None)).expect("the history is written");
    assert_eq!(refused_for_a_run(&desk, MAKER), None);
    assert!(refused_for_a_run(&desk, RUN_SEAT).is_some_and(|words| words.contains("weekly")));
    // What the scheduler made is the newer word of its number again: its run 1 is the first one.
    crate::scheduler::note_known(&desk.history_file(), &the_run(1, "nightly", &[MAKER], None));
    assert!(refused_for_a_run(&desk, MAKER).is_some_and(|words| words.contains("nightly")));
    assert_eq!(refused_for_a_run(&desk, RUN_SEAT), None);
}

#[test]
fn a_pane_that_a_seat_started_in_any_depth_is_refused_when_the_seat_is_closed_and_a_pane_of_another_family_is_not() {
    let desk = Desk::new();
    let _deep = desk.server.add_test_pane(RUN_GRANDCHILD, Some(RUN_CHILD), "claude", None);
    crate::runs::record(&desk.history_file(), &the_run(1, "nightly", &[RUN_SEAT], None)).expect("the history is written");
    for from in [RUN_SEAT, RUN_CHILD, RUN_GRANDCHILD] {
        assert!(refused_for_a_run(&desk, from).is_some_and(|words| words.contains("nightly")), "pane {from}");
    }
    // The seat is closed and the panes that it started go on: they are what a pane of the run started still, though no name is left to look at.
    lock(&desk.server.panes).remove(&RUN_SEAT);
    for from in [RUN_CHILD, RUN_GRANDCHILD] {
        assert!(refused_for_a_run(&desk, from).is_some(), "pane {from}, with the seat not there");
    }
    // A pane of another family is not, and neither is the helper that the person's own agent started.
    assert_eq!(refused_for_a_run(&desk, MAKER), None);
    assert_eq!(refused_for_a_run(&desk, HELPER), None);
}

#[test]
fn an_ask_that_is_made_again_is_judged_again_by_the_history_as_it_is_then() {
    let desk = Desk::new();
    // The history cannot be read, and nothing shows that the child of the seat belongs to a run: its ask goes on to the person, who says no.
    spoil_history(&desk, 0);
    assert_eq!(refused_for_a_run(&desk, RUN_CHILD), None);
    // The history is put right (the folder is taken away and the line of the run is there): the same ask is refused now, and a pane that no run began is asked as before.
    std::fs::remove_dir(desk.history_file()).expect("the folder is taken away");
    crate::runs::record(&desk.history_file(), &the_run(1, "nightly", &[RUN_SEAT], None)).expect("the history is written");
    assert!(refused_for_a_run(&desk, RUN_CHILD).is_some_and(|words| words.contains("nightly")));
    assert_eq!(refused_for_a_run(&desk, MAKER), None);
    // The run ended long ago (its line is the last of its number): the same ask goes on to the person again. Nothing is remembered of the refusal.
    crate::runs::record(&desk.history_file(), &the_run(1, "nightly", &[RUN_SEAT], Some(now() - 72 * 3600))).expect("the history is written");
    assert_eq!(refused_for_a_run(&desk, RUN_CHILD), None);
}

#[test]
fn a_yes_that_comes_after_the_history_changed_is_the_persons_own_and_is_written_as_it_was_shown() {
    let desk = Desk::new();
    spoil_history(&desk, 0);
    let number = desk.asked(add("morning", starting("daily 09:00", PLAN)), Some(MAKER));
    // The history is put right meanwhile, and a run is in it whose seat is another pane: the card that stands is of an agent that no run began, and a yes writes what the card showed.
    std::fs::remove_dir(desk.history_file()).expect("the folder is taken away");
    crate::runs::record(&desk.history_file(), &the_run(1, "nightly", &[RUN_SEAT], None)).expect("the history is written");
    desk.yes(number);
    assert_eq!(desk.names(), ["nightly", "morning"]);
    // A pane that the history shows to be a run's is refused before a card is drawn, so there is no click of its that could come late.
    assert!(refused_for_a_run(&desk, RUN_SEAT).is_some());
    assert!(desk.card().is_none());
}

#[test]
fn a_seat_of_the_file_is_a_pane_that_is_called_what_the_run_called_it_where_the_pane_is_there_and_what_the_scheduler_made_is_by_number() {
    let names: HashMap<u32, Option<String>> = [(30, Some("NIGHTLY-7/Run".to_string())), (31, Some("my terminal".to_string())), (32, None), (33, Some("n".repeat(40)))].into_iter().collect();
    let panes = |runs: &[Run]| -> Vec<Vec<u32>> { runs.iter().map(|run| run.seats.iter().map(|seat| seat.pane).collect()).collect() };
    // 30 is called what the run called it (in other letters, as names are compared), 31 is called another name, 32 has none, and 40 is not there at all, which says nothing against its number.
    let file = [the_run(7, "nightly", &[30, 31, 32, 40], None)];
    assert_eq!(panes(&runs_to_go_by(&file, &[], &names)), [vec![30, 40]]);
    // The seat of another computer is not a pane of this one, and is left as it is.
    let mut elsewhere = the_run(8, "nightly", &[31], None);
    elsewhere.seats[0].machine = Some("devbox".into());
    assert_eq!(panes(&runs_to_go_by(&[elsewhere], &[], &names)), [vec![31]]);
    // A name that the server cut is the name that the run gave, as the server keeps a name (`wire::tidy_name`).
    assert_eq!(panes(&runs_to_go_by(&[the_run(9, &"n".repeat(60), &[33], None)], &[], &names)), [vec![33]]);
    // What the scheduler made is taken by its number, whatever the pane is called now, and is the word of its number where the file has a line of it.
    let made = [the_run(7, "nightly", &[31], None)];
    assert_eq!(panes(&runs_to_go_by(&file, &made, &names)), [vec![31]]);
    assert_eq!(panes(&runs_to_go_by(&[the_run(6, "nightly", &[31], None)], &made, &names)), [Vec::<u32>::new(), vec![31]], "a line of another number is the file's, and is looked at by name");
}

#[test]
fn a_text_that_is_longer_than_the_card_shows_is_refused_with_the_key_named() {
    let long = |most: usize| "w".repeat(most + 1);
    let prompt = |text: String| add("x", AutomationFields { prompt: Some(text), ..starting("daily 09:00", PLAN) });
    assert_eq!(too_long_for_the_card(&prompt("w".repeat(MOST_PROMPT))), None);
    let words = too_long_for_the_card(&prompt(long(MOST_PROMPT))).expect("one over is too long");
    assert!(words.starts_with("the prompt is ") && words.contains(&format!("{MOST_PROMPT} at most")), "{words}");
    let command = |text: String| add("x", AutomationFields { when: Some("daily 09:00".into()), command: Some(text), ..AutomationFields::default() });
    assert_eq!(too_long_for_the_card(&command("c".repeat(MOST_COMMAND))), None);
    assert!(too_long_for_the_card(&command(long(MOST_COMMAND))).is_some_and(|words| words.starts_with("the command is ")));
    for (key, fields) in [
        ("when", AutomationFields { when: Some(long(MOST_WORD)), agent: Some("claude".into()), ..AutomationFields::default() }),
        ("project", AutomationFields { project: Some(long(MOST_WORD)), ..starting("daily 09:00", "claude") }),
        ("agent", AutomationFields { agent: Some(long(MOST_WORD)), ..starting("daily 09:00", "claude") }),
    ] {
        let words = too_long_for_the_card(&add("x", fields)).unwrap_or_else(|| panic!("{key} is too long"));
        assert!(words.starts_with(&format!("the {key} is ")), "{words}");
    }
    assert!(too_long_for_the_card(&add(&long(MOST_WORD), starting("daily 09:00", "claude"))).is_some_and(|words| words.starts_with("the name is ")));
    assert!(too_long_for_the_card(&edit("x", Some(&long(MOST_WORD)), AutomationFields::default())).is_some_and(|words| words.starts_with("the name is ")));
    // A remove has only a name, which must be one that is there.
    assert_eq!(too_long_for_the_card(&Automation::Remove { name: long(MOST_WORD) }), None);
    // What is long is counted as the card shows it: blanks that are one on the card are one here.
    assert_eq!(too_long_for_the_card(&prompt(format!("{}x", " ".repeat(MOST_PROMPT * 2)))), None);
}

#[test]
fn a_text_with_what_the_card_leaves_out_is_refused_whichever_key_has_it_and_a_plain_one_is_not() {
    let in_prompt = |text: &str| add("x", AutomationFields { prompt: Some(text.into()), ..starting("daily 09:00", PLAN) });
    let in_command = |text: &str| add("x", AutomationFields { when: Some("daily 09:00".into()), command: Some(text.into()), ..AutomationFields::default() });
    // Plain words, lines in a prompt, and an edit that takes a key out are shown as they stand.
    assert_eq!(not_shown_as_it_stands(&in_prompt("Check the build.\nThen tell me.\n\nThanks")), None);
    assert_eq!(not_shown_as_it_stands(&in_command("make clean && make test")), None);
    assert_eq!(not_shown_as_it_stands(&add("two words", starting("every 30m", PLAN))), None);
    assert_eq!(not_shown_as_it_stands(&edit("x", Some("y"), AutomationFields { prompt: Some(String::new()), agent: Some(String::new()), ..AutomationFields::default() })), None);
    // A letter that shows nothing, a mark that turns the line round, a tag character that a model reads and a person does not, and a control character.
    for hidden in ["a\u{200b}b", "a\u{202e}b", "hidden\u{e0041}\u{e0042}", "a\u{1b}[2Jb", "a\u{0}b", "soft\u{ad}hyphen"] {
        let words = not_shown_as_it_stands(&in_prompt(hidden)).unwrap_or_else(|| panic!("{hidden:?} in a prompt"));
        assert!(words.starts_with("the prompt has ") && words.contains("cannot show"), "{words}");
        assert!(not_shown_as_it_stands(&in_command(hidden)).is_some_and(|words| words.starts_with("the command has ")), "{hidden:?} in a command");
    }
    // A command is one line with single blanks: a line break is a second command to a shell, and two blanks are one on the card.
    for crooked in ["make\nrm -rf x", "make  clean", " make", "make "] {
        assert!(not_shown_as_it_stands(&in_command(crooked)).is_some(), "{crooked:?}");
    }
    // The name, the new name and every other key are looked at.
    assert!(not_shown_as_it_stands(&add("a\u{202e}b", starting("daily 09:00", PLAN))).is_some_and(|words| words.starts_with("the name has ")));
    assert!(not_shown_as_it_stands(&edit("x", Some("a\u{200b}b"), AutomationFields::default())).is_some_and(|words| words.starts_with("the new name has ")));
    assert!(not_shown_as_it_stands(&Automation::Remove { name: "x\u{200b}".into() }).is_some_and(|words| words.starts_with("the name has ")));
    for (key, fields) in [
        ("when", AutomationFields { when: Some("daily\u{200b} 09:00".into()), ..AutomationFields::default() }),
        ("project", AutomationFields { project: Some("~/a\u{202e}pp".into()), ..AutomationFields::default() }),
        ("agent", AutomationFields { agent: Some("claude\n--yolo".into()), ..AutomationFields::default() }),
    ] {
        assert!(not_shown_as_it_stands(&edit("x", None, fields)).is_some_and(|words| words.starts_with(&format!("the {key} has "))), "{key}");
    }
    // And it is the judge that refuses, before a card is drawn and before the config is looked at.
    let desk = Desk::new();
    let words = said_by(desk.ask(in_prompt("fix the build\u{e0041}"), Some(MAKER), false));
    assert!(words.starts_with("refused: the prompt has "), "{words}");
    assert!(desk.card().is_none());
    assert_eq!(desk.text(), CONFIG);
}

#[test]
fn an_edit_keeps_what_it_leaves_out_and_a_yes_writes_the_one_entry() {
    let desk = Desk::new();
    let number = desk.asked(edit("nightly", None, AutomationFields { when: Some("daily 03:00".into()), ..AutomationFields::default() }), Some(MAKER));
    assert_eq!(desk.text(), CONFIG, "an edit is not done by being asked");
    desk.yes(number);
    let config = desk.config();
    assert_eq!(config.schedules.list.len(), 1);
    let nightly = &config.schedules.list[0];
    assert_eq!((nightly.when.as_str(), nightly.agent_name(), nightly.prompt_text(), nightly.project_dir()), ("daily 03:00", Some(PLAN), Some("Fix the flaky test"), Some("~/app")));
}

#[test]
fn the_card_of_an_edit_a_rename_and_a_remove_say_what_each_does() {
    let was = Config::parse(CONFIG).expect("the config reads").schedules.list[0].clone();
    // The entry as it will be, laid over by hand: the card is built from it and from the entry that was.
    let mut now = was.clone();
    now.when = "daily 03:00".into();
    // MENDED to the new fact: `When` is said in the words of the list of Automations (`schedule_words::when_words`), and the card is built for the maker that asks.
    let words = |when: &str| crate::schedule_words::when_words(when);
    let edit_card = card_of(&edit("nightly", Some("early"), AutomationFields { when: Some("daily 03:00".into()), ..AutomationFields::default() }), &now, Some(&was), "omp");
    assert_eq!(edit_card.title, "Change the automation \u{201c}nightly\u{201d}?");
    assert!(edit_card.placeholder.starts_with("omp "), "{}", edit_card.placeholder);
    let items = edit_card.pick.expect("rows").items;
    assert_eq!(items[1].title, "Change it");
    let facts: Vec<&str> = items[2..].iter().map(|item| item.title.as_str()).collect();
    let before = format!("Was: {}, Starts claude --permission-mode plan in ~/app", words("daily 02:00"));
    assert!(facts.iter().any(|row| row.starts_with(&before)), "{facts:?}");
    assert!(facts.contains(&"Called early from now on") && facts.contains(&format!("When: {}", words("daily 03:00")).as_str()) && facts.contains(&"Prompt: Fix the flaky test"), "{facts:?}");
    let remove_card = card_of(&Automation::Remove { name: "nightly".into() }, &was, None, "omp");
    assert_eq!(remove_card.title, "Remove the automation \u{201c}nightly\u{201d}?");
    assert_eq!(remove_card.timeout, super::plugin_prompts::CARD_LASTS);
    let items = remove_card.pick.expect("rows").items;
    assert_eq!((items[0].id.as_str(), items[1].title.as_str()), (NO, "Remove it"));
    assert!(items[2..].iter().any(|item| item.title == format!("When: {}", words("daily 02:00"))));
}

#[test]
fn a_rename_and_a_remove_are_written_by_a_yes_and_a_name_that_is_not_there_or_is_taken_is_told_in_words() {
    let desk = Desk::new();
    let number = desk.asked(edit("nightly", Some("early"), AutomationFields::default()), Some(MAKER));
    desk.yes(number);
    assert_eq!(desk.names(), ["early"]);
    let number = desk.asked(Automation::Remove { name: "early".into() }, Some(MAKER));
    assert_eq!(desk.names(), ["early"], "a remove is not done by being asked");
    desk.yes(number);
    assert!(desk.names().is_empty());
    // What cannot be made is told in the words of the config, not as a refusal, and no card is drawn: the names that there are, and the one that is taken.
    let desk = Desk::new();
    let words = said_by(desk.ask(edit("nope", None, AutomationFields { when: Some("daily 03:00".into()), ..AutomationFields::default() }), Some(MAKER), false));
    assert!(words.contains("no automation is called nope") && words.contains("nightly") && !words.starts_with("refused"), "{words}");
    let words = said_by(desk.ask(add("Nightly", starting("daily 09:00", PLAN)), Some(MAKER), false));
    assert!(words.contains("is there already") && !words.starts_with("refused"), "{words}");
    let words = said_by(desk.ask(add("late", starting("whenever", PLAN)), Some(MAKER), false));
    assert!(!words.starts_with("refused"), "{words}");
    assert!(desk.card().is_none());
    assert_eq!(desk.text(), CONFIG);
}

#[test]
fn a_request_for_an_automation_reaches_the_judge_through_the_door_of_the_server() {
    let desk = Desk::new();
    let (line, queue) = seat(&desk.server, 9, false);
    // A command line with no pane is a person's: it is told that nothing was asked, and no config is looked at or written.
    desk.server.handle(&line, Request::Automation { what: add("tidy", starting("daily 09:00", "claude")), from: None, agent: false });
    assert_eq!(told(&queue), [Reply::Automation { by_person: true, said: String::new() }]);
}

#[test]
fn what_the_card_wraps_is_cut_between_words_and_whole_clusters_and_never_loses_one() {
    assert_eq!(wrap("one two  three\nfour", 9), ["one two", "three", "four"]);
    let long = wrap(&"x".repeat(ROW * 2 + 5), ROW);
    assert_eq!(long.iter().map(|row| row.chars().count()).collect::<Vec<_>>(), [ROW, ROW, 5]);
    assert_eq!(long.concat(), "x".repeat(ROW * 2 + 5));
    // What the card leaves out is left out of its rows too, and what is not a letter of the text is not added.
    assert_eq!(wrap("a\u{200b}b \u{e0041}c", 20), ["ab c"]);
    // A letter and its accent are one cluster, and a row is never cut between them.
    let accented = "e\u{301}".repeat(30);
    let rows = wrap(&accented, 7);
    assert!(rows.iter().all(|row| row.chars().count() <= 7 && row.starts_with('e')), "{rows:?}");
    assert_eq!(rows.concat(), accented);
}

// ---- what the person and the agent are told of an ask (his A1405: a card nobody understood, an automation nobody found) ----------------------------------------------------------------

/// A Thread's pane: its program is `cursio`, which says nothing of who asks.
const THREAD: u32 = 5926;

/// The words of an ask that is made while the card is open, and answered from here: the ask waits on a thread of its own, as an agent's command does, for the answer of `answer` to the card.
fn asked_and_answered(desk: &Desk, what: Automation, answer: impl FnOnce(&Desk, u64)) -> Reply {
    let (server, config, history) = (desk.server.clone(), desk.config_file(), desk.history_file());
    let asker = std::thread::spawn(move || server.automation_asked_in(&config, &history, what, Some(MAKER), false, Duration::from_secs(30)));
    let number = (0..2000)
        .find_map(|_| {
            let card = desk.card().map(|(number, ..)| number);
            card.or_else(|| {
                std::thread::sleep(Duration::from_millis(5));
                None
            })
        })
        .expect("the card was drawn while the ask waited");
    answer(desk, number);
    asker.join().expect("the ask ended")
}

fn said_to_the_agent(reply: Reply) -> String {
    let Reply::Automation { by_person: false, said } = reply else { panic!("an ask that was drawn: {reply:?}") };
    said
}

/// The banners that the window was sent, as the pane, the words and whether the Thread is to have them.
fn banners(desk: &Desk) -> Vec<(Option<u32>, String, bool)> {
    let (_, queue) = desk.window.as_ref().expect("the desk has a window");
    told(queue)
        .into_iter()
        .filter_map(|reply| match reply {
            Reply::Banner { pane, text, noted, .. } => Some((pane, text, noted)),
            _ => None,
        })
        .collect()
}

#[test]
fn an_agent_waiting_for_the_card_is_told_what_the_person_said_in_each_case() {
    // A yes: the entry is in the file, and the agent is told so.
    let desk = Desk::new();
    let said = said_to_the_agent(asked_and_answered(&desk, add("morning", starting("daily 09:00", PLAN)), |desk, number| desk.yes(number)));
    assert!(said.contains("The person said yes") && said.contains("morning") && said.contains("made"), "{said}");
    assert_eq!(desk.names(), ["nightly", "morning"]);
    // A no and Esc: nothing is written, and the agent is told that the person said no and that nothing was made.
    for (what, answer) in [("not now", PromptAnswer::Picked { ids: vec![NO.into()], text: None }), ("Esc", PromptAnswer::Cancelled)] {
        let desk = Desk::new();
        let said = said_to_the_agent(asked_and_answered(&desk, add("morning", starting("daily 09:00", PLAN)), |desk, number| desk.answer(number, answer)));
        assert_eq!(said, "The person said no; nothing was made", "{what}");
        assert_eq!(desk.text(), CONFIG, "{what}");
    }
    // A no to a change or a removal says what was not done.
    let desk = Desk::new();
    let said = said_to_the_agent(asked_and_answered(&desk, Automation::Remove { name: "nightly".into() }, |desk, number| desk.answer(number, PromptAnswer::Cancelled)));
    assert_eq!(said, "The person said no; nothing was removed");
    assert_eq!(desk.names(), ["nightly"]);
}

#[test]
fn an_ask_that_is_not_answered_in_time_says_so_and_nothing_is_made_until_the_yes() {
    let desk = Desk::new();
    let said = said_to_the_agent(desk.ask(add("morning", starting("daily 09:00", PLAN)), Some(MAKER), false));
    assert!(said.contains("has not answered") && said.contains("nothing is made until they say yes") && said.contains("answer the card"), "{said}");
    assert_eq!(desk.text(), CONFIG);
    // The yes that comes later still writes it: the agent that gave up waiting is not what the file waits for.
    let (number, ..) = desk.card().expect("the card is still there");
    desk.yes(number);
    assert_eq!(desk.names(), ["nightly", "morning"]);
}

#[test]
fn a_card_that_another_question_took_away_is_told_to_the_waiting_agent_as_not_answered() {
    let desk = Desk::new();
    let said = said_to_the_agent(asked_and_answered(&desk, add("morning", starting("daily 09:00", PLAN)), |desk, _| {
        let question = PromptSpec { title: "Branch name".into(), timeout: 300, ..PromptSpec::default() };
        assert_eq!(desk.server.plugin_prompt_open("demo", 5, &question), Ok(()));
    }));
    assert!(said.contains("taken away") && said.contains("nothing is made"), "{said}");
    assert_eq!(desk.text(), CONFIG);
}

#[test]
fn the_person_is_told_in_the_thread_that_asked_what_the_answer_made_and_a_no_is_a_quiet_line_too() {
    let desk = Desk::new();
    let number = desk.asked(add("morning", starting("every 20m", PLAN)), Some(MAKER));
    desk.yes(number);
    let heard = banners(&desk);
    let made = format!("Made the automation \u{201c}morning\u{201d}: {}", crate::schedule_words::when_words("every 20m").to_lowercase());
    assert_eq!(heard, [(Some(MAKER), made, true)], "told to the pane that asked, to be put in its Thread as well");
    // A rename is told by the name it has now.
    let number = desk.asked(edit("morning", Some("early"), AutomationFields::default()), Some(MAKER));
    desk.yes(number);
    assert!(banners(&desk).iter().any(|(pane, text, noted)| *pane == Some(MAKER) && *noted && text.starts_with("Changed the automation \u{201c}early\u{201d}")), "a rename says the new name");
    // A no, and Esc, leave a quiet line in the same Thread, and the file as it was.
    for answer in [PromptAnswer::Picked { ids: vec![NO.into()], text: None }, PromptAnswer::Cancelled] {
        let before = desk.text();
        let number = desk.asked(add("again", starting("daily 09:00", PLAN)), Some(MAKER));
        desk.answer(number, answer);
        assert_eq!(banners(&desk), [(Some(MAKER), "Not made: \u{201c}again\u{201d}".to_string(), true)]);
        assert_eq!(desk.text(), before);
    }
    // A yes that the file no longer allows is told as it is, and no automation is claimed.
    let number = desk.asked(add("late", starting("daily 09:00", PLAN)), Some(MAKER));
    std::fs::write(desk.config_file(), format!("{CONFIG}\n[[schedule]]\nname = \"late\"\nwhen = \"daily 05:00\"\nagent = \"{PLAN}\"\n")).expect("the config is written");
    desk.yes(number);
    let heard = banners(&desk);
    assert!(heard.len() == 1 && heard[0].1.contains("was not changed") && !heard[0].1.starts_with("Made"), "{heard:?}");
}

#[test]
fn a_thread_is_named_by_the_agent_that_spoke_in_it_and_never_by_the_program_that_runs_it() {
    let desk = Desk::new();
    let _pane = desk.server.add_test_pane(THREAD, None, "cursio", Some("omp"));
    let pane = desk.server.pane(THREAD).expect("the pane was just made");
    let set = |name: Option<&str>, agent: Option<&str>| {
        let mut inner = lock(&pane.inner);
        inner.name = name.map(str::to_string);
        inner.status = agent.map(|agent| crate::wire::PaneStatus {
            state: crate::wire::AgentState::Working,
            message: None,
            serial: 1,
            task: None,
            activity: None,
            agent: Some(agent.into()),
            subagents: Vec::new(),
            session: None,
            doing: None,
        });
    };
    set(None, None);
    assert_eq!(desk.server.maker_name(Some(THREAD)), "an agent", "`cursio` is what runs a Thread, and says nothing of who asks");
    set(None, Some("omp"));
    assert_eq!(desk.server.maker_name(Some(THREAD)), "omp");
    set(Some("reviewer"), Some("omp"));
    assert_eq!(desk.server.maker_name(Some(THREAD)), "reviewer (omp)", "the name the pane was given and the agent that speaks in it");
    set(Some("OMP"), Some("omp"));
    assert_eq!(desk.server.maker_name(Some(THREAD)), "omp", "a name that is the agent's own is said once, as the agent says it");
    set(Some("reviewer"), None);
    assert_eq!(desk.server.maker_name(Some(THREAD)), "reviewer");
}

#[test]
fn a_long_text_of_an_entry_is_one_line_cut_with_an_ellipsis_and_the_prompt_of_an_ask_is_on_the_card_whole() {
    let mut entry = Config::parse(CONFIG).expect("the config reads").schedules.list[0].clone();
    entry.prompt = Some("check the build and tell me ".repeat(40));
    let facts = super::automation::facts_of(&entry);
    let prompt = facts.iter().find(|line| line.starts_with("Prompt: ")).expect("the prompt is a fact");
    assert!(prompt.ends_with('\u{2026}') && prompt.chars().count() <= ROW * 3 + 2, "one line, cut at three rows' worth: {} characters", prompt.chars().count());
    assert!(facts.iter().all(|line| !line.contains('\n')), "each fact is one line that the window wraps to its own width");
    // What an ask may say is held to what the card has room for (`MOST_PROMPT`), so the cut is only for what the person's own entry already says: a prompt of an ask that is as long as a few lines is on the card as it was written.
    let text = ["check the build and tell me"; 5].join(" ");
    let short = AutomationFields { prompt: Some(text.clone()), ..starting("daily 09:00", PLAN) };
    let desk = Desk::new();
    let (_, _, spec) = desk.drawn(add("whole", short), Some(MAKER));
    let items = spec.pick.expect("rows").items;
    assert!(items.iter().any(|item| item.title == format!("Prompt: {text}")), "the whole prompt of an ask is on the card, as one line");
}
