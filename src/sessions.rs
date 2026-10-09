//! The sessions that agents had before, as a project can go back to them.
//!
//! Claude Code and Codex keep each session they had in a file of their own
//! (`~/.claude/projects/<folder>/<id>.jsonl`, `~/.codex/sessions/<day>/rollout-*.jsonl`),
//! and can be told to start again from one: `claude --resume <id>`, `codex resume <id>`.
//! This reads those files, and only reads: it lists the ones of a project, the
//! newest first, each with the first thing the user asked, so that one can be
//! picked from the list. What a file has in it is not understood any further, and
//! what is not as expected is skipped: the formats are the agents' to change.

use serde_json::Value;
use std::collections::HashSet;
use std::fs::File;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// The most of a file that is read to find what was asked first in it.
const HEAD: u64 = 384 * 1024;

/// The most files of an agent that are looked into for the ones of a project.
const MOST_FILES: usize = 800;

/// How long a title is, in characters.
const TITLE: usize = 90;

/// A file of Codex that was written to this recently belongs to a session that
/// is going on: it is not an earlier one.
const LIVE: Duration = Duration::from_secs(30);

/// The agents that keep sessions that can be gone back to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Product {
    Claude,
    Codex,
}

impl Product {
    /// What the agent is called, as the rail calls it.
    pub fn name(self) -> &'static str {
        match self {
            Product::Claude => "Claude Code",
            Product::Codex => "Codex",
        }
    }

    /// What is typed in a shell to go back to a session. An id is only ever
    /// what the agent wrote as one; anything else is not typed.
    pub fn resume(self, id: &str) -> Option<String> {
        if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
            return None;
        }
        Some(match self {
            Product::Claude => format!("claude --resume {id}"),
            Product::Codex => format!("codex resume {id}"),
        })
    }
}

/// A session that is over, or at least not being worked in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Past {
    pub product: Product,
    pub id: String,
    /// What was asked first, in a line.
    pub title: String,
    /// The folder it was in: where it is gone back to from.
    pub cwd: PathBuf,
    /// When it was last written to.
    pub at: SystemTime,
}

/// Where the agents keep what they remember.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Homes {
    pub claude: PathBuf,
    pub codex: PathBuf,
}

impl Homes {
    /// As the agents find theirs: the folder the environment says, else the
    /// one in the home folder.
    pub fn of(home: &Path, claude: Option<PathBuf>, codex: Option<PathBuf>) -> Homes {
        let named = |dir: Option<PathBuf>, otherwise: &str| match dir {
            Some(dir) if dir.is_absolute() => dir,
            _ => home.join(otherwise),
        };
        Homes { claude: named(claude, ".claude"), codex: named(codex, ".codex") }
    }

    /// The ones of this user, from the environment.
    pub fn here() -> Option<Homes> {
        let home = crate::procinfo::home()?;
        let env = |name: &str| std::env::var_os(name).filter(|value| !value.is_empty()).map(PathBuf::from);
        Some(Homes::of(&home, env("CLAUDE_CONFIG_DIR"), env("CODEX_HOME")))
    }
}

/// The name Claude Code gives the folder that keeps what it remembers of a
/// project: its path, with everything that is not a letter or a digit a dash.
pub fn claude_folder(root: &Path) -> String {
    root.to_string_lossy().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect()
}

/// The sessions of a project that are not being worked in, the newest first, at
/// most `most` of them. A session in a folder inside the project is the
/// project's.
pub fn earlier(root: &Path, homes: &Homes, most: usize, now: SystemTime) -> Vec<Past> {
    // The agents say where they were as the system tells them (a program's folder never goes through a
    // link), and the shell may say it as it was typed: both are the project.
    let mut roots = vec![root.to_path_buf()];
    if let Ok(real) = root.canonicalize()
        && real != root
    {
        roots.push(real);
    }
    let mut all = claude_sessions(&roots, &homes.claude);
    all.extend(codex_sessions(&roots, &homes.codex, now));
    all.sort_by(|a, b| b.at.cmp(&a.at).then_with(|| a.id.cmp(&b.id)));
    all.truncate(most);
    all
}

// ---- Claude Code -----------------------------------------------------------

