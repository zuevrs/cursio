//! The views that a person keeps, changed by two Board windows at once (`view_sets::change_file`): each window read the file when its Board opened, and a change is made in the file as it is when the
//! change comes, so that what another window kept stays, what it let go of stays gone, a name that two windows keep is one view, and a file that cannot be read is never written over. Nothing here
//! is a window; the files are the test's own, in a folder that is gone when the test ends.

use super::*;

/// The file of a test: in a folder of its own, which is made and empty (`scratch::fresh` makes it).
fn file(name: &str) -> PathBuf {
    crate::testkit::scratch::fresh(&format!("board-views-merge-{name}")).join("board_views.json")
}

fn projects(list: &[&str]) -> View {
    View { projects: list.iter().map(|value| value.to_string()).collect(), ..View::default() }
}

fn keep(name: &str, list: &[&str]) -> Change {
    Change::Keep { name: name.to_string(), view: projects(list) }
}

fn rename(from: &str, to: &str) -> Change {
    Change::Rename { from: from.to_string(), to: to.to_string() }
}

fn delete(name: &str) -> Change {
    Change::Delete { name: name.to_string() }
}

fn names(views: &Views) -> Vec<&str> {
    views.sets.iter().map(|set| set.name.as_str()).collect()
}

/// The file has the views `named`, each of the folder `/w/NAME`, as an earlier run of the Board left them.
fn kept(path: &Path, named: &[&str]) {
    let mut views = Views::default();
    for name in named {
        views.save(name, &projects(&[format!("/w/{name}").as_str()]));
    }
    assert!(views.save_to(path), "the file is written, with the folder made");
}

/// The names of the files that are in the folder of `path`, sorted.
fn beside(path: &Path) -> Vec<String> {
    let mut found: Vec<String> = std::fs::read_dir(path.parent().unwrap()).unwrap().map(|entry| entry.unwrap().file_name().to_string_lossy().to_string()).collect();
    found.sort();
    found
}

#[test]
fn two_windows_that_read_the_file_before_either_changed_it_keep_what_each_kept() {
    let path = file("two");
    kept(&path, &["Shared"]);
    let (mut first, mut second) = (Views::load(&path), Views::load(&path));
    assert_eq!(first.change(Some(&path), &keep("Docs", &["/w/docs"])), Done::Made(Some(1)));
    assert_eq!(second.change(Some(&path), &keep("App", &["/w/app"])), Done::Made(Some(2)), "the second window did not know the view of the first, and puts its own after it");
    let on_disk = Views::load(&path);
    assert_eq!(names(&on_disk), ["Shared", "Docs", "App"], "each window kept a view of another project, and the file has all three");
    assert_eq!((on_disk.sets[1].projects.clone(), on_disk.sets[2].projects.clone()), (vec!["/w/docs".to_string()], vec!["/w/app".to_string()]));
    assert_eq!(second, on_disk, "the window that changed last lists what the file has");
    assert_eq!(names(&first), ["Shared", "Docs"], "the first lists what it knew until its next change");
    first.change(Some(&path), &keep("More", &["/w/more"]));
    assert_eq!(names(&first), ["Shared", "Docs", "App", "More"], "and then what the file has");
    assert_eq!(first, Views::load(&path));
}

#[test]
fn a_view_that_one_window_let_go_of_is_not_brought_back_by_another_that_still_lists_it() {
    let path = file("deleted");
    kept(&path, &["Old", "Stays"]);
    let (mut first, mut second) = (Views::load(&path), Views::load(&path));
    assert_eq!(first.change(Some(&path), &delete("Old")), Done::Made(None));
    assert_eq!(names(&Views::load(&path)), ["Stays"]);
    // The second window still lists `Old`. Keeping a new view is a write of the file by this window, and it must not be one of the list that it had.
    assert_eq!(second.change(Some(&path), &keep("New", &["/w/new"])), Done::Made(Some(1)));
    assert_eq!(names(&Views::load(&path)), ["Stays", "New"], "`Old` stays gone");
    assert_eq!(names(&second), ["Stays", "New"], "and the window that listed it lists what the file has");
}

