//! What a plugin is told of the Threads, and what it is never told.

use std::path::Path;

use super::snapshot::{MOST_MINUTES, MOST_PANES, MOST_THREADS, PaneFact, Snapshot, State, ThreadFact, project_key};

fn thread(id: &str) -> ThreadFact {
    ThreadFact {
        id: id.to_string(),
        title: format!("Thread {id}"),
        project: Some("p-0123456789".to_string()),
        project_name: Some("cursio".to_string()),
        state: State::Waiting,
        limit: false,
        unread: true,
        pinned: false,
        front: false,
        agents: 1,
        minutes: Some(3),
        parent: None,
        panes: vec![PaneFact { id: format!("{id}-p1"), state: State::Waiting, focused: true }],
    }
}

#[test]
fn the_picture_has_the_facts_the_guide_names_and_leaves_out_what_is_not_known() {
    let mut front = thread("t1");
    front.front = true;
    let mut bare = thread("t2");
    (bare.project, bare.project_name, bare.minutes) = (None, None, None);
    let json = Snapshot::of(vec![front, bare]).to_json();
    assert_eq!(json["api"], 1);
    assert_eq!(json["front"], "t1");
    let first = &json["threads"][0];
    for key in ["id", "title", "state", "limit", "unread", "pinned", "front", "agents", "panes", "project", "project_name", "minutes"] {
        assert!(first.get(key).is_some(), "{key}");
    }
    assert_eq!(first["state"], "waiting");
    assert_eq!(first["panes"][0]["state"], "waiting");
    let second = &json["threads"][1];
    assert!(second.get("project").is_none() && second.get("minutes").is_none() && second.get("parent").is_none(), "what is not known is not said as zero or empty");
}

#[test]
fn the_picture_has_no_key_that_could_hold_a_path_a_message_or_a_command() {
    let json = Snapshot::of(vec![thread("t1")]).to_json();
    let text = json.to_string();
    for word in ["path", "folder", "cwd", "message", "transcript", "command", "branch", "env", "token", "account", "second", "said"] {
        assert!(!text.contains(&format!("\"{word}")), "the picture names `{word}`: {text}");
    }
}

#[test]
fn a_project_has_a_key_that_is_the_same_for_the_same_folder_and_shows_no_path() {
    let one = project_key(Path::new("/Users/someone/work/secret-client"));
    assert_eq!(one, project_key(Path::new("/Users/someone/work/secret-client")));
    assert_ne!(one, project_key(Path::new("/Users/someone/work/other")));
    assert!(one.starts_with("p-") && one.len() == 12 && !one.contains("secret") && !one.contains('/'), "{one}");
    assert_eq!(one, "p-".to_string() + &one[2..], "its form is fixed");
}

#[test]
fn the_picture_is_held_to_its_bounds() {
    let mut many: Vec<ThreadFact> = (0..MOST_THREADS + 25).map(|at| thread(&format!("t{at}"))).collect();
    many[0].title = "w".repeat(1000);
    many[0].minutes = Some(MOST_MINUTES * 100);
    many[0].panes = (0..MOST_PANES + 4).map(|at| PaneFact { id: format!("p{at}"), state: State::Idle, focused: false }).collect();
    let picture = Snapshot::of(many);
    assert_eq!((picture.threads.len(), picture.cut), (MOST_THREADS, 25));
    assert!(picture.threads[0].title.chars().count() <= 121);
    assert_eq!((picture.threads[0].minutes, picture.threads[0].panes.len()), (Some(MOST_MINUTES), MOST_PANES));
}

#[test]
fn the_fingerprint_changes_with_what_the_plugin_is_told_and_with_nothing_else() {
    let (mut a, b) = (Snapshot::of(vec![thread("t1")]), Snapshot::of(vec![thread("t1")]));
    assert_eq!(a.fingerprint(), b.fingerprint());
    a.threads[0].state = State::Working;
    assert_ne!(a.fingerprint(), b.fingerprint());
}

#[test]
fn what_a_document_may_name_is_what_the_plugin_was_told() {
    let known = Snapshot::of(vec![thread("t1")]).known();
    assert!(known.has_thread("t1") && !known.has_thread("t2"));
    assert!(known.has_pane("t1", "t1-p1") && !known.has_pane("t1", "p9") && !known.has_pane("t2", "t1-p1"));
}
