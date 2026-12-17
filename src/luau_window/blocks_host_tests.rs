//! A plugin of code draws the blocks of an answer in the window (`Host::block`): the function that its manifest names for the language is called with the language, the source and the status and nothing
//! else, what it returns is the document that draws the block, and what it does wrong is the words of its log and a block that stays the code it was written as. Real VMs run here, in the folders of a test.

use std::sync::mpsc;
use std::time::{Duration, Instant};

use super::blocks::Answer;
use super::half::{Half, Order, Said};
use super::host::Host;
use super::world_tests::World;
use crate::plugin_host::{ApprovalStore, Budgets, EngineEffect};
use crate::plugin_proto::{BLOCKS_SINCE, PluginStatus};

/// A world with one plugin, `boards`, that is approved and draws `kanban` with `code` (and what `extra` adds to its manifest), as a Cursio that reads the table runs it.
fn world_with(name: &str, code: &str, extra: &str) -> World {
    let world = World::new(name);
    world.plugin_with("boards", code, "[\"blocks\"]");
    let manifest = format!(
        "id = \"boards\"\nname = \"Boards\"\nversion = \"0.1.0\"\nkind = \"luau\"\ncapabilities = [\"blocks\"]\nengines = {{ cursio = \"{BLOCKS_SINCE}\" }}\n\n[[blocks]]\nlang = \"kanban\"\n{extra}"
    );
    std::fs::write(world.dir("boards").join("plugin.toml"), manifest).expect("a manifest");
    world.approve("boards");
    world
}

fn started(world: &World, budgets: Budgets) -> (Host, Instant) {
    let mut wanted = world.wanted(&["boards"]);
    wanted.running = BLOCKS_SINCE.to_string();
    let plan = super::plan::plan(&wanted, ApprovalStore::load(&world.data()));
    let mut host = Host::new(budgets);
    let now = Instant::now();
    host.sync(plan, now);
    (host, now)
}

/// Every line that the effects put into a plugin's log.
fn logged(effects: &[EngineEffect]) -> Vec<String> {
    effects
        .iter()
        .filter_map(|effect| match effect {
            EngineEffect::Log { line, .. } => Some(line.clone()),
            _ => None,
        })
        .collect()
}

fn failure(answer: Answer) -> String {
    match answer {
        Answer::Failed(words) => words,
        other => panic!("the block has no drawing: {other:?}"),
    }
}

#[test]
fn a_plugin_that_names_a_language_draws_its_block_and_is_given_the_language_the_source_and_the_status_and_nothing_else() {
    let code = "function block_kanban(request)\n  local keys = {}\n  for key in pairs(request) do table.insert(keys, key) end\n  table.sort(keys)\n  print('given', table.concat(keys, ','), request.lang, request.status, request.source)\n  return ui.col{ ui.text('drawn') }\nend";
    let world = world_with("blocks-host-draws", code, "");
    let (mut host, now) = started(&world, Budgets::default());
    assert_eq!(host.standings()["boards"], PluginStatus::Running);
    let (answer, effects) = host.block("boards", "Kanban", "todo: a", now);
    assert!(matches!(answer, Answer::Drawn(_)), "{answer:?}");
    assert!(logged(&effects).contains(&"[luau] given\tlang,source,status\tkanban\tclosed\ttodo: a".to_string()), "the function is given the language in lower case, the source and the status, and no other field: {:?}", logged(&effects));
}

#[test]
fn a_function_that_gives_nothing_or_false_leaves_the_block_as_it_was_written_and_a_manifest_may_name_the_function() {
    let code = "function block_kanban(request) return nil end\nfunction draw_gantt(request) return false end";
    let world = world_with("blocks-host-declines", code, "\n[[blocks]]\nlang = \"gantt\"\ncall = \"draw_gantt\"\n");
    let (mut host, now) = started(&world, Budgets::default());
    assert_eq!(host.block("boards", "kanban", "todo: a", now).0, Answer::Declined);
    assert_eq!(host.block("boards", "gantt", "plan: a", now).0, Answer::Declined, "the function that the manifest names is the one that is called");
    assert_eq!(host.standings()["boards"], PluginStatus::Running, "to decline is no fault");
}

#[test]
fn a_function_that_fails_or_gives_a_document_that_is_refused_is_the_words_of_why_in_the_log_and_the_plugin_goes_on() {
    let code = "function block_kanban(request)\n  if request.source == 'boom' then error('the board fell over') end\n  if request.source == 'picture' then return ui.col{ ui.image{ file = 'a.png' } } end\n  return 3\nend";
    let world = world_with("blocks-host-fails", code, "");
    let (mut host, now) = started(&world, Budgets::default());
    let (answer, effects) = host.block("boards", "kanban", "boom", now);
    assert!(failure(answer).contains("the board fell over"));
    assert!(logged(&effects).iter().any(|line| line.contains("a `kanban` block was not drawn") && line.contains("the board fell over")), "the author reads why in the log: {:?}", logged(&effects));
    let (answer, _) = host.block("boards", "kanban", "picture", now);
    assert!(failure(answer).contains("image"), "a block is drawn from nodes and numbers, never from a picture");
    let (answer, _) = host.block("boards", "kanban", "number", now);
    assert!(matches!(answer, Answer::Failed(_)), "what is not a document is no drawing");
    assert_eq!(host.standings()["boards"], PluginStatus::Running, "a script's own error costs the plugin nothing");
}

