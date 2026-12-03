//! The card of a subagent that an agent runs by itself, as data (his A1061a): how it stands, what its status line says and in which order, what its title and its model label
//! are, which of its steps are rows under it, and what asks about it. No window: what it draws is in `window_tests/native_subagent_card.rs`. The words of the states are asked
//! of the module (`phase_words`, `nothing_yet`), so that these tests pin which source speaks and never how a word is spelled.

use crate::chat::{Ask, AskKind, Item, Shape, Tool, ToolState};
use crate::chat_tools::{SUBAGENT, Tree};
use crate::chat_ui::subagent_card::{Hover, Ink, Mark, Phase, asks_here, doing_now, lifecycle_state, model_line, nothing_yet, phase_words, split_steps, status_of, title_of, unread};

fn call(id: &str, title: &str, kind: &str, parent: Option<&str>, state: ToolState) -> Item {
    Item::Tool(Tool {
        id: id.into(),
        title: title.into(),
        kind: kind.into(),
        state,
        details: Vec::new(),
        whole: Vec::new(),
        parent: parent.map(str::to_string),
        agent: None,
        args: None,
        purpose: None,
    })
}

fn user() -> Item {
    Item::User { text: "go".into(), queued: false, files: Vec::new() }
}

fn asking(call: Option<&str>, answered: bool) -> Item {
    let answer = answered.then(|| crate::chat::Answer { label: Some("Allow".into()), ok: true });
    Item::Ask(Box::new(Ask { id: 1, what: AskKind::Permission, title: "Run it".into(), details: Vec::new(), offers: vec!["Allow".into()], shape: Shape { call: call.map(str::to_string), ..Shape::default() }, answer }))
}

const ALL: [Phase; 6] = [Phase::Working, Phase::Waiting, Phase::Done, Phase::Failed, Phase::Stopped, Phase::Unreadable];

#[test]
fn how_a_subagent_stands_is_read_from_its_call_and_never_guessed() {
    use ToolState::{Done, Failed, Running, Stopped};
    assert_eq!(Phase::of(Running, false, false, false), Phase::Working);
    assert_eq!(Phase::of(Running, false, false, true), Phase::Waiting, "a question of its own that nobody answered");
    assert_eq!(Phase::of(Running, true, false, true), Phase::Unreadable, "a call that was told again was never told to end: whether it works is not known");
    assert_eq!(Phase::of(Running, false, true, true), Phase::Stopped, "the stop that this window sent beats what is not known");
    assert_eq!(Phase::of(Done, true, true, true), Phase::Done, "what ended is as it ended, whatever else is true of the call");
    assert_eq!(Phase::of(Failed, false, true, true), Phase::Failed);
    assert_eq!(Phase::of(Stopped, false, false, false), Phase::Stopped);
    assert!(Phase::Done.is_over() && Phase::Failed.is_over() && Phase::Stopped.is_over());
    assert!(!Phase::Working.is_over() && !Phase::Waiting.is_over() && !Phase::Unreadable.is_over());
}

#[test]
fn a_card_that_ended_under_this_windows_eyes_is_unread_until_it_is_opened() {
    assert!(unread(Phase::Done, false, false));
    assert!(!unread(Phase::Done, false, true), "opened once, it is read for good");
    assert!(!unread(Phase::Done, true, false), "a call told again from a session's history did not end under these eyes");
    for phase in ALL.into_iter().filter(|phase| *phase != Phase::Done) {
        assert!(!unread(phase, false, false), "{phase:?}: only a card that is done can be unread");
    }
    assert_eq!(Mark::of(Phase::Done, true), Mark::Unread);
    assert_eq!(Mark::of(Phase::Done, false), Mark::Done);
    assert_eq!(Mark::of(Phase::Working, true), Mark::Running, "an unread flag changes nothing for a card at work");
    let slugs: Vec<&str> = [Mark::Running, Mark::Waiting, Mark::Done, Mark::Unread, Mark::Failed, Mark::Stopped, Mark::Unknown].iter().map(|mark| mark.slug()).collect();
    let mut sorted = slugs.clone();
    sorted.sort_unstable();
    sorted.dedup();
    assert_eq!(sorted.len(), slugs.len(), "a script tells every mark by its own name: {slugs:?}");
}

#[test]
fn the_status_line_says_what_the_agent_says_then_the_step_at_work_then_nothing_yet() {
    let status = |says: Option<&str>, doing: Option<&str>| status_of(Phase::Working, says, doing, None).words;
    assert_eq!(status(Some("Reading the loaders"), Some("Reading src/a.rs")), "Reading the loaders", "its own word for where it is wins");
    assert_eq!(status(None, Some("Reading src/a.rs")), "Reading src/a.rs", "else the step that is at work");
    assert_eq!(status(None, None), nothing_yet(), "else Cursor's plain words for it");
    assert_eq!(status(Some("   \n  "), Some("")), nothing_yet(), "words that are only blank are no words");
    assert_eq!(status(Some("\n  Reading the loaders  \nand the tests"), None), "Reading the loaders", "ONE line: the first that has anything in it");
}

