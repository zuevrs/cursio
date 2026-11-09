//! The night audit `night_hostile_sessions`, the row of what an agent said it has (`asked::load`: Cursor Agent and OpenCode keep no file
//! that Cursio reads, so what they said is kept in a file of Cursio's own, one for each agent and folder). The file is Cursio's, written
//! whole or not at all (`atomic_file`), so a damage is a damaged disk and not a hostile writer; what is asked is the same all the same:
//! no panic, nothing held beyond three times what the file is, and a file that cannot be used is no answer (the agent is asked again),
//! never a list with something wrong in it, and never a harm to the cache of another folder beside it.

use super::*;
use crate::testkit::matrix::Matrix;
use serde_json::Value;
use crate::testkit::scratch::Scratch;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt as _;
#[cfg(unix)]
use crate::os_fs::symlink;

const AGENT: &str = "Cursor Agent";

fn said(id: &str) -> Said {
    Said { agent: String::new(), id: id.into(), cwd: "/w/app".into(), title: Some(format!("Fix {id}")), at: Some(1_700_000_000) }
}

fn cache_of(root: &str) -> Cache {
    Cache { agent: AGENT.into(), root: root.into(), machine: None, when: 1_700_000_000, sessions: vec![said("s-1"), said("s-2"), said("s-3")] }
}

/// A folder of what is remembered, with the good file of `/w/other` in it (the file beside the damaged one), and the place of the
/// damaged one.
fn remembered(scratch: &Scratch) -> (PathBuf, PathBuf) {
    let dir = scratch.create().to_path_buf();
    save(&dir, &cache_of("/w/other")).unwrap();
    let file = cache_file(&dir, None, AGENT, Path::new("/w/app"));
    (dir, file)
}

/// What every cell asks once the damaged file is in place: nothing panics, what is read is what the file was made to say or nothing,
/// and the file beside it is read as it was.
fn reads(dir: &Path) -> Result<Option<Cache>, String> {
    let read = load(dir, None, AGENT, Path::new("/w/app"));
    let _ = has_content(dir, AGENT, Path::new("/w/app"), "s-1");
    let _ = older_than_pane(dir, AGENT, Path::new("/w/app"), SystemTime::now());
    let _ = due(read.as_ref(), unix_now());
    let mut beside = cache_of("/w/other");
    for session in &mut beside.sessions {
        session.agent = AGENT.into();
    }
    let other = load(dir, None, AGENT, Path::new("/w/other"));
    if other.as_ref() != Some(&beside) {
        return Err(format!("the file beside it reads as {other:?}"));
    }
    if let Some(cache) = &read
        && (cache.agent != AGENT || cache.root != "/w/app" || cache.sessions.iter().any(|said| said.agent != AGENT))
    {
        return Err(format!("what was read is of {:?} in {:?}", cache.agent, cache.root));
    }
    Ok(read)
}

fn nested(depth: usize, open: &[u8], close: &[u8]) -> Vec<u8> {
    [open.repeat(depth), b"1".to_vec(), close.repeat(depth)].concat()
}

fn utf16(utf8: &[u8]) -> Vec<u8> {
    [0xFF, 0xFE].into_iter().chain(String::from_utf8_lossy(utf8).encode_utf16().flat_map(u16::to_le_bytes)).collect()
}

