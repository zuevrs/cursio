//! Which sessions the default lists are made of (`scope`): which are in scope for a set of folders and a set of begun ids (a table), what the list of that scope reads, and how the rest of an
//! agent comes, a page at a time. The trees are stand-ins made in a folder of the test; no agent is started.

use super::begun::Kept;
use super::project_bound_tests::{claude_file, folder, homes_in, omp_file};
use super::scope::*;
use super::*;

fn past(product: Product, id: &str, cwd: &str) -> Past {
    Past { product, id: id.into(), title: format!("asked {id}"), cwd: PathBuf::from(cwd), at: UNIX_EPOCH + Duration::from_secs(1_000), file: None, archived: false, named: false }
}

fn kept(agent: &str, id: &str, cwd: Option<&str>, at: u64) -> Kept {
    Kept { agent: agent.into(), id: id.into(), cwd: cwd.map(str::to_string), at }
}

fn ids(rows: &[Past]) -> Vec<String> {
    rows.iter().map(|past| past.id.clone()).collect()
}

#[test]
fn a_session_is_in_scope_when_its_folder_is_a_projects_or_in_one_or_it_was_begun_here() {
    let wanted = Wanted::of(vec![PathBuf::from("/work/app"), PathBuf::from("/work/lib")], &[kept("claude", "begun-1", Some("/tmp/scratch"), 5)]);
    let table: [(Product, &str, &str, bool, &str); 10] = [
        (Product::Claude, "a", "/work/app", true, "the Project's own folder"),
        (Product::Claude, "b", "/work/app/src/deep", true, "a folder in it"),
        (Product::Codex, "c", "/work/lib", true, "another Project, and another agent"),
        (Product::Claude, "d", "/work/app2", false, "a folder whose name only begins like the Project's is not in it"),
        (Product::Claude, "e", "/work", false, "the folder above a Project is not in it"),
        (Product::Claude, "f", "/work/app/../other", false, "a folder that climbs out of the Project by its words is not in it"),
        (Product::Claude, "g", "/elsewhere/x", false, "a folder that is no Project's"),
        (Product::Claude, "begun-1", "/tmp/scratch", true, "begun here, in a folder that is no Project's"),
        (Product::Claude, "begun-1", "/anywhere/else", true, "begun here: wherever it was"),
        (Product::Codex, "begun-1", "/anywhere/else", false, "the same id of another agent is another session"),
    ];
    for (product, id, cwd, want, why) in table {
        assert_eq!(wanted.holds(&past(product, id, cwd)), want, "{why}: {cwd}");
    }
}

