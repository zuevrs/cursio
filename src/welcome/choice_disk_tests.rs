//! What a press of Continue writes, for a chosen agent, in a home of the test's own: the whole home is read before and after (every file, link and folder, with what it holds), and what
//! changed is compared with what the choice names, and with what the preview (`choice::changes`) said before the press. The writer is the real one (`agents_page::change`, what the Set up
//! switch of Settings, Agents runs), the rows are stand-ins, no program is run and nothing outside the test's home is read or written: a `Places::under` home has its own library and its own
//! folder for each agent.

use super::choice::{self, Choice, changes};
use super::{Agent, Standing};
use crate::firstrun::{Probe, Row};
use crate::library_skills;
use crate::settings_ui::agents_page::{self, Places, Put, PutKind};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

fn row(agent: Agent, here: bool, signed_in: Option<bool>) -> Row {
    Row {
        agent,
        here,
        program: here.then(|| PathBuf::from("/stand-in")),
        probe: Probe::Answered { version: Some("1.0".into()), signed_in },
        hooks: if here { Standing::Open } else { Standing::Absent },
    }
}

fn ready(agent: Agent) -> Row {
    row(agent, true, Some(true))
}

/// A home of the test's own, empty, with the library's own skill in it; what is written for an agent goes into it and nowhere else.
fn home_of(name: &str) -> (PathBuf, Places) {
    let home = std::env::temp_dir().join(format!("cursio-choice-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(&home).unwrap();
    let places = Places::under(&home);
    places.library.ensure_builtin_skill("cursio").expect("the built-in skill");
    (home, places)
}

/// What a test leaves behind is taken away, a folder that was made unwritable included.
fn finish(home: &Path) {
    use std::os::unix::fs::PermissionsExt as _;
    for entry in std::fs::read_dir(home).into_iter().flatten().flatten() {
        let _ = std::fs::set_permissions(entry.path(), std::fs::Permissions::from_mode(0o755));
    }
    let _ = std::fs::remove_dir_all(home);
}

/// The folder an agent keeps its own things in, from the home: where it is made for the test and where what is written for it goes.
fn folder_in(home: &Path, agent: Agent) -> PathBuf {
    agent.spec().default_home_in(home)
}

/// The agent's folder as a person's own: made, with a file of the person's in it that nothing of Cursio's has a reason to touch.
fn own_folder(home: &Path, agent: Agent) -> PathBuf {
    let folder = folder_in(home, agent);
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("keep-me"), format!("{}'s own", agent.title())).unwrap();
    folder
}

/// Everything under `home` by its path from `home`: a file with its text, a link with where it leads, a folder with nothing.
fn snapshot(home: &Path) -> BTreeMap<String, String> {
    fn walk(dir: &Path, home: &Path, out: &mut BTreeMap<String, String>) {
        for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let path = entry.path();
            let rel = path.strip_prefix(home).unwrap().to_string_lossy().into_owned();
            let Ok(kind) = std::fs::symlink_metadata(&path) else { continue };
            if kind.file_type().is_symlink() {
                out.insert(rel, format!("link to {}", std::fs::read_link(&path).map(|to| to.display().to_string()).unwrap_or_default()));
            } else if kind.is_dir() {
                out.insert(rel, "folder".to_string());
                walk(&path, home, out);
            } else {
                out.insert(rel, format!("file: {}", std::fs::read_to_string(&path).unwrap_or_default()));
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(home, home, &mut out);
    out
}

/// The paths that are not as they were: new, gone or holding something else.
fn changed(before: &BTreeMap<String, String>, after: &BTreeMap<String, String>) -> Vec<String> {
    let mut paths: Vec<String> = after.iter().filter(|(path, now)| before.get(*path) != Some(*now)).map(|(path, _)| path.clone()).collect();
    paths.extend(before.keys().filter(|path| !after.contains_key(*path)).cloned());
    paths.sort();
    paths
}

/// Whether a path of `changed` is inside the folder of this agent.
fn in_folder_of(home: &Path, agent: Agent, path: &str) -> bool {
    Path::new(path).starts_with(folder_in(home, agent).strip_prefix(home).unwrap())
}

/// The agents of the fixtures: two that are ready, one that is signed out and one that is not here, the folders of all of them as a person's own, and a third ready one.
struct Fixture {
    home: PathBuf,
    places: Places,
    rows: Vec<Row>,
}

fn fixture(name: &str) -> Fixture {
    let (home, places) = home_of(name);
    for agent in [Agent::Claude, Agent::Codex, Agent::Gemini, Agent::Pi, Agent::Cursor] {
        own_folder(&home, agent);
    }
    let rows = vec![ready(Agent::Claude), ready(Agent::Codex), row(Agent::Pi, true, Some(false)), row(Agent::Cursor, false, None), ready(Agent::Gemini)];
    Fixture { home, places, rows }
}

impl Fixture {
    /// One press of Continue for this choice, with the real writer, and what it changed in the home.
    fn press(&self, choice: Choice, done: &[Agent]) -> (choice::Written, Vec<String>) {
        let before = snapshot(&self.home);
        let plan = choice.plan(&self.rows, true);
        let written = choice::write(&plan, done, |agent| agents_page::change(&self.places, agent, false));
        let after = snapshot(&self.home);
        (written, changed(&before, &after))
    }

    /// The changed paths that are neither in the folder of the chosen agent nor in Cursio's own library: what a press touched that it had no business with.
    fn strays(&self, chosen: Agent, touched: &[String]) -> Vec<String> {
        touched.iter().filter(|path| !(in_folder_of(&self.home, chosen, path) || Path::new(path).starts_with("library"))).cloned().collect()
    }
}

#[test]
fn choosing_one_of_two_ready_agents_writes_into_the_folder_of_that_agent_alone() {
    let fixture = fixture("one-of-two");
    let (written, touched) = fixture.press(Choice::Agent(Agent::Codex), &[]);
    assert_eq!(written.done, [Agent::Codex], "{written:?}");
    assert!(written.failed.is_empty(), "{written:?}");
    assert!(touched.iter().any(|path| in_folder_of(&fixture.home, Agent::Codex, path)), "Codex was set up, so its folder has changed: {touched:?}");
    assert_eq!(fixture.strays(Agent::Codex, &touched), Vec::<String>::new(), "nothing of Claude Code's, Gemini CLI's, pi's or Cursor Agent's is touched: {touched:?}");
    for other in [Agent::Claude, Agent::Gemini, Agent::Pi, Agent::Cursor] {
        let own = std::fs::read_to_string(folder_in(&fixture.home, other).join("keep-me")).unwrap();
        assert_eq!(own, format!("{}'s own", other.title()));
        assert_eq!(std::fs::read_dir(folder_in(&fixture.home, other)).unwrap().count(), 1, "{} has only what the person put there", other.title());
    }
    finish(&fixture.home);
}

#[test]
fn what_the_choice_narrows_is_what_every_ready_agent_would_have_been_given() {
    // The same fixture with nothing chosen: the three agents that are ready are all written to, so the test above is about the choice and not about a writer that writes nothing.
    let fixture = fixture("everyone");
    let (written, touched) = fixture.press(Choice::Everyone, &[]);
    assert_eq!(written.done, [Agent::Claude, Agent::Codex, Agent::Gemini], "{written:?}");
    for agent in [Agent::Claude, Agent::Codex, Agent::Gemini] {
        assert!(touched.iter().any(|path| in_folder_of(&fixture.home, agent, path)), "{}: {touched:?}", agent.title());
    }
    for agent in [Agent::Pi, Agent::Cursor] {
        assert!(!touched.iter().any(|path| in_folder_of(&fixture.home, agent, path)), "{} is signed out or not here: {touched:?}", agent.title());
    }
    finish(&fixture.home);
}

#[test]
fn a_second_press_asks_for_nobody_and_a_write_for_the_same_agent_again_touches_no_other() {
    let fixture = fixture("second-press");
    let (first, _) = fixture.press(Choice::Agent(Agent::Claude), &[]);
    assert_eq!(first.done, [Agent::Claude]);
    let before = snapshot(&fixture.home);
    let (second, touched) = fixture.press(Choice::Agent(Agent::Claude), &first.done);
    assert!(second.done.is_empty() && second.failed.is_empty(), "{second:?}");
    assert!(touched.is_empty(), "a press that knows what is done writes nothing: {touched:?}");
    assert_eq!(snapshot(&fixture.home), before);
    // A press that does not know (the card was opened again) is a write for the same agent, and the others are still not in it.
    let (again, touched) = fixture.press(Choice::Agent(Agent::Claude), &[]);
    assert!(again.failed.is_empty(), "{again:?}");
    assert_eq!(fixture.strays(Agent::Claude, &touched), Vec::<String>::new(), "{touched:?}");
    finish(&fixture.home);
}

#[test]
fn a_chosen_agent_that_is_not_here_or_is_signed_out_writes_nothing_for_anyone() {
    for chosen in [Agent::Cursor, Agent::Pi] {
        let fixture = fixture("cannot");
        let (written, touched) = fixture.press(Choice::Agent(chosen), &[]);
        assert!(written.done.is_empty() && written.failed.is_empty(), "{}: {written:?}", chosen.title());
        assert!(touched.is_empty(), "{}: no other agent takes the place of the one that was chosen: {touched:?}", chosen.title());
        finish(&fixture.home);
    }
}

#[test]
fn nobody_writes_nothing_whatever_is_ready() {
    let fixture = fixture("nobody");
    let before = snapshot(&fixture.home);
    let (written, touched) = fixture.press(Choice::Nobody, &[]);
    assert!(written.done.is_empty() && written.failed.is_empty() && touched.is_empty(), "{written:?} {touched:?}");
    assert_eq!(snapshot(&fixture.home), before);
    finish(&fixture.home);
}

#[test]
fn a_chosen_agent_that_cannot_be_written_for_fails_alone_and_leaves_every_other_agent_as_it_was() {
    use std::os::unix::fs::PermissionsExt as _;
    let fixture = fixture("fails");
    let skills = fixture.places.folders.skills_dir(crate::library::Agent::Claude).expect("Claude Code reads skills");
    std::fs::create_dir_all(&skills).unwrap();
    std::fs::set_permissions(&skills, std::fs::Permissions::from_mode(0o555)).unwrap();
    // A user that may write anywhere (a build that runs as root) cannot be refused by a mode: the test is for the others.
    if std::fs::write(skills.join("probe"), "x").is_ok() {
        finish(&fixture.home);
        return;
    }
    let (written, touched) = fixture.press(Choice::Agent(Agent::Claude), &[]);
    assert!(written.done.is_empty(), "{written:?}");
    assert_eq!(written.failed.len(), 1, "{written:?}");
    assert_eq!(written.failed[0].0, Agent::Claude);
    assert_eq!(fixture.strays(Agent::Claude, &touched), Vec::<String>::new(), "{touched:?}");
    // The next press tries the same agent again, and only it.
    let (retry, touched) = fixture.press(Choice::Agent(Agent::Claude), &written.done);
    assert_eq!(retry.failed.len(), 1, "{retry:?}");
    assert_eq!(fixture.strays(Agent::Claude, &touched), Vec::<String>::new(), "{touched:?}");
    // The adapters that go with the plan are the chosen agent's, failed or not.
    assert_eq!(Choice::Agent(Agent::Claude).plan(&fixture.rows, true).adapters(), [Agent::Claude.spec().key]);
    finish(&fixture.home);
}

/// A path of `home` as `snapshot` and `changed` say it.
fn rel(home: &Path, place: &Path) -> String {
    place.strip_prefix(home).unwrap().to_string_lossy().into_owned()
}

#[test]
fn the_preview_writes_nothing_and_the_press_writes_what_it_named_and_no_more() {
    for chosen in [Agent::Claude, Agent::Codex, Agent::Gemini] {
        let fixture = fixture(&format!("preview-{}", chosen.word()));
        let plan = Choice::Agent(chosen).plan(&fixture.rows, true);
        let before = snapshot(&fixture.home);
        let shown = changes(&plan, &fixture.places);
        assert_eq!(snapshot(&fixture.home), before, "{}: a preview writes nothing", chosen.title());
        assert_eq!(shown.len(), 1, "{}: one entry, for the agent that was chosen: {shown:?}", chosen.title());
        let put = &shown[0].put;
        assert_eq!(shown[0].agent, chosen);
        assert!(put.trouble.is_empty() && !put.left_alone, "{}: {put:?}", chosen.title());
        assert!(put.puts.iter().all(|each| each.agent == chosen), "{}: nothing is written in the folder of another agent: {put:?}", chosen.title());
        assert!(put.puts.iter().any(|each| each.kind == PutKind::Hooks), "{}: its hooks go in: {put:?}", chosen.title());

        let (written, touched) = fixture.press(Choice::Agent(chosen), &[]);
        assert_eq!(written.done, [chosen], "{written:?}");
        // What the preview named is what the press made: every place that it gave.
        let named: Vec<String> = put.puts.iter().filter_map(|each| each.place.as_deref()).map(|place| rel(&fixture.home, place)).collect();
        for place in &named {
            assert!(touched.contains(place), "{}: the preview named {place} and the press did not make it: {touched:?}", chosen.title());
        }
        // And what the press touched is in the preview: a place it named, a folder that holds one, or a file that a line of the writer's own dry run says (Codex is told to trust its hooks in
        // a second file of its own). The library is Cursio's own.
        let words: String = put.puts.iter().flat_map(|each| each.says.iter()).cloned().collect::<Vec<_>>().join("\n");
        for path in touched.iter().filter(|path| !Path::new(path).starts_with("library")) {
            let name = Path::new(path).file_name().unwrap().to_string_lossy();
            let said = named.contains(path) || named.iter().any(|place| Path::new(place).starts_with(path)) || words.contains(&*name);
            assert!(said, "{}: the press touched {path} and the preview did not say so: {put:?}", chosen.title());
        }
        finish(&fixture.home);
    }
}

#[test]
fn the_changes_of_a_plan_are_for_its_agents_alone_and_agree_with_what_it_fetches_and_says() {
    let fixture = fixture("agree");
    for choice in [Choice::Everyone, Choice::Agent(Agent::Codex), Choice::Agent(Agent::Pi), Choice::Agent(Agent::Cursor), Choice::Nobody] {
        let plan = choice.plan(&fixture.rows, true);
        let shown = changes(&plan, &fixture.places);
        assert_eq!(shown.iter().map(|each| each.agent).collect::<Vec<_>>(), plan.agents(), "{choice:?}");
        assert_eq!(shown.iter().filter_map(|each| each.adapter).collect::<Vec<_>>(), plan.adapters(), "{choice:?}");
        assert_eq!(shown.iter().any(|each| each.note), plan.note(), "{choice:?}");
    }
    // The switch turned off plans nothing for any choice, so there is nothing to show.
    assert!(changes(&Choice::Agent(Agent::Codex).plan(&fixture.rows, false), &fixture.places).is_empty());
    finish(&fixture.home);
}

#[test]
fn an_agent_that_has_not_made_its_folder_yet_is_previewed_with_its_folders_made_first() {
    let (home, places) = home_of("no-folder");
    let rows = vec![ready(Agent::Claude)];
    let folder = folder_in(&home, Agent::Claude);
    assert!(!folder.exists(), "the person has not started Claude Code yet");
    let plan = Choice::Agent(Agent::Claude).plan(&rows, true);
    let shown = changes(&plan, &places);
    let skills = places.folders.skills_dir(crate::library::Agent::Claude).unwrap();
    let steps: Vec<(PutKind, Option<PathBuf>)> = shown[0].put.puts.iter().map(|each| (each.kind, each.place.clone())).collect();
    assert_eq!(steps[..3], [(PutKind::Folder, Some(folder.clone())), (PutKind::Folder, Some(skills.clone())), (PutKind::Link, Some(skills.join("cursio")))], "{steps:?}");
    assert!(matches!(&steps[3..], [(PutKind::Hooks, Some(file))] if file.starts_with(&folder)), "{steps:?}");
    assert!(!folder.exists(), "the preview made nothing");

    let before = snapshot(&home);
    let written = choice::write(&plan, &[], |agent| agents_page::change(&places, agent, false));
    assert_eq!(written.done, [Agent::Claude], "{written:?}");
    let touched = changed(&before, &snapshot(&home));
    for place in steps.iter().filter_map(|(_, place)| place.as_deref()) {
        assert!(std::fs::symlink_metadata(place).is_ok(), "{} was named and is there now: {touched:?}", place.display());
    }
    finish(&home);
}

#[test]
fn a_skill_of_the_agents_own_in_the_place_is_left_alone_in_the_preview_and_the_press_and_the_hooks_go_in() {
    let fixture = fixture("own-skill");
    let skills = fixture.places.folders.skills_dir(crate::library::Agent::Claude).unwrap();
    std::fs::create_dir_all(skills.join("cursio")).unwrap();
    std::fs::write(skills.join("cursio/SKILL.md"), "mine").unwrap();
    let plan = Choice::Agent(Agent::Claude).plan(&fixture.rows, true);
    let shown = changes(&plan, &fixture.places);
    let put = &shown[0].put;
    assert!(put.left_alone && put.trouble.is_empty(), "{put:?}");
    assert!(matches!(&put.puts[..], [Put { kind: PutKind::Hooks, .. }]), "only the hooks go in: {put:?}");
    let (written, touched) = fixture.press(Choice::Agent(Agent::Claude), &[]);
    assert_eq!(written.done, [Agent::Claude], "{written:?}");
    assert_eq!(std::fs::read_to_string(skills.join("cursio/SKILL.md")).unwrap(), "mine");
    assert_eq!(fixture.strays(Agent::Claude, &touched), Vec::<String>::new(), "{touched:?}");
    let skills = rel(&fixture.home, &skills);
    assert!(!touched.iter().any(|path| Path::new(path).starts_with(&skills)), "nothing in the folder of skills: {touched:?}");
    finish(&fixture.home);
}

#[test]
fn choosing_claude_code_says_that_opencodes_own_link_goes_and_that_is_the_only_write_outside_its_folder() {
    let fixture = fixture("give-way");
    let opencode = crate::library::Agent::OpenCode;
    std::fs::create_dir_all(fixture.places.folders.folder(opencode)).unwrap();
    // OpenCode was set up before, alone: it has a link of its own.
    let names = ["cursio".to_string()];
    let earlier = library_skills::skills_plan(&fixture.places.library, opencode, &fixture.places.folders, &names, false);
    assert!(library_skills::apply(&earlier).iter().all(|line| !line.bad), "{:?}", earlier.steps);
    let link = fixture.places.folders.skills_dir(opencode).unwrap().join("cursio");
    assert!(std::fs::symlink_metadata(&link).is_ok(), "OpenCode has its own link");

    let plan = Choice::Agent(Agent::Claude).plan(&fixture.rows, true);
    let shown = changes(&plan, &fixture.places);
    let elsewhere: Vec<&Put> = shown[0].put.puts.iter().filter(|each| each.agent != Agent::Claude).collect();
    assert_eq!(elsewhere.len(), 1, "{:?}", shown[0].put);
    assert_eq!((elsewhere[0].agent, elsewhere[0].kind, elsewhere[0].place.as_deref()), (Agent::OpenCode, PutKind::Unlink, Some(link.as_path())));

    let (written, touched) = fixture.press(Choice::Agent(Agent::Claude), &[]);
    assert_eq!(written.done, [Agent::Claude], "{written:?}");
    assert!(std::fs::symlink_metadata(&link).is_err(), "OpenCode's own link is gone: it reads Claude Code's");
    assert_eq!(fixture.strays(Agent::Claude, &touched), [rel(&fixture.home, &link)], "the link that the preview said, and nothing else outside Claude Code's folder and the library");
    finish(&fixture.home);
}

#[test]
fn a_window_that_keeps_its_data_apart_previews_nothing_and_says_what_the_press_says() {
    let fixture = fixture("trial");
    let places = Places::trial_under(&fixture.home.join("data"), &fixture.home);
    let plan = Choice::Agent(Agent::Claude).plan(&fixture.rows, true);
    let shown = changes(&plan, &places);
    assert!(shown[0].put.puts.is_empty(), "{:?}", shown[0].put);
    assert!(!shown[0].put.trouble.is_empty());
    assert_eq!(shown[0].put.trouble, agents_page::change(&places, Agent::Claude, false), "the preview says what the press says");
    let before = snapshot(&fixture.home);
    let written = choice::write(&plan, &[], |agent| agents_page::change(&places, agent, false));
    assert_eq!(written.failed.len(), 1, "{written:?}");
    assert_eq!(snapshot(&fixture.home), before, "such a window writes nothing in the folders of the agents");
    finish(&fixture.home);
}
