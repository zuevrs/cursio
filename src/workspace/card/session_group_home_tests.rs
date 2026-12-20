//! The head of a group of the Sessions list that is named by a folder that was made for one assistant alone: the name the assistant has now (`folder_of_named`), and not the last part of the folder, which is the
//! name it had when the folder was made. What a group is kept under (its id) is the folder as it was, so a fold and an order stay with it, and two folders that end alike are not told apart by their ids when
//! their assistants are called differently.

use super::*;
use std::time::Duration;

fn now() -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000)
}

/// The folder that was made for the assistant whose id is the digit `id` repeated, when it was called `leaf`.
fn home(id: char, leaf: &str) -> String {
    format!("/data/assistant-homes/asst-{}/{leaf}", id.to_string().repeat(32))
}

/// A session of an agent in the folder `root` of an assistant that is called `name` now (none: it is gone); the lower `at` is the newer.
fn row_of(at: usize, root: &str, name: Option<&str>) -> Row {
    let place = folder_of_named(Path::new(root), name.map(str::to_string));
    Row { at, updated: Some(now() - Duration::from_secs(10 * (at as u64 + 1))), agent: "Codex".to_string(), phase: Phase::Earlier, place, mine: None }
}

#[test]
fn the_group_of_a_folder_of_an_assistant_is_called_by_its_name_now_and_the_folder_is_as_it_was() {
    let dir = home('a', "Mira");
    let before = folder_of(Path::new(&dir));
    assert_eq!(before.folder_name, "Mira", "the last part of the path, as the group was called before");
    let named = folder_of_named(Path::new(&dir), Some("Robin".to_string()));
    assert_eq!(named, Where { folder_name: "Robin".to_string(), ..before.clone() }, "only the name is the assistant's: the folder is what the sessions are found by");
    assert_eq!(folder_of_named(Path::new(&dir), None), before, "an assistant that is gone has no name to say: the group is called as the disk says");
}

#[test]
fn two_folders_that_end_alike_have_heads_of_the_names_of_their_assistants_and_each_keeps_the_id_of_its_folder() {
    let (first, second) = (home('a', "Mira"), home('b', "Mira"));
    let rows = [row_of(0, &first, Some("Ada")), row_of(1, &second, Some("Mira"))];
    let view = View { by: GroupBy::Folder, ..View::default() };
    let mut made = layout(&Input { pinned: &[], rest: &rows, most: 12, view: &view, now: now(), offset: 0, mine: &[], narrowed: false });
    told_apart(GroupBy::Folder, &mut made.sections, None);
    let heads: Vec<(String, String)> = made.sections.iter().map(|section| (section.id.clone(), section.label.clone())).collect();
    assert_eq!(
        heads,
        [(format!("folder:{first}"), "Ada".to_string()), (format!("folder:{second}"), "Mira".to_string())],
        "the first assistant was called Mira when its folder was made, and is called Ada now: the heads are not the same words, so none says where its folder is"
    );
}
