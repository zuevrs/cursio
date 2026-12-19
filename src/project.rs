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

pub(crate) mod command_words;
pub use command_words::{command_words, is_agent_machinery, is_cursio_helper};
pub mod threads;
mod notes;
#[cfg(test)]
mod command_words_tests;
#[cfg(test)]
mod stop_tests;
#[cfg(test)]
mod text_folding_tests;
#[cfg(test)]
mod utf16_tests;
#[cfg(test)]
mod own_services_tests;
#[cfg(test)]
mod merge_services_tests;

pub const USAGE: &str = "\
usage: cursio project VERB [--pane PANE] [--json] [--machine NAME] ...

  root                        the folder of the project that the pane is in
  files [PATH] [--find NAME] [--limit N]
                              what a folder of the project has (its root by default), or with --find the files that have
                              NAME in their names or paths, the closest first; what .gitignore leaves out is not shown,
                              nor are .git, node_modules and target
  read PATH [--from LINE] [--to LINE]
                              the text of a file of the project, up to 200000 bytes of it, from a line to a line
  thread ID [--tail N]        the last rows of an earlier Thread of the project (what the person asked, what the agent
                              said, the files it changed), by the session id that a message which names it gives: the
                              last 12 rows, or N, 40 at most; not the Thread of the pane itself, and none of another project
  notes [add TEXT...]         the notes that the Manager of the project keeps: what its workers did (Cursio adds a line when
                              one starts, finishes, fails or asks) and what the Manager wrote itself, kept across a restart;
                              `add` puts one line of yours at the end (a worker may not: only a Manager or a person adds)
  services                    the commands that the project offers to run: your own [[service]] entries first, then what its
                              package.json, Cargo.toml, Makefile, justfile and compose files give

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
        None => std::env::current_dir().map_err(|error| format!("where is this? ({})", crate::io_words::why(&error)))?,
    };
    let root = crate::disk::root_of(&folder);
    not_everything(&root, crate::procinfo::home().as_deref())?;
    Ok(root)
}

