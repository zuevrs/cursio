//! The index of the words when the Threads of a window turn over: what the window does each time it looks at the sessions again (`Goto::goto_words`), run on synthetic files in a home of the test's own, whose
//! projects and Threads are named in Cyrillic, Japanese and Greek letters. The listing that the index is made of, the index that is made of it and saved (`session_index::refresh_keeping`), what a restart
//! reads back (`Index::load`), and what comes of a Thread that was added, written to, replaced, taken away or held by another program are each asked of the production functions, and the work of each is counted: in
//! the Threads that were read again (`Index::shared_with`: a Thread that the new index has from the old one was not read) and in the keys of places that were made (`os_fs::keys_made`), never timed. What each took
//! is printed for a person who looks; `CURSIO_TIMING` makes the model as big as the listing reaches into the files of one agent (`size`), which is a heavy user's history in a window (`-- --nocapture` shows the lines). Nothing
//! of this computer's own sessions is read.
//!
//! The window's own two helpers, `word_sources` (what is listed) and `Here::of` (what it may look through), are in its module (`workspace/goto.rs`), which the shape without a window does not build, and a
//! test of the index belongs to the index. They are a few calls of `sessions` and nothing else, and they are made here by the same calls, in the same order.

use crate::session_index::{self, Index, Refreshed, Words};
use crate::sessions;
use crate::testkit::scratch::Scratch;
use serde_json::json;
use std::io::Write as _;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

/// The sessions that the index of the words is made of, as the window lists them (`word_sources` of `workspace/goto.rs`): those that are over, in the folders of the Projects and the ones that Cursio began.
fn word_sources(homes: &sessions::Homes, projects: &[PathBuf], now: SystemTime) -> Vec<session_index::Source> {
    let wanted = sessions::scope::Wanted::for_projects(projects, &sessions::begun::all());
    sessions::scope::earlier_wanted_counted(&wanted, homes, session_index::MOST_THREADS, now).0.iter().filter_map(session_index::Source::of).collect()
}

/// How much the index may hold: what the window lets it by default.
fn limit() -> u64 {
    session_index::limit_of(session_index::DEFAULT_MB).unwrap()
}

/// The words that many sessions say, in the scripts that the names are in.
const TOPICS: [&str; 12] = ["загрузчик", "миграцию", "кэш", "сборку", "профиль", "ошибку", "настройки", "Έλεγχος", "διόρθωση", "ライブラリ", "résumé", "naïve"];

/// The project at `number`: in a home with a Cyrillic name, in the name of one of four scripts.
fn project_at(number: usize) -> PathBuf {
    let name = format!("{} {number:03}", ["Проект", "プロジェクト", "Έργο", "Projet été"][number % 4]);
    if cfg!(windows) { PathBuf::from(r"C:\Работа\Мои проекты").join(name) } else { PathBuf::from("/home/роман/Работа/Мои проекты").join(name) }
}

/// A word of Cyrillic letters that one session says at one time and no other does: seven letters, so that none is the beginning of another. `generation` is the writing of the file that said it. The letters are
/// those of the alphabet but `й`, which the folding of the words (the marks of a letter are left out) makes an `и`, so that two words of this kind would be one.
fn unique(project: usize, number: usize, generation: usize) -> String {
    const LETTERS: [char; 31] = ['а', 'б', 'в', 'г', 'д', 'е', 'ж', 'з', 'и', 'к', 'л', 'м', 'н', 'о', 'п', 'р', 'с', 'т', 'у', 'ф', 'х', 'ц', 'ч', 'ш', 'щ', 'ъ', 'ы', 'ь', 'э', 'ю', 'я'];
    let mut word = String::from("ун");
    let mut value = project * 1_000 + number;
    for _ in 0..4 {
        word.push(LETTERS[value % LETTERS.len()]);
        value /= LETTERS.len();
    }
    word.push(LETTERS[generation % LETTERS.len()]);
    word
}

