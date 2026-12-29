//! What a `Scope` asks of the places of its projects, asked of a table that is made once for a search (`Scope::reading`, `os_fs::Places`) and not of each place in turn for each Thread. The table
//! has to answer what the places in turn answered, for every spelling of a folder (a Unix has one; Windows has capitals, `/`, the long prefix, a `\` at the end, a `.` in the middle), and to cost
//! what a table costs: the work of a search is counted in the keys of places that it makes (`os_fs::keys_made`) and never timed, as the work of a query is counted in messages (`large_tests`). The
//! walk that these tests hold the table to is written out here, as the scope asked before the table: `Scope::allows` and `Scope::project_of` are that walk still, for each Thread and each place.
//! A plain run is a small model; the big one (twenty thousand Threads against a few hundred places), whose times are the ones to read, is asked for by setting `CURSIO_TIMING`
//! (`-- --nocapture` shows what was measured). The big one is more than a listing reaches (the newest 800 files of each agent, `MOST_FILES` of `sessions.rs`): it is the search held to its worst, and the
//! Threads of a window are fewer, so what the search costs there is less than what is printed.

use super::*;
use crate::os_fs::{self, Held, Places};
use std::sync::atomic::{AtomicUsize, Ordering};

const NOW: u64 = 1_800_000_000;

/// A folder as a person of this system writes it, with names in Cyrillic, Japanese and Greek letters: below `C:\Работа` on Windows, and below `/home/роман/Работа` elsewhere.
fn folder(tail: &str) -> String {
    if cfg!(windows) { format!(r"C:\Работа\{}", tail.replace('/', "\\")) } else { format!("/home/роман/Работа/{tail}") }
}

/// The ways in which Windows reads one folder as one place: as it is, in small letters, in capitals (the Cyrillic ones too), with only the drive's letter small, with `/` between the folders, with the
/// `\\?\` in front, and with a `\` at the end. A Unix has one spelling, and the folder as it is.
fn spelled(folder: &str, variant: usize) -> String {
    if !cfg!(windows) {
        return folder.to_string();
    }
    match variant % 7 {
        0 => folder.to_string(),
        1 => folder.to_lowercase(),
        2 => folder.to_uppercase(),
        3 => folder.replacen("C:", "c:", 1),
        4 => folder.replace('\\', "/"),
        5 => format!(r"\\?\{folder}"),
        _ => format!(r"{folder}\"),
    }
}

fn said(text: &str) -> Said {
    Said { who: Who::You, at: None, text: text.into() }
}

/// A Thread of Claude Code in `cwd`, kept in `file` (which has to be there for a hit to be shown), that says `text`.
fn thread(number: usize, cwd: &str, file: &Path, text: &str) -> Arc<Record> {
    Arc::new(Record {
        product: Product::Claude,
        id: format!("t{number:05}"),
        cwd: cwd.to_string(),
        title: String::new(),
        at: NOW - number as u64,
        file: file.to_path_buf(),
        len: 1,
        stamp: 1,
        messages: vec![said(text)],
    })
}

fn ask<'a>(words: &'a Words, narrowing: &'a Narrowing, scope: Option<&'a Scope>, most: usize) -> Ask<'a> {
    Ask { words, most, titled: &[], carried: &[], narrowing, scope }
}

fn ids(found: &Found) -> Vec<String> {
    let mut ids: Vec<String> = found.hits.iter().map(|hit| hit.id.clone()).collect();
    ids.sort();
    ids
}