/// What `cursio project VERB --machine NAME` is told, before anything is sent, when it does not say which pane's project it is about.
/// Without `--pane` a project is the folder the command runs in (the usage says so), and the command that is run on the other computer
/// starts in the home of its login, which is never a project: it ended with 1 and no word (`fix129`, the owner's real check, F9). A
/// folder cannot be given through `--machine`, so a pane is the one way to name a project there, and it is asked for; the fault is in the
/// words that were typed, which is what 2 says. `None`: nothing is wrong with them as far as this can see, or the words ask for help.
pub fn far_wants_a_pane(rest: &[String]) -> Option<String> {
    let verb = rest.first()?;
    if matches!(verb.as_str(), "--help" | "-h" | "help") {
        return None;
    }
    let asked = rest.iter().take_while(|word| word.as_str() != "--").any(|word| word == "--pane" || word.starts_with("--pane="));
    (!asked).then(|| "on another computer a project is named by its pane: cursio project root --pane PANE --machine NAME".to_string())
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

/// The session of the Thread that is in a pane, when the server knows it (an agent says it with each word it says, in a Thread as in a
/// terminal): the one Thread that `thread` does not read back to the agent that is in it.
fn session_of(wanted: &str) -> Option<String> {
    let mut line = crate::control::connect_to(None, false).ok()?;
    let panes = crate::control::panes_of(&mut line).ok()?;
    let pane = crate::control::find(&panes, wanted).ok()?;
    pane.status.as_ref()?.session.clone().filter(|session| !session.is_empty())
}

/// The home folder and the root of the disk are not projects: everything the person has would be "in" one.
fn not_everything(root: &Path, home: Option<&Path>) -> Result<(), String> {
    let same = |other: &Path| crate::os_fs::canonical(root).ok().is_some_and(|root| Some(root) == crate::os_fs::canonical(other).ok());
    // The root of a disk: `/` on a Unix, `C:\` on Windows (where `/` is the root of the current disk).
    let is_root = root.has_root() && root.parent().is_none();
    if is_root || home.is_some_and(same) {
        return Err(format!("{} is not a project (it is the whole of a disk or of a home): open the folder of one", root.display()));
    }
    Ok(())
}

/// Whether the project's folder can be opened. One that is gone (a pane left in a Worktree that was archived) or that cannot be read has no files
/// to say, and is told so: an empty list would say that it is a project with nothing in it. `inside` says the same of a path that it is given.
fn readable(root: &Path) -> Result<(), String> {
    std::fs::read_dir(root).map(drop).map_err(|error| folder_unreadable(&error))
}

/// What is said of a project's folder that cannot be opened, one text for `readable` and for `inside`.
fn folder_unreadable(error: &std::io::Error) -> String {
    format!("the project's folder cannot be read: {}", crate::io_words::why(error))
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
    let root = crate::os_fs::canonical(root).map_err(|error| folder_unreadable(&error))?;
    let given = Path::new(path);
    if given.components().any(|part| part == Component::ParentDir) {
        return Err(format!("{path} goes up with `..`: give the path from the project's root"));
    }
    let wanted = if given.is_absolute() { given.to_path_buf() } else { root.join(given) };
    // A share or a device of Windows that the project is not on is not asked about: the disk would be the network (with the name of the person), to be told after that the path is outside the project.
    if crate::os_fs::is_far_from(&wanted, Some(root.as_path())) {
        return Err(format!("{path} is outside the project: only the project's own files are read (a link that leads out is not followed)"));
    }
    let real = crate::os_fs::canonical(&wanted).map_err(|error| match error.kind() {
        std::io::ErrorKind::NotFound => format!("{path} is not in the project"),
        _ => format!("{path} cannot be read: {}", crate::io_words::why(&error)),
    })?;
    // By the words of the places: a real path of 248 letters or more keeps the `\\?\` in front that the root, which is shorter, has not (`canonical`).
    if crate::os_fs::is_within(&real, &root) {
        Ok(real)
    } else {
        Err(format!("{path} is outside the project: only the project's own files are read (a link that leads out is not followed)"))
    }
}

/// A path as the listing writes it: from the project's root, with `/`, with no `./` or trailing `/`. A part that is not text (half of a letter in a Windows name, a byte
/// that no letter begins with in a Unix one) is written in its lossy form, as the names that git gives are (`files_of`), and is never left out: a file in a folder like
/// that is not told as a file of the folder above it.
fn listed_path(root: &Path, real: &Path) -> String {
    let root = crate::os_fs::canonical(root).unwrap_or_else(|_| root.to_path_buf());
    // `real` is under the root (`inside`), and has as many parts above the file as the root has, spelled with the `\\?\` or not.
    real.components().skip(root.components().count()).map(|part| part.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/")
}

// ---- what is listed ---------------------------------------------------------------------------------------------------

fn left_out(path: &str) -> bool {
    path.split('/').any(|part| NEVER.contains(&part))
}

/// What git is asked for to list the files of a project: those that it tracks, and those that are new and not ignored. Of a root that holds more than a project (the home, where a clone of the dotfiles
/// may be rooted: `disk::too_wide_to_index`) only those that it tracks, so that the list is not a walk of everything that the person keeps there.
pub(crate) fn list_words(root: &Path, home: &Path) -> Vec<&'static str> {
    let mut words = vec!["ls-files", "-z", "--cached"];
    if !crate::disk::too_wide_to_index(root, home) {
        words.push("--others");
    }
    words.push("--exclude-standard");
    words
}

/// Every file of the project, from its root, sorted: what git lists (tracked, and new and not ignored), else what a walk
/// finds. A file that git lists and that is gone from the folder is not one.
pub fn files_of(root: &Path) -> Vec<String> {
    let from_git = root
        .join(".git")
        .exists()
        .then(|| crate::disk::ask_git(root, &list_words(root, &crate::os_paths::home_dir())).ok())
        .flatten()
        .map(|bytes| {
            let names = bytes.split(|byte| *byte == 0).filter(|name| !name.is_empty());
            names.map(|name| String::from_utf8_lossy(name).into_owned()).collect::<Vec<String>>()
        });
    let mut files = from_git.unwrap_or_else(|| crate::disk::index(root));
    let mut folders = std::collections::HashMap::new();
    files.retain(|path| !path.ends_with('/') && !left_out(path) && std::fs::symlink_metadata(root.join(path)).is_ok() && !behind_a_link(root, path, &mut folders));
    files.sort_unstable();
    files.dedup();
    files
}

/// Whether a folder on the way to `path` (from the root, `/` between the names) is a link. Git for Windows walks into a junction as into a folder, so what it lists behind one is
/// the files of another place, or the files of the project again and again where the junction leads back up: files that `inside` refuses as outside the project. `known` has
/// what was asked of the disk, each folder once. Where git lists a link to a folder as one entry, as it does elsewhere, no path is behind one.
fn behind_a_link(root: &Path, path: &str, known: &mut std::collections::HashMap<String, bool>) -> bool {
    if !cfg!(windows) {
        return false;
    }
    path.match_indices('/').any(|(at, _)| {
        let folder = &path[..at];
        if let Some(&is_a_link) = known.get(folder) {
            return is_a_link;
        }
        let is_a_link = std::fs::symlink_metadata(root.join(folder)).is_ok_and(|meta| meta.file_type().is_symlink());
        known.insert(folder.to_string(), is_a_link);
        is_a_link
    })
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
    // The listing has `/` between names; a part of a path that a person on Windows gives has `\` (`src\mcp\`) and is the same part.
    let wanted = crate::fold::lower(&crate::os_paths::with_slashes(query.trim()));
    let mut hits: Vec<(u8, usize, &String)> = files
        .iter()
        .filter_map(|path| {
            let lower = crate::fold::lower(path);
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
    /// The file began with the byte order mark of UTF-16 and was read as that (`utf16_of`), and the text above is what it says.
    pub utf16: bool,
}

/// The text of a file that begins with the byte order mark of UTF-16, without the mark: `FF FE` is the little end first, which is how Windows PowerShell 5.1 writes a file with
/// `>`, and `FE FF` the big end first. A letter that is half there at the end is left off, and a unit that stands for no letter is `U+FFFD`. None for a file with no such mark.
/// The text search reads a file by this too (`text_find::scan_file`), so what the viewer shows and what the search finds are the same text.
pub(crate) fn utf16_of(bytes: &[u8]) -> Option<String> {
    let big_end = match bytes.get(..2)? {
        [0xFF, 0xFE] => false,
        [0xFE, 0xFF] => true,
        _ => return None,
    };
    let units: Vec<u16> = bytes[2..].as_chunks::<2>().0.iter().map(|pair| if big_end { u16::from_be_bytes(*pair) } else { u16::from_le_bytes(*pair) }).collect();
    Some(String::from_utf16_lossy(&units))
}

/// Whether bytes begin with the byte order mark of UTF-16 (`utf16_of`), without reading them as text: a file that does is text whatever zeros its letters have.
pub(crate) fn begins_utf16(bytes: &[u8]) -> bool {
    matches!(bytes.get(..2), Some([0xFF, 0xFE] | [0xFE, 0xFF]))
}

/// The lines `from`..=`to` of a text file (the whole of it by default), of at most `most` bytes: the lines that fit, or
/// the start of the first one when it is longer than that. A folder, a file that is not text and one that is too big
/// are refused, each with what is the matter.
pub fn page(file: &Path, from: Option<usize>, to: Option<usize>, most: usize) -> Result<Page, String> {
    let meta = std::fs::metadata(file).map_err(|error| format!("it cannot be read: {}", crate::io_words::why(&error)))?;
    if !meta.is_file() {
        return Err("it is a folder, not a file: list it instead".to_string());
    }
    if meta.len() > FILE_MOST {
        return Err(format!("it is {} bytes, and a file of more than {FILE_MOST} is not read through this", meta.len()));
    }
    let mut bytes = Vec::new();
    std::fs::File::open(file).and_then(|mut open| open.read_to_end(&mut bytes)).map_err(|error| format!("it cannot be read: {}", crate::io_words::why(&error)))?;
    // The zeros of a file in UTF-16 are no sign that it is not text: the mark in front of it says what it is.
    let (text, utf16) = match utf16_of(&bytes) {
        Some(text) => (std::borrow::Cow::Owned(text), true),
        None => {
            if bytes.iter().take(8000).any(|byte| *byte == 0) {
                return Err(format!("it is not a text file ({} bytes): its contents are not shown", meta.len()));
            }
            (String::from_utf8_lossy(&bytes), false)
        }
    };
    let all: Vec<&str> = text.split_inclusive('\n').collect();
    let lines = all.len();
    let size = meta.len();
    if lines == 0 {
        return Ok(Page { size, from: 1, to: 0, lines: 0, text: String::new(), cut: false, utf16 });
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
                // The start of it that fits, between whole clusters (a letter goes with its accent or is left out); a first cluster that is longer than the room by itself is given as its
                // first character, so that the page is not empty for a line that has something in it.
                let part = crate::graphemes::head_bytes(line, most);
                out.push_str(part);
                if part.is_empty() && let Some(letter) = line.chars().next().filter(|letter| letter.len_utf8() <= most) {
                    out.push(letter);
                }
                taken = first;
            }
            cut = true;
            break;
        }
        out.push_str(line);
        taken = first + at;
    }
    Ok(Page { size, from: first, to: taken, lines, text: out, cut, utf16 })
}

/// What a read says for a person or an agent: the text as it is when it is the whole file; else it begins with a line
/// that says which lines these are, and when it was cut, ends with where to go on.
fn page_text(page: &Page, path: &str, most: usize) -> String {
    if page.lines == 0 {
        return format!("[{path}: the file is empty]\n");
    }
    if page.from == 1 && page.to == page.lines && !page.cut && !page.utf16 {
        return page.text.clone();
    }
    // A file that was read as UTF-16 says so in its first line, whole or not (the line is the head of a dump and ends in a newline, it is no sentence of the window).
    let mut text = if page.utf16 {
        let mut head = format!("[{path}: lines {}-{} of {}, read as UTF-16]\n", page.from, page.to, page.lines);
        head.push_str(&page.text);
        head
    } else {
        format!("[{path}: lines {}-{} of {}]\n{}", page.from, page.to, page.lines, page.text)
    };
    if !text.ends_with('\n') {
        text.push('\n');
    }
    if page.cut {
        text.push_str(&format!("[cut at {most} bytes: to go on, read from line {}]\n", page.to + 1));
    }
    text
}

// ---- project dev-services discovery & per-pane process monitor --------------------------------------------------------

/// Maximum bytes read from a single project manifest when discovering dev services.
const MANIFEST_MOST: u64 = 256 << 10;
/// Maximum number of discovered services returned for a single project root.
const SERVICES_MOST: usize = 32;
/// Maximum number of child processes inspected in a pane's process tree.
const PROC_TREE_MOST: usize = 64;
/// Maximum depth of child process generations below the pane's shell.
const PROC_TREE_DEEP: usize = 4;

/// Which manifest or build tool declared a [`ProjectService`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ServiceSource {
    PackageJson,
    CargoToml,
    Makefile,
    Justfile,
    DockerCompose,
    /// A `[[service]]` of the person's own config: the list says where it came from in the person's words, not by the name of a file.
    Config,
}