#[test]
fn a_change_to_a_view_that_is_gone_changes_nothing_and_no_other_view() {
    let path = file("gone");
    kept(&path, &["Old", "Middle", "Last"]);
    let (mut first, mut second) = (Views::load(&path), Views::load(&path));
    first.change(Some(&path), &delete("Old"));
    let after_first = std::fs::read(&path).unwrap();
    // The second window lists `Old` first, where the file has `Middle` now: a change by place would have changed `Middle`.
    assert_eq!(second.change(Some(&path), &rename("Old", "Older")), Done::Gone);
    assert_eq!(second.change(Some(&path), &delete("Old")), Done::Gone);
    assert_eq!(std::fs::read(&path).unwrap(), after_first, "a change that came to nothing wrote nothing");
    assert_eq!(names(&second), ["Middle", "Last"], "and the window lists what the file has");
    // A view that is there is found by its name wherever it lies now.
    assert_eq!(first.change(Some(&path), &rename("Last", "Final")), Done::Made(Some(1)));
    assert_eq!(names(&Views::load(&path)), ["Middle", "Final"]);
}

#[test]
fn a_rename_in_one_window_and_a_new_view_in_another_are_both_kept() {
    let path = file("rename");
    kept(&path, &["Docs", "App"]);
    let (mut first, mut second) = (Views::load(&path), Views::load(&path));
    assert_eq!(first.change(Some(&path), &rename("Docs", "Manuals")), Done::Made(Some(0)));
    assert_eq!(second.change(Some(&path), &keep("Site", &["/w/site"])), Done::Made(Some(2)));
    let on_disk = Views::load(&path);
    assert_eq!(names(&on_disk), ["Manuals", "App", "Site"], "the new name stands and the new view is after the views of the file");
    assert_eq!(on_disk.sets[0].projects, ["/w/Docs"], "a rename keeps the choices");
    // The second window listed `Docs`, which the first has called `Manuals`: a rename of `Docs` finds no such view, and does not rename that one.
    assert_eq!(second.change(Some(&path), &rename("Docs", "Handbook")), Done::Gone);
    assert_eq!(Views::load(&path), on_disk);
}

#[test]
fn a_name_that_two_windows_keep_is_one_view_with_the_choices_kept_last_and_a_name_that_is_taken_is_not_given() {
    let path = file("same");
    let (mut first, mut second) = (Views::load(&path), Views::load(&path));
    first.change(Some(&path), &keep("Review", &["/w/a"]));
    assert_eq!(second.change(Some(&path), &keep("review", &["/w/b"])), Done::Made(Some(0)), "the list does not tell Review from review");
    let on_disk = Views::load(&path);
    assert_eq!(names(&on_disk), ["Review"], "it keeps the name that it was first given, and is one view");
    assert_eq!(on_disk.sets[0].projects, ["/w/b"], "with the choices that were kept last");
    first.change(Some(&path), &keep("Other", &["/w/c"]));
    assert_eq!(second.change(Some(&path), &rename("Review", "OTHER")), Done::Refused, "the view that another window kept has that name");
    assert_eq!(names(&Views::load(&path)), ["Review", "Other"]);
    assert_eq!(second.change(Some(&path), &rename("Review", "REVIEW")), Done::Made(Some(0)), "a view may change the letters of its own name");
    assert_eq!(names(&Views::load(&path)), ["REVIEW", "Other"]);
}

#[test]
fn a_new_name_is_not_kept_when_other_windows_have_filled_the_list_and_a_name_that_is_kept_is_still_changed() {
    let path = file("full");
    let (mut small, mut busy) = (Views::load(&path), Views::load(&path));
    for n in 0..MOST {
        assert!(matches!(busy.change(Some(&path), &keep(&format!("View {n}"), &["/w/a"])), Done::Made(_)));
    }
    assert!(small.sets.is_empty(), "this window knows of none of them");
    assert_eq!(small.change(Some(&path), &keep("One too many", &["/w/b"])), Done::Full);
    assert_eq!(Views::load(&path).sets.len(), MOST);
    assert_eq!(small.sets.len(), MOST, "the window lists what the file has");
    assert_eq!(small.change(Some(&path), &keep("view 3", &["/w/b"])), Done::Made(Some(3)));
    assert_eq!(Views::load(&path).sets[3].projects, ["/w/b"]);
    assert_eq!(small.change(Some(&path), &keep("   ", &["/w/b"])), Done::Full, "a list that is full is told first, as the window told it before there was a file");
}

#[test]
fn a_window_that_keeps_nothing_changes_its_own_list_alone() {
    let mut window = Views::default();
    assert_eq!(window.change(None, &keep("Day", &["/w/a"])), Done::Made(Some(0)));
    assert_eq!(window.change(None, &rename("day", "Night")), Done::Made(Some(0)));
    assert_eq!(names(&window), ["Night"]);
    assert_eq!(window.change(None, &delete("Night")), Done::Made(None));
    assert_eq!(window.change(None, &delete("Night")), Done::Gone);
    assert!(window.sets.is_empty());
    assert_eq!(window.change(None, &keep("   ", &["/w/a"])), Done::Refused, "a name with nothing in it");
    assert_eq!(window.change(None, &Change::Keep { name: "Empty".into(), view: View::default() }), Done::Refused, "a view that chooses nothing is the Board as it is");
}

