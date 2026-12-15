//! What a press of Continue writes, for a chosen agent, in a home of the test's own: the whole home is read before and after (every file, link and folder, with what it holds), and what
//! changed is compared with what the choice names. The writer is the real one (`agents_page::change`, what the Set up switch of Settings, Agents runs), the rows are stand-ins, no
//! program is run and nothing outside the test's home is read or written: a `Places::under` home has its own library and its own folder for each agent.

use super::choice::{self, Choice};
use super::{Agent, Standing};
use crate::firstrun::{Probe, Row};
use crate::settings_ui::agents_page::{self, Places};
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