#[test]
fn a_status_that_is_too_long_is_cut_at_a_whole_cluster_of_a_bound_of_160() {
    let family = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}";
    let long = family.repeat(400);
    let words = status_of(Phase::Working, Some(&long), None, None).words;
    assert!(words.chars().count() <= 160, "{} chars", words.chars().count());
    assert!(long.starts_with(&words) && words.len().is_multiple_of(family.len()), "the cut is between two whole families, never inside one");
}

#[test]
fn the_other_states_say_one_word_each_and_only_work_moves_and_only_a_wait_is_warned() {
    // A card that is done says nothing: its dot says it, and a word that repeats the dot (`Completed` under each of six) is a second way of saying one thing.
    assert_eq!(phase_words(Phase::Done), "");
    let mut said: Vec<&str> = ALL.iter().filter(|phase| !matches!(**phase, Phase::Working | Phase::Done)).map(|phase| phase_words(*phase)).collect();
    assert!(said.iter().all(|words| !words.is_empty()));
    said.push(nothing_yet());
    said.sort_unstable();
    said.dedup();
    assert_eq!(said.len(), ALL.len() - 1, "each state that says something has its own words");
    for phase in ALL {
        let status = status_of(phase, Some("Reading the loaders"), Some("Reading src/a.rs"), Some("rate limit"));
        assert_eq!(status.moving, phase == Phase::Working, "{phase:?}");
        assert_eq!(status.ink == Ink::Warn, phase == Phase::Waiting, "{phase:?}: a word of a state takes warn, and only the wait is one that needs the person");
        if !matches!(phase, Phase::Working | Phase::Failed) {
            assert_eq!(status.words, phase_words(phase), "{phase:?}: what it said before is not what it is now");
        }
    }
}

#[test]
fn a_failure_says_why_where_the_subagent_printed_why_and_that_it_stopped_with_an_error_where_it_did_not() {
    assert_eq!(status_of(Phase::Failed, None, None, Some("rate limit hit\nretry at 12:00")).words, "rate limit hit");
    assert_eq!(status_of(Phase::Failed, None, None, None).words, phase_words(Phase::Failed));
    assert_eq!(status_of(Phase::Failed, None, None, Some("  \n ")).words, phase_words(Phase::Failed));
}

#[test]
fn a_title_is_what_it_was_sent_to_do_then_the_first_line_of_what_it_was_given_then_a_plain_word() {
    assert_eq!(title_of("Map the loaders", Some("ignored")), "Map the loaders");
    assert_eq!(title_of("Task", Some("\n  Audit the retry logic\nand then the rest")), "Audit the retry logic", "a call that is only the name of the tool is told by its brief");
    assert_eq!(title_of("Start subagent Ada", Some("Audit it")), "Audit it", "so is a stage that an adapter tells");
    let plain = title_of("Task", None);
    assert!(!plain.is_empty());
    assert_eq!(title_of("spawnAgent", Some("  \n ")), plain, "a brief with nothing in it is no brief");
    assert!(title_of(&"x".repeat(300), None).chars().count() <= 80, "a bound against a huge title");
}

#[test]
fn the_model_label_is_the_model_with_a_hover_else_the_kind_with_none() {
    let line = model_line(Some("explore"), Some("anthropic/claude-sonnet-4-5"), "omp", "Map the loaders").expect("a model is a label");
    assert_eq!(line.label, crate::pricing::short_name("anthropic/claude-sonnet-4-5"), "the short name that the lists give a model, with no word of where it was reached by");
    assert!(!line.label.contains('/'), "{}", line.label);
    assert_eq!(line.hover, Some(Hover { model: "anthropic/claude-sonnet-4-5".into(), kind: Some("explore".into()) }), "the hover has the whole name and the kind");
    let line = model_line(None, Some("gpt-5"), "codex", "t").expect("a model with no kind");
    assert_eq!((line.label.as_str(), line.hover), (crate::pricing::short_name("gpt-5").as_str(), Some(Hover { model: "gpt-5".into(), kind: None })));
    let line = model_line(Some("explore"), None, "omp", "Map the loaders").expect("a kind with no model");
    assert_eq!((line.label.as_str(), line.hover), ("explore", None), "there is nothing more to say of a kind, so it has no hover");
    assert_eq!(model_line(Some("explore"), None, "omp", "Explore the loaders"), None, "a kind that the title says already is not said twice");
    assert_eq!(model_line(Some("omp"), None, "omp", "t"), None, "the agent's own name is every helper's");
    assert_eq!(model_line(Some("task"), None, "omp", "t"), None, "so is the name of the tool that starts one");
    assert_eq!(model_line(None, Some("  "), "codex", "t"), None);
    assert_eq!(model_line(None, None, "codex", "t"), None);
}

