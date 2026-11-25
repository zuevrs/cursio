//! The fourth pass of the audit `night_hostile_sessions`: the rows of the agents that were added last for what they keep in files that Cursio reads and writes: their settings (`settings.json`,
//! `hooks.json`, `config.yaml` and Hermes's allowlist), and the table that `hermes sessions list` prints. Gemini CLI, Grok and Devin have their rows in `agent_files_tests::json_hooks_tests`; Droid
//! and Antigravity, whose files are not the shape of that table (it owes them a table of their own: its list `OWED`), and Hermes, whose config is YAML, are here. The agents keep no session file
//! that Cursio reads, so these are the readers there are. A cell is one damage of one file, and what is asked is what the person is owed whatever has happened to it: nothing panics; a file that
//! cannot be read is left exactly as it was and the person is told in words (never half written, never made into something else); a file that can is still the person's own after the verb, with
//! every key that was not Cursio's where it was; and the same verb twice is the same file.

use super::hermes_hooks::{ALLOWLIST_FILE, BLOCK, CONFIG_FILE, HERMES_EVENTS, allowlist_add, allowlist_has, allowlist_remove, command_for, config_add, config_remove, is_ours_command};
use super::hermes_sessions::parse as parse_table;
use super::yaml_block;
use crate::install::{Hooked, change_in_folder, hooked_in_folder};
use crate::testkit::matrix::Matrix;
use crate::testkit::mutate;
use crate::testkit::scratch::Scratch;
use serde_json::{Map, Value};
use std::path::{Path, PathBuf};

// ---- the settings files of the agents ----------------------------------------------------------------------------------------------------

/// The agents whose hooks Cursio writes into JSON files of settings of a shape that the table of the writers has no row for, by the word that `cursio hooks install` takes.
const JSON_AGENTS: [&str; 2] = ["droid", "antigravity"];

/// How many times the size of a file of settings a cell may hold at once. A file of 1 MiB or more is a known cost, said here and in the report: the reader holds the text, the tree that is made of it,
/// the text that is written again and the copy that is kept beside the file; it was measured at seven times for a string of 20 MiB, and a size that was cut would cut the files that people have
/// (`~/.claude.json` is one). The matrix of the writers says the same of a file of 5 MB. A file of 100,000 keys costs more for each byte, since a key of seven letters is a node of the tree of some
/// hundred and fifty bytes, and the cell holds two trees (the file as it was and what the verb wrote): it was measured at thirty-five times.
fn times_for(name: &str, size: u64) -> u64 {
    if name.ends_with(" keys") {
        40
    } else if size >= 1 << 20 {
        14
    } else {
        3
    }
}

/// What a file of settings holds that Cursio adds to: the keys that are not the person's own to be kept as they were.
const OURS: [&str; 3] = ["hooks", "cursio", "approvals"];

/// A number that no float holds: the settings are written again as JSON, and a number that is changed by that is a loss of the person's own.
const BIG_NUMBER: &str = "12345678901234567890123";

fn files_under(root: &Path) -> Vec<PathBuf> {
    fn walk(base: &Path, here: &Path, into: &mut Vec<PathBuf>) {
        let Ok(entries) = std::fs::read_dir(here) else { return };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(base, &path, into);
            } else if let Ok(way) = path.strip_prefix(base) {
                into.push(way.to_path_buf());
            }
        }
    }
    let mut found = Vec::new();
    walk(root, root, &mut found);
    found.sort();
    found
}

/// The files that an install makes for `agent` in a folder that has nothing, as the ways from the folder that holds the agent's own (Antigravity's is beside it, in `config`).
fn places_of(agent: &str) -> Vec<PathBuf> {
    let scratch = Scratch::new("settings-places");
    let root = scratch.create().to_path_buf();
    let folder = root.join("agent");
    std::fs::create_dir_all(&folder).unwrap();
    let (_, problem) = change_in_folder("install", agent, &folder);
    let mut places: Vec<PathBuf> = files_under(&root).into_iter().filter(|way| way.extension().is_some_and(|extension| extension == "json")).collect();
    assert!(!places.is_empty(), "an install of {agent} in an empty folder made no file: {problem:?}");
    if agent == "droid" {
        // Droid reads the `settings.json` beside its `hooks.json` too, and puts Cursio's hooks in it where the person keeps their own there: an install makes none in an empty folder, and a damaged one is read.
        places.push(Path::new("agent").join("settings.json"));
    }
    places
}

