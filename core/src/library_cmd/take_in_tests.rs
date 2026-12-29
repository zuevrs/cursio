//! `cursio library import` against a throwaway home: what the agents have is listed with nothing written, a pick takes in only what it names,
//! the pick says which link it makes where, and every card that has a skills folder can be taken from and given to.

use super::*;
use std::path::{Path, PathBuf};

fn home(name: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("cursio-take-in-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).unwrap();
    crate::os_fs::canonical(&path).unwrap()
}

fn put(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

fn run(library: &Library, folders: &Folders, line: &str) -> (i32, String, String) {
    let mut said = Said::default();
    let code = run_with(library, folders, &crate::library::split_words(line).unwrap(), &mut said);
    (code, said.out, said.err)
}

/// Every file under a folder with what is in it, in order: what "nothing was written" is held against.
fn tree(root: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(folder) = stack.pop() {
        let Ok(read) = std::fs::read_dir(&folder) else { continue };
        for entry in read.flatten() {
            let path = entry.path();
            match entry.file_type() {
                Ok(kind) if kind.is_dir() => stack.push(path),
                Ok(kind) if kind.is_symlink() => out.push((path.clone(), format!("link to {:?}", std::fs::read_link(&path).ok()).into_bytes())),
                _ => out.push((path.clone(), std::fs::read(&path).unwrap_or_default())),
            }
        }
    }
    out.sort();
    out
}

const PDF: &str = "---\nname: pdf\ndescription: Make a PDF\n---\nsteps\n";
const SERVERS: &str = "{ \"mcpServers\": { \"docs\": { \"command\": \"npx\", \"args\": [\"-y\", \"docs\"], \"env\": { \"API_KEY\": \"abc-secret\" } } } }";

/// Claude Code has a skill, a command and a server; Codex has a skill; Cursor is there and has nothing.
fn given(name: &str) -> (PathBuf, Folders, Library) {
    let home = home(name);
    let folders = Folders::under(&home);
    put(&folders.claude.join("skills/pdf/SKILL.md"), PDF);
    put(&folders.claude.join("skills/pdf/scripts/run.sh"), "echo\n");
    put(&folders.claude.join("commands/review.md"), "Review {{file}}\n");
    put(&folders.claude_json, SERVERS);
    put(&folders.codex.join("skills/tidy/SKILL.md"), "---\nname: tidy\ndescription: Tidy up\n---\nb\n");
    std::fs::create_dir_all(&folders.cursor).unwrap();
    (home.clone(), folders, Library::at(home.join("lib")))
}

#[test]
fn with_no_pick_what_the_agents_have_is_listed_and_nothing_is_written() {
    let (home, folders, library) = given("list");
    let before = tree(&home);
    for line in ["import", "import --dry-run", "import --agent claude"] {
        let (code, out, err) = run(&library, &folders, line);
        assert_eq!((code, err.as_str()), (0, ""), "{line}: {out}");
        assert!(out.contains("Claude Code: 3 found") && out.contains("skill pdf") && out.contains("prompt review") && out.contains("server docs"), "{line}: {out}");
        assert!(out.contains("nothing is taken in until you pick"), "{line}: {out}");
        assert!(!out.contains("abc-secret"), "no secret is said: {out}");
        assert_eq!(out.contains("Codex: 1 found"), line != "import --agent claude", "{line}: {out}");
        assert!(!library.root().exists(), "{line}: the library was not made");
        assert_eq!(tree(&home), before, "{line}: nothing of the home was touched");
    }
    let (code, out, _) = run(&library, &folders, "import --json");
    assert_eq!(code, 0);
    let json: Value = serde_json::from_str(out.trim()).unwrap();
    let claude = json["agents"].as_array().unwrap().iter().find(|agent| agent["agent"] == "claude").unwrap();
    let found: Vec<&str> = claude["found"].as_array().unwrap().iter().filter_map(Value::as_str).collect();
    assert_eq!(found, ["prompt review", "skill pdf", "server docs"], "{out}");
    let _ = std::fs::remove_dir_all(&home);
}

#[test]
fn a_pick_takes_in_only_what_it_names_and_the_agent_is_as_it_was() {
    let (home, folders, library) = given("pick");
    let before = tree(&folders.claude);
    let (code, out, err) = run(&library, &folders, "import skill pdf");
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    assert!(out.contains("adopted skill pdf from Claude Code"), "{out}");
    assert_eq!(library.skills().items.iter().map(|skill| skill.name.as_str()).collect::<Vec<_>>(), ["pdf"]);
    assert!(library.prompts().items.is_empty() && library.servers().unwrap().is_empty(), "what was not picked stays where it is");
    assert!(library.skill_dir("pdf").join("scripts/run.sh").is_file(), "the whole folder of the skill comes along");
    assert_eq!(tree(&folders.claude), before, "Claude Code's own folder is as it was");
    // The name as the agent writes it finds it too, and a second pick of what is in the library is not taken over.
    let (code, out, _) = run(&library, &folders, "import skill PDF");
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("! skill pdf: there is a skill called pdf already"), "{out}");
    // A command and a server, by their kinds.
    let (code, out, _) = run(&library, &folders, "import prompt review server docs");
    assert_eq!(code, 0, "{out}");
    assert_eq!(library.prompt("review").unwrap().variables, ["file"]);
    assert_eq!(library.server("docs").unwrap().env["API_KEY"], "abc-secret");
    assert!(!out.contains("abc-secret"), "{out}");
    let _ = std::fs::remove_dir_all(&home);
}

#[test]
fn a_pick_that_nobody_has_or_that_two_agents_have_is_said_and_nothing_is_taken() {
    let (home, folders, library) = given("which");
    let (code, out, err) = run(&library, &folders, "import skill nope");
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("! skill nope: none of the agents looked in has it"), "{out} {err}");
    put(&folders.codex.join("skills/pdf/SKILL.md"), "---\nname: pdf\ndescription: Codex's own\n---\nother\n");
    let (code, out, _) = run(&library, &folders, "import skill pdf");
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("Claude Code and Codex have it: say which with --agent"), "{out}");
    assert!(library.skills().items.is_empty(), "nothing was taken for a pick that is not clear");
    let (code, out, _) = run(&library, &folders, "import skill pdf --agent codex");
    assert_eq!(code, 0, "{out}");
    assert_eq!(library.skill("pdf").unwrap().description, "Codex's own");
    let (code, _, err) = run(&library, &folders, "import skill");
    assert_eq!(code, 2, "a kind with no name is not a pick: {err}");
    let (code, _, err) = run(&library, &folders, "import colour red");
    assert_eq!(code, 2, "{err}");
    let (code, _, err) = run(&library, &folders, "import --give codex");
    assert_eq!(code, 2, "a give with nothing picked: {err}");
    let _ = std::fs::remove_dir_all(&home);
}

