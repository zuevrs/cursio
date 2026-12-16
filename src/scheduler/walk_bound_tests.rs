//! The look at the files that an Automation waits on is made at every poll on the thread that starts the runs, so it is bound: it goes no deeper than its glob can name a file, and through no more entries than
//! `MOST_WALKED`, in the order of the names, so that the part that it looks at is the same part each time.

use super::*;

#[test]
fn a_glob_goes_as_deep_as_the_names_it_has_after_its_folder_and_a_double_star_goes_as_deep_as_a_look_does() {
    assert_eq!(glob_depth("/work/proj/*.md"), 1);
    assert_eq!(glob_depth("*.md"), 1);
    assert_eq!(glob_depth("/work/proj/notes.md"), 1, "a file of a name is one level down");
    assert_eq!(glob_depth("/work/proj/docs/*/*.md"), 2);
    assert_eq!(glob_depth("/work/proj/*/*/*.md"), 3);
    assert_eq!(glob_depth("/work/proj/src/**/*.rs"), MOST_DEEP);
    assert_eq!(glob_depth("**/*.rs"), MOST_DEEP);
}

#[test]
fn a_look_that_is_cut_at_its_most_is_the_same_part_of_the_folder_each_time() {
    let dir = crate::testkit::scratch::fresh("snapshot-bound");
    for number in 0..30 {
        std::fs::write(dir.join(format!("f{number:02}.txt")), "x").unwrap();
    }
    let glob = format!("{}/*.txt", dir.to_string_lossy().replace('\\', "/"));
    let whole = snapshot_within(&glob, MOST_WALKED);
    assert_eq!(whole.len(), 30, "a look that is not cut finds every file: {whole:?}");
    // The folder itself is the first entry that is gone through, so ten entries are nine files: the first nine by their names.
    let part = snapshot_within(&glob, 10);
    let first_nine: Vec<&String> = whole.keys().take(9).collect();
    assert_eq!(part.keys().collect::<Vec<_>>(), first_nine, "the part is the first of the names");
    assert_eq!(snapshot_within(&glob, 10), part, "and the same each time, so that it is no change");
}
