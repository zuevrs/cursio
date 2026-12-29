//! `cursio sessions`: the sessions that agents had before, as a list: a project's, or (`--all`) everything that Codex did in any
//! folder. For scripts, and to see what Cursio finds on a computer without a window. It only reads the agents' files; with
//! `--machine NAME` (`main.rs` runs it there) it is the same on another computer.
//!
//! `--find WORDS` is the one search of the window without the window: the Threads in which you or an agent said the words, found
//! through the same index of what was said (`session_index`), which is brought up to date first and kept where the window keeps its
//! own. When the search of words is turned off, nothing is read and nothing is kept.

use super::*;
use crate::control::Args;
use crate::session_index::{self, Hit, Index, Refreshed, Source, Who, Words};
use crate::zone::Zone;
use std::sync::Arc;

const USAGE: &str = "\
usage: cursio sessions [--root DIR] [--product NAME] [--within DAYS] [--limit N] [--json]
       cursio sessions --all [--archived] [--within DAYS] [--limit N] [--json]
       cursio sessions --find WORDS [--product NAME] [--within DAYS] [--limit N] [--json]
           the sessions that agents had before, the newest first: id, agent, folder, when, title
           --root DIR    the project whose sessions they are (the current folder by default)
           --product     one agent: claude, codex, omp or pi
           --all         the sessions of Codex in every folder, not only a project's (the others are listed by project)
           --archived    with --all: the ones that Codex has put away as well
           --find WORDS  instead, the Threads in every folder in which you or an agent said all of the words in one message (words of
                         three letters or more): the ones that the search of the window gives, each with the line that says them
           --within DAYS only the ones written to in the last DAYS days
           --limit N     at most N (50 by default)
           --json        one object each: id, product, cwd, at (seconds), when, title, named, archived
                         (with --find: id, product, cwd, at, when, title, who, said)
           --machine NAME  on another computer
";

/// How many sessions are listed when no `--limit` says.
const LISTED: usize = 50;

/// What `--find` says when it has no words to look for.
const NO_WORDS: &str = "--find wants the words to look for: words that you or an agent said in a Thread";

/// What it says when the words are too short for the search to look for them: it keeps words of three letters or more.
const TOO_SHORT: &str = "--find looks for words of three letters or more, and there is none in what was asked";

/// What it says when the search of words is turned off in the settings: then nothing is read and nothing is kept.
const SEARCH_OFF: &str = "searching the words of Threads is off: Settings, Agents turns it on (`search_threads_mb` in the settings file)";

/// What it says when another Cursio is reading the Threads just now and there is no earlier reading to look through.
const BUSY: &str = "another Cursio is reading the Threads just now: ask again in a moment";

/// What it prints when no Thread says the words, as the list says `no sessions`.
const NONE_SAY: &str = "no Thread says these words\n";

/// Where the index of the words said in Threads is kept and the most it may take, in bytes: none is the search of words turned off.
struct WordsAt {
    file: PathBuf,
    limit: Option<u64>,
}

pub fn command(args: &[String]) -> i32 {
    match run(args) {
        Ok(code) => code,
        Err(message) => {
            eprintln!("cursio: {message}");
            2
        }
    }
}

fn run(args: &[String]) -> Result<i32, String> {
    if args.iter().any(|arg| matches!(arg.as_str(), "--help" | "-h" | "help")) {
        print!("{USAGE}");
        return Ok(0);
    }
    let homes = Homes::here().ok_or("there is no home folder to look in")?;
    let here = || std::env::current_dir().map_err(|error| format!("which folder is this? {}", crate::io_words::why(&error)));
    // The window's own index of the words, and the size that the settings allow it: asked only by `--find`.
    let words = || {
        let (config, _) = crate::config::Config::load();
        WordsAt { file: session_index::path(), limit: session_index::limit_of(config.search_threads_mb()) }
    };
    print!("{}", list(args, &homes, SystemTime::now(), here, words)?);
    Ok(0)
}

