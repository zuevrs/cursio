//! What the card of Antigravity says in its slices (`power`, `mode_look`, `settings_sheet` and the facts that stay empty), and why each is what it is. A word of the agent here was read on the CLI
//! commands page of its docs on 2026-11-18 or SEEN on a real `agy` 1.5.11 on 2026-11-21 (its `--help` and the `session/new` of one run over ACP): a fact that neither says is left out and a test below
//! says so, so that one is added with a real turn beside it and not from memory.

use super::mode_look::ModeKind;
use super::power::{Level, asked_by, mode_level, mode_row, reading_of};
use super::settings_sheet::{FileFormat, KeyKind};
use super::*;

fn card() -> &'static VendorSpec {
    VendorId::Antigravity.spec()
}

fn argv(line: &str) -> Vec<String> {
    line.split_whitespace().map(str::to_string).collect()
}

#[test]
fn its_four_modes_are_in_the_power_table_in_the_words_of_its_page_and_with_the_level_each_says() {
    let rows: Vec<(&str, &str, Level)> = card().power.mode_power.iter().map(|row| (row.id, row.name, row.level)).collect();
    assert_eq!(
        rows,
        [("default", "default", Level::Safe), ("accept-edits", "accept edits", Level::Edits), ("auto", "auto", Level::Edits), ("plan", "plan", Level::Safe)],
        "the modes that Shift+Tab cycles through, as its page names them"
    );
    for row in card().power.mode_power {
        assert!(row.why.contains("CLI commands page (read on 2026-11-18)"), "{}: say where the page said it: {}", row.id, row.why);
    }
    // MENDED to the new fact (the `session/new` of a real 1.5.11, 2026-11-21): it listed `default`, `accept-edits` and `plan`, so those three rows say they were SEEN, and `auto`, which only its
    // `--mode` flag takes, says that the list did not name it.
    for id in ["default", "accept-edits", "plan"] {
        let row = mode_row(card(), id).unwrap();
        assert!(row.why.starts_with("SEEN in the `session/new` of 1.5.11 (2026-11-21)"), "{id}: {}", row.why);
    }
    let auto = mode_row(card(), "auto").unwrap();
    assert!(auto.why.starts_with("not among the modes of the `session/new` of 1.5.11 (2026-11-21)") && auto.why.contains("`--mode` flag takes it"), "{}", auto.why);
    // `auto` is not Full: its irreversible actions still ask and its sandbox is on; it is the step below, as Claude Code's `auto` is.
    assert_eq!(mode_level(card(), "auto"), mode_level(VendorId::Claude.spec(), "auto"));
    // A word of another agent is no row here: the ids are compared whole and by their case, and never guessed.
    for id in ["acceptEdits", "Plan", "yolo", "bypassPermissions", "autoEdit", ""] {
        assert_eq!(mode_level(card(), id), Level::Unknown, "{id:?}");
    }
}

#[test]
fn the_mode_that_its_thread_did_not_list_is_the_one_that_the_card_says_is_for_its_own_screen() {
    // `auto` is a word of its `--mode` flag and of its settings file, and the `session/new` of 1.5.11 (2026-11-21) did not list it: the page of settings keeps it in its Mode menu and says so.
    assert_eq!(card().power.terminal_only, ["auto"]);
    for row in card().power.mode_power {
        let listed = row.why.starts_with("SEEN in the `session/new` of 1.5.11 (2026-11-21)");
        assert_eq!(card().power.is_terminal_only(row.id), !listed, "{}: a mode is for the terminal only when the list of its Thread did not name it: {}", row.id, row.why);
    }
    // The row stays as it was: a start line that names the mode is still read at its level.
    assert_eq!(mode_level(card(), "auto"), Level::Edits);
    assert_eq!(asked_by("agy --mode auto"), Level::Edits);
}