/// What each place says of the path, asked in turn, as the scope asked before the table was made: the path begins with the place as it was written (`Path::starts_with`) or, on Windows, is in it by the
/// words of the system (`os_fs::is_within`), and the project of the place that holds it by the words with the most parts, the first of those that have as many.
fn walked(places: &[PathBuf], path: &Path) -> Held {
    let anywhere = places.iter().any(|place| path.starts_with(place)) || (cfg!(windows) && places.iter().any(|place| os_fs::is_within(path, place)));
    let mut deepest: Option<(usize, usize)> = None;
    for (at, place) in places.iter().enumerate() {
        if os_fs::is_within(path, place) {
            let parts = place.components().count();
            if deepest.is_none_or(|(most, _)| parts > most) {
                deepest = Some((parts, at));
            }
        }
    }
    Held { anywhere, deepest: deepest.map(|(_, at)| at) }
}

/// The places of the projects of a window, as `Here::of` hands them over: nested (a project inside another, a worktree inside a project), two that only begin alike, and in names of three scripts.
fn places() -> Vec<PathBuf> {
    ["Проект 1", "Проект 1/worktrees/один", "Проект 1/worktrees/два", "Проект 2", "プロジェクト 3/src", "Έργο 4", "Projet été 5", "Проект 1/worktrees", "Проект 10"]
        .iter()
        .map(|tail| PathBuf::from(folder(tail)))
        .collect()
}