impl ServiceSource {
    pub fn label(self) -> &'static str {
        match self {
            Self::PackageJson => "package.json",
            Self::CargoToml => "Cargo.toml",
            Self::Makefile => "Makefile",
            Self::Justfile => "justfile",
            Self::DockerCompose => "compose",
            Self::Config => "your list",
        }
    }
}

/// A runnable development service, script, or target discovered in a project folder.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ProjectService {
    /// Short display name shown in the pane header's Services launcher (`"dev"`, `"build"`, `"cargo check"`, `"up"`).
    pub name: String,
    /// Shell command executed when the service is launched (`"pnpm run dev"`, `"cargo test"`, `"make build"`, `"docker compose up"`).
    pub command: String,
    /// Where the service was discovered.
    pub source: ServiceSource,
}

/// Reads a manifest file up to [`MANIFEST_MOST`] bytes without following symlinks to non-regular files or blocking on FIFOs.
fn read_manifest(path: &Path) -> Option<String> {
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() > MANIFEST_MOST {
        return None;
    }
    let mut bytes = Vec::with_capacity(meta.len() as usize);
    std::fs::File::open(path).ok()?.take(MANIFEST_MOST).read_to_end(&mut bytes).ok()?;
    if bytes.iter().take(4096).any(|b| *b == 0) {
        return None;
    }
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

/// True when `token` is a safe script/target/service identifier with no shell metacharacters or control characters.
fn safe_service_token(token: &str) -> bool {
    !token.is_empty()
        && token.len() <= 64
        && !token.starts_with('-')
        && token.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.' | ':'))
}

/// Detects the JavaScript package manager for `root` from `package.json`'s `"packageManager"` field or lockfiles.
pub fn detect_package_manager(root: &Path, pkg_json: Option<&Value>) -> &'static str {
    if let Some(pm) = pkg_json
        .and_then(|v| v.get("packageManager"))
        .and_then(Value::as_str)
        .map(|s| s.trim().to_ascii_lowercase())
    {
        if pm.starts_with("pnpm") {
            return "pnpm";
        }
        if pm.starts_with("bun") {
            return "bun";
        }
        if pm.starts_with("yarn") {
            return "yarn";
        }
        if pm.starts_with("npm") {
            return "npm";
        }
    }
    if root.join("pnpm-lock.yaml").is_file() {
        "pnpm"
    } else if root.join("bun.lockb").is_file() || root.join("bun.lock").is_file() {
        "bun"
    } else if root.join("yarn.lock").is_file() {
        "yarn"
    } else {
        "npm"
    }
}

fn discover_package_json(root: &Path, out: &mut Vec<ProjectService>) {
    let Some(text) = read_manifest(&root.join("package.json")) else { return };
    let Ok(parsed) = serde_json::from_str::<Value>(&text) else { return };
    let Some(scripts) = parsed.get("scripts").and_then(Value::as_object) else { return };
    let pm = detect_package_manager(root, Some(&parsed));
    const PRIORITY: &[&str] = &["dev", "start", "build", "test", "lint", "typecheck"];
    let mut added = 0usize;
    for &wanted in PRIORITY {
        if scripts.get(wanted).and_then(Value::as_str).is_some_and(|cmd| !cmd.trim().is_empty()) {
            out.push(ProjectService {
                name: wanted.to_string(),
                command: format!("{pm} run {wanted}"),
                source: ServiceSource::PackageJson,
            });
            added += 1;
        }
    }
    for (key, val) in scripts {
        if added >= 10 || out.len() >= SERVICES_MOST {
            break;
        }
        let key_str = key.as_str();
        if PRIORITY.contains(&key_str)
            || key_str.starts_with("pre")
            || key_str.starts_with("post")
            || matches!(key_str, "prepare" | "publish" | "version")
            || !safe_service_token(key_str)
            || val.as_str().is_none_or(|cmd| cmd.trim().is_empty())
        {
            continue;
        }
        out.push(ProjectService {
            name: key_str.to_string(),
            command: format!("{pm} run {key_str}"),
            source: ServiceSource::PackageJson,
        });
        added += 1;
    }
}

fn discover_cargo_toml(root: &Path, out: &mut Vec<ProjectService>) {
    let Some(text) = read_manifest(&root.join("Cargo.toml")) else { return };
    let Ok(parsed) = text.parse::<toml::Table>() else { return };
    if !parsed.contains_key("package") && !parsed.contains_key("workspace") {
        return;
    }
    for cmd in ["cargo check", "cargo test", "cargo run"] {
        if out.len() >= SERVICES_MOST {
            break;
        }
        out.push(ProjectService {
            name: cmd.to_string(),
            command: cmd.to_string(),
            source: ServiceSource::CargoToml,
        });
    }
}

/// Parses top-level targets from `Makefile` content.
pub fn parse_makefile_targets(text: &str) -> Vec<String> {
    let mut targets = Vec::new();
    for raw_line in text.lines() {
        let line = raw_line.split('#').next().unwrap_or("");
        if line.is_empty() || line.starts_with('\t') || line.starts_with(' ') {
            continue;
        }
        let Some((lhs, rhs)) = line.split_once(':') else { continue };
        // Exclude `:=` or `::=` assignments, and variable assignments on the left-hand side (`=`, `?=`, `+=`).
        if rhs.starts_with('=') || lhs.contains('=') {
            continue;
        }
        for candidate in lhs.split_whitespace() {
            if candidate.starts_with('.')
                || candidate.contains('%')
                || candidate.contains('$')
                || !safe_service_token(candidate)
                || targets.iter().any(|seen| seen == candidate)
            {
                continue;
            }
            targets.push(candidate.to_string());
            if targets.len() >= 12 {
                return targets;
            }
        }
    }
    targets
}

fn discover_makefile(root: &Path, out: &mut Vec<ProjectService>) {
    for name in ["Makefile", "makefile", "GNUmakefile"] {
        let Some(text) = read_manifest(&root.join(name)) else { continue };
        for target in parse_makefile_targets(&text) {
            if out.len() >= SERVICES_MOST {
                break;
            }
            out.push(ProjectService {
                name: target.clone(),
                command: format!("make {target}"),
                source: ServiceSource::Makefile,
            });
        }
        break;
    }
}

/// Parses top-level recipe names from `justfile` content.
pub fn parse_justfile_targets(text: &str) -> Vec<String> {
    let mut targets = Vec::new();
    for raw_line in text.lines() {
        let line = raw_line.split('#').next().unwrap_or("");
        if line.is_empty() || line.starts_with('\t') || line.starts_with(' ') {
            continue;
        }
        let trimmed = line.trim();
        if trimmed.starts_with('[')
            || trimmed.starts_with("set ")
            || trimmed.starts_with("alias ")
            || trimmed.starts_with("export ")
            || trimmed.starts_with("import ")
            || trimmed.starts_with("mod ")
        {
            continue;
        }
        let Some((lhs, rhs)) = trimmed.rsplit_once(':') else { continue };
        if rhs.starts_with('=') || lhs.ends_with(':') || lhs.contains(":=") {
            continue;
        }
        let first = lhs.split_whitespace().next().unwrap_or("").trim_start_matches('@');
        if first.is_empty()
            || first.starts_with('_')
            || first.contains('=')
            || !safe_service_token(first)
            || targets.iter().any(|seen| seen == first)
        {
            continue;
        }
        targets.push(first.to_string());
        if targets.len() >= 12 {
            break;
        }
    }
    targets
}