#[test]
fn windows_that_change_the_file_at_the_same_moment_keep_what_each_kept_and_leave_nothing_beside() {
    const WINDOWS: usize = 8;
    let path = file("threads");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let start = std::sync::Barrier::new(WINDOWS);
    let results: Vec<_> = std::thread::scope(|scope| {
        let (path, start) = (&path, &start);
        let windows: Vec<_> = (0..WINDOWS)
            .map(|n| {
                scope.spawn(move || {
                    start.wait();
                    change_file(path, &keep(&format!("Window {n}"), &[format!("/w/p{n}").as_str()]))
                })
            })
            .collect();
        windows.into_iter().map(|window| window.join().unwrap()).collect::<Vec<_>>()
    });
    assert!(results.iter().all(|result| matches!(result, Ok((_, Done::Made(_))))), "every window got its turn: {results:?}");
    let on_disk = Views::load(&path);
    let mut listed: Vec<&str> = names(&on_disk);
    listed.sort();
    let mut wanted: Vec<String> = (0..WINDOWS).map(|n| format!("Window {n}")).collect();
    wanted.sort();
    assert_eq!(listed, wanted, "no window's view was written over by another");
    for set in &on_disk.sets {
        let n = set.name.trim_start_matches("Window ");
        assert_eq!(set.projects, [format!("/w/p{n}")], "each view has the choices of the window that kept it");
    }
    assert_eq!(beside(&path), ["board_views.json", "board_views.json.lock"], "no piece of a write is left beside the file");
}

#[cfg(unix)]
#[test]
fn a_file_that_is_read_while_windows_change_it_is_always_a_whole_file() {
    const WINDOWS: usize = 4;
    let path = file("whole");
    kept(&path, &["Shared"]);
    let (done, start) = (std::sync::atomic::AtomicBool::new(false), std::sync::Barrier::new(WINDOWS));
    let reads = std::thread::scope(|scope| {
        let (path, done, start) = (&path, &done, &start);
        // A reader that never takes the turn, as the Board does when it opens: whatever it finds is the whole of a file.
        let reader = scope.spawn(move || {
            let mut reads = 0usize;
            while !done.load(std::sync::atomic::Ordering::Acquire) {
                if let Ok(bytes) = std::fs::read(path) {
                    assert!(serde_json::from_slice::<Views>(&bytes).is_ok(), "a torn file was read: {:?}", String::from_utf8_lossy(&bytes));
                    reads += 1;
                }
                std::thread::sleep(Duration::from_micros(200));
            }
            reads
        });
        let windows: Vec<_> = (0..WINDOWS)
            .map(|n| {
                scope.spawn(move || {
                    start.wait();
                    for round in 0..3 {
                        let result = change_file(path, &keep(&format!("Window {n}"), &[format!("/w/round{round}").as_str()]));
                        assert!(matches!(result, Ok((_, Done::Made(_)))), "{result:?}");
                    }
                })
            })
            .collect();
        for window in windows {
            window.join().unwrap();
        }
        done.store(true, std::sync::atomic::Ordering::Release);
        reader.join().unwrap()
    });
    assert!(reads > 0, "the reader found the file");
    assert_eq!(Views::load(&path).sets.len(), 1 + WINDOWS);
    assert_eq!(beside(&path), ["board_views.json", "board_views.json.lock"]);
}

#[test]
fn a_file_that_is_not_views_is_kept_beside_before_a_change_is_written_over_it() {
    let path = file("damaged");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let garbled = b"{\"sets\": [ {\"name\": ".to_vec();
    std::fs::write(&path, &garbled).unwrap();
    let mut window = Views::load(&path);
    assert_eq!(window.change(Some(&path), &keep("Fresh", &["/w/a"])), Done::Made(Some(0)));
    assert_eq!(std::fs::read(path.with_extension("json.bad")).unwrap(), garbled, "what was there is kept beside, whole");
    assert_eq!(names(&Views::load(&path)), ["Fresh"]);
    // A change that is made later has views to be made in, and the copy is not taken for them.
    assert_eq!(window.change(Some(&path), &keep("Next", &["/w/b"])), Done::Made(Some(1)));
    assert_eq!(std::fs::read(path.with_extension("json.bad")).unwrap(), garbled);
}