#[test]
fn what_an_agent_said_it_has_is_read_whatever_the_file_that_keeps_it_has_become() {
    let good = serde_json::to_vec(&cache_of("/w/app")).unwrap();
    let mut matrix = Matrix::new("asked");
    let mut cells: Vec<(String, Vec<u8>)> = Vec::new();
    let mut add = |name: &str, bytes: Vec<u8>| cells.push((name.to_string(), bytes));
    add("empty file", Vec::new());
    add("cut in the middle of the file", good[..good.len() / 2].to_vec());
    add("cut inside a multi-byte letter", {
        let mut cache = cache_of("/w/app");
        cache.sessions[0].title = Some("Исправь 🦀".into());
        let bytes = serde_json::to_vec(&cache).unwrap();
        let crab = bytes.windows(4).position(|window| window == "🦀".as_bytes()).unwrap();
        bytes[..crab + 2].to_vec()
    });
    add("a newline at the end", [good.clone(), b"\n".to_vec()].concat());
    add("no closing brace", good[..good.len() - 1].to_vec());
    add("NUL bytes only (1 MiB)", vec![0; 1 << 20]);
    add("NUL bytes after the good bytes", [good.clone(), vec![0; 4096]].concat());
    add("UTF-8 BOM before the file", [vec![0xEF, 0xBB, 0xBF], good.clone()].concat());
    add("UTF-16 with a BOM", utf16(&good));
    add("a Latin-1 letter in a title", {
        let mut bytes = serde_json::to_vec(&Cache { sessions: vec![Said { title: Some("caf\u{1}".into()), ..said("s-1") }], ..cache_of("/w/app") }).unwrap();
        for byte in &mut bytes {
            if *byte == 1 {
                *byte = 0xE9;
            }
        }
        bytes
    });
    add("one line of 20 MiB with no newline", vec![b'x'; 20 << 20]);
    add("the good bytes, then 20 MiB of one letter", [good.clone(), vec![b'x'; 20 << 20]].concat());
    add("a string of 20 MiB where the title is", {
        let mut cache = cache_of("/w/app");
        cache.sessions[0].title = Some("t".repeat(20 << 20));
        serde_json::to_vec(&cache).unwrap()
    });
    add("a title of 900 KiB", {
        let mut cache = cache_of("/w/app");
        cache.sessions[0].title = Some("t".repeat(900 << 10));
        serde_json::to_vec(&cache).unwrap()
    });
    add("100,000 sessions", {
        let mut cache = cache_of("/w/app");
        cache.sessions = (0..100_000).map(|n| said(&format!("s-{n}"))).collect();
        serde_json::to_vec(&cache).unwrap()
    });
    add("a value nested 10,000 deep", nested(10_000, b"[", b"]"));
    add("objects nested 10,000 deep in the place of the sessions", [&b"{\"agent\":\"Cursor Agent\",\"root\":\"/w/app\",\"when\":1,\"sessions\":"[..], &nested(10_000, b"{\"a\":", b"}"), b"}"].concat());
    add("CRLF between the keys", String::from_utf8(good.clone()).unwrap().replace(',', ",\r\n").into_bytes());
    for (name, bytes) in cells {
        let size = bytes.len() as u64;
        matrix.cell(&name, size, || {
            let scratch = Scratch::new("hostile-asked");
            let (dir, file) = remembered(&scratch);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(&file, &bytes).unwrap();
            reads(&dir).map(|_| ())
        });
    }
    matrix.end();
}

/// Every place in a value, as the way to it.
fn places(value: &Value, here: &mut Vec<String>, out: &mut Vec<Vec<String>>) {
    out.push(here.clone());
    match value {
        Value::Object(map) => {
            for (key, inner) in map {
                here.push(key.clone());
                places(inner, here, out);
                here.pop();
            }
        }
        Value::Array(items) => {
            for (index, inner) in items.iter().enumerate() {
                here.push(index.to_string());
                places(inner, here, out);
                here.pop();
            }
        }
        _ => {}
    }
}

fn put_at(value: &mut Value, way: &[String], new: Value) {
    let Some((first, rest)) = way.split_first() else {
        *value = new;
        return;
    };
    let inner = match value {
        Value::Object(map) => map.get_mut(first),
        Value::Array(items) => first.parse::<usize>().ok().and_then(|index| items.get_mut(index)),
        _ => None,
    };
    if let Some(inner) = inner {
        put_at(inner, rest, new);
    }
}

