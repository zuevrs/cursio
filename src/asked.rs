//! The sessions that agents say they had, for the Earlier list of the card.
//!
//! Claude Code, Codex and omp keep their sessions in files that `sessions` reads. The other agents keep theirs where
//! only they can read them, and the Agent Client Protocol has a way to ask: `session/list`. `cursio acp --list` does the
//! asking (see `acp::list`); this decides which agents are asked, keeps what they answered on disk (one small file for
//! each agent and project, so that a window shows it at once the next time), says when an answer is old enough to ask
//! again, and which of the sessions are to be shown. It starts nothing by itself: the window does, in the background,
//! when the Earlier list is shown.

use crate::acp::{self, Listed};
use crate::agents::{self, Agent, Form};
use crate::sessions::Product;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::io::Read;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// How long an answer is believed: an agent is asked again, for a project, no sooner than this, whatever came of the
/// last time.
pub const EVERY: Duration = Duration::from_secs(600);
/// How long an agent that is asked in the background has to answer, and how long one has that a click asked for
/// (it may have to be fetched first).
pub const WITHIN_AUTO: Duration = Duration::from_secs(30);
pub const WITHIN_CLICK: Duration = Duration::from_secs(120);
/// How many agents are asked at the same time.
pub const AT_ONCE: usize = 3;
/// The most that is read of what an agent printed.
const MOST_PRINTED: u64 = 4 << 20;
/// The most that is read of a file that keeps an answer.
const MOST_KEPT: u64 = 1 << 20;
/// What a session is called that has no title.
pub const UNTITLED: &str = "Untitled session";

// ---- what an agent said --------------------------------------------------------------------------

/// A session that an agent said it had.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Said {
    /// The agent, as the chat list calls it. It is the cache's to say, and is put in when the cache is read.
    #[serde(skip)]
    pub agent: String,
    pub id: String,
    pub cwd: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// Seconds since 1970 of the last thing in it, when the agent said so in a way that was read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<u64>,
}

impl Said {
    pub fn title_said(&self) -> &str {
        self.title.as_deref().unwrap_or(UNTITLED)
    }

    pub fn when(&self) -> Option<SystemTime> {
        self.at.map(|secs| UNIX_EPOCH + Duration::from_secs(secs))
    }
}

fn said_of(listed: Listed) -> Said {
    Said {
        agent: String::new(),
        id: listed.session_id,
        cwd: listed.cwd,
        title: listed.title,
        at: listed.updated_at.as_deref().and_then(acp::seconds_of).and_then(|secs| u64::try_from(secs).ok()),
    }
}

/// What one agent answered about one project, as it is kept.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cache {
    pub agent: String,
    pub root: String,
    /// Seconds since 1970 when it answered.
    pub when: u64,
    pub sessions: Vec<Said>,
}

pub fn unix_now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_secs())
}

/// Whether an agent is to be asked again: it never answered, or it did long enough ago. An answer that is dated in the
/// future (the clock was set back) is not believed.
pub fn due(cache: Option<&Cache>, now: u64) -> bool {
    match cache {
        None => true,
        Some(cache) => now >= cache.when.saturating_add(EVERY.as_secs()) || cache.when > now.saturating_add(EVERY.as_secs()),
    }
}

// ---- which agents are asked -----------------------------------------------------------------------

/// An agent of the chat list that can be asked which sessions it has.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asker {
    /// What the chat list calls it.
    pub name: String,
    /// The command line that a pane runs for a chat with it: `"$CURSIO_BIN" acp --name "…" -- cursor-agent acp`.
    pub chat: String,
    /// What follows its `--`: the agent's own program and arguments.
    pub argv: Vec<String>,
    /// Asked only when a click says so: it is run by a package runner (`npx`), which would fetch it.
    pub on_click: bool,
}