#[test]
fn the_start_words_that_raise_it_are_read_and_a_start_that_names_no_mode_is_read_at_the_mode_it_begins_in() {
    for (line, wanted) in [
        // A start that names no mode begins where its settings say (`auto` where it is available), so each of these asks what `auto` lets it do.
        ("agy", Level::Edits),
        ("agy acp", Level::Edits),
        ("agy -i 'fix the tests'", Level::Edits),
        ("agy --model gemini-3-pro --effort max", Level::Edits),
        ("agy --sandbox", Level::Edits),
        ("cd src && agy", Level::Edits),
        // A word that names a mode the card reads takes its place. A value that its page does not list for `--mode` (the default is no flag at all) names none that the card reads, so
        // the start is still the silence of one that names none, and nothing is guessed lower than what it begins in.
        ("agy --mode plan", Level::Safe),
        ("agy --mode default", Level::Edits),
        ("agy --mode accept-edits", Level::Edits),
        ("agy --mode=accept-edits", Level::Edits),
        ("agy --mode auto", Level::Edits),
        ("agy --mode auto --sandbox", Level::Edits),
        ("agy --dangerously-skip-permissions", Level::Full),
        ("agy -p 'fix it' --dangerously-skip-permissions", Level::Full),
        ("cd src && agy --dangerously-skip-permissions", Level::Full),
        // The words are whole words: a prompt that quotes a flag is one word, and a model that is named like a mode is a model.
        ("agy -p 'run it with --dangerously-skip-permissions'", Level::Edits),
        ("agy --model auto", Level::Edits),
        ("agy --add-dir /tmp/accept-edits", Level::Edits),
    ] {
        assert_eq!(asked_by(line), wanted, "{line}");
    }
}

#[test]
fn every_word_of_a_start_line_that_it_reads_is_one_that_the_real_help_lists() {
    // MENDED to the new fact (the real `--help` of 1.5.11, 2026-11-21): these rows said `not seen on a real help`. The help lists `--dangerously-skip-permissions`, `--mode accept-edits|auto|plan` and
    // `--sandbox`, so each row says that; `--mode` takes no `default` there, and no row is made for one.
    let flags: Vec<(&[&str], Option<&str>)> = card().power.words.iter().map(|word| (word.flags, word.value)).collect();
    assert_eq!(
        flags,
        [
            (&["--dangerously-skip-permissions"][..], None),
            (&["--mode"][..], Some("accept-edits")),
            (&["--mode"][..], Some("auto")),
            (&["--mode"][..], Some("plan")),
            (&["--sandbox"][..], None),
        ]
    );
    for word in card().power.words {
        assert!(word.why.contains("listed by the real `--help` of 1.5.11 (seen 2026-11-21)"), "{:?}: {}", word.flags, word.why);
        assert!(!word.why.contains("not seen on a real help"), "{:?}: the real help was seen: {}", word.flags, word.why);
        assert!(word.why.contains("CLI commands page (read on 2026-11-18)"), "{:?}: the page's words stay: {}", word.flags, word.why);
    }
    assert!(!card().power.words.iter().any(|word| word.value == Some("default")), "`--mode` takes no `default` in the real help");
    assert!(card().power.bare.unwrap().why.contains("lists no `auto` among its modes"), "the ACP list's silence about `auto` is said where a plain start is read");
}

#[test]
fn a_start_that_names_no_mode_is_read_at_the_level_of_the_row_of_the_mode_its_settings_say_it_begins_in() {
    let card = card();
    let bare = card.power.bare.expect("its settings table says which mode a start that names none begins in");
    assert_eq!(bare.mode, "auto", "`agentMode` is \"auto\" where it is available, and \"\" (default) where it is not");
    let row = mode_row(card, bare.mode).expect("the mode that a start begins in is a row of the card");
    assert_eq!(row.level, bare.level, "the level of a start that names no mode is the level of that mode's row");
    assert!(bare.level.above(card.power.floor), "a start that is not above the floor would need no word of its own");
    assert!(bare.why.contains("CLI commands page (read on 2026-11-18)"), "{}", bare.why);
    assert!(bare.why.contains("not known"), "whether `agy acp` begins there too was not seen, and the words say so: {}", bare.why);
    assert!(
        bare.mode_flags.iter().all(|flag| card.power.words.iter().any(|word| word.flags.contains(flag))),
        "every flag that names a mode is one that the card reads"
    );
    // The way out that a refusal gives is a start that is not above Safe.
    assert!(bare.way_out.contains("`--mode plan`"));
    assert_eq!(asked_by("agy --mode plan"), Level::Safe);
    // And it is the same fact that `mode_power` says: the plain start and the row of `auto` never disagree.
    assert_eq!(asked_by("agy"), mode_level(card, "auto"));
}