/// What a session says: a first ask and the answer to it, what a tool printed (not words), and for each writing after the first one more ask and answer, each with the word that only that writing has. `base` is the first
/// writing's number, so that a file that is made again can say none of what it said before.
fn lines(project: usize, number: usize, base: usize, writings: usize) -> Vec<serde_json::Value> {
    let topic = TOPICS[(project * 7 + number) % TOPICS.len()];
    let first = unique(project, number, base);
    let mut lines = vec![
        json!({"type": "user", "cwd": project_at(project).to_string_lossy(), "message": {"role": "user", "content": format!("Почини {topic} в проекте номер {project}: {first}")}}),
        json!({"type": "assistant", "message": {"role": "assistant", "content": [{"type": "text", "text": format!("Готово, {topic} исправлено ({first}). 修正しました。Διορθώθηκε. Écrit à l'été, naïve façade.")}]}}),
        json!({"type": "user", "message": {"role": "user", "content": [{"type": "tool_result", "tool_use_id": "t1", "content": format!("ВЫВОДИНСТРУМЕНТА {topic}")}]}}),
    ];
    for writing in 1..=writings {
        let word = unique(project, number, base + writing);
        lines.push(json!({"type": "user", "message": {"role": "user", "content": format!("Ещё раз про {topic} номер {writing}: {word}")}}));
        lines.push(json!({"type": "assistant", "message": {"role": "assistant", "content": [{"type": "text", "text": format!("Понял, {topic}: {word}. Сделано {writing} раз.")}]}}));
    }
    lines
}

/// The home of a person who has `projects` projects with `each` sessions of Claude Code in each, in a folder of the test's own that goes away with the test.
struct World {
    _scratch: Scratch,
    homes: sessions::Homes,
    projects: Vec<PathBuf>,
    index_at: PathBuf,
    each: usize,
}

fn id_of(project: usize, number: usize) -> String {
    format!("{project:04x}{number:04x}-0000-4000-8000-000000000000")
}

impl World {
    fn new(tag: &str, projects: usize, each: usize) -> World {
        let scratch = Scratch::new(tag);
        let dir = scratch.create().to_path_buf();
        let homes = sessions::Homes { claude: dir.join("claude"), codex: dir.join("codex"), omp: dir.join("omp"), pi: dir.join("pi") };
        let world = World { index_at: dir.join("data").join(session_index::FILE), _scratch: scratch, homes, projects: (0..projects).map(project_at).collect(), each };
        for project in 0..projects {
            for number in 0..each {
                world.write(project, number, 0, 0);
            }
        }
        world
    }

    fn total(&self) -> usize {
        self.projects.len() * self.each
    }

    fn path(&self, project: usize, number: usize) -> PathBuf {
        self.homes.claude.join("projects").join(crate::vendors::claude::project_folder(&project_at(project))).join(format!("{}.jsonl", id_of(project, number)))
    }

    /// The file of the session, made again with `writings` more asks after the first, as old as the session's place in the history says (an hour and more, the newest first).
    fn write(&self, project: usize, number: usize, base: usize, writings: usize) {
        let path = self.path(project, number);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let mut file = std::fs::File::create(&path).unwrap();
        for line in lines(project, number, base, writings) {
            writeln!(file, "{line}").unwrap();
        }
        file.set_modified(SystemTime::now() - Duration::from_secs(3_600 + (project * self.each + number) as u64 * 7)).unwrap();
    }

    /// The sessions that the window lists, as the read that goes on out of its way lists them.
    fn sources(&self) -> Vec<session_index::Source> {
        word_sources(&self.homes, &self.projects, SystemTime::now())
    }

    /// What this window may look through, as the window makes it of where the read found the Threads (`Here::of` and `Goto::words_scope` of `workspace/goto.rs`): the folder that each agent keeps its Threads in, the
    /// places of each project, and the Threads that Cursio began.
    fn scope(&self) -> session_index::Scope {
        use sessions::Product;
        let accounts = vec![(Product::Claude, self.homes.claude.clone()), (Product::Codex, self.homes.codex.clone()), (Product::Omp, self.homes.omp.clone()), (Product::Pi, self.homes.pi.clone())];
        let projects = self.projects.iter().map(|root| (root.clone(), sessions::project_roots(root))).collect();
        let begun = sessions::begun::all().into_iter().map(|kept| (kept.agent, kept.id)).collect();
        session_index::Scope { accounts, projects, fenced: true, begun, archived: None, now: 0 }
    }

