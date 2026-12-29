//! A session that its agent deleted is taken out of what was kept of the agent's answers (`forget`), in every project's file and in no other agent's.

use super::*;

fn said(id: &str) -> Said {
    Said { agent: String::new(), id: id.into(), cwd: "/work/app".into(), title: Some(format!("title of {id}")), at: Some(10) }
}

fn kept(agent: &str, root: &str, machine: Option<&str>, ids: &[&str]) -> Cache {
    Cache { agent: agent.into(), root: root.into(), machine: machine.map(str::to_string), when: 1_000, sessions: ids.iter().map(|id| said(id)).collect() }
}

fn ids(dir: &Path, machine: Option<&str>, agent: &str, root: &str) -> Vec<String> {
    load(dir, machine, agent, Path::new(root)).map(|cache| cache.sessions.into_iter().map(|said| said.id).collect()).unwrap_or_default()
}

#[test]
fn a_session_the_agent_deleted_goes_from_the_files_of_every_project_that_listed_it() {
    let dir = crate::testkit::scratch::fresh("asked-forget-projects");
    save(&dir, &kept("Devin", "/work/app", None, &["a", "b"])).unwrap();
    save(&dir, &kept("Devin", "/work/other", None, &["b", "c"])).unwrap();
    forget(&dir, "Devin", "b");
    assert_eq!(ids(&dir, None, "Devin", "/work/app"), ["a"]);
    assert_eq!(ids(&dir, None, "Devin", "/work/other"), ["c"]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn another_agents_session_of_the_same_id_and_another_computers_answer_stay() {
    let dir = crate::testkit::scratch::fresh("asked-forget-others");
    save(&dir, &kept("Devin", "/work/app", None, &["a"])).unwrap();
    save(&dir, &kept("Grok", "/work/app", None, &["a"])).unwrap();
    save(&dir, &kept("Devin", "/work/app", Some("build-box"), &["a"])).unwrap();
    forget(&dir, "Devin", "a");
    assert!(ids(&dir, None, "Devin", "/work/app").is_empty(), "the one that was asked to delete it");
    assert_eq!(ids(&dir, None, "Grok", "/work/app"), ["a"], "another agent's list is its own");
    assert_eq!(ids(&dir, Some("build-box"), "Devin", "/work/app"), ["a"], "what another computer said of it is not this computer's to change");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn nothing_kept_and_files_that_are_not_answers_are_left_as_they_are() {
    let dir = crate::testkit::scratch::fresh("asked-forget-nothing");
    forget(&dir, "Devin", "a");
    std::fs::create_dir_all(dir.join("asked")).unwrap();
    std::fs::write(dir.join("asked").join("notes.txt"), "not an answer").unwrap();
    std::fs::write(dir.join("asked").join("broken.json"), "{ not json").unwrap();
    save(&dir, &kept("Devin", "/work/app", None, &["x"])).unwrap();
    forget(&dir, "Devin", "a");
    assert_eq!(ids(&dir, None, "Devin", "/work/app"), ["x"], "a session that is not there changes nothing");
    assert_eq!(std::fs::read_to_string(dir.join("asked").join("broken.json")).unwrap(), "{ not json");
    assert_eq!(std::fs::read_to_string(dir.join("asked").join("notes.txt")).unwrap(), "not an answer");
    let _ = std::fs::remove_dir_all(&dir);
}