#[test]
fn a_manager_in_one_of_its_modes_is_read_by_the_mode_and_by_its_words_where_the_mode_is_not_named() {
    let reading = |mode: Option<&str>| reading_of(&argv("agy acp"), mode).expect("the words name Antigravity");
    for (mode, wanted) in [("plan", Level::Safe), ("default", Level::Safe), ("accept-edits", Level::Edits), ("auto", Level::Edits)] {
        let said = reading(Some(mode));
        assert_eq!(said.level, wanted, "{mode}");
        assert_eq!(said.by_mode.map(|row| row.id), Some(mode), "{mode}: the row decided");
    }
    // An id that the card does not name is read by the words of the start, and no mode decided it: a Manager that was started with no mode is at the mode it begins in.
    let unnamed = reading(Some("acceptEdits"));
    assert!(unnamed.by_mode.is_none(), "{unnamed:?}");
    assert_eq!(unnamed.level, Level::Edits);
    assert_eq!(reading(None).level, Level::Edits);
    // One that was started in a mode is what that mode says, whatever its Thread says it is in: no mode was heard.
    let planned = reading_of(&argv("agy acp --mode plan"), None).expect("the words name Antigravity");
    assert_eq!(planned.level, Level::Safe);
}

#[test]
fn no_line_that_cursio_makes_for_it_names_the_mode_auto() {
    // `auto` needs the terminal sandbox and is not for business accounts (its page), so a line that Cursio builds never asks for it: not the start of its Thread, not its sign-in, not
    // the line that installs it, not the words that a Thread's picks put on the line of its own screen, and not the line of the Agents page.
    let card = card();
    let mut lines: Vec<String> = vec![card.sign_in.to_string(), card.initial_prompt_flag.unwrap_or_default().to_string()];
    lines.extend(card.default_acp_command.map(str::to_string));
    lines.extend(card.install.iter().map(|way| way.line.to_string()));
    lines.extend(card.terminal_picks.words(card.terminal_model_flag, &[]));
    lines.extend(crate::catalogue::builtin().into_iter().filter(|entry| entry.name == card.display_name).flat_map(|entry| entry.command));
    assert!(lines.iter().any(|line| line.contains("agy")), "the lines were found: {lines:?}");
    for line in lines {
        assert!(!line.contains("--mode") && !line.split_whitespace().any(|word| word == "auto"), "{line}");
        assert!(asked_by(&line) != Level::Full, "{line}");
    }
}

#[test]
fn what_its_modes_look_like_agrees_with_what_they_may_do() {
    let kinds: Vec<(&str, Option<ModeKind>)> = ["default", "accept-edits", "auto", "plan", "acceptEdits"].iter().map(|id| (*id, card().mode_look.mode_kind(id))).collect();
    assert_eq!(
        kinds,
        [
            ("default", Some(ModeKind::AsksFirst)),
            ("accept-edits", Some(ModeKind::EditsOnly)),
            ("auto", Some(ModeKind::Auto)),
            ("plan", Some(ModeKind::Plan)),
            ("acceptEdits", None)
        ]
    );
    assert!(card().mode_look.others.is_empty(), "no setting of its own says how far it may go over ACP: none was seen");
}