/// Folders that Threads were in, as the agents wrote them: below each place and beside it, above it, and not in it at all.
fn folders() -> Vec<String> {
    let mut all: Vec<String> = Vec::new();
    for place in places() {
        let place = place.to_string_lossy().into_owned();
        for below in ["", "/src", "/src/ui kit", "/worktrees/один/src"] {
            all.push(format!("{place}{}", below.replace('/', std::path::MAIN_SEPARATOR_STR)));
        }
        all.push(format!("{place} копия"));
        all.push(format!("{place}2/src"));
    }
    for other in ["Проект 11/src", "Проект", "", "Архив/Старый проект"] {
        all.push(folder(other));
    }
    all.push(if cfg!(windows) { r"D:\Работа\Проект 1".to_string() } else { "/elsewhere/Проект 1".to_string() });
    all.push(if cfg!(windows) { r"C:\".to_string() } else { "/".to_string() });
    all.push(if cfg!(windows) { r"C:\Работа".to_string() } else { "/home/роман/Работа".to_string() });
    all
}

/// Folders that a `Path` reads out and the words of the system do not (a `.` part, an empty name between two separators, a drive with no separator after it, the folder above a place, a device), written as
/// an agent or a shell may write them. A table asks these of each place in turn.
#[cfg(windows)]
fn odd_folders() -> Vec<String> {
    vec![
        r"C:\Работа\.\Проект 1\src".to_string(),
        r"C:\Работа\Проект 1\..\Проект 2".to_string(),
        r"C:\Работа\\Проект 1\src".to_string(),
        "C://Работа//Проект 1".to_string(),
        r"C:\Работа\Проект 1\.".to_string(),
        r".\Работа\Проект 1".to_string(),
        "C:Работа".to_string(),
        "C:".to_string(),
        r"C:\\".to_string(),
        r"\Работа\Проект 1".to_string(),
        r"\\srv\Общая папка".to_string(),
        r"\\SRV\ОБЩАЯ ПАПКА\Проекты\X\y".to_string(),
        r"\\?\UNC\srv\Общая папка\проекты\x\z".to_string(),
        r"\\.\pipe\Проект 1".to_string(),
        String::new(),
    ]
}

/// The places that every kind of path is asked of: the plain places of a window, and with them places that are not spelled plainly.
#[cfg(windows)]
fn odd_places() -> Vec<PathBuf> {
    let mut all = places();
    all.extend([
        PathBuf::from(r"C:\Работа\.\Проект 7"),
        PathBuf::from(r"\\srv\Общая папка\проекты\x"),
        PathBuf::from(r"\\?\C:\Работа\Проект 8"),
        PathBuf::from(r"D:\"),
        PathBuf::from(r"c:\работа\проект 1\"),
        PathBuf::from(r"C:\РАБОТА\ПРОЕКТ 1"),
    ]);
    all
}

fn table(places: &[PathBuf]) -> Places {
    Places::new(places.iter().map(PathBuf::as_path))
}

/// A table says what asking each place in turn says: whether some place holds the folder and which place holds it deepest, for every spelling of every folder, in nested places, in places spelled twice and
/// with places that no table is made of (they are asked in turn, as they were).
#[test]
fn the_table_of_places_answers_what_each_place_in_turn_answers_for_every_spelling_of_a_folder() {
    let plain = places();
    let tables: Vec<(&str, Vec<PathBuf>)> = vec![("the places of a window", plain.clone()), ("none", Vec::new()), ("one", plain[..1].to_vec()), ("in the other order", plain.iter().rev().cloned().collect())];
    #[cfg(windows)]
    let tables = {
        let mut tables = tables;
        tables.push(("with places spelled otherwise and twice", odd_places()));
        tables
    };
    let mut asked = 0;
    for (what, places) in &tables {
        let table = table(places);
        for folder in folders() {
            for variant in 0..7 {
                let spelled = spelled(&folder, variant);
                assert_eq!(table.ask(Path::new(&spelled)), walked(places, Path::new(&spelled)), "{what}: {spelled}");
                asked += 1;
            }
        }
        #[cfg(windows)]
        for odd in odd_folders() {
            assert_eq!(table.ask(Path::new(&odd)), walked(places, Path::new(&odd)), "{what}: {odd:?}");
            asked += 1;
        }
    }
    assert!(asked > 1_000, "{asked} questions were asked of the tables");
}

/// A folder that is spelled plainly costs one key to ask of a table of plain places; one that is not costs its key and what asking each place in turn costs (two keys for each place). A table that is
/// made of places that are not all plain asks in turn for every folder, and makes no key of the folder's own. On a Unix no key is made at all.
#[cfg(windows)]
#[test]
fn windows_asks_a_table_one_key_for_a_plain_folder_and_each_place_in_turn_for_one_that_is_not() {
    let plain = places();
    let (table_of_plain, table_of_odd) = (table(&plain), table(&odd_places()));
    let before = os_fs::keys_made();
    let _ = table(&plain);
    assert_eq!(os_fs::keys_made() - before, plain.len(), "a table is made of one key for each place");
    for folder in folders() {
        for variant in 0..7 {
            let spelled = spelled(&folder, variant);
            // The one folder that is not plain in any spelling of the model: the root of the drive with a `\` after it, which a key keeps as it is written (`C:\\`).
            let plain_folder = !(folder == r"C:\" && variant % 7 == 6);
            let before = os_fs::keys_made();
            let _ = table_of_plain.ask(Path::new(&spelled));
            let expected = if plain_folder { 1 } else { 1 + 2 * plain.len() };
            assert_eq!(os_fs::keys_made() - before, expected, "a plain folder is one key, and one that is not is asked of each place: {spelled}");
            let before = os_fs::keys_made();
            let _ = table_of_odd.ask(Path::new(&spelled));
            assert_eq!(os_fs::keys_made() - before, 2 * odd_places().len(), "a table with places that are not plain asks each in turn: {spelled}");
        }
    }
    let spelled_oddly = r"C:\Работа\.\Проект 1\src";
    let before = os_fs::keys_made();
    let _ = table_of_plain.ask(Path::new(spelled_oddly));
    assert_eq!(os_fs::keys_made() - before, 1 + 2 * plain.len(), "a folder that is not plain is asked of each place in turn: {spelled_oddly}");
}

/// A reading gives what `Scope::allows` and `Scope::project_of` give, for every Thread: in a place or not, the Threads that Cursio began wherever they were, the account that keeps the file of the Thread
/// and the ones that do not, and a scope that is not fenced.
#[test]
fn a_reading_answers_what_allows_and_project_of_answer_for_each_thread() {
    let file = std::env::current_exe().unwrap();
    let home = file.parent().unwrap().to_path_buf();
    let elsewhere = std::env::temp_dir().join("elsewhere").join("session.jsonl");
    let places = places();
    // Each project by its folder, and its places: the first two projects are one inside the other, and a third is kept at the place of the first (a copy that two projects have).
    let projects = vec![
        (places[0].clone(), vec![places[0].clone(), places[1].clone(), places[7].clone()]),
        (places[2].clone(), vec![places[2].clone()]),
        (places[3].clone(), vec![places[3].clone(), places[1].clone()]),
        (places[4].clone(), vec![places[4].clone()]),
        (places[5].clone(), vec![places[5].clone(), places[6].clone(), places[8].clone()]),
    ];
    let begun: HashSet<(String, String)> = [(Product::Claude.key().to_string(), "t00003".to_string())].into_iter().collect();
    let accounts = vec![(Product::Claude, home.clone()), (Product::Codex, home.join("codex"))];
    for fenced in [true, false] {
        for accounts in [Vec::new(), accounts.clone()] {
            let scope = Scope { accounts: accounts.clone(), projects: projects.clone(), fenced, begun: begun.clone(), now: NOW, ..Scope::default() };
            let reading = scope.reading();
            let mut count = 0;
            for (number, folder) in folders().iter().enumerate() {
                for variant in 0..7 {
                    let cwd = spelled(folder, variant);
                    for kept in [&file, &elsewhere] {
                        let record = thread(number, &cwd, kept, "cache");
                        assert_eq!(reading.allows(&record), scope.allows(&record), "fenced {fenced}, {} accounts, {cwd}, kept in {}", accounts.len(), kept.display());
                        assert_eq!(reading.project_of(&cwd), scope.project_of(&cwd), "fenced {fenced}: {cwd}");
                        count += 1;
                    }
                }
            }
            assert!(count > 500, "{count} Threads were asked");
        }
    }
}

/// The model of a big window: `projects` projects with three places each (the folder and two worktrees), and `threads` Threads in `distinct` folders below them, written on Windows in all the spellings; a
/// tenth of the folders are no project's, and some Threads there were begun by Cursio. Each Thread says `cache`, and every seventh says `rarely` too.
struct Model {
    scope: Scope,
    index: Index,
    records: Vec<Arc<Record>>,
    places: usize,
}

fn model(projects: usize, threads: usize, distinct: usize) -> Model {
    let file = std::env::current_exe().unwrap();
    let separator = std::path::MAIN_SEPARATOR;
    let root = |project: usize| folder(&format!("Проект {project:03}"));
    let listed: Vec<(PathBuf, Vec<PathBuf>)> = (0..projects)
        .map(|project| {
            let root = PathBuf::from(root(project));
            (root.clone(), vec![root.clone(), root.join("worktrees").join("один"), root.join("worktrees").join("два")])
        })
        .collect();
    let folders: Vec<String> = (0..distinct)
        .map(|at| {
            if at % 10 == 9 {
                return spelled(&folder(&format!("Архив/Старый проект {at}")), at);
            }
            let project = root(at % projects);
            let below = match at / projects % 4 {
                0 => String::new(),
                1 => format!("{separator}src"),
                2 => format!("{separator}worktrees{separator}один{separator}src{separator}модуль {at}"),
                _ => format!("{separator}docs{separator}черновики {at}"),
            };
            spelled(&format!("{project}{below}"), at)
        })
        .collect();
    let records: Vec<Arc<Record>> = (0..threads)
        .map(|number| thread(number, &folders[number % distinct], &file, if number.is_multiple_of(7) { "cache rarely" } else { "cache" }))
        .collect();
    // Cursio began some of the Threads that are in no project's folder.
    let begun = records.iter().filter(|record| record.cwd.to_lowercase().contains("архив")).step_by(5).map(|record| (record.product.key().to_string(), record.id.clone())).collect();
    let scope = Scope { projects: listed.clone(), fenced: true, begun, now: NOW, ..Scope::default() };
    let places = listed.iter().map(|(_, places)| places.len()).sum();
    Model { index: Index::build(records.clone()), scope, records, places }
}

/// What the walk of the scope came to over the Threads that say the words, as the one search asked it before the table: each Thread the scope lets through, the project it is filed under (a folder asked
/// once, a project asked of every project before it by `same_place`), and what the chips offer.
struct Walk {
    /// The Threads that the scope let through, by id, and the project each was filed under (its place in `keys`).
    filed: Vec<(String, usize)>,
    keys: Vec<PathBuf>,
    /// The folders that were filed (each is asked once), and those that the Threads that say the words were in.
    filed_folders: usize,
    chips: Vec<(PathBuf, usize)>,
}

fn walk(records: &[Arc<Record>], scope: &Scope, says: impl Fn(&Record) -> bool) -> Walk {
    let mut keys: Vec<PathBuf> = Vec::new();
    let mut folders: HashMap<&str, usize> = HashMap::new();
    let mut filed = Vec::new();
    for record in records.iter().filter(|record| says(record)) {
        if !scope.allows(record) {
            continue;
        }
        let project = match folders.get(record.cwd.as_str()) {
            Some(project) => *project,
            None => {
                let key = scope.project_of(&record.cwd);
                let project = keys
                    .iter()
                    .position(|known| *known == key)
                    .or_else(|| if cfg!(windows) { keys.iter().position(|known| os_fs::same_place(known, &key)) } else { None })
                    .unwrap_or_else(|| {
                        keys.push(key);
                        keys.len() - 1
                    });
                folders.insert(record.cwd.as_str(), project);
                project
            }
        };
        filed.push((record.id.clone(), project));
    }
    let mut chips: Vec<(PathBuf, usize)> = keys.iter().enumerate().map(|(at, key)| (key.clone(), filed.iter().filter(|(_, project)| *project == at).count())).filter(|(_, count)| *count > 0).collect();
    chips.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    Walk { filed, keys, filed_folders: folders.len(), chips }
}

/// A search over a model, held to the walk: the same Threads and the same chips, with each project chosen in its turn (in any spelling), and on Windows the keys that it made counted against what the walk
/// made: the places and each folder, and no place asked of each Thread.
#[test]
fn a_search_over_many_threads_finds_and_files_what_the_walk_finds_and_files_and_makes_a_key_for_each_place_and_folder_only() {
    let timing = std::env::var_os("CURSIO_TIMING").is_some();
    let (projects, threads, distinct) = if timing { (120, 20_000, 3_000) } else { (24, 1_200, 240) };
    let model = model(projects, threads, distinct);
    assert_eq!(model.index.threads(), threads);
    let everything = |_: &Record| true;
    let says_rarely = |record: &Record| record.messages[0].text.contains("rarely");
    let cases: [(&str, &dyn Fn(&Record) -> bool); 2] = [("cache", &everything), ("rarely", &says_rarely)];
    for (query, says) in cases {
        let words = Words::parse(query).unwrap();
        let before = os_fs::keys_made();
        let began = std::time::Instant::now();
        let walked = walk(&model.records, &model.scope, says);
        let (walk_took, walk_keys) = (began.elapsed(), os_fs::keys_made() - before);
        let mut filed: Vec<String> = walked.filed.iter().map(|(id, _)| id.clone()).collect();
        filed.sort();
        assert!(!filed.is_empty() && filed.len() < threads, "{query}: some are let through and some are not: {}", filed.len());
        // The search as the palette asks it: the few Threads that are shown, and the chips of all that say the words.
        let before = os_fs::keys_made();
        let began = std::time::Instant::now();
        let shown = model.index.search_asked(&ask(&words, &Narrowing::default(), Some(&model.scope), 50));
        let (search_took, search_keys) = (began.elapsed(), os_fs::keys_made() - before);
        println!(
            "TIMING reading, `{query}`: {} Threads let through of {threads} in {} folders against {} places: the walk of the scope {walk_took:?} and {walk_keys} keys, the whole search {search_took:?} and {search_keys} keys",
            walked.filed.len(),
            walked.filed_folders,
            model.places
        );
        assert_eq!((shown.hits.len(), shown.hits.len() + shown.more), (50, filed.len()), "{query}: fifty are shown and the others are counted");
        assert_eq!(shown.facets.projects, walked.chips, "{query}: the chips");
        assert_eq!(shown.facets.projects.len(), walked.keys.len(), "{query}: a chip for each project that a Thread was filed under");
        let found = model.index.search_asked(&ask(&words, &Narrowing::default(), Some(&model.scope), threads));
        assert_eq!(ids(&found), filed, "{query}: the Threads that were let through");
        if cfg!(windows) {
            // The places once, the folder of each Thread that was asked once, and the place of the project that each new folder was filed under: not a place for each Thread, and not a place for each folder.
            let folders_asked = {
                let mut folders: HashSet<&str> = HashSet::new();
                model.records.iter().filter(|record| says(record)).for_each(|record| {
                    folders.insert(record.cwd.as_str());
                });
                folders.len()
            };
            assert_eq!(search_keys, model.places + folders_asked + walked.filed_folders, "{query}: the keys of the search");
            assert!(search_keys * 20 < walk_keys, "{query}: {search_keys} keys against {walk_keys} of the walk");
        }
        // Each project chosen, as its place is spelled in each of the ways.
        for (number, (chosen, _)) in model.scope.projects.iter().enumerate().step_by(projects / 6) {
            let narrowing = Narrowing { project: Some(PathBuf::from(spelled(&chosen.to_string_lossy(), number))), ..Narrowing::default() };
            let found = model.index.search_asked(&ask(&words, &narrowing, Some(&model.scope), threads));
            let mut expected: Vec<String> =
                walked.filed.iter().filter(|(_, project)| os_fs::same_place(&walked.keys[*project], chosen)).map(|(id, _)| id.clone()).collect();
            expected.sort();
            assert_eq!(ids(&found), expected, "{query}: the Threads of {}", chosen.display());
            assert!(!expected.is_empty(), "{query}: a project that has Threads: {}", chosen.display());
            assert_eq!(found.facets.projects, walked.chips, "{query}: the chips offer the others as well");
        }
    }
}

/// The mark of a Thread that the person put away is asked of the Thread only when the archive is part of the question: it is a name made and a lookup for each Thread that says the words, and a question that
/// asks for the Threads of both kinds throws the answer away.
#[test]
fn the_marks_of_put_away_threads_are_asked_only_when_the_archive_is_part_of_the_question() {
    let file = std::env::current_exe().unwrap();
    let asked = Arc::new(AtomicUsize::new(0));
    let counted = asked.clone();
    let scope = Scope {
        archived: Some(Arc::new(move |_product: Product, id: &str, _at: u64| {
            counted.fetch_add(1, Ordering::Relaxed);
            id.ends_with('7')
        })),
        now: NOW,
        ..Scope::default()
    };
    let index = Index::build((0..50).map(|number| thread(number, &folder("Проект 1"), &file, "cache")).collect());
    let words = Words::parse("cache").unwrap();
    for (archive, hits, marks) in [(Archive::Included, 50, 0), (Archive::Hidden, 45, 50), (Archive::Only, 5, 50)] {
        asked.store(0, Ordering::Relaxed);
        let narrowing = Narrowing { archive, ..Narrowing::default() };
        let found = index.search_asked(&ask(&words, &narrowing, Some(&scope), 100));
        assert_eq!((found.hits.len(), asked.load(Ordering::Relaxed)), (hits, marks), "{archive:?}");
    }
}