#[test]
fn a_plugin_that_does_not_draw_the_language_is_not_running_or_is_given_a_source_that_is_too_long_is_not_called() {
    let code = "function block_kanban(request) print('called') return ui.col{ ui.text('drawn') } end";
    let world = world_with("blocks-host-not-asked", code, "");
    let (mut host, now) = started(&world, Budgets::default());
    let (answer, effects) = host.block("boards", "gantt", "plan: a", now);
    assert!(failure(answer).contains("does not draw `gantt`"));
    let (answer, more) = host.block("nobody", "kanban", "todo: a", now);
    assert!(failure(answer).contains("not running"));
    let long = "x".repeat(crate::plugin_host::blocks::SOURCE_MOST + 1);
    let (answer, last) = host.block("boards", "kanban", &long, now);
    assert!(matches!(answer, Answer::Failed(_)), "a source that is longer than a block may be is given to nobody");
    for line in logged(&effects).into_iter().chain(logged(&more)).chain(logged(&last)) {
        assert!(!line.contains("called"), "the function was never called: {line}");
    }
}

#[test]
fn a_function_that_runs_past_its_deadline_is_cut_off_and_the_block_stays_code() {
    let world = world_with("blocks-host-slow", "function block_kanban(request) while true do end end", "");
    let budgets = Budgets { call_timeout: Duration::from_millis(200), ..Budgets::default() };
    let (mut host, now) = started(&world, budgets);
    let (answer, effects) = host.block("boards", "kanban", "todo: a", now);
    assert!(matches!(answer, Answer::Failed(_)), "{answer:?}");
    assert!(logged(&effects).iter().any(|line| line.contains("a `kanban` block was not drawn")), "{:?}", logged(&effects));
}

#[test]
fn a_manifest_that_has_blocks_and_not_the_word_runs_nothing_and_is_asked_nothing() {
    let world = World::new("blocks-host-no-word");
    world.plugin_with("boards", "function block_kanban(request) return ui.col{ ui.text('drawn') } end", "[\"places\"]");
    let manifest = format!("id = \"boards\"\nname = \"Boards\"\nversion = \"0.1.0\"\nkind = \"luau\"\ncapabilities = [\"places\"]\nengines = {{ cursio = \"{BLOCKS_SINCE}\" }}\n\n[[blocks]]\nlang = \"kanban\"\n");
    std::fs::write(world.dir("boards").join("plugin.toml"), manifest).expect("a manifest");
    world.approve("boards");
    let (mut host, now) = started(&world, Budgets::default());
    // A manifest that does not read is not the plan's business: the page of Settings and the server say why (`plugin_host::blocks::check`), and the window runs none of its code.
    assert!(!host.standings().contains_key("boards"), "nothing of it runs: {:?}", host.standings());
    let (answer, _) = host.block("boards", "kanban", "todo: a", now);
    assert!(failure(answer).contains("not running"), "a plugin that did not start draws nothing");
}

/// What the half said of the block that `token` stood for, whatever else it said before.
fn said_of_block(heard: &mpsc::Receiver<Said>, token: u64) -> Answer {
    let by = Instant::now() + crate::testkit::slack_for(Duration::from_secs(20));
    loop {
        match heard.recv_timeout(by.saturating_duration_since(Instant::now())) {
            Ok(Said::Block { token: got, answer }) if got == token => return answer,
            Ok(_) => {}
            Err(_) => panic!("the half did not say it in time"),
        }
    }
}

#[test]
fn the_half_draws_the_blocks_that_are_ordered_and_tells_the_window_which_block_each_answer_is_for() {
    let world = world_with("blocks-half", "function block_kanban(request) return ui.col{ ui.text(request.source) } end", "");
    let (words, heard) = mpsc::channel();
    let half = Half::start(move |said| drop(words.send(said)));
    let mut wanted = world.wanted(&["boards"]);
    wanted.running = BLOCKS_SINCE.to_string();
    half.send(Order::Sync(wanted));
    for token in [7, 8] {
        half.send(Order::Block { token, plugin: "boards".into(), lang: "kanban".into(), source: format!("todo {token}") });
    }
    let (first, second) = (said_of_block(&heard, 7), said_of_block(&heard, 8));
    assert!(matches!(first, Answer::Drawn(_)) && matches!(second, Answer::Drawn(_)), "{first:?} {second:?}");
    half.send(Order::Block { token: 9, plugin: "boards".into(), lang: "gantt".into(), source: "plan: a".into() });
    assert!(matches!(said_of_block(&heard, 9), Answer::Failed(_)), "a language that the plugin does not draw is no drawing");
}