fn discover_justfile(root: &Path, out: &mut Vec<ProjectService>) {
    for name in ["justfile", "Justfile", ".justfile"] {
        let Some(text) = read_manifest(&root.join(name)) else { continue };
        for target in parse_justfile_targets(&text) {
            if out.len() >= SERVICES_MOST {
                break;
            }
            out.push(ProjectService {
                name: target.clone(),
                command: format!("just {target}"),
                source: ServiceSource::Justfile,
            });
        }
        break;
    }
}

/// Parses service names under the top-level `services:` mapping of a Docker Compose YAML file.
pub fn parse_compose_services(text: &str) -> Vec<String> {
    let mut services = Vec::new();
    let mut in_services_at: Option<usize> = None;
    let mut child_indent: Option<usize> = None;
    for raw_line in text.lines() {
        let without_comment = raw_line.split('#').next().unwrap_or("");
        if without_comment.trim().is_empty() {
            continue;
        }
        let indent = without_comment.chars().take_while(|c| *c == ' ').count();
        let trimmed = without_comment.trim();
        if let Some(root_indent) = in_services_at {
            if indent <= root_indent {
                in_services_at = None;
                child_indent = None;
            } else {
                let target_indent = *child_indent.get_or_insert(indent);
                if indent == target_indent
                    && let Some((key, rest)) = trimmed.split_once(':')
                {
                    let key = key.trim().trim_matches(['"', '\'']);
                    if rest.trim().is_empty()
                        && safe_service_token(key)
                        && !services.iter().any(|seen| seen == key)
                    {
                        services.push(key.to_string());
                        if services.len() >= 12 {
                            break;
                        }
                    }
                }
                continue;
            }
        }
        if trimmed == "services:" || trimmed.starts_with("services:") && trimmed["services:".len()..].trim().is_empty() {
            in_services_at = Some(indent);
            child_indent = None;
        }
    }
    services
}

fn discover_compose(root: &Path, out: &mut Vec<ProjectService>) {
    for name in ["docker-compose.yml", "docker-compose.yaml", "compose.yaml", "compose.yml"] {
        let Some(text) = read_manifest(&root.join(name)) else { continue };
        let services = parse_compose_services(&text);
        if services.is_empty() && !text.contains("services:") {
            continue;
        }
        if out.len() < SERVICES_MOST && !services.iter().any(|s| s == "up") {
            out.push(ProjectService {
                name: "up".to_string(),
                command: "docker compose up".to_string(),
                source: ServiceSource::DockerCompose,
            });
        }
        for svc in services {
            if out.len() >= SERVICES_MOST {
                break;
            }
            out.push(ProjectService {
                name: svc.clone(),
                command: format!("docker compose up {svc}"),
                source: ServiceSource::DockerCompose,
            });
        }
        break;
    }
}

/// Discovers runnable dev-services (`package.json` scripts, `Cargo.toml` commands, `Makefile` / `justfile` targets,
/// and `docker-compose.yml` / `compose.yaml` services) in `root`. Fast, bounded, and spawns zero external processes.
pub fn discover_services(root: &Path) -> Vec<ProjectService> {
    let mut out = Vec::new();
    discover_package_json(root, &mut out);
    discover_cargo_toml(root, &mut out);
    discover_makefile(root, &mut out);
    discover_justfile(root, &mut out);
    discover_compose(root, &mut out);
    out
}

/// How many of a person's own services a list shows for one folder: the list is a card of rows of one menu pitch, so more than this is not a list
/// to choose from (it is the number that the folder's own files may give, too).
pub const OWN_SERVICES_MOST: usize = SERVICES_MOST;

/// The `[[service]]` entries that are for the folder `dir` (`dir` is the pane's folder, or the project's), as `ProjectService`s in the order the
/// config has them: an entry is for a folder when `dir` is that folder or inside it, as a project holds its folders (`projects::contains`), and
/// its folder is written as the config writes project folders (`~/app` or a whole path; `projects::expand_root`). Nothing is run, and a list that is
/// longer than `OWN_SERVICES_MOST` is cut there.
pub fn own_services(entries: &[crate::config::ServiceConfig], dirs: &[&Path], home: Option<&Path>) -> Vec<ProjectService> {
    entries
        .iter()
        .filter(|entry| {
            crate::projects::expand_root(&entry.project, home).is_some_and(|folder| dirs.iter().any(|dir| crate::projects::contains(&folder, dir)))
        })
        .take(OWN_SERVICES_MOST)
        .map(|entry| ProjectService { name: entry.name.clone(), command: entry.command.clone(), source: ServiceSource::Config })
        .collect()
}

/// A person's own services first, then what the folder's files give: a name that is in both is shown once, as the person's, with the person's command
/// (names are compared without regard to the case of letters; two of the person's own with one name are the first of them). What the folder's files give
/// is kept as it is found, so two of them that share a name (`build` of `package.json` and of the `Makefile`) are both there, as they were.
pub fn merge_services(own: Vec<ProjectService>, discovered: Vec<ProjectService>) -> Vec<ProjectService> {
    let mut mine = std::collections::HashSet::new();
    let mut out: Vec<ProjectService> = own.into_iter().filter(|service| mine.insert(service.name.to_lowercase())).collect();
    out.extend(discovered.into_iter().filter(|service| !mine.contains(&service.name.to_lowercase())));
    out
}

/// Resource snapshot of one active child process under a pane's shell.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ProcStat {
    /// Process ID.
    pub pid: u32,
    /// Parent process ID.
    pub ppid: u32,
    /// Friendly command or executable name (`"node"`, `"cargo"`, `"pytest"`).
    pub name: String,
    /// Resident memory (RSS) in bytes.
    pub rss_bytes: u64,
    /// Total CPU time (user + system) in milliseconds.
    pub cpu_ms: u64,
    /// What a person typed to start it (`npm run dev`, `cargo build`, `node server.js`): `command_words`. Empty when it was not read.
    #[serde(default)]
    pub command: String,
    /// The folder it works in, when the system said.
    #[serde(default)]
    pub cwd: Option<String>,
    /// It is one of Cursio's own helper programs (`cursio acp|mcp|hooks|app-server`), which runs beside an agent and is no program of the person's.
    #[serde(default)]
    pub own: bool,
    /// It is what an agent keeps for itself, by the names in its arguments (`is_agent_machinery`: the server of a tool, a kernel, a language server).
    /// A server of the build before does not say it, and its rows are counted as they were.
    #[serde(default)]
    pub machinery: bool,
}

impl ProcStat {
    /// Formats `rss_bytes` as a compact human-readable string (`"1.2 GB"`, `"240 MB"`, `"512 KB"`).
    pub fn rss_human(&self) -> String {
        crate::figures::size_words(self.rss_bytes)
    }
}

#[cfg(target_os = "macos")]
fn direct_children(pid: u32) -> Vec<u32> {
    if pid == 0 {
        return Vec::new();
    }
    let mut found = [0 as libc::pid_t; 128];
    // SAFETY: `found` has room for `size_of_val(&found)` bytes; returns number of PIDs written or <= 0 on failure.
    let count = unsafe {
        libc::proc_listchildpids(
            pid as libc::pid_t,
            found.as_mut_ptr().cast(),
            std::mem::size_of_val(&found) as libc::c_int,
        )
    };
    if count <= 0 {
        return Vec::new();
    }
    found[..(count as usize).min(found.len())]
        .iter()
        .copied()
        .filter(|&child| child > 0 && child as u32 != pid)
        .map(|child| child as u32)
        .collect()
}

