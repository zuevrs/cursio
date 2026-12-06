//! The page of one agent, read from a home that a test made: a rich one, one with nothing in it, an agent that is not installed and one that is not signed
//! in. No agent is run and no file of the person who runs the test is read.

use super::*;
use crate::testkit::agent_sheet::test_home::TestHome;
use crate::agent_sheet::FileState;
use crate::agents_health::Place;
use crate::vendors::customize::Kind as Thing;
use crate::welcome::Standing;
use std::path::Path;
use std::time::Duration;

/// What the look at the computer finds of an agent that is installed in `home/.local/bin`, with the version its own place says.
fn installed(home: &Path) -> Found {
    Found {
        here: true,
        version: Some("2.1.310".into()),
        place: Some(Place { folder: home.join(".local").join("bin"), others: Vec::new() }),
        signed_in: Some(true),
        hooks: Some(Standing::Done),
        ..Found::default()
    }
}

fn known(state: State) -> Known {
    Known { state, step_left: false, known_bad: false }
}

/// What an agent has of each kind, as the counts that a page draws (a kind that is not counted is `None`).
fn counts(data: &Data) -> Vec<(Thing, Option<usize>)> {
    data.has.iter().map(|has| (has.kind, if let Hold::Reads { count, .. } = &has.hold { Some(*count) } else { None })).collect()
}

fn place_of(data: &Data, kind: Thing) -> Option<String> {
    data.has.iter().find(|has| has.kind == kind).and_then(|has| match &has.hold {
        Hold::Reads { add_in, .. } => add_in.clone(),
        _ => None,
    })
}

/// The names of what an agent has of one kind, as the page says them (the kind is one that Cursio reads of that agent).
fn names_of(data: &Data, kind: Thing) -> Vec<String> {
    data.has
        .iter()
        .find(|has| has.kind == kind)
        .and_then(|has| match &has.hold {
            Hold::Reads { names, .. } => Some(names.clone()),
            _ => None,
        })
        .expect("a kind that Cursio reads of the agent")
}

/// A session of Claude Code in `project`, last written to `ago` seconds before now.
fn claude_session(home: &Path, project: &Path, id: &str, said: &str, ago: u64) {
    let text = project.to_string_lossy().into_owned();
    let slug: String = text.chars().map(|ch| if ch.is_ascii_alphanumeric() { ch } else { '-' }).collect();
    let dir = home.join(".claude").join("projects").join(slug);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(format!("{id}.jsonl"));
    let line = serde_json::json!({"type": "user", "cwd": text, "message": {"role": "user", "content": said}});
    std::fs::write(&path, format!("{line}\n")).unwrap();
    let file = std::fs::OpenOptions::new().write(true).open(&path).unwrap();
    file.set_modified(SystemTime::now() - Duration::from_secs(ago)).unwrap();
}

#[test]
fn a_rich_home_gives_the_page_its_program_its_file_and_a_count_of_each_kind() {
    let home = TestHome::of_all_seven("agent-page-rich");
    home.write(".claude/skills/review/SKILL.md", "---\nname: review\ndescription: Look at a change\n---\nRead the diff.\n");
    home.write(".claude/commands/ship.md", "Ship it.\n");
    claude_session(home.home(), &home.project(), "s1", "Fix the loader", 7200);
    let source = Source::under(home.home(), &home.project());

    let data = Data::read(VendorId::Claude, &known(State::Ready), &installed(home.home()), &source);

    assert_eq!(data.vendor, VendorId::Claude);
    assert_eq!(data.stand, Stand::Ready);
    assert_eq!(data.program, Some(Program { version: Some("2.1.310".into()), place: Some("~/.local/bin".into()) }), "the version, and the folder as a person writes it");
    let file = data.file.as_ref().expect("Claude Code has a settings file");
    assert_eq!(file.label, "~/.claude/settings.json");
    assert!(matches!(file.state, FileState::Found { .. }), "{:?}", file.state);
    assert_eq!(
        counts(&data),
        [(Thing::Skills, Some(1)), (Thing::Servers, Some(1)), (Thing::Rules, Some(1)), (Thing::Commands, Some(1)), (Thing::Hooks, Some(0)), (Thing::Subagents, Some(0)), (Thing::Plugins, Some(0))],
        "its skill, its server, the rules of the project and its command are counted by name, and what is not there is a count of none"
    );
    assert_eq!(names_of(&data, Thing::Skills), ["review"]);
    assert_eq!(names_of(&data, Thing::Servers), ["files"]);
    assert_eq!(names_of(&data, Thing::Commands), ["ship"]);
    assert!(names_of(&data, Thing::Hooks).is_empty(), "a kind with nothing in it has no names");
    assert!(!data.status.fault, "its status is in place: {:?}", data.status);
    assert_eq!(data.earlier.count, 1);
    assert!(data.earlier.newest.is_some_and(|secs| (7200..7260).contains(&secs)), "{:?}", data.earlier);
    assert_eq!(data.earlier.lives_in.as_deref(), Some("~/.claude/projects"), "where Claude Code keeps its sessions, as a person writes it");
}