#[test]
fn what_an_agent_said_it_has_is_read_with_every_kind_of_value_in_every_place() {
    let clean: Value = serde_json::to_value(cache_of("/w/app")).unwrap();
    let mut ways = Vec::new();
    places(&clean, &mut Vec::new(), &mut ways);
    let wrong: Vec<(&str, Value)> = vec![
        ("a string", Value::String("wrong".into())),
        ("a number", serde_json::json!(7)),
        ("a number that does not fit", serde_json::from_str("18446744073709551616").unwrap()),
        ("a negative number", serde_json::json!(-5)),
        ("null", Value::Null),
        ("true", Value::Bool(true)),
        ("an empty array", serde_json::json!([])),
        ("an empty object", serde_json::json!({})),
        ("an array of mixed things", serde_json::json!([1, "a", null, {}, []])),
        ("a string of 900 KiB", Value::String("é".repeat(450 << 10))),
    ];
    let mut matrix = Matrix::new("asked shapes");
    let scratch = Scratch::new("hostile-asked");
    let (dir, file) = remembered(&scratch);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    for (kind, value) in wrong {
        matrix.cell(&format!("{kind} in the place of each value"), (value.to_string().len() * 4) as u64, || {
            for way in &ways {
                let mut changed = clean.clone();
                put_at(&mut changed, way, value.clone());
                std::fs::write(&file, changed.to_string()).unwrap();
                let read = reads(&dir).map_err(|why| format!("at {way:?}: {why}"))?;
                let _ = read;
            }
            Ok(())
        });
    }
    matrix.end();
}

#[cfg(unix)]
#[test]
fn what_an_agent_said_it_has_is_none_where_the_place_of_the_file_is_not_a_file() {
    let mut matrix = Matrix::new("asked places");
    matrix.cell("a folder", 0, || {
        let scratch = Scratch::new("hostile-asked");
        let (dir, file) = remembered(&scratch);
        std::fs::create_dir_all(&file).unwrap();
        reads(&dir).map(|read| assert!(read.is_none()))
    });
    matrix.cell("a link that leads to itself", 0, || {
        let scratch = Scratch::new("hostile-asked");
        let (dir, file) = remembered(&scratch);
        symlink(&file, &file).unwrap();
        reads(&dir).map(|read| assert!(read.is_none()))
    });
    matrix.cell("a link that leads nowhere", 0, || {
        let scratch = Scratch::new("hostile-asked");
        let (dir, file) = remembered(&scratch);
        symlink("/nonexistent-dir-of-cursio/x.json", &file).unwrap();
        reads(&dir).map(|read| assert!(read.is_none()))
    });
    matrix.cell("a file nobody may read (mode 000)", 0, || {
        let scratch = Scratch::new("hostile-asked");
        let (dir, file) = remembered(&scratch);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, serde_json::to_vec(&cache_of("/w/app")).unwrap()).unwrap();
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o0)).unwrap();
        if unsafe { libc::geteuid() } == 0 {
            return Ok(());
        }
        let outcome = reads(&dir);
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o644)).unwrap();
        outcome.map(|read| assert!(read.is_none()))
    });
    matrix.cell("a file of 5 GiB that is a hole", 1 << 20, || {
        let scratch = Scratch::new("hostile-asked");
        let (dir, file) = remembered(&scratch);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::File::create(&file).unwrap().set_len(5 << 30).unwrap();
        reads(&dir).map(|read| assert!(read.is_none()))
    });
    matrix.cell("the answer of another computer in the place of this one's", 0, || {
        // What a computer that is not this one said of the same folder is another file, and is not read as this one's.
        let scratch = Scratch::new("hostile-asked");
        let (dir, _) = remembered(&scratch);
        let mut far = cache_of("/w/app");
        far.machine = Some("build-box".into());
        save(&dir, &far).unwrap();
        match (load(&dir, None, AGENT, Path::new("/w/app")), load(&dir, Some("build-box"), AGENT, Path::new("/w/app"))) {
            (None, Some(far)) if far.machine.as_deref() == Some("build-box") => Ok(()),
            other => Err(format!("{other:?}")),
        }
    });
    matrix.end();
}
