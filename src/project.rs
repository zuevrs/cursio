//! `cursio project`: what an agent may read of a project through Cursio's tools: what a folder of it has, a search of its
//! files by name, and the text of one file. The project is the one a PANE is in (`--pane`: the nearest folder up from the
//! pane's own that has a `.git`), or this folder's.
//!
//! What is listed is what a person would see in the file tree: the files that git tracks and those that it does not
//! track yet and does not ignore (`git ls-files`, so `.gitignore` counts), with `.git`, `node_modules` and `target` left
//! out whatever the ignore files say; a folder that is no repository is walked instead (`disk::index`). A path is from
//! the project's root. It stays inside it: `..` is refused before the disk is asked, and a link that leads out is not
//! followed, so that an agent that was given the tool for one project does not read the next one's files with it. The
//! home folder and the root of the disk are never a project. What is read is capped (200 KB a time), a binary file is
//! not read, and what a file said is not kept or logged here.

use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Component, Path, PathBuf};

pub const USAGE: &str = "\
usage: cursio project [--pane PANE] [--json] [--machine NAME] VERB ...

  root                        the folder of the project that the pane is in
  files [PATH] [--find NAME] [--limit N]
                              what a folder of the project has (its root by default), or with --find the files that have
                              NAME in their names or paths, the closest first; what .gitignore leaves out is not shown,
                              nor are .git, node_modules and target
  read PATH [--from LINE] [--to LINE]
                              the text of a file of the project, up to 200000 bytes of it, from a line to a line

--pane is a pane of the window (a number or a name from `cursio ps`): the project it is in; without it, this folder's.
A path is from the project's root, and stays inside it: `..` and links that lead out are refused. A file that is not
text is not read. --json says it as JSON.
";

/// What is never listed, whatever the ignore files say: it is what a build or an install made.
const NEVER: &[&str] = &[".git", "node_modules", "target", ".DS_Store"];
/// How many entries are listed when no limit is given, and the most that may be asked for.
pub const LISTED: usize = 200;
pub const LISTED_MOST: usize = 1000;
/// The most bytes of a file that one read gives back.
pub const READ_MOST: usize = 200_000;
/// The biggest file that is looked into at all.
const FILE_MOST: u64 = 16 << 20;
/// How long a search may be.
const QUERY_MOST: usize = 200;

// ---- the project ------------------------------------------------------------------------------------------------------

/// The project of a pane, or this folder's: the nearest folder up that has a `.git`.
pub fn root_for(pane: Option<&str>) -> Result<PathBuf, String> {
    let folder = match pane {
        Some(wanted) => folder_of(wanted)?,
        None => std::env::current_dir().map_err(|error| format!("where is this? ({error})"))?,
    };
    let root = crate::disk::root_of(&folder);
    not_everything(&root, crate::procinfo::home().as_deref())?;
    Ok(root)
}

/// The folder a pane of the session server is in.
fn folder_of(wanted: &str) -> Result<PathBuf, String> {
    let mut line = crate::control::connect_to(None, false)?;
    let panes = crate::control::panes_of(&mut line)?;
    let pane = crate::control::find(&panes, wanted)?;
    match pane.cwd.as_deref().filter(|cwd| !cwd.is_empty()) {
        Some(cwd) => Ok(PathBuf::from(cwd)),
        None => Err(format!("pane {} has no folder that is known", pane.id)),
    }
}

/// The home folder and the root of the disk are not projects: everything the person has would be "in" one.
fn not_everything(root: &Path, home: Option<&Path>) -> Result<(), String> {
    let same = |other: &Path| root.canonicalize().ok().is_some_and(|root| Some(root) == other.canonicalize().ok());
    if root == Path::new("/") || home.is_some_and(same) {
        return Err(format!("{} is not a project (it is the whole of a disk or of a home): open the folder of one", root.display()));
    }
    Ok(())
}

