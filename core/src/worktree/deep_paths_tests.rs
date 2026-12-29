//! A folder of a task that is deep (b2467): its real path is more than 259 letters long, so the system says it with the `\\?\` in front (`os_fs::canonical`), and the folder of the
//! task, which is short, has none. `Path::starts_with` took the one for a place that is not below the other: a file of the project that lies deep (in a package of a monorepo) was refused for a
//! link that was no link, and the copies that the task keeps were not taken out of such a folder before git was asked to take the task away.
//!
//! A link that leads to a folder that deep cannot be tried here: Windows says "the name of this file cannot be resolved" (error 1921) for a file below a junction to a path of more than 259
//! letters, so the arm of `ensure_parent_inside` that follows a link is the same test as the last check and has no case of its own.

use super::*;
use crate::testkit::odd::Odd;

#[test]
fn a_folder_deep_in_the_task_is_inside_it_though_the_system_spells_its_real_path_in_the_long_way() {
    let odd = Odd::new("worktree-deep");
    let (task, elsewhere) = (odd.path().join("task"), odd.path().join("elsewhere"));
    fs::create_dir_all(&task).unwrap();
    let task = crate::os_fs::canonical(&task).unwrap();
    let (deep, far) = (odd.deep_in(&task, 300), odd.deep_in(&elsewhere, 300));
    let real = crate::os_fs::canonical(&deep).unwrap();
    assert!(real.to_string_lossy().starts_with(r"\\?\"), "the path is long enough to be spelled in the long way: {}", real.display());
    assert!(really_inside(&deep, &task), "{} is in {}", deep.display(), task.display());
    assert!(really_inside(&task, &task));
    assert!(!really_inside(&far, &task), "a deep folder beside the task is not in it");
    assert!(!really_inside(&task, &deep), "the task is not in a folder of its own");
    assert!(!really_inside(&task.join("not-there"), &task), "a folder that is not there is in no place");
}

#[test]
fn a_file_deep_in_the_project_is_carried_to_the_same_place_in_the_task_and_a_link_that_leaves_the_task_is_still_refused() {
    let odd = Odd::new("worktree-deep-carry");
    let (top, new) = (odd.path().join("top"), odd.path().join("new"));
    let deep = odd.deep_in(&top, 290);
    odd.file(&deep, ".env", "KEY=1\n");
    fs::create_dir_all(&new).unwrap();
    let relative = deep.strip_prefix(&top).unwrap().join(".env").to_string_lossy().replace('\\', "/");
    let carried = carry_env(&top, &new, std::slice::from_ref(&relative));
    assert_eq!(carried.copied, [relative.as_str()], "{carried:?}");
    let there = new.join(&relative);
    assert!(there.as_os_str().len() > 259, "the place in the task is a path that is more than 259 letters long: {}", there.display());
    assert_eq!(fs::read_to_string(&there).unwrap(), "KEY=1\n");
    // A link in the task that leads out of it is no way to put a file outside, whatever the length of the path.
    let Some((link, outside)) = odd.link_to_outside(&new) else { return };
    fs::create_dir_all(top.join("to-outside")).unwrap();
    odd.file(&top.join("to-outside"), "kept.txt", "KEY=2\n");
    let carried = carry_env(&top, &new, &["to-outside/kept.txt".to_string()]);
    assert!(carried.copied.is_empty(), "{carried:?}");
    assert!(link.exists() && !outside.join("kept.txt").exists(), "nothing was written outside the task");
}
