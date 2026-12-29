//! The fourth pass of the audit `night_hostile_sessions`: the rows of the agents that were added last (Antigravity, Devin, Droid, Hermes, Gemini CLI, Grok) in the
//! matrix of what an agent said it has. They keep no session file that Cursio reads, so the file of Cursio's own (`asked::load`) is all there is to read for them, and
//! it is read by one door whatever the agent is called; each is a row all the same, beside the first two (Cursor Agent, OpenCode), with a file next to it that must be
//! read as it was. (The cell of a list that says one session twice is in `same_session_twice_tests`.)

use super::*;
use crate::testkit::matrix::Matrix;
use crate::testkit::scratch::Scratch;
use std::collections::HashSet;

/// The agents whose answer is kept in a file of Cursio's own, by the name that the chat list gives them.
const AGENTS: [&str; 8] = ["Antigravity", "Devin", "Droid", "Hermes", "Gemini CLI", "Grok", "Cursor Agent", "OpenCode"];

fn said_in(root: &Path, id: &str, title: &str, at: Option<u64>) -> Said {
    Said { agent: String::new(), id: id.into(), cwd: root.to_string_lossy().into_owned(), title: Some(title.into()), at }
}

fn cache_of(agent: &str, root: &Path, sessions: Vec<Said>) -> Cache {
    Cache { agent: agent.into(), root: root.to_string_lossy().into_owned(), machine: None, when: 1_700_000_000, sessions }
}

fn three(root: &Path) -> Vec<Said> {
    (1..=3).map(|n| said_in(root, &format!("s-{n}"), &format!("Fix {n}"), Some(1_700_000_000 + n))).collect()
}

fn utf16(utf8: &[u8]) -> Vec<u8> {
    [0xFF, 0xFE].into_iter().chain(String::from_utf8_lossy(utf8).encode_utf16().flat_map(u16::to_le_bytes)).collect()
}

/// What every cell asks once the damaged file is in place: nothing panics, what is read is of this agent and this folder or nothing, a list is made of it
/// whatever it says, and the file of another agent beside it is read as it was.
fn reads(dir: &Path, agent: &str, other: &str, root: &Path) -> Result<(), String> {
    let read = load(dir, None, agent, root);
    let _ = has_content(dir, agent, root, "s-1");
    let _ = older_than_pane(dir, agent, root, SystemTime::now());
    let _ = due(read.as_ref(), unix_now());
    if let Some(cache) = &read {
        if cache.agent != agent || Path::new(&cache.root) != root {
            return Err(format!("what was read is of {:?} in {:?}", cache.agent, cache.root));
        }
        let rows = shown(std::slice::from_ref(cache), &[root.to_path_buf()], &HashSet::new(), 100).rows;
        if rows.iter().any(|said| said.agent != agent) {
            return Err("a row of the list is of another agent".into());
        }
    }
    let beside = load(dir, None, other, root);
    if beside.as_ref().map(|cache| cache.sessions.len()) != Some(3) || beside.as_ref().is_some_and(|cache| cache.agent != other) {
        return Err(format!("the file of {other} beside it reads as {beside:?}"));
    }
    Ok(())
}

#[test]
fn no_two_agents_share_the_file_that_their_answer_is_kept_in() {
    let root = Path::new("/w/app");
    let names: HashSet<PathBuf> = AGENTS.iter().map(|agent| cache_file(Path::new("kept"), None, agent, root)).collect();
    assert_eq!(names.len(), AGENTS.len(), "one file for each agent: {names:?}");
    let far: HashSet<PathBuf> = AGENTS.iter().map(|agent| cache_file(Path::new("kept"), Some("work"), agent, root)).collect();
    assert!(far.is_disjoint(&names), "what another computer said is not what this one said");
}

