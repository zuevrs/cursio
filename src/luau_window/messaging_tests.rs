//! What the half does for the messages of Threads (`Order::Messages`, `Order::Render`): which plugin draws is worked out from what runs and from the switches, an ask is answered with the tree that was read
//! from what the code returned or with the reason that there is none, and an ask that was given up, or whose plugin is not the one that draws, is never run. The example plugin `thread-layouts` runs in the
//! VM that a plugin check uses, on made-up messages that are lent as a Thread lends them, and what it returns is read by the same function that the half reads every answer with.

use std::sync::mpsc;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::half::{Half, Order, Said};
use super::world_tests::World;
use crate::plugin_check::{Ask, check_folder};
use crate::plugin_message::Role;
use crate::plugin_message::choice::Resolved;
use crate::plugin_message::subject::{self, BlockFact, BlockKind, Facts};
use crate::plugin_message::tree::{self, Node, Tree};
use crate::plugin_proto::{LUAU_SINCE, PluginStatus};

fn prose(text: &str) -> BlockFact {
    BlockFact { kind: BlockKind::Prose, level: 0, lang: String::new(), text: text.into() }
}

fn heading(text: &str) -> BlockFact {
    BlockFact { kind: BlockKind::Heading, level: 2, lang: String::new(), text: text.into() }
}

fn code(text: &str) -> BlockFact {
    BlockFact { kind: BlockKind::Code, level: 0, lang: "rust".into(), text: text.into() }
}

/// The message as a Thread lends it to a plugin.
fn lent(role: Role, ix: usize, text: &str, blocks: Vec<BlockFact>, files: &[&str], agent: &str) -> subject::Subject {
    subject::of(&Facts { role, session: "session-one", ix, text, blocks, files: files.iter().map(|name| name.to_string()).collect(), agent })
}

/// A plugin that asks to draw the messages of Threads, with this code, turned on in the world.
fn drawing_plugin(world: &World, id: &str, code: &str) {
    world.plugin_with(id, code, "[\"messages\"]");
    world.write(
        id,
        "plugin.toml",
        &format!("id = \"{id}\"\nname = \"Plugin {id}\"\nversion = \"0.1.0\"\nkind = \"luau\"\ncapabilities = [\"messages\"]\nengines = {{ cursio = \"{LUAU_SINCE}\" }}\n\n[messages]\napi = 1\n"),
    );
    world.approve(id);
}

/// A half whose words arrive on a channel.
fn half() -> (Half, mpsc::Receiver<Said>) {
    let (words, heard) = mpsc::channel();
    (Half::start(move |said| drop(words.send(said))), heard)
}

/// What the half says that `pick` takes, with the rest let go.
fn hear<T>(heard: &mpsc::Receiver<Said>, what: &str, mut pick: impl FnMut(Said) -> Option<T>) -> T {
    let by = Instant::now() + crate::testkit::slack_for(Duration::from_secs(20));
    loop {
        match heard.recv_timeout(by.saturating_duration_since(Instant::now())) {
            Ok(said) => {
                if let Some(found) = pick(said) {
                    return found;
                }
            }
            Err(_) => panic!("the half did not say {what} in time"),
        }
    }
}

fn running(heard: &mpsc::Receiver<Said>) {
    hear(heard, "that the plugins run", |said| match said {
        Said::Standing(standing) if !standing.is_empty() && standing.values().all(|status| *status == PluginStatus::Running) => Some(()),
        _ => None,
    });
}

fn drawing(heard: &mpsc::Receiver<Said>) -> Resolved {
    hear(heard, "who draws", |said| if let Said::Messages(resolved) = said { Some(resolved) } else { None })
}

/// Every answer that the half gives to an ask, in order, until the one for `last`.
fn rendered_until(heard: &mpsc::Receiver<Said>, last: u64) -> Vec<(u64, Result<Tree, String>)> {
    let mut seen = Vec::new();
    hear(heard, "an answer to the last ask", |said| {
        if let Said::Rendered { ticket, tree } = said {
            seen.push((ticket, tree));
            return (ticket == last).then_some(());
        }
        None
    });
    seen
}

fn ask(plugin: &str, ticket: u64, told: &subject::Subject, by: Instant) -> Order {
    Order::Render { plugin: plugin.into(), ticket, subject: told.json.clone(), blocks: told.blocks, by }
}

fn in_a_while() -> Instant {
    Instant::now() + crate::testkit::slack_for(Duration::from_secs(20))
}