/// The programs that `rows` (the list that Windows gives of the programs that run: number, the number of the program that started it, name) say were started by `pid`. Windows has no
/// `/proc`, and its list is asked once for a whole tree of a pane (`pane_process_stats`), not once for each program in it.
#[cfg(any(windows, test))]
fn children_in(rows: &[(u32, u32, String)], pid: u32) -> Vec<u32> {
    if pid == 0 {
        return Vec::new();
    }
    rows.iter().filter(|(child, parent, _)| *parent == pid && *child != pid && *child != 0).map(|(child, _, _)| *child).collect()
}

/// `children_in`, less a program that began before the one it says started it: a number is given to another program when one ends, and a program whose parent has ended goes on naming that
/// number, so the program that has the number now did not start it (`procinfo::parent_of` says the same of a program on the way up). `began` is when a program began, in whole seconds, and none
/// where the system will not say: the list is believed then.
#[cfg(any(windows, test))]
fn children_in_time(rows: &[(u32, u32, String)], pid: u32, began: impl Fn(u32) -> Option<u64>) -> Vec<u32> {
    let parent_began = began(pid);
    children_in(rows, pid).into_iter().filter(|child| !matches!((began(*child), parent_began), (Some(child), Some(parent)) if child < parent)).collect()
}

/// What the list `rows` and the system say of the program `pid` that `ppid` started: its name as a person calls it, the memory it holds and the processor time it has used. The arguments that
/// started a program are read where the system lets them be (`procinfo::process_args`), and where they are not (Windows says none yet) what is typed to start it is its name from the list, and a
/// program that is called `cursio` is taken for one of Cursio's own helpers, which a person is not shown.
#[cfg(windows)]
fn stat_in(rows: &[(u32, u32, String)], pid: u32, ppid: u32) -> Option<ProcStat> {
    let (_, _, fallback) = rows.iter().find(|(number, _, _)| *number == pid)?;
    let args = crate::procinfo::process_args(pid as crate::os_process::Pid);
    let name = args.as_deref().map(|args| crate::procinfo::friendly_name(args, fallback)).unwrap_or_else(|| fallback.clone());
    let command = args.as_deref().map_or_else(|| fallback.clone(), |args| command_words(args, fallback));
    let own = args.as_deref().map_or_else(|| fallback.eq_ignore_ascii_case("cursio"), is_cursio_helper);
    let machinery = args.as_deref().is_some_and(is_agent_machinery);
    let (rss_bytes, cpu_ms) = crate::procinfo::program_usage(pid).unwrap_or((0, 0));
    Some(ProcStat { pid, ppid, name, rss_bytes, cpu_ms, command, cwd: None, own, machinery })
}

/// Reads the live [`ProcStat`] for a single `pid` from the list of the programs that run (`procinfo::program_list`) and what Windows says of its memory and time.
#[cfg(windows)]
pub fn proc_stat_of(pid: u32, ppid: u32) -> Option<ProcStat> {
    if pid == 0 {
        return None;
    }
    stat_in(&crate::procinfo::program_list(), pid, ppid)
}

#[cfg(all(unix, not(target_os = "macos")))]
fn direct_children(pid: u32) -> Vec<u32> {
    if pid == 0 {
        return Vec::new();
    }
    let Ok(tasks) = std::fs::read_dir(format!("/proc/{pid}/task")) else { return Vec::new() };
    let mut found = Vec::new();
    for task in tasks.flatten() {
        let Ok(text) = std::fs::read_to_string(task.path().join("children")) else { continue };
        for word in text.split_whitespace() {
            if let Ok(child) = word.parse::<u32>()
                && child > 0
                && child != pid
                && !found.contains(&child)
            {
                found.push(child);
            }
        }
    }
    found
}

/// Reads the live [`ProcStat`] for a single `pid` via in-process OS APIs (`libproc` on macOS, `/proc` on Linux).
#[cfg(target_os = "macos")]
pub fn proc_stat_of(pid: u32, ppid: u32) -> Option<ProcStat> {
    if pid == 0 {
        return None;
    }
    // SAFETY: zero-initialised `proc_taskinfo` and `proc_name` buffer passed with their exact sizes to `libproc`.
    unsafe {
        let mut info: libc::proc_taskinfo = std::mem::zeroed();
        let size = std::mem::size_of::<libc::proc_taskinfo>() as libc::c_int;
        let got = libc::proc_pidinfo(
            pid as libc::pid_t,
            libc::PROC_PIDTASKINFO,
            0,
            (&raw mut info).cast(),
            size,
        );
        if got != size {
            return None;
        }
        let mut comm_buf = [0_u8; 256];
        let len = libc::proc_name(pid as libc::pid_t, comm_buf.as_mut_ptr().cast(), comm_buf.len() as u32);
        let fallback = if len > 0 {
            String::from_utf8_lossy(&comm_buf[..len as usize]).into_owned()
        } else {
            format!("pid-{pid}")
        };
        let args = crate::procinfo::process_args(pid as libc::pid_t);
        let name = args.as_deref().map(|args| crate::procinfo::friendly_name(args, &fallback)).unwrap_or_else(|| fallback.clone());
        let command = args.as_deref().map_or_else(|| fallback.clone(), |args| command_words(args, &fallback));
        let own = args.as_deref().is_some_and(is_cursio_helper);
        let machinery = args.as_deref().is_some_and(is_agent_machinery);
        let rss_bytes = info.pti_resident_size;
        let cpu_ms = cpu_ms_of(info.pti_total_user.saturating_add(info.pti_total_system));
        Some(ProcStat { pid, ppid, name, rss_bytes, cpu_ms, command, cwd: cwd_of(pid), own, machinery })
    }
}

/// The folder a process works in, as the system tells it (`PROC_PIDVNODEPATHINFO`); none for a process that is gone or is not ours.
#[cfg(target_os = "macos")]
fn cwd_of(pid: u32) -> Option<String> {
    // SAFETY: a zero-initialised `proc_vnodepathinfo` passed with its exact size to `libproc`, as `procinfo::foreground` does.
    unsafe {
        let mut info: libc::proc_vnodepathinfo = std::mem::zeroed();
        let size = std::mem::size_of::<libc::proc_vnodepathinfo>() as libc::c_int;
        let got = libc::proc_pidinfo(pid as libc::pid_t, libc::PROC_PIDVNODEPATHINFO, 0, (&raw mut info).cast(), size);
        if got != size {
            return None;
        }
        let bytes: Vec<u8> = info.pvi_cdir.vip_path.iter().flatten().map(|&c| c as u8).take_while(|&c| c != 0).collect();
        Some(String::from_utf8_lossy(&bytes).into_owned()).filter(|path| !path.is_empty())
    }
}

/// The folder a process works in (`/proc/<pid>/cwd`).
#[cfg(all(unix, not(target_os = "macos")))]
fn cwd_of(pid: u32) -> Option<String> {
    std::fs::read_link(format!("/proc/{pid}/cwd")).ok().map(|path| path.to_string_lossy().into_owned()).filter(|path| !path.is_empty())
}