#[test]
fn what_every_agent_that_is_asked_said_it_has_is_read_whatever_the_file_that_keeps_it_has_become() {
    let mut matrix = Matrix::new("asked, one row for each agent");
    for (n, agent) in AGENTS.iter().copied().enumerate() {
        let other = AGENTS[(n + 1) % AGENTS.len()];
        let root = Path::new("/w/app");
        let good = serde_json::to_vec(&cache_of(agent, root, three(root))).unwrap();
        let mut cells: Vec<(String, Vec<u8>)> = Vec::new();
        let mut add = |name: &str, bytes: Vec<u8>| cells.push((format!("{agent}: {name}"), bytes));
        add("empty file", Vec::new());
        add("cut in the middle", good[..good.len() / 2].to_vec());
        add("cut inside a multi-byte letter", {
            let mut cache = cache_of(agent, root, three(root));
            cache.sessions[0].title = Some("Исправь 🦀".into());
            let bytes = serde_json::to_vec(&cache).unwrap();
            let crab = bytes.windows(4).position(|window| window == "🦀".as_bytes()).unwrap();
            bytes[..crab + 2].to_vec()
        });
        add("NUL bytes only (1 MiB)", vec![0; 1 << 20]);
        add("NUL bytes after the good bytes", [good.clone(), vec![0; 4096]].concat());
        add("UTF-16 with a BOM", utf16(&good));
        add("one line of 20 MiB with no newline", vec![b'x'; 20 << 20]);
        add("the good bytes, then 20 MiB of one letter", [good.clone(), vec![b'x'; 20 << 20]].concat());
        add("a title of 900 KiB", {
            let mut cache = cache_of(agent, root, three(root));
            cache.sessions[0].title = Some("t".repeat(900 << 10));
            serde_json::to_vec(&cache).unwrap()
        });
        add("100,000 sessions", {
            let sessions = (0..100_000).map(|n| said_in(root, &format!("s-{n}"), "t", Some(1_700_000_000))).collect();
            serde_json::to_vec(&cache_of(agent, root, sessions)).unwrap()
        });
        // The most that is read of a file is 1 MiB (`MOST_KEPT`): sessions of one letter, as many as fit in it, are read whole and every one is made into a row.
        add("17,000 sessions, as many as fit in what is read", {
            let sessions = (0..17_000).map(|n| said_in(root, &format!("s{n}"), "t", Some(1_700_000_000))).collect();
            let bytes = serde_json::to_vec(&cache_of(agent, root, sessions)).unwrap();
            assert!(bytes.len() as u64 <= MOST_KEPT, "{} bytes are more than what is read of the file", bytes.len());
            bytes
        });
        add("the file of another agent in its place", serde_json::to_vec(&cache_of(other, root, three(root))).unwrap());
        for (name, bytes) in cells {
            let size = bytes.len() as u64;
            matrix.cell(&name, size, || {
                let scratch = Scratch::new("hostile-asked-fourth");
                let dir = scratch.create().to_path_buf();
                save(&dir, &cache_of(other, root, three(root))).unwrap();
                let file = cache_file(&dir, None, agent, root);
                std::fs::create_dir_all(file.parent().unwrap()).unwrap();
                std::fs::write(&file, &bytes).unwrap();
                reads(&dir, agent, other, root)
            });
        }
    }
    matrix.end();
}

#[test]
fn the_good_file_of_every_agent_is_read_back_whole_in_its_own_name() {
    let scratch = Scratch::new("asked-fourth-good");
    let dir = scratch.create().to_path_buf();
    let root = Path::new("/w/app");
    for agent in AGENTS {
        save(&dir, &cache_of(agent, root, three(root))).unwrap();
    }
    for agent in AGENTS {
        let read = load(&dir, None, agent, root).unwrap_or_else(|| panic!("{agent} said what it has"));
        assert_eq!(read.agent, agent);
        assert_eq!(read.sessions.len(), 3);
        assert!(read.sessions.iter().all(|said| said.agent == agent), "each session is of the agent whose file it is read from");
    }
}