/// What the command prints for these words, with the agents' folders as `homes` says, at `now`. `here` is the folder that a project
/// is the one of when none is named, and `words` says where the index of the words said in Threads is kept (only `--find` asks it).
fn list(
    args: &[String],
    homes: &Homes,
    now: SystemTime,
    here: impl FnOnce() -> Result<PathBuf, String>,
    words: impl FnOnce() -> WordsAt,
) -> Result<String, String> {
    // `--find` with nothing after it, or with only another option, has no words: `Args` would take the option for them.
    if let Some(at) = args.iter().position(|arg| arg == "--find")
        && args.get(at + 1).is_none_or(|next| next.starts_with("--"))
    {
        return Err(NO_WORDS.to_string());
    }
    let args = Args::read(args, &["--json", "--all", "--archived"], &["--root", "--product", "--limit", "--within", "--find"])?;
    // The words of `--find` are its own and the plain ones after it: `--find the lockfile` looks for both.
    let find = args.option(&["--find"]).map(|first| std::iter::once(first).chain(args.words.iter().map(String::as_str)).collect::<Vec<_>>().join(" "));
    if find.is_none()
        && let Some(word) = args.words.first()
    {
        return Err(format!("`{word}` is not something to ask of sessions\n\n{USAGE}"));
    }
    let product = match args.option(&["--product"]) {
        None => None,
        Some(name) => Some(
            Product::named(name)
                .filter(|product| product.keeps_files())
                .ok_or_else(|| format!("{name} is not an agent whose sessions are kept in files here (claude, codex, omp, pi)"))?,
        ),
    };
    let limit = match args.option(&["--limit"]) {
        None => LISTED,
        Some(text) => text.parse::<usize>().ok().filter(|count| *count > 0).ok_or("--limit wants a number, more than none")?,
    };
    let within = match args.option(&["--within"]) {
        None => None,
        Some(text) => {
            let days = text.parse::<u32>().map_err(|_| "--within wants a number of days".to_string())?;
            Some(Duration::from_secs(u64::from(days) * 86_400))
        }
    };
    if let Some(query) = find {
        if args.flag(&["--all"]) || args.flag(&["--archived"]) || args.option(&["--root"]).is_some() {
            return Err("--find looks through the Threads of every folder: --root, --all and --archived do not go with it".to_string());
        }
        let mut hits = threads_that_say(&query, homes, now, words())?;
        hits.retain(|hit| {
            product.is_none_or(|product| hit.product == product)
                && within.is_none_or(|within| now.duration_since(written(hit)).unwrap_or_default() <= within)
        });
        hits.truncate(limit);
        if args.flag(&["--json"]) {
            let rows: Vec<Value> = hits.iter().map(hit_row).collect();
            return serde_json::to_string_pretty(&rows).map(|text| text + "\n").map_err(|error| error.to_string());
        }
        return Ok(if hits.is_empty() { NONE_SAY.to_string() } else { found_table(&hits) });
    }
    let found = if args.flag(&["--all"]) {
        if product.is_some_and(|product| product != Product::Codex) {
            return Err("--all lists the sessions of Codex in every folder: the other agents' are listed by project".to_string());
        }
        if args.option(&["--root"]).is_some() {
            return Err("--all is every folder, and --root is one".to_string());
        }
        if args.flag(&["--archived"]) {
            all_codex_archived(&homes.codex, limit, within, now)
        } else {
            all_codex(&homes.codex, limit, within, now)
        }
    } else {
        if args.flag(&["--archived"]) {
            return Err("--archived goes with --all".to_string());
        }
        let root = match args.option(&["--root"]) {
            Some(root) => PathBuf::from(root),
            None => here()?,
        };
        let mut found = earlier(&root, homes, usize::MAX, now);
        found.retain(|past| {
            product.is_none_or(|product| past.product == product)
                && within.is_none_or(|within| now.duration_since(past.at).unwrap_or_default() <= within)
        });
        found.truncate(limit);
        found
    };
    if args.flag(&["--json"]) {
        let rows: Vec<Value> = found.iter().map(row).collect();
        return serde_json::to_string_pretty(&rows).map(|text| text + "\n").map_err(|error| error.to_string());
    }
    Ok(if found.is_empty() { "no sessions\n".to_string() } else { table(&found) })
}