/// The CPU time that `libproc` reports (`pti_total_user` and `pti_total_system`) in milliseconds. They are ticks of the kernel's
/// clock, which are a nanosecond on an Intel Mac and 125/3 of one on Apple Silicon (`mach_timebase_info`): read as nanoseconds
/// there, a process that burns a whole core was reported to use 2 per cent of one. (`libc` says to use the `mach2` crate for
/// the timebase, which is not a dependency of this one: one call is not worth it.)
#[cfg(target_os = "macos")]
#[allow(deprecated)]
fn cpu_ms_of(ticks: u64) -> u64 {
    static TIMEBASE: std::sync::OnceLock<(u32, u32)> = std::sync::OnceLock::new();
    let (numer, denom) = *TIMEBASE.get_or_init(|| {
        let mut info = libc::mach_timebase_info_data_t { numer: 0, denom: 0 };
        // SAFETY: `info` is a plain pair of integers that `mach_timebase_info` fills in.
        let said = unsafe { libc::mach_timebase_info(&raw mut info) } == 0 && info.denom != 0;
        if said { (info.numer, info.denom) } else { (1, 1) }
    });
    (u128::from(ticks) * u128::from(numer) / u128::from(denom) / 1_000_000) as u64
}

/// Reads the live [`ProcStat`] for a single `pid` via `/proc/<pid>` on Linux.
#[cfg(all(unix, not(target_os = "macos")))]
pub fn proc_stat_of(pid: u32, ppid: u32) -> Option<ProcStat> {
    if pid == 0 {
        return None;
    }
    let comm = std::fs::read_to_string(format!("/proc/{pid}/comm")).ok()?;
    let fallback = comm.trim().to_string();
    let args = crate::procinfo::process_args(pid as crate::os_process::Pid);
    let name = args.as_deref().map(|args| crate::procinfo::friendly_name(args, &fallback)).unwrap_or_else(|| fallback.clone());
    let command = args.as_deref().map_or_else(|| fallback.clone(), |args| command_words(args, &fallback));
    let own = args.as_deref().is_some_and(is_cursio_helper);
    let machinery = args.as_deref().is_some_and(is_agent_machinery);
    let status = std::fs::read_to_string(format!("/proc/{pid}/status")).unwrap_or_default();
    let rss_kb = status
        .lines()
        .find_map(|line| line.strip_prefix("VmRSS:"))
        .and_then(|rest| rest.split_whitespace().next())
        .and_then(|num| num.parse::<u64>().ok())
        .unwrap_or(0);
    Some(ProcStat { pid, ppid, name, rss_bytes: rss_kb * 1024, cpu_ms: 0, command, cwd: cwd_of(pid), own, machinery })
}

/// Pure breadth-first walk of a shell's descendant process tree, bounded by [`PROC_TREE_MOST`] and [`PROC_TREE_DEEP`].
pub fn collect_process_stats(
    shell_pid: u32,
    children_of: impl Fn(u32) -> Vec<u32>,
    stat_of: impl Fn(u32, u32) -> Option<ProcStat>,
) -> Vec<ProcStat> {
    if shell_pid == 0 {
        return Vec::new();
    }
    let mut visited = vec![shell_pid];
    let mut frontier = vec![shell_pid];
    let mut out = Vec::new();
    for _ in 0..PROC_TREE_DEEP {
        let mut next = Vec::new();
        for &ppid in &frontier {
            for pid in children_of(ppid) {
                if visited.len() >= PROC_TREE_MOST || visited.contains(&pid) {
                    continue;
                }
                visited.push(pid);
                if let Some(stat) = stat_of(pid, ppid) {
                    out.push(stat);
                    next.push(pid);
                }
            }
        }
        if next.is_empty() {
            break;
        }
        frontier = next;
    }
    out
}

/// Returns a snapshot of active child/descendant processes under `shell_pid` (excluding `shell_pid` itself),
/// reading PIDs, RSS memory, and friendly command names via in-process OS APIs without spawning external processes.
pub fn pane_process_stats(shell_pid: u32) -> Vec<ProcStat> {
    // Windows is asked for the list of the programs that run once for the whole tree, and the tree is read from that list.
    #[cfg(windows)]
    {
        if shell_pid == 0 {
            return Vec::new();
        }
        let rows = crate::procinfo::program_list();
        let began = |pid: u32| crate::procinfo::started_secs(pid as crate::os_process::Pid);
        collect_process_stats(shell_pid, |pid| children_in_time(&rows, pid, began), |pid, ppid| stat_in(&rows, pid, ppid))
    }
    #[cfg(not(windows))]
    {
        collect_process_stats(shell_pid, direct_children, proc_stat_of)
    }
}

/// Stops a runaway child process `target_pid` under `shell_pid` with `SIGTERM`, refusing to touch `shell_pid` itself
/// or any process not currently in `shell_pid`'s descendant tree.
pub fn stop_child_process(shell_pid: u32, target_pid: u32) -> Result<(), String> {
    stop_processes(shell_pid, &[target_pid], false)
}

/// Stops a program of a pane: `pids` are the program (the first) and what belongs to it (what it started, and Cursio's helpers beside an
/// agent), told to end with `SIGTERM`, or with `SIGKILL` when `force` is set, which a program cannot ignore. The same guards as
/// `stop_child_process`: the pane's own shell is refused, and so is any process that is not in the shell's tree right now (a number that
/// another program took since the list was drawn is not touched). Only the first one's refusal is an error: the others may have ended.
pub fn stop_processes(shell_pid: u32, pids: &[u32], force: bool) -> Result<(), String> {
    let Some(&target_pid) = pids.first() else {
        return Err(tr!("invalid process id").to_string());
    };
    if shell_pid == 0 || target_pid <= 1 {
        return Err(tr!("invalid process id").to_string());
    }
    if target_pid == shell_pid {
        return Err(tr!("refusing to stop the pane's own shell").to_string());
    }
    let active = pane_process_stats(shell_pid);
    if !active.iter().any(|proc| proc.pid == target_pid) {
        return Err(tr_f!("process {target_pid} is not an active child of shell {shell_pid}", target_pid = target_pid, shell_pid = shell_pid));
    }
    let stop = if force { crate::os_process::kill_hard } else { crate::os_process::terminate };
    let mut outcome = Ok(());
    for &pid in pids {
        if pid <= 1 || pid == shell_pid || !active.iter().any(|proc| proc.pid == pid) {
            continue;
        }
        // `pid` was found among the live descendants of `shell_pid` a moment ago.
        if let Err(error) = stop(pid as crate::os_process::Pid)
            && pid == target_pid
        {
            outcome = Err(tr_f!("Process {pid} did not stop: {}", crate::io_words::why(&error), pid = pid));
        }
    }
    outcome
}

/// Whether a process still runs: the system has a task for it (a process that ended and was not yet reaped has none).
#[cfg(not(windows))]
pub fn is_running(pid: u32) -> bool {
    proc_stat_of(pid, 0).is_some()
}

/// Whether a process still runs. The window asks this five times a second, on its own thread, for as long as a program that it told to stop is still there (`workspace::proc_card`), and a Windows
/// that is asked by the list of every program on the computer takes milliseconds of the processor to read it: the program is asked after by its number (`os_process::seen`), which says that one that
/// ended and that something still holds open has ended. The list is read only where the system gives no answer for the number.
#[cfg(windows)]
pub fn is_running(pid: u32) -> bool {
    let Some(number) = i32::try_from(pid).ok().filter(|number| *number > 0) else { return false };
    crate::os_process::seen(number).unwrap_or_else(|| proc_stat_of(pid, 0).is_some())
}

// ---- the command ------------------------------------------------------------------------------------------------------

/// A number that a command line gave, or what is wrong with it.
fn number(args: &crate::control::Args, name: &str) -> Result<Option<usize>, String> {
    match args.option(&[name]) {
        None => Ok(None),
        Some(text) => text.trim().parse().map(Some).map_err(|_| format!("{name} is a whole number, not {text:?}")),
    }
}

