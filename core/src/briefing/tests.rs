//! The property of the briefing (`pack_agents_one_briefing_1128`, his A1147b: «мне не нужны хардкоды ... агенты должны понимать одинаково как через тред так и через туи где они и как работают»).
//!
//! THE PROPERTY: for every agent and both surfaces, the set of FACTS that the words carry is the same, whatever the agent. The facts are named in the code as data (`Fact`), so these tests count
//! facts and never match a sentence, and an agent may differ from another only where its card says so as data (the way it is reached: `vendors::delivery`; whether it has a question tool of its own:
//! `lacks_question_tool`). Where an agent has no way to be told on a surface the card says so and the test finds the cell empty for that reason alone.
//!
//! The tests go from the facts out to every place that tells them: the note of an agent's own screen and its hook, the Thread (the field and the note of the first turn, in `acp::tests`), the tool
//! server's `instructions` (in `mcp::tests`) and the built-in skill; and from the person's switches in. No test here starts an agent, and none reads a person's config: `with_kept` says which
//! lines are kept for the thread it runs on.

use super::*;
use crate::config::{ChatTools, Config};
use crate::hint::{Kept, Line};
use crate::vendors::VendorId;
use crate::vendors::delivery::ScreenWay;

/// The facts that reach `agent` on `surface` by the way that its card says (`vendors::delivery`), for a Thread that has the tools of the pane level and Cursio's question tool; none where the card says
/// that no way exists. The Thread is told for every agent (the system prompt or the first message); the screen by a start hook, by the skill (which is made for the surface that cannot tell which it is
/// on), or not at all.
fn told(agent: VendorId, surface: Surface, kept: Kept) -> Option<Vec<Fact>> {
    let card = agent.spec();
    match surface {
        Surface::Thread => Some(thread_briefing(Some(card), ChatTools::Panes, true, false, kept).facts()),
        Surface::Terminal => match card.delivery.screen {
            ScreenWay::StartHook => Some(briefing(Surface::Terminal, &Inputs::of_lines(kept)).facts()),
            ScreenWay::Skill => Some(briefing(Surface::Either, &Inputs::of_lines(kept)).facts()),
            ScreenWay::Nothing(_) => None,
        },
        Surface::Either => unreachable!("no agent reads on `Either`: it is for a place that serves both"),
    }
}

/// `facts` in the order of the words, as the briefing says them.
fn in_order(mut facts: Vec<Fact>) -> Vec<Fact> {
    facts.sort_by_key(|fact| Fact::IN_ORDER.iter().position(|other| other == fact));
    facts.dedup();
    facts
}

#[test]
fn every_fact_is_named_once_and_in_the_order_of_the_words() {
    // A match with no wildcard: a fact that is added and not put here does not compile, and one put here and not in the list fails below.
    fn place(fact: Fact) -> usize {
        match fact {
            Fact::Where => 0,
            Fact::Manual => 1,
            Fact::Tools => 2,
            Fact::Window => 3,
            Fact::Act => 4,
            Fact::Ask => 5,
            Fact::Plugins => 6,
            Fact::Pictures => 7,
            Fact::Who => 8,
            Fact::Visuals => 9,
            Fact::Name => 10,
        }
    }
    // Mended to the new fact: the window fact sits after the tools and before the rest, so the places after it moved by one.
    assert_eq!(Fact::IN_ORDER.map(place), [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10]);
    let mut names: Vec<&str> = Fact::IN_ORDER.iter().map(|fact| fact.name()).collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), Fact::IN_ORDER.len(), "a name for each fact, none twice");
    // The facts that a switch keeps are the core; the ones that only a Thread knows follow what the Thread has; the naming fact has the switch it had.
    let core: Vec<Fact> = Fact::IN_ORDER.into_iter().filter(|fact| fact.line().is_some_and(|line| line != Line::Name)).collect();
    assert_eq!(core, Fact::CORE, "the core is what the five switches keep");
    let only_a_thread: Vec<Fact> = Fact::IN_ORDER.into_iter().filter(|fact| fact.of_a_thread()).collect();
    assert_eq!(only_a_thread, [Fact::Tools, Fact::Window, Fact::Ask, Fact::Visuals]);
    assert_eq!(Fact::Name.line(), Some(Line::Name));
    // Each line keeps at least one fact and every fact is kept by at most one line.
    for line in Line::IN_ORDER {
        assert!(!line.facts().is_empty(), "{line:?} keeps no fact");
    }
    assert_eq!(Line::IN_ORDER.iter().map(|line| line.facts().len()).sum::<usize>(), Fact::CORE.len() + 1);
}