const BODY: &str = "function render_message(subject)\n  return { kind = 'body' }\nend";

#[test]
fn the_half_says_which_plugin_draws_when_it_runs_and_is_chosen_and_gives_the_thread_back_when_it_is_not_chosen() {
    let world = World::new("window-half-messages-draws");
    drawing_plugin(&world, "layouts", BODY);
    let (half, heard) = half();
    half.send(Order::Messages(vec![]));
    half.send(Order::Sync(world.wanted(&["layouts"])));
    running(&heard);
    half.send(Order::Messages(vec!["layouts".into()]));
    match drawing(&heard) {
        Resolved::Plugin(provider) => assert_eq!((provider.id.as_str(), provider.roles), ("layouts", vec![Role::Agent, Role::User]), "a manifest that names no kind asks for both"),
        other => panic!("{other:?}"),
    }
    half.send(Order::Messages(vec![]));
    assert_eq!(drawing(&heard), Resolved::Stock, "the switch is the whole choice: off, and the Thread is Cursio's");
}

#[test]
fn a_plugin_that_is_turned_off_gives_the_thread_back_and_a_plugin_that_was_never_chosen_never_draws() {
    let world = World::new("window-half-messages-off");
    drawing_plugin(&world, "layouts", BODY);
    let (half, heard) = half();
    half.send(Order::Sync(world.wanted(&["layouts"])));
    running(&heard);
    half.send(Order::Messages(vec!["layouts".into()]));
    assert!(matches!(drawing(&heard), Resolved::Plugin(_)));
    half.send(Order::Sync(world.wanted(&[])));
    assert_eq!(drawing(&heard), Resolved::Stock, "a plugin that is not running draws nothing, though its switch is still on");
    half.send(Order::Sync(world.wanted(&["layouts"])));
    assert!(matches!(drawing(&heard), Resolved::Plugin(_)), "and when it runs again it draws again, since the switch never moved");
}

#[test]
fn two_switches_on_leave_every_message_to_cursio_and_the_log_of_each_plugin_says_why() {
    let world = World::new("window-half-messages-conflict");
    drawing_plugin(&world, "one", BODY);
    drawing_plugin(&world, "two", BODY);
    let (half, heard) = half();
    half.send(Order::Sync(world.wanted(&["one", "two"])));
    running(&heard);
    half.send(Order::Messages(vec!["one".into(), "two".into()]));
    assert_eq!(drawing(&heard), Resolved::Conflict(vec!["one".into(), "two".into()]));
    for id in ["one", "two"] {
        let log = world.log(id);
        assert!(log.contains("turn all but one off"), "the log of {id} says what to do: {log}");
    }
}

#[test]
fn an_ask_is_answered_with_the_tree_that_the_code_made_under_the_number_it_was_asked_under() {
    let world = World::new("window-half-messages-tree");
    drawing_plugin(
        &world,
        "layouts",
        "function render_message(subject)\n  return { kind = 'col', gap = 'sm', children = {\n    { kind = 'text', text = subject.role .. ':' .. subject.id .. ':' .. #subject.blocks },\n    { kind = 'block', index = 2 },\n  } }\nend",
    );
    let (half, heard) = half();
    half.send(Order::Sync(world.wanted(&["layouts"])));
    half.send(Order::Messages(vec!["layouts".into()]));
    assert!(matches!(drawing(&heard), Resolved::Plugin(_)));

    let told = lent(Role::Agent, 3, "one\n\ntwo", vec![prose("one"), prose("two")], &[], "omp");
    half.send(ask("layouts", 5, &told, in_a_while()));
    let answers = rendered_until(&heard, 5);
    let tree = answers.into_iter().find(|(ticket, _)| *ticket == 5).expect("the ask is answered").1.expect("a tree");
    assert!(!tree.body && tree.blocks == [1], "the second block is placed, and the whole message is not: {tree:?}");
    let Node::Col(frame) = &tree.root else { panic!("{:?}", tree.root) };
    let Node::Text(words) = &frame.children[0] else { panic!("{:?}", frame.children) };
    assert_eq!(words.text, format!("agent:{}:2", told.id), "the code was lent the role, the message's identity and its blocks");
}