/// Whether a program is one that fetches what it is told to run, and runs it.
fn fetches(program: &str) -> bool {
    matches!(program.rsplit('/').next().unwrap_or(program), "npx" | "bunx" | "pnpx" | "uvx" | "pipx")
}

/// The words of a command line that is run without a shell: quotes group, and a backslash makes the next letter plain. A
/// line that a shell would do more with (a variable, a pipe, a glob, a command in it) is none, and so is a quote that is
/// not shut, and a line that begins with a variable that is set for it.
fn words_of(line: &str) -> Option<Vec<String>> {
    let mut words: Vec<String> = Vec::new();
    let mut word = String::new();
    let mut began = false;
    let mut quote: Option<char> = None;
    let mut chars = line.chars();
    while let Some(ch) = chars.next() {
        match (quote, ch) {
            (Some(q), c) if c == q => quote = None,
            (Some('"'), '\\') => word.push(chars.next()?),
            (Some('"'), '$' | '`') => return None,
            (Some(_), c) => word.push(c),
            (None, '\'' | '"') => {
                quote = Some(ch);
                began = true;
            }
            (None, '\\') => {
                word.push(chars.next()?);
                began = true;
            }
            (None, c) if c.is_whitespace() => {
                if began {
                    words.push(std::mem::take(&mut word));
                    began = false;
                }
            }
            (None, '$' | '`' | '|' | '&' | ';' | '<' | '>' | '(' | ')' | '{' | '}' | '*' | '?' | '~' | '!' | '#') => return None,
            (None, c) => {
                word.push(c);
                began = true;
            }
        }
    }
    if quote.is_some() {
        return None;
    }
    if began {
        words.push(word);
    }
    // `FOO=1 agent` is a shell's way to set what the agent is run with.
    if words.first().is_none_or(|first| first.contains('=')) {
        return None;
    }
    Some(words)
}

/// The agents of the chat list that can be asked, given the programs that were found. An agent is one that has a form
/// that is a chat, whose program is there. Those whose sessions are in files that Cursio reads (`Product`) are not asked,
/// unless their program is fetched by a package runner: the adapters of Claude Code and Codex are, and it is a click that
/// starts them. Everything else is asked by itself, when it is time to.
pub fn askers(candidates: &[Agent], found: &HashSet<String>) -> Vec<Asker> {
    let mut askers: Vec<Asker> = Vec::new();
    for agent in candidates {
        let Some(chat) = [Some(agent.command.as_str()), agent.twin.as_deref()]
            .into_iter()
            .flatten()
            .find(|command| agents::form_of(command) == Form::Chat)
        else {
            continue;
        };
        let Some(argv) = agents::acp_command_of(chat).and_then(words_of) else { continue };
        let Some(program) = agents::needs_of(chat) else { continue };
        if !found.contains(program) || agents::lacks_own_program(agent, found) {
            continue;
        }
        let on_click = fetches(program);
        if !on_click && Product::named(&agent.name).is_some() {
            continue;
        }
        if askers.iter().any(|known| known.name == agent.name) {
            continue;
        }
        askers.push(Asker { name: agent.name.clone(), chat: chat.to_string(), argv, on_click });
    }
    askers
}

// ---- what is kept -----------------------------------------------------------------------------------

/// What an agent and a project are called in a file name: the letters and digits of the agent, and a hash of both, so that
/// two that differ in what was left out do not share a file.
fn file_name(agent: &str, root: &Path) -> String {
    let letters: String = agent
        .chars()
        .map(|ch| if ch.is_ascii_alphanumeric() { ch.to_ascii_lowercase() } else { '-' })
        .collect::<String>()
        .split('-')
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    let hash = crate::sha256::hex(format!("{agent}\n{}", root.display()).as_bytes());
    format!("{}-{}.json", letters.chars().take(24).collect::<String>(), &hash[..12])
}

/// Where what an agent answered about a project is kept, in the folder of what Cursio remembers.
pub fn cache_file(dir: &Path, agent: &str, root: &Path) -> PathBuf {
    dir.join("asked").join(file_name(agent, root))
}

