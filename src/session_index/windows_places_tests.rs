//! Where a Thread was and where the window looks, when the system spells one place in many ways. A folder that an agent wrote as `c:/users/...` is the project whose place the window has as
//! `C:\Users\...` (or `\\?\C:\Users\...`): the lists took the Thread in by the words of the system (`os_fs::is_within`, `sessions::scope::Wanted`), so the scope of the one search (`Scope`) has to
//! tell the same place, or it hides the Thread that the lists listed, turns it away when it is picked, and offers one project twice as a chip. A Unix has one spelling for a place; what each
//! test says of it is said beside. The files are in a folder of the test's own (`testkit::odd`): a project and a home with spaces, an apostrophe, an ampersand and Cyrillic letters in their names.

use super::*;
use crate::sessions::Homes;
use crate::sessions::scope::{Wanted, earlier_wanted_counted};
use crate::testkit::odd::Odd;
use crate::testkit::whole;

const NOW: u64 = 1_800_000_000;

fn said(who: Who, text: &str) -> Said {
    Said { who, at: None, text: text.into() }
}

/// A Thread of Claude Code that was begun in `cwd` (as its agent wrote the folder), kept in `file`, and says `text`.
fn thread(id: &str, cwd: &str, file: &Path, text: &str) -> Arc<Record> {
    Arc::new(Record {
        product: Product::Claude,
        id: id.to_string(),
        cwd: cwd.to_string(),
        title: format!("Title of {id}"),
        at: NOW - 60,
        file: file.to_path_buf(),
        len: 7,
        stamp: 9,
        messages: vec![said(Who::You, text)],
    })
}

fn ask<'a>(words: &'a Words, narrowing: &'a Narrowing, scope: Option<&'a Scope>) -> Ask<'a> {
    Ask { words, most: 20, titled: &[], carried: &[], narrowing, scope }
}

fn ids(found: &Found) -> Vec<String> {
    let mut ids: Vec<String> = found.hits.iter().map(|hit| hit.id.clone()).collect();
    ids.sort();
    ids
}

/// A folder is in a place when it is the place or lies below it, by its names: one that only begins with the letters of the place is none of it, and where a project is kept inside another
/// the deeper place is the project of the Thread. The same on every system (`whole` gives a path written as a Unix does its drive on Windows).
#[test]
fn a_folder_is_in_a_place_by_its_names_and_a_folder_that_only_begins_as_the_place_does_is_not() {
    let (app, inner) = (PathBuf::from(whole("/work/Тест проект")), PathBuf::from(whole("/work/Тест проект/в нём/inner app")));
    let scope = Scope { projects: vec![(app.clone(), vec![app.clone()]), (inner.clone(), vec![inner.clone()])], fenced: true, now: NOW, ..Scope::default() };
    let file = std::env::current_exe().unwrap();
    for (cwd, project) in [
        (whole("/work/Тест проект"), &app),
        (whole("/work/Тест проект/src/a b"), &app),
        (whole("/work/Тест проект/в нём"), &app),
        (whole("/work/Тест проект/в нём/inner app"), &inner),
        (whole("/work/Тест проект/в нём/inner app/src"), &inner),
    ] {
        assert_eq!(scope.project_of(&cwd), *project, "{cwd}");
        assert!(scope.allows(&thread("t", &cwd, &file, "cache")), "{cwd}");
    }
    for cwd in [whole("/work/Тест проект 2"), whole("/work/Тест проектом/src"), whole("/work"), whole("/elsewhere/Тест проект")] {
        assert_eq!(scope.project_of(&cwd), PathBuf::from(&cwd), "{cwd}: a folder that no place holds is its own project");
        assert!(!scope.allows(&thread("t", &cwd, &file, "cache")), "{cwd}: and where the lists are fenced its Thread is not looked through");
    }
}

