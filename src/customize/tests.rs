//! What the reader of the Customize view reads, and how little of it (`build172_customize_one_place`, C2): stand-in homes laid out as each
//! agent's card says, nothing of the real home, no real agent.

use std::fs;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};

use super::*;
use crate::vendors::customize::Kind;

fn folder(name: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("cursio-customize-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).unwrap();
    path
}

fn put(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn skill(dir: &Path, name: &str, about: &str) {
    put(&dir.join(name).join("SKILL.md"), &format!("---\nname: {name}\ndescription: {about}\n---\nBody of {name}.\n"));
}

/// An agent's folder as its card lays it out under a home.
fn of(id: VendorId, home: &Path) -> PathBuf {
    id.spec().default_home_in(home)
}

fn world(home: &Path, project: Option<&Path>) -> World {
    World::under(home, project)
}

fn named<'a>(list: &'a Customize, kind: Kind, name: &str) -> &'a Entry {
    let all: Vec<&str> = list.entries[kind.index()].iter().map(|entry| entry.name.as_str()).collect();
    list.entries[kind.index()].iter().find(|entry| entry.name == name).unwrap_or_else(|| panic!("no {name} among {all:?}"))
}

fn names(list: &Customize, kind: Kind) -> Vec<&str> {
    list.entries[kind.index()].iter().map(|entry| entry.name.as_str()).collect()
}