#[test]
fn the_home_folder_and_the_folders_above_it_are_no_projects_place() {
    let dir = folder("scope-home");
    let (home, app) = (dir.join("home"), dir.join("home").join("app"));
    std::fs::create_dir_all(&app).unwrap();
    let projects = [dir.clone(), home.clone(), app.clone()];
    let wanted = Wanted::for_projects_at(&projects, &[], Some(&home));
    assert!(wanted.holds(&past(Product::Claude, "a", app.join("src").to_str().unwrap())), "a folder in a Project is in scope");
    assert!(!wanted.holds(&past(Product::Claude, "b", home.join("other").to_str().unwrap())), "a pane in the home folder does not put the folders under it in scope");
    assert!(!wanted.holds(&past(Product::Claude, "c", dir.join("elsewhere").to_str().unwrap())), "nor does one in a folder above it");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn nothing_is_in_scope_when_there_is_no_project_and_nothing_was_begun() {
    let wanted = Wanted::default();
    assert!(wanted.reads().is_empty(), "no folder is read");
    assert!(!wanted.holds(&past(Product::Claude, "a", "/work/app")));
}

#[test]
fn the_places_that_are_read_are_the_projects_and_the_folders_of_begun_sessions_that_are_no_project() {
    let begun = [
        kept("claude", "s1", Some("/tmp/a"), 9),
        kept("claude", "s2", Some("/work/app/sub"), 8),
        kept("codex", "s3", Some("/tmp/a"), 7),
        kept("pi", "s4", None, 6),
        kept("omp", "s5", Some("/tmp/b"), 5),
    ];
    let wanted = Wanted::of(vec![PathBuf::from("/work/app")], &begun);
    assert_eq!(
        wanted.reads(),
        [PathBuf::from("/work/app"), PathBuf::from("/tmp/a"), PathBuf::from("/tmp/b")],
        "a folder in a Project is read already, a folder is read once however many sessions were begun in it, and a session with no folder adds none"
    );
}

#[test]
fn the_list_of_the_default_scope_has_the_sessions_of_the_projects_and_the_begun_ones_and_none_of_the_rest() {
    let dir = folder("scope-list");
    let (now, homes) = (SystemTime::now(), homes_in(&dir));
    let (app, scratch, other) = (dir.join("app"), dir.join("scratch"), dir.join("other"));
    claude_file(&homes.claude, &app, "in-app", "asked in the project", 100, now);
    claude_file(&homes.claude, &scratch, "begun-one", "asked in a folder that is no Project", 110, now);
    claude_file(&homes.claude, &scratch, "not-begun", "asked by hand in the same folder", 120, now);
    claude_file(&homes.claude, &other, "elsewhere", "asked somewhere else", 130, now);
    omp_file(&homes.omp, &other, "omp-else", "omp asked somewhere else", 140, now);
    omp_file(&homes.omp, &app, "omp-app", "omp asked in the project", 150, now);
    let wanted = Wanted::of(vec![app.clone()], &[kept("claude", "begun-one", scratch.to_str(), 1)]);
    let (rows, cut) = earlier_wanted_counted(&wanted, &homes, 50, now);
    assert_eq!(ids(&rows), ["in-app", "begun-one", "omp-app"], "the newest first; the other folder's and the unbegun one are not in it");
    assert!(!cut);
    let (rows, cut) = earlier_wanted_counted(&wanted, &homes, 2, now);
    assert_eq!((rows.len(), cut), (2, true), "and a list that is cut says so");
    let none = earlier_wanted_counted(&Wanted::default(), &homes, 50, now);
    assert_eq!((none.0.len(), none.1), (0, false), "with no Project and nothing begun the list is empty and no file is looked into");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_rest_of_an_agent_comes_a_page_at_a_time_newest_first_and_has_no_session_that_is_in_scope() {
    let dir = folder("scope-rest");
    let (now, homes) = (SystemTime::now(), homes_in(&dir));
    let (app, other) = (dir.join("app"), dir.join("other"));
    for n in 0..30u64 {
        claude_file(&homes.claude, &other, &format!("o{n:02}"), &format!("asked {n}"), 1_000 + n, now);
    }
    for n in 0..5u64 {
        claude_file(&homes.claude, &app, &format!("a{n}"), "in the project", 500 + n, now);
    }
    let wanted = Wanted::of(vec![app.clone()], &[]);
    let wanted_ids = |most: usize| -> (Vec<String>, bool) {
        let rest = rest_of(Product::Claude, &wanted, &homes, most, now);
        (ids(&rest.rows), rest.more)
    };
    let (first, more) = wanted_ids(10);
    assert_eq!(first, (0..10).map(|n| format!("o{n:02}")).collect::<Vec<_>>(), "the newest ten of what is not in scope, and none of the project's five");
    assert!(more);
    let (second, more) = wanted_ids(25);
    assert_eq!(second[..10], first[..], "a longer page begins with the shorter one");
    assert_eq!((second.len(), more), (25, true));
    assert_eq!(wanted_ids(30), ((0..30).map(|n| format!("o{n:02}")).collect(), false), "the last page has them all and says there is no more");
    assert_eq!(wanted_ids(31), ((0..30).map(|n| format!("o{n:02}")).collect(), false), "and so does a page for more than there are");
    assert_eq!(wanted_ids(29).1, true, "one behind the page is more");
    assert_eq!(rest_of(Product::Cursor, &wanted, &homes, 10, now), Rest::default(), "an agent that is asked, and not read from files, has no rest here");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_session_that_was_begun_is_not_in_the_rest_wherever_it_was() {
    let dir = folder("scope-rest-begun");
    let (now, homes) = (SystemTime::now(), homes_in(&dir));
    let other = dir.join("other");
    claude_file(&homes.claude, &other, "begun-one", "begun here", 100, now);
    claude_file(&homes.claude, &other, "by-hand", "by hand", 110, now);
    let wanted = Wanted::of(Vec::new(), &[kept("claude", "begun-one", None, 1)]);
    assert_eq!(ids(&rest_of(Product::Claude, &wanted, &homes, 10, now).rows), ["by-hand"]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_line_stands_behind_the_list_for_each_agent_that_has_files_it_does_not_show_and_opens_to_its_rest() {
    let dir = folder("scope-behind");
    let (now, homes) = (SystemTime::now(), homes_in(&dir));
    let (app, other) = (dir.join("app"), dir.join("other"));
    for n in 0..4u64 {
        claude_file(&homes.claude, &app, &format!("a{n}"), "in the project", 100 + n, now);
    }
    for n in 0..12u64 {
        claude_file(&homes.claude, &other, &format!("o{n:02}"), "elsewhere", 1_000 + n, now);
    }
    for n in 0..3u64 {
        omp_file(&homes.omp, &other, &format!("p{n}"), "omp elsewhere", 2_000 + n, now);
    }
    let wanted = Wanted::of(vec![app.clone()], &[]);
    let closed = earlier_scoped(&wanted, &[], &homes, 50, now);
    assert_eq!(closed.rows.len(), 4);
    assert_eq!(
        closed.behind,
        [Behind { product: Product::Claude, left: 12, open: false }, Behind { product: Product::Omp, left: 3, open: false }],
        "an agent with no file beyond the list has no line, and the others say how many files stand behind it"
    );
    let open = earlier_scoped(&wanted, &[(Product::Claude, 5)], &homes, 50, now);
    assert_eq!(open.rows.len(), 4 + 5, "the project's four and the first page of the rest");
    assert_eq!(open.behind[0], Behind { product: Product::Claude, left: 7, open: true }, "what is left of Claude Code's twelve after the five that were brought");
    assert!(open.rows.windows(2).all(|pair| pair[0].at >= pair[1].at), "the project's rows and the rest's are one list, the newest first");
    let all = earlier_scoped(&wanted, &[(Product::Claude, 50)], &homes, 50, now);
    assert_eq!(all.rows.len(), 4 + 12);
    assert_eq!(all.behind[0], Behind { product: Product::Claude, left: 0, open: true }, "nothing is left when the page held the rest");
    let nobody = earlier_scoped(&Wanted::default(), &[], &homes, 50, now);
    assert!(nobody.rows.is_empty(), "with no Project the list is empty");
    assert_eq!(nobody.behind.len(), 2, "and each agent that has files has its line to bring them");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_agents_that_have_a_rest_are_the_ones_that_keep_files() {
    assert_eq!(file_agent_of("claude"), Some(Product::Claude));
    assert_eq!(file_agent_of("omp"), Some(Product::Omp));
    assert_eq!(file_agent_of("cursor-agent"), None, "an agent that is asked has none");
    assert_eq!(file_agent_of("no-such-agent"), None);
}

#[test]
fn a_tree_of_five_thousand_sessions_is_not_read_whole_for_the_default_list_or_for_a_page_of_the_rest() {
    let dir = folder("scope-5000");
    let (now, homes) = (SystemTime::now(), homes_in(&dir));
    let app = dir.join("app");
    for n in 0..40u64 {
        claude_file(&homes.claude, &app, &format!("app-{n}"), "in the project", 10_000 + n, now);
    }
    for n in 0..4_960u64 {
        let place = dir.join(format!("other-{}", n % 49));
        claude_file(&homes.claude, &place, &format!("x-{n}"), "somewhere else", 20_000 + n, now);
    }
    let wanted = Wanted::of(vec![app.clone()], &[]);
    let index = std::sync::Arc::new(head_index::Index::new(dir.join("heads.json")));
    // The default list opens the heads of the Project's own files and none of the other four thousand and more.
    let scoped = head_index::with_index(&index, || earlier_scoped(&wanted, &[], &homes, 240, now));
    assert_eq!(scoped.rows.len(), 40);
    assert!(index.kept_len() <= 40, "{} heads were opened for a list of 40 sessions", index.kept_len());
    assert_eq!(scoped.behind, [Behind { product: Product::Claude, left: 4_960, open: false }], "and the line behind it knows how many files stand there, by listing and not by opening");
    // A page of the rest opens what it brings and what is walked past to bring it, and not five thousand.
    let page = head_index::with_index(&index, || rest_of(Product::Claude, &wanted, &homes, PAGE, now));
    assert_eq!((page.rows.len(), page.more), (PAGE, true));
    assert!(index.kept_len() <= 40 + LOOK_FLOOR, "{} heads were opened for a page of {PAGE}", index.kept_len());
    let _ = std::fs::remove_dir_all(&dir);
}
