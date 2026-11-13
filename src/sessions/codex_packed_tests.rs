//! A Codex session that Codex packed, `rollout-<time>-<id>.jsonl.zst`, is listed and read as it was when it was a `.jsonl`; one that cannot be unpacked
//! is no row and no noise; and none is unpacked further than a `.jsonl` is read, because a few bytes of one can be gigabytes. Every file here is made by
//! the test, from the made-up lines of `codex_fixture` and from bytes that are written by hand: none is a session of anyone's.

use super::super::codex_fixture::{self as fx, Fixture, PROJECT, SESSIONS, Sess, Shape};
use super::*;
use crate::handoff::{self, Origin};
use crate::session_index;
use crate::testkit::mutate::{self, within_cpu};
use ruzstd::encoding::{CompressionLevel, compress_to_vec};
use serde_json::json;
use std::io::Cursor;

// ---- the files ----------------------------------------------------------------

/// What `text` is when it is packed into one frame.
fn packed(text: &str) -> Vec<u8> {
    compress_to_vec(text.as_bytes(), CompressionLevel::Fastest)
}

/// The lines of a rollout as a file has them.
fn text_of(lines: &[String]) -> String {
    lines.iter().map(|line| format!("{line}\n")).collect()
}

/// A frame that Zstandard sets aside for a program's own use: it says nothing, and a reader steps over it.
fn skippable(payload: &[u8]) -> Vec<u8> {
    let mut frame = 0x184D_2A50u32.to_le_bytes().to_vec();
    frame.extend((payload.len() as u32).to_le_bytes());
    frame.extend(payload);
    frame
}

/// The start of a frame that is only blocks: the magic, a descriptor with no size and no checksum, and a window of `2^log` bytes.
fn frame_start(log: u32) -> Vec<u8> {
    vec![0x28, 0xB5, 0x2F, 0xFD, 0x00, ((log - 10) << 3) as u8]
}

/// A block of `size` bytes that are all `byte`, as the frame has it: the three bytes of its header, and the byte.
fn run_block(size: u32, byte: u8, last: bool) -> [u8; 4] {
    let [a, b, c, _] = ((size << 3) | (1 << 1) | u32::from(last)).to_le_bytes();
    [a, b, c, byte]
}

/// A block of `bytes` as they are.
fn raw_block(bytes: &[u8], last: bool) -> Vec<u8> {
    let [a, b, c, _] = (((bytes.len() as u32) << 3) | u32::from(last)).to_le_bytes();
    [&[a, b, c][..], bytes].concat()
}

/// A file of `bytes`, last written three days before `now`.
fn write(path: &Path, bytes: &[u8], now: SystemTime) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, bytes).unwrap();
    File::options().write(true).open(path).unwrap().set_modified(now - Duration::from_secs(3 * 86_400)).unwrap();
}

/// The file of a rollout packed: its lines in one frame, named as a packed rollout is, written at the time it was, and the file taken away.
fn pack(path: &Path) -> PathBuf {
    let at = std::fs::metadata(path).unwrap().modified().unwrap();
    let name = path.file_name().unwrap().to_str().unwrap();
    let stem = name.strip_suffix(".jsonl").or_else(|| name.strip_suffix(".json")).unwrap();
    let to = path.with_file_name(format!("{stem}{PACKED}"));
    std::fs::write(&to, compress_to_vec(&std::fs::read(path).unwrap()[..], CompressionLevel::Fastest)).unwrap();
    File::options().write(true).open(&to).unwrap().set_modified(at).unwrap();
    std::fs::remove_file(path).unwrap();
    to
}

/// Every rollout of a home, packed in place.
fn pack_all(home: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    collect_rollouts(&home.join("sessions"), &mut found, 0, &[".jsonl"]);
    collect_rollouts(&home.join("archived_sessions"), &mut found, 0, &[".jsonl", ".json"]);
    found.iter().map(|path| pack(path)).collect()
}

/// A Codex home that has what a test puts in `sessions/2026/09/<day>/` and nothing else.
struct Home {
    dir: PathBuf,
    now: SystemTime,
}

