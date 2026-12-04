//! MEASUREMENT (t2 of `build178_win_shell_panes`): what the pseudo-console of this Windows hands on, to the terminal that reads it, of the three
//! sequences that the marks of a prompt, the folder of a shell and the links of a program are made of: `OSC 133 ; A` (a prompt begins), `OSC 9 ; 9 ;
//! folder` (ConEmu's and Windows Terminal's way of saying where a shell is) and `OSC 8` (a link). A program on a Windows console writes them to its
//! screen and the console host, which owns that screen, decides what goes down the pipe that Cursio reads: a host that does not know a sequence may
//! drop it. The program is Windows PowerShell, which every Windows has, run with no profile; the bytes are read raw, as `server::read_pane` reads
//! them, so that what is told here is what `osc::advance` is given. The table that the first test prints (`--nocapture`) is what the report of the
//! build quotes. What it asserts is the answer on the Windows that runs it, so that a Windows that stops passing them fails here, with the words that
//! say what then stands in the place of the marks (the process tree: `procinfo`). The second test is what the answer is for: the bytes go into a grid
//! as a pane makes it, and the mark of the prompt in it says the folder.

use super::screen::Screen;
use super::win::spawn;
use super::win_tests::{environment, read_to_the_end, MAKING_A_CONSOLE};
use crate::marks;
use crate::osc::{self, Heard};
use std::sync::PoisonError;

/// What the program writes: three marks between four words, each word to tell where the marks stand in what comes back.
const PROBE: &str = "$e=[string][char]27;$b=[string][char]7;[Console]::Out.Write($e+']133;A'+$b+'MARK1'+$e+']9;9;C:\\x'+$b+'MARK2'+$e+']8;;https://example.com'+$b+'link text'+$e+']8;;'+$b+'MARK3')";

fn powershell_exe() -> String {
    let root = std::env::var_os("SystemRoot").or_else(|| std::env::var_os("windir")).unwrap_or_else(|| "C:\\Windows".into());
    std::path::Path::new(&root).join(r"System32\WindowsPowerShell\v1.0\powershell.exe").to_string_lossy().into_owned()
}

/// Runs a script in Windows PowerShell on a console, with no profile, and gives the bytes the console gave until the screen ended.
fn run_powershell(script: &str) -> Vec<u8> {
    let arguments: Vec<String> = ["-NoProfile", "-NonInteractive", "-Command", script].iter().map(|word| word.to_string()).collect();
    // The console is made while no copy of this program is being started (`MAKING_A_CONSOLE`): a copy would hold the end of its pipes, and the screen would not end.
    let made = {
        let _making = MAKING_A_CONSOLE.lock().unwrap_or_else(PoisonError::into_inner);
        spawn(&powershell_exe(), &arguments, None, &environment(), 120, 30)
    };
    let (mut process, handle) = made.expect("a console and a program on it");
    let raw = read_to_the_end(&handle).expect("the screen of a program that has ended does end");
    assert_eq!(process.wait().unwrap().code(), Some(0), "{}", shown(&raw));
    raw
}

/// The bytes with the two that cannot be seen written out.
pub(super) fn shown(raw: &[u8]) -> String {
    String::from_utf8_lossy(raw).replace('\u{1b}', "<ESC>").replace('\u{7}', "<BEL>")
}

/// How an operating system command ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum End {
    Bell,
    St,
}

/// Every operating system command in `raw`: the offset it began at, the text between `ESC ]` and its end, and how it ended.
pub(super) fn commands(raw: &[u8]) -> Vec<(usize, String, End)> {
    let mut found = Vec::new();
    let mut at = 0;
    while let Some(start) = raw[at..].windows(2).position(|pair| pair == b"\x1b]").map(|offset| at + offset) {
        let body = start + 2;
        let Some(stop) = raw[body..].iter().position(|&byte| byte == 0x07 || byte == 0x1b).map(|offset| body + offset) else { break };
        let (end, next) = if raw[stop] == 0x07 { (End::Bell, stop + 1) } else { (End::St, stop + 2) };
        found.push((start, String::from_utf8_lossy(&raw[body..stop]).into_owned(), end));
        at = next.min(raw.len());
    }
    found
}

/// What the console handed on, in the words of the table of the report.
#[derive(Debug, PartialEq, Eq)]
struct Measured {
    /// `OSC 133 ; A` came, and ended this way.
    prompt_mark: Option<End>,
    /// `OSC 9 ; 9 ; C:\x` came whole, and ended this way.
    folder: Option<End>,
    /// The link began (`OSC 8 ; params ; https://example.com`), with these parameters (the console adds an `id=`), and ended this way.
    link: Option<(String, End)>,
    /// The link was closed (`OSC 8 ; ;`), and ended this way.
    link_closed: Option<End>,
    /// The four words, in the order they were written.
    words_in_order: bool,
    /// Whether `OSC 133 ; A`, which was written before the first word, came before it.
    mark_before_its_word: bool,
}