fn without_mark(bytes: &[u8]) -> &[u8] {
    bytes.strip_prefix(&[0xEF, 0xBB, 0xBF][..]).unwrap_or(bytes)
}

fn json_of(bytes: &[u8]) -> Option<Map<String, Value>> {
    match serde_json::from_slice::<Value>(without_mark(bytes)).ok()? {
        Value::Object(map) => Some(map),
        _ => None,
    }
}

/// What the person's own file says: the object that it is, or an object of nothing where it has nothing in it (a file that is blank, by any white space that text has, is one that the settings are
/// made in: `install::parse_json`), or none where it is not JSON.
fn was_of(bytes: &[u8]) -> Option<Map<String, Value>> {
    if std::str::from_utf8(without_mark(bytes)).is_ok_and(|text| text.trim().is_empty()) { Some(Map::new()) } else { json_of(bytes) }
}

/// The damages of a file of settings that is JSON: what the person's editor, a copy, a disk or a program of another sort has made of it.
fn json_damages() -> Vec<(String, Vec<u8>)> {
    let good = "{\n  \"cursio_audit_marker\": \"the person's own value \\ud83e\\udd80\",\n  \"nested\": {\"keep\": [1, 2.5, null, true]},\n  \"other_list\": [\"a\", \"b\"]\n}\n".as_bytes().to_vec();
    let mut cells: Vec<(String, Vec<u8>)> = Vec::new();
    let mut add = |name: &str, bytes: Vec<u8>| cells.push((name.to_string(), bytes));
    add("the file as the person has it", good.clone());
    add("CRLF line ends", String::from_utf8(good.clone()).unwrap().replace('\n', "\r\n").into_bytes());
    add("UTF-8 BOM before the file", [vec![0xEF, 0xBB, 0xBF], good.clone()].concat());
    add("empty file", Vec::new());
    add("a space and a newline only", b" \n".to_vec());
    add("cut in the middle", good[..good.len() / 2].to_vec());
    add("cut inside a multi-byte letter", {
        let mut bytes = b"{\"cursio_audit_marker\": \"".to_vec();
        bytes.extend("\u{1f980}".as_bytes());
        bytes.truncate(bytes.len() - 2);
        bytes
    });
    add("no closing brace", good[..good.len() - 2].to_vec());
    add("a comment line before the object", [b"// the person's note\n".to_vec(), good.clone()].concat());
    add("a trailing comma", b"{\"cursio_audit_marker\": 1,}".to_vec());
    add("single quotes", b"{'cursio_audit_marker': 1}".to_vec());
    add("NUL bytes only (1 MiB)", vec![0; 1 << 20]);
    add("NUL bytes after the good bytes", [good.clone(), vec![0; 4096]].concat());
    add("UTF-16 with a BOM", [vec![0xFF, 0xFE], String::from_utf8_lossy(&good).encode_utf16().flat_map(u16::to_le_bytes).collect::<Vec<u8>>()].concat());
    add("a Latin-1 letter in a string", b"{\"cursio_audit_marker\": \"caf\xe9\"}".to_vec());
    add("a lone surrogate in a string", b"{\"cursio_audit_marker\": \"\\ud800\"}".to_vec());
    add("a list at the top", b"[1, 2, 3]".to_vec());
    add("a string at the top", b"\"text\"".to_vec());
    add("null at the top", b"null".to_vec());
    add("a number at the top", b"7".to_vec());
    add("hooks is a list", b"{\"cursio_audit_marker\": 1, \"hooks\": []}".to_vec());
    add("hooks is a string", b"{\"cursio_audit_marker\": 1, \"hooks\": \"x\"}".to_vec());
    add("hooks is null", b"{\"cursio_audit_marker\": 1, \"hooks\": null}".to_vec());
    add("hooks is a number", b"{\"cursio_audit_marker\": 1, \"hooks\": 7}".to_vec());
    add("the events are strings, numbers and null", b"{\"cursio_audit_marker\": 1, \"hooks\": {\"Stop\": \"x\", \"PostToolUse\": 7, \"PreToolUse\": null, \"SessionStart\": {}}}".to_vec());
    add("an event whose list has a string, a number and null in it", b"{\"cursio_audit_marker\": 1, \"hooks\": {\"Stop\": [\"x\", 7, null, {}, []]}}".to_vec());
    add("an entry whose hooks are no list", b"{\"cursio_audit_marker\": 1, \"hooks\": {\"Stop\": [{\"hooks\": \"x\"}, {\"hooks\": [1, null]}]}}".to_vec());
    add("a hook of another program", b"{\"cursio_audit_marker\": 1, \"hooks\": {\"Stop\": [{\"hooks\": [{\"type\": \"command\", \"command\": \"echo done\"}]}]}}".to_vec());
    add("a hook of the name that Cursio's has, that is no object", b"{\"cursio_audit_marker\": 1, \"cursio\": \"x\"}".to_vec());
    add("the same key twice", b"{\"cursio_audit_marker\": 1, \"cursio_audit_marker\": 2}".to_vec());
    add("a number that no float holds, as a key's value", format!("{{\"cursio_audit_marker\": {BIG_NUMBER}}}").into_bytes());
    add("a number too big for a float", b"{\"cursio_audit_marker\": 1e999}".to_vec());
    add("one line of 20 MiB with no newline", vec![b'x'; 20 << 20]);
    add("the good bytes, then 20 MiB of one letter", [good.clone(), vec![b'x'; 20 << 20]].concat());
    add("a string of 20 MiB (JSON all the same)", [b"{\"cursio_audit_marker\": \"".to_vec(), vec![b'x'; 20 << 20], b"\"}".to_vec()].concat());
    add("a list nested 10,000 deep in a value", {
        let mut bytes = b"{\"cursio_audit_marker\": ".to_vec();
        bytes.extend(b"[".repeat(10_000));
        bytes.extend(b"]".repeat(10_000));
        bytes.extend(b"}");
        bytes
    });
    add("100,000 keys", {
        let mut bytes = b"{\"cursio_audit_marker\": 1".to_vec();
        for n in 0..100_000 {
            bytes.extend(format!(",\"k{n}\":{n}").bytes());
        }
        bytes.extend(b"}");
        bytes
    });
    cells
}