    /// The index as a window with none reads it for the first time.
    fn cold(&self) -> (Vec<session_index::Source>, Arc<Index>) {
        let sources = self.sources();
        assert_eq!(sources.len(), self.total(), "every session of every project is listed (a listing reaches no further than the newest 800 files of an agent, so a model of one agent is no bigger than that)");
        let Refreshed::New(index) = session_index::refresh_keeping(&self.index_at, &sources, limit(), None) else { panic!("a first read builds the index") };
        assert_eq!(index.threads(), self.total());
        (sources, index)
    }
}

/// What the file of the index is: its size and when it was written. A look that finds nothing changed leaves both as they were.
fn saved_as(world: &World) -> (u64, SystemTime) {
    let meta = std::fs::metadata(&world.index_at).unwrap();
    (meta.len(), meta.modified().unwrap())
}

/// What `work` took and how many keys of places it made, printed.
fn counted<T>(what: &str, work: impl FnOnce() -> T) -> (T, Duration, usize) {
    let (before, began) = (crate::os_fs::keys_made(), Instant::now());
    let out = work();
    let (took, keys) = (began.elapsed(), crate::os_fs::keys_made() - before);
    println!("TIMING turnover, {what}: {took:?}, {keys} keys of places");
    (out, took, keys)
}

/// The ids of the Threads that say the word, as the search asks the index (all of them, not the few that are shown).
fn found_ids(index: &Index, scope: Option<&session_index::Scope>, query: &str) -> Vec<String> {
    let words = Words::parse(query).expect("a word that is worth asking");
    let narrowing = session_index::Narrowing::default();
    let found = index.search_asked(&session_index::Ask { words: &words, most: 100_000, titled: &[], carried: &[], narrowing: &narrowing, scope });
    let mut ids: Vec<String> = found.hits.iter().map(|hit| hit.id.clone()).collect();
    ids.sort();
    ids
}

/// The size of the model: a plain run is small and quick, and the heavy user's history is asked for by `CURSIO_TIMING`. A listing reaches into the newest 800 files of an agent (`MOST_FILES` of `sessions.rs`) and
/// no further, and the model is the files of one agent (Claude Code): a heavy one is 39 projects of 20 sessions (780, with room for the two that come in a turnover), because one of 3,000 sessions is listed in part
/// (800) and no turnover of it could be counted against what was written.
fn size() -> (usize, usize) {
    if std::env::var_os("CURSIO_TIMING").is_some() { (39, 20) } else { (12, 20) }
}