fn measure(raw: &[u8]) -> Measured {
    let found = commands(raw);
    let text = String::from_utf8_lossy(raw);
    let place = |word: &str| text.find(word);
    let prompt = found.iter().find(|(_, body, _)| body == "133;A");
    let folder = found.iter().find(|(_, body, _)| body == r"9;9;C:\x");
    let link = found.iter().find_map(|(_, body, end)| {
        let (params, uri) = body.strip_prefix("8;")?.split_once(';')?;
        (uri == "https://example.com").then(|| (params.to_string(), *end))
    });
    Measured {
        prompt_mark: prompt.map(|(_, _, end)| *end),
        folder: folder.map(|(_, _, end)| *end),
        link,
        link_closed: found.iter().find(|(_, body, _)| body == "8;;").map(|(_, _, end)| *end),
        words_in_order: matches!(
            (place("MARK1"), place("MARK2"), place("link text"), place("MARK3")),
            (Some(a), Some(b), Some(c), Some(d)) if a < b && b < c && c < d
        ),
        mark_before_its_word: matches!((prompt.map(|(at, ..)| *at), place("MARK1")), (Some(mark), Some(word)) if mark < word),
    }
}

fn ended(end: Option<End>) -> &'static str {
    match end {
        Some(End::Bell) => "BEL, as written",
        Some(End::St) => "ST (ESC \\)",
        None => "",
    }
}

/// The table of the report: a row for each sequence, what was written and what came.
fn table(measured: &Measured) -> String {
    let came = |passed: bool, words: &str, end: Option<End>| {
        if passed { format!("{words}   [{}]", ended(end)) } else { "NOT PASSED".to_string() }
    };
    let link = match &measured.link {
        Some((params, end)) => format!("OSC 8 ; {params} ; https://example.com   [{}]", ended(Some(*end))),
        None => "NOT PASSED".to_string(),
    };
    let rows = [
        ("OSC 133 ; A BEL", came(measured.prompt_mark.is_some(), "OSC 133 ; A", measured.prompt_mark)),
        ("OSC 9 ; 9 ; C:\\x BEL", came(measured.folder.is_some(), "OSC 9 ; 9 ; C:\\x", measured.folder)),
        ("OSC 8 ; ; https://example.com BEL", link),
        ("OSC 8 ; ; BEL (the link ends)", came(measured.link_closed.is_some(), "OSC 8 ; ;", measured.link_closed)),
    ];
    let width = rows.iter().map(|row| row.0.len()).max().unwrap_or(0);
    let mut text = format!("{:<width$} | what came\n", "what the program wrote");
    for (wrote, came) in rows {
        text.push_str(&format!("{wrote:<width$} | {came}\n"));
    }
    text.push_str(&format!(
        "{:<width$} | the words came in the order written: {}; OSC 133 ; A came {} the word written after it\n",
        "order",
        measured.words_in_order,
        if measured.mark_before_its_word { "BEFORE" } else { "after" }
    ));
    text
}

#[test]
fn the_console_of_this_windows_passes_osc_133_osc_9_9_and_osc_8_to_the_terminal_and_the_table_of_it_is_told() {
    let raw = run_powershell(PROBE);
    let measured = measure(&raw);
    println!("{}", table(&measured));
    let said = "this Windows' console does not pass it to the terminal, so no mark of a prompt can come from a shell here: what a pane runs is read from the process tree (procinfo)";
    assert!(measured.prompt_mark.is_some(), "OSC 133 ; A: {said}\n{}", shown(&raw));
    assert!(measured.folder.is_some(), "OSC 9 ; 9: {said}\n{}", shown(&raw));
    assert!(measured.link.is_some() && measured.link_closed.is_some(), "OSC 8: {said}\n{}", shown(&raw));
    // What is passed is passed whole, and a mark ends the way it was written; the words of the program are not lost or turned round.
    assert_eq!(measured.prompt_mark, Some(End::Bell), "{}", shown(&raw));
    assert_eq!(measured.folder, Some(End::Bell), "{}", shown(&raw));
    assert!(measured.words_in_order, "{}", shown(&raw));
    // And the link is in the grid on the words that it was written round, which is where a click on them finds it.
    let mut screen = Screen::new(120, 30, 100);
    screen.feed(&raw);
    let (line, column) = screen.find("link text").unwrap_or_else(|| panic!("the words of the link are on the screen: {}", shown(&raw)));
    let link = screen.cell(line, column).hyperlink().unwrap_or_else(|| panic!("the first word of the link is a link: {}", shown(&raw)));
    assert_eq!(link.uri(), "https://example.com");
    assert!(screen.cell(line, column + "link text".len() - 1).hyperlink().is_some(), "the last letter of it is too");
    assert!(screen.cell(line, column + "link text".len()).hyperlink().is_none(), "the letter after it is not");
}

