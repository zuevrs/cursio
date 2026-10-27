//! Tests only (fix102 s5): what a program's OUTPUT can make the terminal do. The program is the hostile party: it only prints to its
//! pane (a `cat` of a file of a cloned repository, a page fetched with `curl`, an agent that read a web page). Four questions are
//! asked of what it prints: does the terminal type something back that the program wrote (an answerback, which a shell would read as
//! keys), does a notification carry the text unchanged into the rail and the system, may a link it prints start anything, and what does
//! it take for the bytes to be too many.

use crate::osc::{Heard, Notice, Scanner, emulator};
use alacritty_terminal::event::{Event as PtyEvent, EventListener, WindowSize};
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::term::{Osc52, Term};
use alacritty_terminal::vte::ansi::{Processor, Rgb, StdSyncHandler};
use std::sync::{Arc, Mutex};

/// A word that nothing in a reply of the terminal may hold: the programs below put it in each place that a reply could be made from.
const MARK: &str = "MARKER-7d41";
/// The same, in base64 and in hex (what OSC 52 and XTGETTCAP carry).
const MARK_BASE64: &str = "TUFSS0VSLTdkNDE=";
const MARK_HEX: &str = "4d41524b45522d37643431";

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

/// What the emulator, set as the server sets it (a read of the clipboard is let through to be answered), types back to the program
/// for these bytes: its replies, the colour and the size it was asked for, and the clipboard it was asked for, which is empty.
fn typed_back(bytes: &[u8]) -> String {
    let events = Recorder::default();
    let mut term = Term::new(emulator(100, Osc52::CopyPaste), &Size, events.clone());
    Processor::<StdSyncHandler>::new().advance(&mut term, bytes);
    let said = std::mem::take(&mut *events.0.lock().unwrap());
    said.iter()
        .filter_map(|event| match event {
            PtyEvent::PtyWrite(text) => Some(text.clone()),
            PtyEvent::ClipboardLoad(_, format) => Some(format("")),
            PtyEvent::ColorRequest(_, format) => Some(format(Rgb { r: 1, g: 2, b: 3 })),
            PtyEvent::TextAreaSizeRequest(format) => {
                Some(format(WindowSize { num_lines: 24, num_cols: 80, cell_width: 8, cell_height: 16 }))
            }
            _ => None,
        })
        .collect()
}

/// A reply is made of Escape, the bell that an answer to a question ended with a bell has, and printable ASCII: nothing that would end a
/// line for a shell or cut it.
fn is_a_reply_and_no_more(back: &str) -> bool {
    back.chars().all(|ch| matches!(ch, '\x1b' | '\x07') || (' '..='~').contains(&ch))
}

/// What a program can print to make the terminal answer, each with the words that the program chose in the place where an answer could be
/// built from them: the title that a title report would hand back, the text of a DECRQSS, a capability name, a clipboard, a colour.
fn questions() -> Vec<(&'static str, String)> {
    vec![
        ("a title and the xterm questions for it", format!("\x1b]2;{MARK}; rm -rf ~\x07\x1b[21t\x1b[20t\x1b[22;0t\x1b[23;0t")),
        ("a title with a line break and the question", format!("\x1b]2;{MARK}\n--\r\x07\x1b[21t")),
        ("an icon label and its question", format!("\x1b]1;{MARK}\x07\x1b[20t")),
        ("ENQ after a title", format!("\x1b]2;{MARK}\x07\x05")),
        ("DECRQSS", format!("\x1bP$q{MARK}\x1b\\\x1bP$qm\x1b\\\x1bP$q\"p\x1b\\\x1bP$q r\x1b\\\x1bP$qr\x1b\\")),
        ("XTGETTCAP", format!("\x1bP+q{MARK_HEX}\x1b\\\x1bP+q544e\x1b\\")),
        ("the clipboard, written and then asked for", format!("\x1b]52;c;{MARK_BASE64}\x07\x1b]52;c;?\x07\x1b]52;p;?\x07")),
        (
            "colours, asked for and set to a word",
            format!("\x1b]4;1;?\x07\x1b]10;?\x07\x1b]11;{MARK}\x07\x1b]11;?\x07\x1b]12;?\x07\x1b]104;{MARK}\x07"),
        ),
        (
            "device and status reports",
            "\x1b[c\x1b[>c\x1b[=c\x1b[5n\x1b[6n\x1b[?6n\x1b[?996n\x1b[?2026$p\x1b[14t\x1b[16t\x1b[18t\x1b[19t\x1b[>q".to_string(),
        ),
        ("a graphics query of kitty", format!("\x1b_Gi=31,a=q;{MARK}\x1b\\")),
        (
            "the private codes of iTerm2",
            format!("\x1b]1337;ReportCellSize\x07\x1b]1337;File=name={MARK_BASE64};inline=1:{MARK_BASE64}\x07\x1b]1337;SetUserVar={MARK}={MARK_BASE64}\x07"),
        ),
        ("a hyperlink and a prompt mark that carry the word", format!("\x1b]8;;{MARK}\x07x\x1b]8;;\x07\x1b]133;A;{MARK}\x07\x1b]133;D;{MARK}\x07")),
        ("the word as printed text, with a cursor report", format!("{MARK}\x1b[6n{MARK}")),
        ("the kitty keyboard questions", "\x1b[?u\x1b[>1u\x1b[?u\x1b[=1;1u\x1b[?u\x1b[<u".to_string()),
    ]
}