#[test]
fn what_the_code_returns_that_is_not_a_tree_is_answered_with_the_reason_and_never_as_a_tree() {
    let world = World::new("window-half-messages-refused");
    drawing_plugin(
        &world,
        "layouts",
        "function render_message(subject)
  if subject.text == 'raise' then error('no layout today') end
  if subject.text == 'unknown' then return { kind = 'carousel' } end
  if subject.text == 'twice' then return { kind = 'col', children = { { kind = 'body' }, { kind = 'body' } } } end
  if subject.text == 'far' then return { kind = 'block', index = 9 } end
  if subject.text == 'both' then return { kind = 'col', children = { { kind = 'body' }, { kind = 'block', index = 1 } } } end
  if subject.text == 'acts' then return { kind = 'button', text = 'x' } end
  if subject.text == 'nothing' then return nil end
  return { kind = 'body' }
end",
    );
    let (half, heard) = half();
    half.send(Order::Sync(world.wanted(&["layouts"])));
    half.send(Order::Messages(vec!["layouts".into()]));
    assert!(matches!(drawing(&heard), Resolved::Plugin(_)));

    let cases = [
        ("raise", "no layout today"),
        ("unknown", "carousel"),
        ("twice", "second `body`"),
        ("far", "`index` is 9"),
        ("both", "use one of the two"),
        ("acts", "button"),
        ("nothing", "not a node"),
    ];
    for (at, (text, why)) in cases.iter().enumerate() {
        let told = lent(Role::Agent, at, text, vec![prose(text)], &[], "");
        let ticket = 10 + at as u64;
        half.send(ask("layouts", ticket, &told, in_a_while()));
        let got = rendered_until(&heard, ticket).into_iter().find(|(number, _)| *number == ticket).expect("answered").1;
        let reason = got.expect_err(text);
        assert!(reason.contains(why), "{text}: {reason}");
    }
    let told = lent(Role::Agent, 20, "fine", vec![prose("fine")], &[], "");
    half.send(ask("layouts", 30, &told, in_a_while()));
    let fine = rendered_until(&heard, 30).into_iter().find(|(number, _)| *number == 30).expect("answered").1.expect("a tree");
    assert!(fine.is_stock(), "a plugin that went wrong ten times before is asked all the same by the half: holding it down is the window's");
}

#[test]
fn an_ask_that_was_given_up_or_is_for_a_plugin_that_does_not_draw_is_never_run_and_gets_no_answer() {
    let world = World::new("window-half-messages-given-up");
    drawing_plugin(&world, "layouts", BODY);
    drawing_plugin(&world, "other", BODY);
    let (half, heard) = half();
    half.send(Order::Sync(world.wanted(&["layouts", "other"])));
    running(&heard);
    let told = lent(Role::Agent, 1, "words", vec![prose("words")], &[], "");

    // Nothing is chosen yet: no plugin is asked, however fine the time.
    half.send(ask("layouts", 1, &told, in_a_while()));
    half.send(Order::Messages(vec!["layouts".into()]));
    assert!(matches!(drawing(&heard), Resolved::Plugin(_)));
    // A plugin that is not the one that draws is not asked either.
    half.send(ask("other", 2, &told, in_a_while()));
    // An ask whose time is over is let go before its code is called.
    half.send(ask("layouts", 3, &told, Instant::now()));
    // And one that is in time is answered.
    half.send(ask("layouts", 4, &told, in_a_while()));
    let seen: Vec<u64> = rendered_until(&heard, 4).into_iter().map(|(ticket, _)| ticket).collect();
    assert_eq!(seen, [4], "the half answered only what it ran");
}

#[test]
fn an_ask_that_comes_after_the_plugin_was_turned_off_gets_no_answer_and_the_half_goes_on() {
    let world = World::new("window-half-messages-gone");
    drawing_plugin(&world, "layouts", BODY);
    let (half, heard) = half();
    half.send(Order::Sync(world.wanted(&["layouts"])));
    half.send(Order::Messages(vec!["layouts".into()]));
    assert!(matches!(drawing(&heard), Resolved::Plugin(_)));
    half.send(Order::Sync(world.wanted(&[])));
    assert_eq!(drawing(&heard), Resolved::Stock);
    let told = lent(Role::Agent, 1, "words", vec![prose("words")], &[], "");
    half.send(ask("layouts", 7, &told, in_a_while()));
    // Orders are taken in turn, so an answer to this one means the ask before it was let go.
    half.send(Order::View { plugin: "layouts".into(), function: "view".into(), ticket: 99, argument: json!({}) });
    let mut answered = Vec::new();
    hear(&heard, "the end of the line", |said| match said {
        Said::Rendered { ticket, .. } => {
            answered.push(ticket);
            None
        }
        Said::Viewed { ticket: 99, .. } => Some(()),
        _ => None,
    });
    assert!(answered.is_empty(), "a plugin that is not running is given no ask: {answered:?}");
}