#[test]
fn every_agent_is_told_the_core_on_every_surface_it_has_a_way_for_and_the_same_facts_as_every_other() {
    let core = Fact::CORE.to_vec();
    let mut empty = Vec::new();
    for agent in VendorId::ALL {
        let card = agent.spec();
        // A Thread: the core, what the Thread has (its tools), and how to ask where the card says the agent has no question tool of its own. Nothing else, and nothing that is the agent's name.
        let thread = told(agent, Surface::Thread, Kept::TODAY).expect("a Thread tells every agent");
        let mut expected = core.clone();
        expected.push(Fact::Tools);
        if card.lacks_question_tool {
            expected.push(Fact::Ask);
        }
        // Mended to the new fact: an agent that window control is offered to, on a computer that has a window to lend, is also told what the person may lend it; no other agent is.
        if crate::screen::attended_agent::capabilities::offered_here(agent) {
            expected.push(Fact::Window);
        }
        assert_eq!(thread, in_order(expected), "{}: a Thread tells the core, its tools, how to ask only where the card says that the agent has no question tool, and the window only where it is offered", card.key);
        // Its own screen: the core, by the way the card says, or nothing where the card says there is no way (and says why).
        match told(agent, Surface::Terminal, Kept::TODAY) {
            Some(screen) => {
                assert_eq!(screen, core, "{}: the screen tells exactly the core", card.key);
                assert!(screen.iter().all(|fact| thread.contains(fact)), "{}: the screen tells nothing that the Thread does not", card.key);
            }
            None => {
                assert!(matches!(card.delivery.screen, ScreenWay::Nothing(reason) if !reason.is_empty()), "{}: a cell is empty only for the reason that the card gives", card.key);
                empty.push(card.key);
            }
        }
    }
    assert_eq!(empty.len(), 5, "the cells of the screen that no channel of Cursio's reaches: {empty:?}");
}

/// A report of the start of a session as the card's agent sends it from its hook (the event the card names).
fn start_report(card: &crate::vendors::VendorSpec) -> serde_json::Value {
    let words = card.hook_words;
    match (words.session_start_event, words.session_start.first()) {
        (Some(start), _) => serde_json::json!({"event": start}),
        (None, Some(name)) => serde_json::json!({"hook_event_name": name}),
        (None, None) => serde_json::json!({"hook_event_name": "SessionStart"}),
    }
}

