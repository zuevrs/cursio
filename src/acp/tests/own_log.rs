//! An agent that fails its provider's request and says it only in its own log (`fix182_threads_real_runs`, t1, b721). OpenCode's free model
//! at its usage limit sent its client nothing, and the Thread said `Working` for minutes. The engine looks at the end of the agent's log while
//! a turn has had no word for 20 s (`engine/own_log.rs`, the facts are the card's: `vendors::own_log`). The parts are tried on their own
//! (a line, a text, a folder of files); then a Thread of a stand-in that never answers, with a log that a test wrote in a folder of its own,
//! never the real one and never a real agent.

use super::*;
use crate::acp::engine::{failure_in_line, failure_in_text, failure_since, folders_of};
use crate::testkit::scratch::Scratch;
use crate::vendors::own_log::OwnLog;
use std::time::SystemTime;

const WORDS: &str = "Free usage limit reached. Free models work in OpenCode (https://opencode.ai); subscribe to OpenCode Go to keep going: https://opencode.ai/go";

pub(super) fn facts() -> &'static OwnLog {
    crate::vendors::VendorId::OpenCode.spec().acp_quirks.own_log().expect("OpenCode's card names its log")
}

/// A line of OpenCode's log as the error of 2026-11-03 looked: the level, the time to the second in UTC, the keys, and the logger's message.
pub(super) fn line_at(unix: i64, session: &str, words: &str) -> String {
    format!("ERROR {} +12ms service=llm providerID=opencode modelID=big-pickle session.id={session} error.error=AI_APICallError: {words} stream error", utc(unix))
}

/// `2026-11-03T14:17:05`, the way the agent writes a time.
pub(super) fn utc(unix: i64) -> String {
    let (year, month, day) = crate::zone::civil_from_days(unix.div_euclid(86_400));
    let in_day = unix.rem_euclid(86_400);
    format!("{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}", in_day / 3600, in_day % 3600 / 60, in_day % 60)
}

pub(super) fn now() -> i64 {
    SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap().as_secs() as i64
}

/// A folder of this test's own that is taken away when the test is over, a panic too (`testkit::scratch::Scratch`, which the other tests use). It reads
/// as the folder's `PathBuf`, which is what the engine's look at the logs is given a list of.
pub(super) struct Folder {
    path: PathBuf,
    _taken_away_with_it: Scratch,
}

impl std::ops::Deref for Folder {
    type Target = PathBuf;

    fn deref(&self) -> &PathBuf {
        &self.path
    }
}

impl AsRef<Path> for Folder {
    fn as_ref(&self) -> &Path {
        &self.path
    }
}

/// A folder of this test's own, empty, that goes when the value is let go of: one that was cleared when a test began and never when it ended left what the
/// test made after every run, and a cell of the hostile pass makes a log of two gigabytes.
pub(super) fn scratch(name: &str) -> Folder {
    let place = Scratch::new(&format!("own-log-{name}"));
    // A process that had this number before may have been cut off with its folder still there: what is in it is no part of this test.
    let _ = std::fs::remove_dir_all(place.path());
    Folder { path: place.create().to_path_buf(), _taken_away_with_it: place }
}

/// A file of `len` bytes that is all hole, at `path`. A Unix makes it with `set_len` and it takes no room. NTFS gives the length that is set on a file that is not
/// marked as sparse its clusters, two gigabytes of the disk for as long as the file lives, so the mark is put on first. None where the file system has no
/// holes to make (a stick of FAT): the test then has nothing to read, and says so.
pub(super) fn hole(path: &Path, len: u64) -> Option<std::fs::File> {
    let file = std::fs::File::create(path).unwrap();
    #[cfg(windows)]
    if let Err(error) = mark_sparse(&file) {
        eprintln!("SKIPPED: no sparse files here ({error}), and a file of {len} bytes would be that much of the disk");
        return None;
    }
    file.set_len(len).unwrap();
    Some(file)
}

