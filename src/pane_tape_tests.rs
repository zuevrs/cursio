use std::path::{Path, PathBuf};

use super::*;
use crate::atomic_file::kit;
use crate::snapshot;

const MINUTE: u64 = 60_000;
const MIB: u64 = 1024 * 1024;

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, most: usize) -> usize {
        (self.next() % most as u64) as usize
    }
}

/// What a busy program prints: colours of every kind, wide letters and ones with accents, links, titles, a line that wraps, tabs, the
/// cursor moved about, a synchronised update, the alternate screen, a device control and an application command, lines inserted and
/// deleted. A keyframe does not carry a saved cursor, a character set, a scroll region or a tab stop, and neither does the picture a
/// window is given, so a stream that sets one of those is left out.
fn stream(lines: usize, seed: u64) -> Vec<u8> {
    let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let mut out = String::new();
    for n in 0..lines {
        match rng.below(18) {
            0 => out.push_str(&format!("\x1b[3{}mcolour {n}\x1b[0m plain tail", rng.below(8))),
            1 => out.push_str(&format!("\x1b[38;5;{}m\x1b[48;5;{}m indexed {n} \x1b[0m", rng.below(256), rng.below(256))),
            2 => out.push_str(&format!("\x1b[38;2;{};{};{}mtrue colour {n}\x1b[0m", rng.below(256), rng.below(256), rng.below(256))),
            3 => out.push_str(&format!("\u{65e5}\u{672c}\u{8a9e} {n} \u{d55c}\u{ad6d}\u{c5b4} \u{1f600}\u{1f680}")),
            4 => out.push_str(&format!("e\u{301} a\u{308}\u{323} {n}")),
            5 => out.push_str(&format!("see \x1b]8;id=l{n};https://example.com/{n}\x1b\\the page\x1b]8;;\x1b\\ now")),
            6 => out.push_str(&format!("\x1b]0;title {n}\x07\x1b]2;other {n}\x1b\\shown {n}")),
            7 => out.push_str(&format!("{n} {}", "w".repeat(60 + rng.below(120)))),
            8 => out.push_str("a\tb\tc\x08\x08x\ty"),
            9 => out.push_str(&format!("\x1b[{};{}Hat {n}", 1 + rng.below(24), 1 + rng.below(70))),
            10 => out.push_str(&format!("\x1b[{}A\x1b[{}C\x1b[Kmoved {n}\x1b[J", rng.below(5), rng.below(20))),
            11 => out.push_str(&format!("\x1b[?2026hupdate {n}\x1b[2K\rrepainted {n}\x1b[?2026l")),
            12 => out.push_str(&format!("\x1b[?1049halt screen {n}\x1b[2;3Hmore\x1b[?1049lback {n}")),
            13 => out.push_str(&format!("\x1bPq#0;2;0;0;0~~~\x1b\\sixel {n}\x1b_Gi={n},a=q;AAAA\x1b\\kitty")),
            14 => out.push_str(&format!("\x1b[2Linsert {n}\x1b[2M\x1b[1Sscroll {n}\x1b[1T")),
            15 => out.push_str(&format!("{n}\x1b[?25l\x1b[?25hcursor")),
            16 => out.push_str(&format!("line {n} of the plain kind, with nothing to say about itself but how long it is")),
            _ => out.push_str(&n.to_string()),
        }
        out.push_str("\r\n");
    }
    out.into_bytes()
}

/// A terminal that is fed the way the server feeds a pane.
struct Live {
    term: Term<VoidListener>,
    parser: Processor<StdSyncHandler>,
    taps: crate::osc::Taps,
}

impl Live {
    fn new(cols: usize, rows: usize) -> Live {
        Live {
            term: Term::new(crate::osc::emulator(0, Osc52::CopyPaste), &Dims(cols, rows), VoidListener),
            parser: Processor::<StdSyncHandler>::new(),
            taps: crate::osc::Taps::default(),
        }
    }

    fn feed(&mut self, bytes: &[u8]) {
        crate::osc::advance(&mut self.parser, &mut self.term, &mut self.taps, None, bytes);
    }

    /// The screen as text, with the mark of a tab as the blank that a picture of the screen makes of it (`screen_at`).
    fn text(&self) -> String {
        snapshot::text(&self.term, 0).replace('\t', " ")
    }

    fn keyframe(&mut self) -> Option<Vec<u8>> {
        keyframe(&mut self.term, &self.parser)
    }
}