#[test]
fn what_is_told_to_one_agent_is_told_to_another_with_the_same_data_and_nothing_here_asks_for_the_agent() {
    // On a screen: every agent whose card says a start hook is handed the SAME note by it, in the wrapping that its own hook wants.
    let note = crate::hint::note(false);
    let escaped = serde_json::to_string(&note).unwrap();
    let escaped = &escaped[1..escaped.len() - 1];
    let mut hooked = 0;
    for agent in VendorId::ALL {
        let card = agent.spec();
        if !matches!(card.delivery.screen, ScreenWay::StartHook) {
            continue;
        }
        hooked += 1;
        let reply = crate::hooks::session_start_note_reply(card.key, Some(&start_report(card)), true, || Some(note.clone())).unwrap_or_else(|| panic!("{}: the hook prints nothing", card.key));
        assert!(reply.contains(escaped) || reply.contains(&note), "{}: its hook does not hand its model the note: {reply}", card.key);
    }
    assert_eq!(hooked, 5);
    // In a Thread: agents with the same facts about themselves are told the same, byte for byte (the briefing takes no agent, so there is no word that one gets and another does not); the one
    // fact that differs is how to ask, and it differs by the mode that the card names, and only then.
    let thread = |card: &'static crate::vendors::VendorSpec| thread_briefing(Some(card), ChatTools::Panes, true, false, Kept::TODAY);
    // Mended to the new fact: the agents that window control is offered to are told what the person may lend them besides, which the others are not (`window_tests` holds that), so the comparison of what
    // the rest is the same takes that one line out of what they are told.
    let plain = |card: &'static crate::vendors::VendorSpec| thread(card).text().replace(&format!("\n{WINDOW}"), "");
    let cards: Vec<&'static crate::vendors::VendorSpec> = VendorId::ALL.into_iter().map(VendorId::spec).collect();
    // Mended to the new fact: an agent whose card says that it keeps the tools of a server out of its own list (`tool_search`) is told how to find them, so it is no longer told the same bytes as the others whose data
    // are the same. The cards that name no search are held to the same bytes as before, and a card that names one is held to differ from them by the words of the search and by nothing else.
    for lacks in [false, true] {
        for mode in [None, Some("Plan")] {
            let same: Vec<String> = cards
                .iter()
                .filter(|card| card.lacks_question_tool == lacks && card.acp_quirks.question_tool_in_one_mode().map(|own| own.mode) == mode && card.acp_quirks.tool_search().is_none())
                .map(|card| plain(card))
                .collect();
            assert!(same.windows(2).all(|pair| pair[0] == pair[1]), "lacks {lacks}, mode {mode:?}: agents with the same data are told different words");
            let searching = cards.iter().filter(|card| card.lacks_question_tool == lacks && card.acp_quirks.question_tool_in_one_mode().map(|own| own.mode) == mode);
            for card in searching {
                let Some(search) = card.acp_quirks.tool_search() else { continue };
                let told = plain(card);
                assert!(told.contains(&search_words(search)), "{}: the words of the search are in its briefing", card.key);
                if let Some(plain) = same.first() {
                    assert_eq!(&told.replace(&format!(" {}", search_words(search)), ""), plain, "{}: told what the others are, and the words of the search besides", card.key);
                }
            }
        }
    }
    for card in cards.iter().filter(|card| card.lacks_question_tool) {
        let words = thread(card).words_of(Fact::Ask).expect("the agent is told how to ask").to_string();
        let mode = card.acp_quirks.question_tool_in_one_mode().map(|own| own.mode);
        assert_eq!(words.starts_with("Outside "), mode.is_some(), "{}: the mode is said by the card's data, and only then", card.key);
        if let Some(mode) = mode {
            assert!(words.contains(mode), "{}: {words}", card.key);
        }
    }
}

#[test]
fn a_fact_that_only_a_thread_tells_is_told_by_a_thread_and_only_for_what_it_has() {
    let none = Inputs::of_lines(Kept::TODAY);
    let rich = Inputs { kept: Kept::TODAY, tools: Some("look".to_string()), ask: Ask::Ours, visuals: true, search: None, window: true };
    for surface in [Surface::Terminal, Surface::Either] {
        // Off a Thread the inputs that are a Thread's change nothing.
        assert_eq!(briefing(surface, &rich).facts(), briefing(surface, &none).facts(), "{surface:?}");
        assert_eq!(briefing(surface, &rich).text(), briefing(surface, &none).text(), "{surface:?}");
    }
    // A Thread always says what tools it has (it says that it has none), and says the rest where it has them.
    let bare = briefing(Surface::Thread, &none).facts();
    assert!(bare.contains(&Fact::Tools) && !bare.contains(&Fact::Ask) && !bare.contains(&Fact::Visuals) && !bare.contains(&Fact::Window), "{bare:?}");
    assert_eq!(briefing(Surface::Thread, &none).words_of(Fact::Tools), Some("You have none of Cursio's tools in this Thread."));
    let full = briefing(Surface::Thread, &rich);
    assert!(full.facts().contains(&Fact::Ask) && full.facts().contains(&Fact::Visuals) && full.facts().contains(&Fact::Window));
    assert!(full.words_of(Fact::Tools).is_some_and(|words| words.contains("look")), "the tools are said in the words that the inputs give");
    // Each of the four is its own input: one on does not bring another.
    for (inputs, only) in [
        (Inputs { tools: Some("look".to_string()), ..none.clone() }, None),
        (Inputs { ask: Ask::Ours, ..none.clone() }, Some(Fact::Ask)),
        (Inputs { visuals: true, ..none.clone() }, Some(Fact::Visuals)),
        (Inputs { window: true, ..none.clone() }, Some(Fact::Window)),
    ] {
        let extra: Vec<Fact> = briefing(Surface::Thread, &inputs).facts().into_iter().filter(|fact| !bare.contains(fact)).collect();
        assert_eq!(extra, only.into_iter().collect::<Vec<_>>());
    }
}