/// When, as the wall clock here says it: `2026-10-13 09:00`.
fn when(at: SystemTime) -> String {
    let secs = at.duration_since(UNIX_EPOCH).map_or(0, |after| i64::try_from(after.as_secs()).unwrap_or(0));
    let civil = Zone::local().civil(secs);
    format!("{:04}-{:02}-{:02} {:02}:{:02}", civil.year, civil.month, civil.day, civil.hour, civil.minute)
}

/// A session as one object.
fn row(past: &Past) -> Value {
    serde_json::json!({
        "id": past.id,
        "product": past.product.key(),
        "cwd": past.cwd.to_string_lossy(),
        "at": past.at.duration_since(UNIX_EPOCH).map_or(0, |after| after.as_secs()),
        "when": when(past.at),
        "title": past.title,
        "named": past.named,
        "archived": past.archived,
    })
}

/// When the Thread of a hit was last written to.
fn written(hit: &Hit) -> SystemTime {
    UNIX_EPOCH.checked_add(Duration::from_secs(hit.at)).unwrap_or(UNIX_EPOCH)
}

/// The Threads that say the words, as the one search of the window finds them: the index of what was said is brought up to date from the
/// files of the agents (and saved where the window keeps its own), and each Thread in it that says all the words in one message is a hit,
/// the best first. The window's list also shows a Thread by its title, so a Thread that only its first ask says is a hit here and a row
/// there; the Threads are the same.
fn threads_that_say(query: &str, homes: &Homes, now: SystemTime, at: WordsAt) -> Result<Vec<Hit>, String> {
    if query.trim().is_empty() {
        return Err(NO_WORDS.to_string());
    }
    let words = Words::parse(query).ok_or(TOO_SHORT)?;
    let limit = at.limit.ok_or(SEARCH_OFF)?;
    let sources: Vec<Source> = earlier_everywhere(homes, session_index::MOST_THREADS, now).iter().filter_map(Source::of).collect();
    let saved = Index::load(&at.file, limit);
    let index = match session_index::refresh(&at.file, &sources, limit, saved.as_ref()) {
        Refreshed::New(index) => index,
        // Nothing has changed, or another Cursio is reading just now: the index that was saved is as good as can be had.
        Refreshed::Same | Refreshed::Busy => Arc::new(saved.ok_or(BUSY)?),
    };
    Ok(index.search_beyond(&words, usize::MAX, &[], &[]).hits)
}

/// Who said the words of a hit, as the output words it.
fn who_of(hit: &Hit) -> &'static str {
    match hit.who {
        Who::You => "you",
        Who::Agent => "agent",
    }
}

/// A Thread that says the words as one object: what a session is, and who said the words and the line that says them.
fn hit_row(hit: &Hit) -> Value {
    serde_json::json!({
        "id": hit.id,
        "product": hit.product.key(),
        "cwd": hit.cwd,
        "at": hit.at,
        "when": when(written(hit)),
        "title": hit.title,
        "who": who_of(hit),
        "said": hit.sentence,
    })
}

/// A folder as a person writes it, the home folder as `~` (the window's own `projects::shown`, which the headless build
/// does not have).
fn folder(path: &Path, home: Option<&Path>) -> String {
    if let Some(home) = home
        && let Ok(rest) = path.strip_prefix(home)
    {
        return if rest.as_os_str().is_empty() { "~".to_string() } else { crate::os_paths::tilde_form(rest) };
    }
    path.display().to_string()
}

/// A cell of the table with no control character in it: an id, a folder or a title is what an agent or a file said, and an escape
/// sequence in it would be run by the terminal that the table is printed to, and a line feed in it would make a row of two.
fn plain(cell: &str) -> String {
    cell.chars().map(|ch| if ch.is_control() { '?' } else { ch }).collect()
}