/// What is said of one verb on one file: the file as it was before the verb and as it is now (none: it is not there), whether any file of the agent changed, the person's own
/// object as it was in the first place (none: it cannot be read), and what the person was told.
fn judge(verb: &str, before: Option<&[u8]>, after: Option<&[u8]>, any_changed: bool, was: Option<&Map<String, Value>>, problem: Option<&str>) -> Result<(), String> {
    let Some(after) = after else {
        // The file is gone: only one that said nothing of the person's own can go.
        return match was {
            Some(map) if map.keys().all(|key| OURS.contains(&key.as_str())) => Ok(()),
            _ => Err(format!("{verb} took the file away")),
        };
    };
    if Some(after) == before {
        return match (was, problem) {
            (None, None) => Err(format!("{verb} said nothing of a file that it cannot read")),
            (Some(_), None) if verb == "install" && !any_changed => Err("an install said nothing and changed nothing".to_string()),
            _ => Ok(()),
        };
    }
    let Some(was) = was else { return Err(format!("{verb} changed a file that it could not read: {} bytes now", after.len())) };
    let Some(now) = json_of(after) else { return Err(format!("{verb} left a file that is not a JSON object: {}", mutate::show(&after[..after.len().min(200)]))) };
    for (key, value) in was.iter().filter(|(key, _)| !OURS.contains(&key.as_str())) {
        if now.get(key) != Some(value) {
            return Err(format!("{verb} changed the person's `{key}`: {value} became {:?}", now.get(key)));
        }
    }
    if let Some(problem) = problem {
        return Err(format!("{verb} changed the file and says a problem too: {problem}"));
    }
    Ok(())
}