/// The ids of the sessions that are going on right now: each of them is in a
/// file of its own in `sessions`, while the program that has it is there.
fn claude_live(home: &Path) -> HashSet<String> {
    let mut live = HashSet::new();
    let Ok(dir) = std::fs::read_dir(home.join("sessions")) else {
        return live;
    };
    for entry in dir.flatten() {
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("json") {
            continue;
        }
        let Some(report) = read_small(&path).and_then(|text| serde_json::from_str::<Value>(&text).ok()) else {
            continue;
        };
        let alive = report.get("pid").and_then(Value::as_i64).is_some_and(alive);
        if let (true, Some(id)) = (alive, report.get("sessionId").and_then(Value::as_str)) {
            live.insert(id.to_string());
        }
    }
    live
}

/// Whether a program with that process id is there.
fn alive(pid: i64) -> bool {
    let Ok(pid) = i32::try_from(pid) else {
        return false;
    };
    if pid <= 0 {
        return false;
    }
    // Signal 0 only asks; not being let to send it says the program is there.
    unsafe { libc::kill(pid, 0) == 0 || std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM) }
}

fn claude_sessions(roots: &[PathBuf], home: &Path) -> Vec<Past> {
    let projects = home.join("projects");
    let own: Vec<String> = roots.iter().map(|root| claude_folder(root)).collect();
    let Ok(folders) = std::fs::read_dir(&projects) else {
        return Vec::new();
    };
    // The folder of the project itself, and the ones of the folders in it: they
    // begin with the same words (and may be those of another project, which
    // the folder a session says it was in tells).
    let mine: Vec<PathBuf> = folders
        .flatten()
        .filter(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            own.iter().any(|own| name == *own || name.starts_with(&format!("{own}-")))
        })
        .map(|entry| entry.path())
        .collect();
    let live = claude_live(home);
    let mut found = Vec::new();
    for folder in mine {
        let Ok(files) = std::fs::read_dir(&folder) else { continue };
        let mut files: Vec<(SystemTime, PathBuf)> = files
            .flatten()
            .filter(|entry| entry.path().extension().and_then(|ext| ext.to_str()) == Some("jsonl"))
            .filter_map(|entry| Some((entry.metadata().ok()?.modified().ok()?, entry.path())))
            .collect();
        files.sort_by_key(|file| std::cmp::Reverse(file.0));
        for (at, path) in files.into_iter().take(MOST_FILES) {
            let Some(id) = path.file_stem().and_then(|stem| stem.to_str()).map(str::to_string) else { continue };
            if live.contains(&id) {
                continue;
            }
            let Some(head) = claude_head(&path) else { continue };
            // The folder that a session says it was in is the project's, or in it.
            let Some(cwd) = head.cwd.filter(|cwd| roots.iter().any(|root| cwd.starts_with(root))) else { continue };
            let Some(title) = head.title else { continue };
            found.push(Past { product: Product::Claude, id, title, cwd, at });
        }
    }
    found
}

/// What the first lines of a Claude Code session say: where it was, and what
/// was asked first.
struct ClaudeHead {
    cwd: Option<PathBuf>,
    title: Option<String>,
}

fn claude_head(path: &Path) -> Option<ClaudeHead> {
    let mut head = ClaudeHead { cwd: None, title: None };
    for line in head_lines(path)? {
        let Ok(report) = serde_json::from_str::<Value>(&line) else { continue };
        if head.cwd.is_none()
            && let Some(cwd) = report.get("cwd").and_then(Value::as_str).filter(|cwd| cwd.starts_with('/'))
        {
            head.cwd = Some(PathBuf::from(cwd));
        }
        if head.title.is_none()
            && report.get("type").and_then(Value::as_str) == Some("user")
            && report.get("isSidechain").and_then(Value::as_bool) != Some(true)
            && report.get("isMeta").and_then(Value::as_bool) != Some(true)
        {
            head.title = report.get("message").and_then(|message| message.get("content")).and_then(asked);
        }
        if head.cwd.is_some() && head.title.is_some() {
            break;
        }
    }
    Some(head)
}

