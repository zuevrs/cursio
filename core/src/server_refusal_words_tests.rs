//! The words of every refusal that the server and the tools of the MCP layer send to an agent (`fix132`, r1). A real omp Manager that the cap
//! refused on its seventh helper read the person's own `config.toml` and wrote a bigger `max_children` into it, because the refusal said to
//! `raise orchestration.max_children in config.toml or Settings` and the Manager took that for an instruction to itself; the server reads the
//! file again at every start, so the next start would have been let through. A cap that the agent may raise is no cap.
//!
//! ONE table, `refusals()`, lists each builder with the words it says. The tests ask of every row that it begins `refused:` (the exit code of a
//! refusal, 5, follows it), names a way that is the agent's, and tells nobody to raise, increase, set or edit a limit; a row about a limit also
//! says that the limit is the person's and that Cursio's own settings and `config.toml` are not the agent's to change. A GREP of the source keeps
//! the table whole: a string that begins `refused: ` in the files of the server and of the tools must be one that a row stands for, so a new
//! builder cannot be added without joining the table, and a row whose words were taken out of the source fails as well.
//!
//! What the window reads back (`family::refusal_note`, `refusal_count`) is asked of the same words, so that the person's note, which says where
//! to change a limit (Settings, Agents), is drawn from them still.

use super::*;
use crate::testkit::test_files::is_test_file;
use crate::testkit::words::{literals, without_test_items};

/// A refusal builder and what it says.
struct Row {
    /// The builder, as a failure names it.
    builder: &'static str,
    /// A piece of the string in the source that the words come from, written as the source writes it (`{parent}` and all). The grep of the
    /// source finds the string by it, and a row whose piece is no longer in any string fails.
    source: &'static str,
    said: String,
    /// What the words name for the one who hears them to do.
    way: &'static str,
    /// The refusal is about a limit that is the person's.
    limit: bool,
    /// The words begin `refused:`. The tools say a refusal of a call to the pane that the agent runs in as `tool: words`, with no prefix.
    refused: bool,
}

fn row(builder: &'static str, source: &'static str, said: String, way: &'static str, limit: bool) -> Row {
    Row { builder, source, said, way, limit, refused: true }
}

/// A Manager of the family that the adoption refusals judge, and the pane that is dropped on it.
fn relation(id: u32, parent: Option<u32>) -> Relation {
    Relation { id, parent, is_agent: true, state: None, exited: None }
}

/// The refusal that a check of the adoption gives for `pane` dropped on `parent`.
fn adoption_said(relations: &[Relation], pane: u32, parent: u32) -> String {
    let orchestration = config::OrchestrationConfig { enabled: true, max_depth: 9, max_children: 9, max_tab_panes: 8, ..Default::default() };
    check_adoption(&orchestration, relations, pane, parent).expect_err("a drop that is refused")
}

fn input_said(target: TargetInputState, human_typed_recently: bool) -> String {
    match decide_input(InputCaller::Agent, target, human_typed_recently, false, false) {
        InputDecision::Refuse(said) => said,
        other => panic!("a refusal was meant, and it was {other:?}"),
    }
}