#[test]
fn a_file_that_has_nothing_in_it_is_no_views_and_needs_no_copy() {
    let path = file("blank");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, b" \n").unwrap();
    assert!(matches!(change_file(&path, &keep("Fresh", &["/w/a"])), Ok((_, Done::Made(Some(0))))));
    assert!(!path.with_extension("json.bad").exists(), "there was nothing to keep");
    assert_eq!(names(&Views::load(&path)), ["Fresh"]);
}

#[test]
fn a_file_past_the_room_that_views_need_is_kept_beside_before_a_change_is_written_over_it() {
    let path = file("huge");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let big = serde_json::to_vec(&serde_json::json!({ "sets": [{ "name": "Big", "projects": vec!["/w/a"; 40_000] }] })).unwrap();
    assert!(big.len() as u64 > MOST_BYTES);
    std::fs::write(&path, &big).unwrap();
    assert!(matches!(change_file(&path, &keep("Fresh", &["/w/a"])), Ok((_, Done::Made(Some(0))))));
    assert_eq!(std::fs::read(path.with_extension("json.bad")).unwrap(), big, "the file that was too big to read is kept beside, whole");
    assert_eq!(names(&Views::load(&path)), ["Fresh"]);
}

#[test]
fn a_file_that_is_not_views_and_cannot_be_kept_beside_is_left_as_it_is() {
    let path = file("unkept");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, b"[1, 2").unwrap();
    // A folder stands where the copy would be put.
    std::fs::create_dir_all(path.with_extension("json.bad")).unwrap();
    assert_eq!(change_file(&path, &keep("Fresh", &["/w/a"])), Err(NotKept::Unreadable));
    assert_eq!(std::fs::read(&path).unwrap(), b"[1, 2", "what could not be kept is not written over");
    // The window goes on with its own list, and the file is as it was.
    let mut window = Views::default();
    assert_eq!(window.change(Some(&path), &keep("Fresh", &["/w/a"])), Done::Made(Some(0)));
    assert_eq!(names(&window), ["Fresh"]);
    assert_eq!(std::fs::read(&path).unwrap(), b"[1, 2");
}

#[test]
fn a_file_that_cannot_be_read_is_not_written_over_and_the_window_keeps_the_change_in_its_own_list() {
    let path = file("unreadable");
    // A folder stands where the file should be: it is there, and it cannot be read as views.
    std::fs::create_dir_all(&path).unwrap();
    assert_eq!(change_file(&path, &keep("Fresh", &["/w/a"])), Err(NotKept::Unreadable));
    assert!(path.is_dir(), "it is as it was");
    let mut window = Views::default();
    assert_eq!(window.change(Some(&path), &keep("Fresh", &["/w/a"])), Done::Made(Some(0)));
    assert_eq!(names(&window), ["Fresh"], "the window shows what it was asked to keep");
    assert!(path.is_dir());
}

#[test]
fn a_change_that_cannot_get_the_turn_is_not_made_and_the_file_is_as_it_was() {
    let path = file("busy");
    kept(&path, &["Shared"]);
    let before = std::fs::read(&path).unwrap();
    // Another window holds the turn: the lock file, locked.
    let lock = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(path.with_file_name("board_views.json.lock")).unwrap();
    assert_eq!(os_socket::try_lock(&lock), Lock::Taken);
    let started = Instant::now();
    assert_eq!(change_file(&path, &keep("Late", &["/w/a"])), Err(NotKept::Busy));
    assert!(started.elapsed() >= TURN_WAIT, "it waited for the turn for as long as it waits");
    assert_eq!(std::fs::read(&path).unwrap(), before, "and the file is as it was");
    os_socket::unlock(&lock);
    let (views, done) = change_file(&path, &keep("Later", &["/w/b"])).expect("the turn is free once its holder lets go");
    assert_eq!((names(&views), done), (vec!["Shared", "Later"], Done::Made(Some(1))));
}

#[test]
fn the_first_change_makes_the_folder_and_the_file() {
    // The folder of the file is one that is not made yet, inside the folder of the test's own.
    let path = file("first").with_file_name("not-made-yet").join("board_views.json");
    assert!(!path.parent().unwrap().exists());
    let (views, done) = change_file(&path, &keep("First", &["/w/a"])).expect("a folder that is not there is made");
    assert_eq!((names(&views), done), (vec!["First"], Done::Made(Some(0))));
    assert_eq!(Views::load(&path), views);
}