/// A path that the project has, as the disk has it: from the project's root or an absolute one that is inside it, with no
/// `..` in it, and not leading out by a link.
pub fn inside(root: &Path, path: &str) -> Result<PathBuf, String> {
    if path.is_empty() {
        return Err("the path is empty".to_string());
    }
    if path.chars().any(char::is_control) {
        return Err("the path has a character in it that no file name has".to_string());
    }
    let root = root.canonicalize().map_err(|error| format!("the project's folder cannot be read: {error}"))?;
    let given = Path::new(path);
    if given.components().any(|part| part == Component::ParentDir) {
        return Err(format!("{path} goes up with `..`: give the path from the project's root"));
    }
    let wanted = if given.is_absolute() { given.to_path_buf() } else { root.join(given) };
    let real = wanted.canonicalize().map_err(|error| match error.kind() {
        std::io::ErrorKind::NotFound => format!("{path} is not in the project"),
        _ => format!("{path} cannot be read: {error}"),
    })?;
    if real.starts_with(&root) {
        Ok(real)
    } else {
        Err(format!("{path} is outside the project: only the project's own files are read (a link that leads out is not followed)"))
    }
}

/// A path as the listing writes it: from the project's root, with `/`, with no `./` or trailing `/`.
fn listed_path(root: &Path, real: &Path) -> String {
    let relative = real.strip_prefix(root.canonicalize().as_deref().unwrap_or(root)).unwrap_or(real);
    relative.components().filter_map(|part| part.as_os_str().to_str()).collect::<Vec<_>>().join("/")
}

// ---- what is listed ---------------------------------------------------------------------------------------------------

fn left_out(path: &str) -> bool {
    path.split('/').any(|part| NEVER.contains(&part))
}

/// Every file of the project, from its root, sorted: what git lists (tracked, and new and not ignored), else what a walk
/// finds. A file that git lists and that is gone from the folder is not one.
pub fn files_of(root: &Path) -> Vec<String> {
    let from_git = root
        .join(".git")
        .exists()
        .then(|| crate::disk::ask_git(root, &["ls-files", "-z", "--cached", "--others", "--exclude-standard"]).ok())
        .flatten()
        .map(|bytes| {
            let names = bytes.split(|byte| *byte == 0).filter(|name| !name.is_empty());
            names.map(|name| String::from_utf8_lossy(name).into_owned()).collect::<Vec<String>>()
        });
    let mut files = from_git.unwrap_or_else(|| crate::disk::index(root));
    files.retain(|path| !path.ends_with('/') && !left_out(path) && std::fs::symlink_metadata(root.join(path)).is_ok());
    files.sort_unstable();
    files.dedup();
    files
}

/// One entry of a folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    pub dir: bool,
}

/// What `dir` (from the root, `""` for the root itself) has directly: the folders first, then the files, each by name.
pub fn entries_in(files: &[String], dir: &str) -> Vec<Entry> {
    let prefix = if dir.is_empty() { String::new() } else { format!("{dir}/") };
    let mut seen: BTreeMap<String, bool> = BTreeMap::new();
    for file in files {
        let Some(rest) = file.strip_prefix(prefix.as_str()) else { continue };
        match rest.split_once('/') {
            Some((name, _)) => {
                seen.insert(name.to_string(), true);
            }
            None => {
                seen.entry(rest.to_string()).or_insert(false);
            }
        }
    }
    let mut entries: Vec<Entry> = seen.into_iter().map(|(name, dir)| Entry { name, dir }).collect();
    entries.sort_by(|a, b| b.dir.cmp(&a.dir).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    entries
}

/// The files that a search by name finds, the closest first: a file with exactly that name, one whose name begins with
/// it, one that has it in its name, then one that has it anywhere in its path (shorter paths before longer).
pub fn search<'a>(files: &'a [String], query: &str) -> Vec<&'a String> {
    let wanted = query.trim().to_lowercase();
    let mut hits: Vec<(u8, usize, &String)> = files
        .iter()
        .filter_map(|path| {
            let lower = path.to_lowercase();
            let name = lower.rsplit('/').next().unwrap_or(&lower);
            let rank = if name == wanted {
                0
            } else if name.starts_with(&wanted) {
                1
            } else if name.contains(&wanted) {
                2
            } else if lower.contains(&wanted) {
                3
            } else {
                return None;
            };
            Some((rank, path.len(), path))
        })
        .collect();
    hits.sort();
    hits.into_iter().map(|(_, _, path)| path).collect()
}