#[test]
fn what_an_agent_has_is_named_with_what_cursio_put_in_and_in_the_order_that_customize_lists_it() {
    let home = TestHome::new("agent-page-names");
    // Two servers, one of them Cursio's own; two skills written in the order that is not the alphabet's.
    home.write(".claude.json", r#"{"mcpServers": {"files": {"command": "npx"}, "cursio": {"command": "/opt/cursio", "args": ["mcp"]}}}"#);
    home.write(".claude/skills/review/SKILL.md", "---\nname: review\ndescription: Look at a change\n---\nRead the diff.\n");
    home.write(".claude/skills/Browser/SKILL.md", "---\nname: Browser\ndescription: Open a page\n---\nOpen it.\n");
    let source = Source::under(home.home(), &home.project());

    let data = Data::read(VendorId::Claude, &known(State::Ready), &installed(home.home()), &source);

    assert_eq!(names_of(&data, Thing::Servers), ["cursio", "files"], "what Cursio put in is something that the agent has, and is one of the names");
    assert_eq!(names_of(&data, Thing::Skills), ["browser", "review"], "by name, as Customize lists them: a skill is called as an agent would type it, in small letters");
    assert_eq!(counts(&data)[..2], [(Thing::Skills, Some(2)), (Thing::Servers, Some(2))], "the count is the number of names");
    assert_eq!(place_of(&data, Thing::Skills), None, "a line that has something in it says no place to put one");
}

#[test]
fn an_agent_that_keeps_its_sessions_in_no_file_has_no_place_for_them() {
    let home = TestHome::new("agent-page-asked");
    let source = Source::under(home.home(), &home.project());

    let data = Data::read(VendorId::OpenCode, &known(State::Ready), &installed(home.home()), &source);

    assert_eq!(data.earlier, Earlier { count: 0, newest: None, lives_in: None }, "its list is what it says it has: there is no folder to name and no count that is read");
}

#[test]
fn nothing_in_the_file_leaves_every_empty_row_saying_where_to_put_one() {
    let home = TestHome::new("agent-page-empty");
    let source = Source::under(home.home(), &home.project());

    let data = Data::read(VendorId::Codex, &known(State::Ready), &installed(home.home()), &source);

    assert!(matches!(data.file.as_ref().map(|file| &file.state), Some(FileState::Missing)), "no settings file yet: {:?}", data.file);
    assert_eq!(data.file.as_ref().map(|file| file.label.as_str()), Some("~/.codex/config.toml"));
    assert_eq!(place_of(&data, Thing::Skills).as_deref(), Some("~/.codex/skills"), "an empty row says what to do, and where");
    assert_eq!(place_of(&data, Thing::Commands).as_deref(), Some("~/.codex/prompts"));
    assert_eq!(place_of(&data, Thing::Servers).as_deref(), Some("~/.codex/config.toml"), "the servers are lines of its settings file");
    for has in &data.has {
        match &has.hold {
            Hold::Reads { count, .. } => assert_eq!(*count, 0, "{:?}", has.kind),
            // Mended to the new fact (2026-12-05): Codex's custom agents are read, so its plugins are the one kind left that Cursio does not read.
            Hold::NotRead | Hold::NotReadBecause(_) => assert!(matches!(has.kind, Thing::Plugins), "Codex has one kind that Cursio does not read yet: {:?}", has.kind),
            Hold::HasNone(_) => panic!("Codex has every kind that it is read for: {:?}", has.kind),
        }
    }
    assert_eq!(data.earlier, Earlier { count: 0, newest: None, lives_in: Some("~/.codex/sessions".into()) }, "none yet, and where Codex would keep them");
}

#[test]
fn an_agent_that_is_not_installed_has_no_program_and_stands_as_not_installed() {
    let home = TestHome::new("agent-page-missing");
    let source = Source::under(home.home(), &home.project());
    let not_here = Found { here: false, ..Found::default() };

    let data = Data::read(VendorId::Gemini, &known(State::NotFound), &not_here, &source);

    assert_eq!(data.stand, Stand::NotInstalled);
    assert_eq!(data.program, None);
    // Cursio has not read where Gemini CLI keeps its skills, so the page says that, with no count, and the card's own reason under it; it never says `None`.
    // Mended to the NEW fact (2026-12-02, b4756): the card's skills cell was `Not` (the agent has none), which the page drew as `None` over a reason that says Cursio has not read where they are; it is
    // `Unknown` now, so the hold is `NotReadBecause` and not `HasNone`. The pin held the cell's `Not` words since 2026-11-22 and holds now that the page says the card's own reason whatever it is.
    // Mended to the NEW fact again (Gemini's skills): the cell reads the folders of the study of 2026-12-05 now (`gemini_grok_skills_tests.rs`), so the page counts what is in them (none here, with the place to put
    // one) and says no reason; the reason that stands is the Library's alone, which still gives Gemini CLI no skill. The pin held the page to `NotReadBecause` and to the same words as the Library's.
    let skills = data.has.iter().find(|has| has.kind == Thing::Skills).expect("a row for every kind");
    let card = VendorId::Gemini.spec();
    assert_eq!(skills.hold, Hold::Reads { count: 0, names: Vec::new(), add_in: Some("~/.gemini/skills".into()) }, "{:?}", skills.hold);
    assert_eq!(card.customize.unread_reason(Thing::Skills), None, "a kind that is read has no reason to give");
    assert!(card.no_skills_reason.is_some(), "the Library still says why it gives Gemini CLI no skill");
}

#[test]
fn an_agent_that_is_not_signed_in_keeps_the_values_that_its_files_say() {
    let home = TestHome::of_all_seven("agent-page-signin");
    let source = Source::under(home.home(), &home.project());
    let signed_out = Found { signed_in: Some(false), ..installed(home.home()) };

    let data = Data::read(VendorId::Codex, &known(State::NeedsSignIn), &signed_out, &source);

    assert_eq!(data.stand, Stand::SignIn);
    assert_eq!(data.program.as_ref().and_then(|program| program.version.as_deref()), Some("2.1.310"), "it is here, and its version is read without a sign-in");
    let file = data.file.as_ref().expect("Codex has a settings file");
    assert!(matches!(file.state, FileState::Found { .. }), "the values of the file are read without a sign-in: {:?}", file.state);
    assert_eq!(counts(&data).iter().find(|(kind, _)| *kind == Thing::Rules), Some(&(Thing::Rules, Some(1))), "the project's rules file is read as before");
}

#[test]
fn the_word_of_the_page_is_the_word_of_the_list() {
    let step = |state: State, step_left: bool, known_bad: bool| Known { state, step_left, known_bad }.stand();
    assert_eq!(step(State::Ready, false, false), Stand::Ready);
    assert_eq!(step(State::Found, true, false), Stand::OneStep, "a step that is left makes the one-step word");
    assert_eq!(step(State::NeedsSignIn, true, false), Stand::SignIn, "signing in comes before setting up");
    assert_eq!(step(State::Failed("did not answer".into()), false, false), Stand::Failed);
    assert_eq!(step(State::Ready, false, true), Stand::Update, "a version that its card knows not to work needs an update");
    assert_eq!(step(State::NotFound, false, true), Stand::NotInstalled, "and an agent that is not here is not here");
}

#[test]
fn the_page_knows_how_much_of_the_agent_cursio_hears_so_that_the_head_can_say_it_in_a_persons_words() {
    let home = TestHome::of_all_seven("agent-page-hears");
    let source = Source::under(home.home(), &home.project());
    let read = |hooks: Option<Standing>| Data::read(VendorId::Claude, &known(State::Found), &Found { hooks, ..installed(home.home()) }, &source).status.hears;
    assert_eq!(read(Some(Standing::Open)), Hears::Not, "none of the hooks are in: Cursio hears nothing");
    assert_eq!(read(Some(Standing::Untrusted)), Hears::Not, "what is in and not trusted is silent: the doctor says `Silent` of it, and so does the page");
    assert_eq!(read(Some(Standing::Some(2, 7))), Hears::Part, "two of seven are in");
    assert_eq!(read(Some(Standing::Done)), Hears::Other, "a whole set of hooks has nothing to be said of it");
    assert_eq!(read(Some(Standing::Old)), Hears::Other, "an older extension keeps the words of its own fact");
    assert_eq!(read(None), Hears::Other, "no word of the hooks at all keeps the words of the fact too");
}