#[test]
fn where_is_the_one_fact_that_is_worded_for_the_surface_and_the_door_is_the_same_everywhere() {
    let mut heads = Vec::new();
    for surface in Surface::ALL {
        let where_words = fact_words(Fact::Where, surface);
        assert!(where_words.ends_with(WHERE_DOOR), "{surface:?}: the door that answers where am I is the same: {where_words}");
        heads.push(where_words);
    }
    heads.sort();
    heads.dedup();
    assert_eq!(heads.len(), Surface::ALL.len(), "each surface says its own place: a screen has a pane variable, a Thread has none to name");
    for fact in [Fact::Manual, Fact::Act, Fact::Plugins, Fact::Pictures, Fact::Who, Fact::Name, Fact::Tools, Fact::Window, Fact::Ask, Fact::Visuals] {
        let words: Vec<String> = Surface::ALL.into_iter().map(|surface| fact_words(fact, surface)).collect();
        assert!(words.windows(2).all(|pair| pair[0] == pair[1]), "{fact:?} is worded alike on every surface: {words:?}");
    }
}

#[test]
fn a_switch_that_is_off_takes_out_the_facts_it_keeps_on_every_surface_and_only_those() {
    for surface in Surface::ALL {
        let all = briefing(surface, &Inputs::of_lines(Kept::TODAY));
        for line in Line::SWITCHED {
            let kept = Kept::TODAY.with(line, false);
            let said = briefing(surface, &Inputs::of_lines(kept));
            let gone = line.facts();
            let left: Vec<Fact> = all.facts().into_iter().filter(|fact| !gone.contains(fact)).collect();
            assert_eq!(said.facts(), left, "{surface:?}, {line:?}: exactly its facts are gone");
            // The facts that stay keep their words, and their order.
            for fact in &left {
                assert_eq!(said.words_of(*fact), all.words_of(*fact), "{surface:?}, {line:?}, {fact:?}");
            }
            assert_eq!(said.lines().len(), said.facts().len(), "a line for each fact");
        }
        // All off is no briefing but what a Thread says of what it has: its tools are no line of the note, they follow what the Thread was given. The naming line is the one that is off until it is turned on.
        let of_what_it_has: &[Fact] = if surface == Surface::Thread { &[Fact::Tools] } else { &[] };
        let none = briefing(surface, &Inputs::of_lines(Kept::NONE));
        assert_eq!(none.facts(), of_what_it_has, "{surface:?}");
        assert_eq!(none.is_empty(), of_what_it_has.is_empty(), "{surface:?}");
        let named: Vec<Fact> = of_what_it_has.iter().copied().chain([Fact::Name]).collect();
        assert_eq!(briefing(surface, &Inputs::of_lines(Kept::NONE.with(Line::Name, true))).facts(), named, "{surface:?}");
        assert!(!all.facts().contains(&Fact::Name), "{surface:?}: naming is off in the note of today");
    }
}

