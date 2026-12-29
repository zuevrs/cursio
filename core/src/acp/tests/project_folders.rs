//! The folders that a Project keeps, as the engine of one Thread gives them to its agent and tells what became of them (`project_folders::reach`, `engine/said.rs`).
//!
//! A Thread is begun with the ids of the folders, never with places (`--project-folder`). Each time a session is begun or gone back to the engine reads the file and the disk, gives the agent the
//! folders that are still the folders that were added, and tells the window what it gave and what it held back and why, once the agent has taken the session. Before each turn it looks again at what it
//! gave. An agent that was given a folder keeps it until its session ends, so what became of one since is told as a restart that is needed, and never as a folder that is gone.
//!
//! Agents here are stand-ins with different things to say of themselves (the way that `extra_dirs` has them), a disposable Project on a scratch disk with folders beside it, and a file of the folders of
//! the test's own. Never a real agent, and never the person's own file.

use super::asleep::claude;
use super::omp_standin::{omp_rpc_options, Wired};
use super::*;
use crate::acp::cli::{command_to_start, command_with_project_flags};
use crate::project_folders::fixtures::{self, Scene};
use crate::project_folders::reach::{self, By, Status, Why};
use crate::project_folders::Folder;

/// A Project (`shop/app`) that keeps two folders beside it, `web` and `api`, in a file of the test's own.
struct Kept {
    scene: Scene,
    web: Folder,
    api: Folder,
}

impl Kept {
    fn new(tag: &str) -> Kept {
        let scene = Scene::new(&format!("engine-{tag}"));
        let (web, api) = (scene.add("web"), scene.add("api"));
        Kept { scene, web, api }
    }

    /// Where a folder of the test is, as the disk spells it.
    fn place(&self, name: &str) -> PathBuf {
        self.scene.top.join(name)
    }

    fn word(&self, name: &str) -> String {
        self.place(name).to_string_lossy().into_owned()
    }
}

/// What an agent that takes the field says of itself: Claude Code and Codex both do.
fn takes_dirs() -> Value {
    json!({"loadSession": true, "sessionCapabilities": {"additionalDirectories": {}, "resume": {}}})
}

/// A Thread of `options` in the Project, begun with the ids of `folders` as the line asks for them, of an agent that said `capabilities`.
fn begun_as(kept: &Kept, options: Options, folders: &[&Folder], capabilities: Value) -> Talk {
    crate::acp::options::remember_parsed_project_folders(folders.iter().map(|folder| folder.id.clone()).collect());
    let mut talk = Talk::new(Options { cwd: kept.scene.project.clone(), ..options });
    talk.engine.folders_store = kept.scene.store();
    up_with(&mut talk, capabilities);
    talk
}

fn begun(kept: &Kept, folders: &[&Folder], capabilities: Value) -> Talk {
    begun_as(kept, chatty(), folders, capabilities)
}

/// The agent takes the session that it was asked for.
fn ready(talk: &mut Talk) {
    assert_eq!(talk.sent.last().expect("a request")["method"], "session/new");
    talk.hears(json!({"jsonrpc": "2.0", "id": last_id(talk), "result": {"sessionId": "s1"}}));
}

fn say(talk: &mut Talk, text: &str) {
    talk.says(chat::Input::Say { text: text.into(), files: Vec::new() });
}

fn ends_turn(talk: &mut Talk) {
    let id = last_prompt(talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {"stopReason": "end_turn"}}));
}

fn request_of<'a>(talk: &'a Talk, method: &str) -> &'a Value {
    talk.sent.iter().find(|line| line["method"] == method).unwrap_or_else(|| panic!("no {method} was sent; sent: {:?}", talk.sent_methods()))
}

/// What the window was last told of the folders: none where nothing was.
fn told_of(talk: &Talk) -> Option<reach::Told> {
    talk.chat.iter().rev().find_map(|event| match event {
        chat::Event::Declared { said } => Some(said.folders_told.clone()),
        _ => None,
    })?
}

fn status(talk: &Talk, folder: &Folder) -> Status {
    told_of(talk).expect("the window was told of the folders").entry(&folder.id).expect("an entry for the folder").status()
}

