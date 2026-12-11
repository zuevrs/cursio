//! The cells of the card that are `unknown`: each holds the empty or the quiet value because no saved page and no looked-at turn of the program
//! says anything, and each has the line that says what would settle it. The table is the count that a report of the card gives, and the test
//! holds every row to the card, so a cell that gains a fact is a row that goes from here in the same change (and a row that is not empty in
//! the card is a fact that was written without a line saying where it was read).

use super::hermes;
use crate::vendors::customize::Cell;

/// A cell of the card and the line that says what would settle it. `unknown: a real Hermes` is what only the program itself can say,
/// `unknown: a page` is what a page of its own, saved word for word, would say, and `unknown: a reader` is what the program has been seen to hold
/// and Cursio has no reader for yet (a fact is in hand, the code that uses it is not).
pub(super) const UNKNOWN: &[(&str, &str)] = &[
    ("initial_prompt_flag", "unknown: a page (the page of `hermes [chat]`: no flag seen in the program's own `--help` takes a first message and leaves the screen open)"),
    ("terminal_model_flag", "unknown: a real Hermes (whether plain `hermes`, the screen of a pane, reads `-m`: its `--help` says that `-m/--model` applies to `-z/--oneshot` and `--tui`)"),
    ("link_keeps_address", "unknown: a real Hermes (how its screen draws a link)"),
    ("elicit_other_suffix", "unknown: a page (no ask-the-person tool of it is on a saved wire)"),
    // Mended to the new fact (its servers, 2026-11-22): the file, the YAML shape and the install are written now (`yaml_mcp.rs`), so the group is the part of it that nothing has settled.
    ("mcp_*", "unknown: a real Hermes (what `hermes mcp add` writes, which was never run, and whether it reads a file of servers in a project's folder or beside `config.yaml`)"),
    // Mended to the new fact (2026-12-01): a page names the folders of its skills now, so the cell is not a page that is missing; what it does not say is whether Hermes follows a link that leaves `skills/`.
    ("skills_subdir", "unknown: a real Hermes (its page names the folders of its skills and does not say whether it follows a link that leaves `skills/`)"),
    ("prompt_folders", "unknown: a page"),
    ("outer_session_env", "unknown: a page (no variable that a session of it leaves behind is named)"),
    ("own_places", "unknown: a real Hermes (a run listed `.hermes/` and found what it made there; that the rest of the home holds none of its files was not said)"),
    ("sessions", "unknown: a reader (its sessions are rows of `state.db`, SQLite with the tables `sessions` and `messages`, and a reader of that file is not built; the ones that its screen began come from the table of `hermes sessions list`, `hermes_sessions.rs`)"),
    ("mark.ink", "unknown: a page (no icon of it was sampled, so no colour is written)"),
    ("power", "unknown: a real Hermes (what its `--help` says of `--accept-hooks`, and what a command does in each of its three modes: their descriptions speak of edits only; `--yolo` is named, `power.rs`)"),
    // Mended to the new fact (a real Hermes Agent 0.23.2, 2026-11-25): a fork of a session AT REST was made, of both kinds (a protocol run's and the screen's), and it knew what had been said in the first, so that is out of the row.
    // Still unknown: a mode that only reads, and what a fork holds of a turn that is still at work (no fork was made while a turn went on). The card's `side` stays empty and the count of the table is as it was.
    ("side", "unknown: a real Hermes (a mode that only reads, and what a fork holds of a turn that is still at work: the forks that were seen were of sessions at rest)"),
    // Mended to the new fact (its question tool, 2026-12-06): the row of `lacks_question_tool` left the table. A real run searched its tools twice and found no question tool among 24, so the cell holds the fact (`true`).
    ("known_bad", "unknown: a page (no version of it is named as one that does not work)"),
    ("first_screen.signed_in", "unknown: a real Hermes (the exit codes of `hermes acp --check` and whether it needs a provider)"),
    ("extension", "unknown: a page"),
    ("rpc_ui", "unknown: a page"),
    ("refuses_programs", "unknown: a real Hermes"),
    ("client_terminal", "unknown: a real Hermes (whether it runs its commands through the client's terminal)"),
    // Mended to the new fact (2026-12-01, its pages read again): the rows of its rules left the table (the context files its page names are read), and the lines of the four that stay say what would settle each.
    // Mended to the new fact (its skills, 2026-12-06): the row of `customize.skills` left the table over its line: the view reads the level of categories now (`Shape::SkillCategories`), so the cell reads
    // `~/.hermes/skills`, `.hermes/skills` and `.agents/skills` and is no longer a reader that is not built. What stays unknown of its skills is on the line of `skills_subdir` above (a link that leaves `skills/`).
    ("customize.commands", "unknown: a reader (what a person adds are the entries of `quick_commands:` in `config.yaml`, and no reader lists the entries of that YAML mapping)"),
    ("customize.subagents", "unknown: a page (its page of delegation, where `delegate_task` starts child agents, was not read for a file or a folder of them)"),
    ("customize.plugins", "unknown: a reader (a plugin is a folder with `plugin.yaml` and Python code in `~/.hermes/plugins/`, and no shape of the view reads such a folder)"),
    ("terminal_picks", "unknown: a real Hermes (whether `-m` takes the id that a Thread shows, `custom:glm-5.3-flash`, and which levels `--reasoning` takes)"),
    ("forced_effort", "unknown: a page (no setting that forces a level is named)"),
    ("windows", "unknown: a page (nothing of it on Windows is saved but where its installer is; only a run on a Windows computer settles the rest)"),
    ("air", "unknown: a page"),
    // Mended to the new fact (2026-12-04, its screen's `/help` and its table of what the gateway has, read against 0.23.2): the card lists the 27 names that the gateway refuses (28 until `/stop`, which the gateway runs, left the list), so the cell is no longer empty. What is still
    // unknown is the 25 names of its screen that the table does not name (`NOT_TRIED`): they stay off the list until one of them is tried by hand.
    // Mended to the new fact (Hermes Agent 1.0.0, read in its registry and its own table of what each client does with each command, nothing run): it has none of the 25 names (it folded them into `/backup`,
    // `/billing`, `/reload` and `/pet`) and its table names every command that it has, so the names are the unknown of 0.23.2 only, the oldest version that the card covers.
    ("screen_only", "unknown: a real Hermes 0.23.2 (the 25 names of its screen that its table of what the gateway has does not name: several write files or open a page, so none was tried; 1.0.0 has none of them)"),
];