/// A pane with a tape: what is printed goes to the tape first and then to the terminal, as in the server.
struct Pane {
    live: Live,
    tape: Tape,
    clock: u64,
}

impl Pane {
    fn new(limits: Limits, cols: usize, rows: usize, folder: PathBuf, clock: u64) -> Pane {
        let mut live = Live::new(cols, rows);
        let mut tape = Tape::with_limits(limits);
        let screen = live.keyframe().expect("an empty terminal holds nothing back");
        tape.start(clock, (cols as u16, rows as u16), &screen, folder);
        Pane { live, tape, clock }
    }

    fn print(&mut self, after_ms: u64, bytes: &[u8]) {
        self.clock += after_ms;
        let Pane { live, tape, clock } = self;
        tape.heard(*clock, bytes, || live.keyframe());
        live.feed(bytes);
    }

    fn resize(&mut self, after_ms: u64, cols: usize, rows: usize) {
        self.clock += after_ms;
        self.live.term.resize(Dims(cols, rows));
        self.tape.resized(self.clock, (cols as u16, rows as u16));
    }

    /// What the saving thread does in a second.
    fn pass(&mut self) {
        let now = self.clock;
        let tape = &mut self.tape;
        pass(now, |with| with(tape));
    }

    fn rebuilt(&self, ago_ms: u64) -> Result<String, Missing> {
        let hit = self.tape.find(self.clock, ago_ms)?;
        Ok(hit.screen().expect("the segment can be read"))
    }
}

fn disk_bytes(folder: &Path) -> u64 {
    std::fs::read_dir(folder).map(|entries| entries.flatten().filter_map(|entry| entry.metadata().ok()).map(|meta| meta.len()).sum()).unwrap_or(0)
}

fn files_in(folder: &Path) -> usize {
    std::fs::read_dir(folder).map(|entries| entries.flatten().count()).unwrap_or(0)
}

/// What the pieces of a flood say: the number at the front of each piece that was heard, in the order of the segment.
fn numbers_of(raw: &[u8]) -> Vec<u64> {
    let mut at = 1;
    take(raw, &mut at).expect("columns");
    take(raw, &mut at).expect("rows");
    let screen = take(raw, &mut at).expect("length") as usize;
    at += screen;
    let mut numbers = Vec::new();
    while at < raw.len() {
        let tag = raw[at];
        at += 1;
        take(raw, &mut at).expect("time");
        match tag {
            OUT => {
                let length = take(raw, &mut at).expect("length") as usize;
                numbers.push(u64::from_le_bytes(raw[at..at + 8].try_into().unwrap()));
                at += length;
            }
            SIZE => {
                take(raw, &mut at).expect("columns");
                take(raw, &mut at).expect("rows");
            }
            other => panic!("a record of kind {other}"),
        }
    }
    numbers
}

/// A piece of a flood: its number, then bytes that do not pack.
fn flood_piece(number: u64, rng: &mut Rng, size: usize) -> Vec<u8> {
    let mut piece = Vec::with_capacity(size + 8);
    piece.extend_from_slice(&number.to_le_bytes());
    while piece.len() < size {
        piece.extend_from_slice(&rng.next().to_le_bytes());
    }
    piece.truncate(size);
    piece
}

#[test]
fn numbers_are_written_and_read_in_as_few_bytes_as_they_need() {
    for number in [0, 1, 127, 128, 300, 16_383, 16_384, u64::from(u32::MAX), u64::MAX] {
        let mut bytes = Vec::new();
        put(&mut bytes, number);
        let mut at = 0;
        assert_eq!(take(&bytes, &mut at), Some(number));
        assert_eq!(at, bytes.len());
    }
    let mut bytes = Vec::new();
    put(&mut bytes, 300);
    assert_eq!(bytes.len(), 2);
    assert_eq!(take(&bytes[..1], &mut 0), None, "a number that is cut is nothing");
    assert_eq!(take(&[0x80; 11], &mut 0), None, "a number that does not end is nothing");
}