/// One file of one agent in one damage, taken through every verb.
fn cell_of(agent: &str, places: &[PathBuf], place: &Path, damaged: &[u8]) -> Result<(), String> {
    let scratch = Scratch::new("settings-damage");
    let root = scratch.create().to_path_buf();
    let folder = root.join("agent");
    std::fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
    let file = root.join(place);
    std::fs::create_dir_all(file.parent().unwrap()).map_err(|error| error.to_string())?;
    std::fs::write(&file, damaged).map_err(|error| error.to_string())?;
    let state = || -> Vec<Option<Vec<u8>>> { places.iter().map(|way| std::fs::read(root.join(way)).ok()).collect() };
    let mine = places.iter().position(|way| way == place).ok_or("the place is not one of the places")?;
    let was = was_of(damaged);
    let at_start = state();
    // Looking changes nothing.
    let _ = hooked_in_folder(agent, &folder);
    if state() != at_start {
        return Err("looking at the files changed them".to_string());
    }
    let (_, problem) = change_in_folder("install", agent, &folder);
    let installed = state();
    judge("install", Some(damaged), installed[mine].as_deref(), installed != at_start, was.as_ref(), problem.as_deref())?;
    let (_, again) = change_in_folder("install", agent, &folder);
    if state() != installed {
        return Err("an install that was said twice changed the files twice".to_string());
    }
    if again.is_some() != problem.is_some() {
        return Err(format!("the first install said {problem:?} and the second {again:?}"));
    }
    let (_, took) = change_in_folder("uninstall", agent, &folder);
    let last = state();
    judge("uninstall", installed[mine].as_deref(), last[mine].as_deref(), last != installed, was.as_ref(), took.as_deref())?;
    if problem.is_none() && was.is_some() {
        let standing = hooked_in_folder(agent, &folder).0;
        if !matches!(standing, Hooked::No | Hooked::NotHere) {
            return Err(format!("after an uninstall the hooks stand as {standing:?}"));
        }
    }
    Ok(())
}

#[test]
fn the_settings_of_droid_and_antigravity_are_kept_whole_or_left_alone_whatever_they_have_become() {
    let mut matrix = Matrix::new("settings of droid and antigravity");
    for agent in JSON_AGENTS {
        let places = places_of(agent);
        for place in &places {
            for (name, bytes) in json_damages() {
                let size = bytes.len() as u64;
                let label = format!("{agent} {}: {name}", place.display());
                matrix.cell_costing(&label, size, 1, times_for(&name, size), || cell_of(agent, &places, place, &bytes));
            }
        }
    }
    matrix.end();
}

/// The settings of Hermes, as its own program writes them. Hermes is never written to on Windows (its hooks were never seen to run there), so these cells are the Unix's to run: on a Windows the
/// install says so and the files stay as they were, which is all that they ask of it there.
#[test]
fn the_settings_and_the_allowlist_of_hermes_are_kept_whole_or_left_alone_whatever_they_have_become() {
    let yaml: Vec<(String, Vec<u8>)> = vec![
        ("the file as the person has it".into(), b"# the person's own words\nmodel: x\nagent:\n  max_turns: 90\n".to_vec()),
        ("no final line end".into(), b"# the person's own words\nmodel: x".to_vec()),
        ("CRLF line ends".into(), b"# the person's own words\r\nmodel: x\r\n".to_vec()),
        ("empty file".into(), Vec::new()),
        ("a hooks: of the person's own".into(), b"# the person's own words\nhooks:\n  pre_llm_call:\n    - command: \"echo\"\n".to_vec()),
        ("a hooks written in braces".into(), b"{hooks: {}}\n".to_vec()),
        ("a list at the top".into(), b"- a\n- b\n".to_vec()),
        ("NUL bytes only (1 MiB)".into(), vec![0; 1 << 20]),
        ("a Latin-1 letter in a comment".into(), b"# caf\xe9\nmodel: x\n".to_vec()),
    ];
    let mut matrix = Matrix::new("settings of hermes");
    for (name, bytes) in &yaml {
        matrix.cell(&format!("{CONFIG_FILE}: {name}"), bytes.len() as u64, || {
            let scratch = Scratch::new("hermes-damage");
            let folder = scratch.create().to_path_buf();
            std::fs::write(folder.join(CONFIG_FILE), bytes).map_err(|error| error.to_string())?;
            let (_, problem) = change_in_folder("install", "hermes", &folder);
            let installed = std::fs::read(folder.join(CONFIG_FILE)).map_err(|error| error.to_string())?;
            if installed != *bytes && !installed.starts_with(bytes.strip_suffix(b"\n").unwrap_or(bytes)) {
                return Err("an install changed what the person had written".to_string());
            }
            if installed == *bytes && problem.is_none() {
                return Err("an install said nothing and changed nothing".to_string());
            }
            let (_, took) = change_in_folder("uninstall", "hermes", &folder);
            let last = std::fs::read(folder.join(CONFIG_FILE)).map_err(|error| error.to_string())?;
            if problem.is_none() && took.is_none() && last != *bytes {
                return Err(format!("an uninstall left {} bytes where there were {}", last.len(), bytes.len()));
            }
            Ok(())
        });
    }
    for (name, bytes) in json_damages() {
        let size = bytes.len() as u64;
        matrix.cell_costing(&format!("{ALLOWLIST_FILE}: {name}"), size, 1, times_for(&name, size), || {
            let scratch = Scratch::new("hermes-allowlist-damage");
            let folder = scratch.create().to_path_buf();
            std::fs::write(folder.join(CONFIG_FILE), "# the person's own words\nmodel: x\n").map_err(|error| error.to_string())?;
            let file = folder.join(ALLOWLIST_FILE);
            std::fs::write(&file, &bytes).map_err(|error| error.to_string())?;
            let was = was_of(&bytes);
            let (_, problem) = change_in_folder("install", "hermes", &folder);
            let installed = std::fs::read(&file).ok();
            // A refusal leaves the file alone; where it was written the person's keys are what they were.
            if was.is_none() && installed.as_deref() != Some(&bytes[..]) {
                return Err("an install changed an allowlist that it could not read".to_string());
            }
            if let (Some(was), Some(installed)) = (&was, &installed)
                && let Some(now) = json_of(installed)
            {
                for (key, value) in was.iter().filter(|(key, _)| !OURS.contains(&key.as_str())) {
                    if now.get(key) != Some(value) {
                        return Err(format!("an install changed the person's `{key}` (told: {problem:?})"));
                    }
                }
            }
            Ok(())
        });
    }
    matrix.end();
}

