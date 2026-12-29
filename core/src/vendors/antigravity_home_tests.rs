//! Where Antigravity keeps its own things. SEEN on a real `agy` 1.5.11 (2026-11-21): TWO roots under `~/.gemini/`, `antigravity-cli/` (its state: `settings.json`, `cache/`, one `.db` for each
//! conversation, `cli.log`) and `config/` (what a person customizes: `config.json`, `mcp_config.json`, `hooks.json`, `projects/default-cli-project.json`); `HOME` moves both and no variable of its own
//! does. This file pins the roots and what stays unknown; where each kind is read is in `antigravity_files_tests.rs`. A place is added with the run that saw it, and this file is mended with it.
//!
//! MENDED to the new fact (the real run of 1.5.11): these tests said that one folder was named and nothing else was claimed, that no variable was named by any PAGE (a real run says `HOME` moves
//! both roots), and that every kind of the Customize view was `Unknown`; four are read now (skills, servers, rules, hooks) and three stay `Unknown`.

use super::customize::{Cell, Standing};
use super::*;

fn card() -> &'static VendorSpec {
    VendorId::Antigravity.spec()
}

#[test]
fn its_folder_is_its_state_root_and_the_root_beside_it_is_named_as_a_place_of_its_own_and_only_home_moves_them() {
    let card = card();
    assert_eq!(card.default_home_rel, ".gemini/antigravity-cli", "the STATE root, where its settings page reads `settings.json`");
    assert_eq!(card.own_places, [".gemini/config"], "the CUSTOMIZATION root beside it is the second place under the home that the agent keeps files of its own in");
    assert!(card.config_env_var.is_none() && card.config_env_vars.is_empty(), "SEEN on 1.5.11: only HOME moves either root, and no variable of its own does");
    let source = crate::testkit::tree::read("core/src/vendors/antigravity.rs");
    assert!(source.contains("only `HOME` moves either root"), "the card says what moves the roots");
    assert!(!source.contains("No page names a variable that moves its folder."), "the old line, which said no page named one, is gone: a run has");
    let home = std::path::Path::new("/h/person");
    assert_eq!(card.default_home_in(home), home.join(".gemini").join("antigravity-cli"));
    assert!(super::own_files::places_under(home).contains(&home.join(".gemini").join("config")), "what the agent writes in `config/` is its own file and not the person's work");
}

#[test]
fn the_folder_sits_inside_geminis_and_so_its_parent_says_nothing_of_this_agent() {
    let gemini = VendorId::Gemini.spec();
    assert_eq!(gemini.default_home_rel, ".gemini");
    assert_eq!(card().default_home_rel.strip_prefix(&format!("{}/", gemini.default_home_rel)), Some("antigravity-cli"));
    assert_eq!(card().own_places[0].strip_prefix(&format!("{}/", gemini.default_home_rel)), Some("config"), "both roots are inside Gemini CLI's folder");
    assert!(!card().parent_dir_marks_presence, "`~/.gemini` is there for a person who has only Gemini CLI, and says nothing of this agent");
}

#[test]
fn what_nothing_seen_places_stays_unknown_and_is_drawn_as_a_kind_that_cursio_does_not_read() {
    let card = card();
    assert!(card.skills_subdir.is_none() && card.no_skills_reason.is_none(), "its skills are in the `config/` root, not under the card's folder: no `skills_subdir`, and no reason (it has skills)");
    assert!(card.prompt_folders.is_empty());
    // Mended to the new fact (the real run of 1.5.11): its hooks are Cursio's own named hook in `config/hooks.json`, and its servers have a file. Where it keeps its sessions stays unread: a `.db` for each
    // conversation was seen and nothing here reads one, so `sessions` is none and it lists what it says when it is asked (`asked_sessions`).
    assert!(card.sessions.is_none() && card.hooks.is_some() && card.asked_sessions.is_some());
    let custom = &card.customize;
    let standing = [
        ("skills", custom.skills, Standing::Reads),
        ("servers", custom.servers, Standing::Reads),
        ("rules", custom.rules, Standing::Reads),
        ("commands", custom.commands, Standing::DoesNotRead),
        ("hooks", custom.hooks, Standing::Reads),
        // Mended to the new fact (its subagents, 2026-12-06): the card reads `.agents/agents` of a project; the pin said `DoesNotRead`.
        ("subagents", custom.subagents, Standing::Reads),
        ("plugins", custom.plugins, Standing::DoesNotRead),
    ];
    for (kind, cell, want) in standing {
        assert_eq!(cell.standing(), want, "{kind}");
        if want == Standing::DoesNotRead {
            assert!(matches!(cell, Cell::Unknown), "{kind}: nothing seen names a place Cursio can read for it, so it is drawn as a kind that Cursio does not read, never as none");
        }
    }
}