/// A project chosen as a chip is the same project whichever Thread was seen first: the Threads of one folder that were written in two spellings are one chip, and the chosen project finds
/// them all. On a Unix a spelling is the folder, so what is asked is what it always was.
#[test]
fn one_folder_is_one_chip_and_the_chosen_project_finds_its_threads_as_they_were_asked_before() {
    let file = std::env::current_exe().unwrap();
    let (api, web) = (whole("/work/api"), whole("/work/web"));
    let index = Index::build(vec![
        thread("a1", &api, &file, "clear the cache"),
        thread("a2", &format!("{api}/src"), &file, "clear the cache"),
        thread("w1", &web, &file, "clear the cache"),
    ]);
    let scope = Scope { projects: vec![(PathBuf::from(&api), vec![PathBuf::from(&api)]), (PathBuf::from(&web), vec![PathBuf::from(&web)])], now: NOW, ..Scope::default() };
    let words = Words::parse("cache").unwrap();
    let found = index.search_asked(&ask(&words, &Narrowing::default(), Some(&scope)));
    assert_eq!(found.facets.projects, vec![(PathBuf::from(&api), 2), (PathBuf::from(&web), 1)]);
    let narrowing = Narrowing { project: Some(PathBuf::from(&api)), ..Narrowing::default() };
    let found = index.search_asked(&ask(&words, &narrowing, Some(&scope)));
    assert_eq!(ids(&found), ["a1", "a2"]);
    assert_eq!(found.facets.projects.len(), 2, "the project that is chosen can be changed for the other");
    let narrowing = Narrowing { project: Some(PathBuf::from(whole("/work/none"))), ..Narrowing::default() };
    let found = index.search_asked(&ask(&words, &narrowing, Some(&scope)));
    assert!(found.hits.is_empty() && found.facets.projects.len() == 2, "no Thread is in a project that was chosen and is nobody's, and the chips still offer the others");
}

/// The folder as a Windows person writes it: spaces, an apostrophe, an ampersand and Cyrillic letters.
#[cfg(windows)]
const FOLDER: &str = r"C:\Users\Роман O'Neil & Co\Тест проект с пробелом";