/// A first read, a look again at the same files, and a restart: the first reads every file, the next reads none and says so (`Refreshed::Same`), and the restart reads back the file that was saved, finds what the index
/// that made it finds, and reads no session file either.
#[test]
fn a_look_at_files_that_did_not_change_reads_none_of_them_and_a_restart_reads_back_what_was_saved() {
    let (projects, each) = size();
    let world = World::new("turnover-same", projects, each);
    let total = world.total();
    let (sources, cold) = counted("listing and first read", || world.cold()).0;
    let (scope, _, _) = counted("places of the projects (the places of `Here::of`)", || world.scope());
    assert_eq!(scope.projects.len(), projects);
    assert!(std::fs::metadata(&world.index_at).unwrap().len() > 0, "the index was saved");
    // Each session is found by the word that only it says, and no other is.
    let samples = [(0, 0), (projects / 2, each / 2), (projects - 1, each - 1)];
    for (project, number) in samples {
        let word = unique(project, number, 0);
        assert_eq!(found_ids(&cold, Some(&scope), &word), [id_of(project, number)], "{word}");
    }
    // What a tool printed is not words.
    assert!(found_ids(&cold, Some(&scope), "ВЫВОДИНСТРУМЕНТА").is_empty());
    // The ask that every session begins with finds all of them, and the words are found through the places of the projects as the window has them.
    let (everyone, _, keys) = counted("one search over all Threads", || found_ids(&cold, Some(&scope), "Почини"));
    assert_eq!(everyone.len(), total);
    if cfg!(windows) {
        // The places once, and the folder of each project once for the Threads in it and once for the project that it is filed under: the Threads are many, and no place is asked for each of them.
        let places: usize = scope.projects.iter().map(|(_, places)| places.len()).sum();
        assert_eq!(keys, places + 2 * projects, "{keys} keys for {total} Threads in {projects} projects against {places} places");
    }

    // The same files again: the listing is the same, and nothing is read or written.
    let (again, listing, _) = counted("listing again", || world.sources());
    assert_eq!(again, sources, "the same sessions are listed, read from what the first listing kept of their heads");
    let saved = saved_as(&world);
    let (refreshed, same_took, _) = counted("look again at the same files", || session_index::refresh_keeping(&world.index_at, &again, limit(), Some(&*cold)));
    assert!(matches!(refreshed, Refreshed::Same), "{refreshed:?}");
    assert_eq!(saved_as(&world), saved, "a look that found nothing changed wrote nothing");
    println!("TIMING turnover, {total} Threads: listing {listing:?} and look {same_took:?} when nothing changed");

    // A restart: the window reads the file that was saved before it looks at any session, and finds the same.
    let (loaded, _, _) = counted("restart: read back the saved index", || Index::load(&world.index_at, limit()));
    let loaded = loaded.expect("the index that was saved is read back");
    assert_eq!((loaded.threads(), loaded.messages()), (cold.threads(), cold.messages()));
    assert_eq!(loaded.shared_with(&cold), 0, "what was read back is not what was in memory");
    for query in ["Почини", "Écrit", "Διορθώθηκε", "修正しました"] {
        assert_eq!(found_ids(&loaded, Some(&scope), query), found_ids(&cold, Some(&scope), query), "{query}");
    }
    let (refreshed, _, _) = counted("look at the same files after a restart", || session_index::refresh_keeping(&world.index_at, &again, limit(), Some(&loaded)));
    assert!(matches!(refreshed, Refreshed::Same), "{refreshed:?}");
    assert_eq!(saved_as(&world), saved, "and after a restart as well");
    // And with nothing in memory (a read that began before the saved index was read back): the file at the path is what is compared with.
    let (refreshed, _, _) = counted("look at the same files with only the saved index", || session_index::refresh_keeping(&world.index_at, &again, limit(), None));
    assert!(matches!(refreshed, Refreshed::Same), "{refreshed:?}");
    assert_eq!(saved_as(&world), saved, "and with only the saved index");
    let (_, dropped, _) = counted(&format!("the index of {total} Threads is let go of"), move || drop(cold));
    println!("TIMING turnover, {total} Threads: an index is let go of in {dropped:?}");
}