impl Home {
    fn new(name: &str) -> Home {
        Home { dir: crate::testkit::scratch::fresh(name), now: SystemTime::now() }
    }

    fn put(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let path = self.dir.join("sessions/2026/09/20").join(name);
        write(&path, bytes, self.now);
        path
    }

    fn listed(&self) -> Vec<Past> {
        sessions(&self.dir, Ask { roots: None, going: false, archived: false, within: None, reach: Reach::ALL }, self.now)
    }
}

/// The session's own line, and one that asks.
fn meta(id: &str) -> String {
    let payload = json!({"id": id, "cwd": PROJECT});
    format!(r#"{{"ordinal":0,"payload":{payload},"timestamp":"2026-09-20T10:00:00.000Z","type":"session_meta"}}"#)
}

fn asking(ordinal: usize, text: &str) -> String {
    fx::said(Shape::New, ordinal, "user", vec![fx::words(Shape::New, "input_text", text)])
}

/// What a row says of its session, but the file it is in: the id, the title, the folder, whether the title is a name, when, and whether it was put away.
type Row = (String, String, PathBuf, bool, SystemTime, bool);

fn rows(found: &[Past]) -> Vec<Row> {
    found.iter().map(|past| (past.id.clone(), past.title.clone(), past.cwd.clone(), past.named, past.at, past.archived)).collect()
}

fn said_of_the_unlisted() -> Vec<String> {
    UNLISTED.with(|said| said.borrow().clone())
}

/// What the packed bytes unpack to, as far as `most` of them, and how much of the packed bytes was read to get it.
fn unpacked_text(bytes: &[u8], most: u64) -> (Vec<u8>, u64) {
    let mut counted = Counted { inner: Cursor::new(bytes), served: 0 };
    let mut text = Vec::new();
    unpacked(&mut counted, most, None).read_to_end(&mut text).unwrap();
    (text, counted.served)
}

/// A reader that counts the bytes it gives.
struct Counted<R> {
    inner: R,
    served: u64,
}

impl<R: Read> Read for Counted<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let read = self.inner.read(buf)?;
        self.served += read as u64;
        Ok(read)
    }
}

/// The same frame for ever: a file that has no end.
struct Endless {
    frame: Vec<u8>,
    at: usize,
}

impl Read for Endless {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let read = buf.len().min(self.frame.len() - self.at);
        buf[..read].copy_from_slice(&self.frame[self.at..self.at + read]);
        self.at = (self.at + read) % self.frame.len();
        Ok(read)
    }
}

// ---- a packed session is a session --------------------------------------------

#[test]
fn a_home_whose_rollouts_are_all_packed_lists_the_sessions_that_it_listed_before_they_were_packed() {
    let fixture = Fixture::new("packed-home");
    let (project, homes) = (Path::new(PROJECT), fixture.homes());
    let before = (earlier(project, &homes, 50, fixture.now), all_codex_archived(&fixture.home, 50, None, fixture.now));
    assert!(before.0.len() >= 5 && before.1.len() > before.0.len(), "{} and {} rows", before.0.len(), before.1.len());
    let files = pack_all(&fixture.home);
    assert_eq!(files.len(), SESSIONS.len() + 1, "every rollout of the home, the one that was put away too");
    UNLISTED.with(|said| said.borrow_mut().clear());
    let after = (earlier(project, &homes, 50, fixture.now), all_codex_archived(&fixture.home, 50, None, fixture.now));
    // The same titles (one of them is of a first message of two megabytes), folders, names, times and puttings away, and the rows are of the packed files.
    assert_eq!(rows(&after.0), rows(&before.0));
    assert_eq!(rows(&after.1), rows(&before.1));
    assert!(after.1.iter().all(|past| past.file.as_deref().is_some_and(|file| is_packed(file) && file.is_file())), "{:?}", after.1.iter().map(|past| &past.file).collect::<Vec<_>>());
    assert!(said_of_the_unlisted().is_empty(), "{:?}", said_of_the_unlisted());
}