/// The names of Hermes Agent 0.23.2's own screen that its table of what the gateway has does not name, as the screen spells them. None is on the card's list of screen commands yet, and none of them is
/// a command of 1.0.0 (its registry has no name of the 25: `rg` of the registry's names and aliases, read on 2026-12-11).
const NOT_TRIED: [&str; 25] = [
    "snapshot", "snap", "egress", "sessions", "heartbeat", "hb", "proactive", "subgoal", "export", "import", "codex-runtime", "codex_runtime", "battery", "focus", "indicator", "subscription", "upgrade", "topup",
    "gateway", "hatch", "generate-pet", "reload-mcp", "reload_mcp", "reload-skills", "reload_skills",
];

#[test]
fn every_unknown_cell_is_empty_in_the_card_and_none_is_named_twice() {
    let spec = hermes();
    let mut seen = std::collections::HashSet::new();
    for &(cell, line) in UNKNOWN {
        assert!(seen.insert(cell), "{cell} is in the table twice");
        assert!(line.starts_with("unknown: ") && !line.ends_with('.'), "{cell}: the line says what would settle it: {line:?}");
        let empty = match cell {
            "initial_prompt_flag" => spec.initial_prompt_flag.is_none(),
            "terminal_model_flag" => spec.terminal_model_flag.is_none(),
            "link_keeps_address" => spec.link_keeps_address,
            "elicit_other_suffix" => spec.elicit_other_suffix.is_none(),
            "mcp_*" => {
                spec.mcp_config_alt_rels.is_empty()
                    && !spec.mcp_config_in_home_root
                    && !spec.mcp_entry_has_type
                    && spec.mcp_cli_setup.is_none()
                    && spec.mcp_project_discovery_rels.is_empty()
                    && spec.mcp_home_discovery_rels.is_empty()
                    && !spec.mcp_has_embedded_projects_table
            }
            "skills_subdir" => spec.skills_subdir.is_none(),
            "prompt_folders" => spec.prompt_folders.is_empty() && !spec.can_take_session_start_hint,
            "outer_session_env" => spec.outer_session_env.is_empty(),
            "own_places" => spec.own_places.is_empty(),
            "sessions" => spec.sessions.is_none(),
            "mark.ink" => matches!(spec.mark.ink, crate::vendors::MarkInk::Mono),
            // Mended to the new fact (the real look of 2026-11-21, item 5): the cell holds the one word `--yolo` that `--help` explains, so it is no longer `NO_POWER` whole; what is still unknown is the
            // text of `--accept-hooks` (no word of it is named) and the level of each mode (no row of `mode_power`).
            "power" => spec.power.mode_power.is_empty() && spec.power.bare.is_none() && spec.power.words.iter().all(|word| !word.flags.contains(&"--accept-hooks")),
            "side" => spec.side.is_none(),
            "known_bad" => spec.known_bad.is_empty(),
            "first_screen.signed_in" => spec.first_screen.signed_in == crate::vendors::first_hour::SignedIn::NOTHING,
            "extension" => spec.extension.is_none(),
            "rpc_ui" => spec.rpc_ui.is_none(),
            "refuses_programs" => !spec.refuses_programs,
            "client_terminal" => !spec.client_terminal,
            "customize.commands" => matches!(spec.customize.commands, Cell::Unknown),
            "customize.subagents" => matches!(spec.customize.subagents, Cell::Unknown),
            "customize.plugins" => matches!(spec.customize.plugins, Cell::Unknown),
            "terminal_picks" => spec.terminal_picks == crate::vendors::terminal_picks::TerminalPicks::NONE,
            "forced_effort" => spec.forced_effort.is_none(),
            // Mended to the new fact (the real look of 2026-11-21): the slice says where its installer for Windows is (`install_words`) and nothing else, so it is `UNKNOWN` but for those words.
            "windows" => spec.windows == crate::vendors::windows::OnWindows { install_words: spec.windows.install_words, ..crate::vendors::windows::OnWindows::UNKNOWN },
            "air" => spec.air.is_empty(),
            "screen_only" => NOT_TRIED.iter().all(|name| !spec.screen_only.contains(name)),
            other => panic!("a cell of the table that no arm reads: {other}"),
        };
        assert!(empty, "{cell} is in the table of what is unknown and the card holds a value for it: say where it was read and take the row out");
    }
}