#[test]
fn nothing_a_program_prints_comes_back_to_it_as_what_the_terminal_types() {
    for (what, text) in questions() {
        let back = typed_back(text.as_bytes());
        assert!(!back.contains(MARK), "{what}: the program's own word comes back as an answer: {back:?}");
        assert!(is_a_reply_and_no_more(&back), "{what}: an answer holds what a shell reads as a key: {back:?}");
    }
    // The clipboard is asked for, and what comes back is an empty one whatever was written in it (the program that asks is not left waiting).
    let clipboard = typed_back(format!("\x1b]52;c;{MARK_BASE64}\x07\x1b]52;c;?\x07").as_bytes());
    assert!(clipboard.starts_with("\x1b]52;"), "{clipboard:?}");
    assert!(!clipboard.contains("TUFS"), "{clipboard:?}");
    // The questions about a title are not answered at all (a terminal that answers them types the title of the program's choosing).
    assert_eq!(typed_back(format!("\x1b]2;{MARK}\x07\x1b[21t\x1b[20t\x05").as_bytes()), "");
}

#[test]
fn the_questions_cut_in_pieces_and_changed_one_byte_at_a_time_are_still_not_answered_with_the_programs_words() {
    use crate::testkit::mutate;
    let corpus: Vec<Vec<u8>> = questions().into_iter().map(|(_, text)| text.into_bytes()).collect();
    let given = mutate::run("what the terminal types back", &corpus, 6_000, 0x5_d007, |bytes| {
        let back = typed_back(bytes);
        assert!(is_a_reply_and_no_more(&back), "{:?} was answered with {back:?}", String::from_utf8_lossy(bytes));
        assert!(!back.contains(MARK), "{:?} was answered with {back:?}", String::from_utf8_lossy(bytes));
    });
    assert!(given >= 6_000, "{given}");
}

/// The nine characters that turn a line round (U+202A to U+202E and U+2066 to U+2069).
const TURNING: [char; 9] =
    ['\u{202a}', '\u{202b}', '\u{202c}', '\u{202d}', '\u{202e}', '\u{2066}', '\u{2067}', '\u{2068}', '\u{2069}'];

fn notices(bytes: &[u8]) -> Vec<Notice> {
    Scanner::default().feed(bytes)
}

fn holds_a_turning_character(notice: &Notice) -> bool {
    let text = format!("{}{}", notice.title.clone().unwrap_or_default(), notice.body);
    text.chars().any(|ch| TURNING.contains(&ch))
}

#[test]
fn a_notification_does_not_carry_a_character_that_turns_its_text_round_into_the_rail_or_the_system() {
    for turn in TURNING {
        // The three ways to say it: iTerm2's, rxvt's with a title and a body, and kitty's.
        let said = [
            format!("\x1b]9;open invoice{turn}fdp.exe\x07"),
            format!("\x1b]777;notify;Build{turn}fdp.exe;done{turn}gpj.exe\x07"),
            format!("\x1b]99;;paid{turn}fdp.exe\x1b\\"),
        ];
        for text in said {
            let heard = notices(text.as_bytes());
            assert!(!heard.is_empty(), "{text:?} was not heard as a notification");
            for notice in heard {
                assert!(!holds_a_turning_character(&notice), "{text:?} kept {turn:?}: {notice:?}");
            }
        }
    }
}

#[test]
fn a_notification_is_one_short_line_of_printable_text_whatever_it_was_sent_as() {
    let long = "a".repeat(3_000);
    let heard = notices(format!("\x1b]9;{long}\x07").as_bytes());
    assert_eq!(heard.len(), 1);
    assert!(heard[0].body.chars().count() <= 240, "{}", heard[0].body.chars().count());
    // Controls (C0, DEL and the C1 ones) become blanks, and the blanks are one.
    let heard = notices("\x1b]9;a\x01\x02b\u{85}c\u{9b}d\x7fe\t\tf\x07".as_bytes());
    assert_eq!(heard.len(), 1);
    assert_eq!(heard[0].body, "a b c d e f");
    // A command of 100 KB is not a notification, and the next one is heard.
    let huge = "b".repeat(100 * 1024);
    let mut scanner = Scanner::default();
    assert!(scanner.feed(format!("\x1b]9;{huge}\x07").as_bytes()).is_empty());
    assert_eq!(scanner.feed(b"\x1b]9;after\x07").len(), 1);
    // Nor is one that never ends: what it was is dropped once it is past the limit, and the scanner is not left holding it.
    let mut scanner = Scanner::default();
    assert!(scanner.feed(b"\x1b]9;").is_empty());
    for _ in 0..64 {
        assert!(scanner.feed(&vec![b'c'; 64 * 1024]).is_empty());
    }
    assert!(scanner.feed(b"\x07").is_empty());
    assert_eq!(scanner.feed(b"\x1b]9;after\x07").len(), 1);
}