/// The spellings of a folder of Windows that the system reads as one place: as it is, in small letters and in capitals (the Cyrillic ones too), with only the drive's letter small (what a shell of
/// an editor says), with `/` between the folders, with the `\\?\` in front, and with a `\` at the end.
#[cfg(windows)]
fn spellings(folder: &str) -> Vec<String> {
    vec![
        folder.to_string(),
        folder.to_lowercase(),
        folder.to_uppercase(),
        folder.replacen("C:", "c:", 1),
        folder.replace('\\', "/"),
        format!(r"\\?\{folder}"),
        format!(r"{folder}\"),
    ]
}

#[cfg(windows)]
#[test]
fn windows_reads_a_folder_written_with_other_capitals_slashes_or_the_long_prefix_as_the_place_of_its_project() {
    let root = PathBuf::from(FOLDER);
    let scope = Scope { projects: vec![(root.clone(), vec![root.clone()])], fenced: true, now: NOW, ..Scope::default() };
    let file = std::env::current_exe().unwrap();
    for spelled in spellings(FOLDER) {
        for below in ["", r"\src", r"\src\ui kit"] {
            let cwd = format!("{}{below}", spelled.trim_end_matches(['\\', '/']));
            assert_eq!(scope.project_of(&cwd), root, "{cwd}");
            assert!(scope.allows(&thread("t", &cwd, &file, "cache")), "{cwd}");
        }
    }
    // What the scope asked of a folder before: `Path::starts_with`, which tells the letters apart and takes `\\?\C:` for another drive than `C:`. It is why the scope asks the system's own rule.
    for spelled in [FOLDER.to_lowercase(), FOLDER.to_uppercase(), format!(r"\\?\{FOLDER}")] {
        assert!(!Path::new(&spelled).starts_with(&root), "{spelled}");
    }
    // A sibling that begins with the name, one of another drive, and the folder above are no place of the project.
    for other in [format!("{FOLDER} 2"), format!(r"{FOLDER}2\src"), FOLDER.replacen("C:", "D:", 1), r"C:\Users\Роман O'Neil & Co".to_string()] {
        assert_eq!(scope.project_of(&other), PathBuf::from(&other), "{other}");
        assert!(!scope.allows(&thread("t", &other, &file, "cache")), "{other}");
    }
}

#[cfg(windows)]
#[test]
fn windows_offers_one_chip_for_a_project_whichever_way_its_threads_wrote_the_folder_and_the_chosen_project_finds_them_all() {
    let (root, other) = (PathBuf::from(FOLDER), PathBuf::from(r"C:\Users\Роман O'Neil & Co\Другой проект"));
    let scope = Scope { projects: vec![(root.clone(), vec![root.clone()]), (other.clone(), vec![other.clone()])], now: NOW, ..Scope::default() };
    let file = std::env::current_exe().unwrap();
    let outside = r"D:\Архив\Старый проект";
    let index = Index::build(vec![
        thread("exact", FOLDER, &file, "clear the cache"),
        thread("lower", &FOLDER.to_lowercase(), &file, "clear the cache"),
        thread("slash", &format!("{}/src", FOLDER.replace('\\', "/")), &file, "clear the cache"),
        thread("long", &format!(r"\\?\{FOLDER}\src"), &file, "clear the cache"),
        thread("other", &other.to_string_lossy().to_uppercase(), &file, "clear the cache"),
        thread("old", outside, &file, "clear the cache"),
        thread("older", &outside.to_lowercase(), &file, "clear the cache"),
    ]);
    let words = Words::parse("cache").unwrap();
    let found = index.search_asked(&ask(&words, &Narrowing::default(), Some(&scope)));
    let chips = &found.facets.projects;
    assert_eq!(chips.iter().map(|(_, count)| *count).collect::<Vec<_>>(), [4, 2, 1], "{chips:?}");
    assert_eq!((&chips[0].0, &chips[2].0), (&root, &other), "a project is called by its own folder, as the window has it");
    assert!(crate::os_fs::same_place(&chips[1].0, Path::new(outside)), "{chips:?}");
    for chosen in spellings(FOLDER) {
        let narrowing = Narrowing { project: Some(PathBuf::from(&chosen)), ..Narrowing::default() };
        let found = index.search_asked(&ask(&words, &narrowing, Some(&scope)));
        assert_eq!(ids(&found), ["exact", "long", "lower", "slash"], "{chosen}");
        assert_eq!(found.facets.projects.len(), 3, "{chosen}: the others are still offered");
    }
    let narrowing = Narrowing { project: Some(PathBuf::from(outside.to_uppercase())), ..Narrowing::default() };
    assert_eq!(ids(&index.search_asked(&ask(&words, &narrowing, Some(&scope)))), ["old", "older"]);
    let narrowing = Narrowing { project: Some(PathBuf::from(r"C:\Нет такого проекта")), ..Narrowing::default() };
    let found = index.search_asked(&ask(&words, &narrowing, Some(&scope)));
    assert!(found.hits.is_empty() && found.facets.projects.len() == 3);
}

/// A computer of the test's own: a home and a project with odd names, and one Thread of Claude Code in the project, kept as the agent keeps it, read as the window reads it (the places of the
/// project, the Threads that the lists hold, the index of what was said).
struct Stand {
    odd: Odd,
    homes: Homes,
    project: PathBuf,
    file: PathBuf,
    index: Arc<Index>,
}

impl Stand {
    fn new(tag: &str) -> Stand {
        let odd = Odd::new(tag);
        let project = odd.project();
        let homes = Homes::of(&odd.home(), None, None, None, None);
        let dir = homes.claude.join("projects").join(crate::vendors::claude::project_folder(&project));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("aaaaaaaa-1111.jsonl");
        let lines = [
            serde_json::json!({"type": "user", "cwd": project.to_string_lossy(), "message": {"role": "user", "content": "regenerate the lockfile please"}}),
            serde_json::json!({"type": "assistant", "message": {"role": "assistant", "content": [{"type": "text", "text": "the lockfile is regenerated"}]}}),
        ];
        std::fs::write(&file, lines.iter().map(|line| format!("{line}\n")).collect::<String>()).unwrap();
        // The Threads as the window reads them: those of the places of the project, as `workspace::goto::word_sources` does.
        let wanted = Wanted::for_projects(std::slice::from_ref(&project), &[]);
        let (listed, _) = earlier_wanted_counted(&wanted, &homes, MOST_THREADS, SystemTime::now());
        assert_eq!(listed.len(), 1, "the one Thread is listed: {listed:?}");
        let sources: Vec<Source> = listed.iter().filter_map(Source::of).collect();
        let Refreshed::New(index) = refresh(&odd.path().join("index").join(FILE), &sources, 8 << 20, None) else { panic!("a first read builds the index") };
        Stand { odd, homes, project, file, index }
    }

    /// What this window may look through: the places of the projects, each project by its folder, and the account in use as the folder that the agent keeps its Threads in.
    fn scope(&self, account: &Path, projects: Vec<(PathBuf, Vec<PathBuf>)>) -> Scope {
        Scope { accounts: vec![(Product::Claude, account.to_path_buf())], projects, fenced: true, now: NOW, ..Scope::default() }
    }

    fn found(&self, scope: &Scope) -> Found {
        let words = Words::parse("lockfile").unwrap();
        self.index.search_asked(&ask(&words, &Narrowing::default(), Some(scope)))
    }
}

/// The whole of it on real files: the Thread of a project and a home whose names have spaces, an apostrophe, an ampersand and Cyrillic letters is read as the lists read it, found by the words
/// through the places of its project and the account that keeps it, let through again when it is picked (`Scope::lets`), and filed under the project by its folder. A scope whose lists have another
/// project in place of this one turns it away, as the window does for a project that was taken out of the lists after the search listed it.
#[test]
fn a_thread_of_a_home_and_a_project_with_spaces_and_cyrillic_letters_is_found_let_through_and_filed_under_its_project() {
    let stand = Stand::new("search-places");
    let account = &stand.homes.claude;
    // The places of a project as the window has them (`Here::of`): its folder and the spellings and copies that `project_roots` finds.
    let places = |root: &Path| (root.to_path_buf(), crate::sessions::project_roots(root));
    let here = stand.scope(account, vec![places(&stand.project)]);
    let found = stand.found(&here);
    assert_eq!(found.hits.len(), 1, "{found:?}");
    let hit = &found.hits[0];
    assert_eq!(hit.id, "aaaaaaaa-1111");
    assert!(crate::os_fs::same_place(Path::new(&hit.cwd), &stand.project) && crate::os_fs::same_place(&hit.file, &stand.file), "{hit:?}");
    assert!(here.lets(hit) && here.lets_apart_from_the_account(hit));
    assert_eq!(found.facets.projects, vec![(stand.project.clone(), 1)]);

    // The window lists another project in its place (it was switched or taken out of the lists since the search listed this Thread): it is not looked through, and a hit that was found is turned away.
    let elsewhere = stand.odd.path().join("Другой проект с пробелом");
    std::fs::create_dir_all(&elsewhere).unwrap();
    let moved = stand.scope(account, vec![places(&elsewhere)]);
    assert!(stand.found(&moved).hits.is_empty());
    assert!(!moved.lets(hit) && !moved.lets_apart_from_the_account(hit));
    // The account that is in use keeps its Threads in another folder: the same, but for the projects, which this Thread is still in.
    let another = stand.scope(&stand.odd.path().join("another account"), vec![places(&stand.project)]);
    assert!(stand.found(&another).hits.is_empty() && !another.lets(hit) && another.lets_apart_from_the_account(hit));
    // Both projects are listed: the Thread is filed under the one that holds its folder.
    let both = stand.scope(account, vec![places(&elsewhere), places(&stand.project)]);
    assert_eq!(stand.found(&both).facets.projects, vec![(stand.project.clone(), 1)]);
}

/// The same Thread, with the window's places and account written as the system tells them apart and the agent did not (capitals, `/`, the `\\?\` in front): it is still found, let through and filed
/// under the project that the window calls by its own folder.
#[cfg(windows)]
#[test]
fn windows_finds_the_thread_where_the_window_spells_its_places_and_its_account_otherwise_than_the_agent_did() {
    let stand = Stand::new("search-places-spelled");
    let (project, account) = (stand.project.to_string_lossy().into_owned(), stand.homes.claude.to_string_lossy().into_owned());
    for (place, home) in [
        (project.to_lowercase(), account.to_lowercase()),
        (project.to_uppercase(), account.to_uppercase()),
        (project.replace('\\', "/"), account.replace('\\', "/")),
        (format!(r"\\?\{project}"), format!(r"\\?\{account}")),
        (format!(r"{project}\"), format!(r"{account}\")),
    ] {
        // The place is given as it is (and not through `project_roots`, which adds the spelling that the disk gives and so would hide the difference).
        let here = stand.scope(Path::new(&home), vec![(PathBuf::from(&place), vec![PathBuf::from(&place)])]);
        let found = stand.found(&here);
        assert_eq!(found.hits.len(), 1, "places {place}, account {home}");
        assert!(here.lets(&found.hits[0]), "places {place}, account {home}");
        assert_eq!(found.facets.projects, vec![(PathBuf::from(&place), 1)], "the window's own spelling is the name of the project");
    }
}

/// What the places cost a query that many Threads say the words of: the time `Scope::allows` takes for each Thread against the places of many projects, for a Thread in a folder as the lists wrote it, one that the
/// system reads as in a place though it is written otherwise (small letters), and one in no project, beside what `Path::starts_with` alone took before and what `os_fs::is_within` alone would take. It is a model
/// of a big window and not the window. A time is not the same twice, so none is asserted; what is asserted is which Threads are let through. A plain run is a small model that takes a moment; the big one (3,000
/// Threads against 120 places), whose times are the ones to read, is asked for by setting `CURSIO_TIMING` (`-- --nocapture` shows what was measured).
#[test]
fn what_the_places_of_the_scope_cost_a_query_that_many_threads_say_the_words_of() {
    let (projects_count, threads_count, rounds): (usize, usize, usize) = if std::env::var_os("CURSIO_TIMING").is_some() { (40, 3_000, 5) } else { (4, 60, 1) };
    let root = |number: usize| if cfg!(windows) { format!(r"C:\Users\Роман O'Neil & Co\Проекты\Проект номер {number}") } else { format!("/home/roman/projects/project {number}") };
    let separator = std::path::MAIN_SEPARATOR;
    let projects: Vec<(PathBuf, Vec<PathBuf>)> = (0..projects_count)
        .map(|number| {
            let folder = PathBuf::from(root(number));
            (folder.clone(), vec![folder.clone(), folder.join("worktrees").join("one"), folder.join("worktrees").join("two")])
        })
        .collect();
    let scope = Scope { projects: projects.clone(), fenced: true, now: NOW, ..Scope::default() };
    let file = std::env::current_exe().unwrap();
    // The Threads that say the words, each in a folder below a project: as written, in another spelling of the same, and below a project that the window does not list.
    let threads = |spell: fn(String) -> String, elsewhere: bool| -> Vec<Arc<Record>> {
        (0..threads_count)
            .map(|number| {
                let project = if elsewhere { root(number % projects_count + projects_count) } else { root(number % projects_count) };
                thread(&format!("t{number}"), &spell(format!("{project}{separator}src")), &file, "cache")
            })
            .collect()
    };
    let (as_written, in_small_letters, in_no_project) = (threads(|cwd| cwd, false), threads(|cwd| cwd.to_lowercase(), false), threads(|cwd| cwd, true));
    // How many of the Threads `asks` lets through, and what the quickest of the rounds took for them.
    let measure = |what: &str, records: &[Arc<Record>], asks: &dyn Fn(&Record) -> bool| -> usize {
        let (best, held) = (0..rounds)
            .map(|_| {
                let began = std::time::Instant::now();
                let held = records.iter().filter(|record| asks(record)).count();
                (began.elapsed(), held)
            })
            .min()
            .unwrap();
        println!("TIMING places, {what}: {threads_count} Threads against {} places: {best:?} in all, {} ns each, {held} let through", projects_count * 3, best.as_nanos() / threads_count as u128);
        held
    };
    let starts_with = |record: &Record| projects.iter().any(|(_, places)| places.iter().any(|place| Path::new(&record.cwd).starts_with(place)));
    let by_the_system = |record: &Record| projects.iter().any(|(_, places)| places.iter().any(|place| crate::os_fs::is_within(Path::new(&record.cwd), place)));
    let allows = |record: &Record| scope.allows(record);
    // The folders as written, and in small letters (to the system the same place, and to a Unix the same text), are all let through, and a folder below no project of the window by none.
    assert_eq!(measure("allows, as written", &as_written, &allows), threads_count);
    assert_eq!(measure("allows, in small letters", &in_small_letters, &allows), threads_count);
    assert_eq!(measure("allows, in no project", &in_no_project, &allows), 0);
    assert_eq!(measure("starts_with alone (before), as written", &as_written, &starts_with), threads_count);
    assert_eq!(measure("starts_with alone (before), in no project", &in_no_project, &starts_with), 0);
    assert_eq!(measure("is_within alone, as written", &as_written, &by_the_system), threads_count);
    assert_eq!(measure("is_within alone, in no project", &in_no_project, &by_the_system), 0);
}