// ---- what is read -----------------------------------------------------------------------------------------------------

/// Some lines of a file.
#[derive(Debug, PartialEq, Eq)]
pub struct Page {
    pub size: u64,
    /// The first line and the last that are in `text` (a file with no lines: 1 and 0).
    pub from: usize,
    pub to: usize,
    /// How many lines the file has.
    pub lines: usize,
    pub text: String,
    /// There was more in the lines that were asked for than `most` bytes.
    pub cut: bool,
}

/// The lines `from`..=`to` of a text file (the whole of it by default), of at most `most` bytes: the lines that fit, or
/// the start of the first one when it is longer than that. A folder, a file that is not text and one that is too big
/// are refused, each with what is the matter.
pub fn page(file: &Path, from: Option<usize>, to: Option<usize>, most: usize) -> Result<Page, String> {
    let meta = std::fs::metadata(file).map_err(|error| format!("it cannot be read: {error}"))?;
    if !meta.is_file() {
        return Err("it is a folder, not a file: list it instead".to_string());
    }
    if meta.len() > FILE_MOST {
        return Err(format!("it is {} bytes, and a file of more than {FILE_MOST} is not read through this", meta.len()));
    }
    let mut bytes = Vec::new();
    std::fs::File::open(file).and_then(|mut open| open.read_to_end(&mut bytes)).map_err(|error| format!("it cannot be read: {error}"))?;
    if bytes.iter().take(8000).any(|byte| *byte == 0) {
        return Err(format!("it is not a text file ({} bytes): its contents are not shown", meta.len()));
    }
    let text = String::from_utf8_lossy(&bytes);
    let all: Vec<&str> = text.split_inclusive('\n').collect();
    let lines = all.len();
    let size = meta.len();
    if lines == 0 {
        return Ok(Page { size, from: 1, to: 0, lines: 0, text: String::new(), cut: false });
    }
    let first = from.unwrap_or(1);
    if first == 0 {
        return Err("the lines are counted from 1".to_string());
    }
    if first > lines {
        return Err(format!("the file has {lines} lines: line {first} is past its end"));
    }
    let last = to.unwrap_or(lines).min(lines);
    if last < first {
        return Err(format!("to ({last}) is before from ({first})"));
    }
    let (mut out, mut taken, mut cut) = (String::new(), first - 1, false);
    for (at, line) in all[first - 1..last].iter().enumerate() {
        if out.len() + line.len() > most {
            if at == 0 {
                let mut used = 0;
                out.extend(line.chars().take_while(|ch| {
                    used += ch.len_utf8();
                    used <= most
                }));
                taken = first;
            }
            cut = true;
            break;
        }
        out.push_str(line);
        taken = first + at;
    }
    Ok(Page { size, from: first, to: taken, lines, text: out, cut })
}

/// What a read says for a person or an agent: the text as it is when it is the whole file; else it begins with a line
/// that says which lines these are, and when it was cut, ends with where to go on.
fn page_text(page: &Page, path: &str, most: usize) -> String {
    if page.lines == 0 {
        return format!("[{path}: the file is empty]\n");
    }
    if page.from == 1 && page.to == page.lines && !page.cut {
        return page.text.clone();
    }
    let mut text = format!("[{path}: lines {}-{} of {}]\n{}", page.from, page.to, page.lines, page.text);
    if !text.ends_with('\n') {
        text.push('\n');
    }
    if page.cut {
        text.push_str(&format!("[cut at {most} bytes: to go on, read from line {}]\n", page.to + 1));
    }
    text
}