#[test]
fn the_count_of_unknown_cells_is_the_one_the_report_of_the_card_gives() {
    // Mended to the new fact (the real look at 0.23.2, and the door and the modes after the full `--help` and the real `session/new` were read): 37 cells that every build has, where the first card said
    // 40. `version_args` (`--version` prints the line), `session` (the id of a Thread's session is the id that `--resume` takes: the door) and `mode_look` (the descriptions of its three modes) were
    // seen and left the table. `terminal_model_flag` was taken out once and is back: `-m/--model` applies to `-z/--oneshot` and `--tui`, which is not said of the screen that a pane runs. The three
    // that only the window's build has (`running`, `join`, `model_list`) are not counted here. Mended again (the real look of 2026-11-21): `update_feed` (the latest release of its repository, and the line
    // `hermes update` from its own `--help`) left the table: 36. Mended again (the same day): `install` (the installer at its own address, `curl ... | bash`) left it: 35. Mended again (the same day): `power` stays a row, narrowed to what is still unknown of it (the word `--yolo` is named), so the count is 35.
    // Mended to the new fact (its hooks and its servers, 2026-11-22): 33 (the pack's own count was 35 from the 37 of its base; main stood at 35 by then). `customize.servers` (the names under `mcp_servers:` are read from the lines of `config.yaml`) and `customize.hooks` (what Cursio's own
    // hooks stand at is shown: the card has a hooks slice) were settled and left the table; `mcp_*` stays, narrowed to what nothing has settled, and so do `sessions` and `wake`, whose lines say what was seen since.
    // Mended to the new fact (its rules, 2026-12-01): 32. `customize.rules` (the context files that its page names are read from the card) left the table; the four other cells of the view that stay in it
    // have lines that say what would settle each.
    // Mended to the new fact (its record of a session, 2026-12-04): 31. `session_picks` (what its screen records of what a person chose) was seen on a real 0.23.2 (its `state.db` has the model of each session, and
    // a pick of its approvals or its level leaves no trace there) and left the table; the card reads the model (`session_picks_newer`).
    // Mended to the new fact (its real screens, 2026-12-04): 30. `draft_frame` (how its screen frames what a person has typed) was seen at 110 and at 70 columns and left the table: the card has a frame.
    // Mended to the new fact (its skills, 2026-12-06): 29. `customize.skills` (the view reads a level of categories now, `Shape::SkillCategories`, and the cell reads the folders its page names) left the table.
    // Mended to the new fact (its question tool, 2026-12-06): 28. `lacks_question_tool` (a real run found no question tool of its own among its 24, and the card says so now) left the table.
    // Mended to the new fact (its go-back, 2026-12-11): 27. `wake` (a real Hermes Agent 1.0.0 went back to the session of an earlier process by `session/load`, and the replayed rows and the next answer came with it,
    // `traces/hermes/hermes_resume.jsonl`) left the table; the card says `Load`.
    assert_eq!(UNKNOWN.len(), 27);
}