/// What was kept of an agent's answer about a project, if it was and can be read.
pub fn load(dir: &Path, agent: &str, root: &Path) -> Option<Cache> {
    let mut bytes = Vec::new();
    std::fs::File::open(cache_file(dir, agent, root)).ok()?.take(MOST_KEPT).read_to_end(&mut bytes).ok()?;
    let mut cache: Cache = serde_json::from_slice(&bytes).ok()?;
    if cache.agent != agent || Path::new(&cache.root) != root {
        return None;
    }
    for session in &mut cache.sessions {
        session.agent = cache.agent.clone();
    }
    Some(cache)
}

/// Keeps an answer: the file is written whole and put in its place, so that one that is read meanwhile is never half.
pub fn save(dir: &Path, cache: &Cache) -> std::io::Result<()> {
    let file = cache_file(dir, &cache.agent, Path::new(&cache.root));
    if let Some(folder) = file.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let part = file.with_extension("json.part");
    std::fs::write(&part, serde_json::to_vec(cache).map_err(std::io::Error::other)?)?;
    std::fs::rename(part, file)
}

// ---- asking -------------------------------------------------------------------------------------------

/// What an agent printed on its error output, as the reason: the last line it had, cut.
fn reason_of(printed: &str) -> Option<String> {
    let line = printed.lines().map(str::trim).rfind(|line| !line.is_empty())?;
    let line = line.strip_prefix("cursio: acp --list: ").unwrap_or(line);
    Some(line.chars().take(200).collect())
}

/// The command that asks: `cursio acp --list` for the folder, with the agent's own program and arguments after the
/// `--`. The program is looked for where a terminal would, which a window that was opened from the Dock does not have in
/// its own PATH, and the agent is given that PATH too, for the one that is a script of something else.
pub fn command_for(exe: &Path, root: &Path, argv: &[String]) -> Command {
    let mut argv = argv.to_vec();
    if let Some(found) = argv.first().and_then(|program| agents::find(program, &agents::search_dirs())) {
        argv[0] = found.to_string_lossy().into_owned();
    }
    let mut command = Command::new(exe);
    command.arg("acp").arg("--list").arg("--cwd").arg(root).arg("--").args(argv);
    if let Ok(path) = std::env::join_paths(agents::search_dirs()) {
        command.env("PATH", path);
    }
    command
}

/// Runs the command, and ends it when it takes longer than `within`: `cursio acp --list` is told to end (it ends the agent,
/// which it started in a group of its own), and what is still there a moment later is killed.
fn ask_with(mut command: Command, within: Duration) -> Result<Vec<Said>, String> {
    command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).process_group(0);
    let mut child = command.spawn().map_err(|error| format!("cannot run it: {error}"))?;
    let pid = child.id() as i32;
    let printed = |pipe: Option<Box<dyn Read + Send>>| {
        std::thread::spawn(move || {
            let mut text = String::new();
            if let Some(pipe) = pipe {
                let _ = pipe.take(MOST_PRINTED).read_to_string(&mut text);
            }
            text
        })
    };
    let out = printed(child.stdout.take().map(|pipe| Box::new(pipe) as Box<dyn Read + Send>));
    let err = printed(child.stderr.take().map(|pipe| Box::new(pipe) as Box<dyn Read + Send>));
    let began = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) => {}
            Err(_) => break None,
        }
        if began.elapsed() >= within {
            // SAFETY: signals the program that was just started, and the group of its own that it is the head of.
            unsafe {
                libc::kill(pid, libc::SIGTERM);
            }
            let until = Instant::now() + Duration::from_secs(2);
            while Instant::now() < until && matches!(child.try_wait(), Ok(None)) {
                std::thread::sleep(Duration::from_millis(20));
            }
            // SAFETY: as above.
            unsafe {
                libc::kill(-pid, libc::SIGKILL);
            }
            let _ = child.wait();
            let _ = (out.join(), err.join());
            return Err(format!("it did not answer in {} s", within.as_secs()));
        }
        std::thread::sleep(Duration::from_millis(25));
    };
    let (out, err) = (out.join().unwrap_or_default(), err.join().unwrap_or_default());
    let code = status.and_then(|status| status.code());
    if code != Some(0) {
        return Err(reason_of(&err).unwrap_or_else(|| match code {
            Some(code) => format!("it ended with code {code}"),
            None => "it was ended".to_string(),
        }));
    }
    let listed: Vec<Listed> = serde_json::from_str(out.trim()).map_err(|_| "what it said is not a list of sessions".to_string())?;
    // An empty list that has a reason is not an answer: the agent could not say (it wants signing in, it cannot list).
    if listed.is_empty()
        && let Some(why) = reason_of(&err)
    {
        return Err(why);
    }
    Ok(listed.into_iter().map(said_of).collect())
}