/// What the user asked, in a message of Claude Code: a text, or a list of
/// parts of which the first that is words is the one.
fn asked(content: &Value) -> Option<String> {
    match content {
        Value::String(text) => title_of(text),
        Value::Array(parts) => parts
            .iter()
            .filter(|part| part.get("type").and_then(Value::as_str) == Some("text"))
            .filter_map(|part| part.get("text").and_then(Value::as_str))
            .find_map(title_of),
        _ => None,
    }
}

// ---- Codex -----------------------------------------------------------------

fn codex_sessions(roots: &[PathBuf], home: &Path, now: SystemTime) -> Vec<Past> {
    let mut rollouts = Vec::new();
    collect_rollouts(&home.join("sessions"), &mut rollouts, 0);
    // The names begin with the day and the time: the last is the newest.
    rollouts.sort();
    rollouts.reverse();
    let mut found = Vec::new();
    for path in rollouts.into_iter().take(MOST_FILES) {
        let Some(at) = std::fs::metadata(&path).and_then(|meta| meta.modified()).ok() else { continue };
        // Being written to: that session is going on.
        if now.duration_since(at).is_ok_and(|ago| ago < LIVE) {
            continue;
        }
        let Some(lines) = head_lines(&path) else { continue };
        let mut lines = lines.into_iter();
        let Some(meta) = lines.next().and_then(|line| serde_json::from_str::<Value>(&line).ok()) else { continue };
        if meta.get("type").and_then(Value::as_str) != Some("session_meta") {
            continue;
        }
        let payload = meta.get("payload");
        let (Some(id), Some(cwd)) = (
            payload.and_then(|payload| payload.get("id")).and_then(Value::as_str),
            payload.and_then(|payload| payload.get("cwd")).and_then(Value::as_str).map(PathBuf::from),
        ) else {
            continue;
        };
        if !cwd.is_absolute() || !roots.iter().any(|root| cwd.starts_with(root)) {
            continue;
        }
        let title = lines.find_map(|line| codex_asked(&serde_json::from_str::<Value>(&line).ok()?));
        let Some(title) = title else { continue };
        found.push(Past { product: Product::Codex, id: id.to_string(), title, cwd, at });
    }
    found
}

/// Every `rollout-*.jsonl` under the folder of the days, a few folders deep.
fn collect_rollouts(dir: &Path, into: &mut Vec<PathBuf>, depth: usize) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(kind) = entry.file_type() else { continue };
        if kind.is_dir() && depth < 3 {
            collect_rollouts(&path, into, depth + 1);
        } else if kind.is_file() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with("rollout-") && name.ends_with(".jsonl") {
                into.push(path);
            }
        }
    }
}

/// What the user asked, in a line of a session of Codex: it says it as an
/// event, and as a message of the conversation.
fn codex_asked(line: &Value) -> Option<String> {
    let payload = line.get("payload")?;
    match (line.get("type").and_then(Value::as_str)?, payload.get("type").and_then(Value::as_str)) {
        ("event_msg", Some("user_message")) => payload.get("message").and_then(Value::as_str).and_then(title_of),
        ("response_item", Some("message")) if payload.get("role").and_then(Value::as_str) == Some("user") => payload
            .get("content")?
            .as_array()?
            .iter()
            .filter_map(|part| part.get("text").and_then(Value::as_str))
            .find_map(title_of),
        _ => None,
    }
}

// ---- what both do ----------------------------------------------------------

/// The first lines of a file, as many as are in its first part: a line that is
/// cut off by the end of that part is not one.
fn head_lines(path: &Path) -> Option<Vec<String>> {
    let file = File::open(path).ok()?;
    let mut reader = BufReader::new(file.take(HEAD));
    let mut lines = Vec::new();
    loop {
        let mut line = Vec::new();
        let read = reader.read_until(b'\n', &mut line).ok()?;
        if read == 0 || line.last() != Some(&b'\n') {
            break;
        }
        lines.push(String::from_utf8_lossy(&line).into_owned());
    }
    Some(lines)
}

/// A small file, whole; a big one is none.
fn read_small(path: &Path) -> Option<String> {
    let mut text = String::new();
    File::open(path).ok()?.take(64 * 1024).read_to_string(&mut text).ok()?;
    Some(text)
}