/// Marks `file` as sparse (`FSCTL_SET_SPARSE`), which a call with no buffer asks for: what is not written to it is no room.
#[cfg(windows)]
fn mark_sparse(file: &std::fs::File) -> std::io::Result<()> {
    use std::ffi::c_void;
    use std::os::windows::io::AsRawHandle as _;

    const FSCTL_SET_SPARSE: u32 = 0x0009_00C4;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn DeviceIoControl(
            device: *mut c_void,
            code: u32,
            input: *const c_void,
            input_len: u32,
            output: *mut c_void,
            output_len: u32,
            returned: *mut u32,
            overlapped: *mut c_void,
        ) -> i32;
    }
    let mut returned = 0_u32;
    // SAFETY: the handle is of a file that is open for the whole call; the control takes no buffer in or out and no overlapped record, and `returned` is a
    // number that is writable for the call.
    let told = unsafe {
        DeviceIoControl(file.as_raw_handle(), FSCTL_SET_SPARSE, std::ptr::null(), 0, std::ptr::null_mut(), 0, &mut returned, std::ptr::null_mut())
    };
    if told == 0 { Err(std::io::Error::last_os_error()) } else { Ok(()) }
}

/// How much of the disk a file takes (`GetCompressedFileSizeW`: what is allocated to it, which is less than its length for a file with holes).
#[cfg(windows)]
fn size_on_disk(path: &Path) -> u64 {
    use std::os::windows::ffi::OsStrExt as _;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCompressedFileSizeW(name: *const u16, high: *mut u32) -> u32;
    }
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
    let mut high = 0_u32;
    // SAFETY: `wide` ends in a NUL and lives for the call; `high` is a writable number.
    let low = unsafe { GetCompressedFileSizeW(wide.as_ptr(), &mut high) };
    if low == u32::MAX {
        let error = std::io::Error::last_os_error();
        assert_eq!(error.raw_os_error(), Some(0), "the size on the disk of {} could not be asked: {error}", path.display());
    }
    (u64::from(high) << 32) | u64::from(low)
}

pub(super) fn write(folder: &Path, name: &str, text: &str) -> PathBuf {
    let path = folder.join(name);
    std::fs::write(&path, text).unwrap();
    path
}

/// What a test of this folder asks `scratch` for is gone when the test is over, and when it panics. The cells of the hostile pass make a log of two
/// gigabytes, and a folder that is cleared when a test BEGINS and never when it ends left that log, as the disk keeps it, after every run.
#[test]
fn the_folder_that_a_test_asks_for_is_gone_when_the_test_is_over_and_when_it_panics() {
    let place = {
        let folder = scratch("gone");
        write(&folder, "opencode.log", "a line\n");
        assert!(folder.join("opencode.log").is_file(), "the folder is made, and a test may write in it");
        folder.clone()
    };
    assert!(!place.exists(), "the folder was left after the test: {}", place.display());

    let panicked = std::panic::catch_unwind(|| {
        let folder = scratch("gone-panic");
        write(&folder, "opencode.log", "a line\n");
        std::panic::resume_unwind(Box::new(folder.clone()));
    })
    .unwrap_err()
    .downcast::<PathBuf>()
    .unwrap();
    assert!(!panicked.exists(), "an assert that fails is no reason to leave the folder: {}", panicked.display());
}

/// The mark is what makes a length a hole on NTFS: a file of two gigabytes that `hole` made is that much of the disk where it is left out, and is none of it
/// where it is put on. (A file system with no holes says so, and the cells that need one are left.)
#[cfg(windows)]
#[test]
fn a_hole_of_two_gigabytes_takes_no_room_on_the_disk() {
    let folder = scratch("hole");
    let path = folder.join("hole.log");
    let Some(file) = hole(&path, 2 << 30) else { return };
    drop(file);
    assert_eq!(std::fs::metadata(&path).unwrap().len(), 2 << 30, "the file is as long as it was asked to be");
    let room = size_on_disk(&path);
    assert!(room < 1 << 20, "a hole of two gigabytes is {room} bytes of the disk");
}

// ---- one line

#[test]
fn the_line_of_the_failure_gives_the_agents_own_sentence_with_its_link_kept() {
    let line = line_at(1_000, "ses_a", WORDS);
    assert_eq!(failure_in_line(facts(), &line, "ses_a", 1_000).as_deref(), Some(WORDS));
    assert_eq!(failure_in_line(facts(), &line, "ses_a", 999).as_deref(), Some(WORDS), "a turn that began before it");
}

#[test]
fn a_line_that_says_stream_error_first_and_names_its_session_the_older_way_is_read_the_same() {
    let line = format!("ERROR {} +3ms stream error sessionID=ses_a error=APIError: {WORDS}", utc(5_000));
    assert_eq!(failure_in_line(facts(), &line, "ses_a", 5_000).as_deref(), Some(WORDS));
}