#[test]
fn the_words_are_pure_one_line_for_each_fact_with_no_number_or_path_of_this_machine_and_the_same_every_time() {
    let inputs = [
        Inputs::of_lines(Kept::TODAY.with(Line::Name, true)),
        Inputs { kept: Kept::TODAY.with(Line::Name, true), tools: Some("look at what Cursio shows".to_string()), ask: Ask::OursOutside("Plan".to_string()), visuals: true, search: None, window: true },
        Inputs { kept: Kept::TODAY, tools: None, ask: Ask::Ours, visuals: false, search: None, window: false },
    ];
    for input in &inputs {
        for surface in Surface::ALL {
            let said = briefing(surface, input);
            assert_eq!(said.lines().len(), said.facts().len());
            let text = said.text();
            assert_eq!(text, text.trim(), "no space at either end");
            for (fact, words) in said.facts().into_iter().zip(said.lines()) {
                assert!(!words.is_empty() && !words.contains('\n') && !words.contains('\r') && !words.contains('\t'), "{surface:?} {fact:?}: one line: {words:?}");
                assert_eq!(words, words.trim(), "{surface:?} {fact:?}");
                // A number, a clock or an id is of this one session; the marks that stand for a number in a sentence are letters (`pane N`).
                assert!(!words.chars().any(|letter| letter.is_ascii_digit()), "{surface:?} {fact:?}: a number: {words}");
                for mine in ["/Users", "/private", "/tmp", "/home", "/var/", "C:\\"] {
                    assert!(!words.contains(mine), "{surface:?} {fact:?}: a place of this machine: {words}");
                }
                assert!(words.chars().count() <= 700, "{surface:?} {fact:?}: a fact is a sentence or two, not a page: {} characters", words.chars().count());
            }
            // The same bytes as many times as they are asked, and when the clock and the environment have moved.
            for _ in 0..3 {
                assert_eq!(briefing(surface, input).text(), text);
            }
        }
    }
}

/// Where a file of the source is a test: the folders and the files of the tests, which may write a sentence out to pin it.
fn is_test_file(path: &str) -> bool {
    path.contains("tests.rs") || path.contains("/tests/") || path.contains("window_tests/") || path.ends_with("_tests.rs") || path.contains("_tests/") || path.contains("testkit")
}

/// The part of a file that is not a test: up to the inline module of tests, with the comment lines taken out (a comment may name an agent to say why).
fn code_of(text: &str) -> String {
    let production = text.split("\n#[cfg(test)]\nmod ").next().unwrap_or(text);
    production.lines().filter(|line| !line.trim_start().starts_with("//")).collect::<Vec<_>>().join("\n")
}

fn source_files(dir: &std::path::Path, found: &mut Vec<std::path::PathBuf>) {
    for entry in std::fs::read_dir(dir).expect("the source folder").flatten() {
        let path = entry.path();
        if path.is_dir() {
            source_files(&path, found);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            found.push(path);
        }
    }
}

#[test]
fn the_words_of_the_facts_are_written_in_this_file_only_and_no_other_place_has_a_sentence_of_its_own() {
    let root = crate::testkit::tree::root().join("src");
    let mut files = Vec::new();
    source_files(&root, &mut files);
    let core = crate::testkit::tree::root().join("core/src");
    source_files(&core, &mut files);
    assert!(files.len() > 500, "the test looks at the source: {} files", files.len());
    // The beginning of the words of every fact on every surface: a place that writes the same sentence again says it a second time, and the two drift.
    let mut starts: Vec<String> = Vec::new();
    for fact in Fact::IN_ORDER {
        for surface in Surface::ALL {
            starts.push(fact_words(fact, surface).chars().take(40).collect());
        }
    }
    starts.sort();
    starts.dedup();
    let mut repeated = Vec::new();
    for path in &files {
        let name = path.strip_prefix(&root).or_else(|_| path.strip_prefix(&core)).unwrap().to_string_lossy().replace('\\', "/");
        if name == "briefing.rs" || is_test_file(&name) {
            continue;
        }
        let code = code_of(&std::fs::read_to_string(path).expect("a file of the source"));
        for start in &starts {
            if code.contains(start.as_str()) {
                repeated.push(format!("{name}: {start}"));
            }
        }
    }
    assert!(repeated.is_empty(), "a sentence of the briefing is written outside `briefing.rs`; ask `briefing` for it: {repeated:#?}");
}

