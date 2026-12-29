//! The folder of a project whose path is long. Claude Code names the folder that keeps a project's sessions after its path, each character that is not a
//! letter or a digit a dash, and a name that is longer than 200 letters is cut there and has a dash and a hash of the whole path put after it. The hash
//! is Claude Code's own and no length of it is assumed here: a folder is the project's when its name begins with the first 200 letters, goes on with a
//! dash and has something after it.

use super::project_bound_tests::{folder, write};
use super::*;
use crate::testkit::in_json;

/// A path of a project in `dir` that is `letters` letters long when it is spelled as the folder of its sessions is.
fn project_of(dir: &Path, letters: usize) -> PathBuf {
    let base = dir.join("p");
    let pad = letters.checked_sub(claude_folder(&base).len() + 1).filter(|pad| *pad > 0).expect("the folder of the test is shorter than the path wanted");
    base.join("a".repeat(pad))
}

/// A session that says it was begun in `cwd`, in the folder of `projects` that is called `name`.
fn put(home: &Path, name: &str, id: &str, cwd: &Path) {
    let line = format!(r#"{{"type":"user","cwd":"{}","message":{{"role":"user","content":"asked in {id}"}}}}"#, in_json(cwd));
    write(&home.join("projects").join(name).join(format!("{id}.jsonl")), &[line], 100, SystemTime::now());
}

/// The ids of the sessions that are listed for the project at `root`, in order.
fn ids_of(root: &Path, home: &Path) -> Vec<String> {
    let mut ids: Vec<String> = claude_sessions(&[root.to_path_buf()], home, true, Reach::ALL).into_iter().map(|past| past.id).collect();
    ids.sort();
    ids
}

#[test]
fn a_project_whose_path_is_over_200_letters_has_its_sessions_in_the_folder_of_its_first_200_and_a_hash() {
    let dir = folder("claude-long");
    let home = dir.join("claude");
    let root = project_of(&dir, 260);
    let name = claude_folder(&root);
    assert_eq!(name.len(), 260);
    // Two folders of the project, with a hash each (of two lengths: none is assumed): the project's own and one of a folder in it.
    put(&home, &format!("{}-lq3x0f", &name[..200]), "aaaa-1111", &root);
    put(&home, &format!("{}-9a8b7c6d5e4f", &name[..200]), "bbbb-2222", &root.join("sub"));
    // A project beside it that begins with the same 200 letters is another project's: what its session says it was begun in tells.
    let beside = root.with_file_name(format!("{}b", root.file_name().unwrap().to_string_lossy()));
    put(&home, &format!("{}-kk1", &name[..200]), "cccc-3333", &beside);
    // A folder that does not begin with them, or has nothing after the dash, is not the project's, though its session says it was begun there.
    put(&home, &format!("{}-lq3x0f", "x".repeat(200)), "dddd-4444", &root);
    put(&home, &name[..200], "eeee-5555", &root);
    put(&home, &format!("{}-", &name[..200]), "ffff-6666", &root);
    assert_eq!(ids_of(&root, &home), ["aaaa-1111", "bbbb-2222"]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_path_that_is_not_over_200_letters_has_its_folder_by_its_whole_name_and_by_no_cut_of_it() {
    let dir = folder("claude-short");
    let home = dir.join("claude");
    // 120 letters: the folder is its name, and a folder in it is the name and a dash and more; one that only begins with the first 100 letters of
    // the name is not the project's, though its session says it was begun there.
    let short = project_of(&dir, 120);
    let name = claude_folder(&short);
    put(&home, &name, "aaaa-1111", &short);
    put(&home, &format!("{name}-sub"), "bbbb-2222", &short.join("sub"));
    put(&home, &format!("{}-lq3x0f", &name[..100]), "cccc-3333", &short);
    assert_eq!(ids_of(&short, &home), ["aaaa-1111", "bbbb-2222"]);
    // 200 letters is not over: the folder is the whole name with no hash. 201 is over: the first 200, a dash and a hash.
    let exact = project_of(&dir.join("e"), 200);
    put(&home, &claude_folder(&exact), "dddd-4444", &exact);
    assert_eq!(ids_of(&exact, &home), ["dddd-4444"]);
    let over = project_of(&dir.join("o"), 201);
    put(&home, &format!("{}-z", &claude_folder(&over)[..200]), "eeee-5555", &over);
    assert_eq!(ids_of(&over, &home), ["eeee-5555"]);
    let _ = std::fs::remove_dir_all(&dir);
}