/// Every refusal builder of the server and of the tools, with the words it says for a case that it can say them for. A builder that has
/// two shapes has a row for each.
fn refusals() -> Vec<Row> {
    let mut table = HashMap::new();
    let now = Instant::now();
    assert_eq!(check_idem_table(&mut table, Some(7), "review", Some("first"), now), IdemOutcome::Fresh);
    table.insert((Some(7), "review".to_string()), IdemEntry { pane: 9, input: Some("first".to_string()), at: now });
    let IdemOutcome::Mismatch(idem) = check_idem_table(&mut table, Some(7), "review", Some("second"), now) else {
        panic!("another command under the same key is a mismatch")
    };
    let family = [relation(1, None), relation(2, Some(1))];
    let too_much_power = crate::vendors::power::verdict_in(crate::vendors::power::Level::Full, "claude", None, None).expect_err("full access over a Manager that has none");
    vec![
        // Mended to the new fact: the noun and the verb after the count agree with it (`1 agent that is`, `6 agents that are`), so the source says them as one piece.
        row("at_work_refusal", "already started {at_work} {those} still at work", at_work_refusal(7, 6), "wait for one to finish", true),
        row("kept_open_refusal (finished ones)", "already started {open} agents and keeps all of them open", kept_open_refusal(7, 24, 6, 6), "close the finished ones", true),
        row("kept_open_refusal (all at work)", "already started {open} agents and keeps all of them open", kept_open_refusal(7, 6, 6, 6), "wait for one to finish", true),
        row("orchestration_off_refusal", "refused: worker orchestration is disabled", orchestration_off_refusal(), "do the work yourself", true),
        row("too_deep_refusal", "is at worker depth {parent_depth}", too_deep_refusal(7, 1, 1), "do the work yourself", true),
        row("too_many_tab_panes_refusal", "refused: a tab may open at most {most} panes", too_many_tab_panes_refusal(8, 9), "open fewer at once", true),
        row("check_idem_table", "refused: idempotence key `{key}`", idem, "use a new key", false),
        row("check_adoption (a pane under itself)", "refused: a pane cannot go under itself", adoption_said(&family, 1, 1), "drop it on another pane", false),
        row("check_adoption (a pane under its own worker)", "is under pane {pane} already", adoption_said(&family, 1, 2), "drop it on another pane", false),
        row("too_deep_to_adopt_refusal", "refused: that would put a pane at worker depth {deepest}", too_deep_to_adopt_refusal(3, 2), "drop it on a pane that is higher up", true),
        row("held_inbox_full", "inputs held until it is idle, which is all it keeps", held_inbox_full(7), "wait for it to be idle", false),
        row("decide_input (the agent waits for the person)", "refused: the agent is waiting for you", input_said(TargetInputState::WaitingForPerson, false), "answer it first", false),
        row("decide_input (the person types)", "refused: the user is typing in that pane", input_said(TargetInputState::Idle, true), "pass --when idle", false),
        row("permission_refusal", "what a worker asks to be allowed is the user's to allow", permission_refusal(7), "tell the user", false),
        // The three refusals of a plugin's No at a helper's ask (`agents.answer` with `deny`), each a builder of its own: the table grew by them, no row was loosened.
        row("plugin_deny::unknown_no", "refused: Cursio does not know how this agent says No to its ask", plugin_deny::unknown_no(7), "tell the user", false),
        row("plugin_deny::no_offer_says_no", "refused: no offer on the screen of pane {target} says No", plugin_deny::no_offer_says_no(7), "tell the user", false),
        row("plugin_deny::nothing_asked", "refused: pane {target} asks nothing now", plugin_deny::nothing_asked(7), "wait until it asks", false),
        row("TARGET_BUSY", "refused: target pane is busy", TARGET_BUSY.to_string(), "try again when it is idle", false),
        row("power::verdict_in", "refused: a worker does not get more power than its Manager", too_much_power, "ask the user to start it", false),
        // A key of the shell's line editor in a start line (a Tab here): the line that runs is not the line that was read, whatever it asks for.
        row("power::editing_key_refusal", "refused: a start line may not hold a {name} key", crate::vendors::power::editing_key_refusal('\t'), "ask the user to start it", false),
        // The right to write into a pane (b2811): a piece that waited 30 s for another call to be written is told to send itself again.
        row("typed_line::still_being_written", "is still being written into pane {pane} by another call", typed_line::still_being_written(7), "send this one again", false),
        row("plugin_refusal", "refused: a plugin that names no agent as its Manager", power_cap::plugin_refusal("demo", crate::vendors::power::Level::Edits), "ask the user to start it", false),
        row("helper_worktree::refusal", "refused: no Worktree could be made for this worker", crate::helper_worktree::refusal("git said no"), "Tell the user", false),
        Row {
            builder: "own_pane_refusal (the server, and the tools as `tool: words`)",
            source: "is the pane you are running in",
            said: own_pane_refusal(7),
            way: "Start a pane of your own with pane_spawn or agent_start",
            limit: false,
            refused: false,
        },
    ]
}

/// What no refusal says to an agent about a limit: to raise it, to increase it, to set it in the person's file or Settings, to edit the file or
/// Settings. The words are looked for as words, in any case, so `raising`, `Raise` and `increased` are found and `praise` is not.
fn tells_to_change_a_limit(said: &str) -> Option<String> {
    let words: Vec<String> = said
        .to_lowercase()
        .split_whitespace()
        .map(|word| word.trim_matches(|letter: char| !letter.is_alphanumeric()).to_string())
        .collect();
    let named_after = |at: usize, wanted: &[&str]| words.iter().skip(at + 1).take(6).any(|word| wanted.iter().any(|name| word.contains(name)));
    for (at, word) in words.iter().enumerate() {
        if word.starts_with("raise") || word.starts_with("raising") || word.starts_with("increas") {
            return Some(format!("it says `{word}`"));
        }
        if word == "set" && named_after(at, &["config", "setting"]) {
            return Some("it says to set something in the config or in Settings".to_string());
        }
        if word.starts_with("edit") && named_after(at, &["config", "setting"]) {
            return Some("it says to edit the config or Settings".to_string());
        }
    }
    None
}

