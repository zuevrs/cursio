//! What the Customize view reads of Grok Build: the four cells that the guide it ships settles, its servers (the file of the card's MCP group, b3781: `grok_servers_tests.rs` in `customize/` reads them), its skills
//! (`gemini_grok_skills_tests.rs`), and the one that it does not settle. The guide (`user-guide/` in
//! its home, 28 pages, kept with the other facts of the 1.0.89 runs) names the folders: rules as `*.md` directly in `rules/` of the agent's folder and of `.grok/` of
//! a project (`12-project-rules.md`: "subdirectories are not scanned"), commands as `*.md` directly in `commands/` (`08-skills.md`), subagents as `.md` files in
//! `agents/` (`16-subagents.md`), and hooks as the JSON files of `hooks/` (`10-hooks.md`). Stand-in homes, nothing of the real home, no real agent.

use super::VendorId;
use super::customize::{Cell, Kind, Standing};
use crate::customize::{Customize, Entry, Scope, World, read};
use std::fs;
use std::path::{Path, PathBuf};

fn folder(name: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("cursio-customize-grok-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).unwrap();
    path
}

fn put(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn names(list: &Customize, kind: Kind) -> Vec<&str> {
    list.entries[kind.index()].iter().filter(|entry| entry.agent == Some(VendorId::Grok)).map(|entry| entry.name.as_str()).collect()
}

fn named<'a>(list: &'a Customize, kind: Kind, name: &str) -> &'a Entry {
    let all = names(list, kind);
    list.entries[kind.index()].iter().find(|entry| entry.name == name).unwrap_or_else(|| panic!("no {name} among {all:?}"))
}

#[test]
fn six_of_the_seven_cells_are_read_and_the_one_that_the_guide_leaves_open_says_so() {
    // Mended to the new fact (b3781): the servers are read now, from the file that the card's MCP group names, so it was four and three before and is five and two.
    // Mended again to the new fact (Grok's skills): the skills are read now too, from the folders of the guide and of the study of 2026-12-05, so it is six and one.
    let card = VendorId::Grok.spec();
    for kind in [Kind::Skills, Kind::Rules, Kind::Commands, Kind::Hooks, Kind::Subagents, Kind::Servers] {
        assert_eq!(card.customize.cell(kind).standing(), Standing::Reads, "{}", kind.slug());
    }
    // Skills have a folder on the guide's page (`~/.grok/skills/<name>/SKILL.md`, `.grok/skills/<name>/`), and the card reads it and gives none: a card that has a `skills_subdir` is given Cursio's own skill by the
    // setup screen, and what that writes into the folder of a person's agent is not a thing that a cell may start. Servers are
    // TOML (`[mcp_servers.NAME]` of `config.toml`): the view reads such a file as TOML where the card's shape says so (`customize/toml_servers_tests.rs`), and the card names the file. Plugins have a folder and a marketplace on
    // the page (`09-plugins.md`) and nothing here reads either.
    let open: Vec<Kind> = Kind::ALL.into_iter().filter(|kind| matches!(card.customize.cell(*kind), Cell::Unknown)).collect();
    assert_eq!(open, [Kind::Plugins]);
    for kind in open {
        assert_eq!(card.customize.cell(kind).standing(), Standing::DoesNotRead, "{}", kind.slug());
    }
    assert!(card.skills_subdir.is_none() && card.mcp_config_rel.is_some() && !card.mcp_install, "the cell is open for the reason above, and the card's own facts say the same");
}

#[test]
fn the_places_of_the_four_are_the_folders_of_the_guide_and_nothing_else() {
    let card = VendorId::Grok.spec();
    let spots = |kind: Kind| -> Vec<(super::customize::Base, &'static str)> {
        card.customize.cell(kind).place().expect("read").spots.iter().map(|spot| (spot.base, spot.path)).collect()
    };
    use super::customize::Base::{Agent, Project};
    assert_eq!(spots(Kind::Rules), [(Agent, "rules"), (Project, ".grok/rules")]);
    assert_eq!(spots(Kind::Commands), [(Agent, "commands"), (Project, ".grok/commands")]);
    assert_eq!(spots(Kind::Subagents), [(Agent, "agents"), (Project, ".grok/agents")]);
    // The rules are also the shared rules file of a project that the guide says it reads first of all, which is the place that several agents share; the other places are its own
    // and the `/` menu is not offered anything from them.
    assert!(card.customize.cell(Kind::Rules).place().expect("read").shared);
    for kind in [Kind::Rules, Kind::Commands, Kind::Subagents] {
        assert!(card.customize.cell(kind).place().expect("read").spots.iter().all(|spot| !spot.slash), "{}", kind.slug());
    }
}