#[test]
fn a_screen_is_built_again_as_it_stood_at_every_moment_of_the_tape() {
    let folder = kit::folder("pane-tape-moments");
    let mut pane = Pane::new(Limits::small(60 * MINUTE, 64 * MIB, 5_000, 10 * MINUTE), 80, 24, folder.clone(), 1_000_000);
    let bytes = stream(2_000, 7);
    let mut rng = Rng(99);
    let mut moments = Vec::new();
    let (mut at, mut pieces) = (0, 0);
    while at < bytes.len() {
        let end = (at + 1 + rng.below(300)).min(bytes.len());
        pane.print(1 + rng.below(40) as u64, &bytes[at..end]);
        if pieces % 37 == 36 {
            let (cols, rows) = [(80, 24), (60, 10), (100, 30), (80, 24)][rng.below(4)];
            pane.resize(1, cols, rows);
        }
        moments.push((pane.clock, pane.live.text()));
        at = end;
        pieces += 1;
        if pieces % 25 == 0 {
            pane.pass();
        }
    }
    let on_disk = pane.tape.kept.len();
    assert!(on_disk >= 3, "some of the segments are files by now ({on_disk})");
    assert!(pane.tape.waiting.len() + usize::from(pane.tape.open.is_some()) >= 1, "and some are still in memory");
    let sealed = pane.tape.kept.len() + pane.tape.waiting.len();
    assert!(sealed >= 8, "the stream rolled over many times ({sealed} segments sealed of {} bytes)", bytes.len());
    for (clock, text) in &moments {
        assert_eq!(&pane.rebuilt(pane.clock - clock).unwrap(), text, "the screen {} ms before the end", pane.clock - clock);
    }
    pane.pass();
    for (clock, text) in moments.iter().step_by(11) {
        assert_eq!(&pane.rebuilt(pane.clock - clock).unwrap(), text, "the same from the files, {} ms before the end", pane.clock - clock);
    }
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn a_segment_that_begins_where_the_stream_is_at_rest_is_the_same_as_one_that_ran_from_the_start() {
    let bytes = stream(150, 3);
    let whole = {
        let mut live = Live::new(80, 24);
        live.feed(&bytes);
        live.text()
    };
    let (mut at_rest, mut cut_wrong) = (0, 0);
    let mut differ = Vec::new();
    for cut in (1..bytes.len()).step_by(2) {
        let mut before = Live::new(80, 24);
        before.feed(&bytes[..cut]);
        let Some(key) = before.keyframe() else { continue };
        let mut after = Live::new(80, 24);
        after.feed(&key);
        after.feed(&bytes[cut..]);
        if scan(Rest::Ground, &bytes[..cut]) == Rest::Ground {
            at_rest += 1;
            let (said, wanted) = (after.text(), whole.as_str());
            if said != wanted && differ.len() < 5 {
                let row = said.lines().zip(wanted.lines()).position(|(said, wanted)| said != wanted);
                differ.push(format!("byte {cut}, row {row:?}: {:?} against {:?}", row.and_then(|row| said.lines().nth(row)), row.and_then(|row| wanted.lines().nth(row))));
            }
        } else if after.text() != whole {
            cut_wrong += 1;
        }
    }
    assert!(differ.is_empty(), "a segment that begins where the stream is at rest shows another screen at the end:\n{}", differ.join("\n"));
    assert!(at_rest > 1_000, "the stream is at rest in many places ({at_rest})");
    assert!(cut_wrong > 20, "and a cut inside a sequence does change the screen, which is why a segment waits ({cut_wrong})");
}

#[test]
fn a_stream_that_is_never_at_rest_does_not_make_a_segment_without_end() {
    let folder = kit::folder("pane-tape-forced");
    let mut pane = Pane::new(Limits::small(60 * MINUTE, 64 * MIB, 4_000, 10 * MINUTE), 80, 24, folder.clone(), 5_000);
    pane.print(1, b"\x1b]0;a title that never ends");
    for step in 0..1_000 {
        pane.print(1, format!("{step:05} still inside the title ").as_bytes());
    }
    let sealed = pane.tape.kept.len() + pane.tape.waiting.len();
    assert!(sealed >= 3, "a segment was closed each time it had grown to twice its size ({sealed})");
    let longest = pane.tape.waiting.iter().map(|one| one.raw.len()).max().unwrap_or(0);
    assert!(longest < 4_000 * 2 + 200, "none is longer than that ({longest})");
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn the_bytes_held_never_pass_the_cap_in_a_flood_and_the_oldest_go_first() {
    for every in [100_u64, 1_500] {
        let folder = kit::folder(&format!("pane-tape-flood-{every}"));
        let most = Limits::DEFAULT.most_bytes;
        let mut tape = Tape::default();
        tape.start(0, (80, 24), b"", folder.clone());
        let mut rng = Rng(5);
        let pieces = 4_200_u64;
        let piece_bytes = 32 * 1024;
        let mut peak = 0;
        let mut disk_peak = 0;
        for number in 0..pieces {
            tape.heard(number, &flood_piece(number, &mut rng, piece_bytes), || Some(Vec::new()));
            peak = peak.max(tape.held());
            assert!(tape.held() <= most, "after piece {number}: {} bytes held", tape.held());
            if number % 16 == 0 {
                disk_peak = disk_peak.max(disk_bytes(&folder));
                assert!(disk_peak <= most, "after piece {number}: {disk_peak} bytes on the disk");
            }
            if number % every == every - 1 {
                pass(number, |with| with(&mut tape));
                disk_peak = disk_peak.max(disk_bytes(&folder));
                assert!(disk_bytes(&folder) <= most, "after the pass at piece {number}: {} bytes on the disk", disk_bytes(&folder));
                assert_eq!(tape.kept_bytes, tape.kept.iter().map(|one| one.bytes).sum::<u64>(), "the count of the files is kept");
                assert_eq!(tape.waiting_bytes, tape.waiting.iter().map(Waiting::bytes).sum::<u64>(), "so is the count of the waiting");
            }
        }
        pass(pieces, |with| with(&mut tape));
        assert!(pieces * piece_bytes as u64 > 2 * most, "the flood is more than twice the cap");
        assert!(peak > most - 8 * MIB, "the tape came up to the cap and not far below it ({peak} of {most})");
        assert!(tape.held() > most - 8 * MIB && tape.held() <= most, "and it holds that at the end ({})", tape.held());

        // What is left is the newest, in order, with nothing missing between: the oldest went first.
        let mut files: Vec<PathBuf> = std::fs::read_dir(&folder).unwrap().flatten().map(|entry| entry.path()).collect();
        files.sort();
        assert_eq!(files.len(), tape.kept.len(), "every file is one that the tape keeps, and no other is left");
        let mut left = Vec::new();
        for file in &files {
            left.extend(numbers_of(&read(file).expect("a file of the tape").1));
        }
        left.extend(numbers_of(&tape.open.as_ref().expect("a segment is being made").raw));
        assert_eq!(*left.last().unwrap(), pieces - 1, "the newest piece is there");
        assert!(left[0] > pieces / 3, "the oldest pieces are gone (the first is {})", left[0]);
        assert!(left.windows(2).all(|pair| pair[1] == pair[0] + 1), "nothing is missing between the first and the last");
        assert!(left.len() as u64 * piece_bytes as u64 > most - 8 * MIB, "and it is as much as the cap allows");
        let _ = std::fs::remove_dir_all(folder);
    }
}

#[test]
fn a_segment_that_is_let_go_of_while_it_is_written_stays_counted_until_the_write_ends() {
    let folder = kit::folder("pane-tape-ghost");
    let limits = Limits::small(60 * MINUTE, 40_000, 4_000, 10 * MINUTE);
    let mut tape = Tape::with_limits(limits);
    tape.start(0, (80, 24), b"", folder.clone());
    let mut rng = Rng(11);
    for number in 0..14 {
        tape.heard(number, &flood_piece(number, &mut rng, 1_000), || Some(Vec::new()));
    }
    let work = tape.work(20).expect("segments are waiting");
    assert!(work.write.len() >= 2, "some segments are on their way to the disk ({})", work.write.len());
    let writing: Vec<u64> = work.write.iter().map(|piece| piece.seq).collect();
    for number in 14..60 {
        tape.heard(number, &flood_piece(number, &mut rng, 1_000), || Some(Vec::new()));
        assert!(tape.held() <= limits.most_bytes, "after piece {number}: {} bytes held", tape.held());
    }
    assert!(tape.waiting.iter().any(|one| one.dead), "the ones that were on their way were let go of");
    let before = tape.held();
    for piece in &work.write {
        let wrote = write(&work.folder, piece).ok();
        assert!(!tape.wrote(piece.seq, wrote), "the file of segment {} is not wanted", piece.seq);
        let _ = std::fs::remove_file(segment_path(&work.folder, piece.seq));
    }
    assert!(tape.held() < before, "and their bytes are free once the writes are over");
    assert!(writing.iter().all(|seq| tape.waiting.iter().all(|one| one.seq != *seq)), "none of them is left");
    assert_eq!(files_in(&folder), 0, "no file of theirs is left on the disk");
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn a_pane_that_closes_frees_its_tape() {
    let folder = kit::folder("pane-tape-close");
    let limits = Limits::small(60 * MINUTE, 8 * MIB, 20_000, 10 * MINUTE);
    let mut tape = Tape::with_limits(limits);
    tape.start(0, (80, 24), b"", folder.clone());
    let mut rng = Rng(21);
    for number in 0..400 {
        tape.heard(number, &flood_piece(number, &mut rng, 4_000), || Some(Vec::new()));
        if number % 50 == 49 {
            pass(number, |with| with(&mut tape));
        }
    }
    pass(400, |with| with(&mut tape));
    assert!(files_in(&folder) >= 3 && tape.held() > 0, "a tape of {} bytes in {} files", tape.held(), files_in(&folder));
    let gone = tape.close().expect("the folder is handed back");
    assert_eq!(gone, folder);
    assert_eq!(tape.held(), 0, "nothing is held in memory");
    std::fs::remove_dir_all(&gone).unwrap();
    assert!(!folder.exists(), "and nothing is on the disk");
    tape.heard(500, b"typed after the pane was closed", || Some(Vec::new()));
    tape.resized(500, (100, 30));
    tape.start(500, (80, 24), b"", folder.clone());
    assert_eq!(tape.held(), 0, "a pane that is closed takes nothing more");
    assert!(!tape.busy() && tape.work(501).is_none());
    assert!(matches!(tape.find(501, 1_000), Err(Missing::Nothing)));
    assert!(!folder.exists());
}

#[test]
fn a_write_that_ends_after_the_pane_was_closed_removes_its_own_file() {
    let folder = kit::folder("pane-tape-late");
    let mut tape = Tape::with_limits(Limits::small(60 * MINUTE, 8 * MIB, 3_000, 10 * MINUTE));
    tape.start(0, (80, 24), b"", folder.clone());
    let mut rng = Rng(31);
    for number in 0..12 {
        tape.heard(number, &flood_piece(number, &mut rng, 1_000), || Some(Vec::new()));
    }
    let mut calls = 0;
    pass(20, |with| {
        calls += 1;
        // The pane is closed after the segments were taken for writing and before the first write ends.
        if calls == 2 {
            tape.close();
        }
        with(&mut tape)
    });
    assert!(calls >= 3, "segments were written ({calls} calls)");
    assert_eq!(tape.held(), 0);
    assert_eq!(files_in(&folder), 0, "no file is left");
    assert!(!folder.exists(), "and the folder went with them");
}

#[test]
fn a_segment_that_is_older_than_the_tape_keeps_is_let_go_of_and_no_older_time_is_given() {
    let folder = kit::folder("pane-tape-hour");
    let start = 10 * 60 * MINUTE;
    let mut pane = Pane::new(Limits::small(60 * MINUTE, 64 * MIB, 2_000, 5 * MINUTE), 80, 24, folder.clone(), start);
    for minute in 0..180 {
        pane.print(MINUTE, format!("minute {minute}\r\n").as_bytes());
        if minute % 3 == 0 {
            pane.pass();
        }
    }
    pane.pass();
    assert!(matches!(pane.tape.find(pane.clock, 60 * MINUTE + 1), Err(Missing::Beyond)), "more than the tape keeps is refused");
    let hour_ago = pane.rebuilt(60 * MINUTE).expect("the whole hour is there");
    assert!(hour_ago.contains("minute 119"), "{hour_ago}");
    let now = pane.rebuilt(0).unwrap();
    assert!(now.contains("minute 179"), "{now}");
    let oldest = pane.tape.kept.front().expect("files are kept").start_ms;
    assert!(pane.clock - oldest <= 60 * MINUTE + 9 * MINUTE, "the oldest file begins {} minutes ago", (pane.clock - oldest) / MINUTE);
    let files = files_in(&folder);
    assert!((8..=20).contains(&files), "an hour is some {files} files, not three hours of them");
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn a_time_that_is_not_on_the_tape_is_told_as_one_of_four_ways() {
    let folder = kit::folder("pane-tape-gaps");
    let mut tape = Tape::with_limits(Limits::small(60 * MINUTE, 8 * MIB, 20_000, 10 * MINUTE));
    assert!(matches!(tape.find(1_000, 10), Err(Missing::Nothing)), "a pane that never had an agent has no tape");
    let mut live = Live::new(80, 24);
    let key = live.keyframe().unwrap();
    let t0 = 100 * MINUTE;
    tape.start(t0, (80, 24), &key, folder.clone());
    tape.heard(t0 + MINUTE, b"first run\r\n", || None);
    tape.stop(t0 + 2 * MINUTE);
    tape.start(t0 + 10 * MINUTE, (80, 24), &key, folder.clone());
    tape.heard(t0 + 11 * MINUTE, b"second run\r\n", || None);
    let now = t0 + 12 * MINUTE;
    match tape.find(now, 15 * MINUTE) {
        Err(Missing::Before { goes_back_ms }) => assert_eq!(goes_back_ms, 12 * MINUTE),
        other => panic!("before the tape began: {:?}", other.err()),
    }
    match tape.find(now, 5 * MINUTE) {
        Err(Missing::Gap { stopped_ago_ms, again_ago_ms }) => {
            assert_eq!(stopped_ago_ms, 10 * MINUTE);
            assert_eq!(again_ago_ms, Some(2 * MINUTE));
        }
        other => panic!("between the two runs: {:?}", other.err()),
    }
    assert_eq!(tape.find(now, 11 * MINUTE).unwrap().screen().unwrap().trim_end(), "first run", "inside the first run");
    assert!(tape.find(now, 30 * 1000).unwrap().screen().unwrap().contains("second run"), "inside the second run");
    assert!(!tape.find(now, 90 * 1000).unwrap().screen().unwrap().contains("second run"), "before the second run said anything");
    assert!(matches!(tape.find(now, 61 * MINUTE), Err(Missing::Beyond)));
    for missing in [Missing::Nothing, Missing::Before { goes_back_ms: 90_000 }, Missing::Gap { stopped_ago_ms: 600_000, again_ago_ms: None }, Missing::Beyond] {
        assert!(!missing.words(7).is_empty());
    }
    assert!(Missing::Nothing.words(7).contains("pane 7") && Missing::Before { goes_back_ms: 1 }.words(8).contains("pane 8"));
    assert!(Missing::Before { goes_back_ms: 90_000 }.words(7).contains("90 seconds"));
    assert!(Missing::Before { goes_back_ms: 20 * MINUTE }.words(7).contains("20 minutes"));
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn a_clock_that_goes_back_does_not_put_a_segment_before_the_one_it_follows() {
    let mut tape = Tape::with_limits(Limits::small(60 * MINUTE, 8 * MIB, 600, 10 * MINUTE));
    tape.start(1_000_000, (80, 24), b"", PathBuf::from("/nonexistent/pane-tape"));
    let mut rng = Rng(41);
    for number in 0..60 {
        let time = 1_000_000_u64.saturating_add(number * 50).saturating_sub(rng.below(4_000) as u64);
        tape.heard(time, &flood_piece(number, &mut rng, 300), || Some(Vec::new()));
    }
    let starts: Vec<u64> = tape.waiting.iter().map(|one| one.start_ms).chain(tape.open.iter().map(|one| one.start_ms)).collect();
    assert!(starts.len() > 5 && starts.windows(2).all(|pair| pair[0] <= pair[1]), "{starts:?}");
}

#[cfg(unix)]
#[test]
fn the_files_and_the_folders_of_a_tape_are_for_the_owner_alone() {
    use std::os::unix::fs::PermissionsExt as _;
    let data = kit::folder("pane-tape-modes");
    let folder = folder(&data, 3);
    let mut tape = Tape::with_limits(Limits::small(60 * MINUTE, 8 * MIB, 500, 10 * MINUTE));
    tape.start(0, (80, 24), b"", folder.clone());
    let mut rng = Rng(51);
    for number in 0..10 {
        tape.heard(number, &flood_piece(number, &mut rng, 200), || Some(Vec::new()));
    }
    pass(20, |with| with(&mut tape));
    let mode_of = |path: &Path| std::fs::metadata(path).unwrap().permissions().mode() & 0o777;
    assert!(files_in(&folder) >= 2);
    assert_eq!(mode_of(&root(&data)), 0o700, "the folder of all the tapes");
    assert_eq!(mode_of(&folder), 0o700, "the folder of the pane");
    for entry in std::fs::read_dir(&folder).unwrap().flatten() {
        assert_eq!(mode_of(&entry.path()), 0o600, "{:?}", entry.path());
    }
    sweep(&data);
    assert!(!root(&data).exists(), "the sweep takes them all");
    let _ = std::fs::remove_dir_all(data);
}

#[test]
fn a_file_that_is_cut_changed_or_not_ours_is_nothing_and_a_small_one_cannot_swell() {
    let raw: Vec<u8> = key_record((80, 24), b"hello").into_iter().chain(b"\x02\x01\x03abc".iter().copied()).collect();
    let packed = pack(42, &raw);
    assert_eq!(unpack(&packed), Some((42, raw.clone())));
    let mut rng = Rng(77);
    let plain: Vec<u8> = (0..4_000).map(|_| rng.next() as u8).collect();
    let stored = pack(7, &plain);
    assert_eq!(stored.len(), plain.len() + HEADER, "a segment that does not pack is stored as it is, so a file is never more than that");
    assert_eq!(unpack(&stored), Some((7, plain)));
    let squeezed = pack(8, &vec![b'x'; 100_000]);
    assert!(squeezed.len() < 2_000, "text that repeats packs well ({})", squeezed.len());

    assert_eq!(unpack(&packed[..HEADER - 1]), None);
    assert_eq!(unpack(&squeezed[..squeezed.len() - 3]), None, "a frame that is cut");
    let mut wrong = packed.clone();
    wrong[0] ^= 1;
    assert_eq!(unpack(&wrong), None, "not our magic");
    let mut says_more = squeezed.clone();
    says_more[16..20].copy_from_slice(&(MOST_RAW as u32 + 1).to_le_bytes());
    assert_eq!(unpack(&says_more), None, "a length that no segment has");
    let mut says_less = squeezed.clone();
    says_less[16..20].copy_from_slice(&10_u32.to_le_bytes());
    assert_eq!(unpack(&says_less), None, "a frame that unpacks to more than the file says is not read to its end");
    let mut kind = packed.clone();
    kind[20] = 9;
    assert_eq!(unpack(&kind), None, "a kind that is not known");
    assert_eq!(unpack(&[]), None);

    assert_eq!(screen_at(&[], 0, 0), None);
    assert_eq!(screen_at(&[OUT, 1, 2], 0, 0), None, "a segment must begin with a keyframe");
    assert_eq!(screen_at(&raw[..raw.len() - 1], 0, u64::MAX), None, "a record that is cut");
    let mut odd = raw.clone();
    odd.extend_from_slice(&[9, 0]);
    assert_eq!(screen_at(&odd, 0, u64::MAX), None, "a record of a kind that is not known");
    let huge = key_record((0, 0), b"");
    assert!(screen_at(&huge, 0, 0).is_some(), "a size of nothing is a screen of the least size and not a fault");
    let mut vast = key_record((u16::MAX, u16::MAX), b"");
    vast.extend_from_slice(&[SIZE, 0, 0xff, 0xff, 0x7f, 0xff, 0xff, 0x7f]);
    assert!(screen_at(&vast, 0, u64::MAX).is_some(), "and a size of billions is held to what a pane is given");
    let folder = kit::folder("pane-tape-hostile");
    std::fs::write(folder.join("0000000000.tape"), b"not a tape").unwrap();
    let hit = Hit { source: Source::File { path: folder.join("0000000000.tape") }, at_ms: 0 };
    assert_eq!(hit.screen(), None);
    let hit = Hit { source: Source::File { path: folder.join("gone.tape") }, at_ms: 0 };
    assert_eq!(hit.screen(), None);
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn how_long_ago_is_written_in_seconds_minutes_and_hours() {
    for (text, seconds) in [
        ("45s", 45),
        ("10m", 600),
        ("2h", 7_200),
        ("1h30m", 5_400),
        ("1h 30m 5s", 5_405),
        ("90s", 90),
        (" 10 m ", 600),
        ("10min", 600),
        ("10 Minutes", 600),
        ("1H", 3_600),
        ("2hrs", 7_200),
        ("30sec", 30),
        ("1m1m", 120),
        ("2000000h", u64::from(u32::MAX)),
    ] {
        assert_eq!(parse_ago(text), Ok(seconds), "{text:?}");
    }
    for text in ["", " ", "10", "m", "0s", "0m0s", "-5m", "1.5h", "10x", "10m ago", "h1", "10m,", "\u{661}\u{660}m", "99999999999999999999h", "18446744073709551615h", "10m\u{e9}"] {
        assert!(parse_ago(text).is_err(), "{text:?}");
    }
    assert!(parse_ago("10").unwrap_err().contains("10m"), "the way to write it is in the message");
}

/// A program that prints `hour` pieces a tenth of a second apart, with the limits a pane really has: what the tape cost on the reading thread
/// and on the saving thread, what it holds, and how long a screen takes to be built again from each time.
fn measure(name: &str, cols: usize, rows: usize, hour: usize, make: &mut dyn FnMut(usize) -> Vec<u8>) {
    use std::time::{Duration, Instant};
    let folder = kit::folder(&format!("pane-tape-measure-{name}"));
    let mut pane = Pane::new(Limits::DEFAULT, cols, rows, folder.clone(), 100 * MINUTE);
    let (mut printed, mut reading, mut slowest, mut saving) = (0_u64, Duration::ZERO, Duration::ZERO, Duration::ZERO);
    for n in 0..hour {
        let bytes = make(n);
        printed += bytes.len() as u64;
        pane.clock += 100;
        let first = Instant::now();
        let Pane { live, tape, clock } = &mut pane;
        tape.heard(*clock, &bytes, || live.keyframe());
        let took = first.elapsed();
        reading += took;
        slowest = slowest.max(took);
        pane.live.feed(&bytes);
        if n % 10 == 9 {
            let first = Instant::now();
            pane.pass();
            saving += first.elapsed();
        }
    }
    let goes_back = pane.tape.kept.front().map_or(0, |one| pane.clock - one.start_ms);
    eprintln!(
        "TAPE {name}: {} MiB printed in {hour} pieces; the reading thread spent {reading:?} on the tape ({slowest:?} the most for one piece), the saving thread {saving:?}; \
         {} MiB held of 64 in {} files, going back {} minutes",
        printed / MIB,
        pane.tape.held() / MIB,
        files_in(&folder),
        goes_back / MINUTE
    );
    for ago in [0, MINUTE, 10 * MINUTE, 30 * MINUTE, 55 * MINUTE, 59 * MINUTE, 60 * MINUTE] {
        let first = Instant::now();
        let found = pane.tape.find(pane.clock, ago);
        let found_in = first.elapsed();
        match found {
            Ok(hit) => {
                let second = Instant::now();
                let text = hit.screen();
                eprintln!("TAPE   {name}, {} minutes ago: found in {found_in:?}, built again in {:?} ({} bytes of text)", ago / MINUTE, second.elapsed(), text.map_or(0, |text| text.len()));
            }
            Err(missing) => eprintln!("TAPE   {name}, {} minutes ago: {missing:?}", ago / MINUTE),
        }
    }
    let _ = std::fs::remove_dir_all(folder);
}

/// What an hour of two programs costs and how fast it is read back: a log that scrolls, and a program that paints its whole screen ten times a
/// second (a full screen of words in colours, the worst a tape is given). Printed by the one test that asks for it
/// (`CURSIO_TAPE_MEASURE=1 cargo test ... an_hour_of_two_programs -- --nocapture`), so that the cost is read in numbers and not guessed. It is no `#[ignore]`:
/// the Windows lint counts the ignored tests and never lets that count grow, and a test that does nothing without its variable costs a gate nothing.
#[test]
fn an_hour_of_two_programs_is_measured_when_it_is_asked_for() {
    if std::env::var_os("CURSIO_TAPE_MEASURE").is_none() {
        return;
    }
    let words = ["alpha", "build", "cargo", "diff", "error", "file", "green", "hunk", "index", "join", "kind", "line", "merge", "node", "open", "patch"];
    let mut rng = Rng(0x1234_5678_9abc_def1);
    measure("log", 120, 40, 36_000, &mut |n| {
        let mut line = format!("\x1b[3{}m{n:>6}\x1b[0m", n % 8);
        while line.len() < 100 {
            line.push(' ');
            line.push_str(words[rng.below(words.len())]);
        }
        line.push_str("\r\n");
        line.into_bytes()
    });
    let mut rng = Rng(0x9e37_79b9_7f4a_7c15);
    measure("repaint", 120, 40, 36_000, &mut |_| {
        let mut frame = String::from("\x1b[?2026h");
        for row in 1..=40 {
            frame.push_str(&format!("\x1b[{row};1H\x1b[3{}m", rng.below(8)));
            let mut width = 0;
            while width < 118 {
                let word = words[rng.below(words.len())];
                if rng.below(6) == 0 {
                    frame.push_str(&format!("\x1b[38;5;{}m", rng.below(256)));
                }
                frame.push_str(word);
                frame.push(' ');
                width += word.len() + 1;
            }
            frame.push_str("\x1b[0m\x1b[K");
        }
        frame.push_str("\x1b[?2026l");
        frame.into_bytes()
    });
}