// ---- the command ------------------------------------------------------------------------------------------------------

/// A number that a command line gave, or what is wrong with it.
fn number(args: &crate::control::Args, name: &str) -> Result<Option<usize>, String> {
    match args.option(&[name]) {
        None => Ok(None),
        Some(text) => text.trim().parse().map(Some).map_err(|_| format!("{name} is a whole number, not {text:?}")),
    }
}

/// What a verb said: for a program as JSON, for a person as text.
struct Said {
    json: Value,
    text: String,
}

fn run(rest: &[String]) -> Result<(Said, bool), String> {
    let Some((verb, rest)) = rest.split_first() else { return Err("what is to be done? (root, files, read)".to_string()) };
    let args = crate::control::Args::read(rest, &["--json"], &["--pane", "--find", "--limit", "--from", "--to"])?;
    let root = root_for(args.option(&["--pane"]))?;
    let said = match verb.as_str() {
        "root" => Said { json: json!({"ok": true, "root": root}), text: format!("{}\n", root.display()) },
        "files" | "ls" => {
            let limit = number(&args, "--limit")?.unwrap_or(LISTED).clamp(1, LISTED_MOST);
            let files = files_of(&root);
            if let Some(query) = args.option(&["--find"]) {
                let query = query.trim();
                if query.is_empty() || query.chars().count() > QUERY_MOST || query.chars().any(char::is_control) {
                    return Err(format!("--find wants a name of 1 to {QUERY_MOST} characters"));
                }
                let found = search(&files, query);
                let (shown, more) = (&found[..found.len().min(limit)], found.len().saturating_sub(limit));
                let mut text: String = shown.iter().map(|path| format!("{path}\n")).collect();
                match (shown.is_empty(), more) {
                    (true, _) => text = format!("no file here has {query} in its name or path\n"),
                    (false, 0) => {}
                    (false, more) => text.push_str(&format!("... and {more} more: a longer name finds fewer\n")),
                }
                Said { json: json!({"ok": true, "root": root, "query": query, "found": shown, "more": more}), text }
            } else {
                let [at] = args.words.as_slice() else {
                    if args.words.len() > 1 {
                        return Err("name one folder, or none for the project's root".to_string());
                    }
                    return folder(&root, &files, "", limit, args.flag(&["--json"]));
                };
                let real = inside(&root, at)?;
                if !real.is_dir() {
                    return Err(format!("{at} is a file, not a folder: read it instead"));
                }
                return folder(&root, &files, &listed_path(&root, &real), limit, args.flag(&["--json"]));
            }
        }
        "read" => {
            let [at] = args.words.as_slice() else { return Err("read: name one file".to_string()) };
            let real = inside(&root, at)?;
            let (from, to) = (number(&args, "--from")?, number(&args, "--to")?);
            let path = listed_path(&root, &real);
            if left_out(&path) {
                return Err(format!("{at} is in a folder that is left out (.git, node_modules, target): it is not read"));
            }
            let page = page(&real, from, to, READ_MOST).map_err(|why| format!("{at}: {why}"))?;
            let json = json!({
                "ok": true, "path": path, "size": page.size, "from": page.from, "to": page.to, "lines": page.lines,
                "truncated": page.cut, "text": page.text,
            });
            Said { json, text: page_text(&page, &path, READ_MOST) }
        }
        other => return Err(format!("cursio project {other}? (root, files or read)")),
    };
    Ok((said, args.flag(&["--json"])))
}

