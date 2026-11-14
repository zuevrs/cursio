//! `cursio sessions --find WORDS`: the Threads in which you or an agent said the words, found through the index of what was said that the one search
//! of the window keeps (`session_index`), so that the command gives the Threads that the search gives for the same words, with the line that says
//! them. Every file is in a folder of the test's own, and what the agents wrote there is made up.

use super::*;
use crate::session_index::{self, Refreshed, Source, Words};
use serde_json::json;
use std::io::Write as _;

/// A folder that is written as a path of a Unix, as a whole path of this system: `/work/api` has no drive on Windows, and the same text with `C:` before
/// it has.
fn whole(folder: &str) -> String {
    if cfg!(windows) { format!("C:{folder}") } else { folder.to_string() }
}

/// A session of Claude Code in the folder `root`: what the person said and what the agent answered, last written at `at`.
fn claude_session(homes: &Homes, root: &str, id: &str, said: &str, answer: &str, at: SystemTime) {
    let slug: String = root.chars().map(|ch| if ch.is_ascii_alphanumeric() { ch } else { '-' }).collect();
    let dir = homes.claude.join("projects").join(slug);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(format!("{id}.jsonl"));
    let mut file = std::fs::File::create(&path).unwrap();
    for line in [
        json!({"type": "user", "cwd": root, "message": {"role": "user", "content": said}}),
        json!({"type": "assistant", "message": {"role": "assistant", "content": [{"type": "text", "text": answer}]}}),
    ] {
        writeln!(file, "{line}").unwrap();
    }
    file.set_modified(at).unwrap();
}

/// A computer with three Threads of Claude Code in three folders, the index of the words kept in its own folder, and the search of words on.
struct World {
    dir: PathBuf,
    homes: Homes,
    now: SystemTime,
    index: PathBuf,
    limit: Option<u64>,
}

impl World {
    fn new(name: &str) -> World {
        let dir = crate::atomic_file::kit::folder(name);
        let homes = Homes { claude: dir.join("claude"), codex: dir.join("codex"), omp: dir.join("omp"), pi: dir.join("pi") };
        let now = SystemTime::now();
        let day = Duration::from_secs(86_400);
        claude_session(&homes, &whole("/work/api"), "11111111-aaaa", "regenerate the lockfile please", "the lockfile is regenerated", now - day);
        claude_session(&homes, &whole("/work/docs"), "22222222-bbbb", "write the changelog", "the changelog has the release notes", now - 7 * day);
        claude_session(&homes, &whole("/work/web"), "55555555-eeee", "why is the lockfile ignored", "it is in the gitignore", now - 3 * day);
        World { index: dir.join("data").join(session_index::FILE), limit: session_index::limit_of(8), dir, homes, now }
    }
}

impl Drop for World {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn said(world: &World, args: &[&str]) -> Result<String, String> {
    let args: Vec<String> = args.iter().map(|arg| arg.to_string()).collect();
    list(&args, &world.homes, world.now, || Ok(PathBuf::from(whole("/work/api"))), || WordsAt { file: world.index.clone(), limit: world.limit })
}

fn rows_of(world: &World, args: &[&str]) -> Vec<Value> {
    serde_json::from_str(&said(world, args).unwrap()).unwrap()
}

fn ids_of(rows: &[Value]) -> Vec<&str> {
    rows.iter().map(|row| row["id"].as_str().unwrap()).collect()
}

#[test]
fn the_words_after_find_list_the_threads_that_say_them_and_the_ones_that_the_search_of_the_window_gives() {
    let world = World::new("find-lists");
    let rows = rows_of(&world, &["--find", "lockfile", "--json"]);
    // Both Threads that say it, in every folder, the newer first; the one that does not say it is not there.
    assert_eq!(ids_of(&rows), ["11111111-aaaa", "55555555-eeee"]);
    let first = &rows[0];
    assert_eq!((first["product"].as_str(), first["cwd"].as_str(), first["who"].as_str()), (Some("claude"), Some(whole("/work/api").as_str()), Some("you")));
    assert!(first["said"].as_str().unwrap().contains("the lockfile"), "{first}");
    assert!(first["title"].as_str().unwrap().contains("regenerate"), "{first}");
    assert!(first["at"].as_u64().unwrap() > 1_700_000_000);
    let when = first["when"].as_str().unwrap();
    assert!(when.len() == 16 && when.as_bytes()[4] == b'-' && when.as_bytes()[13] == b':', "{when}");

    // The window reads the same Threads into its own index, and finds in it the same ones, in the same order.
    let sources: Vec<Source> = earlier_everywhere(&world.homes, session_index::MOST_THREADS, world.now).iter().filter_map(Source::of).collect();
    let window = world.dir.join("window").join(session_index::FILE);
    let Refreshed::New(index) = session_index::refresh(&window, &sources, 8 << 20, None) else { panic!("a first read builds the index") };
    let found = index.search(&Words::parse("lockfile").unwrap(), 200);
    assert_eq!(ids_of(&rows), found.hits.iter().map(|hit| hit.id.as_str()).collect::<Vec<_>>());
    assert_eq!(first["said"].as_str(), Some(found.hits[0].sentence.as_str()), "the line that says it is the window's");
}

#[test]
fn a_message_of_the_agent_is_found_and_says_who_said_it_and_every_word_must_be_in_one_message() {
    let world = World::new("find-agent");
    // `lockfile` and `regenerated` are together only in what the agent said; the words may come as separate arguments.
    for args in [&["--find", "lockfile regenerated", "--json"][..], &["--find", "lockfile", "regenerated", "--json"], &["--find=regenerated lockfile", "--json"]] {
        let rows = rows_of(&world, args);
        assert_eq!(ids_of(&rows), ["11111111-aaaa"], "{args:?}");
        assert_eq!(rows[0]["who"].as_str(), Some("agent"), "{args:?}");
        assert!(rows[0]["said"].as_str().unwrap().contains("the lockfile is regenerated"), "{args:?}");
    }
    // Words that are in two messages and not in one are no hit, and words of no Thread say so, as the list says `no sessions`.
    assert_eq!(said(&world, &["--find", "changelog gitignore"]).unwrap(), "no Thread says these words\n");
    assert_eq!(said(&world, &["--find", "zebra"]).unwrap(), "no Thread says these words\n");
    assert_eq!(said(&world, &["--find", "zebra", "--json"]).unwrap().trim(), "[]");
}

#[test]
fn as_lines_a_thread_is_the_row_of_the_list_and_the_line_that_says_the_words() {
    let world = World::new("find-lines");
    let text = said(&world, &["--find", "lockfile"]).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 4, "a row and a line of words for each of the two Threads: {text}");
    assert!(lines[0].starts_with("11111111-aaaa ") && lines[0].contains("claude") && lines[0].contains(&whole("/work/api")), "{}", lines[0]);
    assert!(lines[0].ends_with("regenerate the lockfile please"), "the title is last in the row: {}", lines[0]);
    assert!(lines[1].starts_with("    you: ") && lines[1].contains("the lockfile"), "{}", lines[1]);
    assert!(lines[2].starts_with("55555555-eeee "), "{}", lines[2]);
    // What a file said cannot reach the terminal as a control character, in the row or in the line of words.
    let hostile = World::new("find-hostile");
    claude_session(&hostile.homes, &whole("/work/api"), "99999999-zzzz", "mind the \u{1b}[2J escape\nand the lockfile", "ok", hostile.now);
    let text = said(&hostile, &["--find", "escape"]).unwrap();
    assert!(!text.chars().any(|ch| ch.is_control() && ch != '\n'), "{text:?}");
    assert_eq!(text.lines().count(), 2, "{text:?}");
}