#[test]
fn a_line_that_is_not_the_failure_of_this_turn_says_nothing() {
    let good = line_at(2_000, "ses_a", WORDS);
    let reads = |line: &str| failure_in_line(facts(), line, "ses_a", 2_000);
    assert!(reads(&good).is_some());
    assert_eq!(reads(&line_at(2_000, "ses_b", WORDS)), None, "another session's");
    assert_eq!(reads(&line_at(2_000, "ses_a2", WORDS)), None, "a session whose name only begins with ours");
    assert_eq!(reads(&line_at(1_999, "ses_a", WORDS)), None, "a second before the prompt: an earlier turn's");
    assert_eq!(reads(&good.replacen("ERROR", "WARN ", 1)), None, "a warning");
    assert_eq!(reads(&good.replacen("ERROR", "INFO ", 1)), None, "an info line");
    assert_eq!(reads(&good.replace("stream error", "tool error")), None, "an error of the agent that is not its provider's");
    assert_eq!(reads(&good.replace("session.id=", "parent.session.id=")), None, "a key that only ends like ours");
    assert_eq!(reads(&good.replace("session.id=ses_a", "")), None, "no session named");
    assert_eq!(reads(&good.replacen(&utc(2_000), "yesterday", 1)), None, "a time that is none");
    assert_eq!(reads(&good.replacen("error.error=", "err=", 1)), None, "no words of the agent's to say");
    assert_eq!(reads(""), None);
}

#[test]
fn a_session_in_quotes_or_with_a_comma_after_it_is_the_session() {
    let line = format!("ERROR {} +1ms stream error session.id=\"ses_a\", error.error=AI_APICallError: {WORDS}", utc(3_000));
    assert_eq!(failure_in_line(facts(), &line, "ses_a", 3_000).as_deref(), Some(WORDS));
}

#[test]
fn the_words_end_where_the_next_key_begins_and_a_link_with_a_query_does_not_end_them() {
    let line = format!("ERROR {} +1ms session.id=ses_a error.error=AI_APICallError: Go to https://opencode.ai/go?ref=x&plan=go now isRetryable=false stream error", utc(3_000));
    assert_eq!(failure_in_line(facts(), &line, "ses_a", 3_000).as_deref(), Some("Go to https://opencode.ai/go?ref=x&plan=go now"));
}

#[test]
fn the_name_of_the_errors_class_is_dropped_and_words_that_are_none_are_none() {
    let reads = |words: &str| failure_in_line(facts(), &line_at(4_000, "ses_a", words), "ses_a", 4_000);
    assert_eq!(reads("No credit left").as_deref(), Some("No credit left"), "words with no class name stay as they are");
    assert_eq!(reads("   ").as_deref(), None, "the logger's own message is no words of the agent's");
    // A colon that is the sentence's own is not a class name's.
    let line = format!("ERROR {} +1ms session.id=ses_a error.error=Quota used: 100%. Go: https://opencode.ai/go stream error", utc(4_000));
    assert_eq!(failure_in_line(facts(), &line, "ses_a", 4_000).as_deref(), Some("Quota used: 100%. Go: https://opencode.ai/go"));
}

#[test]
fn what_the_agent_writes_is_made_inert_has_its_secrets_masked_and_is_cut_whole() {
    let reads = |words: &str| failure_in_line(facts(), &line_at(4_000, "ses_a", words), "ses_a", 4_000).unwrap();
    let plain = reads("Free usage \u{1b}]52;c;ZXZpbA==\u{7}limit \u{1b}[31mreached\u{1b}[0m");
    assert_eq!(plain, "Free usage limit reached", "an escape that sets the clipboard or draws a colour is no part of the words");
    let masked = reads("Rejected: Bearer sk-live-0123456789abcdefghijklmnop and https://user:hunter2@example.com/x");
    assert!(!masked.contains("sk-live-0123456789abcdefghijklmnop"), "{masked}");
    assert!(!masked.contains("hunter2"), "{masked}");
    // One line, whatever the agent put between the words.
    assert_eq!(reads("a\tb  c"), "a b c");
    // Cut at the bound, on a whole cluster: a flag is two letters and a family is seven.
    let long = format!("{} {}", "word".repeat(300), "\u{1f1f7}\u{1f1fa}".repeat(400));
    let cut = reads(&long);
    assert!(cut.chars().count() <= 600, "{}", cut.chars().count());
    assert!(cut.chars().count() > 500, "the bound is generous: {}", cut.chars().count());
    assert_eq!(cut.chars().filter(|ch| ('\u{1f1e6}'..='\u{1f1ff}').contains(ch)).count() % 2, 0, "no flag cut in half");
}