/// A turnover that brings some changes: a few sessions written to, two that are new and two that are gone read exactly those, and the index that comes of it is what a window that had read the new files only would
/// have: the words that were said later are found, the words of what is gone are not, and every other Thread is the very Thread that the index had (none was read again). Then every file is made again: all are read, and
/// none of what they said before is found.
#[test]
fn a_turnover_that_changed_a_few_sessions_reads_those_and_no_other_and_leaves_no_stale_word() {
    let (projects, each) = size();
    let world = World::new("turnover-changes", projects, each);
    let total = world.total();
    let (_, cold) = world.cold();
    let scope = world.scope();

    // Three sessions are written to, two are new (the project in front has two more), and two are gone.
    let changed = [(0, 1), (projects / 2, 3), (projects - 1, each - 2)];
    for (project, number) in changed {
        world.write(project, number, 0, 1);
    }
    let new = [(0, each), (0, each + 1)];
    for (project, number) in new {
        world.write(project, number, 0, 0);
    }
    let gone = [(1, 2), (projects - 1, 0)];
    for (project, number) in gone {
        std::fs::remove_file(world.path(project, number)).unwrap();
    }
    let sources = world.sources();
    assert_eq!(sources.len(), total, "two came and two went");
    let (refreshed, took, _) = counted("incremental turnover: 3 written to, 2 new, 2 gone", || session_index::refresh_keeping(&world.index_at, &sources, limit(), Some(&*cold)));
    let Refreshed::New(next) = refreshed else { panic!("a turnover that changed Threads has a new index: {refreshed:?}") };
    let written = saved_as(&world).0;
    assert_eq!(next.threads(), total);
    let read_again = next.threads() - next.shared_with(&cold);
    assert_eq!(read_again, changed.len() + new.len(), "the three that were written to and the two that came were read, and no other");
    for (project, number) in changed {
        assert_eq!(found_ids(&next, Some(&scope), &unique(project, number, 1)), [id_of(project, number)], "what was said later is found");
        assert_eq!(found_ids(&next, Some(&scope), &unique(project, number, 0)), [id_of(project, number)], "and what was said before");
    }
    for (project, number) in new {
        assert_eq!(found_ids(&next, Some(&scope), &unique(project, number, 0)), [id_of(project, number)], "a new session is found");
    }
    for (project, number) in gone {
        assert!(found_ids(&next, Some(&scope), &unique(project, number, 0)).is_empty(), "what a session that is gone said is not found");
        assert!(!sources.iter().any(|source| source.id == id_of(project, number)));
    }
    let loaded = Index::load(&world.index_at, limit()).expect("the new index was saved");
    assert_eq!(loaded.threads(), total, "and what was saved is the new index");
    assert_eq!(found_ids(&loaded, Some(&scope), &unique(0, each, 0)), [id_of(0, each)]);
    let (refreshed, _, _) = counted("look again after the turnover", || session_index::refresh_keeping(&world.index_at, &sources, limit(), Some(&*next)));
    assert!(matches!(refreshed, Refreshed::Same), "{refreshed:?}");
    println!("TIMING turnover, {total} Threads: {read_again} read of {total}, the turnover took {took:?}, and the file of the index, {written} bytes, was written whole for them");

    // A session that is taken away after the read is not shown by a search that still holds the old index: a hit is made only while its file is there.
    let (project, number) = (projects / 3, each / 3);
    assert_eq!(found_ids(&next, Some(&scope), &unique(project, number, 0)), [id_of(project, number)]);
    std::fs::remove_file(world.path(project, number)).unwrap();
    assert!(found_ids(&next, Some(&scope), &unique(project, number, 0)).is_empty(), "a Thread whose file is gone is not a hit");
    assert_eq!(next.threads(), total, "the index still holds it until the next look");
    let sources = world.sources();
    let Refreshed::New(after) = session_index::refresh_keeping(&world.index_at, &sources, limit(), Some(&*next)) else { panic!("the Thread that was taken away leaves the index") };
    assert_eq!((after.threads(), after.threads() - after.shared_with(&next)), (total - 1, 0), "and then it is gone, and nothing was read");

    // Every file is made again, with other words: all are read, and nothing of what they said before is found.
    for project in 0..projects {
        for number in 0..each + 2 {
            if std::fs::metadata(world.path(project, number)).is_ok() {
                world.write(project, number, 8, 0);
            }
        }
    }
    let sources = world.sources();
    let (refreshed, took, _) = counted("replacement of every file", || session_index::refresh_keeping(&world.index_at, &sources, limit(), Some(&*after)));
    let Refreshed::New(replaced) = refreshed else { panic!("{refreshed:?}") };
    assert_eq!((replaced.threads(), replaced.shared_with(&after)), (total - 1, 0), "every Thread was read again");
    println!("TIMING turnover, {} Threads: every one read again, the turnover took {took:?}", total - 1);
    for (project, number) in [(0, 0), (projects / 2, each / 2), (projects - 1, each - 1)] {
        assert!(found_ids(&replaced, Some(&scope), &unique(project, number, 0)).is_empty(), "what a file said before it was made again is not found");
        assert_eq!(found_ids(&replaced, Some(&scope), &unique(project, number, 8)), [id_of(project, number)], "what it says now is");
    }
}

/// An index file that cannot be read back (cut short, or not an index at all) is no index: the next turnover builds it again from the sessions, and what it saves is read back.
#[test]
fn an_index_file_that_cannot_be_read_back_is_built_again_from_the_sessions_and_saved_whole() {
    let (projects, each) = size();
    let world = World::new("turnover-corrupt", projects, each);
    let total = world.total();
    let (sources, cold) = world.cold();
    let saved = std::fs::read(&world.index_at).unwrap();
    for (what, bytes) in [("cut short", saved[..saved.len() / 2].to_vec()), ("not an index", b"not an index at all, but the size of a few words".to_vec()), ("empty", Vec::new())] {
        std::fs::write(&world.index_at, bytes).unwrap();
        assert!(Index::load(&world.index_at, limit()).is_none(), "{what}: it is no index");
        let (refreshed, _, _) = counted(&format!("rebuild after a saved index that is {what}"), || session_index::refresh_keeping(&world.index_at, &sources, limit(), None));
        let Refreshed::New(rebuilt) = refreshed else { panic!("{what}: a read with no index to compare with builds one: {refreshed:?}") };
        assert_eq!((rebuilt.threads(), rebuilt.messages()), (total, cold.messages()), "{what}");
        let back = Index::load(&world.index_at, limit()).unwrap_or_else(|| panic!("{what}: what was saved is read back"));
        assert_eq!(back.threads(), total, "{what}");
    }
}