/// The program is begun again for the session (a Thread that wakes, `Restart agent`): what it says of itself, and the request for the session that follows.
fn loads_session(talk: &mut Talk, capabilities: Value) -> Value {
    let id = last_id(talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {
        "protocolVersion": 1,
        "agentInfo": {"name": "fake", "title": "Fake Agent", "version": "1.2"},
        "agentCapabilities": capabilities,
        "authMethods": [],
    }}));
    let load = talk.sent.last().expect("something was asked").clone();
    assert_eq!((load["method"].as_str(), load["params"]["sessionId"].as_str()), (Some("session/load"), Some("s1")), "{load}");
    load
}

// ---- what a session is begun with

#[test]
fn a_thread_is_given_the_folders_its_project_keeps_in_the_request_and_told_which_were_given_once_the_agent_has_them() {
    let kept = Kept::new("given");
    let mut talk = begun(&kept, &[&kept.web, &kept.api], takes_dirs());
    let new = request_of(&talk, "session/new");
    assert_eq!(new["params"]["cwd"], kept.scene.project.to_string_lossy().as_ref(), "the folder it works in is still the Project's own");
    assert_eq!(new["params"]["additionalDirectories"], json!([kept.word("web"), kept.word("api")]), "{new}");
    assert!(told_of(&talk).is_none(), "nothing is said to be given until the agent has taken the session");
    ready(&mut talk);
    let told = told_of(&talk).expect("told once the session is up");
    assert_eq!(told.by, By::Request);
    assert_eq!(told.given().map(str::to_string).collect::<Vec<_>>(), [kept.word("web"), kept.word("api")]);
    assert_eq!(status(&talk, &kept.web), Status::Confirmed);
    assert_eq!(status(&talk, &kept.api), Status::Confirmed);
    // One session, and the words of the person are all that is said in it.
    say(&mut talk, "compare the two");
    assert_eq!(talk.sent_methods(), ["initialize", "session/new", "session/prompt"]);
    assert_eq!(prompts_sent(&talk), ["compare the two"]);
}

#[test]
fn a_thread_that_asked_for_no_folder_is_begun_as_it_always_was_whatever_its_project_keeps() {
    let kept = Kept::new("none");
    let mut talk = begun(&kept, &[], takes_dirs());
    assert!(request_of(&talk, "session/new")["params"].get("additionalDirectories").is_none());
    ready(&mut talk);
    say(&mut talk, "hello");
    assert!(told_of(&talk).is_none(), "nothing is said of folders that were not asked for");
    assert_eq!(prompts_sent(&talk), ["hello"]);
    // A folder that the Project is given later is no part of a Thread that is begun already.
    kept.scene.add("docs");
    ends_turn(&mut talk);
    say(&mut talk, "again");
    assert!(told_of(&talk).is_none());
}

#[test]
fn an_agent_that_takes_one_folder_is_given_none_and_each_folder_is_held_back_with_the_reason() {
    for capabilities in [json!({}), json!({"sessionCapabilities": {"resume": {}}}), json!({"sessionCapabilities": {"additionalDirectories": null}})] {
        let kept = Kept::new("restricted");
        let mut talk = begun(&kept, &[&kept.web, &kept.api], capabilities.clone());
        assert!(request_of(&talk, "session/new")["params"].get("additionalDirectories").is_none(), "{capabilities}");
        ready(&mut talk);
        let told = told_of(&talk).expect("the window is told that none was given");
        assert_eq!(told.by, By::Nothing, "{capabilities}");
        assert_eq!(told.given().count(), 0, "{capabilities}");
        for folder in [&kept.web, &kept.api] {
            assert_eq!(status(&talk, folder), Status::Unavailable(Why::AgentTakesOne), "{capabilities}");
        }
        // The agent works in the Project's own folder: no other session, and no words of Cursio's own in the one it has.
        say(&mut talk, "look at the web folder");
        assert_eq!(talk.sent_methods(), ["initialize", "session/new", "session/prompt"], "{capabilities}");
        assert_eq!(prompts_sent(&talk), ["look at the web folder"], "{capabilities}");
    }
}