#[test]
fn find_with_no_words_says_so_and_so_does_a_word_that_is_too_short_to_look_for() {
    let world = World::new("find-nothing");
    for args in [&["--find"][..], &["--find", ""], &["--find", "   "], &["--find", "--json"], &["--json", "--find"], &["--find="]] {
        let error = said(&world, args).expect_err(&format!("{args:?}"));
        assert!(error.contains("--find wants the words to look for"), "{args:?}: {error}");
    }
    for args in [&["--find", "it"][..], &["--find", "a", "of"], &["--find", "?!"]] {
        let error = said(&world, args).expect_err(&format!("{args:?}"));
        assert!(error.contains("three letters or more"), "{args:?}: {error}");
    }
    // Nothing was read to say it.
    assert!(!world.index.exists(), "no Thread was read for a question that asks for nothing");
    // A word with no `--find` is still not something to ask of sessions, and the options that name another listing do not go with it.
    assert!(said(&world, &["lockfile"]).unwrap_err().contains("not something to ask of sessions"));
    for args in [&["--find", "lockfile", "--all"][..], &["--find", "lockfile", "--archived"], &["--find", "lockfile", "--root", "/w"]] {
        let error = said(&world, args).expect_err(&format!("{args:?}"));
        assert!(error.contains("every folder"), "{args:?}: {error}");
    }
}

#[test]
fn the_limit_the_agent_and_the_days_narrow_what_is_found_and_the_search_that_is_off_reads_nothing() {
    let mut world = World::new("find-narrow");
    assert_eq!(ids_of(&rows_of(&world, &["--find", "lockfile", "--json", "--limit", "1"])), ["11111111-aaaa"]);
    assert_eq!(ids_of(&rows_of(&world, &["--find", "lockfile", "--json", "--within", "2"])), ["11111111-aaaa"]);
    assert_eq!(ids_of(&rows_of(&world, &["--find", "lockfile", "--json", "--within", "5"])), ["11111111-aaaa", "55555555-eeee"]);
    assert_eq!(ids_of(&rows_of(&world, &["--find", "lockfile", "--json", "--product", "claude"])).len(), 2);
    assert_eq!(said(&world, &["--find", "lockfile", "--product", "codex"]).unwrap(), "no Thread says these words\n");
    assert!(said(&world, &["--find", "lockfile", "--limit", "0"]).unwrap_err().contains("--limit"));
    // What it read is the index of the window's own kind, saved where the window keeps its own.
    let saved = session_index::Index::load(&world.index, 8 << 20).expect("the index was saved");
    assert_eq!(saved.threads(), 3);
    // The search of words that is turned off is off here too: nothing is read, and nothing is kept.
    std::fs::remove_dir_all(world.index.parent().unwrap()).unwrap();
    world.limit = None;
    let error = said(&world, &["--find", "lockfile"]).unwrap_err();
    assert!(error.contains("is off"), "{error}");
    assert!(!world.index.exists());
}