/// A line to tell a session by, out of what the user asked first: its first
/// line of words. What the agents put in the place of words (what a command
/// said, what the program of an editor added, a reminder) is not a title.
pub fn title_of(text: &str) -> Option<String> {
    let line = text.lines().map(str::trim).find(|line| !line.is_empty())?;
    let machine_made = line.starts_with('<')
        || line.starts_with("Caveat:")
        || line.starts_with("[Request interrupted")
        || line.starts_with("# AGENTS.md")
        || line.starts_with("AGENTS.md instructions");
    if machine_made {
        return None;
    }
    let squeezed = line.split_whitespace().collect::<Vec<_>>().join(" ");
    Some(shorten(&squeezed, TITLE))
}

fn shorten(text: &str, most: usize) -> String {
    if text.chars().count() <= most {
        return text.to_string();
    }
    let mut cut: String = text.chars().take(most.saturating_sub(1)).collect();
    cut.truncate(cut.trim_end().len());
    cut.push('\u{2026}');
    cut
}

/// How long ago, in a few words.
pub fn ago(now: SystemTime, then: SystemTime) -> String {
    let secs = now.duration_since(then).map_or(0, |ago| ago.as_secs());
    let (minute, hour, day) = (60, 3600, 86_400);
    let plural = |count: u64, unit: &str| if count == 1 { format!("1 {unit} ago") } else { format!("{count} {unit}s ago") };
    match secs {
        0..60 => "just now".to_string(),
        s if s < hour => format!("{} min ago", s / minute),
        s if s < day => format!("{} h ago", s / hour),
        s if s < 2 * day => "yesterday".to_string(),
        s if s < 14 * day => plural(s / day, "day"),
        s if s < 60 * day => plural(s / (7 * day), "week"),
        s => plural(s / (30 * day), "month"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("cursio-sessions-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write(path: &Path, lines: &[&str], age: u64, now: SystemTime) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let mut file = File::create(path).unwrap();
        for line in lines {
            writeln!(file, "{line}").unwrap();
        }
        file.set_modified(now - Duration::from_secs(age)).unwrap();
    }

    #[test]
    fn a_title_is_what_was_asked_in_a_line_and_not_what_a_program_added() {
        assert_eq!(title_of("  fix the   failing test\nand the other one"), Some("fix the failing test".to_string()));
        assert_eq!(title_of("\n\n  second line is the first\n"), Some("second line is the first".to_string()));
        for made in [
            "<command-name>/clear</command-name>",
            "<ide_opened_file>The user opened a.rs</ide_opened_file>",
            "Caveat: The messages below were generated by the user while running local commands.",
            "[Request interrupted by user]",
            "# AGENTS.md instructions for /w",
            "",
            "   \n  ",
        ] {
            assert_eq!(title_of(made), None, "{made}");
        }
        let long = "word ".repeat(60);
        let title = title_of(&long).unwrap();
        assert_eq!(title.chars().count(), TITLE);
        assert!(title.ends_with('\u{2026}') && !title.contains("  "), "{title}");
        // Letters that are more than one byte are not cut through.
        let wide = "\u{44f}".repeat(200);
        assert_eq!(title_of(&wide).unwrap().chars().count(), TITLE);
    }

    #[test]
    fn what_is_typed_to_go_back_is_the_agents_and_an_id_that_is_not_one_is_not_typed() {
        assert_eq!(Product::Claude.resume("0f5c-12ab"), Some("claude --resume 0f5c-12ab".to_string()));
        assert_eq!(Product::Codex.resume("01a116de-20ee-7c10"), Some("codex resume 01a116de-20ee-7c10".to_string()));
        for bad in ["", "a b", "a;rm -rf ~", "$(x)", "a\nb", "`x`", "a'b", "a\"b"] {
            assert_eq!(Product::Claude.resume(bad), None, "{bad:?}");
            assert_eq!(Product::Codex.resume(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn claude_names_the_folder_of_a_project_by_its_path() {
        assert_eq!(claude_folder(Path::new("/Users/me/Projects/app")), "-Users-me-Projects-app");
        assert_eq!(claude_folder(Path::new("/Users/me/.bb/dev_1/a b")), "-Users-me--bb-dev-1-a-b");
    }

    #[test]
    fn the_homes_are_where_the_environment_says_and_else_in_the_home_folder() {
        let home = Path::new("/Users/me");
        assert_eq!(
            Homes::of(home, None, None),
            Homes { claude: "/Users/me/.claude".into(), codex: "/Users/me/.codex".into() }
        );
        assert_eq!(
            Homes::of(home, Some("/x/claude".into()), Some("/y/codex".into())),
            Homes { claude: "/x/claude".into(), codex: "/y/codex".into() }
        );
        // A folder that is not a whole path is not one the agents would use either.
        assert_eq!(Homes::of(home, Some("rel".into()), None).claude, Path::new("/Users/me/.claude"));
    }

    #[test]
    fn the_sessions_of_claude_that_are_over_are_listed_newest_first_with_what_was_asked() {
        let dir = folder("claude");
        let now = SystemTime::now();
        let root = Path::new("/w/app");
        let homes = Homes { claude: dir.join("claude"), codex: dir.join("codex") };
        let mine = homes.claude.join("projects").join(claude_folder(root));
        let user = |text: &str, extra: &str| {
            format!(r#"{{"type":"user","cwd":"/w/app","sessionId":"x"{extra},"message":{{"role":"user","content":{text}}}}}"#)
        };
        // Written first, asked first.
        write(
            &mine.join("aaaa-1111.jsonl"),
            &[
                r#"{"type":"queue-operation","operation":"enqueue","sessionId":"aaaa-1111"}"#,
                &user(r#""fix the failing test""#, ""),
                &user(r#""and then the other""#, ""),
            ],
            3 * 86_400,
            now,
        );
        // Begins with a command, and what was asked is in a list of parts, after one that is no words.
        write(
            &mine.join("bbbb-2222.jsonl"),
            &[
                &user(r#""<command-name>/clear</command-name>""#, ""),
                &user(r#"[{"type":"tool_result","content":"x"}]"#, ""),
                &user(r#"[{"type":"text","text":"<ide_opened_file>a</ide_opened_file>"},{"type":"text","text":"size of the rail"}]"#, ""),
            ],
            3600,
            now,
        );
        // Only what a helper was asked, and a note that is meant for the agent: nothing the user asked.
        write(&mine.join("cccc-3333.jsonl"), &[&user(r#""helper work""#, r#","isSidechain":true"#)], 100, now);
        write(&mine.join("dddd-4444.jsonl"), &[&user(r#""a reminder""#, r#","isMeta":true"#)], 100, now);
        // Not even lines.
        write(&mine.join("eeee-5555.jsonl"), &["not json", "{"], 100, now);
        // A folder inside the project is the project's; one that only begins with its name is not.
        let inside = homes.claude.join("projects").join(claude_folder(&root.join("sub")));
        write(
            &inside.join("ffff-6666.jsonl"),
            &[r#"{"type":"user","cwd":"/w/app/sub","message":{"content":"in a folder of it"}}"#],
            7200,
            now,
        );
        let other = homes.claude.join("projects").join(format!("{}-two", claude_folder(root)));
        write(&other.join("gggg-7777.jsonl"), &[r#"{"type":"user","cwd":"/w/app-two","message":{"content":"another"}}"#], 10, now);
        // One that is going on: the program that has it is there.
        write(&mine.join("hhhh-8888.jsonl"), &[&user(r#""being worked in""#, "")], 10, now);
        let registry = homes.claude.join("sessions");
        write(
            &registry.join(format!("{}.json", std::process::id())),
            &[&format!(r#"{{"pid":{},"sessionId":"hhhh-8888","cwd":"/w/app"}}"#, std::process::id())],
            10,
            now,
        );
        // One that was, and its program is gone: it is over.
        write(&mine.join("iiii-9999.jsonl"), &[&user(r#""was worked in""#, "")], 5000, now);
        write(&registry.join("999999.json"), &[r#"{"pid":999999,"sessionId":"iiii-9999","cwd":"/w/app"}"#], 5000, now);

        let found = earlier(root, &homes, 20, now);
        let told: Vec<(&str, &str, &str)> =
            found.iter().map(|past| (past.id.as_str(), past.title.as_str(), past.cwd.to_str().unwrap())).collect();
        assert_eq!(
            told,
            [
                ("bbbb-2222", "size of the rail", "/w/app"),
                ("iiii-9999", "was worked in", "/w/app"),
                ("ffff-6666", "in a folder of it", "/w/app/sub"),
                ("aaaa-1111", "fix the failing test", "/w/app"),
            ]
        );
        assert!(found.iter().all(|past| past.product == Product::Claude));
        // As many as were asked for.
        assert_eq!(earlier(root, &homes, 2, now).len(), 2);
        // Nowhere to look, nothing to list.
        assert!(earlier(Path::new("/w/none"), &homes, 20, now).is_empty());
        assert!(earlier(root, &Homes { claude: dir.join("x"), codex: dir.join("y") }, 20, now).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_project_that_is_reached_through_a_link_has_the_sessions_that_were_told_by_its_real_path() {
        let dir = folder("link");
        let now = SystemTime::now();
        let real = dir.join("real").join("app");
        std::fs::create_dir_all(&real).unwrap();
        std::os::unix::fs::symlink(dir.join("real"), dir.join("link")).unwrap();
        let homes = Homes { claude: dir.join("claude"), codex: dir.join("codex") };
        // What the agents were told by the system is the path that has no link in it.
        let real = real.canonicalize().unwrap();
        let line = format!(r#"{{"type":"user","cwd":"{}","message":{{"content":"through a link"}}}}"#, real.display());
        write(&homes.claude.join("projects").join(claude_folder(&real)).join("aaaa-1111.jsonl"), &[&line], 100, now);
        let asked = dir.join("link").join("app");
        let found = earlier(&asked, &homes, 10, now);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!((found[0].title.as_str(), found[0].cwd.as_path()), ("through a link", real.as_path()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_sessions_of_codex_are_the_ones_of_the_project_that_are_not_being_written_to() {
        let dir = folder("codex");
        let now = SystemTime::now();
        let root = Path::new("/w/app");
        let homes = Homes { claude: dir.join("claude"), codex: dir.join("codex") };
        let days = homes.codex.join("sessions");
        let meta = |id: &str, cwd: &str| {
            format!(r#"{{"type":"session_meta","payload":{{"id":"{id}","cwd":"{cwd}","base_instructions":"{}"}}}}"#, "x".repeat(40_000))
        };
        let said = |text: &str| format!(r#"{{"type":"event_msg","payload":{{"type":"user_message","message":"{text}"}}}}"#);
        write(
            &days.join("2026/09/20/rollout-2026-09-20T10-00-00-aaaa.jsonl"),
            &[&meta("aaaa", "/w/app"), r#"{"type":"turn_context","payload":{}}"#, &said("add the settings page")],
            5 * 86_400,
            now,
        );
        // What it was asked is only in the conversation, after the text of the instructions it was given.
        write(
            &days.join("2026/09/24/rollout-2026-09-24T10-00-00-bbbb.jsonl"),
            &[
                &meta("bbbb", "/w/app/crate"),
                r##"{"type":"response_item","payload":{"type":"message","role":"user","content":[{"type":"input_text","text":"# AGENTS.md instructions for /w/app"}]}}"##,
                r#"{"type":"response_item","payload":{"type":"message","role":"user","content":[{"type":"input_text","text":"<environment_context>x</environment_context>"}]}}"#,
                r#"{"type":"response_item","payload":{"type":"message","role":"assistant","content":[{"type":"output_text","text":"hello"}]}}"#,
                r#"{"type":"response_item","payload":{"type":"message","role":"user","content":[{"type":"input_text","text":"why is the build slow"}]}}"#,
            ],
            3600,
            now,
        );
        // Another project's, one that asked nothing yet, and one that is being written to.
        write(&days.join("2026/09/24/rollout-2026-09-24T11-00-00-cccc.jsonl"), &[&meta("cccc", "/w/other"), &said("elsewhere")], 3000, now);
        write(&days.join("2026/09/24/rollout-2026-09-24T12-00-00-dddd.jsonl"), &[&meta("dddd", "/w/app")], 2000, now);
        write(&days.join("2026/09/25/rollout-2026-09-25T09-00-00-eeee.jsonl"), &[&meta("eeee", "/w/app"), &said("going on")], 5, now);
        // A file that is not a session, and one that begins with something else.
        write(&days.join("2026/09/25/notes.jsonl"), &[&meta("ffff", "/w/app"), &said("not a rollout")], 100, now);
        write(&days.join("2026/09/25/rollout-2026-09-25T10-00-00-gggg.jsonl"), &[r#"{"type":"other"}"#, &said("no meta")], 100, now);

        let found = earlier(root, &homes, 20, now);
        let told: Vec<(&str, &str)> = found.iter().map(|past| (past.id.as_str(), past.title.as_str())).collect();
        assert_eq!(told, [("bbbb", "why is the build slow"), ("aaaa", "add the settings page")]);
        assert_eq!(found[0].cwd, Path::new("/w/app/crate"));
        assert!(found.iter().all(|past| past.product == Product::Codex));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn both_agents_are_listed_together_by_when_they_were_last_at_work() {
        let dir = folder("both");
        let now = SystemTime::now();
        let root = Path::new("/w/app");
        let homes = Homes { claude: dir.join("claude"), codex: dir.join("codex") };
        write(
            &homes.claude.join("projects").join(claude_folder(root)).join("c1.jsonl"),
            &[r#"{"type":"user","cwd":"/w/app","message":{"content":"from claude"}}"#],
            9000,
            now,
        );
        write(
            &homes.codex.join("sessions/2026/09/25/rollout-2026-09-25T09-00-00-x1.jsonl"),
            &[
                r#"{"type":"session_meta","payload":{"id":"x1","cwd":"/w/app"}}"#,
                r#"{"type":"event_msg","payload":{"type":"user_message","message":"from codex"}}"#,
            ],
            100_000,
            now,
        );
        write(
            &homes.codex.join("sessions/2026/09/26/rollout-2026-09-26T09-00-00-x2.jsonl"),
            &[
                r#"{"type":"session_meta","payload":{"id":"x2","cwd":"/w/app"}}"#,
                r#"{"type":"event_msg","payload":{"type":"user_message","message":"newer, from codex"}}"#,
            ],
            100,
            now,
        );
        let found = earlier(root, &homes, 20, now);
        let order: Vec<(Product, &str)> = found.iter().map(|past| (past.product, past.id.as_str())).collect();
        assert_eq!(order, [(Product::Codex, "x2"), (Product::Claude, "c1"), (Product::Codex, "x1")]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_file_that_is_cut_off_or_huge_is_read_as_far_as_it_goes() {
        let dir = folder("cut");
        let now = SystemTime::now();
        let path = dir.join("big.jsonl");
        let mut file = File::create(&path).unwrap();
        // A line that is longer than what is read of a file, then a good one that is after it.
        writeln!(file, "{}", "x".repeat(HEAD as usize + 10)).unwrap();
        writeln!(file, r#"{{"type":"user","cwd":"/w/app","message":{{"content":"never read"}}}}"#).unwrap();
        file.set_modified(now).unwrap();
        assert_eq!(head_lines(&path).unwrap().len(), 0);
        // A last line that has no end is one that is being written.
        let path = dir.join("open.jsonl");
        std::fs::write(&path, "{\"a\":1}\n{\"b\":").unwrap();
        assert_eq!(head_lines(&path).unwrap(), ["{\"a\":1}\n"]);
        assert!(head_lines(&dir.join("none.jsonl")).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn how_long_ago_is_said_in_a_few_words() {
        let now = SystemTime::now();
        let at = |secs: u64| ago(now, now - Duration::from_secs(secs));
        assert_eq!(at(5), "just now");
        assert_eq!(at(90), "1 min ago");
        assert_eq!(at(59 * 60), "59 min ago");
        assert_eq!(at(3 * 3600), "3 h ago");
        assert_eq!(at(30 * 3600), "yesterday");
        assert_eq!(at(3 * 86_400), "3 days ago");
        assert_eq!(at(15 * 86_400), "2 weeks ago");
        assert_eq!(at(75 * 86_400), "2 months ago");
        // A time to come is now.
        assert_eq!(ago(now, now + Duration::from_secs(500)), "just now");
    }
}