#[test]
fn a_folder_that_is_gone_or_is_another_folder_when_the_session_begins_is_held_back_and_nothing_takes_its_place() {
    let kept = Kept::new("gone");
    // A sibling that looks like the folder that was renamed is never taken for it.
    kept.scene.folder("web-2");
    std::fs::rename(kept.place("web"), kept.place("web-renamed")).unwrap();
    fixtures::replace_by_another(&kept.place("api"));
    let mut talk = begun(&kept, &[&kept.web, &kept.api], takes_dirs());
    assert!(request_of(&talk, "session/new")["params"].get("additionalDirectories").is_none(), "neither is given");
    ready(&mut talk);
    assert_eq!(status(&talk, &kept.web), Status::Unavailable(Why::Missing));
    assert_eq!(status(&talk, &kept.api), Status::Unavailable(Why::Changed));
}

#[cfg(unix)]
#[test]
fn a_folder_that_the_disk_denies_is_held_back_with_that_reason_and_the_others_are_given() {
    use std::os::unix::fs::PermissionsExt;
    if unsafe { libc::geteuid() } == 0 {
        return; // root reads every folder: there is no denied one
    }
    let kept = Kept::new("denied");
    std::fs::set_permissions(kept.place("web"), std::fs::Permissions::from_mode(0o000)).unwrap();
    let mut talk = begun(&kept, &[&kept.web, &kept.api], takes_dirs());
    std::fs::set_permissions(kept.place("web"), std::fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(request_of(&talk, "session/new")["params"]["additionalDirectories"], json!([kept.word("api")]));
    ready(&mut talk);
    assert_eq!(status(&talk, &kept.web), Status::Unavailable(Why::Unreadable));
    assert_eq!(status(&talk, &kept.api), Status::Confirmed);
}

#[test]
fn folders_of_the_same_name_in_different_places_are_two_folders_each_given_by_its_own_place() {
    let kept = Kept::new("same-names");
    let (front, back) = (kept.scene.add("front/app"), kept.scene.add("back/app"));
    let mut talk = begun(&kept, &[&front, &back], takes_dirs());
    assert_eq!(request_of(&talk, "session/new")["params"]["additionalDirectories"], json!([kept.word("front/app"), kept.word("back/app")]));
    ready(&mut talk);
    let told = told_of(&talk).expect("told");
    assert_eq!(told.entries.len(), 2);
    assert_ne!(told.entry(&front.id).unwrap().place, told.entry(&back.id).unwrap().place);
    // The words that a window puts beside them tell them apart.
    let labels = crate::project_folders::labels(&[&front, &back]);
    assert_ne!(labels[0], labels[1], "{labels:?}");
}

#[test]
fn a_list_of_folders_that_cannot_be_read_gives_nothing_and_says_that_rather_than_that_the_folders_were_let_go_of() {
    let kept = Kept::new("no-list");
    let file = kept.scene.file();
    std::fs::write(&file, "{\"version\": 9999, \"projects\": []}").unwrap();
    let mut talk = begun(&kept, &[&kept.web, &kept.api], takes_dirs());
    assert!(request_of(&talk, "session/new")["params"].get("additionalDirectories").is_none());
    ready(&mut talk);
    assert_eq!(status(&talk, &kept.web), Status::Unavailable(Why::NoList));
    assert_eq!(status(&talk, &kept.api), Status::Unavailable(Why::NoList));
}

// ---- what became of them since

#[test]
fn a_folder_that_is_swapped_after_the_session_began_is_told_before_the_next_turn_and_the_turn_still_goes() {
    let kept = Kept::new("swap");
    let mut talk = begun(&kept, &[&kept.web, &kept.api], takes_dirs());
    ready(&mut talk);
    assert_eq!(status(&talk, &kept.web), Status::Confirmed);
    // What stands at the place that was given is another folder now: the agent has the place, so it has what stands there.
    fixtures::replace_by_another(&kept.place("web"));
    say(&mut talk, "first");
    assert_eq!(status(&talk, &kept.web), Status::RestartNeeded(Why::Changed), "it is no word of its own that the folder is gone, it is that the Thread is to be begun again");
    assert_eq!(status(&talk, &kept.api), Status::Confirmed, "the other folder is as it was");
    assert_eq!(prompts_sent(&talk), ["first"], "what was given cannot be taken back: the turn goes, and the window says what the agent can reach");
    // The place that was given led elsewhere for this session: it is not made right by the old folder standing there again.
    ends_turn(&mut talk);
    std::fs::remove_dir_all(kept.place("web")).unwrap();
    std::fs::create_dir_all(kept.place("web")).unwrap();
    say(&mut talk, "second");
    assert_eq!(status(&talk, &kept.web), Status::RestartNeeded(Why::Changed));
}

#[test]
fn a_folder_that_the_project_lets_go_of_is_told_as_one_that_needs_a_restart_and_is_not_taken_back() {
    let kept = Kept::new("let-go");
    let mut talk = begun(&kept, &[&kept.web, &kept.api], takes_dirs());
    ready(&mut talk);
    kept.scene.store().remove(&kept.web.id).unwrap();
    assert!(kept.place("web").is_dir(), "letting a folder go of a Project never deletes it");
    say(&mut talk, "first");
    assert_eq!(status(&talk, &kept.web), Status::RestartNeeded(Why::Removed));
    assert_eq!(status(&talk, &kept.api), Status::Confirmed);
    assert_eq!(talk.sent_methods(), ["initialize", "session/new", "session/prompt"], "the engine does not ask the agent for anything to take it back: the protocol has no such request");
}

#[test]
fn a_folder_that_is_away_for_a_while_is_told_as_unavailable_and_as_given_again_when_it_is_back() {
    let kept = Kept::new("away");
    let mut talk = begun(&kept, &[&kept.web, &kept.api], takes_dirs());
    ready(&mut talk);
    std::fs::rename(kept.place("web"), kept.place("web-away")).unwrap();
    say(&mut talk, "one");
    assert_eq!(status(&talk, &kept.web), Status::Unavailable(Why::Missing));
    ends_turn(&mut talk);
    std::fs::rename(kept.place("web-away"), kept.place("web")).unwrap();
    say(&mut talk, "two");
    assert_eq!(status(&talk, &kept.web), Status::Confirmed, "the same folder is back at the place that was given");
}

#[test]
fn a_list_that_cannot_be_read_meanwhile_changes_nothing_that_was_told() {
    let kept = Kept::new("list-meanwhile");
    let mut talk = begun(&kept, &[&kept.web], takes_dirs());
    ready(&mut talk);
    std::fs::write(kept.scene.file(), "{\"version\": 9999}").unwrap();
    say(&mut talk, "one");
    assert_eq!(status(&talk, &kept.web), Status::Confirmed, "nothing is known, so nothing is said to have changed");
}

// ---- begun again

#[test]
fn an_agent_that_wakes_is_given_what_the_file_and_the_disk_say_then() {
    let kept = Kept::new("wake");
    let mut talk = begun_as(&kept, claude(), &[&kept.web, &kept.api], takes_dirs());
    ready(&mut talk);
    say(&mut talk, "hi");
    ends_turn(&mut talk);
    talk.says(chat::Input::Sleep);
    assert_eq!(talk.sleeps, 1);
    // While it sleeps the Project lets one folder go, and what stands where the other was is another folder.
    kept.scene.store().remove(&kept.web.id).unwrap();
    fixtures::replace_by_another(&kept.place("api"));
    say(&mut talk, "again");
    let load = loads_session(&mut talk, takes_dirs());
    assert!(load["params"].get("additionalDirectories").is_none(), "neither is given again: {load}");
    talk.hears(json!({"jsonrpc": "2.0", "id": load["id"], "result": {}}));
    assert_eq!(status(&talk, &kept.web), Status::Unavailable(Why::Removed));
    assert_eq!(status(&talk, &kept.api), Status::Unavailable(Why::Changed));
}

#[test]
fn restarting_the_agent_gives_it_what_the_project_keeps_now_and_clears_what_needed_a_restart() {
    let kept = Kept::new("restart");
    let mut talk = begun_as(&kept, claude(), &[&kept.web, &kept.api], takes_dirs());
    ready(&mut talk);
    kept.scene.store().remove(&kept.web.id).unwrap();
    say(&mut talk, "first");
    assert_eq!(status(&talk, &kept.web), Status::RestartNeeded(Why::Removed));
    ends_turn(&mut talk);
    talk.says(chat::Input::RestartAgent);
    assert_eq!(talk.wakes, ["s1"]);
    let load = loads_session(&mut talk, takes_dirs());
    assert_eq!(load["params"]["additionalDirectories"], json!([kept.word("api")]), "{load}");
    talk.hears(json!({"jsonrpc": "2.0", "id": load["id"], "result": {}}));
    assert_eq!(status(&talk, &kept.web), Status::Unavailable(Why::Removed), "it is no part of this Thread any more");
    assert_eq!(status(&talk, &kept.api), Status::Confirmed);
}

// ---- the line, and the agent that takes its folders on its own line

#[test]
fn the_line_asks_for_a_folder_by_id_and_never_by_place_and_the_engine_is_given_each_once() {
    let words = |text: &str| -> Vec<String> { text.split_whitespace().map(str::to_string).collect() };
    let (one, two) = (format!("fld-{}", "a".repeat(32)), format!("fld-{}", "0123456789abcdef".repeat(2)));
    let line = format!("--project-folder {one} --project-folder {two} --project-folder {one} -- claude");
    crate::acp::parse_args(&words(&line), false, false, 80).expect("a line that asks for folders by id");
    assert_eq!(crate::acp::options::take_parsed_project_folders(), vec![one.clone(), two.clone()], "a folder that is asked for twice is one");
    assert!(crate::acp::options::take_parsed_project_folders().is_empty(), "and what was taken is not given to another engine");
    let upper = format!("FLD-{}", "a".repeat(32));
    for place in ["/work/web", "web", "fld-12", upper.as_str()] {
        let error = crate::acp::parse_args(&words(&format!("--project-folder {place} -- claude")), false, false, 80).unwrap_err();
        assert!(error.contains(place) && error.contains("--project-folder"), "{error}");
    }
    // The word takes the next word whatever it is, as every option that takes a word does.
    let line = words(&format!("--project-folder {one} -- claude"));
    let walked = crate::acp::options::walk_options(&line);
    assert_eq!(walked.own, [("--project-folder", Some(one.as_str()))]);
    assert!(walked.dashed);
}

#[test]
fn omp_is_started_with_the_folders_that_are_there_on_its_line_and_the_thread_is_told_what_was_given() {
    let kept = Kept::new("omp-line");
    std::fs::remove_dir_all(kept.place("api")).unwrap();
    let options = omp_rpc_options(&kept.scene.project, None);
    let ids = [kept.web.id.clone(), kept.api.id.clone()];
    let line = command_to_start(&options);
    let (started, told) = command_with_project_flags(line.clone(), &options, &ids, &kept.scene.store());
    assert_eq!(started, [line.clone(), vec![format!("--add-dir={}", kept.word("web"))]].concat(), "the folder that is there is on the line, and the one that is gone is not");
    let told = told.expect("what the start gave is told");
    assert_eq!(told.by, By::Flag);
    assert_eq!(told.entry(&kept.web.id).unwrap().status(), Status::Confirmed);
    assert_eq!(told.entry(&kept.api.id).unwrap().status(), Status::Unavailable(Why::Missing));
    // No folder asked for, and an agent that is not omp's own protocol: the line is as it was and nothing is told.
    assert_eq!(command_with_project_flags(line.clone(), &options, &[], &kept.scene.store()), (line.clone(), None));
    let mut acp = omp_rpc_options(&kept.scene.project, None);
    acp.omp_rpc = false;
    acp.command = vec!["omp".into(), "acp".into()];
    assert_eq!(command_with_project_flags(acp.command.clone(), &acp, &ids, &kept.scene.store()), (vec!["omp".to_string(), "acp".to_string()], None));
    // The engine that is made after the start tells it, once omp has begun its session.
    crate::acp::options::remember_parsed_project_folders(ids.to_vec());
    crate::acp::options::remember_flagged_project_folders(Some(told));
    let wired = Wired::start(options, Vec::new());
    let told = told_of(&wired.talk).expect("a Thread of omp is told what its start gave");
    assert_eq!(told.by, By::Flag);
    assert_eq!(told.entry(&kept.web.id).unwrap().status(), Status::Confirmed);
    assert_eq!(told.entry(&kept.api.id).unwrap().status(), Status::Unavailable(Why::Missing));
}
