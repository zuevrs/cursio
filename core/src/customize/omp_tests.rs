//! What the Customize view reads of omp: its hooks, its subagents and its plugins, which its card said it did not know, and the files its servers are in.
//! omp's own document says where its native provider looks: hook factories (`.ts` and `.js`) in `hooks/pre` and `hooks/post` and never in `hooks` itself,
//! extension modules in `extensions`, subagents as markdown in `agents`, each below the agent's folder and below `.omp` of a project; its servers are
//! `mcp.json` and `.mcp.json` of the agent's folder and of `.omp` of a project. Stand-in homes, nothing of the real home, no real agent.

use std::fs;
use std::path::{Path, PathBuf};

use super::*;
use crate::vendors::customize::{Kind, Standing};

fn folder(name: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("cursio-customize-omp-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).unwrap();
    path
}

fn put(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

/// omp's folder as its card lays it out under a home (`~/.omp/agent`).
fn omp_in(home: &Path) -> PathBuf {
    VendorId::Omp.spec().default_home_in(home)
}

fn names(list: &Customize, kind: Kind) -> Vec<&str> {
    list.entries[kind.index()].iter().map(|entry| entry.name.as_str()).collect()
}

fn named<'a>(list: &'a Customize, kind: Kind, name: &str) -> &'a Entry {
    let all = names(list, kind);
    list.entries[kind.index()].iter().find(|entry| entry.name == name).unwrap_or_else(|| panic!("no {name} among {all:?}"))
}

