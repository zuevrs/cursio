//! A fork of a session of omp by its id, and a side asked beside a Thread of omp (`fix174`, t4; the owner: «аск в сайд тоже нихера не пашет»).
//!
//! The window forks a session by its id: `cursio acp --fork <id>` sends `session/fork` with the SESSION's id, for every agent. omp's own `fork` takes the
//! id of a MESSAGE of the session that the program is in, so the bridge sent it the session's id as one and omp answered `Invalid entry ID for forking:
//! 01a19dcf-...`, which the side card showed as `No session: Invalid entry ID for forking`. A fork of a session by its id is a COPY of its file now, made
//! where the program files its sessions, and the program is sent into the copy by its file. The stand-in plays omp as measured (`omp_standin.rs`): a
//! `switch_session` to a file of the folder it files in works, to a file of another folder is answered `cancelled`. These tests fail on the code that
//! sent the session's id as an entry: no file is copied, no switch is asked, and the Thread says `no session`.

use super::omp_standin::*;
use super::*;

const SOURCE: &str = "01a19dcf-67d4-73f2-8379-f6fc06616d7e";

/// The rows of a session of omp as omp writes them: its own `title` row, the header, one question and its answer.
fn omp_rows(id: &str) -> Vec<String> {
    vec![
        r#"{"type":"title","v":1,"title":"List the files","source":"auto"}"#.to_string(),
        format!(r#"{{"type":"session","version":3,"id":"{id}","timestamp":"2026-11-02T20:00:00.000Z","cwd":"/tmp"}}"#),
        r#"{"type":"message","id":"u1","parentId":null,"message":{"role":"user","content":[{"type":"text","text":"what is in this folder"}]}}"#.to_string(),
        r#"{"type":"message","id":"a1","parentId":"u1","message":{"role":"assistant","content":[{"type":"text","text":"two files"}]}}"#.to_string(),
    ]
}

/// A run of one test: the person's folder, omp's home with the folder the program files in and the folder of the original, and the original.
struct Rig {
    work: PathBuf,
    /// Where the program files what it writes (`<home>/sessions/--private-tmp--`): omp does not work in the home folder, it moves to `/tmp`.
    own: PathBuf,
    original: PathBuf,
    bytes: Vec<u8>,
}

impl Rig {
    /// The original is in the folder `held_in` of omp's sessions, with `rows` for its rows (none: no original at all).
    fn new(name: &str, held_in: &str, rows: Option<Vec<String>>) -> Rig {
        let work = work_folder(name);
        let sessions = work.join("omp-home").join("sessions");
        let own = sessions.join("--private-tmp--");
        std::fs::create_dir_all(&own).expect("the folder of the program");
        let original = sessions.join(held_in).join(format!("2026-11-02T20-00-00-000Z_{SOURCE}.jsonl"));
        let mut bytes = Vec::new();
        if let Some(rows) = rows {
            std::fs::create_dir_all(original.parent().expect("a folder")).expect("the folder of the original");
            bytes = (rows.join("\n") + "\n").into_bytes();
            std::fs::write(&original, &bytes).expect("the original");
        }
        Rig { work, own, original, bytes }
    }

    /// The options of a Thread that forks the session, as `cursio acp --fork <id>` is started; `flags` follow `--mode rpc`.
    fn options(&self, side: bool, flags: &[&str]) -> Options {
        let mut command: Vec<String> = ["omp", "--mode", "rpc"].map(String::from).to_vec();
        command.extend(flags.iter().map(|flag| flag.to_string()));
        Options {
            fork: Some(SOURCE.into()),
            side: side.then(|| ("mode".to_string(), "plan".to_string())),
            omp_rpc: true,
            cwd: self.work.clone(),
            command,
            ..omp_rpc_options(&self.work, None)
        }
    }

    /// The Thread is begun, with omp filing its sessions in the folder of the rig.
    fn start(&self, options: Options, cancels: bool) -> Wired {
        let own = self.own.clone();
        Wired::start_with(options, Vec::new(), move |omp| {
            omp.files_in_folder(&own);
            omp.cancels = cancels;
        })
    }

    /// The files of the folder of the program that are no original: the copies that were made.
    fn copies(&self) -> Vec<PathBuf> {
        let mut found: Vec<PathBuf> = std::fs::read_dir(&self.own)
            .map(|entries| entries.flatten().map(|entry| entry.path()).collect())
            .unwrap_or_default();
        found.retain(|path| path.extension().and_then(|ext| ext.to_str()) == Some("jsonl") && *path != self.original);
        found.sort();
        found
    }
}

#[cfg(unix)]
fn rows_of(path: &Path) -> Vec<String> {
    std::fs::read_to_string(path).expect("a file of rows").lines().map(str::to_string).collect()
}

#[cfg(unix)]
fn header_of(rows: &[String]) -> Value {
    rows.iter().filter_map(|row| serde_json::from_str::<Value>(row).ok()).find(|row| row["type"] == "session").expect("a header")
}

#[cfg(unix)]
fn up_in(told: &[chat::Event], session: &str) -> bool {
    told.iter().any(|event| matches!(event, chat::Event::Hello { ready: true, session: Some(known), .. } if known == session))
}

#[cfg(unix)]
#[test]
fn a_fork_of_an_omp_session_by_its_id_is_a_copy_of_its_file_that_the_program_goes_to_by_the_file() {
    let rig = Rig::new("omp-fork-copy-core", "--private-tmp--", Some(omp_rows(SOURCE)));
    let mut wired = rig.start(rig.options(false, &[]), false);
    let told = wired.heard();
    assert!(failure_notes(&told).is_empty(), "the fork is not told as a failure: {told:?}");
    let copies = rig.copies();
    assert_eq!(copies.len(), 1, "one copy was made, in the folder the program files in: {:?}", names_in(&rig.own));
    let copy = &copies[0];
    // The program was sent into it by its FILE, the one way that omp opens a session of the folder it files in.
    assert_eq!(wired.omp.switched_to(), vec![copy.to_string_lossy().into_owned()], "{:?}", wired.omp.types());
    // The header is the original's with another id and the original as its parent; every other row is the original's, byte for byte.
    let (original, made) = (omp_rows(SOURCE), rows_of(copy));
    let header = header_of(&made);
    let id = header["id"].as_str().expect("an id").to_string();
    assert_ne!(id, SOURCE);
    assert!(copy.to_string_lossy().ends_with(&format!("_{id}.jsonl")), "the file is named as omp names one, by the id in its header: {copy:?}");
    assert_eq!(header["parentSession"], rig.original.to_string_lossy().as_ref());
    assert_eq!(header["cwd"], "/tmp");
    assert_eq!(made.len(), original.len());
    assert_eq!((&made[0], &made[2], &made[3]), (&original[0], &original[2], &original[3]));
    // The original is as it was.
    assert_eq!(std::fs::read(&rig.original).expect("the original"), rig.bytes);
    // The Thread is up in the copy, and shows what was said in it.
    assert!(up_in(&told, &id), "{told:?}");
    assert!(told.iter().any(|event| matches!(event, chat::Event::User { text, .. } if text == "what is in this folder")), "{told:?}");
    assert!(told.iter().any(|event| matches!(event, chat::Event::Said { text, .. } if text == "two files")), "{told:?}");
}

#[test]
fn a_session_that_is_filed_in_another_folder_is_copied_into_the_folder_the_program_files_in() {
    // The Thread was begun in `~`, where omp files under `--private-tmp--`; this session is of another folder. A file of another folder is what omp
    // cancels a switch to, so the copy is made beside the program's own files.
    let rig = Rig::new("omp-fork-copy-other", "--Users-p-project--", Some(omp_rows(SOURCE)));
    let mut wired = rig.start(rig.options(false, &[]), false);
    let told = wired.heard();
    assert!(failure_notes(&told).is_empty(), "{told:?}");
    assert_eq!(rig.copies().len(), 1, "the copy is where the program files in: {:?}", names_in(&rig.own));
    assert_eq!(wired.omp.switched_to().len(), 1, "{:?}", wired.omp.types());
    assert_eq!(std::fs::read(&rig.original).expect("the original"), rig.bytes);
}

#[cfg(unix)]
#[test]
fn a_session_that_is_being_written_is_copied_to_its_last_whole_row() {
    let mut rows = omp_rows(SOURCE);
    // What omp was writing when the copy was made: half of a row, with no end of line.
    let mut bytes = (rows.join("\n") + "\n").into_bytes();
    bytes.extend_from_slice(br#"{"type":"message","id":"u2","parentId":"a1","message":{"role":"user","content":[{"type":"te"#);
    let rig = Rig::new("omp-fork-copy-live", "--private-tmp--", Some(rows.clone()));
    std::fs::write(&rig.original, &bytes).expect("the original, with half a row");
    let mut wired = rig.start(rig.options(false, &[]), false);
    let told = wired.heard();
    assert!(failure_notes(&told).is_empty(), "{told:?}");
    let copies = rig.copies();
    assert_eq!(copies.len(), 1, "{:?}", names_in(&rig.own));
    let made = rows_of(&copies[0]);
    rows.remove(1);
    let kept: Vec<&String> = made.iter().filter(|row| !row.contains(r#""type":"session""#)).collect();
    assert_eq!(kept, rows.iter().collect::<Vec<_>>(), "every row that was whole, and no half row");
    assert_eq!(std::fs::read(&rig.original).expect("the original"), bytes, "the original is not touched, half a row and all");
}

#[test]
fn a_session_that_is_not_there_is_refused_in_plain_words_and_nothing_is_written() {
    let rig = Rig::new("omp-fork-copy-missing", "--private-tmp--", None);
    let before = names_in(&rig.own);
    let mut wired = rig.start(rig.options(false, &[]), false);
    let told = wired.heard();
    let notes = failure_notes(&told);
    assert!(
        notes.iter().any(|note| note.contains("could not copy the session") && note.contains(SOURCE)),
        "the Thread says that the session could not be copied, and which one: {notes:?}"
    );
    assert!(!notes.iter().any(|note| note.contains("Invalid entry ID")), "omp is not asked to fork an entry that is not one: {notes:?}");
    assert!(wired.omp.switched_to().is_empty(), "{:?}", wired.omp.types());
    assert!(!wired.omp.types().iter().any(|kind| kind == "fork"), "{:?}", wired.omp.types());
    assert_eq!(names_in(&rig.own), before, "nothing was written");
}

#[cfg(unix)]
#[test]
fn a_fork_that_omp_will_not_go_to_leaves_no_copy_behind() {
    let rig = Rig::new("omp-fork-copy-cancelled", "--private-tmp--", Some(omp_rows(SOURCE)));
    let before = names_in(&rig.own);
    let mut wired = rig.start(rig.options(false, &[]), true);
    let told = wired.heard();
    assert!(!failure_notes(&told).is_empty(), "a switch that omp cancels is a failure: {told:?}");
    assert!(!wired.omp.switched_to().is_empty(), "omp was asked to go to the copy: {:?}", wired.omp.types());
    assert_eq!(names_in(&rig.own), before, "the copy that omp would not go to is taken away again");
    assert_eq!(std::fs::read(&rig.original).expect("the original"), rig.bytes);
}

#[test]
fn the_fork_of_a_message_of_omp_goes_as_it_did_and_copies_nothing() {
    // A fork that names an ENTRY is omp's own fork of a message of the session it is in: asked as it was, with no file made.
    let rig = Rig::new("omp-fork-entry", "--private-tmp--", Some(omp_rows(SOURCE)));
    let mut bridge = crate::acp::omp_rpc::OmpRpcBridge::new();
    let (sent, _) = bridge.from_engine(
        &json!({"jsonrpc": "2.0", "id": 5, "method": "session/fork", "params": {"sessionId": SOURCE, "entryId": "u1", "cwd": rig.work, "mcpServers": []}}).to_string(),
    );
    let frames: Vec<Value> = sent.iter().filter_map(|line| serde_json::from_str(line).ok()).collect();
    let forks: Vec<&Value> = frames.iter().filter(|frame| matches!(frame["type"].as_str(), Some("get_branch_messages" | "fork" | "get_state" | "switch_session"))).collect();
    let kinds: Vec<&str> = forks.iter().filter_map(|frame| frame["type"].as_str()).collect();
    assert_eq!(kinds, ["get_branch_messages", "fork"], "{kinds:?}");
    assert_eq!(forks[1]["entryId"], "u1");
    assert!(rig.copies().is_empty(), "{:?}", names_in(&rig.own));
}

#[cfg(unix)]
#[test]
fn a_side_of_omp_starts_from_the_copy_and_is_held_to_reading_by_a_program_that_has_no_tools() {
    let rig = Rig::new("omp-side-copy", "--private-tmp--", Some(omp_rows(SOURCE)));
    let mut wired = rig.start(rig.options(true, &["--no-tools", "--no-extensions"]), false);
    let told = wired.heard();
    assert!(failure_notes(&told).is_empty(), "the side is not told as a failure: {told:?}");
    let copies = rig.copies();
    assert_eq!(copies.len(), 1, "{:?}", names_in(&rig.own));
    let id = header_of(&rows_of(&copies[0]))["id"].as_str().expect("an id").to_string();
    assert!(up_in(&told, &id), "the side is up in the copy and not in the session of the Thread: {told:?}");
    assert!(!told.iter().any(|event| matches!(event, chat::Event::Over)), "{told:?}");
    // A side shows nothing of what the Thread said: the copy is not gone back to, and nothing is asked of omp to hold it to reading.
    let methods = wired.talk.sent_methods();
    assert!(methods.iter().any(|method| method == "session/fork"), "{methods:?}");
    assert!(!methods.iter().any(|method| method == "session/load" || method == "session/set_config_option" || method == "session/set_mode"), "{methods:?}");
    assert_eq!(std::fs::read(&rig.original).expect("the original"), rig.bytes, "the Thread's session is not touched by the side");
}

#[test]
fn a_side_of_a_program_that_has_tools_is_refused_as_before() {
    // omp over its own protocol has no mode that only reads: a side of it is held to reading by having NO TOOLS and NO EXTENSIONS, and one that was
    // started with less than both is refused whole, as it was (fix170), and never run in a mode that is not there. The refusal comes before a
    // file is copied: nothing is written for a side that will not be.
    for (name, flags) in [("none", &[][..]), ("tools", &["--no-tools"][..]), ("extensions", &["--no-extensions"][..])] {
        let rig = Rig::new(&format!("omp-side-tools-{name}"), "--private-tmp--", Some(omp_rows(SOURCE)));
        let mut wired = rig.start(rig.options(true, flags), false);
        let told = wired.heard();
        assert!(told.iter().any(|event| matches!(event, chat::Event::Over)), "{name}: {told:?}");
        let notes = failure_notes(&told);
        assert!(notes.iter().any(|note| note.contains("cannot be asked on the side")), "{name}: {notes:?}");
        assert_eq!(std::fs::read(&rig.original).expect("the original"), rig.bytes, "{name}");
    }
}