#[test]
fn the_code_that_puts_the_words_together_names_no_agent() {
    // What is worded for an agent comes from its card as data (`vendors::delivery`, `lacks_question_tool`, `acp_quirks`); a branch on a name is a hardcode, and it is the thing that left an agent
    // without words before. The places that build or send the words: no `VendorId::` variant and no key of a card in what is code.
    let root = crate::testkit::tree::root().join("core/src");
    let keys: Vec<&str> = VendorId::ALL.into_iter().map(|agent| agent.spec().key).collect();
    for file in ["briefing.rs", "hint.rs", "acp/system_paragraph.rs", "acp/engine/paragraph.rs"] {
        let code = code_of(&std::fs::read_to_string(root.join(file)).expect("a file of the source"));
        for variant in ["Claude", "Codex", "Cursor", "Dsh", "Gemini", "Omp", "Pi", "OpenCode", "Grok", "Droid", "Hermes", "Antigravity", "Devin"] {
            assert!(!code.contains(&format!("VendorId::{variant}")), "{file} names the agent {variant}");
        }
        for key in &keys {
            assert!(!code.contains(&format!("\"{key}\"")), "{file} names the agent {key} by its key");
        }
    }
}

// ---- a test for each switch that keeps a line: `tell_where`, `tell_act`, `tell_plugins`, `tell_pictures`, `tell_sender`, and `agents_name_tabs` ----------------------------------------------

/// The config in which `tell_agents` is on and the switch of `line` is the opposite of its default: off for the five that are on, on for the naming line that is off.
fn config_with_the_switch_turned(line: Line) -> Config {
    let on = line == Line::Name;
    Config::parse(&format!("tell_agents = true\n{} = {on}\n", line.key())).expect("a config")
}

/// What turning the switch of `line` does to the facts: the facts of the note of today with it taken out, or with the naming fact added.
fn facts_after(line: Line) -> Vec<Fact> {
    let mut facts = Fact::CORE.to_vec();
    if line == Line::Name {
        facts.push(Fact::Name);
    } else {
        facts.retain(|fact| !line.facts().contains(fact));
    }
    facts
}