/// What the example gives for a message, as the JSON that the half reads, and the number of blocks that the message lists.
fn gave(told: &subject::Subject) -> Value {
    let ask = Ask { function: crate::plugin_message::FUNCTION.into(), with: told.json.clone() };
    let report = check_folder(&crate::testkit::tree::root().join("plugins/thread-layouts"), Some(&ask));
    assert!(report.problems.is_empty(), "the example does not load: {:?}", report.problems);
    report.answer.expect("the function answered").gave
}

fn read(told: &subject::Subject) -> Tree {
    let value = gave(told);
    tree::parse(&value, told.blocks).unwrap_or_else(|refusal| panic!("the example's tree is refused: {refusal}\n{value}"))
}

/// Every text and badge of a tree, in the order it is drawn in.
fn words_of(node: &Node, out: &mut Vec<String>) {
    match node {
        Node::Col(frame) | Node::Row(frame) => frame.children.iter().for_each(|child| words_of(child, out)),
        Node::Text(words) => out.push(words.text.clone()),
        Node::Badge { text, .. } => out.push(text.clone()),
        _ => {}
    }
}

#[test]
fn the_example_is_a_plugin_that_may_draw_both_kinds_of_message() {
    let raw = std::fs::read_to_string(crate::testkit::tree::root().join("plugins/thread-layouts/plugin.toml")).expect("the example's manifest");
    let manifest = crate::plugin_host::parse_manifest(&raw, "thread-layouts").expect("the example is a good manifest");
    let grant = crate::plugin_host::messages::grant(&manifest).expect("it declares the table and the word");
    assert_eq!((grant.api, grant.roles), (crate::plugin_message::API, vec![Role::Agent, Role::User]));
}

#[test]
fn the_example_sets_an_answer_under_a_name_line_block_by_block_in_the_order_that_it_was_said() {
    let blocks = vec![prose("Intro."), heading("Cause"), prose("Why."), heading("Fix"), code("fn main() {}"), heading("Check"), prose("Done.")];
    let told = lent(Role::Agent, 4, "Intro.\n\n## Cause\n\nWhy.\n\n## Fix\n\nfn main() {}\n\n## Check\n\nDone.", blocks, &[], "omp");
    let tree = read(&told);
    assert!(!tree.body, "every block is placed one by one");
    assert_eq!(tree.blocks, [0, 1, 2, 3, 4, 5, 6], "each block of the message once, in the order it was said");
    let mut words = Vec::new();
    words_of(&tree.root, &mut words);
    assert_eq!(words[0], "omp", "the name of whoever is speaking comes first");
    assert!(words.iter().any(|line| line == "Cause  \u{b7}  Fix  \u{b7}  Check"), "a long answer has a line of its headings: {words:?}");
}

#[test]
fn the_example_sets_an_answer_whole_when_it_has_no_blocks_listed_or_too_many_and_a_short_one_has_no_outline() {
    let none = lent(Role::Agent, 1, "Hello", Vec::new(), &[], "");
    assert!(read(&none).body, "an answer with no block listed is set whole");
    let many: Vec<BlockFact> = (0..60).map(|at| prose(&format!("Block {at}."))).collect();
    let long = lent(Role::Agent, 2, "many blocks", many, &[], "omp");
    let tree = read(&long);
    assert!(tree.body && tree.blocks.is_empty(), "past the most it is set whole, and no block is placed twice");
    let all: Vec<BlockFact> = (0..crate::plugin_message::tree::MAX_BLOCKS + 5).map(|at| prose(&format!("Block {at}."))).collect();
    let cut = lent(Role::Agent, 3, "more than a subject lists", all, &[], "omp");
    assert!(cut.json["blocks_cut"].as_bool().unwrap_or(false));
    assert!(read(&cut).body, "a message that the subject could not list whole is set whole");
    let short = lent(Role::Agent, 4, "A", vec![prose("A"), heading("One")], &[], "omp");
    let mut words = Vec::new();
    words_of(&read(&short).root, &mut words);
    assert!(!words.iter().any(|line| line.contains('\u{b7}')), "an answer with few headings has no outline: {words:?}");
}