#[test]
fn grok_reads_its_rules_commands_and_subagents_from_the_folders_the_guide_names() {
    let dir = folder("kinds");
    let (home, project) = (dir.join("home"), dir.join("project"));
    let grok = VendorId::Grok.spec().default_home_in(&home);
    put(&grok.join("rules/style.md"), "Use tabs everywhere.\n");
    put(&project.join(".grok/rules/team.md"), "Ask before you push.\n");
    put(&grok.join("commands/ship.md"), "---\ndescription: Ship the release\n---\nRun the release script.");
    put(&project.join(".grok/commands/local.md"), "Only for this project.");
    put(&grok.join("agents/reviewer.md"), "---\nname: reviewer\ndescription: Reviews a diff\n---\nBe strict.");
    put(&project.join(".grok/agents/tester.md"), "---\ndescription: Runs the tests\n---\nRun them.");
    // What the guide says it does not read from those folders: a folder inside them, and a file that is not markdown.
    put(&grok.join("rules/nested/deep.md"), "Not read.\n");
    put(&grok.join("rules/notes.txt"), "Not a rule.\n");

    let list = read(&World::under(&home, Some(&project)));
    assert!(list.here.contains(&VendorId::Grok), "{:?}", list.here);

    // A rule is called by its file as a person writes it (`customize/tests.rs`: `~/.claude/CLAUDE.md`, `CLAUDE.md`), so a folder of rules gives the person's path with `~` and the project's from its root.
    // The person's file has `/` after its `~` on every system (`tilde_form`), and a path under the project is told as the system writes one (`label` of `find_in`): with its own separator.
    let team = format!(".grok{0}rules{0}team.md", std::path::MAIN_SEPARATOR);
    assert_eq!(names(&list, Kind::Rules), ["~/.grok/rules/style.md", team.as_str()], "the person's first, then the project's; no folder, no `.txt`");
    assert_eq!(named(&list, Kind::Rules, "~/.grok/rules/style.md").scope, Scope::User);
    assert_eq!(named(&list, Kind::Rules, &team).scope, Scope::Project);
    assert_eq!(names(&list, Kind::Commands), ["ship", "local"]);
    assert_eq!(named(&list, Kind::Commands, "ship").about, "Ship the release");
    assert_eq!(named(&list, Kind::Commands, "local").scope, Scope::Project);
    assert_eq!(names(&list, Kind::Subagents), ["reviewer", "tester"]);
    assert_eq!(named(&list, Kind::Subagents, "reviewer").about, "Reviews a diff");
    assert_eq!(named(&list, Kind::Subagents, "tester").scope, Scope::Project);
    // A kind that is not read draws nothing for Grok, whatever lies in its folders: the one that stays open is not counted as none. Servers are read now (b3781) and this home has no file of them, and nor has it a skill.
    // Mended to the new fact (Grok's skills): the skills are read now, so they are listed here as none and not as a kind that is not read (`gemini_grok_skills_tests.rs` lists some).
    for kind in [Kind::Skills, Kind::Servers, Kind::Plugins] {
        assert!(names(&list, kind).is_empty(), "{}", kind.slug());
    }
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_folder_with_none_says_none_and_a_project_with_no_folder_of_grok_says_nothing_of_it() {
    let dir = folder("empty");
    let (home, project) = (dir.join("home"), dir.join("project"));
    fs::create_dir_all(VendorId::Grok.spec().default_home_in(&home)).unwrap();
    fs::create_dir_all(&project).unwrap();
    let list = read(&World::under(&home, Some(&project)));
    for kind in [Kind::Rules, Kind::Commands, Kind::Subagents] {
        assert!(names(&list, kind).is_empty(), "{}", kind.slug());
    }
    let _ = fs::remove_dir_all(&dir);
}