/// What a folder has, as said: its entries (the folders first), as many as the limit.
fn folder(root: &Path, files: &[String], dir: &str, limit: usize, json: bool) -> Result<(Said, bool), String> {
    if left_out(dir) {
        return Err(format!("{dir} is left out (.git, node_modules, target): it is not listed"));
    }
    let entries = entries_in(files, dir);
    let (shown, more) = (&entries[..entries.len().min(limit)], entries.len().saturating_sub(limit));
    let mut text: String = shown.iter().map(|entry| format!("{}{}\n", entry.name, if entry.dir { "/" } else { "" })).collect();
    match (shown.is_empty(), more) {
        (true, _) => text = "nothing here that the project keeps (what .gitignore leaves out is not shown)\n".to_string(),
        (false, 0) => {}
        (false, more) => text.push_str(&format!("... and {more} more: ask for a folder inside, or search with --find\n")),
    }
    let listed: Vec<Value> = shown.iter().map(|entry| json!({"name": entry.name, "dir": entry.dir})).collect();
    let path = if dir.is_empty() { ".".to_string() } else { dir.to_string() };
    Ok((Said { json: json!({"ok": true, "root": root, "path": path, "entries": listed, "more": more}), text }, json))
}

/// `cursio project ...`: the exit status.
pub fn command(rest: &[String]) -> i32 {
    if rest.first().is_some_and(|word| matches!(word.as_str(), "--help" | "-h" | "help")) {
        print!("{USAGE}");
        return 0;
    }
    match run(rest) {
        Ok((said, json)) => {
            if json {
                println!("{}", said.json);
            } else {
                print!("{}", said.text);
            }
            0
        }
        Err(message) => {
            // A program that asked for JSON reads a failure the same way as it reads the rest.
            if rest.iter().any(|word| word == "--json") {
                println!("{}", json!({"ok": false, "message": message}));
            } else {
                eprintln!("cursio: {message}");
            }
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    /// A folder of its own for a test, empty, as the system names it.
    fn folder_for(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("cursio-project-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir.canonicalize().unwrap()
    }

    fn write(root: &Path, path: &str, text: &str) {
        let file = root.join(path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    }

    fn strings(list: &[&str]) -> Vec<String> {
        list.iter().map(|word| word.to_string()).collect()
    }

    #[test]
    fn project_the_home_folder_and_the_disk_are_not_projects() {
        let home = folder_for("home");
        assert!(not_everything(&home, Some(&home)).is_err());
        assert!(not_everything(Path::new("/"), None).is_err());
        let inside_home = home.join("work");
        std::fs::create_dir_all(&inside_home).unwrap();
        assert!(not_everything(&inside_home, Some(&home)).is_ok());
        assert!(not_everything(&home, None).is_ok(), "with no home known, a folder is only itself");
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn project_a_path_stays_inside_the_project() {
        let top = folder_for("inside");
        let root = top.join("app");
        write(&root, "src/main.rs", "fn main() {}\n");
        write(&top, "secret.txt", "not the project's\n");
        std::os::unix::fs::symlink(top.join("secret.txt"), root.join("link.txt")).unwrap();
        std::os::unix::fs::symlink(&top, root.join("up")).unwrap();
        assert_eq!(inside(&root, "src/main.rs").unwrap(), root.join("src/main.rs"));
        assert_eq!(inside(&root, &root.join("src/main.rs").to_string_lossy()).unwrap(), root.join("src/main.rs"));
        for refused in ["../secret.txt", "src/../../secret.txt", "src/..", "link.txt", "up/secret.txt", "up"] {
            assert!(inside(&root, refused).is_err(), "{refused} must be refused");
        }
        let outside = top.join("secret.txt").to_string_lossy().into_owned();
        assert!(inside(&root, &outside).unwrap_err().contains("outside the project"), "an absolute path elsewhere is refused");
        assert!(inside(&root, "/etc/hosts").is_err());
        assert!(inside(&root, "nothing.rs").unwrap_err().contains("not in the project"));
        for odd in ["", "a\0b", "a\nb", "\u{1b}[31m"] {
            assert!(inside(&root, odd).is_err(), "{odd:?} must be refused");
        }
        let _ = std::fs::remove_dir_all(&top);
    }

    #[test]
    fn project_folders_come_first_and_each_is_listed_once() {
        let files = strings(&["Cargo.toml", "README.md", "src/a.rs", "src/b/c.rs", "src/b/d.rs", "docs/x.md", "z.txt"]);
        let names = |dir: &str| entries_in(&files, dir).into_iter().map(|e| format!("{}{}", e.name, if e.dir { "/" } else { "" })).collect::<Vec<_>>();
        assert_eq!(names(""), ["docs/", "src/", "Cargo.toml", "README.md", "z.txt"]);
        assert_eq!(names("src"), ["b/", "a.rs"]);
        assert_eq!(names("src/b"), ["c.rs", "d.rs"]);
        assert!(names("nothing").is_empty());
        assert!(names("sr").is_empty(), "a folder is a whole name, not the start of one");
    }

    #[test]
    fn project_a_search_puts_the_closest_name_first() {
        let files = strings(&["src/deep/path/mcp.rs", "src/mcp.rs", "src/mcp_setup.rs", "docs/about-mcp.md", "src/mcp/fuzz.rs", "README.md"]);
        let found: Vec<&str> = search(&files, "mcp.rs").into_iter().map(String::as_str).collect();
        assert_eq!(found, ["src/mcp.rs", "src/deep/path/mcp.rs"]);
        let found: Vec<&str> = search(&files, "MCP").into_iter().map(String::as_str).collect();
        assert_eq!(found, ["src/mcp.rs", "src/mcp_setup.rs", "src/deep/path/mcp.rs", "docs/about-mcp.md", "src/mcp/fuzz.rs"]);
        let found: Vec<&str> = search(&files, "src/mcp/").into_iter().map(String::as_str).collect();
        assert_eq!(found, ["src/mcp/fuzz.rs"], "what has a slash in it is a part of a path");
        assert!(search(&files, "nothing").is_empty());
    }

    #[test]
    fn project_a_page_is_the_lines_asked_for_and_says_so() {
        let dir = folder_for("page");
        write(&dir, "five.txt", "one\ntwo\nthree\nfour\nfive");
        let file = dir.join("five.txt");
        let whole = page(&file, None, None, READ_MOST).unwrap();
        assert_eq!((whole.from, whole.to, whole.lines, whole.cut), (1, 5, 5, false));
        assert_eq!(page_text(&whole, "five.txt", READ_MOST), "one\ntwo\nthree\nfour\nfive", "the whole file is its own text");
        let middle = page(&file, Some(2), Some(3), READ_MOST).unwrap();
        assert_eq!((middle.text.as_str(), middle.from, middle.to), ("two\nthree\n", 2, 3));
        assert!(page_text(&middle, "five.txt", READ_MOST).starts_with("[five.txt: lines 2-3 of 5]\n"));
        assert_eq!(page(&file, Some(4), Some(99), READ_MOST).unwrap().to, 5, "a last line past the end is the end");
        assert!(page(&file, Some(6), None, READ_MOST).unwrap_err().contains("past its end"));
        assert!(page(&file, Some(0), None, READ_MOST).is_err());
        assert!(page(&file, Some(3), Some(2), READ_MOST).is_err());
        // Cut by bytes: whole lines that fit, and where to go on.
        let cut = page(&file, None, None, 9).unwrap();
        assert_eq!((cut.text.as_str(), cut.to, cut.cut), ("one\ntwo\n", 2, true));
        assert!(page_text(&cut, "five.txt", 9).ends_with("[cut at 9 bytes: to go on, read from line 3]\n"));
        // A first line that is longer than the room is given in part, and does not come back empty.
        write(&dir, "long.txt", &format!("{}\nnext\n", "é".repeat(50)));
        let part = page(&dir.join("long.txt"), None, None, 11).unwrap();
        assert!(part.cut && part.text == "é".repeat(5), "cut at a character, never in the middle of one: {:?}", part.text);
        assert_eq!(page(&dir.join("long.txt"), None, None, 0).unwrap().text, "");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn project_what_is_not_text_or_not_a_file_is_not_read() {
        let dir = folder_for("binary");
        std::fs::write(dir.join("image.png"), [0x89, b'P', b'N', b'G', 0, 1, 2, 3]).unwrap();
        std::fs::write(dir.join("empty.txt"), "").unwrap();
        std::fs::create_dir_all(dir.join("folder")).unwrap();
        assert!(page(&dir.join("image.png"), None, None, READ_MOST).unwrap_err().contains("not a text file"));
        assert!(page(&dir.join("folder"), None, None, READ_MOST).unwrap_err().contains("folder"));
        let empty = page(&dir.join("empty.txt"), None, None, READ_MOST).unwrap();
        assert_eq!((empty.lines, empty.text.as_str()), (0, ""));
        std::fs::write(dir.join("not-utf8.txt"), [b'a', 0xff, 0xfe, b'\n']).unwrap();
        assert!(page(&dir.join("not-utf8.txt"), None, None, READ_MOST).unwrap().text.starts_with('a'), "bad bytes are shown as such, not refused");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn project_files_follow_gitignore_and_leave_out_what_a_build_makes() {
        let Some(git) = crate::disk::git() else { return };
        let root = folder_for("files");
        let run = |args: &[&str]| {
            let said = Command::new(&git)
                .arg("-C")
                .arg(&root)
                .args(["-c", "user.name=T", "-c", "user.email=t@example.com"])
                .args(args)
                .env("GIT_CONFIG_GLOBAL", "/dev/null")
                .env("GIT_CONFIG_SYSTEM", "/dev/null")
                .output()
                .unwrap();
            assert!(said.status.success(), "{args:?}: {}", String::from_utf8_lossy(&said.stderr));
        };
        run(&["init", "-q"]);
        write(&root, ".gitignore", "ignored.txt\nbuild/\n");
        write(&root, "src/main.rs", "fn main() {}\n");
        write(&root, "ignored.txt", "x");
        write(&root, "build/out.o", "x");
        write(&root, "node_modules/dep/index.js", "x");
        write(&root, "target/debug/app", "x");
        write(&root, "sub/target/inner.rs", "x");
        write(&root, "new file.txt", "not added yet");
        write(&root, "ünï/çode.txt", "unicode names");
        run(&["add", ".gitignore", "src/main.rs", "node_modules/dep/index.js"]);
        run(&["commit", "-q", "-m", "first"]);
        // A tracked file that was deleted from the folder is not a file here any more.
        write(&root, "gone.txt", "x");
        run(&["add", "gone.txt"]);
        std::fs::remove_file(root.join("gone.txt")).unwrap();
        let files = files_of(&root);
        assert_eq!(files, [".gitignore", "new file.txt", "src/main.rs", "ünï/çode.txt"]);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn project_a_folder_that_is_no_repository_is_walked() {
        let root = folder_for("walk");
        write(&root, "a/b.txt", "x");
        write(&root, "node_modules/x/y.js", "x");
        write(&root, ".hidden/z.txt", "x");
        let files = files_of(&root);
        assert!(files.contains(&"a/b.txt".to_string()), "{files:?}");
        assert!(!files.iter().any(|path| path.starts_with("node_modules")), "{files:?}");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn project_the_command_says_what_is_wrong_in_plain_words() {
        for (words, why) in [
            (vec!["nothing"], "root, files or read"),
            (vec!["files", "--limit", "many"], "whole number"),
            (vec!["files", "--find", ""], "1 to 200"),
            (vec!["files", "a", "b"], "name one folder"),
            (vec!["read"], "name one file"),
            (vec!["read", "a", "b"], "name one file"),
            (vec!["files", "--nonsense"], "not an option"),
        ] {
            let rest: Vec<String> = words.iter().map(|word| word.to_string()).collect();
            let wrong = run(&rest).err().unwrap_or_default();
            assert!(wrong.contains(why), "{words:?}: {wrong}");
        }
        assert!(run(&[]).is_err());
    }
}
