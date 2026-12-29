//! What a start is given of the folders of its Project: only a Thread that a person starts, in the Project's own folder, on this Computer; and the word of the line.

use super::*;
use crate::project_folders::fixtures::Scene;
use crate::project_folders::store::ID_WORD;

const CHAT: &str = "\"$CURSIO_BIN\" acp --name \"Claude Code\" -- claude";

fn id(n: usize) -> String {
    format!("{ID_WORD}{n:032x}")
}

#[test]
fn a_thread_that_a_person_starts_is_asked_for_every_folder_of_its_project_in_the_order_they_were_added() {
    let scene = Scene::new("thread");
    let (web, api) = (scene.add("shop/web"), scene.add("shop/api"));
    let seen = scene.store().read();
    assert_eq!(ids_for(&seen, "", &scene.project, Start::Thread), [web.id, api.id]);
}

#[test]
fn a_project_that_keeps_no_folder_asks_for_none_and_its_line_is_as_it_was() {
    let scene = Scene::new("none");
    let seen = scene.store().read();
    let ids = ids_for(&seen, "", &scene.project, Start::Thread);
    assert!(ids.is_empty());
    assert_eq!(with_ids(CHAT, &ids), CHAT);
}

#[test]
fn a_worktree_an_automation_an_assistant_and_a_helper_are_given_none_however_many_the_project_keeps() {
    let scene = Scene::new("kinds");
    scene.add("shop/web");
    scene.add("shop/api");
    let seen = scene.store().read();
    assert_eq!(ids_for(&seen, "", &scene.project, Start::Thread).len(), 2);
    for start in [Start::Worktree, Start::Automation, Start::Assistant, Start::Helper] {
        assert!(!start.gets_folders(), "{start:?}");
        assert!(ids_for(&seen, "", &scene.project, start).is_empty(), "{start:?}: a folder that the Project gains is no one else's grant");
    }
}

#[test]
fn a_computer_other_than_this_one_is_asked_for_none() {
    let scene = Scene::new("computer");
    scene.add("shop/web");
    let seen = scene.store().read();
    assert!(ids_for(&seen, "studio", &scene.project, Start::Thread).is_empty());
}

#[test]
fn the_ids_go_on_the_line_among_cursios_own_words_and_are_read_back() {
    let ids = [id(1), id(2)];
    let line = with_ids(CHAT, &ids);
    assert_eq!(line, format!("\"$CURSIO_BIN\" acp --name \"Claude Code\" --project-folder {} --project-folder {} -- claude", id(1), id(2)));
    assert_eq!(ids_in_line(&line), ids);
    assert_eq!(with_ids(&line, &ids), line, "an id that the line names already is not named twice");
}

#[test]
fn only_a_chat_of_cursios_is_given_a_word_and_a_word_of_the_agent_is_not_ours() {
    assert_eq!(with_ids("claude --resume", &[id(1)]), "claude --resume", "a plain program is no chat of Cursio's");
    assert!(ids_in_line("claude --project-folder fld-00000000000000000000000000000001").is_empty());
    let own = format!("\"$CURSIO_BIN\" acp -- claude --project-folder {}", id(3));
    assert!(ids_in_line(&own).is_empty(), "what stands after the `--` is the agent's own");
}

#[test]
fn a_word_that_is_not_the_shape_of_an_id_is_never_put_on_a_line_or_read_from_one() {
    let line = with_ids(CHAT, &["../etc".to_string(), "fld-xyz".to_string(), String::new(), id(4)]);
    assert_eq!(ids_in_line(&line), [id(4)]);
    assert!(!line.contains("etc") && !line.contains("xyz"));
    let typed = format!("\"$CURSIO_BIN\" acp --project-folder nonsense --project-folder={} -- claude", id(5));
    assert_eq!(ids_in_line(&typed), [id(5)], "the equals form counts");
}

#[test]
fn the_ids_are_taken_off_a_line_and_the_rest_of_it_is_left_as_it_was() {
    let line = with_ids(CHAT, &[id(1), id(2)]);
    assert_eq!(without_ids(&line), CHAT);
    assert_eq!(without_ids(CHAT), CHAT);
    assert_eq!(without_ids("claude --project-folder x"), "claude --project-folder x", "a line that is no chat of Cursio's is not touched");
    let own = format!("\"$CURSIO_BIN\" acp --name \"Claude Code\" --project-folder {} -- claude --project-folder {}", id(1), id(2));
    assert_eq!(without_ids(&own), format!("\"$CURSIO_BIN\" acp --name \"Claude Code\" -- claude --project-folder {}", id(2)), "the agent's own words after the `--` are the agent's");
}

#[test]
fn a_thread_that_goes_on_keeps_only_the_folders_it_had_that_belong_to_the_project_it_goes_on_in_and_are_still_kept() {
    let scene = Scene::new("kept");
    let (web, api) = (scene.add("shop/web"), scene.add("shop/api"));
    let second = scene.top.join("other").join("lib");
    std::fs::create_dir_all(second.join(".git")).unwrap();
    scene.store().add("", &second, &scene.folder("other/docs"), None).unwrap();
    let had = [web.id.clone(), api.id.clone()];
    let seen = scene.store().read();
    // Whatever the line named before is not trusted: an id that the old Thread never had is not carried.
    let strange = with_ids(CHAT, &[id(7)]);
    assert_eq!(ids_in_line(&kept(&seen, &had, &strange, Some(&scene.project.join("src")))), had, "in the Project, in the order that the Thread had them");
    assert!(ids_in_line(&kept(&seen, &had, CHAT, Some(&second))).is_empty(), "another Project is not the Project that the folders belong to");
    let worktree = scene.top.join("shop").join("app-worktrees").join("task");
    assert!(ids_in_line(&kept(&seen, &had, CHAT, Some(&worktree))).is_empty(), "a Worktree is not given the folders of the Project");
    assert!(ids_in_line(&kept(&seen, &had, CHAT, None)).is_empty());
    scene.store().remove(&api.id).unwrap();
    let after = scene.store().read();
    assert_eq!(ids_in_line(&kept(&after, &had, CHAT, Some(&scene.project))), [web.id], "a folder that the Project let go of is not carried on");
    assert!(ids_in_line(&kept(&after, &[], &with_ids(CHAT, &[id(1)]), Some(&scene.project))).is_empty(), "a Thread that had none is given none");
}