/// Asks the agent which sessions it has in the project, by running the command (`command_for`), and keeps what it says in
/// `dir`. What went wrong is the error, and what was kept stays as it was.
pub fn refresh(dir: &Path, command: Command, root: &Path, asker: &Asker, within: Duration) -> Result<Cache, String> {
    let mut sessions = ask_with(command, within)?;
    for session in &mut sessions {
        session.agent = asker.name.clone();
    }
    let cache = Cache { agent: asker.name.clone(), root: root.to_string_lossy().into_owned(), when: unix_now(), sessions };
    // An answer that cannot be kept is shown all the same: it is asked again the next time.
    let _ = save(dir, &cache);
    Ok(cache)
}

// ---- showing -------------------------------------------------------------------------------------------

/// The sessions to show of what the agents answered: those that were in the project (or a folder of it, `roots` being how
/// the project is written), not the ones that a file told of already (`known`, by id), no session twice, the newest first,
/// and what has no time last.
pub fn shown(caches: &[Cache], roots: &[PathBuf], known: &HashSet<&str>, most: usize) -> Vec<Said> {
    let mut all: Vec<Said> = Vec::new();
    for cache in caches {
        for session in &cache.sessions {
            let here = roots.iter().any(|root| Path::new(&session.cwd).starts_with(root));
            let twice = all.iter().any(|one| one.agent == cache.agent && one.id == session.id);
            if !here || twice || known.contains(session.id.as_str()) {
                continue;
            }
            all.push(Said { agent: cache.agent.clone(), ..session.clone() });
        }
    }
    all.sort_by(|a, b| b.at.cmp(&a.at).then_with(|| a.agent.cmp(&b.agent)).then_with(|| a.id.cmp(&b.id)));
    all.truncate(most);
    all
}