#[test]
fn a_dry_run_says_the_link_it_would_make_and_every_file_and_writes_none() {
    let (home, folders, library) = given("dry-give");
    let before = tree(&home);
    let (code, out, err) = run(&library, &folders, "import skill pdf --give cursor --dry-run");
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    let link = crate::install::shown(&folders.skills_dir(Agent::Cursor).unwrap().join("pdf"));
    assert!(out.contains("would take skill pdf from Claude Code"), "{out}");
    assert!(out.contains(&format!("{}: would link {link} -> ", Agent::Cursor.title())), "the link and where it goes are said before it is made: {out}");
    assert!(out.contains("files it would write, make or take away") && out.contains(&crate::install::shown(&library.skill_dir("pdf"))), "{out}");
    assert!(out.lines().any(|line| line.trim() == link), "the link is listed as a file: {out}");
    assert_eq!(tree(&home), before, "a dry run writes nothing");
    assert!(!library.root().exists());
    let _ = std::fs::remove_dir_all(&home);
}

#[cfg(unix)]
#[test]
fn a_give_links_the_taken_skill_into_an_agent_that_has_none_and_a_server_is_told_how() {
    let (home, folders, library) = given("give");
    let (code, out, err) = run(&library, &folders, "import skill pdf server docs --give cursor");
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    let link = folders.skills_dir(Agent::Cursor).unwrap().join("pdf");
    assert!(library.is_our_link(&link), "Cursor has a link into the library's copy: {out}");
    assert!(out.contains(&format!("{}: linked ", Agent::Cursor.title())), "{out}");
    assert!(out.contains("server docs: is given to an agent with cursio library install server docs --agent NAME"), "{out}");
    assert!(std::fs::read_to_string(link.join("SKILL.md")).unwrap().contains("description: Make a PDF"), "the link leads to the library's copy of the skill");
    assert!(!folders.cursor.join("mcp.json").exists(), "no server was written into an agent's file");
    let _ = std::fs::remove_dir_all(&home);
}

/// Each card that has a folder of skills: a skill in it is listed and taken in, its own folder stays, and every other such agent that is here is given a link to the library's copy.
#[cfg(unix)]
#[test]
fn every_card_that_has_a_folder_of_skills_is_taken_from_and_given_to() {
    let with_skills: Vec<Agent> = Agent::all().iter().copied().filter(|agent| agent.has_skills()).collect();
    assert!(with_skills.len() >= 2, "{with_skills:?}");
    for source in &with_skills {
        let home = home(&format!("card-{}", source.word()));
        let folders = Folders::under(&home);
        let library = Library::at(home.join("lib"));
        for agent in &with_skills {
            std::fs::create_dir_all(folders.folder(*agent)).unwrap();
            assert!(folders.here(*agent), "{} is here", agent.title());
        }
        let own = folders.skills_dir(*source).unwrap().join("solo");
        put(&own.join("SKILL.md"), "---\nname: solo\ndescription: One of a kind\n---\nbody\n");
        let before = tree(&folders.skills_dir(*source).unwrap());

        let (code, out, _) = run(&library, &folders, "import");
        assert_eq!(code, 0, "{}: {out}", source.word());
        assert!(out.contains(&format!("{}: 1 found", source.title())) && out.contains("skill solo"), "{}: the skill is listed: {out}", source.word());

        let others: Vec<&str> = with_skills.iter().filter(|agent| *agent != source).map(|agent| agent.word()).collect();
        let (code, out, err) = run(&library, &folders, &format!("import skill solo --give {}", others.join(",")));
        assert_eq!((code, err.as_str()), (0, ""), "{}: {out}", source.word());
        assert_eq!(library.skill("solo").unwrap().description, "One of a kind", "{}", source.word());
        assert_eq!(tree(&folders.skills_dir(*source).unwrap()), before, "{}: its own folder is as it was", source.word());
        for other in with_skills.iter().filter(|agent| *agent != source) {
            assert_eq!(
                crate::library_skills::state_for(&library, &folders, *other, "solo"),
                crate::library::State::Installed,
                "{} has the skill that {} had: {out}",
                other.title(),
                source.title()
            );
        }
        let _ = std::fs::remove_dir_all(&home);
    }
}