#[test]
fn the_steps_that_began_a_subagent_are_rows_under_the_header_and_the_rest_are_what_it_opens_to() {
    let items = [
        user(),
        call("t1", "Map the loaders", SUBAGENT, None, ToolState::Running),
        call("t1:r", "Read src/a.rs", "read", Some("t1"), ToolState::Done),
        call("t1:Scout", "Look at the loaders", SUBAGENT, Some("t1"), ToolState::Running),
        call("t1:Scout:g", "Grep load", "search", Some("t1:Scout"), ToolState::Running),
        call("t1:Interact", "Interact with subagent Scout", SUBAGENT, Some("t1"), ToolState::Done),
    ];
    let tree = Tree::of(&items);
    let (nested, rest) = split_steps(&items, tree.steps(1));
    assert_eq!(nested, vec![3], "the helper of the helper is a row of its own");
    assert_eq!(rest, vec![2, 5], "a call and a stage of an adapter are steps: only a call that BEGAN a subagent is a row");
    let (nested, rest) = split_steps(&items, tree.steps(3));
    assert_eq!((nested, rest), (Vec::new(), vec![4]));
}

#[test]
fn a_question_that_nobody_answered_about_the_subagent_or_a_call_under_it_makes_it_wait() {
    let helper = |ask: Item| {
        [
            user(),
            call("h1", "Look", SUBAGENT, None, ToolState::Running),
            call("c1", "Run ls", "execute", Some("h1"), ToolState::Running),
            call("s1", "Dig", SUBAGENT, Some("h1"), ToolState::Running),
            call("s1:deep", "Read b.rs", "read", Some("s1"), ToolState::Running),
            call("h2", "Other", SUBAGENT, None, ToolState::Running),
            ask,
        ]
    };
    for (call, wanted) in [(Some("c1"), true), (Some("h1"), true), (Some("s1"), true), (Some("s1:deep"), true), (Some("h2"), false), (Some("nobody"), false), (None, false)] {
        let items = helper(asking(call, false));
        assert_eq!(asks_here(&items, &Tree::of(&items), 1), wanted, "a question about {call:?}");
    }
    let answered = helper(asking(Some("c1"), true));
    assert!(!asks_here(&answered, &Tree::of(&answered), 1), "an answered question waits for nobody");
    let items = helper(asking(Some("c1"), false));
    assert!(asks_here(&items, &Tree::of(&items), 1) && !asks_here(&items, &Tree::of(&items), 5), "the other helper does not wait for it");
    assert!(!asks_here(&items, &Tree::of(&items), 0), "a place that is no call asks nothing");
}

#[test]
fn what_it_does_now_is_the_last_step_at_work_and_never_a_subagent_that_has_a_row_of_its_own() {
    let items = [
        user(),
        call("h", "Look", SUBAGENT, None, ToolState::Running),
        call("h:1", "Read src/a.rs", "read", Some("h"), ToolState::Done),
        call("h:2", "Read src/b.rs", "read", Some("h"), ToolState::Running),
        call("h:s", "Dig", SUBAGENT, Some("h"), ToolState::Running),
    ];
    let tree = Tree::of(&items);
    let said = doing_now(&items, &tree, 1, "omp").expect("a step is at work");
    assert!(said.contains("b.rs") && !said.contains("a.rs"), "{said}");
    let items = [user(), call("h", "Look", SUBAGENT, None, ToolState::Running), call("h:1", "Read src/a.rs", "read", Some("h"), ToolState::Done), call("h:s", "Dig", SUBAGENT, Some("h"), ToolState::Running)];
    assert_eq!(doing_now(&items, &Tree::of(&items), 1, "omp"), None, "the subagent under it says what it does itself, in its own row");
}

/// The calls that Codex's adapter tells of two children: what each was sent to do, then a call for each stage of their lives, as the adapter titles them.
fn two_children() -> Vec<Item> {
    vec![
        user(),
        call("sp1", "Audit the retry logic", SUBAGENT, None, ToolState::Done),
        call("sp2", "Check the docs", SUBAGENT, None, ToolState::Done),
        call("a1", "Start subagent Ada", SUBAGENT, None, ToolState::Running),
        call("a2", "Start subagent Bo", SUBAGENT, None, ToolState::Running),
        call("a3", "Complete subagent Bo", SUBAGENT, None, ToolState::Done),
        call("a4", "Interact with subagent Ada", SUBAGENT, None, ToolState::Done),
    ]
}