/// A file that another program holds so that none may read it (a scan of the files, a program that opened it for itself): the Thread that the index had of it stays as it was and is not lost, also for a window that
/// begins while it is held (the index that was saved has it), and the next turnover that finds the file free reads it and no other. With no index to keep, the Thread is missing from the one that is made, and comes
/// with the next turnover, which is the window's own look again.
#[cfg(windows)]
#[test]
fn windows_keeps_the_thread_of_a_file_that_is_held_and_reads_it_when_it_is_let_go() {
    use std::os::windows::fs::OpenOptionsExt as _;
    let world = World::new("turnover-held", 3, 5);
    let total = world.total();
    let (_, cold) = world.cold();
    let scope = world.scope();
    let (project, number) = (1, 2);
    world.write(project, number, 0, 1);
    // Held so that nobody else may open it, for reading either.
    let held = std::fs::OpenOptions::new().read(true).share_mode(0).open(world.path(project, number)).unwrap();
    assert!(std::fs::read(world.path(project, number)).is_err(), "the file cannot be read while it is held");
    let sources = world.sources();
    assert_eq!(sources.len(), total - 1, "the head of a file that is held cannot be read, and the session is not listed");
    let (refreshed, _, _) = counted("turnover while a file that changed is held", || session_index::refresh_keeping(&world.index_at, &sources, limit(), Some(&*cold)));
    assert!(matches!(refreshed, Refreshed::Same), "the Thread is kept as it was, and nothing else changed: {refreshed:?}");
    assert_eq!(found_ids(&cold, Some(&scope), &unique(project, number, 0)), [id_of(project, number)], "the Thread is not lost");
    // A window that begins while the file is held has the index that was saved: the Thread is in it.
    let (refreshed, _, _) = counted("first read while a file is held, with the index that was saved", || session_index::refresh_keeping(&world.index_at, &sources, limit(), None));
    assert!(matches!(refreshed, Refreshed::Same), "{refreshed:?}");
    // With no index that was saved, the Thread has nothing to be kept from.
    std::fs::remove_file(&world.index_at).unwrap();
    let (refreshed, _, _) = counted("first read while a file is held, with no index", || session_index::refresh_keeping(&world.index_at, &sources, limit(), None));
    let Refreshed::New(without) = refreshed else { panic!("an index is made of the files that can be read: {refreshed:?}") };
    assert_eq!(without.threads(), total - 1);
    drop(held);
    // The file is let go of: the next look reads it, and no other, and the words that were said while it was held are found.
    let sources = world.sources();
    assert_eq!(sources.len(), total);
    let (refreshed, _, _) = counted("turnover after the file is let go", || session_index::refresh_keeping(&world.index_at, &sources, limit(), Some(&*without)));
    let Refreshed::New(next) = refreshed else { panic!("the file that was held is read now: {refreshed:?}") };
    assert_eq!((next.threads(), next.threads() - next.shared_with(&without)), (total, 1), "the one file that was held was read");
    assert_eq!(found_ids(&next, Some(&scope), &unique(project, number, 1)), [id_of(project, number)], "what was said while it was held is found");
}

