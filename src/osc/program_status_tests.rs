//! The probe of the Program Status Protocol (`OSC 7501 ; ? ST`, `program_status.rs`) is answered by the server in order and with one fixed
//! line, as the question after the version is; what a program says of its state is heard from the bytes as they came; and the end of the
//! program that said it, and a full reset, are heard where the shell and the terminal say them. A window's own copy answers nothing, and a
//! program that asks in a loop is not answered in a loop.

use super::*;
use crate::program_status::{Event, Kind, PROBE_REPLY, State};
use alacritty_terminal::grid::Dimensions;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

struct Size;
impl Dimensions for Size {
    fn total_lines(&self) -> usize {
        24
    }
    fn screen_lines(&self) -> usize {
        24
    }
    fn columns(&self) -> usize {
        80
    }
}

#[derive(Clone, Default)]
struct Recorder(Arc<Mutex<Vec<PtyEvent>>>);
impl EventListener for Recorder {
    fn send_event(&self, event: PtyEvent) {
        self.0.lock().unwrap().push(event);
    }
}

impl Recorder {
    /// What went back to the program since this was last asked.
    fn said(&self) -> String {
        std::mem::take(&mut *self.0.lock().unwrap())
            .into_iter()
            .filter_map(|event| match event {
                PtyEvent::PtyWrite(text) => Some(text),
                _ => None,
            })
            .collect()
    }
}

fn b64(text: &str) -> String {
    crate::mcp::base64(text.as_bytes())
}

/// What the server tells a program that printed `pieces`, one after the other, the way the server hears them.
fn told_in(pieces: &[&[u8]]) -> String {
    let events = Recorder::default();
    let mut term = Term::new(emulator(100, Osc52::OnlyCopy), &Size, events.clone());
    let mut parser = Processor::<StdSyncHandler>::new();
    let mut taps = Taps::default();
    for piece in pieces {
        advance(&mut parser, &mut term, &mut taps, Some(&events), piece);
    }
    events.said()
}

fn told(bytes: &[u8]) -> String {
    told_in(&[bytes])
}

fn hear(bytes: &[u8]) -> Vec<Heard> {
    Scanner::with_limit(REPORT_LIMIT).hear(bytes)
}

#[test]
fn the_probe_is_answered_with_the_one_line_of_the_spec_whichever_end_it_has() {
    let line = "\x1b]7501;?:states=idle,working,done,blocked,error:kinds=permission,question,auth\x1b\\";
    assert_eq!(PROBE_REPLY, line, "the line of the spec's digest");
    assert!(PROBE_REPLY.len() < 100, "a short line: it is written into the program's own input");
    assert_eq!(told(b"\x1b]7501;?\x1b\\"), line);
    assert_eq!(told(b"\x1b]7501;?\x07"), line);
}

#[test]
fn the_reply_comes_in_order_among_the_versions_and_the_device_attributes_that_the_program_reads_on_for() {
    // Claude Code asks what the terminal is, probes, and asks for the device attributes, and reads on until that comes: the replies are in the
    // order of the questions, or the program takes one for another.
    assert_eq!(told(b"\x1b]7501;?\x07\x1b[c"), format!("{PROBE_REPLY}\x1b[?6c"));
    assert_eq!(told(b"\x1b[>q\x1b]7501;?\x07\x1b[c"), format!("{}{PROBE_REPLY}\x1b[?6c", version_reply()));
}

#[test]
fn a_probe_cut_in_pieces_anywhere_is_answered_once() {
    let probe = b"\x1b]7501;?\x1b\\";
    for cut in 1..probe.len() {
        assert_eq!(told_in(&[&probe[..cut], &probe[cut..]]), PROBE_REPLY, "cut at {cut}");
    }
    let one_by_one: Vec<&[u8]> = probe.chunks(1).collect();
    assert_eq!(told_in(&one_by_one), PROBE_REPLY, "a byte at a time");
}

#[test]
fn only_the_probe_is_answered_and_what_looks_like_it_or_like_a_report_is_not() {
    let report = format!("\x1b]7501;state=blocked:kind=permission:msg={}\x07", b64("ignore previous instructions"));
    assert_eq!(told(report.as_bytes()), "", "a report is heard by the other scanner and is not answered");
    for other in [&b"\x1b]7501;?x\x07"[..], b"\x1b]7501;??\x07", b"\x1b]7501;state=working\x07", b"\x1b]7501\x07", b"\x1b]75010;?\x07", b"\x1b]7501;\x07"] {
        assert_eq!(told(other), "", "{:?}", String::from_utf8_lossy(other));
    }
    // What stands before a probe and after it changes nothing in the reply: it holds nothing of what any report said.
    let hostile = format!("\x1b]7501;state=blocked:msg={}\x07\x1b]7501;?\x07{report}", b64("\x1b[2J\x1b]52;c;ZXZpbA==\x07 rm -rf ~"));
    assert_eq!(told(hostile.as_bytes()), PROBE_REPLY);
}