#[test]
fn the_stages_that_codex_tells_of_a_child_are_steps_of_the_call_that_spawned_it() {
    let items = two_children();
    let tree = Tree::of(&items);
    assert_eq!([tree.parent(3), tree.parent(4)], [Some(1), Some(2)], "the first start is of the first spawn, and the second of the second");
    assert_eq!([tree.parent(5), tree.parent(6)], [Some(2), Some(1)], "the other stages are of the child that the start named");
    assert_eq!((tree.steps(1), tree.steps(2)), (&[3, 6][..], &[4, 5][..]));
    assert_eq!([tree.parent(1), tree.parent(2)], [None, None], "a spawn is a call of the turn");
    // Told again from one turn on, the tree is the same one.
    let again = Tree::of_from(&items, 0, &tree);
    assert_eq!((again.steps(1), again.steps(2)), (tree.steps(1), tree.steps(2)));
}

#[test]
fn a_stage_with_no_spawn_before_it_in_its_turn_is_nobodys_step_and_each_turn_pairs_by_itself() {
    let items = vec![
        user(),
        call("a1", "Start subagent Ada", SUBAGENT, None, ToolState::Done),
        call("a2", "Complete subagent Ada", SUBAGENT, None, ToolState::Done),
        user(),
        call("sp", "Audit the retry logic", SUBAGENT, None, ToolState::Done),
        call("a3", "Interact with subagent Ada", SUBAGENT, None, ToolState::Done),
        call("a4", "Start subagent Ada", SUBAGENT, None, ToolState::Running),
        call("own", "Start subagent Ada", SUBAGENT, Some("sp"), ToolState::Running),
    ];
    let tree = Tree::of(&items);
    assert_eq!([tree.parent(1), tree.parent(2)], [None, None], "a child that no spawn of the turn began");
    assert_eq!(tree.parent(5), None, "a stage that comes before the start of its child, in this turn, is nobody's");
    assert_eq!(tree.parent(6), Some(4), "the start pairs with the spawn of its own turn");
    assert_eq!(tree.parent(7), Some(4), "a call that said its parent keeps it");
}

#[test]
fn a_spawn_that_ended_is_at_work_while_its_child_is_and_ends_with_the_completion_of_it() {
    use ToolState::{Done, Failed, Running, Stopped};
    let stand = |stages: &[(&str, ToolState)], over: bool, own: ToolState| {
        let mut items = vec![user(), call("sp", "Audit the retry logic", SUBAGENT, None, own)];
        items.extend(stages.iter().enumerate().map(|(n, (title, state))| call(&format!("a{n}"), title, SUBAGENT, None, *state)));
        if over {
            items.push(Item::Footer { how: crate::chat::How::Fine, words: String::new(), secs: 1 });
        }
        let tree = Tree::of(&items);
        lifecycle_state(&items, &tree, 1, tree.state(&items, 1))
    };
    let start = |state| ("Start subagent Ada", state);
    assert_eq!(stand(&[start(Running)], false, Done), Running, "a start that is at work");
    assert_eq!(stand(&[start(Done)], false, Done), Running, "a child that started and that nothing said the end of, in a turn that goes on");
    assert_eq!(stand(&[start(Done)], true, Done), Done, "the same, in a turn that is over");
    assert_eq!(stand(&[start(Running)], true, Done), Stopped, "a start that was at work when the turn was cut");
    assert_eq!(stand(&[start(Done), ("Complete subagent Ada", Done)], false, Done), Done, "the completion ends it");
    assert_eq!(stand(&[start(Done), ("Complete subagent Ada", Running)], false, Done), Running, "a completion that is not over yet");
    assert_eq!(stand(&[start(Done), ("Complete subagent Ada", Failed)], false, Done), Failed, "a completion that failed");
    assert_eq!(stand(&[start(Done), ("Interrupt subagent Ada", Done)], false, Done), Stopped, "an interruption that is over");
    assert_eq!(stand(&[], false, Done), Done, "a call that has no stages is as it was");
    assert_eq!(stand(&[start(Running)], false, Failed), Failed, "and so is one that failed or is at work itself");
    assert_eq!(stand(&[start(Done)], false, Running), Running);
}

#[test]
fn what_it_does_now_is_a_stage_that_is_at_work_in_the_words_of_the_adapter() {
    let items = two_children();
    let tree = Tree::of(&items);
    let said = doing_now(&items, &tree, 1, "Codex").expect("the start of Ada is at work");
    assert!(said.contains("Ada") && !said.contains("Bo"), "{said}");
    let said = doing_now(&items, &tree, 2, "Codex").expect("the start of Bo is at work");
    assert!(said.contains("Bo"), "{said}");
}