#[test]
fn its_settings_sheet_reads_the_mode_and_the_tool_permission_from_settings_json_and_writes_nothing() {
    let sheet = card().settings_sheet.expect("a sheet that names the keys of its settings table");
    let file = sheet.file.expect("the file that its page names");
    assert_eq!((file.names, file.format), (&["settings.json"][..], FileFormat::Json));
    let ids: Vec<&str> = sheet.keys.iter().map(|key| key.id).collect();
    // MENDED to the new fact (a real settings file of 1.5.11): `modelProvider` is a key that a real file held, shown as the file spells it.
    assert_eq!(ids, ["agentMode", "toolPermission", "enableTerminalSandbox", "model", "modelProvider", "permissions"]);
    for key in sheet.keys {
        assert!(!key.kind.is_written(), "{}: only two keys of a real file were seen and the page writes nothing into any file", key.id);
        assert_eq!(key.paths.len(), 1, "{}: the key is at the top of the file, as its page's example shows", key.id);
    }
    let words = |id: &str| -> Vec<&str> { sheet.keys.iter().find(|key| key.id == id).map(|key| key.kind.words().iter().map(|word| word.value).collect()).unwrap() };
    assert_eq!(words("agentMode"), ["", "accept-edits", "auto", "plan"], "the values of `agentMode` in its settings table");
    assert_eq!(words("toolPermission"), ["request-review", "proceed-in-sandbox", "always-proceed", "strict"], "the presets of `toolPermission` in its settings table");
    assert_eq!(sheet.keys.last().map(|key| key.kind), Some(KeyKind::PermissionRules));
    // MENDED to the new fact (its own guide, seen with 1.5.11): it names the files it reads for rules and for servers, in a project under `.agents/` and its three other spellings. This line said no page did.
    assert_eq!(sheet.rules.len(), 3, "GEMINI.md, AGENTS.md and the folder `.agents/rules`");
    assert_eq!(sheet.project_servers, [".agents/mcp_config.json", ".agent/mcp_config.json", "_agents/mcp_config.json", "_agent/mcp_config.json"]);
    assert_eq!(sheet.door, "Antigravity settings");
    // Its folder is the one that holds the file: the page says `~/.gemini/antigravity-cli/settings.json`.
    assert_eq!(card().default_home_rel, ".gemini/antigravity-cli");
    // The sentences of the sheet are the window's words (`agent_sheet::tests` reads those of the seven for the same: a card of the window's own says none of these).
    let mut said: Vec<&str> = vec![sheet.door];
    said.extend(sheet.counted.iter().flat_map(|counted| [counted.one, counted.many]));
    for key in sheet.keys {
        said.extend([key.label, key.about]);
        said.extend(key.kind.words().into_iter().map(|word| word.shown));
    }
    for line in said {
        let low = line.to_lowercase();
        for word in ["chat", "conversation", "workspace", "machine", "repositor", "hook", "pty", "stand-in", "click to", "please", "successfully"] {
            assert!(!low.contains(word), "{line:?} says `{word}`, which the window does not");
        }
        assert!(!line.split(|letter: char| !letter.is_alphanumeric()).any(|word| word == "thread" || word == "threads"), "{line:?} says thread, the window says Thread");
    }
}

#[test]
fn what_no_page_and_no_real_session_has_said_stays_empty() {
    let card = card();
    // Where it keeps its sessions and how to read them: nothing reads the `.db` of a conversation. Mended to the new fact twice: what it lists is what it says when it is asked (`asked_sessions`), and its
    // hooks, its servers' file and its second root were SEEN on a real 1.5.11 (2026-11-21), so these three are no longer empty (`antigravity_hooks_tests.rs`, `antigravity_files_tests.rs`).
    assert!(card.sessions.is_none() && card.asked_sessions.is_some());
    assert!(card.hooks.is_some() && card.mcp_config_rel.is_some() && card.own_places == [".gemini/config"]);
    assert!(card.skills_subdir.is_none(), "its skills are not under the card's folder");
    // How its tool results are worded and what it does with the client's terminal: no turn of it has been recorded. Mended to the new fact (b5380): the card names ONE quirk now, the words of a call of a tool of
    // Cursio's own server (`Run mcp_cursio_pane_list`, a real call of 1.5.14); the pin said that it names none (`acp_quirks: &super::NO_QUIRKS`), and the recorded read turn still needs none.
    assert!(crate::testkit::tree::read("core/src/vendors/antigravity.rs").contains("acp_quirks: &ACP_QUIRKS"), "its card names its one quirk, the words of a tool of a server");
    assert!(!card.client_terminal);
    // The modes that a Thread of it lists over ACP, whether it takes a session picked by the person back, and the effort that its models take: none was seen.
    assert!(card.side.is_none());
    assert!(card.forced_effort.is_none() && card.terminal_picks == terminal_picks::TerminalPicks::NONE);
    assert_eq!(card.tools_door, ToolsDoor::Stdio, "its `initialize` has no `mcpCapabilities`, so the baseline of the protocol is all that is known");
}