// ---- the text of the settings of Hermes ---------------------------------------------------------------------------------------------------

/// A `config.yaml` as a person has it: comments, nested keys, a list, a string with a colon in it, and lines that look like the key of the block.
const CONFIG: &str = "# my Hermes\nmodel: gpt\nagent:\n  max_turns: 90\n  hooks_auto_accept: false\nterminal:\n  - a: 1\n  - b: \"hooks: nope\"\n# hooks: in a comment\n  # indented hooks: too\n";

fn yaml_corpus() -> Vec<Vec<u8>> {
    let mut corpus: Vec<Vec<u8>> = vec![CONFIG.as_bytes().to_vec(), b"".to_vec(), b"\n".to_vec(), b"model: x".to_vec(), b"---\nmodel: x\n...\n".to_vec()];
    corpus.push(CONFIG.replace('\n', "\r\n").into_bytes());
    corpus.push(format!("\u{feff}{CONFIG}").into_bytes());
    corpus.push(b"hooks: {}\n".to_vec());
    corpus.push(b"\"hooks\": []\n".to_vec());
    corpus.push(b"hooks :\n  x: 1\n".to_vec());
    corpus.push(b"mcp_servers:\n  a:\n    command: x\n    args: [\"y\"]\n  \"b c\":\n    url: \"http://h\"\n".to_vec());
    corpus.push(b"# >>> Cursio hooks >>> x\nhooks:\n# <<< Cursio hooks <<<\n".to_vec());
    corpus
}

#[test]
fn what_the_block_of_cursio_adds_to_a_config_yaml_comes_out_byte_for_byte_and_goes_in_once() {
    let command = command_for("/Applications/Cursio.app/Contents/MacOS/cursio");
    let mut changed = 0usize;
    let ran = mutate::run("hermes config.yaml block", &yaml_corpus(), 6000, 0x4845_524d, |bytes| {
        let Ok(text) = std::str::from_utf8(bytes) else { return };
        let added = config_add(Some(text), &command);
        let _ = config_remove(Some(text));
        let _ = yaml_block::seen(Some(text), &BLOCK);
        let _ = yaml_block::names_under(text, "mcp_servers");
        // A line end that is a carriage return and no line feed is none that a program of any system writes; a text that has the marks of the block has it already.
        if text.replace("\r\n", "").contains('\r') || text.contains("# >>> Cursio") || text.contains("# <<< Cursio") {
            return;
        }
        let Ok(Some(new)) = added else { return };
        changed += 1;
        let kept = text.strip_suffix('\n').map_or(text, |whole| whole.strip_suffix('\r').unwrap_or(whole));
        assert!(new.starts_with(kept), "what the person wrote is kept first: {new:?}");
        assert_eq!(config_remove(Some(&new)), Ok(Some(text.to_string())), "taken out again it is what it was: {new:?}");
        assert_eq!(config_add(Some(&new), &command), Ok(None), "the same block again changes nothing: {new:?}");
        let seen = yaml_block::seen(Some(&new), &BLOCK).expect("the block that was written is read");
        assert!(seen.body.is_some() && seen.own_line.is_none(), "the block that was written is the only one: {new:?}");
    });
    assert!(ran >= 6000);
    assert!(changed > 100, "the texts that the block was put into were few: {changed}");
}