#[test]
fn each_kind_is_read_from_the_folder_its_card_names() {
    let dir = folder("shapes");
    let (home, proj) = (dir.join("home"), dir.join("proj"));
    let claude = of(VendorId::Claude, &home);
    skill(&claude.join("skills"), "tdd", "Red green refactor");
    put(&claude.join("commands/fix-ci.md"), "---\ndescription: Fix the CI\n---\nLook at the logs.");
    put(&claude.join("agents/reviewer.md"), "---\nname: reviewer\ndescription: Reviews a diff\n---\nBe strict.");
    put(&claude.join("CLAUDE.md"), "# My rules\nBe brief.");
    put(&proj.join("CLAUDE.md"), "# Project rules\n");
    skill(&proj.join(".claude/skills"), "lint", "Run the linter");
    let codex = of(VendorId::Codex, &home);
    skill(&codex.join("skills"), "audit", "Security audit");
    put(&codex.join("prompts/ship.md"), "Ship it {{branch}}");
    put(&codex.join("AGENTS.md"), "Codex rules");
    put(&proj.join("AGENTS.md"), "# Workspace rules");

    let list = read(&world(&home, Some(&proj)));
    assert_eq!(list.here, vec![VendorId::Claude, VendorId::Codex]);

    let tdd = named(&list, Kind::Skills, "tdd");
    assert_eq!((tdd.scope, tdd.source, tdd.agent), (Scope::User, Source::Own, Some(VendorId::Claude)));
    assert_eq!(tdd.about, "Red green refactor");
    assert_eq!(tdd.readers, vec![VendorId::Claude]);
    assert_eq!(named(&list, Kind::Skills, "lint").scope, Scope::Project);
    assert_eq!(named(&list, Kind::Skills, "audit").agent, Some(VendorId::Codex));

    assert_eq!(named(&list, Kind::Commands, "fix-ci").about, "Fix the CI");
    assert_eq!(named(&list, Kind::Commands, "ship").agent, Some(VendorId::Codex));
    assert_eq!(named(&list, Kind::Subagents, "reviewer").about, "Reviews a diff");

    // A rule is called by its file as a person writes it, and the AGENTS.md of the project is read by Codex and by nobody else that is here.
    let rules = names(&list, Kind::Rules);
    for want in ["~/.claude/CLAUDE.md", "CLAUDE.md", "~/.codex/AGENTS.md", "AGENTS.md"] {
        assert!(rules.contains(&want), "{want} among {rules:?}");
    }
    assert_eq!(named(&list, Kind::Rules, "AGENTS.md").readers, vec![VendorId::Codex]);
    assert_eq!(named(&list, Kind::Rules, "CLAUDE.md").scope, Scope::Project);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn an_agent_that_has_not_been_here_is_not_read() {
    let dir = folder("not-here");
    let (home, proj) = (dir.join("home"), dir.join("proj"));
    skill(&of(VendorId::Claude, &home).join("skills"), "tdd", "x");
    // Codex has a project folder and no folder of its own in the home: it has never been here.
    skill(&proj.join(".codex/skills"), "audit", "x");
    let list = read(&world(&home, Some(&proj)));
    assert_eq!(list.here, vec![VendorId::Claude]);
    assert_eq!(names(&list, Kind::Skills), vec!["tdd"]);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn omp_reads_the_skills_of_claude_so_a_skill_there_wears_its_mark_too() {
    let dir = folder("omp-marks");
    let home = dir.join("home");
    skill(&of(VendorId::Claude, &home).join("skills"), "tdd", "x");
    skill(&of(VendorId::Omp, &home).join("skills"), "plan", "x");
    let list = read(&world(&home, None));
    assert_eq!(named(&list, Kind::Skills, "tdd").readers, vec![VendorId::Claude, VendorId::Omp]);
    assert_eq!(named(&list, Kind::Skills, "plan").readers, vec![VendorId::Omp], "omp's own is read by omp alone");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_skill_in_the_folder_that_several_agents_share_wears_all_their_marks_once() {
    let dir = folder("shared");
    let home = dir.join("home");
    fs::create_dir_all(of(VendorId::Claude, &home)).unwrap();
    fs::create_dir_all(of(VendorId::Codex, &home)).unwrap();
    fs::create_dir_all(of(VendorId::Cursor, &home)).unwrap();
    skill(&home.join(".agents/skills"), "global-arch", "Deep modules");
    let list = read(&world(&home, None));
    let shared: Vec<&Entry> = list.entries[Kind::Skills.index()].iter().filter(|entry| entry.name == "global-arch").collect();
    assert_eq!(shared.len(), 1, "one file is one entry however many agents read it");
    assert_eq!(shared[0].agent, None, "it belongs to no agent");
    assert_eq!(shared[0].readers, vec![VendorId::Codex, VendorId::Cursor], "Claude Code does not read `.agents/skills`");
    let _ = fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn what_the_library_gave_is_one_thing_with_its_link_and_the_builtin_skill_is_cursios() {
    let dir = folder("library");
    let home = dir.join("home");
    let world = world(&home, None);
    let claude_skills = of(VendorId::Claude, &home).join("skills");
    skill(&world.library.skills_dir(), "docs", "Write the docs");
    skill(&world.library.skills_dir(), crate::library::BUILTIN_CURSIO_SKILL_NAME, "Starts agents");
    skill(&world.library.skills_dir(), "idle", "Given to nobody");
    fs::create_dir_all(&claude_skills).unwrap();
    for name in ["docs", crate::library::BUILTIN_CURSIO_SKILL_NAME] {
        std::os::unix::fs::symlink(world.library.skills_dir().join(name), claude_skills.join(name)).unwrap();
    }
    put(&world.library.prompt_file("summarise"), "---\ndescription: Summarise a thread\n---\nSummarise {{thread}}");
    let list = read(&world);

    let docs: Vec<&Entry> = list.entries[Kind::Skills.index()].iter().filter(|entry| entry.name == "docs").collect();
    assert_eq!(docs.len(), 1, "the library's copy and the link in Claude's folder are one entry");
    assert_eq!((docs[0].scope, docs[0].source, docs[0].agent), (Scope::Library, Source::Library, None));
    assert_eq!(docs[0].readers, vec![VendorId::Claude]);
    assert_eq!(named(&list, Kind::Skills, "cursio").source, Source::Cursio);
    assert_eq!(named(&list, Kind::Skills, "idle").readers, Vec::<VendorId>::new(), "a skill nobody was given has no mark");
    let prompt = named(&list, Kind::Commands, "summarise");
    assert_eq!((prompt.scope, prompt.source, prompt.about.as_str()), (Scope::Library, Source::Library, "Summarise a thread"));
    assert!(prompt.readers.is_empty(), "a prompt of the library is typed from the palette, not given to an agent");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_file_is_read_at_its_head_only() {
    let dir = folder("head");
    let file = dir.join("big").join("SKILL.md");
    // 256 KiB of body, and a description that stands after 8 KiB of other keys: it is beyond the head and is not seen.
    let padding: String = (0..400).map(|n| format!("key{n}: {}\n", "x".repeat(20))).collect();
    put(&file, &format!("---\nname: big\n{padding}description: late words\n---\n{}", "body\n".repeat(52_000)));
    assert!(fs::metadata(&file).unwrap().len() >= 256 * 1024);
    let text = head(&file).unwrap();
    assert!(text.len() <= MOST_HEAD, "{} bytes", text.len());
    let (name, about) = describe(&text);
    assert_eq!(name, None, "the front matter is cut by the head, so it is not read as one");
    assert!(!about.contains("late words"));
    // A plain file's first line is its description, and a cut that would end inside a letter is never shown as a broken one.
    let letters = dir.join("letters.md");
    put(&letters, &"é".repeat(MOST_HEAD));
    assert!(!head(&letters).unwrap().contains('\u{fffd}'));
    let _ = fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn a_file_that_cannot_be_read_is_a_row_that_says_so() {
    let dir = folder("unreadable");
    let home = dir.join("home");
    let skills = of(VendorId::Claude, &home).join("skills");
    skill(&skills, "good", "Reads");
    fs::create_dir_all(skills.join("binary")).unwrap();
    fs::write(skills.join("binary/SKILL.md"), [0x89u8, b'P', b'N', b'G', 0, 1, 2]).unwrap();
    fs::create_dir_all(skills.join("dangling")).unwrap();
    std::os::unix::fs::symlink(dir.join("not-there"), skills.join("dangling/SKILL.md")).unwrap();
    fs::create_dir_all(skills.join("locked")).unwrap();
    let locked = skills.join("locked/SKILL.md");
    fs::write(&locked, "---\nname: locked\n---\n").unwrap();
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
    let can_still_read = File::open(&locked).is_ok();

    let list = read(&world(&home, None));
    assert_eq!(named(&list, Kind::Skills, "good").reading, Reading::Read, "one bad file does not take the others out of the list");
    assert_eq!(named(&list, Kind::Skills, "binary").reading, Reading::Unreadable("is not text".to_string()));
    assert!(matches!(named(&list, Kind::Skills, "dangling").reading, Reading::Unreadable(_)));
    if !can_still_read {
        assert!(matches!(named(&list, Kind::Skills, "locked").reading, Reading::Unreadable(_)));
    }
    // Nothing of an unreadable file is shown as if it were read.
    assert_eq!(named(&list, Kind::Skills, "binary").about, "");
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o644)).unwrap();
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn the_cap_is_for_one_agent_and_one_kind() {
    let dir = folder("cap");
    let home = dir.join("home");
    let claude = of(VendorId::Claude, &home).join("skills");
    for n in 0..MOST_PER_AGENT + 20 {
        skill(&claude, &format!("s{n:04}"), "x");
    }
    skill(&of(VendorId::Codex, &home).join("skills"), "audit", "x");
    let list = read(&world(&home, None));
    let own = |id| list.entries[Kind::Skills.index()].iter().filter(|entry| entry.agent == Some(id)).count();
    assert_eq!(own(VendorId::Claude), MOST_PER_AGENT, "the first {MOST_PER_AGENT}, by name");
    assert_eq!(own(VendorId::Codex), 1, "Claude Code's long list does not use up Codex's share");
    assert!(names(&list, Kind::Skills).contains(&"s0000") && !names(&list, Kind::Skills).contains(&"s0519"));
    let cuts: Vec<&Note> = list.notes.iter().filter(|note| note.text.starts_with("Showing the first 500")).collect();
    assert_eq!(cuts.len(), 1, "{:?}", list.notes);
    assert_eq!((cuts[0].agent, cuts[0].kind), (Some(VendorId::Claude), Kind::Skills));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_servers_secrets_are_never_kept_and_cursios_own_is_marked() {
    let dir = folder("servers");
    let home = dir.join("home");
    put(
        &home.join(".claude.json"),
        r#"{ "mcpServers": {
            "docs": { "command": "npx", "args": ["-y", "@acme/docs", "--token", "SECRET-ARG"], "env": { "API_KEY": "SECRET-ENV" } },
            "site": { "type": "http", "url": "https://user:SECRET-USER@example.com/path?token=SECRET-QUERY", "headers": { "Authorization": "SECRET-HEADER" } },
            "cursio": { "command": "/Applications/Cursio.app/Contents/MacOS/cursio", "args": ["mcp"] }
        } }"#,
    );
    // omp has no settings sheet: its file is read by the reader of this module.
    put(&of(VendorId::Omp, &home).join("mcp.json"), r#"{ "mcpServers": { "files": { "command": "/usr/local/bin/files-server", "args": ["--key", "SECRET-OMP"] } } }"#);
    let list = read(&world(&home, None));
    let shown = format!("{list:?}");
    for secret in ["SECRET-ARG", "SECRET-ENV", "SECRET-USER", "SECRET-QUERY", "SECRET-HEADER", "SECRET-OMP"] {
        assert!(!shown.contains(secret), "{secret} was kept");
    }
    assert_eq!(named(&list, Kind::Servers, "docs").agent, Some(VendorId::Claude));
    assert_eq!(named(&list, Kind::Servers, "docs").scope, Scope::User);
    assert_eq!(named(&list, Kind::Servers, "cursio").source, Source::Cursio);
    let files = named(&list, Kind::Servers, "files");
    assert_eq!((files.agent, files.about.as_str()), (Some(VendorId::Omp), "files-server"));
    // A file that is not JSON is a note, not a failure.
    put(&of(VendorId::Omp, &home).join("mcp.json"), "{ not json");
    let list = read(&world(&home, None));
    assert!(list.notes.iter().any(|note| note.kind == Kind::Servers && note.agent == Some(VendorId::Omp) && note.text.ends_with("is not valid JSON")), "{:?}", list.notes);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn the_library_servers_are_listed_with_the_agents_that_were_given_them() {
    let dir = folder("library-servers");
    let home = dir.join("home");
    let world = world(&home, None);
    fs::create_dir_all(of(VendorId::Claude, &home)).unwrap();
    // MENDED to the new fact: a server whose program is not to be found says so in place of the program's name, so the test has the program that its server starts, as a computer with Node has.
    let _npx = crate::testkit::programs_first::with(&["npx"]);
    world.library.add_server(crate::library::Server::stdio("docs", "npx", &["-y", "@acme/docs"]), false).unwrap();
    let list = read(&world);
    let docs = named(&list, Kind::Servers, "docs");
    assert_eq!((docs.scope, docs.source, docs.agent, docs.about.as_str()), (Scope::Library, Source::Library, None, "npx"));
    assert!(docs.readers.is_empty(), "no agent was given it yet");
    assert_eq!(docs.file, None, "the library's file of servers may hold a token and is not offered to be opened");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn hooks_are_told_by_event_and_count_and_what_they_run_is_never_read_out() {
    let dir = folder("hooks");
    let (home, proj) = (dir.join("home"), dir.join("proj"));
    let ours = r#"{ "type": "command", "command": "\"$CURSIO_BIN\" hook claude Stop" }"#;
    put(
        &of(VendorId::Claude, &home).join("settings.json"),
        &format!(
            r#"{{ "hooks": {{
                "PreToolUse": [ {{ "matcher": "Bash", "hooks": [ {{ "type": "command", "command": "SECRET-COMMAND --flag" }} ] }} ],
                "Stop": [ {{ "hooks": [ {ours} ] }} ]
            }} }}"#
        ),
    );
    put(&proj.join(".claude/settings.local.json"), r#"{ "hooks": { "PostToolUse": [ { "hooks": [ { "command": "a" }, { "command": "b" } ] } ] } }"#);
    put(
        &of(VendorId::Cursor, &home).join("hooks.json"),
        r#"{ "version": 1, "hooks": { "beforeShellExecution": [ { "command": "./SECRET-AUDIT.sh" }, { "command": "./other.sh" } ], "stop": [ { "command": "\"$CURSIO_BIN\" hook cursor stop" } ] } }"#,
    );
    fs::create_dir_all(of(VendorId::Omp, &home)).unwrap();
    let list = read(&world(&home, Some(&proj)));
    assert!(!format!("{list:?}").contains("SECRET"), "the words of a hook were kept");

    let mine = |agent: VendorId| list.entries[Kind::Hooks.index()].iter().filter(move |entry| entry.agent == Some(agent) && entry.source == Source::Own);
    let claude: Vec<(&str, &str, Scope)> = mine(VendorId::Claude).map(|entry| (entry.name.as_str(), entry.note.as_str(), entry.scope)).collect();
    assert!(claude.contains(&("PreToolUse", "1 program of yours", Scope::User)), "{claude:?}");
    assert!(claude.contains(&("PostToolUse", "2 programs of yours", Scope::Project)), "{claude:?}");
    assert!(!claude.iter().any(|(name, ..)| *name == "Stop"), "an event that only Cursio's hook is on is not the person's");
    let cursor: Vec<(&str, &str)> = mine(VendorId::Cursor).map(|entry| (entry.name.as_str(), entry.note.as_str())).collect();
    assert_eq!(cursor, vec![("beforeShellExecution", "2 programs of yours")]);

    // Cursio's own hooks are one entry for each agent that has them, with how they stand; omp needs none.
    let status: Vec<&Entry> = list.entries[Kind::Hooks.index()].iter().filter(|entry| entry.name == "Cursio status").collect();
    let claude_status = status.iter().find(|entry| entry.agent == Some(VendorId::Claude)).unwrap();
    assert!(claude_status.note.starts_with("1 of "), "{}", claude_status.note);
    assert_eq!(claude_status.readers, vec![VendorId::Claude]);
    let omp_status = status.iter().find(|entry| entry.agent == Some(VendorId::Omp)).unwrap();
    assert_eq!(omp_status.note, "Needs none: it tells Cursio by itself");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn plugins_are_read_where_an_agent_lists_them_and_the_rest_are_not_read() {
    let dir = folder("plugins");
    let home = dir.join("home");
    put(
        &of(VendorId::Claude, &home).join("plugins/installed_plugins.json"),
        r#"{ "version": 2, "plugins": { "context-mode@context-mode": [ { "scope": "user", "version": "1.2.3" } ], "lint@acme": [ { "scope": "project", "version": "0.1" } ] } }"#,
    );
    fs::create_dir_all(of(VendorId::Cursor, &home).join("plugins/cache/market/helper")).unwrap();
    let opencode = of(VendorId::OpenCode, &home);
    put(&opencode.join("plugins/mine.ts"), "// Adds a thing\nexport default {}\n");
    put(&opencode.join("plugins/cursio.js"), "// cursio-extension: 3\nexport default {}\n");
    fs::create_dir_all(of(VendorId::Codex, &home)).unwrap();
    let list = read(&world(&home, None));

    let context = named(&list, Kind::Plugins, "context-mode");
    // MENDED (fix239): this home has no settings.json, so Claude Code has the plugin OFF (`claude plugin list` says disabled): the note is `Off` and the
    // version, which was the note, is in the line of what it says. The version as the note of a plugin that is ON is pinned by the test below.
    assert_eq!((context.agent, context.source, context.scope, context.about.as_str(), context.note.as_str()), (Some(VendorId::Claude), Source::Plugin, Scope::User, "From context-mode \u{b7} 1.2.3", "Off"));
    assert_eq!(named(&list, Kind::Plugins, "lint").scope, Scope::Project);
    assert_eq!(named(&list, Kind::Plugins, "helper").agent, Some(VendorId::Cursor));
    assert_eq!(named(&list, Kind::Plugins, "mine").about, "Adds a thing");
    assert_eq!(named(&list, Kind::Plugins, "mine").source, Source::Own);
    assert_eq!(named(&list, Kind::Plugins, "cursio").source, Source::Cursio, "Cursio's own extension says so in its first lines");
    // Codex has plugins and Cursio does not read them: there is no entry of Codex's, and no count that could be taken for none.
    assert!(list.entries[Kind::Plugins.index()].iter().all(|entry| entry.agent != Some(VendorId::Codex)));
    assert_eq!(crate::vendors::customize::cells(VendorId::Codex.spec())[Kind::Plugins.index()].standing(), crate::vendors::customize::Standing::DoesNotRead);

    // A list that is not JSON, or too big, is a note.
    put(&of(VendorId::Claude, &home).join("plugins/installed_plugins.json"), "[[ no");
    let list = read(&world(&home, None));
    assert!(list.notes.iter().any(|note| note.kind == Kind::Plugins && note.text.ends_with("is not valid JSON")), "{:?}", list.notes);
    fs::write(of(VendorId::Claude, &home).join("plugins/installed_plugins.json"), vec![b' '; MOST_JSON as usize + 1]).unwrap();
    let list = read(&world(&home, None));
    assert!(list.notes.iter().any(|note| note.kind == Kind::Plugins && note.text.ends_with("is bigger than 4 MB")), "{:?}", list.notes);
    let _ = fs::remove_dir_all(&dir);
}

/// fix239: `installed_plugins.json` only lists what was installed. Claude Code has a plugin ON when `enabledPlugins` in its settings says `true` and
/// `claude plugin list` says `disabled` for the rest, so the page says `Off` where the agent does, and the version of an off plugin moves from the
/// note to the line of what it says. A project's or local record is also read from its own project's two settings files, the later file winning.
#[test]
fn a_claude_plugin_is_off_unless_the_settings_of_the_agent_turn_it_on() {
    let dir = folder("plugins-off");
    let (home, proj) = (dir.join("home"), dir.join("proj"));
    let claude = of(VendorId::Claude, &home);
    let record = |scope: &str, version: &str| serde_json::json!([{ "scope": scope, "projectPath": proj.to_str().unwrap(), "version": version }]);
    // a and b are the person's own; p and r are a project's and q a local one, all of the one project that the tab does not work in.
    let installed = serde_json::json!({ "version": 2, "plugins": {
        "a@m": record("user", "1.2.3"), "b@m": record("user", "4.5"), "p@m": record("project", "0.1"), "q@m": record("local", "0.2"),
        "r@m": record("project", "0.3"),
    } });
    put(&claude.join("plugins/installed_plugins.json"), &installed.to_string());
    let enabled = |words: serde_json::Value| serde_json::json!({ "enabledPlugins": words }).to_string();
    // The note of a, b, p, q and r in that order: the version when the plugin is on, `Off` when it is not.
    let read_notes = || -> Vec<String> {
        let list = read(&world(&home, None));
        ["a", "b", "p", "q", "r"].iter().map(|name| named(&list, Kind::Plugins, name).note.clone()).collect()
    };
    let about_of = |name: &str| named(&read(&world(&home, None)), Kind::Plugins, name).about.clone();

    // No settings file at all: nothing is on, and a file that is not there is no fault to tell.
    assert_eq!(read_notes(), ["Off", "Off", "Off", "Off", "Off"]);
    assert_eq!(about_of("a"), "From m \u{b7} 1.2.3");
    let list = read(&world(&home, None));
    assert!(!list.notes.iter().any(|note| note.kind == Kind::Plugins), "{:?}", list.notes);

    // The agent's own settings: `true` is on and keeps the version for its note; `false`, a word that is not a boolean and silence are off. A
    // record of a project is turned on by the person's own word too, when no file of its project is there.
    put(&claude.join("settings.json"), &enabled(serde_json::json!({ "a@m": true, "b@m": false, "p@m": "yes", "r@m": true })));
    assert_eq!(read_notes(), ["1.2.3", "Off", "Off", "Off", "0.3"]);
    assert_eq!((about_of("a"), about_of("b")), ("From m".to_string(), "From m \u{b7} 4.5".to_string()));

    // A project's and a local record are read from the project's own two files as well, the later file over the earlier: the person's, the
    // project's, then the local one. A record of the person's own is never turned on by a file of a project, even one that carries its path.
    put(&proj.join(".claude/settings.json"), &enabled(serde_json::json!({ "b@m": true, "p@m": true, "q@m": true })));
    put(&proj.join(".claude/settings.local.json"), &enabled(serde_json::json!({ "q@m": false })));
    assert_eq!(read_notes(), ["1.2.3", "Off", "0.1", "Off", "0.3"]);
    // The project's word wins over the person's both ways, and a file that says nothing of a plugin leaves what the earlier one said.
    put(&claude.join("settings.json"), &enabled(serde_json::json!({ "a@m": true, "p@m": true, "q@m": false })));
    put(&proj.join(".claude/settings.json"), &enabled(serde_json::json!({ "p@m": false, "q@m": true })));
    put(&proj.join(".claude/settings.local.json"), "{}");
    assert_eq!(read_notes(), ["1.2.3", "Off", "Off", "0.2", "Off"]);

    // A settings file that is not JSON is a note and turns nothing on; the project's files are still read.
    put(&claude.join("settings.json"), "{ no");
    assert_eq!(read_notes(), ["Off", "Off", "Off", "0.2", "Off"]);
    let list = read(&world(&home, None));
    assert!(list.notes.iter().any(|note| note.kind == Kind::Plugins && note.text.ends_with("settings.json is not valid JSON")), "{:?}", list.notes);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn what_an_installer_filled_is_built_in_and_a_person_s_own_is_not() {
    let dir = folder("built-in");
    let home = dir.join("home");
    let cursor = of(VendorId::Cursor, &home);
    skill(&cursor.join("skills"), "mine", "x");
    skill(&cursor.join("skills-cursor"), "create-rule", "Made by the installer");
    let list = read(&world(&home, None));
    assert_eq!(named(&list, Kind::Skills, "mine").scope, Scope::User);
    assert_eq!(named(&list, Kind::Skills, "create-rule").scope, Scope::BuiltIn);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn the_rows_of_a_pill_join_what_is_one_thing_and_keep_the_marks_in_the_order_of_the_registry() {
    let dir = folder("rows");
    let (home, proj) = (dir.join("home"), dir.join("proj"));
    skill(&of(VendorId::Codex, &home).join("skills"), "tdd", "Codex's copy");
    skill(&of(VendorId::Claude, &home).join("skills"), "tdd", "Claude's copy");
    skill(&proj.join(".claude/skills"), "tdd", "");
    skill(&of(VendorId::Claude, &home).join("skills"), "alpha", "First");
    fs::create_dir_all(of(VendorId::Omp, &home)).unwrap();
    let list = read(&world(&home, Some(&proj)));
    let rows = list.rows(Kind::Skills);
    assert_eq!(rows.iter().map(|row| row.name.as_str()).collect::<Vec<_>>(), vec!["alpha", "tdd"], "by name");
    let tdd = &rows[1];
    assert_eq!(tdd.entries.len(), 3, "three places, one row");
    assert_eq!(tdd.agents, vec![VendorId::Claude, VendorId::Codex, VendorId::Omp], "the order of the registry, and omp reads Claude Code's");
    assert_eq!(tdd.scopes, vec![Scope::User, Scope::Project]);
    assert_eq!(tdd.about, "Claude's copy", "the first place that says something");
    assert_eq!(list.count_of(Kind::Skills), 2);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_stamp_changes_when_what_was_read_changes_and_only_then() {
    let dir = folder("stamp");
    let (home, proj) = (dir.join("home"), dir.join("proj"));
    let skills = of(VendorId::Claude, &home).join("skills");
    skill(&skills, "tdd", "x");
    put(&home.join(".claude.json"), r#"{ "mcpServers": {} }"#);
    let world = world(&home, Some(&proj));
    let list = read(&world);
    assert_eq!(list.stamp, stamp_of(&world), "a read and the stamp that is asked for after it agree");
    assert!(!list.is_stale(&world));
    // A new skill, an edited one, the list of servers, and a folder that appears are each a change.
    skill(&skills, "new", "x");
    assert!(list.is_stale(&world), "a new skill");
    let list = read(&world);
    put(&skills.join("tdd/SKILL.md"), "---\nname: tdd\ndescription: a longer description than before\n---\n");
    assert!(list.is_stale(&world), "an edited skill");
    let list = read(&world);
    put(&home.join(".claude.json"), r#"{ "mcpServers": { "docs": { "command": "npx" } } }"#);
    assert!(list.is_stale(&world), "the list of servers");
    let list = read(&world);
    skill(&proj.join(".claude/skills"), "lint", "x");
    assert!(list.is_stale(&world), "a project folder that appears");
    let list = read(&world);
    assert!(!list.is_stale(&world), "nothing changed since");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn what_a_head_says_of_itself_is_found_in_each_of_the_shapes_of_a_file() {
    // Front matter: its name and its description.
    assert_eq!(describe("---\nname: tdd\ndescription: Red green\n---\nBody"), (Some("tdd".to_string()), "Red green".to_string()));
    // Front matter with no description: the first line of the body.
    assert_eq!(describe("---\nname: tdd\n---\n# Heading line\nmore").1, "Heading line", "the mark of a heading is not part of what it says");
    // A TOML command (Gemini CLI's).
    assert_eq!(describe("description = \"Summarise the diff\"\nprompt = \"...\"").1, "Summarise the diff");
    // A script says it in the comment at its top; Cursio's own marker says nothing of a person's.
    assert_eq!(describe("// Adds a thing\nexport default {}").1, "Adds a thing");
    assert_eq!(describe("// cursio-extension: 2\nexport default {}").1, "");
    // Plain text: its first line, with the control characters out and the white space as one space.
    assert_eq!(describe("\u{feff}Be   brief\u{7}\tplease\nsecond").1, "Be brief please");
    // A line that is too long is cut at a whole letter.
    let long = describe(&"é".repeat(300)).1;
    assert_eq!(long.chars().count(), MOST_ABOUT);
}

#[test]
fn a_native_item_does_not_hold_the_text_of_its_file_and_reads_it_when_it_is_asked() {
    let dir = folder("native-body");
    let home = dir.join("home");
    skill(&home.join(".claude/skills"), "plan", "Plans a change");
    let items = crate::library::discover_native(None, &home);
    let item = items.iter().find(|item| item.name == "plan").expect("the skill is found");
    assert_eq!(item.description, "Plans a change");
    assert_eq!(item.body(), "Body of plan.", "the text is read from the file when a caller asks for it");
    // A file that is gone gives no text and no panic.
    fs::remove_file(&item.path).unwrap();
    assert_eq!(item.body(), "");
    let _ = fs::remove_dir_all(&dir);
}

/// Whether `words` has a letter of the Russian alphabet in it: they are the window's words, and not English that the code wrote itself.
fn speaks_russian(words: &str) -> bool {
    words.chars().any(|letter| ('\u{430}'..='\u{44f}').contains(&letter))
}

#[test]
fn what_cursios_own_row_of_hooks_says_is_said_in_the_language_of_the_window() {
    use crate::install::Hooked;
    let dir = folder("hooks-words");
    let home = dir.join("home");
    fs::create_dir_all(of(VendorId::Claude, &home)).unwrap();
    fs::create_dir_all(of(VendorId::Omp, &home)).unwrap();
    let _speaking = crate::testkit::i18n::forced::speak(crate::i18n::Lang::Ru);
    let list = read(&world(&home, None));
    let status: Vec<&Entry> = list.entries[Kind::Hooks.index()].iter().filter(|entry| entry.source == Source::Cursio).collect();
    assert!(status.iter().any(|entry| entry.agent == Some(VendorId::Claude)) && status.iter().any(|entry| entry.agent == Some(VendorId::Omp)), "{status:?}");
    for entry in &status {
        for words in [&entry.name, &entry.about, &entry.note] {
            assert!(speaks_russian(words), "{:?}: {words:?}", entry.agent);
        }
    }
    // Each way that the line of the row can stand but one: how an agent that has them all stands (`Hooked::Yes`) is one word that the window has for a button as well.
    for hooked in [Hooked::NotHere, Hooked::No, Hooked::Partly(1, 5), Hooked::Untrusted(2), Hooked::Old, Hooked::Unreadable("x".to_string())] {
        let (_, line) = hooked_line(&hooked);
        assert!(speaks_russian(&line), "{hooked:?}: {line:?}");
    }
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn where_a_plugin_comes_from_is_said_in_the_language_of_the_window() {
    let dir = folder("market-words");
    let home = dir.join("home");
    put(
        &of(VendorId::Claude, &home).join("plugins/installed_plugins.json"),
        r#"{ "version": 2, "plugins": { "context-mode@market": [ { "scope": "user", "version": "1.2.3" } ] } }"#,
    );
    fs::create_dir_all(of(VendorId::Cursor, &home).join("plugins/cache/market/helper")).unwrap();
    let _speaking = crate::testkit::i18n::forced::speak(crate::i18n::Lang::Ru);
    let list = read(&world(&home, None));
    for name in ["context-mode", "helper"] {
        let about = &named(&list, Kind::Plugins, name).about;
        assert!(speaks_russian(about), "{name}: {about:?}");
    }
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn what_is_wrong_with_a_file_that_is_read_is_told_in_the_language_of_the_window() {
    let dir = folder("wrong-words");
    let home = dir.join("home");
    let file = of(VendorId::Omp, &home).join("mcp.json");
    put(&file, "{ not json");
    let _speaking = crate::testkit::i18n::forced::speak(crate::i18n::Lang::Ru);
    let world = world(&home, None);
    let list = read(&world);
    let shown = world.tilde(&file);
    let told: Vec<&Note> = list.notes.iter().filter(|note| note.kind == Kind::Servers && note.agent == Some(VendorId::Omp)).collect();
    assert_eq!(told.len(), 1, "{:?}", list.notes);
    let why = told[0].text.strip_prefix(shown.as_str()).unwrap_or(&told[0].text);
    assert!(speaks_russian(why), "{why:?} is what is said of {shown}");
    let _ = fs::remove_dir_all(&dir);
}