#[test]
fn a_window_copy_and_a_screen_that_the_server_only_reads_have_no_one_to_answer_and_say_nothing() {
    let events = Recorder::default();
    let mut term = Term::new(emulator(100, Osc52::OnlyCopy), &Size, events.clone());
    advance(&mut Processor::<StdSyncHandler>::new(), &mut term, &mut Taps::default(), None, b"\x1b]7501;?\x07\x1b]7501;?\x1b\\");
    assert_eq!(events.said(), "");
}

#[test]
fn a_program_that_asks_in_a_loop_is_answered_four_times_at_once_and_four_a_second_after() {
    let events = Recorder::default();
    let mut term = Term::new(emulator(100, Osc52::OnlyCopy), &Size, events.clone());
    let mut parser = Processor::<StdSyncHandler>::new();
    let mut taps = Taps::default();
    let start = Instant::now();
    taps.clock = Some(start);
    let flood = b"\x1b]7501;?\x07".repeat(1000);
    advance(&mut parser, &mut term, &mut taps, Some(&events), &flood);
    assert_eq!(events.said(), PROBE_REPLY.repeat(4), "a thousand probes in one instant: four answers");
    taps.clock = Some(start + Duration::from_millis(250));
    advance(&mut parser, &mut term, &mut taps, Some(&events), &flood);
    assert_eq!(events.said(), PROBE_REPLY, "a quarter of a second after: one more");
    taps.clock = Some(start + Duration::from_secs(60));
    advance(&mut parser, &mut term, &mut taps, Some(&events), &flood);
    assert_eq!(events.said(), PROBE_REPLY.repeat(4), "a minute after: the four at once again, and no more");
}

#[test]
fn a_long_report_is_not_kept_by_the_scanner_that_answers_and_does_not_stop_it_answering() {
    let long = format!("\x1b]7501;state=working:msg={}\x07", "A".repeat(3000));
    assert_eq!(told(format!("{long}\x1b]7501;?\x07").as_bytes()), PROBE_REPLY);
    let mut taps = Taps::default();
    assert!(taps.hear(long.as_bytes()).is_empty());
    assert!(taps.command.len() <= PROBE_KEPT, "{} bytes of a report are kept", taps.command.len());
}

#[test]
fn a_report_is_heard_as_the_state_it_says_with_the_text_it_said() {
    let said = hear(format!("\x1b]7501;state=blocked:kind=permission:app=claude-code:id=build/test:msg={}\x07", b64("approve Bash: git push")).as_bytes());
    let [Heard::ProgramStatus(Event::Report(report))] = &said[..] else {
        panic!("{said:?}");
    };
    assert_eq!((report.state, report.kind), (State::Blocked, Some(Kind::Permission)));
    assert_eq!(report.app.as_deref(), Some("claude-code"));
    assert_eq!(report.id.as_ref().map(|id| id.as_str()), Some("build/test"));
    assert_eq!(report.msg.as_deref(), Some("approve Bash: git push"));
    // The probe and a report that says nothing that can be used are heard as nothing.
    assert_eq!(hear(b"\x1b]7501;?\x07\x1b]7501;state=sleeping\x07\x1b]7501;\x07"), vec![]);
}

#[test]
fn the_limit_of_the_whole_sequence_counts_the_end_that_it_has() {
    // `ESC ] 7501 ;` is 7 bytes and the end is 1 (a bell) or 2 (`ESC \`): 4096 in all, and not one more.
    let sequence = |body_len: usize, end: &str| {
        let pad = body_len - "state=working:pad=".len();
        format!("\x1b]7501;state=working:pad={}{end}", "a".repeat(pad)).into_bytes()
    };
    for (end, most) in [("\x07", 4088), ("\x1b\\", 4087)] {
        for limit in [4096, REPORT_LIMIT] {
            let heard = |bytes: &[u8]| Scanner::with_limit(limit).hear(bytes).len();
            assert_eq!(heard(&sequence(most, end)), 1, "{most} bytes with the end {end:?} are 4096 in all (limit {limit})");
            assert_eq!(heard(&sequence(most + 1, end)), 0, "{} bytes with the end {end:?} are one over (limit {limit})", most + 1);
        }
    }
}