#[test]
fn the_allowlist_of_hermes_keeps_every_entry_that_is_not_cursios_through_an_add_and_a_remove() {
    let command = command_for("/Applications/Cursio.app/Contents/MacOS/cursio");
    let own = r#"{"approvals": [{"approved_at": "2026-01-01T00:00:00Z", "command": "/usr/bin/my-hook", "event": "pre_llm_call", "script_mtime_at_approval": 1.5}], "extra": {"n": [1, 2]}}"#;
    let corpus: Vec<Vec<u8>> = vec![
        own.as_bytes().to_vec(),
        b"{}".to_vec(),
        b"{\"approvals\": []}".to_vec(),
        b"{\"approvals\": {}}".to_vec(),
        b"{\"approvals\": [1, \"a\", null, {}, []]}".to_vec(),
        format!("{{\"approvals\": [{{\"command\": {}, \"event\": \"post_llm_call\"}}]}}", serde_json::to_string(&command).unwrap()).into_bytes(),
        b"[]".to_vec(),
        b"".to_vec(),
    ];
    let ran = mutate::run("hermes allowlist", &corpus, 6000, 0x414c_4f57, |bytes| {
        let Ok(text) = std::str::from_utf8(bytes) else { return };
        let _ = allowlist_has(Some(text), &command);
        let _ = allowlist_remove(Some(text));
        let Ok(Some(new)) = allowlist_add(Some(text), &command, "2026-11-25T00:00:00Z") else { return };
        let (Some(before), Some(after)) = (was_of(text.as_bytes()), json_of(new.as_bytes())) else {
            panic!("an allowlist that is no object was written to: {text:?} became {new:?}");
        };
        for (key, value) in before.iter().filter(|(key, _)| key.as_str() != "approvals") {
            assert_eq!(after.get(key), Some(value), "the person's `{key}` is kept");
        }
        let kept = |map: &Map<String, Value>| -> Vec<Value> {
            map.get("approvals").and_then(Value::as_array).into_iter().flatten().filter(|entry| !entry.get("command").and_then(Value::as_str).is_some_and(is_ours_command)).cloned().collect()
        };
        assert_eq!(kept(&before), kept(&after), "the entries that are not Cursio's are kept, in their order");
        assert_eq!(allowlist_has(Some(&new), &command), Ok(HERMES_EVENTS.len()));
        assert_eq!(allowlist_add(Some(&new), &command, "2026-11-26T00:00:00Z"), Ok(None), "the same pairs again change nothing");
        let removed = allowlist_remove(Some(&new)).expect("what was added is taken out");
        let after_removal = json_of(removed.as_deref().unwrap_or(&new).as_bytes()).expect("an object");
        assert_eq!(kept(&before), kept(&after_removal), "what is not Cursio's comes out of an add and a remove as it was");
    });
    assert!(ran >= 6000);
}

// ---- the table of `hermes sessions list` --------------------------------------------------------------------------------------------------

const NOW: u64 = 1_795_348_800;

fn id(n: usize) -> String {
    format!("local-{n:08x}{}", "5e".repeat(28))
}

/// A table as the program prints it: the title in 32 columns, the folder in 20, the time in 13, then the id.
fn table(rows: usize, title: impl Fn(usize) -> String) -> String {
    let mut text = format!("{:<32} {:<20} {:<13} {}\n", "Title", "Workspace", "Last Active", "ID");
    text.push_str(&"\u{2500}".repeat(110));
    text.push('\n');
    for n in 0..rows {
        text.push_str(&format!("{:<32} {:<20} {:<13} {}\n", title(n), "app", "6h ago", id(n)));
    }
    text
}