/// The sessions as lines: id, agent, folder, when, and the title last (it is the one that is as long as it is).
fn table(found: &[Past]) -> String {
    let home = crate::procinfo::home();
    let rows: Vec<[String; 5]> = found
        .iter()
        .map(|past| {
            let title = if past.archived { format!("{} (archived)", past.title) } else { past.title.clone() };
            [past.id.clone(), past.product.key().to_string(), folder(&past.cwd, home.as_deref()), when(past.at), title].map(|cell| plain(&cell))
        })
        .collect();
    aligned(&rows).into_iter().map(|line| line + "\n").collect()
}

/// The Threads that say the words as lines: the row that the list has for each (id, agent, folder, when, and the title last) and under it
/// the line that says the words, with who said it.
fn found_table(hits: &[Hit]) -> String {
    let home = crate::procinfo::home();
    let rows: Vec<[String; 5]> = hits
        .iter()
        .map(|hit| {
            [hit.id.clone(), hit.product.key().to_string(), folder(Path::new(&hit.cwd), home.as_deref()), when(written(hit)), hit.title.clone()]
                .map(|cell| plain(&cell))
        })
        .collect();
    let mut text = String::new();
    for (line, hit) in aligned(&rows).into_iter().zip(hits) {
        text.push_str(&line);
        text.push('\n');
        text.push_str(&format!("    {}: {}\n", who_of(hit), plain(&hit.sentence)));
    }
    text
}