/// The file of the saved index that another program holds when a turnover saves (a scan of the file that was just written, a copy of the folder that a backup makes): the save waits for it a moment and gives up, the window
/// has the index that the turnover made all the same (it is only an index: what is lost is the work again at the next start), the file that was there is as it was and whole, and the next turnover that finds something
/// changed saves, with what the one before it said as well. Unix lets a program take a file that another has open, and has none of this.
#[cfg(windows)]
#[test]
fn windows_gives_the_window_the_new_index_when_the_saved_one_is_held_and_saves_it_when_it_is_let_go() {
    use std::os::windows::fs::OpenOptionsExt as _;
    let world = World::new("turnover-index-held", 3, 5);
    let total = world.total();
    let (_, cold) = world.cold();
    let scope = world.scope();
    let before = saved_as(&world);
    world.write(1, 2, 0, 1);
    let sources = world.sources();
    let held = std::fs::OpenOptions::new().read(true).share_mode(0).open(&world.index_at).unwrap();
    let (refreshed, _, _) = counted("turnover while the file of the saved index is held", || session_index::refresh_keeping(&world.index_at, &sources, limit(), Some(&*cold)));
    let Refreshed::New(next) = refreshed else { panic!("the window has the index that the turnover made, saved or not: {refreshed:?}") };
    assert_eq!((next.threads(), next.threads() - next.shared_with(&cold)), (total, 1), "the one file that was written to was read, and no other");
    assert_eq!(found_ids(&next, Some(&scope), &unique(1, 2, 1)), [id_of(1, 2)], "what it says now is found");
    drop(held);
    assert_eq!(saved_as(&world), before, "nothing was written over the file that was there");
    let saved = Index::load(&world.index_at, limit()).expect("the file that was there is a whole index");
    assert_eq!(saved.threads(), total);
    assert!(found_ids(&saved, Some(&scope), &unique(1, 2, 1)).is_empty(), "and it has none of what was said since");
    // The file is let go of: the next turnover that finds a change saves, and the file has what the one that could not save found as well.
    world.write(2, 4, 0, 1);
    let sources = world.sources();
    let (refreshed, _, _) = counted("turnover after the file of the saved index is let go", || session_index::refresh_keeping(&world.index_at, &sources, limit(), Some(&*next)));
    let Refreshed::New(after) = refreshed else { panic!("{refreshed:?}") };
    assert_eq!((after.threads(), after.threads() - after.shared_with(&next)), (total, 1), "the one file that was written to since was read, and no other");
    let saved = Index::load(&world.index_at, limit()).expect("the index was saved");
    assert_eq!(found_ids(&saved, Some(&scope), &unique(1, 2, 1)), [id_of(1, 2)], "what the turnover that could not save found is in the file now");
    assert_eq!(found_ids(&saved, Some(&scope), &unique(2, 4, 1)), [id_of(2, 4)], "and what the one that saved found");
}

