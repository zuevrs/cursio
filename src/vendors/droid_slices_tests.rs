//! The slices of the card of Droid (`droid.rs`): what the words of a start line let it do (`power`), what is said of its effort, the quirks of its wording, what it keeps of the seven
//! kinds of the Customize view, which flag no start of it carries, and that it reads no session file (its hooks, since the real Droid 1.17.0 of 2026-11-21, are `droid_hooks_tests`). A cell that
//! nothing settles stays empty or `Unknown`, and each test says which of the three it pins.

use super::customize::{Cell, Kind, Standing};
use super::power::{Level, asked_by, power_of, verdict};
use super::*;

fn droid() -> &'static VendorSpec {
    by_key("droid").expect("Droid has a card").spec()
}

fn words(line: &str) -> Vec<String> {
    line.split_whitespace().map(str::to_string).collect()
}

#[test]
fn what_a_start_of_droid_may_do_is_what_its_page_says_of_each_autonomy_word_and_a_plain_start_is_read_only() {
    let spec = droid();
    let power = |line: &str| power_of(&words(line), spec);
    assert!(spec.power.is_known() && spec.power.floor == Level::Safe && spec.power.bare.is_none() && spec.power.mode_power.is_empty());
    assert_eq!(power("droid"), Level::Safe);
    assert_eq!(power("droid exec"), Level::Safe, "without a word a run is read only");
    assert_eq!(power("droid exec --auto low"), Level::Edits);
    assert_eq!(power("droid exec --auto=low"), Level::Edits, "an option may be given its value after an `=`");
    // The ladder has no step between files and everything, so `medium` (installs, builds, commits and pushes) is read as the higher of the two.
    assert_eq!(power("droid exec --auto medium"), Level::Full);
    assert_eq!(power("droid exec --auto high"), Level::Full);
    assert_eq!(power("droid exec --skip-permissions-unsafe"), Level::Full);
    assert_eq!(power("droid exec --auto low --auto high"), Level::Full, "the highest word wins");
    // Named, and they raise nothing: spec mode only plans first, and the flag that turns off its own skills changes no permission.
    assert_eq!(power("droid exec --use-spec"), Level::Safe);
    assert_eq!(power("droid exec --disable-builtin-skills"), Level::Safe);
    assert_eq!(power("droid exec --use-spec --auto low"), Level::Edits);
    // A word of another agent, or a value that is no tier, raises nothing here.
    assert_eq!(power("droid exec --auto sometimes"), Level::Safe);
    assert_eq!(power("droid exec --full-auto"), Level::Safe);
}

#[test]
fn a_helper_of_droid_never_starts_with_more_power_than_its_manager_and_is_refused_in_the_words_of_the_rule() {
    let edits = asked_by("droid exec --auto low");
    let full = asked_by("droid exec --auto high");
    assert_eq!((edits, full), (Level::Edits, Level::Full));
    let plain = words("droid exec");
    let low = words("droid exec --auto low");
    let high = words("droid exec --auto high");
    assert!(verdict(edits, "the Manager", Some(plain.as_slice())).is_err(), "a Manager at the floor starts no helper that changes files");
    assert!(verdict(edits, "the Manager", Some(low.as_slice())).is_ok());
    assert!(verdict(full, "the Manager", Some(low.as_slice())).is_err());
    assert!(verdict(full, "the Manager", Some(high.as_slice())).is_ok());
    assert!(verdict(asked_by("droid exec"), "the Manager", Some(plain.as_slice())).is_ok(), "a start that asks for nothing is never refused");
    let said = verdict(full, "the Manager", Some(low.as_slice())).unwrap_err();
    assert!(said.starts_with("refused: a worker does not get more power than its Manager"), "{said}");
}

#[test]
fn no_line_that_starts_droid_for_a_thread_carries_the_flag_that_skips_every_prompt_or_the_one_that_acp_does_not_support() {
    let line = droid().default_acp_command.expect("it has a line for a Thread");
    for flag in ["--skip-permissions-unsafe", "--auto", "--disable-builtin-skills", "--use-spec"] {
        assert!(!line.split_whitespace().any(|word| word == flag || word.starts_with(&format!("{flag}="))), "{line} carries {flag}");
    }
    assert!(!asked_by(line).above(Level::Safe), "the line of a Thread asks for nothing: a permission ask goes to the person");
    // The same of the line a person's own list gets when the card names the agent as a chat of Cursio's.
    let chat = format!("\"$CURSIO_BIN\" acp --name \"Droid\" -- {line}");
    assert!(!asked_by(&chat).above(Level::Safe), "{chat}");
    // `known_bad` is a window of versions, and none is known: the one unsupported flag is kept out of the line instead, by this test.
    assert!(droid().known_bad.is_empty());
}