// ---- a text, a folder

#[test]
fn the_newest_failure_of_the_text_is_the_one_told() {
    let text = format!(
        "INFO  {} +1ms service=default creating instance\n{}\nINFO  {} +4ms service=bus publishing\n{}\nINFO  {} +9ms service=bus done\n",
        utc(9_000),
        line_at(9_001, "ses_a", "first words"),
        utc(9_002),
        line_at(9_003, "ses_a", "second words"),
        utc(9_004),
    );
    assert_eq!(failure_in_text(facts(), &text, "ses_a", 9_000).as_deref(), Some("second words"));
    assert_eq!(failure_in_text(facts(), &text, "ses_a", 9_002).as_deref(), Some("second words"), "the first is older than the turn");
    assert_eq!(failure_in_text(facts(), &text, "ses_a", 9_004), None);
    assert_eq!(failure_in_text(facts(), &text, "ses_b", 9_000), None);
}

#[test]
fn the_folders_are_the_moved_data_folder_first_and_the_cards_own_under_home() {
    let facts = facts();
    assert_eq!(folders_of(facts, Some(Path::new("/h")), None), [PathBuf::from("/h/.local/share/opencode/log")]);
    assert_eq!(
        folders_of(facts, Some(Path::new("/h")), Some("/data")),
        [PathBuf::from("/data/opencode/log"), PathBuf::from("/h/.local/share/opencode/log")]
    );
    assert_eq!(folders_of(facts, Some(Path::new("/h")), Some("  ")), [PathBuf::from("/h/.local/share/opencode/log")], "an empty variable moves nothing");
    assert_eq!(folders_of(facts, Some(Path::new("/h")), Some("/h/.local/share")), [PathBuf::from("/h/.local/share/opencode/log")], "the same folder once");
    assert_eq!(folders_of(facts, None, None), Vec::<PathBuf>::new());
}

#[test]
fn only_the_newest_files_written_since_the_turn_began_are_read() {
    let folder = scratch("files");
    let since = now();
    let failure = line_at(since + 1, "ses_a", WORDS);
    // A file that was last written before the turn is of no turn of ours, whatever it says.
    let old = write(&folder, "2026-10-01T000000.log", &format!("{failure}\n"));
    let long_ago = SystemTime::now() - Duration::from_secs(3600);
    std::fs::File::options().write(true).open(&old).unwrap().set_modified(long_ago).unwrap();
    assert_eq!(failure_since(facts(), std::slice::from_ref(&folder), "ses_a", since), None);
    // A file of another kind is not looked at.
    write(&folder, "notes.txt", &format!("{failure}\n"));
    assert_eq!(failure_since(facts(), std::slice::from_ref(&folder), "ses_a", since), None);
    // One that is written since is.
    write(&folder, "2026-11-03T141700.log", &format!("INFO  {} +1ms service=default hello\n{failure}\n", utc(since)));
    assert_eq!(failure_since(facts(), std::slice::from_ref(&folder), "ses_a", since).as_deref(), Some(WORDS));
    // No folder, an empty session: nothing.
    assert_eq!(failure_since(facts(), &[folder.join("nowhere")], "ses_a", since), None);
    assert_eq!(failure_since(facts(), std::slice::from_ref(&folder), "", since), None);
    let _ = std::fs::remove_dir_all(&folder);
}