/// The index at the size of a heavy user's history, which is in memory (no file is made of it): what building it, saving it, reading it back and letting go of the one that a turnover replaces cost, and that
/// what is read back is what was saved. A plain run is a small one; `CURSIO_TIMING` asks for twelve thousand Threads of twenty messages, about what a window may hold (64 MiB).
#[test]
fn an_index_of_a_heavy_users_history_is_built_saved_read_back_and_let_go_of_whole() {
    let (threads, messages): (usize, usize) = if std::env::var_os("CURSIO_TIMING").is_some() { (12_000, 20) } else { (600, 12) };
    let file = std::env::current_exe().unwrap();
    let mut seed = 0x9e37_79b9_7f4a_7c15_u64;
    let mut next = move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    // Words of the four scripts: fifty thousand of them can be said, and most of what is said is of the two thousand that everyone says, as it is in a history.
    let syllables = ["ка", "ло", "ми", "ре", "ту", "на", "ши", "ко", "ρα", "νο", "τε", "ή", "ごう", "ライ", "été", "çà"];
    let word = |number: u64| -> String { (0..4).map(|at| syllables[((number >> (at * 4)) & 15) as usize]).collect::<String>() };
    let records: Vec<Arc<session_index::Record>> = (0..threads)
        .map(|at| {
            let said: Vec<session_index::Said> = (0..messages)
                .map(|place| {
                    let text: Vec<String> = (0..12)
                        .map(|_| {
                            let number = next() % 50_000;
                            word(if next().is_multiple_of(4) { number } else { number % 2_000 })
                        })
                        .collect();
                    session_index::Said { who: if place.is_multiple_of(2) { session_index::Who::You } else { session_index::Who::Agent }, at: None, text: text.join(" ").into() }
                })
                .collect();
            Arc::new(session_index::Record {
                product: sessions::Product::Claude,
                id: format!("t{at:06}"),
                cwd: project_at(at % 60).to_string_lossy().into_owned(),
                title: String::new(),
                at: 1_800_000_000 - at as u64,
                file: file.clone(),
                len: 1,
                stamp: 1,
                messages: said,
            })
        })
        .collect();
    let (built, building, _) = counted(&format!("build {threads} Threads of {messages} messages"), || Index::build(records.clone()));
    assert_eq!((built.threads(), built.messages()), (threads, threads * messages));
    let scratch = Scratch::new("turnover-size");
    let path = scratch.create().join(session_index::FILE);
    let saved = counted("save", || built.save(&path)).0;
    saved.expect("the index is saved");
    let size = std::fs::metadata(&path).unwrap().len();
    println!("TIMING turnover, the index of {threads} Threads is {size} bytes in its file, at a cost of {} against the {} that a window lets it have", built.cost(), limit());
    assert!(size <= limit(), "the model is no more than a window lets an index hold: {size} bytes");
    let (loaded, loading, _) = counted(&format!("read back {size} bytes"), || Index::load(&path, limit()));
    let loaded = loaded.expect("what was saved is read back");
    assert_eq!((loaded.threads(), loaded.messages()), (built.threads(), built.messages()));
    // One of the words that everyone says, of Cyrillic syllables only.
    let probe = word(0x0112);
    let (a, b) = (found_ids(&built, None, &probe), found_ids(&loaded, None, &probe));
    assert!(!a.is_empty() && a == b, "{probe}: {} and {}", a.len(), b.len());
    // What a turnover replaces was freed by the window before (`drop`), and is now sent to the thread that frees (`let_go`, which the read of the Threads makes ready before it begins): the window's own time is
    // what it takes to hand it over.
    session_index::let_go_ready();
    let (_, dropped, _) = counted("let go of the index that a turnover replaces, by dropping it here", move || drop(built));
    let (handed, handing, _) = counted("let go of the same in the way of the window, by `let_go`", move || session_index::let_go([Some(Arc::new(loaded))]));
    let freeing = Instant::now();
    match handed {
        Some(gone) => gone.recv().expect("the thread that frees says when the index is gone"),
        None => assert!(threads * messages < session_index::LET_GO_FROM, "an index of {} messages is freed here only when it is small", threads * messages),
    }
    println!(
        "TIMING turnover, {threads} Threads of {messages} messages: build {building:?}, read back {loading:?}, freed in the window's thread {dropped:?} before, {handing:?} now (the thread that frees was done {:?} after)",
        freeing.elapsed()
    );
}

/// What a turnover replaced is let go of by the thread that frees when it is big (so that the window does not free the blocks of every message and word of a heavy user's history while it draws), and here when it is small;
/// and none of what was given is kept by it: when the thread says that it is done, no holder of the index is left.
#[test]
fn an_index_that_a_turnover_replaced_is_let_go_of_by_the_thread_that_frees_when_it_is_big() {
    let file = std::env::current_exe().unwrap();
    let record = |at: usize, messages: usize| {
        let said = (0..messages).map(|place| session_index::Said { who: session_index::Who::You, at: None, text: format!("слово {place}").into() }).collect();
        Arc::new(session_index::Record { product: sessions::Product::Claude, id: format!("t{at:04}"), cwd: String::new(), title: String::new(), at: at as u64, file: file.clone(), len: 1, stamp: 1, messages: said })
    };
    // The window holds the index, and so does the read that compared with it.
    let big = Arc::new(Index::build((0..100).map(|at| record(at, session_index::LET_GO_FROM / 100)).collect()));
    assert_eq!(big.messages(), session_index::LET_GO_FROM);
    let weak = Arc::downgrade(&big);
    let gone = session_index::let_go([Some(big.clone()), Some(big), None]).expect("a big index is let go of by the thread that frees");
    gone.recv().expect("the thread says when it is done");
    assert!(weak.upgrade().is_none(), "no holder of it is left");

    let small = Arc::new(Index::build(vec![record(0, 3)]));
    let weak = Arc::downgrade(&small);
    assert!(session_index::let_go([Some(small), None]).is_none(), "a small index is not worth handing over");
    assert!(weak.upgrade().is_none(), "and is freed at once");
    assert!(session_index::let_go([None, None]).is_none(), "nothing to let go of is nothing to hand over either");
}