/// The switch of one line, followed to every place that tells it: the config's note, `cursio hint`, the hook's reply, the Thread (the field and the first message use `kept_now`) and the skill,
/// which only the naming switch rewrites. The tool server's `instructions` are held in `mcp::tests::briefing_words`.
fn a_switch_is_followed_everywhere(line: Line) {
    let config = config_with_the_switch_turned(line);
    let kept = config.note_kept();
    let expected = facts_after(line);
    let key = line.key();
    // The config's note is the briefing of the screen with exactly those facts.
    let screen = briefing(Surface::Terminal, &Inputs::of_lines(kept));
    assert_eq!(screen.facts(), expected, "{key}");
    assert_eq!(config.session_note(), Some(screen.text()), "{key}: the note that the hooks hand out");
    // `cursio hint` prints that note and counts its facts by name.
    let printed: serde_json::Value = serde_json::from_str(&crate::hint::output_of(Some(1), true, kept).expect("inside a pane")).expect("JSON");
    assert_eq!(printed["hint"], screen.text(), "{key}");
    assert_eq!(printed["facts"], serde_json::json!(expected.iter().map(|fact| fact.name()).collect::<Vec<_>>()), "{key}");
    // The hook of an agent that takes the note at its start carries it, as the card's own way wraps it, and carries no fact that the switch took out.
    let report = serde_json::json!({"hook_event_name": "SessionStart"});
    let reply = crate::hooks::session_start_note_reply("claude", Some(&report), true, || config.session_note()).expect("a start hook that carries the note");
    let said: serde_json::Value = serde_json::from_str(&reply).expect("JSON");
    assert_eq!(said["hookSpecificOutput"]["additionalContext"], screen.text(), "{key}");
    // A Thread asks the switch at its turn, and tells what the person keeps: with the field (the agents whose card says the system prompt) and with the first message.
    with_kept(kept, || {
        for surface in [Surface::Thread, Surface::Either] {
            assert_eq!(kept_now(), kept, "{key}");
            let facts = match surface {
                Surface::Thread => thread_briefing(Some(VendorId::Claude.spec()), ChatTools::Panes, false, false, kept_now()).facts(),
                _ => briefing(Surface::Either, &Inputs::of_lines(kept_now())).facts(),
            };
            let mut want = expected.clone();
            if surface == Surface::Thread {
                want.push(Fact::Tools);
                // Mended to the new fact: Claude is offered window control, so on a computer that has a window to lend its Thread tells that too, whatever the five switches keep.
                if crate::screen::attended_agent::capabilities::offered_here(VendorId::Claude) {
                    want.push(Fact::Window);
                }
            }
            assert_eq!(facts, in_order(want), "{key}, {surface:?}");
        }
    });
    // The skill is a file that a person links once: the five switches leave it as it is and the naming one rewrites it (`Library::follow_name_tabs`).
    let (named, plain) = (crate::library::builtin_cursio_skill_body(true), crate::library::builtin_cursio_skill_body(false));
    let name_words = fact_words(Fact::Name, Surface::Either);
    assert!(named.contains(&name_words) && !plain.contains(&name_words), "{key}");
    with_kept(kept, || assert_eq!(crate::library::builtin_cursio_skill_body(false), plain, "{key}: the file is not made from the switches of the five"));
}

macro_rules! a_test_for_the_switch {
    ($name:ident, $line:expr) => {
        #[test]
        fn $name() {
            a_switch_is_followed_everywhere($line);
        }
    };
}

a_test_for_the_switch!(tell_where_is_followed_by_the_note_the_hook_the_thread_and_the_hint, Line::Where);
a_test_for_the_switch!(tell_act_is_followed_by_the_note_the_hook_the_thread_and_the_hint, Line::Act);
a_test_for_the_switch!(tell_plugins_is_followed_by_the_note_the_hook_the_thread_and_the_hint, Line::Plugins);
a_test_for_the_switch!(tell_pictures_is_followed_by_the_note_the_hook_the_thread_and_the_hint, Line::Pictures);
a_test_for_the_switch!(tell_sender_is_followed_by_the_note_the_hook_the_thread_and_the_hint, Line::Sender);
a_test_for_the_switch!(agents_name_tabs_is_followed_by_the_note_the_hook_the_thread_and_the_hint, Line::Name);

#[test]
fn the_skill_says_the_core_and_its_description_routes_an_agent_that_has_no_start_note_to_it() {
    // The skill holds the whole briefing of the surface that cannot tell which it is on, as the lines kept by default, and then its commands.
    let body = crate::library::builtin_cursio_skill_body(false);
    let said = briefing(Surface::Either, &Inputs::of_lines(Kept::TODAY));
    assert!(body.contains(&said.text()) && said.facts() == Fact::CORE, "{body}");
    // The description is what an agent whose list of skills is shown from its start reads: it names Cursio and the case that sends the agent to the skill, and it stays within what the agents allow.
    let description = SKILL_DESCRIPTION;
    assert!(description.chars().count() <= 1024 && !description.contains('\n'), "{} characters", description.chars().count());
    assert!(description.contains("Cursio") && description.contains("$CURSIO_PANE"), "{description}");
    assert_eq!(crate::library::BUILTIN_CURSIO_SKILL_DESCRIPTION, description, "the skill's own description is that text");
    // No agent whose card says the skill is its way has the way without a folder to link it into: `vendors::delivery_tests` holds it.
    assert!(VendorId::ALL.into_iter().any(|agent| matches!(agent.spec().delivery.screen, ScreenWay::Skill)));
}