#[test]
fn omp_reads_its_hooks_its_subagents_and_its_plugins_from_the_folders_its_document_names() {
    let dir = folder("kinds");
    let (home, project) = (dir.join("home"), dir.join("project"));
    let omp = omp_in(&home);
    put(&omp.join("hooks/pre/guard.ts"), "// stop a push to main\nexport default function guard() {}\n");
    put(&omp.join("hooks/post/notify.js"), "// tell me when a turn ends\n");
    put(&project.join(".omp/hooks/pre/lint.ts"), "// lint first\n");
    // What is not a hook: a note among them, and a factory in `hooks` itself, where omp does not look.
    put(&omp.join("hooks/pre/README.md"), "How these work.\n");
    put(&omp.join("hooks/stray.ts"), "// not in pre or post\n");
    put(&omp.join("agents/reviewer.md"), "---\nname: reviewer\ndescription: Reviews a diff\n---\nBe strict.");
    put(&project.join(".omp/agents/tester.md"), "---\ndescription: Runs the tests\n---\nRun them.");
    put(&omp.join("extensions/tidy.ts"), "// tidies the folder\n");
    put(&project.join(".omp/extensions/local.js"), "// the project's own\n");

    let list = read(&World::under(&home, Some(&project)));
    assert_eq!(list.here, vec![VendorId::Omp]);

    let mut hooks = names(&list, Kind::Hooks);
    hooks.sort_unstable();
    assert_eq!(hooks, ["Cursio status", "guard", "lint", "notify"], "a hook is its file with the ending cut off; Cursio's own line stays; no note and no stray file");
    let guard = named(&list, Kind::Hooks, "guard");
    assert_eq!((guard.scope, guard.about.as_str(), guard.agent, guard.readers.clone()), (Scope::User, "stop a push to main", Some(VendorId::Omp), vec![VendorId::Omp]));
    assert_eq!(named(&list, Kind::Hooks, "lint").scope, Scope::Project);
    assert_eq!(named(&list, Kind::Hooks, "notify").about, "tell me when a turn ends");

    let reviewer = named(&list, Kind::Subagents, "reviewer");
    assert_eq!((reviewer.scope, reviewer.about.as_str(), reviewer.agent), (Scope::User, "Reviews a diff", Some(VendorId::Omp)));
    assert_eq!(names(&list, Kind::Subagents), ["reviewer", "tester"]);
    assert_eq!(named(&list, Kind::Subagents, "tester").scope, Scope::Project);

    assert_eq!(names(&list, Kind::Plugins), ["tidy", "local"], "its extension modules are its plugins, as pi's are: the person's first, then the project's");
    assert_eq!(named(&list, Kind::Plugins, "tidy").about, "tidies the folder");
    assert_eq!(named(&list, Kind::Plugins, "local").scope, Scope::Project);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_count_for_omp_is_a_count_that_was_read_so_a_folder_with_none_says_none_and_not_that_it_is_not_looked_at() {
    let card = VendorId::Omp.spec();
    for kind in [Kind::Hooks, Kind::Subagents, Kind::Plugins] {
        assert_eq!(card.customize.cell(kind).standing(), Standing::Reads, "{}: omp's document names where it keeps them", kind.slug());
    }
    let dir = folder("none");
    let home = dir.join("home");
    fs::create_dir_all(omp_in(&home)).unwrap();
    let list = read(&World::under(&home, None));
    assert_eq!(list.here, vec![VendorId::Omp]);
    assert_eq!(names(&list, Kind::Hooks), ["Cursio status"], "no hook of the person's: Cursio's own line only");
    assert!(names(&list, Kind::Subagents).is_empty() && names(&list, Kind::Plugins).is_empty());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn omps_servers_are_read_from_each_file_it_reads_and_a_name_in_two_files_is_one_row_of_two_places() {
    let dir = folder("servers");
    let (home, project) = (dir.join("home"), dir.join("project"));
    let omp = omp_in(&home);
    put(&omp.join("mcp.json"), r#"{ "mcpServers": { "files": { "command": "/usr/local/bin/files-server", "args": ["--key", "SECRET-OMP"] }, "shared": { "command": "shared-server" } } }"#);
    put(&omp.join(".mcp.json"), r#"{ "mcpServers": { "docs": { "url": "https://docs.example.com/mcp", "headers": { "Authorization": "Bearer SECRET-DOCS" } } } }"#);
    put(&project.join(".omp/mcp.json"), r#"{ "mcpServers": { "local-db": { "command": "db-mcp" }, "shared": { "command": "shared-server" } } }"#);
    put(&project.join(".omp/.mcp.json"), r#"{ "mcpServers": { "scratch": { "command": "scratch-mcp" } } }"#);

    let list = read(&World::under(&home, Some(&project)));
    let mut servers = names(&list, Kind::Servers);
    servers.sort_unstable();
    assert_eq!(servers, ["docs", "files", "local-db", "scratch", "shared", "shared"], "each file once, the shared name in both of its files");
    assert_eq!((named(&list, Kind::Servers, "files").scope, named(&list, Kind::Servers, "docs").scope), (Scope::User, Scope::User));
    assert_eq!((named(&list, Kind::Servers, "local-db").scope, named(&list, Kind::Servers, "scratch").scope), (Scope::Project, Scope::Project));
    assert_eq!(named(&list, Kind::Servers, "docs").about, "docs.example.com", "an address says its host and nothing of the headers");
    assert!(
        list.entries[Kind::Servers.index()].iter().all(|entry| !entry.about.contains("SECRET") && !entry.name.contains("SECRET")),
        "what starts a server is its program or its host, and an argument or a header is never read out"
    );
    let rows = list.rows(Kind::Servers);
    assert_eq!(rows.len(), 5);
    let shared = rows.iter().find(|row| row.name == "shared").expect("one row for the name");
    assert_eq!((shared.entries.len(), shared.scopes.clone()), (2, vec![Scope::User, Scope::Project]), "the person's file and the project's");

    // A file that is not JSON is a note and no row, and without a project there is only the person's side.
    put(&project.join(".omp/mcp.json"), "{ not json");
    let list = read(&World::under(&home, Some(&project)));
    assert!(
        list.notes.iter().any(|note| note.kind == Kind::Servers && note.agent == Some(VendorId::Omp) && note.text.ends_with("is not valid JSON")),
        "{:?}",
        list.notes
    );
    assert!(!names(&list, Kind::Servers).contains(&"local-db"));
    let alone = read(&World::under(&home, None));
    assert!(!names(&alone, Kind::Servers).contains(&"scratch"));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_server_file_that_changes_is_a_change_of_the_stamp_so_the_view_looks_again() {
    let dir = folder("stamp");
    let (home, project) = (dir.join("home"), dir.join("project"));
    put(&project.join(".omp/mcp.json"), r#"{ "mcpServers": {} }"#);
    put(&omp_in(&home).join(".mcp.json"), r#"{ "mcpServers": {} }"#);
    let world = World::under(&home, Some(&project));
    let before = stamp_of(&world);
    put(&project.join(".omp/mcp.json"), r#"{ "mcpServers": { "local-db": { "command": "db-mcp" } } }"#);
    let after_project = stamp_of(&world);
    assert_ne!(after_project, before, "the project's file has another size");
    put(&omp_in(&home).join(".mcp.json"), r#"{ "mcpServers": { "docs": { "url": "https://docs.example.com/mcp" } } }"#);
    assert_ne!(stamp_of(&world), after_project, "and so has the person's second file, which no listing of the folder shows because its name begins with a dot");
    let _ = fs::remove_dir_all(&dir);
}