/// What the program writes for the next test: the frame that a Thread is told by (`OSC 7700 ; key ; json`, see `chat`), once ended by BEL and once by ST, between
/// three words. The frames that a window answers a Thread with (`OSC 7701`) go the other way, into the console's input, and that console does not pass them: it throws
/// them away (measured on this Windows, see `frames`), so the server writes them as keys, and `console_keys_tests` is what shows that a program there gets them.
const CHAT_PROBE: &str = "$e=[string][char]27;$b=[string][char]7;[Console]::Out.Write('CHAT1'+$e+']7700;0123456789abcdef0123456789abcdef;{t:hello}'+$b+'CHAT2'+$e+']7700;{t:bare}'+$e+'\\'+'CHAT3')";

/// A console of this Windows hands the frames that a Thread is told by to the terminal whole, each ended the way it was written (measured on Windows 11 build 26200 with
/// `--nocapture`: both came before the words that were written round them, which the console paints afterwards), and the reader of a pane hears both of them as the
/// conversation of a Thread. So what a Thread tells goes through this console as it is, and what kept a Thread from coming up on Windows was not that: `cursio acp` held no
/// key there (`ttyio::Raw::on` did not say yes on a Windows console, so it was not interactive, and a program that is not interactive writes no frame, see `acp::cli::run`),
/// and the other half, the answer of the window, is what that console empties out of its input (`frames` carries it).
#[test]
fn the_console_of_this_windows_passes_the_frames_that_a_thread_is_told_by_whole_and_the_reader_of_a_pane_hears_them() {
    let raw = run_powershell(CHAT_PROBE);
    let came: Vec<(String, End)> = commands(&raw).into_iter().filter(|(_, body, _)| body.starts_with("7700;")).map(|(_, body, end)| (body, end)).collect();
    assert_eq!(
        came,
        [("7700;0123456789abcdef0123456789abcdef;{t:hello}".to_string(), End::Bell), ("7700;{t:bare}".to_string(), End::St)],
        "this Windows' console does not pass the frame of a Thread whole: {}",
        shown(&raw)
    );
    let heard = osc::Scanner::with_limit(osc::REPORT_LIMIT).hear(&raw);
    let chat: Vec<&Heard> = heard.iter().filter(|heard| matches!(heard, Heard::Chat(_))).collect();
    assert_eq!(
        chat,
        [&Heard::Chat("0123456789abcdef0123456789abcdef;{t:hello}".to_string()), &Heard::Chat("{t:bare}".to_string())],
        "the reader of a pane does not hear what the console passed: {}",
        shown(&raw)
    );
}

#[test]
fn a_prompt_that_powershell_writes_with_its_marks_and_its_folder_is_a_marked_row_of_the_grid_that_says_the_folder() {
    // `cmd` can say only an ST, which its `PROMPT` can write (it has no BEL to give), and PowerShell says either: what comes must be one thing.
    for (how, end) in [("BEL", "[string][char]7"), ("ST", "([string][char]27+'\\')")] {
        let script = format!(
            "$e=[string][char]27;$t={end};[Console]::Out.Write($e+']133;A;cursio'+$t+$e+']9;9;C:\\cp\\x y'+$t+'PS C:\\cp\\x y> '+$e+']133;B;cursio'+$t+'dir')"
        );
        let raw = run_powershell(&script);
        let mut screen = Screen::new(120, 30, 100);
        screen.feed(&raw);
        let found = marks::marks(&screen.term);
        assert_eq!(found.len(), 1, "{how}: {}", shown(&raw));
        assert_eq!(found[0].cwd.as_deref(), Some(r"C:\cp\x y"), "{how}: the folder is in the mark of the prompt: {}", shown(&raw));
        assert_eq!(screen.row(found[0].line.0), r"PS C:\cp\x y> dir", "{how}: the mark is on the row where the command is typed");
        assert_eq!(usize::from(found[0].column), r"PS C:\cp\x y> ".len(), "{how}: and says where the command begins");
        assert_eq!(screen.taps.cwd.as_deref(), Some(r"C:\cp\x y"), "{how}");
    }
}