#[test]
fn a_packed_session_is_found_by_its_id_as_the_one_that_is_not_packed_is() {
    let fixture = Fixture::new("packed-id");
    let ask = || codex_sessions(&[PathBuf::from(PROJECT)], &fixture.home, fixture.now, true, Reach::one("a1"));
    let before = ask();
    assert_eq!(before.len(), 1, "{before:?}");
    pack_all(&fixture.home);
    let after = ask();
    assert_eq!(rows(&after), rows(&before));
    assert!(is_packed(after[0].file.as_deref().unwrap()));
    // By the id alone, wherever the agent filed it; and the id of another session finds nothing.
    let found = filed::anywhere(Product::Codex, &fixture.homes(), "a1").expect("the session is found by its id");
    assert_eq!((found.id.as_str(), found.file.as_deref()), ("a1", after[0].file.as_deref()));
    assert!(codex_sessions(&[PathBuf::from(PROJECT)], &fixture.home, fixture.now, true, Reach::one("a")).is_empty());
}

#[test]
fn a_packed_session_in_several_frames_that_has_a_frame_with_no_lines_before_and_after_is_one_session() {
    let home = Home::new("packed-frames");
    let sess = SESSIONS[0];
    // The words of what was asked are in the second of the frames, with the lines of the preamble in the one before it.
    let mut bytes = skippable(b"put here by a program");
    for part in fx::lines(&sess).chunks(5) {
        bytes.extend(packed(&text_of(part)));
    }
    bytes.extend(skippable(b""));
    home.put(&format!("rollout-2026-09-20T10-00-00-{}.jsonl.zst", sess.id), &bytes);
    let listed = home.listed();
    assert_eq!(listed.iter().map(|past| (past.id.as_str(), past.title.as_str(), past.cwd.as_path())).collect::<Vec<_>>(), [(sess.id, sess.asked, Path::new(PROJECT))]);
}

#[test]
fn a_thread_that_went_on_in_a_second_file_is_read_through_its_first_file_where_that_is_packed() {
    let fixture = Fixture::new("packed-rewound");
    let pair = fx::put_rewound(&fixture.home, fixture.now);
    let whole = std::fs::metadata(&pair.first).unwrap().len();
    let first = pack(&pair.first);
    // The second file names the end of a line of what the first unpacks to, and the thread is read from the one and then the other.
    assert_eq!(pieces(&pair.second), [Piece { path: first.clone(), limit: Some(pair.kept) }, Piece { path: pair.second.clone(), limit: None }]);
    assert!(ends_a_line(&first, pair.kept) && ends_a_line(&first, whole));
    // Not where a line is cut, nor before the first byte, nor past the end of what is there, nor so far that it is not unpacked to see.
    for offset in [0, 1, pair.kept - 1, whole + 1, MOST_BASE + 1, u64::MAX] {
        assert!(!ends_a_line(&first, offset), "{offset}");
    }
    let found = all_codex(&fixture.home, 50, None, fixture.now);
    let rows: Vec<_> = found.iter().filter(|past| past.id == pair.id).collect();
    assert_eq!(rows.len(), 1, "{:?}", found.iter().map(|past| (&past.id, &past.title)).collect::<Vec<_>>());
    assert_eq!((rows[0].title.as_str(), rows[0].file.as_deref()), ("plant the sunflowers", Some(pair.second.as_path())));
}