#[test]
fn it_takes_the_look_of_an_agent_with_no_card_because_the_names_of_its_effort_levels_are_the_accounts() {
    let spec = droid();
    // `-r` takes a level, "valid levels depend on the model" and "defaults per model": the names are in the block `Model details` of `droid exec --help`, for each model of an account, and none was seen
    // without one, so there is no word for a top stop and no setting that forces a level. Mended to the new fact (the real look of 2026-11-21, item 6): the name said that no saved page lists them.
    assert_eq!(spec.effort_look, super::effort_look::DEFAULT_EFFORT_LOOK);
    assert!(spec.effort_look.word.is_none());
    assert!(spec.forced_effort.is_none());
}

#[test]
fn its_quirks_say_what_its_stop_does_and_are_the_usual_ones_until_a_saved_trace_shows_another_wording() {
    // Mended to the new fact (2026-11-22): the card overrides the three methods of the quirks (`VendorAcpQuirks`) that are about a Stop, since a real run of
    // November 2026 saw Droid answer `session/cancel` with `cancelled` and keep the process that a command had started. The pin said that it overrode none (`NO_QUIRKS`).
    // Nothing is said of how it words a tool result, because nothing of it was seen: the methods that read a tool result keep the usual words.
    let quirks = droid().acp_quirks;
    assert!(quirks.stop_leaves_commands() && quirks.stop_ends_commands(), "its Stop leaves a command, and Cursio ends what the turn started");
    assert!(quirks.kindless_title_words().is_empty() && quirks.hidden_commands().is_empty(), "no word of how it words a tool result");
    assert!(!include_str!("droid.rs").contains("acp_quirks: &super::NO_QUIRKS"), "the card names its own quirks");
    // Mended to the new fact (the door of Droid): its card keeps an `asked_sessions` store, so what the Sessions panel lists is what Droid says it has when it is asked (its `initialize` advertises
    // `session/list`; none was sent to a real Droid, so what an answer holds is not seen). This line said that it had none.
    assert!(droid().asked_sessions.is_some());
}

#[test]
fn what_it_keeps_of_the_seven_kinds_of_customize_is_read_where_it_was_seen_and_unknown_and_never_none_elsewhere() {
    let spec = droid();
    // Mended to the new fact (the real Droid 1.17.0, 2026-11-21): its MCP servers (`.factory/mcp.json`, written by `droid mcp add`) and Cursio's own hooks (`HOOKS`) are read by the card, so those two kinds are
    // `Has`; the pin said that all seven were `Unknown`. The five that no page and no look names a place for stay `Unknown`, which is drawn as "does not read it", never as none.
    // Mended to the new fact again (2026-12-01, the pages of docs.factory.com read again, each cell of the card names its page): its skills, rules, commands and custom droids are read from the folders that
    // those pages name, so six kinds are `Has` and only its plugins stay `Unknown` (the page says it keeps a cache and not where). The pin said that five were `Unknown`.
    for kind in Kind::ALL {
        let cell = spec.customize.cell(kind);
        if kind != Kind::Plugins {
            assert!(matches!(cell, Cell::Has(_)), "{}: read from a page of its documentation or from the card's other facts", kind.slug());
            continue;
        }
        assert!(matches!(cell, Cell::Unknown), "{}: nothing names a place for it", kind.slug());
        assert_eq!(cell.standing(), Standing::DoesNotRead, "{}", kind.slug());
    }
    assert_eq!(Kind::ALL.into_iter().filter(|kind| matches!(spec.customize.cell(*kind), Cell::Unknown)).count(), 1, "seven kinds, six of them read now");
    // Spec mode (`--use-spec`) is one of the words of its power table, a row that raises nothing, and no kind of this view: nothing here is a screen of it.
    assert!(spec.power.words.iter().any(|word| word.flags == ["--use-spec"] && word.level == Level::Safe));
}

