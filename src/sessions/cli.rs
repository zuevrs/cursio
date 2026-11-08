//! `cursio sessions`: the sessions that agents had before, as a list: a project's, or (`--all`) everything that Codex did in any
//! folder. For scripts, and to see what Cursio finds on a computer without a window. It only reads; with `--machine NAME`
//! (`main.rs` runs it there) it is the same on another computer.

use super::*;
use crate::control::Args;
use crate::zone::Zone;

const USAGE: &str = "\
usage: cursio sessions [--root DIR] [--product NAME] [--within DAYS] [--limit N] [--json]
       cursio sessions --all [--archived] [--within DAYS] [--limit N] [--json]
           the sessions that agents had before, the newest first: id, agent, folder, when, title
           --root DIR    the project whose sessions they are (the current folder by default)
           --product     one agent: claude, codex, omp or pi
           --all         the sessions of Codex in every folder, not only a project's (the others are listed by project)
           --archived    with --all: the ones that Codex has put away as well
           --within DAYS only the ones written to in the last DAYS days
           --limit N     at most N (50 by default)
           --json        one object each: id, product, cwd, at (seconds), when, title, named, archived
           --machine NAME  on another computer
";

/// How many sessions are listed when no `--limit` says.
const LISTED: usize = 50;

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
    let here = || std::env::current_dir().map_err(|error| format!("which folder is this? {error}"));
    print!("{}", list(args, &homes, SystemTime::now(), here)?);
    Ok(0)
}

/// What the command prints for these words, with the agents' folders as `homes` says, at `now`. `here` is the folder that a project
/// is the one of when none is named.
fn list(args: &[String], homes: &Homes, now: SystemTime, here: impl FnOnce() -> Result<PathBuf, String>) -> Result<String, String> {
    let args = Args::read(args, &["--json", "--all", "--archived"], &["--root", "--product", "--limit", "--within"])?;
    if let Some(word) = args.words.first() {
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
    // A width is in the cells of a terminal (a han takes two, a mark that goes on its letter none), and not in `char`s.
    let cells = |text: &str| unicode_width::UnicodeWidthStr::width(text);
    let widths: Vec<usize> = (0..4).map(|column| rows.iter().map(|row| cells(&row[column])).max().unwrap_or(0)).collect();
    let mut text = String::new();
    for row in rows {
        for (column, width) in widths.iter().enumerate() {
            text.push_str(&row[column]);
            text.push_str(&" ".repeat(width - cells(&row[column]) + 2));
        }
        text.push_str(&row[4]);
        text.push('\n');
    }
    text
}

#[cfg(test)]
mod tests {
    use super::super::codex_fixture::{Fixture, SESSIONS};
    use super::*;

    fn said(fixture: &Fixture, args: &[&str]) -> Result<String, String> {
        let args: Vec<String> = args.iter().map(|arg| arg.to_string()).collect();
        list(&args, &fixture.homes(), fixture.now, || Ok(PathBuf::from("/w/app")))
    }

    fn json_of(text: &str) -> Vec<Value> {
        serde_json::from_str(text).unwrap()
    }

    #[cfg_attr(windows, ignore = "the folder of the session is written /w/app, which is not a whole path on Windows (no drive), so the listing leaves the session out")]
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
        assert!(text.lines().any(|line| line.starts_with("x1 ") && line.ends_with("(archived)") && line.contains("codex") && line.contains("/w/app")), "{text}");
        let first = text.lines().next().unwrap();
        assert!(first.starts_with("a1 ") && first.ends_with("Widget rename"), "{first}");
        // Limited, and by how lately.
        assert_eq!(json_of(&said(&fixture, &["--all", "--json", "--limit", "2"]).unwrap()).len(), 2);
        assert_eq!(json_of(&said(&fixture, &["--all", "--json", "--within", "4"]).unwrap()).len(), 3);
    }

    #[cfg_attr(windows, ignore = "the folder of the session is written /w/app, which is not a whole path on Windows (no drive), so the listing leaves the session out")]
    #[test]
    fn without_all_it_lists_the_sessions_of_the_project_and_not_the_ones_of_other_folders() {
        let fixture = Fixture::new("cli-project");
        // The folder where it is run is the project, and `--root` says another.
        let here = json_of(&said(&fixture, &["--json"]).unwrap());
        let ids: Vec<&str> = here.iter().map(|row| row["id"].as_str().unwrap()).collect();
        assert_eq!(ids, ["a1", "a2", "a3", "a4", "a5"]);
        let crate_only = said(&fixture, &["--root", "/w/app/crate", "--json", "--product", "codex"]).unwrap();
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