#[test]
fn a_title_that_is_cut_in_a_packed_session_is_cut_between_clusters_and_as_it_is_in_a_file_that_is_not_packed() {
    // A family is one cluster of seven chars. A title keeps 89 chars before its ellipsis: the first text has 86 letters and then the family, which the
    // cut would go through; in the second the family ends at the 87th char and is kept with the two after it.
    let family = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}\u{200D}\u{1F466}";
    let home = Home::new("packed-title");
    let texts = [format!("{}{family} and then some more words of it", "a".repeat(86)), format!("{}{family} and then some more words of it", "a".repeat(80))];
    for (n, text) in texts.iter().enumerate() {
        let lines = text_of(&[meta(&format!("cut{n}")), asking(1, text)]);
        home.put(&format!("rollout-2026-09-20T10-00-0{n}-cut{n}.jsonl.zst"), &packed(&lines));
        home.put(&format!("rollout-2026-09-20T11-00-0{n}-plain{n}.jsonl"), lines.replace(&format!("cut{n}"), &format!("plain{n}")).as_bytes());
    }
    let listed = home.listed();
    let title = |id: &str| listed.iter().find(|past| past.id == id).unwrap_or_else(|| panic!("{id} is not listed: {listed:?}")).title.clone();
    assert_eq!(title("cut0"), format!("{}\u{2026}", "a".repeat(86)));
    assert_eq!(title("cut1"), format!("{}{family} a\u{2026}", "a".repeat(80)));
    for n in 0..2 {
        assert_eq!(title(&format!("cut{n}")), title(&format!("plain{n}")));
    }
}

#[test]
fn a_packed_session_is_handed_over_searched_and_shown_in_the_preview_as_the_file_it_was() {
    let home = Home::new("packed-read");
    let lines = text_of(&fx::lines(&SESSIONS[0]));
    let plain = home.put("rollout-2026-09-20T10-00-00-plain.jsonl", lines.as_bytes());
    let packed_file = home.put("rollout-2026-09-20T11-00-00-packed.jsonl.zst", &packed(&lines));
    let brief = |path: &Path| handoff::read_file(Product::Codex, path, Origin::default(), &[]).expect("a session that is read");
    assert_eq!(brief(&packed_file), brief(&plain));
    assert_eq!(brief(&packed_file).asked, [SESSIONS[0].asked]);
    let said = |path: &Path| session_index::read_messages(Product::Codex, path).expect("a session that is read");
    assert_eq!(said(&packed_file), said(&plain));
    assert!(said(&packed_file).iter().any(|message| &*message.text == SESSIONS[0].asked), "{:?}", said(&packed_file));
    let preview = |path: &Path| crate::sessions::tail::last_exchanges(Product::Codex, path, 8);
    assert_eq!(preview(&packed_file), preview(&plain));
    assert!(preview(&packed_file).iter().any(|row| row.user && row.text == SESSIONS[0].asked), "{:?}", preview(&packed_file));
}

// ---- a packed session that cannot be unpacked ----------------------------------