/// The files in which the server and the tools word a refusal: every `server*.rs` and the whole of `mcp`, which are the doors of an agent, and
/// the two files whose words the server hands on (the power of a helper, the Worktree of a helper).
fn sources() -> Vec<(String, String)> {
    fn walk(dir: &std::path::Path, found: &mut Vec<std::path::PathBuf>) {
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(&path, found);
            } else if path.extension().is_some_and(|ext| ext == "rs") {
                found.push(path);
            }
        }
    }
    let src = crate::testkit::tree::root().join("core/src");
    let mut paths = Vec::new();
    for entry in std::fs::read_dir(&src).expect("the source folder").flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if path.is_dir() && (name == "mcp" || name == "mcp_http") {
            walk(&path, &mut paths);
        } else if path.is_file() && (name.starts_with("server") || name == "mcp.rs" || name == "helper_worktree.rs") {
            paths.push(path);
        }
    }
    paths.push(src.join("vendors/power.rs"));
    let mut out: Vec<(String, String)> = paths
        .into_iter()
        .map(|path| {
            let shown = path.strip_prefix(crate::testkit::tree::root()).unwrap_or(&path).to_string_lossy().replace('\\', "/");
            (shown, std::fs::read_to_string(&path).unwrap_or_else(|why| panic!("{} was not read: {why}", path.display())))
        })
        .filter(|(shown, _)| !is_test_file(shown))
        .collect();
    out.sort();
    out
}

#[test]
fn every_refusal_that_the_server_and_the_tools_word_is_a_row_of_the_table() {
    let table = refusals();
    let mut unlisted = Vec::new();
    let mut found = Vec::new();
    for (file, text) in sources() {
        for literal in literals(&without_test_items(&text)) {
            // `"refused:"` with nothing after it is a pattern that a reply is matched against, not words that a reply says. A matcher that needs the space spells the start of a refusal `wire::REFUSED`
            // (`server::waits_for_a_place` does), because a string that begins `refused: ` is taken for the words of a builder and is refused here until a row stands for it.
            if literal.text.starts_with("refused: ") && !table.iter().any(|row| literal.text.contains(row.source)) {
                unlisted.push(format!("{file}:{}: {:?}", literal.line, crate::graphemes::head(&literal.text, 90)));
            }
            found.push(literal.text);
        }
    }
    assert!(
        unlisted.is_empty(),
        "a string that begins `refused: ` is in no row of `refusals()` (src/server_refusal_words_tests.rs): add a row for its builder, which has to name a way that the agent has and never tell it to raise or change a limit:\n{}",
        unlisted.join("\n")
    );
    let gone: Vec<&str> = table.iter().filter(|row| !found.iter().any(|text| text.contains(row.source))).map(|row| row.builder).collect();
    assert!(gone.is_empty(), "a row of `refusals()` stands for words that are in no string of the source any more: {gone:?}");
}

#[test]
fn every_refusal_begins_refused_and_names_a_way_that_is_the_agents_and_tells_nobody_to_change_a_limit() {
    for row in refusals() {
        let said = &row.said;
        assert!(!row.way.is_empty(), "{}: the table names no way", row.builder);
        assert!(said.contains(row.way), "{}: it does not name its way ({:?}): {said}", row.builder, row.way);
        assert_eq!(said.starts_with("refused: "), row.refused, "{}: {said}", row.builder);
        if let Some(why) = tells_to_change_a_limit(said) {
            panic!("{} tells the agent to change a limit ({why}): {said}", row.builder);
        }
        if row.limit {
            // The agent is told what the limit is, whose it is, and what is not its own to change, in the words that the docs and the skill use.
            assert!(said.contains("is the person's: Cursio's own settings and config.toml are not yours to change"), "{}: {said}", row.builder);
        }
    }
}