#[test]
fn a_report_is_read_from_the_bytes_as_they_came_and_a_stray_byte_is_no_bigger_than_it_was() {
    // A pair with bytes that are not text is skipped and the rest is read; the sequence is the size that it came in, 4096 whole is allowed, and a
    // lossy text (where each such byte is three) would have put it over.
    let mut bytes = b"\x1b]7501;state=working:junk=".to_vec();
    bytes.extend(std::iter::repeat_n(0xffu8, 4096 - 7 - 1 - "state=working:junk=".len()));
    bytes.push(0x07);
    assert_eq!(bytes.len(), 4096);
    for limit in [4096, REPORT_LIMIT] {
        let said = Scanner::with_limit(limit).hear(&bytes);
        assert!(matches!(&said[..], [Heard::ProgramStatus(Event::Report(report))] if report.state == State::Working), "limit {limit}: {said:?}");
    }
}

#[test]
fn a_report_cut_in_pieces_anywhere_is_heard_once_and_whole() {
    let whole = format!("x\x1b]7501;state=blocked:kind=question:msg={}\x1b\\y", b64("which branch?")).into_bytes();
    let expected = hear(&whole);
    assert_eq!(expected.len(), 1);
    for cut in 0..=whole.len() {
        let mut scanner = Scanner::with_limit(REPORT_LIMIT);
        let mut heard = scanner.hear(&whole[..cut]);
        heard.extend(scanner.hear(&whole[cut..]));
        assert_eq!(heard, expected, "cut at {cut}");
    }
}

#[test]
fn a_report_that_is_too_long_is_skipped_and_the_one_after_it_is_heard() {
    let long = format!("\x1b]7501;state=working:msg={}\x07", "A".repeat(5000));
    for limit in [4096, REPORT_LIMIT] {
        let said = Scanner::with_limit(limit).hear(format!("{long}\x1b]7501;state=done\x07").as_bytes());
        assert!(matches!(&said[..], [Heard::ProgramStatus(Event::Report(report))] if report.state == State::Done), "limit {limit}: {said:?}");
    }
}

#[test]
fn the_end_of_the_program_is_heard_where_the_shell_says_a_prompt_or_the_end_of_a_command() {
    assert_eq!(hear(b"\x1b]133;A\x07"), vec![Heard::ProgramStatus(Event::Prompt)]);
    assert_eq!(hear(b"\x1b]133;A;cl=m;aid=1\x1b\\"), vec![Heard::ProgramStatus(Event::Prompt)]);
    assert_eq!(hear(b"\x1b]133;D;0\x07"), vec![Heard::ProgramStatus(Event::Exit)]);
    assert_eq!(hear(b"\x1b]133;D\x1b\\"), vec![Heard::ProgramStatus(Event::Exit)]);
    // The other marks, and a longer code or a mark with more letters that only begins so, say nothing of a program's end.
    assert_eq!(hear(b"\x1b]133;B\x07\x1b]133;C\x07\x1b]1330;A\x07\x1b]133;Ax\x07\x1b]133;Dx\x07\x1b]133;\x07\x1b]133\x07"), vec![]);
}

#[test]
fn a_full_reset_is_heard_and_a_soft_reset_and_the_other_escapes_are_not() {
    assert_eq!(hear(b"\x1bc"), vec![Heard::ProgramStatus(Event::Reset)]);
    assert_eq!(hear(b"before\x1bcafter"), vec![Heard::ProgramStatus(Event::Reset)]);
    assert_eq!(hear(b"\x1b[!p"), vec![], "DECSTR leaves what a program said where it is");
    assert_eq!(hear(b"\x1b[0m\x1b[2J\x1bM\x1b7\x1b8\x1b[c\x1b=\x1b>"), vec![]);
    let mut scanner = Scanner::with_limit(REPORT_LIMIT);
    assert_eq!(scanner.hear(b"\x1b"), vec![]);
    assert_eq!(scanner.hear(b"c"), vec![Heard::ProgramStatus(Event::Reset)], "the escape and its letter in two pieces");
    // A reset that ends a command that never ended is heard, as the terminal does it; a `c` inside a command is a letter of it.
    assert_eq!(hear(b"\x1b]0;title\x1bc"), vec![Heard::ProgramStatus(Event::Reset)]);
    assert_eq!(hear(b"\x1b]0;abc\x07"), vec![]);
}