#[test]
fn a_packed_file_that_cannot_be_unpacked_is_no_row_and_no_panic_and_the_log_is_told_once_in_plain_words() {
    let home = Home::new("packed-broken");
    let lines = |id: &'static str| text_of(&fx::lines(&Sess { id, ..SESSIONS[0] }));
    let frame = packed(&lines("whole"));
    // Each is a file with a name that a packed session has: what is in it, whether it is a row, and the words that it is told to the log in (none: it is
    // nothing that is wrong with the file, or nothing is reached of it).
    let cases: Vec<(&str, Vec<u8>, bool, Option<&str>)> = vec![
        ("garbage", "this is not packed data, and is not a session either\n".repeat(40).into_bytes(), false, Some(NOT_PACKED)),
        ("empty", Vec::new(), false, None),
        ("cut", frame[..frame.len() * 3 / 5].to_vec(), false, Some(ENDS_TOO_SOON)),
        ("cut-short-of-the-end", frame[..frame.len() - 1].to_vec(), false, Some(ENDS_TOO_SOON)),
        ("a-block-that-is-none", [frame_start(23), vec![0xFF; 8]].concat(), false, Some(ENDS_TOO_SOON)),
        ("a-window-too-wide", [frame_start(27).as_slice(), &run_block(1 << 17, b'a', true)].concat(), false, Some(TOO_WIDE)),
        ("not-a-session", packed("hello\nworld\n"), false, None),
        ("nothing-asked", packed(&text_of(&[meta("nothing-asked")])), false, None),
        ("head-and-then-damage", [packed(&lines("head-and-then-damage")), vec![0xDE; 64]].concat(), true, None),
        ("head-in-a-frame-of-its-own", [packed(&text_of(&[meta("head-in-a-frame-of-its-own")])), vec![0xDE; 64]].concat(), false, Some(NOT_PACKED)),
        ("whole", frame.clone(), true, None),
    ];
    for (n, (name, bytes, _, _)) in cases.iter().enumerate() {
        home.put(&format!("rollout-2026-09-20T10-00-{n:02}-{name}.jsonl.zst"), bytes);
    }
    home.put("rollout-2026-09-20T12-00-00-plain.jsonl", text_of(&fx::lines(&Sess { id: "plain", ..SESSIONS[1] })).as_bytes());
    UNLISTED.with(|said| said.borrow_mut().clear());
    let listed = home.listed();
    let mut ids: Vec<&str> = listed.iter().map(|past| past.id.as_str()).collect();
    ids.sort_unstable();
    assert_eq!(ids, ["head-and-then-damage", "plain", "whole"]);
    let said = said_of_the_unlisted();
    for (name, _, _, words) in &cases {
        let told: Vec<&String> = said.iter().filter(|line| line.contains(&format!("-{name}.jsonl.zst"))).collect();
        match words {
            Some(words) => {
                assert_eq!(told.len(), 1, "{name}: {said:?}");
                assert!(told[0].starts_with("cannot list the sessions of Codex in ") && told[0].ends_with(&format!(": {words}")), "{name}: {}", told[0]);
            }
            None => assert!(told.is_empty(), "{name}: {told:?}"),
        }
    }
    // Plain words: no number of the system's, no name of the library's.
    assert!(said.iter().all(|line| !line.contains("os error") && !line.contains("Frame") && !line.contains("FailedTo")), "{said:?}");
}

#[test]
fn a_packed_file_that_is_cut_or_changed_anywhere_is_read_as_far_as_what_was_unpacked_before_it_and_panics_at_nothing() {
    let lines = [meta("f1"), asking(1, "first thing"), asking(2, "another thing")];
    let (first, rest) = (packed(&text_of(&lines[..1])), packed(&text_of(&lines[1..])));
    let (one, two) = (packed(&text_of(&lines)), [first.clone(), rest].concat());
    // A cut of one frame says nothing: a frame keeps what it unpacked until it ends, and a half of a line is not a line. A cut of the second frame of two says
    // the first.
    for cut in 0..one.len() {
        assert!(unpacked_text(&one[..cut], MOST_READ).0.is_empty(), "cut at {cut}");
    }
    assert_eq!(unpacked_text(&one, MOST_READ).0, text_of(&lines).as_bytes());
    for cut in 0..=two.len() {
        let expected = match cut {
            cut if cut < first.len() => "".to_string(),
            cut if cut < two.len() => text_of(&lines[..1]),
            _ => text_of(&lines),
        };
        assert_eq!(unpacked_text(&two[..cut], MOST_READ).0, expected.as_bytes(), "cut at {cut} of {}", two.len());
    }
    // And bytes that are changed, as the test kit changes them: every input is read, and no more than was asked for is given.
    let corpus = vec![one.clone(), two, [skippable(b"abc"), one].concat()];
    mutate::run("a packed rollout", &corpus, 4_000, 0xc0de5, |input| {
        let (text, served) = unpacked_text(input, 1_000);
        assert!(text.len() <= 1_000 && served <= input.len() as u64);
        let mut lines_read = 0;
        read_lines_from(unpacked(Cursor::new(input), MOST_READ, None), |_, _| {
            lines_read += 1;
            true
        });
        assert!(lines_read <= MOST_LINES);
    });
}

// ---- a packed file that is large ----------------------------------------------