/// A number that a command line gave as the number of a process, or what is wrong with it: a whole number that a process can have. A larger one is refused, and is not cut to the number
/// that its low bits make (4294967297 is 1, and a program that is stopped is the one that was named).
fn process_number(args: &crate::control::Args, name: &str) -> Result<Option<u32>, String> {
    match number(args, name)? {
        None => Ok(None),
        Some(found) => u32::try_from(found).map(Some).map_err(|_| tr_f!("{name} is the number of a process, and {found} is too large to be one", name = name, found = found)),
    }
}

/// What a verb said: for a program as JSON, for a person as text.
struct Said {
    json: Value,
    text: String,
}

fn run(rest: &[String]) -> Result<(Said, bool), String> {
    let Some((verb, rest)) = rest.split_first() else { return Err("cursio project: what is to be done? (root, files, read, thread, notes or services)".to_string()) };
    let args = crate::control::Args::read(rest, &["--json"], &["--pane", "--find", "--limit", "--from", "--to", "--tail"])?;
    // A word that a verb does not take was dropped, and the verb answered as if it had not been typed: `services api` listed every service, and `files --find x src` searched
    // the whole project and said nothing of `src`.
    if let Some(extra) = args.words.first() {
        match verb.as_str() {
            "root" | "services" | "procs" => return Err(format!("cursio project {verb} takes no word, and {extra} is not wanted here")),
            "files" | "ls" if args.option(&["--find"]).is_some() => {
                return Err(format!("--find looks in the whole project, so a folder ({extra}) is not wanted with it: leave out one or the other"));
            }
            _ => {}
        }
    }
    let root = root_for(args.option(&["--pane"]))?;
    let said = match verb.as_str() {
        "root" => Said { json: json!({"ok": true, "root": root.to_string_lossy()}), text: format!("{}\n", root.display()) },
        "files" | "ls" => {
            let limit = number(&args, "--limit")?.unwrap_or(LISTED).clamp(1, LISTED_MOST);
            readable(&root)?;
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
                Said { json: json!({"ok": true, "root": root.to_string_lossy(), "query": query, "found": shown, "more": more}), text }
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
        "thread" => {
            let [id] = args.words.as_slice() else {
                return Err("cursio project thread: name one Thread, by the session id that the message which names it gives".to_string());
            };
            let own = args.option(&["--pane"]).and_then(session_of);
            let text = threads::read(&root, own.as_deref(), id, number(&args, "--tail")?)?;
            Said { json: json!({"ok": true, "root": root.to_string_lossy(), "session": id.trim(), "text": text}), text }
        }
        "notes" => notes::said(&root, &args)?,
        "services" => {
            // The person's own `[[service]]` entries for this folder come first, and a wrong one is told, as `cursio schedule` tells a wrong schedule.
            readable(&root)?;
            let (config, _) = crate::config::Config::load();
            for problem in &config.services.problems {
                eprintln!("cursio: {problem}");
            }
            let own = own_services(&config.services.list, &[root.as_path()], crate::procinfo::home().as_deref());
            let services = merge_services(own, discover_services(&root));
            let mut text = String::new();
            for svc in &services {
                text.push_str(&format!("{}\t{}\t({})\n", svc.name, svc.command, svc.source.label()));
            }
            if text.is_empty() {
                text.push_str("no services discovered in this project\n");
            }
            Said { json: json!({"ok": true, "root": root.to_string_lossy(), "services": services}), text }
        }
        "procs" => {
            let shell_pid = process_number(&args, "--from")?.unwrap_or_else(std::process::id);
            if let Some(stop_pid) = process_number(&args, "--to")? {
                stop_child_process(shell_pid, stop_pid)?;
            }
            let procs = pane_process_stats(shell_pid);
            let mut text = String::new();
            for proc in &procs {
                text.push_str(&format!("{}\t{}\t{}\n", proc.pid, proc.name, proc.rss_human()));
            }
            Said { json: json!({"ok": true, "shell_pid": shell_pid, "processes": procs}), text }
        }
        // The verbs that the usage lists (the parser also takes `ls` for `files` and `procs`, which the usage leaves out).
        other => return Err(format!("cursio project {other}? (root, files, read, thread, notes or services)")),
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
    Ok((Said { json: json!({"ok": true, "root": root.to_string_lossy(), "path": path, "entries": listed, "more": more}), text }, json))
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
mod notes_tests;
#[cfg(test)]
mod windows_tests;
#[cfg(test)]
mod odd_names_tests;
#[cfg(test)]
mod hostile_fourth_tests;
#[cfg(test)]
mod hostile_fifth_tests;
#[cfg(test)]
mod hostile_sixth_tests;
#[cfg(test)]
mod not_text_folder_tests;
#[cfg(test)]
mod folder_gone_tests;
#[cfg(test)]
mod surplus_words_tests;
#[cfg(all(test, windows))]
mod junction_tests;
#[cfg(test)]
mod page_cut_tests;
#[cfg(test)]
mod pid_reuse_tests;
#[cfg(test)]
mod process_number_tests;
#[cfg(all(test, windows))]
mod search_windows_tests;
#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    /// A folder of its own for a test, empty, as the system names it.
    fn folder_for(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("cursio-project-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        crate::os_fs::canonical(&dir).unwrap()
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

    #[cfg(windows)]
    #[test]
    fn project_the_root_of_a_drive_is_no_project_as_the_root_of_a_unix_is_not() {
        assert!(not_everything(Path::new(r"C:\"), None).is_err());
        assert!(not_everything(Path::new(r"D:\"), None).is_err());
        assert!(not_everything(Path::new(r"C:\work"), None).is_ok());
    }

    #[cfg(unix)]
    #[test]
    fn project_a_path_stays_inside_the_project() {
        let top = folder_for("inside");
        let root = top.join("app");
        write(&root, "src/main.rs", "fn main() {}\n");
        write(&top, "secret.txt", "not the project's\n");
        crate::os_fs::symlink(top.join("secret.txt"), root.join("link.txt")).unwrap();
        crate::os_fs::symlink(&top, root.join("up")).unwrap();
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
                .env("GIT_CONFIG_GLOBAL", crate::os_paths::null_device())
                .env("GIT_CONFIG_SYSTEM", crate::os_paths::null_device())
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
            // Mended to the new fact: the list names every verb of the usage, `notes` and `services` too (before: root, files, read or thread).
            (vec!["nothing"], "root, files, read, thread, notes or services"),
            (vec!["thread"], "name one Thread"),
            (vec!["thread", "a", "b"], "name one Thread"),
            (vec!["thread", "a", "--tail", "many"], "whole number"),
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

    #[test]
    fn project_the_usage_opens_with_the_verb_and_every_verb_of_it_is_told_to_a_word_that_is_none() {
        // `run` takes the first word as the verb: `cursio project --pane 3 files` is read as the verb `--pane`. A usage that opens with the
        // options sends a person to that, and a verb that the usage lists but the error leaves out is a verb that a mistyped word does not lead to.
        let first = USAGE.lines().next().unwrap_or_default();
        let verb = first.find("VERB").unwrap_or(usize::MAX);
        assert!(first.find("--").is_none_or(|option| verb < option), "the verb comes before the options: {first}");
        let listed: Vec<&str> = USAGE
            .lines()
            .filter_map(|line| line.strip_prefix("  ").filter(|rest| rest.starts_with(|letter: char| letter.is_ascii_lowercase())))
            .filter_map(|rest| rest.split_whitespace().next())
            .collect();
        assert!(listed.len() >= 6, "the verbs of the usage were not found: {listed:?}");
        for words in [&[][..], &["nothing"]] {
            let rest: Vec<String> = words.iter().map(|word| word.to_string()).collect();
            let wrong = run(&rest).err().unwrap_or_default();
            for verb in &listed {
                assert!(wrong.contains(verb), "{words:?}: `{verb}` is in the usage and not in what is told: {wrong}");
            }
        }
    }

    #[test]
    fn project_discover_services_parses_package_json_and_lockfile_package_managers() {
        let dir = folder_for("services-pkg");
        write(
            &dir,
            "package.json",
            r#"{
                "name": "web-app",
                "scripts": {
                    "lint": "eslint .",
                    "dev": "vite",
                    "build": "tsc && vite build",
                    "test": "vitest",
                    "typecheck": "tsc --noEmit",
                    "postinstall": "patch-package",
                    "e2e": "playwright test",
                    "bad;rm": "nope"
                }
            }"#,
        );
        // Default without lockfile is npm, ordered by priority first (`dev`, `build`, `test`, `lint`, `typecheck`), then extras.
        let npm_svcs = discover_services(&dir);
        let names: Vec<&str> = npm_svcs.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["dev", "build", "test", "lint", "typecheck", "e2e"]);
        assert_eq!(npm_svcs[0].command, "npm run dev");
        assert_eq!(npm_svcs[0].source, ServiceSource::PackageJson);

        // Lockfile detection: pnpm, bun, yarn.
        write(&dir, "pnpm-lock.yaml", "lockfileVersion: '9.0'\n");
        assert_eq!(discover_services(&dir)[0].command, "pnpm run dev");
        std::fs::remove_file(dir.join("pnpm-lock.yaml")).unwrap();

        write(&dir, "bun.lockb", "bun");
        assert_eq!(discover_services(&dir)[0].command, "bun run dev");
        std::fs::remove_file(dir.join("bun.lockb")).unwrap();

        write(&dir, "yarn.lock", "# yarn lockfile v1\n");
        assert_eq!(discover_services(&dir)[0].command, "yarn run dev");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn project_discover_services_parses_cargo_makefile_justfile_and_compose() {
        let dir = folder_for("services-all");
        write(
            &dir,
            "Cargo.toml",
            "[package]\nname = \"demo\"\nversion = \"0.1.0\"\n",
        );
        write(
            &dir,
            "Makefile",
            ".PHONY: build test\nCC := clang\n%.o: %.c\n\t$(CC) -c $<\nbuild: ## compile\n\tcargo build\ntest lint:\n\tcargo test\n",
        );
        write(
            &dir,
            "justfile",
            "set shell := [\"sh\", \"-c\"]\nexport RUST_BACKTRACE := \"1\"\n_helper:\n  echo hi\n@dev port='3000':\n  cargo run\ncheck:\n  cargo check\n",
        );
        write(
            &dir,
            "docker-compose.yml",
            "version: '3.8'\nservices:\n  postgres:\n    image: postgres:16\n  redis:\n    image: redis:7\nvolumes:\n  pgdata:\n",
        );

        let services = discover_services(&dir);
        let pairs: Vec<(&str, &str, ServiceSource)> = services
            .iter()
            .map(|s| (s.name.as_str(), s.command.as_str(), s.source))
            .collect();
        assert_eq!(
            pairs,
            vec![
                ("cargo check", "cargo check", ServiceSource::CargoToml),
                ("cargo test", "cargo test", ServiceSource::CargoToml),
                ("cargo run", "cargo run", ServiceSource::CargoToml),
                ("build", "make build", ServiceSource::Makefile),
                ("test", "make test", ServiceSource::Makefile),
                ("lint", "make lint", ServiceSource::Makefile),
                ("dev", "just dev", ServiceSource::Justfile),
                ("check", "just check", ServiceSource::Justfile),
                ("up", "docker compose up", ServiceSource::DockerCompose),
                ("postgres", "docker compose up postgres", ServiceSource::DockerCompose),
                ("redis", "docker compose up redis", ServiceSource::DockerCompose),
            ]
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn project_pane_process_stats_and_rss_formatting_work_without_spawning_ps() {
        assert_eq!(ProcStat { rss_bytes: 512, ..ProcStat::default() }.rss_human(), "512 B");
        assert_eq!(ProcStat { rss_bytes: 2048, ..ProcStat::default() }.rss_human(), "2.0 KB");
        assert_eq!(ProcStat { rss_bytes: 42 * 1024 * 1024, ..ProcStat::default() }.rss_human(), "42 MB");
        assert_eq!(ProcStat { rss_bytes: (1.2 * 1024.0 * 1024.0 * 1024.0) as u64, ..ProcStat::default() }.rss_human(), "1.2 GB");

        // Current process stats via in-process libproc / /proc.
        let me = std::process::id();
        let my_stat = proc_stat_of(me, 1).expect("current process stat must be readable");
        assert_eq!(my_stat.pid, me);
        assert!(my_stat.rss_bytes > 0, "RSS should be non-zero: {my_stat:?}");
        assert!(!my_stat.name.is_empty());

        // Pure tree walk excludes shell_pid itself, respects cycle/depth bounds, and preserves order.
        let tree = collect_process_stats(
            100,
            |pid| match pid {
                100 => vec![200, 201],
                200 => vec![300, 100],
                _ => vec![],
            },
            |pid, ppid| Some(ProcStat { pid, ppid, name: format!("p{pid}"), rss_bytes: 1024 * 1024, cpu_ms: 10, ..ProcStat::default() }),
        );
        let pids: Vec<u32> = tree.iter().map(|p| p.pid).collect();
        assert_eq!(pids, vec![200, 201, 300]);

        // Stopping the shell itself or invalid PIDs is always refused.
        assert!(stop_child_process(me, me).unwrap_err().contains("own shell"));
        assert!(stop_child_process(0, 123).is_err());
        assert!( pane_process_stats(0).is_empty());
    }

    /// A process that burns a core for a third of a second has used about that much CPU time in the numbers of `proc_stat_of`:
    /// in the kernel's own ticks (125/3 of a nanosecond on Apple Silicon) it would have used a fortieth of it. Measures the
    /// burn by the process's POSIX CPU clock (`getrusage`) rather than wall time so OS preemption under load does not cut the
    /// work short.
    #[cfg(target_os = "macos")]
    #[test]
    fn cpu_time_of_a_process_is_in_milliseconds_and_not_in_ticks_of_the_kernel() {
        fn rusage_ms() -> u64 {
            // SAFETY: `usage` is zero-initialized and `getrusage(RUSAGE_SELF)` writes it in place.
            unsafe {
                let mut usage: libc::rusage = std::mem::zeroed();
                assert_eq!(libc::getrusage(libc::RUSAGE_SELF, &mut usage), 0);
                let user = usage.ru_utime.tv_sec as u64 * 1_000 + usage.ru_utime.tv_usec as u64 / 1_000;
                let sys = usage.ru_stime.tv_sec as u64 * 1_000 + usage.ru_stime.tv_usec as u64 / 1_000;
                user + sys
            }
        }
        let me = std::process::id();
        let before = proc_stat_of(me, 1).expect("current process stat must be readable").cpu_ms;
        let cpu_began = rusage_ms();
        let deadline = std::time::Instant::now() + crate::testkit::slack_for(std::time::Duration::from_secs(30));
        let mut sum = 0u64;
        while rusage_ms().saturating_sub(cpu_began) < 330 && std::time::Instant::now() < deadline {
            for step in 0..10_000u64 {
                sum = sum.wrapping_add(std::hint::black_box(step));
            }
        }
        std::hint::black_box(sum);
        let used = proc_stat_of(me, 1).expect("current process stat must be readable").cpu_ms - before;
        assert!(used >= 250, "a third of a second of work was {used} ms of CPU");
    }
}