/// What is typed in a shell to go back to a session as a chat: the command that starts the agent as one, with `--resume`
/// before the `--` that its own command line follows. An id that is not what an agent writes as one is not typed.
pub fn resume_command(chat: &str, id: &str) -> Option<String> {
    if !acp::usable_id(id) {
        return None;
    }
    let (before, after) = chat.split_once(" -- ")?;
    Some(format!("{before} --resume {id} -- {after}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;

    fn found(programs: &[&str]) -> HashSet<String> {
        programs.iter().map(|program| program.to_string()).collect()
    }

    fn names(askers: &[Asker], on_click: bool) -> Vec<&str> {
        askers.iter().filter(|asker| asker.on_click == on_click).map(|asker| asker.name.as_str()).collect()
    }

    fn said(agent: &str, id: &str, cwd: &str, at: Option<u64>) -> Said {
        Said { agent: agent.into(), id: id.into(), cwd: cwd.into(), title: None, at }
    }

    fn cache(agent: &str, when: u64, sessions: Vec<Said>) -> Cache {
        Cache { agent: agent.into(), root: "/work/app".into(), when, sessions }
    }

    #[test]
    fn the_agents_that_are_asked_by_themselves_are_those_of_the_chat_list_that_are_there_and_have_no_files() {
        let candidates = agents::candidates(&Config::default());
        let askers = askers(&candidates, &found(&["cursor-agent", "dsh", "opencode", "omp", "claude", "codex", "gemini", "goose"]));
        // Of the chat list, there, and nothing that fetches: asked in the background.
        for name in ["Cursor Agent", "dsh", "OpenCode", "Gemini CLI", "Goose"] {
            assert!(names(&askers, false).contains(&name), "{name} is asked by itself: {askers:?}");
        }
        // omp has its files read, and claude and codex are not asked here, for they need npx, which is not there.
        for name in ["omp", "Claude Code", "Codex"] {
            assert!(!askers.iter().any(|asker| asker.name == name), "{name} is not asked: {askers:?}");
        }
        // What is not there is not asked.
        assert!(!askers.iter().any(|asker| asker.name == "Cline"));
        let cursor = askers.iter().find(|asker| asker.name == "Cursor Agent").unwrap();
        assert_eq!(cursor.argv, ["cursor-agent", "acp"]);
        assert_eq!(cursor.chat, "\"$CURSIO_BIN\" acp --name \"Cursor Agent\" -- cursor-agent acp");
        // dsh is only ever a chat, and is the entry itself.
        assert_eq!(askers.iter().find(|asker| asker.name == "dsh").unwrap().argv, ["dsh", "--profile", "acp"]);
    }

    #[test]
    fn the_agents_that_npx_would_fetch_wait_for_a_click_and_the_others_with_files_are_not_asked_at_all() {
        let candidates = agents::candidates(&Config::default());
        let askers = askers(&candidates, &found(&["npx", "claude", "codex", "omp", "cursor-agent"]));
        assert_eq!(names(&askers, true), ["Claude Code", "Codex"], "{askers:?}");
        assert_eq!(names(&askers, false), ["Cursor Agent"], "omp is read from its files");
        let codex = askers.iter().find(|asker| asker.name == "Codex").unwrap();
        assert_eq!(codex.argv, ["npx", "-y", "@agentclientprotocol/codex-acp"]);
        // The adapter of pi runs the pi that is installed: npx alone is no sign that there is one to ask.
        assert!(!askers.iter().any(|asker| asker.name == "pi"), "{askers:?}");
        let askers = super::askers(&candidates, &found(&["npx", "pi"]));
        assert_eq!(names(&askers, true), ["Claude Code", "Codex", "pi"], "{askers:?}");
        // Without npx there is no chat of Codex to ask.
        let askers = super::askers(&candidates, &found(&["claude", "codex", "omp"]));
        assert!(askers.is_empty(), "{askers:?}");
    }

    #[test]
    fn an_agent_that_the_user_listed_is_asked_when_it_is_a_chat_that_is_there() {
        let chat = |name: &str, program: &str| Agent {
            name: name.into(),
            command: format!("\"$CURSIO_BIN\" acp --name \"{name}\" -- {program}"),
            listed: true,
            twin: None,
        };
        let candidates = vec![
            chat("Mine", "mine --acp"),
            chat("Absent", "absent --acp"),
            // Needs a shell: a variable, a pipe.
            chat("Shelly", "env HOME=$HOME shelly"),
            chat("Piped", "piped | cat"),
            // Not a chat at all.
            Agent { name: "Plain".into(), command: "plain".into(), listed: true, twin: None },
        ];
        let askers = askers(&candidates, &found(&["mine", "env", "piped", "plain"]));
        assert_eq!(askers.len(), 1, "{askers:?}");
        assert_eq!((askers[0].name.as_str(), askers[0].argv.clone()), ("Mine", vec!["mine".to_string(), "--acp".to_string()]));
    }

    #[test]
    fn a_command_line_is_words_unless_a_shell_would_do_more_with_it() {
        let words = |line: &str| words_of(line);
        assert_eq!(words("dsh --profile acp"), Some(vec!["dsh".into(), "--profile".into(), "acp".into()]));
        assert_eq!(words("  junie --acp=true "), Some(vec!["junie".into(), "--acp=true".into()]));
        assert_eq!(words("agent --name 'two words' \"and \\\"more\\\"\""), Some(vec!["agent".into(), "--name".into(), "two words".into(), "and \"more\"".into()]));
        assert_eq!(words("agent ''"), Some(vec!["agent".into(), String::new()]));
        assert_eq!(words("npx -y @agentclientprotocol/codex-acp"), Some(vec!["npx".into(), "-y".into(), "@agentclientprotocol/codex-acp".into()]));
        for line in ["", "FOO=1 agent", "agent $HOME", "agent \"$HOME\"", "agent `date`", "agent | cat", "agent > file", "agent 'open", "agent *", "agent ~/x", "a && b"] {
            assert_eq!(words(line), None, "{line}");
        }
        // In single quotes a dollar is a dollar.
        assert_eq!(words("agent '$HOME'"), Some(vec!["agent".into(), "$HOME".into()]));
    }

    #[test]
    fn what_an_agent_answered_is_kept_one_file_for_each_agent_and_project_and_read_back() {
        let dir = std::env::temp_dir().join(format!("cursio-asked-{}-{}", std::process::id(), unix_now()));
        let root = Path::new("/work/app");
        let kept = Cache {
            agent: "Cursor Agent".into(),
            root: "/work/app".into(),
            when: 1_000,
            sessions: vec![
                Said { title: Some("Fix the parser".into()), ..said("", "s1", "/work/app", Some(500)) },
                said("", "s2", "/work/app/src", None),
            ],
        };
        assert_eq!(load(&dir, "Cursor Agent", root), None, "nothing is kept yet");
        save(&dir, &kept).expect("saved");
        let read = load(&dir, "Cursor Agent", root).expect("read back");
        assert_eq!(read.when, 1_000);
        assert_eq!(read.sessions.len(), 2);
        assert!(read.sessions.iter().all(|session| session.agent == "Cursor Agent"), "the agent is put in what is read");
        assert_eq!(read.sessions[0].title.as_deref(), Some("Fix the parser"));
        assert_eq!(read.sessions[1].title, None);
        assert_eq!(read.sessions[1].at, None);
        // Another agent or another project has a file of its own.
        assert_eq!(load(&dir, "dsh", root), None);
        assert_eq!(load(&dir, "Cursor Agent", Path::new("/work/other")), None);
        assert_ne!(cache_file(&dir, "Cursor Agent", root), cache_file(&dir, "Cursor Agent", Path::new("/work/other")));
        assert_ne!(cache_file(&dir, "Cursor Agent", root), cache_file(&dir, "Cursor-Agent!", root), "names that differ only in what is left out do not meet");
        // The file is small, and one that is not what it should be is no answer.
        let file = cache_file(&dir, "Cursor Agent", root);
        assert!(std::fs::metadata(&file).unwrap().len() < 1000);
        std::fs::write(&file, "{ not json").unwrap();
        assert_eq!(load(&dir, "Cursor Agent", root), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_agent_is_asked_again_after_ten_minutes_and_not_before() {
        let kept = cache("dsh", 1_000, Vec::new());
        assert!(due(None, 1_000));
        assert!(!due(Some(&kept), 1_000));
        assert!(!due(Some(&kept), 1_599));
        assert!(due(Some(&kept), 1_600));
        assert!(due(Some(&kept), 90_000));
        // An answer that is dated far ahead of the clock is not trusted to be recent.
        assert!(due(Some(&cache("dsh", 100_000, Vec::new())), 1_000));
        assert!(!due(Some(&cache("dsh", 1_100, Vec::new())), 1_000));
    }

    #[test]
    fn what_is_shown_is_the_projects_once_the_newest_first_and_not_what_a_file_told_of() {
        let roots = vec![PathBuf::from("/work/app")];
        let caches = vec![
            cache("Cursor Agent", 1, vec![
                said("", "c-old", "/work/app", Some(100)),
                said("", "c-new", "/work/app/src", Some(300)),
                said("", "c-other", "/work/another", Some(900)),
                said("", "c-same", "/work/app", Some(250)),
                said("", "c-same", "/work/app", Some(250)),
                said("", "c-none", "/work/app", None),
            ]),
            cache("dsh", 1, vec![said("", "d-mid", "/work/app", Some(200)), said("", "c-same", "/work/app", Some(250))]),
        ];
        let known: HashSet<&str> = ["d-mid"].into_iter().collect();
        let list = shown(&caches, &roots, &known, 12);
        let ids: Vec<(&str, &str)> = list.iter().map(|session| (session.agent.as_str(), session.id.as_str())).collect();
        // c-same of the other agent is the other agent's own; d-mid is a file's; c-other is another project's.
        assert_eq!(ids, [("Cursor Agent", "c-new"), ("Cursor Agent", "c-same"), ("dsh", "c-same"), ("Cursor Agent", "c-old"), ("Cursor Agent", "c-none")]);
        assert_eq!(shown(&caches, &roots, &known, 2).len(), 2, "at most so many");
        assert!(shown(&[], &roots, &known, 12).is_empty());
    }

    #[test]
    fn going_back_to_a_session_is_the_chat_command_with_the_session_before_the_agents_own_words() {
        let chat = "\"$CURSIO_BIN\" acp --name \"Cursor Agent\" -- cursor-agent acp";
        assert_eq!(
            resume_command(chat, "abc-123_x.y:z").as_deref(),
            Some("\"$CURSIO_BIN\" acp --name \"Cursor Agent\" --resume abc-123_x.y:z -- cursor-agent acp")
        );
        // What the user wrote of it stays.
        assert_eq!(
            resume_command("\"$CURSIO_BIN\" acp --approve read -- mine --acp -- x", "s1").as_deref(),
            Some("\"$CURSIO_BIN\" acp --approve read --resume s1 -- mine --acp -- x")
        );
        // An id that is typed in a shell is what an agent wrote and nothing that a shell would take for more.
        for id in ["", "a b", "a;b", "$(x)", "a/b", "'"] {
            assert_eq!(resume_command(chat, id), None, "{id}");
        }
        assert_eq!(resume_command("cursor-agent acp", "s1"), None, "that is no chat command");
    }

    /// A command that says what a real run says, without a real one.
    fn says(script: &str) -> Command {
        let mut command = Command::new("sh");
        command.arg("-c").arg(script);
        command
    }

    #[test]
    fn the_answer_of_a_run_is_the_sessions_it_printed_and_a_reason_is_what_it_said_on_the_error_output() {
        let two = r#"echo '[{"sessionId":"s1","cwd":"/work/app","title":"Fix it","updatedAt":"2025-10-29T14:22:15Z","resume":"session/load"},{"sessionId":"s2","cwd":"/work/app","resume":"session/resume"}]'"#;
        let list = ask_with(says(two), Duration::from_secs(20)).expect("an answer");
        assert_eq!(list.len(), 2);
        assert_eq!((list[0].id.as_str(), list[0].title.as_deref(), list[0].at), ("s1", Some("Fix it"), Some(1_761_747_735)));
        assert_eq!((list[1].title.clone(), list[1].at), (None, None));
        assert_eq!(list[1].title_said(), UNTITLED);

        // Nothing, and nothing to say of why: the agent has no sessions there, and that is an answer.
        assert_eq!(ask_with(says("echo '[]'"), Duration::from_secs(20)), Ok(Vec::new()));
        // Nothing, for a reason (what is said on the error output): not an answer.
        let wants = ask_with(says("echo '[]'; echo 'cursio: acp --list: it wants you signed in: Authentication required' >&2"), Duration::from_secs(20));
        assert_eq!(wants, Err("it wants you signed in: Authentication required".to_string()));
        // Sessions, and something said besides, are sessions.
        assert_eq!(ask_with(says(&format!("{two}; echo noise >&2")), Duration::from_secs(20)).expect("an answer").len(), 2);
        // The program ended badly, or said what is no list.
        assert_eq!(ask_with(says("echo 'cursio: acp: cannot run x: not found' >&2; exit 127"), Duration::from_secs(20)), Err("cursio: acp: cannot run x: not found".to_string()));
        assert_eq!(ask_with(says("exit 3"), Duration::from_secs(20)), Err("it ended with code 3".to_string()));
        assert!(ask_with(says("echo hello"), Duration::from_secs(20)).unwrap_err().contains("not a list"));
        assert!(ask_with(Command::new("/nonexistent/cursio"), Duration::from_secs(20)).unwrap_err().contains("cannot run"));
    }

    #[test]
    fn a_run_that_takes_too_long_is_ended_and_what_it_started_with_it() {
        let began = Instant::now();
        // The shell is the program, and the sleep is what it started: both are of the group that is ended.
        let answer = ask_with(says("sleep 60 & wait"), Duration::from_secs(1));
        assert_eq!(answer, Err("it did not answer in 1 s".to_string()));
        assert!(began.elapsed() < Duration::from_secs(10), "it was waited for: {:?}", began.elapsed());
    }

    #[test]
    fn the_answer_is_kept_and_what_was_kept_stays_when_it_is_not_given() {
        let dir = std::env::temp_dir().join(format!("cursio-asked-refresh-{}-{}", std::process::id(), unix_now()));
        let root = Path::new("/work/app");
        let asker = Asker { name: "Fake".into(), chat: String::new(), argv: vec!["fake".into()], on_click: false };
        let said_one = r#"echo '[{"sessionId":"new","cwd":"/work/app","title":"Newer","updatedAt":"2025-10-29T14:22:15Z","resume":"session/load"}]'"#;
        let before = unix_now();
        let answered = refresh(&dir, says(said_one), root, &asker, Duration::from_secs(20)).expect("an answer");
        assert!(answered.when >= before);
        assert_eq!((answered.agent.as_str(), answered.root.as_str()), ("Fake", "/work/app"));
        assert_eq!(answered.sessions.len(), 1);
        assert_eq!(answered.sessions[0].agent, "Fake");
        // It is kept: what is read back is what was answered.
        assert_eq!(load(&dir, "Fake", root), Some(answered.clone()));
        // Asked again, and it cannot say: the error is told, and the file is as it was.
        let failed = refresh(&dir, says("echo '[]'; echo 'cursio: acp --list: it wants you signed in' >&2"), root, &asker, Duration::from_secs(20));
        assert_eq!(failed, Err("it wants you signed in".to_string()));
        assert_eq!(load(&dir, "Fake", root), Some(answered.clone()));
        // Asked again, and there are none: that is the answer, and it is kept.
        let none = refresh(&dir, says("echo '[]'"), root, &asker, Duration::from_secs(20)).expect("an answer");
        assert!(none.sessions.is_empty());
        assert!(load(&dir, "Fake", root).expect("kept").sessions.is_empty());
        // The command that asks is `cursio acp --list` for the folder, with the agent's words after the `--`.
        let command = command_for(Path::new("/opt/cursio"), root, &["fake".to_string(), "--acp".to_string()]);
        let words: Vec<String> = command.get_args().map(|word| word.to_string_lossy().into_owned()).collect();
        assert_eq!(words, ["acp", "--list", "--cwd", "/work/app", "--", "fake", "--acp"]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