#[test]
fn a_file_of_frames_with_no_end_is_read_as_far_as_a_file_that_is_not_packed_is_and_no_further() {
    // Frames of 4,000 bytes that are not packed smaller and have no newline: the first line of what they unpack to is as long as the file is.
    let frame = compress_to_vec(&[b'x'; 4_000][..], CompressionLevel::Uncompressed);
    let mut counted = Counted { inner: Endless { frame, at: 0 }, served: 0 };
    let mut lines = 0;
    within_cpu("frames that have no end", 2, || {
        assert!(read_lines_from(unpacked(&mut counted, MOST_READ, None), |_, _| {
            lines += 1;
            true
        })
        .is_some());
    });
    assert_eq!(lines, 0, "a line that has no end is not one");
    assert!(counted.served > MOST_READ && counted.served < MOST_READ + (1 << 20), "{} bytes were read", counted.served);
}

#[test]
fn the_end_of_a_packed_session_is_found_by_unpacking_all_of_it_and_is_none_where_that_is_more_than_may_be() {
    // 20 MiB of a first line that has no end, and then the line that is the last of it.
    let last = text_of(&[asking(1, "the last thing asked")]);
    let mut bytes = frame_start(23);
    for _ in 0..160 {
        bytes.extend(run_block(1 << 17, b'x', false));
    }
    bytes.extend(raw_block(format!("\n{last}").as_bytes(), true));
    let home = Home::new("packed-end");
    let file = home.put("rollout-2026-09-20T10-00-00-end.jsonl.zst", &bytes);
    let (tail, whole) = within_cpu("the end of 20 MiB", 2, || crate::sessions::tail::tail_of(&file)).expect("the end of a packed file");
    assert!(!whole && tail.len() == 8 << 20 && tail.ends_with(last.as_bytes()), "{} bytes, whole {whole}", tail.len());
    // The words of the line that the end has are what the preview shows; the line that the end cuts in two is not read.
    let rows = crate::sessions::tail::last_exchanges(Product::Codex, &file, 8);
    assert_eq!(rows.iter().map(|row| (row.user, row.text.as_str())).collect::<Vec<_>>(), [(true, "the last thing asked")]);
    // A file that says 75 MiB has its end past what is unpacked to find it: it has none, and the preview is empty and says nothing.
    let mut more = frame_start(23);
    for block in 0..600 {
        more.extend(run_block(1 << 17, b'x', block == 599));
    }
    let file = home.put("rollout-2026-09-20T11-00-00-more.jsonl.zst", &more);
    UNLISTED.with(|said| said.borrow_mut().clear());
    assert!(within_cpu("the end of 75 MiB", 2, || crate::sessions::tail::tail_of(&file)).is_none());
    assert!(crate::sessions::tail::last_exchanges(Product::Codex, &file, 8).is_empty());
    assert!(said_of_the_unlisted().is_empty(), "{:?}", said_of_the_unlisted());
}

#[test]
fn a_frame_of_a_hundred_gigabytes_in_four_megabytes_is_unpacked_to_what_is_asked_and_the_file_is_not_read_to_its_end() {
    // 2^20 blocks of 128 KiB that are all one letter each, in a frame with a window of 8 MiB: the file is 4 MiB, and what it says is 128 GiB.
    let mut bomb = frame_start(23);
    for block in 0..1u32 << 20 {
        bomb.extend(run_block(1 << 17, b'a', block == (1 << 20) - 1));
    }
    assert!(bomb.len() < 5 << 20);
    let (text, served) = within_cpu("a frame of a hundred gigabytes", 2, || unpacked_text(&bomb, MOST_READ));
    assert_eq!((text.len() as u64, text.iter().all(|byte| *byte == b'a')), (MOST_READ, true));
    assert!(served < 128 * 1024, "{served} bytes of {} were read", bomb.len());
    // As a session: its first line has no end, and it is no row, and nothing is said of it.
    let home = Home::new("packed-bomb");
    home.put("rollout-2026-09-20T10-00-00-bomb.jsonl.zst", &bomb);
    UNLISTED.with(|said| said.borrow_mut().clear());
    assert!(within_cpu("a bomb listed", 2, || home.listed()).is_empty());
    assert!(said_of_the_unlisted().is_empty(), "{:?}", said_of_the_unlisted());
}