/// Rows of five cells as lines: the first four padded to the widest of their column and two cells more, the last as it is (it is the one
/// that is as long as it is). A width is in the cells of a terminal (a han takes two, a mark that goes on its letter none), and not in `char`s.
fn aligned(rows: &[[String; 5]]) -> Vec<String> {
    let cells = |text: &str| unicode_width::UnicodeWidthStr::width(text);
    let widths: Vec<usize> = (0..4).map(|column| rows.iter().map(|row| cells(&row[column])).max().unwrap_or(0)).collect();
    rows.iter()
        .map(|row| {
            let mut line = String::new();
            for (column, width) in widths.iter().enumerate() {
                line.push_str(&row[column]);
                line.push_str(&" ".repeat(width - cells(&row[column]) + 2));
            }
            line.push_str(&row[4]);
            line
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::super::codex_fixture::{Fixture, PROJECT, SESSIONS, at};
    use super::*;

    fn said(fixture: &Fixture, args: &[&str]) -> Result<String, String> {
        let args: Vec<String> = args.iter().map(|arg| arg.to_string()).collect();
        // No test here looks for words (`cli/find_tests.rs` does), so the index of words is never asked where it is.
        list(&args, &fixture.homes(), fixture.now, || Ok(PathBuf::from(PROJECT)), || WordsAt { file: PathBuf::new(), limit: None })
    }

    fn json_of(text: &str) -> Vec<Value> {
        serde_json::from_str(text).unwrap()
    }

    #[test]
    fn all_lists_the_sessions_of_codex_of_every_folder_with_what_each_is_called_and_where_it_was() {
        let fixture = Fixture::new("cli-all");
        let rows = json_of(&said(&fixture, &["--all", "--json"]).unwrap());
        let want: Vec<_> = SESSIONS.iter().filter(|sess| sess.folder(fixture.database).is_some()).collect();
        assert_eq!(rows.iter().map(|row| row["id"].as_str().unwrap()).collect::<Vec<_>>(), want.iter().map(|sess| sess.id).collect::<Vec<_>>());
        for (row, sess) in rows.iter().zip(&want) {
            assert_eq!(
                (row["product"].as_str(), row["cwd"].as_str(), row["title"].as_str(), row["named"].as_bool(), row["archived"].as_bool()),
                (Some("codex"), sess.folder(fixture.database), Some(sess.title(fixture.database)), Some(sess.named(fixture.database)), Some(false)),
                "{}",
                sess.id
            );
            // `2026-10-13 09:00`, and the seconds it is since 1970 that the same moment is.
            let when = row["when"].as_str().unwrap();
            assert!(when.len() == 16 && when.as_bytes()[4] == b'-' && when.as_bytes()[13] == b':', "{when}");
            assert!(row["at"].as_u64().unwrap() > 1_700_000_000);
        }
        // As lines: the id, the agent, the folder, the time and the title last; and with the ones put away, which says so.
        let text = said(&fixture, &["--all", "--archived", "--limit", "100"]).unwrap();
        assert!(text.lines().any(|line| line.starts_with("x1 ") && line.ends_with("(archived)") && line.contains("codex") && line.contains(PROJECT)), "{text}");
        let first = text.lines().next().unwrap();
        assert!(first.starts_with("a1 ") && first.ends_with("Widget rename"), "{first}");
        // Limited, and by how lately.
        assert_eq!(json_of(&said(&fixture, &["--all", "--json", "--limit", "2"]).unwrap()).len(), 2);
        assert_eq!(json_of(&said(&fixture, &["--all", "--json", "--within", "4"]).unwrap()).len(), 3);
    }

    #[test]
    fn without_all_it_lists_the_sessions_of_the_project_and_not_the_ones_of_other_folders() {
        let fixture = Fixture::new("cli-project");
        // The folder where it is run is the project, and `--root` says another.
        let here = json_of(&said(&fixture, &["--json"]).unwrap());
        let ids: Vec<&str> = here.iter().map(|row| row["id"].as_str().unwrap()).collect();
        assert_eq!(ids, ["a1", "a2", "a3", "a4", "a5"]);
        let crate_only = said(&fixture, &["--root", at::APP_CRATE, "--json", "--product", "codex"]).unwrap();
        assert_eq!(json_of(&crate_only).iter().map(|row| row["id"].as_str().unwrap()).collect::<Vec<_>>(), ["a2"]);
        // Another agent has none here; and nothing at all is said so.
        assert_eq!(said(&fixture, &["--product", "claude"]).unwrap(), "no sessions\n");
        assert_eq!(said(&fixture, &["--root", "/nowhere"]).unwrap(), "no sessions\n");
    }

    #[test]
    fn what_cannot_be_asked_is_said_and_not_listed_as_none() {
        let fixture = Fixture::new("cli-errors");
        for (args, said_so) in [
            (&["--all", "--product", "claude"][..], "other agents"),
            (&["--archived"], "--archived goes with --all"),
            (&["--all", "--root", "/w"], "--root is one"),
            (&["--product", "emacs"], "not an agent"),
            (&["--product", "cursor-agent"], "not an agent whose sessions are kept in files"),
            (&["--limit", "0"], "--limit"),
            (&["--limit", "many"], "--limit"),
            (&["--within", "-1"], "--within"),
            (&["extra"], "not something to ask of sessions"),
            (&["--nonsense"], "not an option"),
        ] {
            let error = said(&fixture, args).expect_err(&format!("{args:?}"));
            assert!(error.contains(said_so), "{args:?}: {error}");
        }
    }

    #[test]
    fn what_a_session_file_says_of_itself_cannot_reach_the_terminal_as_a_control_character() {
        let past = Past {
            product: crate::sessions::Product::Codex,
            id: "a\u{1b}]52;c;AA==\u{7}".into(),
            title: "a\u{1b}[2Jtitle\nnext".into(),
            cwd: PathBuf::from("/w/x\u{1b}]0;t\u{7}\ny"),
            at: UNIX_EPOCH + std::time::Duration::from_secs(1_700_000_000),
            file: None,
            archived: false,
            named: false,
        };
        let text = table(&[past]);
        assert!(!text.chars().any(|ch| ch.is_control() && ch != '\n'), "{text:?}");
        assert_eq!(text.lines().count(), 1, "a newline in a folder does not make a row of its own: {text:?}");
        assert!(text.starts_with("a?]52;c;AA==?  "), "{text:?}");
        assert!(text.contains("/w/x?]0;t??y"), "{text:?}");
    }
}

#[cfg(test)]
mod text_folding_tests;

#[cfg(test)]
mod find_tests;

#[cfg(test)]
mod find_windows_tests;