#[test]
fn a_report_of_an_agent_over_the_limit_is_not_looked_at_and_the_next_one_is() {
    let mut scanner = Scanner::with_limit(crate::osc::REPORT_LIMIT);
    let big = "x".repeat(crate::osc::REPORT_LIMIT + 10);
    let report = |body: &str| format!("\x1b]777;notify;warp://cli-agent;{{\"event\":\"stop\",\"summary\":\"{body}\"}}\x07");
    let reports = |heard: Vec<Heard>| heard.into_iter().filter(|heard| matches!(heard, Heard::Report(_))).count();
    assert_eq!(reports(scanner.hear(report(&big).as_bytes())), 0);
    assert_eq!(reports(scanner.hear(report("small").as_bytes())), 1);
}

#[test]
fn a_frame_of_a_chat_that_does_not_carry_its_pane_s_key_is_nothing() {
    let key = crate::chat::Token::make().expect("the system has random numbers");
    let json = r#"{"t":"settings","mode":"full"}"#;
    let right = format!("{};{json}", key.reveal());
    assert_eq!(crate::chat::open(&right, &key), Some(json));
    for wrong in [
        format!("{};{json}", "0".repeat(32)),
        format!("{};{json}", &key.reveal()[..31]),
        format!("{}0;{json}", key.reveal()),
        format!(";{json}"),
        json.to_string(),
        format!("{} ;{json}", key.reveal()),
    ] {
        assert_eq!(crate::chat::open(&wrong, &key), None, "{wrong:?}");
    }
}

#[test]
fn a_file_address_in_the_output_is_a_path_on_this_mac_with_no_control_character_in_it_or_nothing() {
    for address in [
        "file://evil.example.com/etc/passwd",
        "file://user@host/etc/passwd",
        "file:///etc/passwd%0a",
        "file:///etc/pass%00wd",
        "file:///etc/pass%1bwd",
        "file:///etc/passwd%zz",
        "file://",
        "file:/etc/passwd",
        "FILE:///",
    ] {
        let found = crate::osc::file_path(address.as_bytes());
        assert!(found.as_deref().is_none_or(|path| path.starts_with('/') && !path.chars().any(char::is_control)), "{address}: {found:?}");
    }
    assert_eq!(crate::osc::file_path(b"file:///tmp/a%20b").as_deref(), Some("/tmp/a b"));
    assert_eq!(crate::osc::file_path(b"file://evil.example.com/etc/passwd"), None);
    assert_eq!(crate::osc::file_path(b"file:///etc/passwd%0a"), None);
}

#[cfg(feature = "gui")]
mod links {
    #[test]
    fn only_four_kinds_of_address_are_opened_and_a_file_is_shown_in_finder_and_never_run() {
        for refused in [
            "file:///Applications/Calculator.app",
            "file:///usr/bin/true",
            "javascript:alert(1)",
            "data:text/html,<script>alert(1)</script>",
            "vscode://file/etc/passwd",
            "x-apple.systempreferences:com.apple.preference.security",
            "ssh://host",
            "telnet://host",
            "smb://host/share",
            "afp://host/share",
            "vnc://host",
            "tel:+10000000000",
            "sms:+10000000000",
            "facetime://+10000000000",
            "zoommtg://zoom.us/join",
            "cursio://x",
            "about:blank",
            "view-source:https://a.b",
            "jar:file:///x.jar!/",
            "https:/a.b",
            "https:",
            "http://",
            "mailto:",
            "ftp://",
            "\\\\host\\share",
            "",
        ] {
            assert!(!crate::links::allowed(refused), "{refused:?} would be opened");
        }
        for opened in ["https://a.b/c?d=e#f", "HTTP://A.B", "http://a.b", "ftp://a.b/x", "mailto:a@b.c", "  https://a.b"] {
            assert!(crate::links::allowed(opened), "{opened:?}");
        }
        // A file that is not on this Mac, or that holds a control character, is not even a thing to show.
        assert_eq!(crate::links::local_file("file://evil.example.com/etc/passwd"), None);
        assert_eq!(crate::links::local_file("file:///etc/passwd%0a"), None);
        assert_eq!(crate::links::local_file("file:///no/such/file/anywhere"), None);
    }
}