#[test]
fn droid_reads_its_skills_rules_commands_and_custom_droids_from_the_folders_its_pages_name_in_a_stand_in_home() {
    use crate::customize::{World, read};
    let dir = std::env::temp_dir().join(format!("cursio-customize-droid-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let (home, project) = (dir.join("home"), dir.join("project"));
    let put = |path: std::path::PathBuf, text: &str| {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    let factory = droid().default_home_in(&home);
    put(factory.join("skills/review/SKILL.md"), "---\nname: review\ndescription: Reviews a diff\n---\nBe strict.");
    put(project.join(".factory/skills/deploy/SKILL.md"), "---\nname: deploy\ndescription: Ships it\n---\nRun it.");
    put(home.join(".agents/skills/shared-one/SKILL.md"), "---\nname: shared-one\ndescription: Kept for several agents\n---\nHello.");
    // What its page counts and the view does not list: a folder that holds no `SKILL.md` of its own (the skill below it is found by Droid, which searches recursively).
    put(factory.join("skills/group/inner/SKILL.md"), "---\nname: inner\n---\nBelow a folder that is no skill.");
    put(factory.join("AGENTS.md"), "Use tabs everywhere.\n");
    put(project.join(".factory/AGENTS.md"), "Ask before you push.\n");
    put(project.join("AGENTS.md"), "Shared rules.\n");
    put(project.join("CLAUDE.md"), "A compatible name.\n");
    put(factory.join("commands/ship.md"), "---\ndescription: Ship the release\n---\nRun the release script.");
    put(project.join(".factory/commands/local.md"), "Only for this project.");
    // A command may also be a script, which the view does not list (`MD`).
    put(factory.join("commands/run.sh"), "#!/bin/sh\necho hi\n");
    put(factory.join("droids/reviewer.md"), "---\nname: reviewer\ndescription: Reviews a diff\n---\nBe strict.");
    put(project.join(".factory/droids/tester.md"), "---\ndescription: Runs the tests\n---\nRun them.");
    // The cache of its plugins is not read, whatever lies in it.
    put(factory.join("plugins/cache/some/plugin.json"), "{}");

    let list = read(&World::under(&home, Some(&project)));
    assert!(list.here.contains(&VendorId::Droid), "{:?}", list.here);
    // What Droid reads of a kind is every entry that lists it among its readers, its own folders and the shared ones alike, so it is what the page of the agent in Settings counts.
    let reads = |kind: Kind| -> Vec<String> {
        let mut names: Vec<String> =
            list.entries[kind.index()].iter().filter(|entry| entry.readers.contains(&VendorId::Droid)).map(|entry| entry.name.clone()).collect();
        names.sort();
        names
    };
    // A path under the project is told as the system writes one, with its own separator.
    let inside = |name: &str| name.replace('/', std::path::MAIN_SEPARATOR_STR);
    assert_eq!(reads(Kind::Skills), ["deploy", "review", "shared-one"], "the folders that hold a SKILL.md, in its folders and in the shared ones; not the one below a folder that is no skill");
    let mut rules = vec!["~/.factory/AGENTS.md".to_string(), inside(".factory/AGENTS.md"), "AGENTS.md".to_string(), "CLAUDE.md".to_string()];
    rules.sort();
    assert_eq!(reads(Kind::Rules), rules);
    assert_eq!(reads(Kind::Commands), ["local", "ship"], "the `.md` files directly in its folders, and no script");
    assert_eq!(reads(Kind::Subagents), ["reviewer", "tester"]);
    // Plugins say that they are not read: no entry at all, and so no count that could be taken for none.
    assert!(reads(Kind::Plugins).is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn it_reads_no_session_file_and_its_hooks_are_the_card_s_own_to_write_since_a_look_found_them() {
    let spec = droid();
    // Mended to the new fact (the door of Droid): Cursio still reads no session file of it (`sessions` is None and `keeps_local_session_files` is false), but it lists what Droid says when it is asked
    // (`asked_sessions`), so it is a product to go back to. The pin said that where its session files are was unknown, and that it was no product.
    assert!(spec.sessions.is_none() && !spec.keeps_local_session_files, "Cursio reads no session file of it");
    assert!(spec.asked_sessions.is_some(), "what it lists is what it says when it is asked");
    assert_eq!(crate::sessions::Product::try_from(by_key("droid").unwrap()), Ok(crate::sessions::Product::Droid), "so it is a product to go back to");
    // Mended to the new fact (the real Droid 1.17.0, `droid_hooks_tests`): its hooks are seen, so `cursio hooks install droid` writes them, and the pin that said "nothing to install" (and ran the command, which
    // now writes into a folder) is gone. What the command does is pinned on a folder of the test's own there; this test never touches the home of the machine. Mended again (A1061b item 2, 2026-11-22): its list
    // of servers is put on by its own command, which was run against a real Droid, so `mcp_install` is true.
    assert!(spec.hooks.is_some() && spec.mcp_install, "its hooks are written by the card, and its list of servers by its own command");
}