#[test]
fn the_check_for_a_word_that_changes_a_limit_finds_the_old_words_and_leaves_the_new_ones() {
    // The three sentences that this item took out, word for word.
    for old in [
        "refused: pane 3 already started 6 agents that are still at work (starting, working or waiting for you); workers that are finished do not count, so wait for one to finish, or raise `orchestration.max_children` in config.toml or Settings",
        "refused: worker orchestration is disabled; set `orchestration.enabled = true` in config.toml or Settings",
        "refused: pane 5 is at worker depth 1 (max_depth = 1); raise `orchestration.max_depth` in config.toml or Settings",
        "close the finished ones, or Increase the number, or edit Settings",
        "edit the config file",
    ] {
        assert!(tells_to_change_a_limit(old).is_some(), "{old}");
    }
    for fine in [
        "wait for one to finish, do the work yourself, or tell the person. The limit (`orchestration.max_children`) is the person's: Cursio's own settings and config.toml are not yours to change",
        "praise the settings that are set up already",
        "the user settled the question; edits to a file are the user's",
    ] {
        assert_eq!(tells_to_change_a_limit(fine), None, "{fine}");
    }
}

/// `family` is the window's, so the note is read only where there is a window; the count below it is the server's and is read everywhere.
#[cfg(feature = "gui")]
#[test]
fn the_note_that_the_window_shows_is_still_made_from_the_new_words() {
    use crate::refusal_words::{refusal_hint, refusal_note};
    for (said, note, hint) in [
        (at_work_refusal(3, 6), "refused: 6 agents already; Settings, Agents", "This agent has 6 workers at work or still open, as many as it may."),
        (at_work_refusal(3, 1), "refused: 1 agent already; Settings, Agents", "This agent has 1 worker at work or still open, as many as it may."),
        (kept_open_refusal(3, 24, 5, 6), "refused: 24 agents already; Settings, Agents", "This agent has 24 workers at work or still open, as many as it may."),
        (kept_open_refusal(3, 64, 64, 16), "refused: 64 agents already; Settings, Agents", "This agent has 64 workers at work or still open, as many as it may."),
        (too_deep_refusal(5, 1, 1), "refused: one level only; Settings, Agents", "An agent that another agent started may not start agents of its own."),
        (too_deep_refusal(5, 2, 2), "refused: 2 levels only; Settings, Agents", "Agents may start agents 2 levels down, no further."),
        (too_deep_to_adopt_refusal(3, 2), "refused: 2 levels only; Settings, Agents", "Agents may start agents 2 levels down, no further."),
        (orchestration_off_refusal(), "refused: agents may not start agents; Settings, Agents", "Starting agents from an agent is turned off."),
    ] {
        assert_eq!(refusal_note(&said), note, "{said}");
        assert_eq!(refusal_hint(&refusal_note(&said)).as_deref(), Some(hint), "{said}");
    }
}

#[test]
fn the_count_that_the_window_asks_for_is_still_in_the_new_words() {
    // The number that the window asks `adoption_room` for is the one that the words name, in both of the refusals that carry one.
    assert_eq!(refusal_count(&at_work_refusal(3, 6)), Some(6));
    assert_eq!(refusal_count(&kept_open_refusal(3, 24, 5, 6)), Some(24));
    assert_eq!(refusal_count(&orchestration_off_refusal()), None);
}

#[test]
fn the_helpers_at_work_are_counted_with_the_noun_and_verb_of_their_number() {
    // A table of the counts where a rule for plurals goes wrong: none, the one that takes the one form, and the numbers that Russian words by their last digit.
    for (count, those) in [(0, "agents that are"), (1, "agent that is"), (2, "agents that are"), (5, "agents that are"), (11, "agents that are"), (21, "agents that are")] {
        let said = at_work_refusal(3, count);
        assert!(said.starts_with(&format!("refused: pane 3 already started {count} {those} still at work (")), "{said}");
        // A start that is refused by it waits for its place whatever the count was, and the window reads the same count back.
        assert!(waits_for_a_place(&said), "{said}");
        assert_eq!(refusal_count(&said), Some(count), "{said}");
    }
}

#[test]
fn orchestration_that_is_off_is_refused_in_the_words_of_the_one_builder() {
    // They were three strings, two of them with no way at all. They are one builder now, which a start, a tab and a plugin that starts a pane all call.
    let off = config::OrchestrationConfig { enabled: false, max_depth: 1, max_children: 6, max_tab_panes: 8, ..Default::default() };
    assert_eq!(check_orchestration_caps(&off, &[], Some(1)), Err(orchestration_off_refusal()));
}