#[cfg(unix)]
#[test]
fn a_link_a_folder_and_the_files_past_the_third_are_left_alone() {
    let folder = scratch("hostile");
    let since = now();
    let failure = line_at(since + 1, "ses_a", WORDS);
    let elsewhere = scratch("elsewhere");
    let target = write(&elsewhere, "real.log", &format!("{failure}\n"));
    // A link to a file that holds the failure, and a folder whose name ends the way a log's does, are not read.
    crate::os_fs::symlink(&target, folder.join("linked.log")).unwrap();
    std::fs::create_dir(folder.join("dir.log")).unwrap();
    assert_eq!(failure_since(facts(), std::slice::from_ref(&folder), "ses_a", since), None);
    // Three newer files without it hide an older one that has it: no more than the newest three are read.
    write(&folder, "a.log", &format!("{failure}\n"));
    for (name, ahead) in [("b.log", 10u64), ("c.log", 20), ("d.log", 30)] {
        let path = write(&folder, name, "INFO  nothing\n");
        std::fs::File::options().write(true).open(&path).unwrap().set_modified(SystemTime::now() + Duration::from_secs(ahead)).unwrap();
    }
    assert_eq!(failure_since(facts(), std::slice::from_ref(&folder), "ses_a", since), None);
    std::fs::remove_file(folder.join("b.log")).unwrap();
    assert_eq!(failure_since(facts(), std::slice::from_ref(&folder), "ses_a", since).as_deref(), Some(WORDS));
    let _ = std::fs::remove_dir_all(&folder);
    let _ = std::fs::remove_dir_all(&elsewhere);
}

#[test]
fn a_file_is_read_from_its_end_only() {
    let folder = scratch("tail");
    let since = now();
    let failure = line_at(since + 1, "ses_a", WORDS);
    let filler = format!("INFO  {} +1ms service=bus {}\n", utc(since), "x".repeat(200));
    // The failure is at the very beginning, and 300 KiB of the agent's other lines are after it: it is out of reach.
    let mut early = format!("{failure}\n");
    early.push_str(&filler.repeat(1_600));
    write(&folder, "early.log", &early);
    assert_eq!(failure_since(facts(), std::slice::from_ref(&folder), "ses_a", since), None);
    // With the failure inside the last quarter of a megabyte it is found, and the line that the read began in the middle of is dropped.
    let mut late = filler.repeat(1_600);
    late.push_str(&format!("{failure}\n"));
    late.push_str(&filler.repeat(100));
    write(&folder, "late.log", &late);
    assert_eq!(failure_since(facts(), std::slice::from_ref(&folder), "ses_a", since).as_deref(), Some(WORDS));
    let _ = std::fs::remove_dir_all(&folder);
}

// ---- a Thread

pub(super) fn opencode() -> Options {
    Options { command: vec!["opencode".into(), "acp".into()], ..chatty() }
}

/// A Thread of the stand-in OpenCode that is up, whose log is in `folder`, with a message sent that the agent never answers.
pub(super) fn waiting(folder: &Path, command: Options) -> Talk {
    let mut talk = Talk::new(command);
    talk.engine.own_log_in(vec![folder.to_path_buf()]);
    talk.up();
    talk.heard();
    talk.says(chat::Input::Say { text: "say hello".into(), files: vec![] });
    talk.heard();
    assert_eq!(prompts_sent(&talk), ["say hello"]);
    talk
}

pub(super) fn dones(told: &[chat::Event]) -> Vec<(chat::How, String)> {
    told.iter()
        .filter_map(|event| match event {
            chat::Event::Done { how, words, .. } => Some((*how, words.clone())),
            _ => None,
        })
        .collect()
}

pub(super) fn cancels(talk: &Talk) -> usize {
    talk.sent_methods().iter().filter(|method| *method == "session/cancel").count()
}

/// Lets `by` pass, and the engine is ticked once.
pub(super) fn pass(talk: &mut Talk, by: Duration) {
    talk.later(by);
    talk.ev(Ev::Tick);
}

fn log_the_failure(folder: &Path, session: &str) {
    write(folder, "2026-11-03T141700.log", &format!("INFO  {} +1ms service=default hello\n{}\n", utc(now()), line_at(now() + 1, session, WORDS)));
}