#[test]
fn the_example_sets_what_the_person_said_under_a_small_label_with_the_names_of_the_files_that_went_along() {
    let told = lent(Role::User, 0, "look at these", Vec::new(), &["shot.png", "notes.txt"], "");
    let tree = read(&told);
    assert!(tree.body && tree.blocks.is_empty(), "the words are Cursio's own drawing of them");
    let mut words = Vec::new();
    words_of(&tree.root, &mut words);
    assert_eq!(words, ["You", "shot.png", "notes.txt"], "a label and the names, and never a path");
}

#[test]
fn the_example_cuts_the_headings_of_its_outline_so_that_a_heading_as_long_as_a_page_cannot_make_the_tree_too_big() {
    for unit in ["long heading words ", "\u{898b}\u{51fa}\u{3057}"] {
        let page = unit.repeat(400);
        let blocks = vec![heading(&page), heading(&page), heading(&page), heading(&page), prose("x")];
        let told = lent(Role::Agent, 5, "long headings", blocks, &[], "omp");
        let tree = read(&told);
        let mut words = Vec::new();
        words_of(&tree.root, &mut words);
        let outline = words.iter().find(|line| line.contains('\u{b7}')).expect("the headings are in one line");
        assert!(outline.len() < tree::MAX_WORDS, "{} bytes of outline", outline.len());
        assert!(outline.contains('\u{2026}'), "a heading that is cut says so: {outline}");
    }
}

#[test]
fn the_example_answers_the_message_of_any_language_and_any_length_within_the_limits_of_a_tree() {
    let words = "\u{417}\u{434}\u{440}\u{430}\u{432}\u{441}\u{442}\u{432}\u{443}\u{439}\u{442}\u{435} \u{6771}\u{4eac} \u{1f600}";
    let told = lent(Role::Agent, 2, words, vec![prose(words)], &[], "\u{43e}\u{43c}\u{43f}");
    let tree = read(&told);
    assert!(tree.nodes <= tree::MAX_NODES);
    let most: Vec<BlockFact> = (0..40).map(|at| if at % 3 == 0 { heading(&format!("Part {at}")) } else { prose(&format!("Block {at}.")) }).collect();
    let heavy = lent(Role::Agent, 3, "forty blocks", most, &[], "omp");
    let tree = read(&heavy);
    assert_eq!(tree.blocks.len(), 40, "forty blocks are the most that the example places one by one");
    assert!(tree.nodes <= tree::MAX_NODES, "{} nodes", tree.nodes);
}

#[test]
fn a_check_reads_the_tree_as_the_window_does_and_names_the_node_that_it_would_refuse() {
    let scratch = crate::testkit::scratch::Scratch::new("messages-check");
    let dir = scratch.create();
    std::fs::write(
        dir.join("plugin.toml"),
        format!("id = \"layouts-check\"\nname = \"Layouts Check\"\nversion = \"0.1.0\"\nkind = \"luau\"\ncapabilities = [\"messages\"]\nengines = {{ cursio = \"{LUAU_SINCE}\" }}\n\n[messages]\napi = 1\n"),
    )
    .expect("a manifest");
    std::fs::write(
        dir.join("init.luau"),
        "function render_message(subject)\n  if subject.text == 'whole' then return { kind = 'body' } end\n  if subject.text == 'bare' then return { kind = 'text', text = 'only mine' } end\n  return { kind = 'col', children = { { kind = 'text' } } }\nend\n",
    )
    .expect("the entry");
    let called = |text: &str| {
        let told = lent(Role::Agent, 1, text, vec![prose(text)], &[], "omp");
        check_folder(&dir, Some(&Ask { function: crate::plugin_message::FUNCTION.into(), with: told.json }))
    };
    let whole = called("whole");
    assert!(whole.ok, "{:?}", whole.problems);
    let note = whole.answer.as_ref().and_then(|answer| answer.tree.clone()).expect("a tree that is taken is described");
    assert_eq!(note, "taken, 1 node; the whole message is placed in it");
    assert!(whole.words().contains("taken, 1 node"), "the line is in what a person reads:\n{}", whole.words());
    let bare = called("bare");
    assert!(bare.ok && bare.answer.and_then(|answer| answer.tree).is_some_and(|note| note.contains("not placed in it")), "a tree that leaves out the words of the message is said so, and is still taken");
    let wrong = called("other");
    assert!(!wrong.ok, "a tree that the window would refuse is a problem of the check");
    let problem = wrong.problems.join("\n");
    assert!(problem.contains("is not taken") && problem.contains("child 1") && problem.contains("`text`"), "the words say which node and what is wrong: {problem}");
    assert!(wrong.answer.is_some_and(|answer| answer.tree.is_none()), "no description of a tree that is not taken");
}