#[test]
fn the_table_that_hermes_prints_is_read_whatever_has_happened_to_it_and_every_good_line_is_still_a_row() {
    let good = table(4, |n| format!("Fix number {n}"));
    let header = good.lines().next().unwrap().to_string();
    let cells: Vec<(String, String, usize, usize)> = vec![
        // The name, the text, the rows that must be read, and the lines that must be left out.
        ("a good table".into(), good.clone(), 4, 0),
        ("empty".into(), String::new(), 0, 0),
        ("a table of none".into(), "No sessions found.\n".into(), 0, 0),
        ("the header only".into(), header.clone(), 0, 0),
        ("CRLF line ends".into(), good.replace('\n', "\r\n"), 4, 0),
        ("a colour on each line".into(), good.lines().map(|line| format!("\u{1b}[32m{line}\u{1b}[0m\n")).collect::<String>(), 4, 0),
        ("a colour that is never closed".into(), format!("{good}\u{1b}[31"), 4, 0),
        ("a footer line".into(), format!("{good}4 sessions\n"), 4, 1),
        ("a line cut in the id".into(), format!("{good}{:<32} {:<20} {:<13} local-ab\n", "Cut", "app", "1h ago"), 4, 1),
        ("a line with a tab where the columns are".into(), format!("{good}Tabbed\tapp\t1h ago\t{}\n", id(9)), 4, 0),
        ("a NUL byte in a title".into(), good.replacen("Fix number 1", "Fix\0number 1", 1), 4, 0),
        ("100,000 rows".into(), table(100_000, |n| format!("Row {n}")), 100_000, 0),
        ("100,000 lines that are no row".into(), format!("{good}{}", "x\n".repeat(100_000)), 4, 100_000),
        ("one line of 1 MiB".into(), format!("{good}{}\n", "y".repeat(1 << 20)), 4, 1),
        ("a title of 500 KiB that has no space in it".into(), table(1, |_| "t".repeat(500 << 10)), 0, 1),
        ("the header said 10,000 times".into(), format!("{good}{}", "Title Workspace Last Active ID\n".repeat(10_000)), 4, 10_000),
        ("an id of 1 MiB".into(), format!("{good}{:<32} {:<20} {:<13} {}\n", "Long", "app", "1h ago", "z".repeat(1 << 20)), 4, 0),
    ];
    let mut matrix = Matrix::new("hermes table");
    for (name, text, rows, left_out) in cells {
        matrix.cell(&name, text.len() as u64, || match parse_table(&text, NOW) {
            Ok(table) if table.rows.len() >= rows && table.left_out >= left_out => {
                // A row is what it says: a whole id, and a folder that is a name.
                match table.rows.iter().find(|row| row.id.len() < 16 || row.workspace.chars().any(char::is_control)) {
                    Some(row) => Err(format!("a row that was read wrongly: {row:?}")),
                    None => Ok(()),
                }
            }
            Ok(table) => Err(format!("{} rows and {} left out, where {rows} and {left_out} were expected", table.rows.len(), table.left_out)),
            // The text is no table: it is said so, in words, and no row is made of it.
            Err(why) if rows == 0 && !why.is_empty() => Ok(()),
            Err(why) => Err(format!("a table that has rows was refused: {why:?}")),
        });
    }
    matrix.end();
}

#[test]
fn the_table_of_hermes_with_any_cut_or_mutation_is_read_without_a_panic_and_never_to_a_row_with_a_cut_id() {
    let corpus: Vec<Vec<u8>> = vec![table(4, |n| format!("Fix number {n}")).into_bytes(), table(2, |_| "\u{2014}".to_string()).into_bytes(), "No sessions found.\n".as_bytes().to_vec()];
    let ran = mutate::run("hermes sessions table", &corpus, 5000, 0x5441_424c, |bytes| {
        let text = String::from_utf8_lossy(bytes);
        if let Ok(table) = parse_table(&text, NOW) {
            for row in &table.rows {
                assert!(row.id.len() >= 16 && !row.id.contains(char::is_whitespace), "a row whose id is cut or has a space in it: {row:?}");
                assert!(row.title.as_deref().is_none_or(|title| !title.chars().any(char::is_control)), "a title with a control character: {row:?}");
            }
        }
    });
    assert!(ran >= 5000);
}