#[test]
fn a_turn_that_gets_no_word_ends_as_a_failure_in_the_agents_own_words_when_its_log_has_the_error() {
    let folder = scratch("thread");
    let mut talk = waiting(&folder, opencode());
    log_the_failure(&folder, "s1");
    pass(&mut talk, Duration::from_secs(10));
    assert!(dones(&talk.heard()).is_empty(), "ten seconds of quiet is not the failure");
    pass(&mut talk, Duration::from_secs(12));
    let told = talk.heard();
    assert_eq!(
        dones(&told),
        [(chat::How::Failed, format!("it failed: OpenCode's provider refused it: {WORDS}"))],
        "the Thread's turn ends, once, in the words that its card of failure knows: {told:?}"
    );
    assert_eq!(cancels(&talk), 1, "the agent is asked to give the turn up");
    assert_eq!(talk.sent.last().unwrap()["params"]["sessionId"], "s1");
    // It is not told again while the quiet goes on, and the Thread takes a new message.
    pass(&mut talk, Duration::from_secs(60));
    assert!(dones(&talk.heard()).is_empty());
    assert_eq!(cancels(&talk), 1);
    talk.says(chat::Input::Say { text: "and now?".into(), files: vec![] });
    assert_eq!(prompts_sent(&talk), ["say hello", "and now?"]);
    // The old prompt's answer, if the agent ever gives it, is the answer of a turn that is over.
    let _ = talk.heard();
    let first = talk.sent.iter().find(|value| value["method"] == "session/prompt").unwrap()["id"].clone();
    talk.hears(json!({"jsonrpc": "2.0", "id": first, "result": {"stopReason": "cancelled"}}));
    assert!(dones(&talk.heard()).is_empty(), "the second turn is still at work");
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn nothing_that_the_log_holds_ends_a_turn_that_is_not_quiet_or_not_the_agents_to_end() {
    let folder = scratch("nothing");
    // The failure of ANOTHER session, and one that was written before the prompt: neither is this turn's.
    write(&folder, "other.log", &format!("{}\n", line_at(now() + 1, "ses_other", WORDS)));
    write(&folder, "older.log", &format!("{}\n", line_at(now() - 3_600, "s1", WORDS)));
    let mut talk = waiting(&folder, opencode());
    for _ in 0..8 {
        pass(&mut talk, Duration::from_secs(15));
    }
    assert!(dones(&talk.heard()).is_empty());
    assert_eq!(cancels(&talk), 0);
    // A word of the agent's puts the quiet back to its beginning, whatever the log says.
    log_the_failure(&folder, "s1");
    talk.update(said("thinking about it"));
    pass(&mut talk, Duration::from_secs(15));
    assert!(dones(&talk.heard()).is_empty(), "the agent spoke 15 s ago");
    pass(&mut talk, Duration::from_secs(6));
    assert_eq!(dones(&talk.heard()).len(), 1, "and now it has been quiet for 21 s");
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_person_who_is_asked_and_a_stop_that_is_on_its_way_are_not_the_agents_silence() {
    let folder = scratch("asked");
    let mut talk = waiting(&folder, opencode());
    log_the_failure(&folder, "s1");
    talk.hears(permission_request(40, "t1", &ALLOW_OR_NOT));
    talk.heard();
    pass(&mut talk, Duration::from_secs(40));
    assert!(dones(&talk.heard()).is_empty(), "the card waits for the person, not for the agent");
    assert_eq!(cancels(&talk), 0);
    let _ = std::fs::remove_dir_all(&folder);

    let folder = scratch("stopped");
    let mut talk = waiting(&folder, opencode());
    log_the_failure(&folder, "s1");
    talk.says(chat::Input::Cancel);
    talk.heard();
    let before = cancels(&talk);
    pass(&mut talk, Duration::from_secs(40));
    assert!(dones(&talk.heard()).is_empty(), "the Stop has its own end");
    assert_eq!(cancels(&talk), before, "and the agent was asked to stop once");
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_turn_that_ended_well_is_never_read_about_and_no_other_agent_is_read_at_all() {
    let folder = scratch("ended");
    let mut talk = waiting(&folder, opencode());
    let id = last_id(&talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": {"stopReason": "end_turn"}}));
    assert_eq!(dones(&talk.heard()).len(), 1);
    log_the_failure(&folder, "s1");
    pass(&mut talk, Duration::from_secs(60));
    assert!(dones(&talk.heard()).is_empty(), "no turn is at work: nothing is looked at");
    let _ = std::fs::remove_dir_all(&folder);

    // Every other card has no log to read: its quiet is its own, and the Thread says what is true of every agent (that it has not answered).
    for command in [["claude", "acp"], ["codex", "acp"], ["cursor-agent", "acp"], ["pi", "acp"], ["gemini", "acp"], ["fake-agent", "acp"]] {
        let folder = scratch("other");
        let mut talk = waiting(&folder, Options { command: command.map(String::from).to_vec(), ..chatty() });
        log_the_failure(&folder, "s1");
        pass(&mut talk, Duration::from_secs(90));
        assert!(dones(&talk.heard()).is_empty(), "{command:?}");
        assert_eq!(cancels(&talk), 0, "{command:?}");
        let _ = std::fs::remove_dir_all(&folder);
    }
}
