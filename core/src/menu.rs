//! What a program asks of the user on its screen: a list to choose from, or a
//! yes or no. Coding agents ask for a permission this way, and the answer is
//! a few keys; reading the question off the screen lets it be answered from
//! somewhere else than the pane.

/// A key, or some text, that answers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Press {
    Up,
    Down,
    Left,
    Right,
    Enter,
    Escape,
    Text(String),
}

impl Press {
    /// What the program receives. With the application cursor mode on, the
    /// arrows are not what they are otherwise.
    pub fn bytes(&self, application_cursor: bool) -> Vec<u8> {
        match self {
            Press::Up if application_cursor => b"\x1bOA".to_vec(),
            Press::Down if application_cursor => b"\x1bOB".to_vec(),
            Press::Right if application_cursor => b"\x1bOC".to_vec(),
            Press::Left if application_cursor => b"\x1bOD".to_vec(),
            Press::Up => b"\x1b[A".to_vec(),
            Press::Down => b"\x1b[B".to_vec(),
            Press::Right => b"\x1b[C".to_vec(),
            Press::Left => b"\x1b[D".to_vec(),
            Press::Enter => b"\r".to_vec(),
            Press::Escape => b"\x1b".to_vec(),
            Press::Text(text) => text.as_bytes().to_vec(),
        }
    }
}

/// How the choices are made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A numbered list with a cursor, moved by the arrow keys.
    List,
    /// A question that wants a letter.
    YesNo,
    /// Buttons side by side, moved between by the left and right arrows.
    Row,
    /// Boxes to tick, as omp draws them for a question that may have many answers: the space bar ticks the one the
    /// cursor is on, and Enter says that is all. The last option is not a box: it is the one that says that.
    Boxes,
    /// A dialog that is accepted with Enter and given up with Escape: the first option is the one, and the second is the other.
    Confirm,
    /// A prompt for words of the user's own, which omp's Ask dialog opens when `Other (type your own)` is picked: there is
    /// nothing to choose from, only text to type, which the reply of the card says. The one option is the way back to the
    /// choices.
    Text,
    /// What a Thread asks, told by the Thread itself and not read off a screen: a question whose agent offered choices
    /// (`chat::Ask::offers`), each of which is the whole answer. The card draws them as a list, and a press says which one by its place and its
    /// words, which the Thread answers (`Shell::answer_thread_offer`): no key of a screen is typed for it, so `answer` has none.
    Offered,
    /// The same for a question that also takes words of the person's own: the field of the card is where they are written.
    OfferedOrWords,
}

/// What a terminal's text has around the button on a row that is painted as
/// no other thing on it is: the one that is picked (see `snapshot::text_marked`).
/// What is written on a row of buttons is no help in telling which one it is;
/// how it is painted is.
pub const PICKED: (char, char) = ('\u{1}', '\u{2}');

fn is_mark(ch: char) -> bool {
    ch == PICKED.0 || ch == PICKED.1
}

/// A screen's text without the marks that `snapshot::text_marked` puts in it.
pub fn plain(text: &str) -> String {
    text.chars().filter(|ch| !is_mark(*ch)).collect()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Menu {
    pub kind: Kind,
    /// What is asked, when the screen says it.
    pub question: Option<String>,
    pub options: Vec<String>,
    /// The option the cursor is on, when the screen shows where it is.
    pub cursor: Option<usize>,
    /// Whether the dialog goes on after this is answered, with the next of its questions (or the page that sums them
    /// up): the card that shows it is to stay.
    pub more: bool,
}

/// How many lines may follow the list: its hints and the border of its box.
const TRAILING: usize = 6;

/// What marks the option the cursor is on.
const CURSORS: [char; 11] = ['❯', '›', '>', '▶', '▸', '→', '➜', '➤', '●', '◉', '»'];

/// The edges of a box drawn around a dialog.
const BORDERS: [char; 3] = ['│', '┃', '║'];

fn is_rule(line: &str) -> bool {
    !line.is_empty()
        && line
            .chars()
            .all(|ch| "─━═╭╮╰╯┌┐└┘├┤╌-_ ".contains(ch) || BORDERS.contains(&ch))
}

/// The inside of a line of a dialog: without the box around it.
fn inside(line: &str) -> &str {
    let line = line.trim();
    let line = line.trim_start_matches(|ch| BORDERS.contains(&ch)).trim_start();
    line.trim_end_matches(|ch| BORDERS.contains(&ch)).trim_end()
}

/// One option of a list: its number, its words, whether the cursor is on it.
fn option(line: &str) -> Option<(usize, String, bool)> {
    let line = inside(line);
    let (cursor, rest) = match line.chars().next() {
        Some(first) if CURSORS.contains(&first) => (true, line[first.len_utf8()..].trim_start()),
        _ => (false, line),
    };
    let digits = rest.chars().take_while(char::is_ascii_digit).count();
    if digits == 0 || digits > 2 {
        return None;
    }
    let (number, rest) = rest.split_at(digits);
    let rest = rest.strip_prefix('.').or_else(|| rest.strip_prefix(')'))?;
    // A number that runs into its words is something else: `3.14`.
    let rest = rest.strip_prefix(' ')?.trim();
    if rest.is_empty() {
        return None;
    }
    Some((number.parse().ok()?, rest.to_string(), cursor))
}

/// The words that say a list is to be chosen from. Gemini CLI's line of a turn at work counts the seconds after them (`esc to cancel, 7s`): that says how to stop
/// the turn and is no way to choose, so it is left out, or the numbered tips on its start screen would be a question while it works.
fn hints_choosing(text: &str) -> bool {
    let text = text.to_lowercase().replace("esc to cancel,", "");
    ["to select", "to navigate", "to confirm", "↑/↓", "↑↓", "arrow keys", "esc to cancel", "enter to"]
        .iter()
        .any(|hint| text.contains(hint))
}

/// How far above a list its question may be: Codex puts what the command is
/// and why between the two.
const ABOVE: usize = 14;

/// The most lines of a question that a pane wrapped that are put together again, and the most characters they make: a paragraph that is longer
/// is not a question that wrapped, and only the end of it, where the question mark is, is taken.
const WRAPPED_LINES: usize = 6;
const WRAPPED_CHARS: usize = 400;

/// What begins an item of a list or a line of what an agent did, besides the marks of `CURSORS`: it is not the rest of the line above it.
const BULLETS: [char; 23] = [
    '•', '◦', '▪', '▫', '‣', '∙', '·', '–', '—', '⏺', '○', '◆', '◇', '■', '□', '✓', '✔', '✗', '✘', '✦', '⎿', '└', '├',
];

/// How far a line is indented, not counting the walls of the box that may be around it.
fn indent(line: &str) -> usize {
    let body = line.trim_start().strip_prefix(|ch| BORDERS.contains(&ch)).unwrap_or(line);
    body.chars().take_while(|ch| ch.is_whitespace()).count()
}

/// Whether a line (as `inside` gives it) begins an item of its own: a bullet, a number and a dot, a prompt or the cursor of a list. A dash or a
/// star with a space after it is a bullet; `--release` and `*.rs` are words.
fn starts_an_item(line: &str) -> bool {
    let mut chars = line.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    let spaced = chars.next().is_none_or(char::is_whitespace);
    (spaced && matches!(first, '-' | '*' | '+')) || CURSORS.contains(&first) || BULLETS.contains(&first) || option(line).is_some()
}

/// Whether a line (as `inside` gives it) ends a sentence, a question or a label: what is under it begins something else.
fn ends_a_sentence(line: &str) -> bool {
    line.trim_end_matches([')', ']', '"', '\'', '`', '\u{201d}', '\u{2019}']).ends_with(['.', '?', '!', ':', '\u{2026}'])
}

/// Whether the line `at` goes on from the line above it, which a pane wrapped because it was too long: they stand right one under the other (no blank
/// line or rule between) at the same indent; the line above is no item of a list and does not end a sentence; and this line is no item either and
/// does not begin a sentence of its own, as the rest of a sentence does not (a title right above a question, or the line of what an agent did,
/// would otherwise be taken for its beginning).
fn goes_on(lines: &[&str], at: usize) -> bool {
    let Some(up) = at.checked_sub(1) else {
        return false;
    };
    let (above, this) = (inside(lines[up]), inside(lines[at]));
    !above.is_empty()
        && !is_rule(above)
        && indent(lines[up]) == indent(lines[at])
        && !starts_an_item(above)
        && !ends_a_sentence(above)
        && !starts_an_item(this)
        && !this.chars().next().is_some_and(char::is_uppercase)
}

/// The question that ends at the line `at`, put together again if a pane wrapped it over several lines: the lines it goes on from (`goes_on`),
/// joined with single spaces. As many of the nearest as keep it within `WRAPPED_LINES` lines and `WRAPPED_CHARS` characters are joined; a line is
/// never cut, so a line that is long by itself comes out as it is, as it did when nothing was joined.
fn whole_question(lines: &[&str], at: usize) -> String {
    let mut top = at;
    let mut chars = inside(lines[at]).chars().count();
    while at - top + 1 < WRAPPED_LINES && goes_on(lines, top) {
        let above = inside(lines[top - 1]).chars().count() + 1;
        if chars + above > WRAPPED_CHARS {
            break;
        }
        chars += above;
        top -= 1;
    }
    lines[top..=at].iter().map(|line| inside(line)).collect::<Vec<_>>().join(" ")
}

/// Whether the words of a paragraph are a note about the question and not the question: a word and a colon begin them (`Reason: ...`).
fn is_note(paragraph: &str) -> bool {
    paragraph.split_once(": ").is_some_and(|(label, _)| !label.is_empty() && label.chars().all(char::is_alphabetic))
}

/// How the shell that types it words the program of Cursio's own start line.
const START_PROGRAMS: [&str; 3] = ["$CURSIO_BIN", "$env:CURSIO_BIN", "%CURSIO_BIN%"];

/// Whether a row of a pane's screen is the echo of a shell and not a word of the program that runs in the pane: the prompt of Windows PowerShell
/// (`PS C:\folder>`) or of the Command Prompt (`C:\folder>`) with what was typed after it, or the line typed to start the agent (`"$CURSIO_BIN" acp ...`,
/// worded for the shell that types it) alone on a row that the pane broke or after a prompt. Words of an agent that only name that line in the middle
/// of a sentence are not an echo, and neither is a bare `$ command`, which a message may well show.
pub fn is_shell_echo(row: &str) -> bool {
    let row = row.trim_end();
    is_windows_prompt(row) || is_start_line(row)
}

/// A Windows prompt: `PS ` and a place, or a drive and a folder, then the `>` that ends it.
fn is_windows_prompt(row: &str) -> bool {
    let Some((place, _typed)) = row.split_once('>') else {
        return false;
    };
    if place.contains(['"', '<', '|', '?', '*']) {
        return false;
    }
    match place.strip_prefix("PS ") {
        Some(shown) => shown.contains(['\\', ':']),
        None => {
            let mut head = place.chars();
            head.next().is_some_and(|ch| ch.is_ascii_alphabetic()) && head.next() == Some(':') && head.next() == Some('\\')
        }
    }
}

/// The line typed to start an agent: Cursio's own program, then `acp`, alone on its row or after a prompt (`&` is how PowerShell runs a quoted program).
fn is_start_line(row: &str) -> bool {
    START_PROGRAMS.iter().any(|&program| {
        let Some(at) = row.find(program) else {
            return false;
        };
        let before = row[..at].trim_end_matches('"').trim_end().trim_end_matches('&').trim_end();
        let after = row[at + program.len()..].trim_start_matches('"');
        (before.is_empty() || before.ends_with(['>', '$', '%', '#', '\u{276f}'])) && (after == " acp" || after.starts_with(" acp "))
    })
}

/// The question a list answers: the nearest line above it that asks one and
/// begins a paragraph, or else (a question that a pane wrapped has its mark
/// on the end of its last line, which does not begin a paragraph) the nearest
/// paragraph that asks, put together again by `whole_question`, where a note
/// about the question (`Reason: Do you approve ...?`, which Codex puts between
/// the question and the list) is taken only when nothing else asks, or else
/// the top of the lines that stand together right above the list, which is a
/// title if there is one, and none where those lines reach back to the echo of
/// a shell (`is_shell_echo`): the shell's words are in them, and nothing says
/// which of the lines is the title.
fn question_above(lines: &[&str], before: usize) -> Option<String> {
    let near: Vec<(usize, &str)> = (before.saturating_sub(ABOVE)..before)
        .rev()
        .map(|at| (at, inside(lines[at])))
        .filter(|(_, line)| !line.is_empty() && !is_rule(line))
        .collect();
    let begins = |at: usize| at == 0 || inside(lines[at - 1]).is_empty() || is_rule(inside(lines[at - 1]));
    let asked = near
        .iter()
        .find(|(at, line)| asks(line) && begins(*at))
        .or_else(|| near.iter().find(|(at, line)| asks(line) && !is_note(&whole_question(lines, *at))))
        .or_else(|| near.iter().find(|(_, line)| asks(line)));
    if let Some((at, _)) = asked {
        return Some(whole_question(lines, *at));
    }
    let (mut top, mut line) = *near.first()?;
    let nearest = top;
    while top > 0 && !inside(lines[top - 1]).is_empty() && !is_rule(inside(lines[top - 1])) {
        top -= 1;
        line = inside(lines[top]);
    }
    if lines[top..=nearest].iter().any(|row| is_shell_echo(row)) {
        return None;
    }
    Some(line.to_string())
}

/// What the screen asks the user to choose, if it does. The text may be the
/// marked one (`snapshot::text_marked`): what it says of how the buttons are
/// painted is needed to read a row of them, and is of no use to the rest.
pub fn find(screen: &str) -> Option<Menu> {
    let unmarked;
    let text = if screen.contains(is_mark) {
        unmarked = plain(screen);
        unmarked.as_str()
    } else {
        screen
    };
    let lines: Vec<&str> = text.lines().collect();
    // omp's own dialog first: what it draws would otherwise be taken for a list without numbers (or, on its page of
    // answers, for a list with them).
    custom_answer(&lines)
        .or_else(|| ask(screen, &lines))
        .or_else(|| list(&lines))
        .or_else(|| unnumbered(&lines))
        .or_else(|| row(screen, &lines))
        .or_else(|| yes_no(&lines))
        .or_else(|| trust(&lines))
        .or_else(|| keyed_page(&lines))
}

/// A row that ticks something, as a list draws it (`[ ] Tests`, `[x] Tests`): whether it is ticked, and what it says
/// without its box.
pub fn tick(label: &str) -> Option<(bool, &str)> {
    let (mark, rest) = label.strip_prefix('[')?.split_once(']')?;
    let on = match mark {
        "" | " " => false,
        "x" | "X" | "*" | "\u{2713}" | "\u{2714}" => true,
        _ => return None,
    };
    Some((on, rest.trim_start()))
}

/// A question that counts itself at its end ("Which parts? (2/3)"): its words, and which of how many it is.
fn counted(question: &str) -> Option<(&str, u32, u32)> {
    let (head, inner) = question.trim_end().strip_suffix(')').and_then(|rest| rest.rsplit_once('('))?;
    let (at, of) = inner.split_once('/')?;
    Some((head.trim_end(), at.trim().parse().ok()?, of.trim().parse().ok()?))
}

/// Whether a question that says "(2/3)" at its end has more after it.
fn more_follow(question: &str) -> bool {
    counted(question).is_some_and(|(_, at, of)| at < of)
}

/// Whether a line asks a question: it ends with a question mark, which may be followed by the count of the questions.
fn asks(line: &str) -> bool {
    let line = line.trim_end();
    counted(line).map_or(line, |(words, ..)| words).ends_with('?')
}

/// Whether what an agent said of its question is that question as the screen has it, which may count it after its words
/// ("(2/3)"): a card that shows the question says it once.
pub fn says_the_question(said: &str, question: &str) -> bool {
    let bare = |text: &str| -> String {
        let words = counted(text).map_or(text.trim(), |(words, ..)| words).trim().to_lowercase();
        // What cursio tells of a question an agent asks over ACP is put as one ("Question: Which?").
        words.strip_prefix("question:").map_or(words.clone(), |rest| rest.trim_start().to_string())
    };
    let (said, question) = (bare(said), bare(question));
    !said.is_empty() && !question.is_empty() && (question.starts_with(&said) || said.starts_with(&question))
}

/// Whether the question is still there after this choice is made, and the card that shows it is to stay: a row that ticks
/// something leaves the question open (a later choice sends what was ticked), and so does a question that is one of
/// several, since the next of them comes.
pub fn leaves_it_open(menu: &Menu, option: usize) -> bool {
    menu.more || menu.options.get(option).is_some_and(|label| tick(label).is_some() || opens_a_box_to_type_in(label))
}

/// The row of omp's Ask dialog that is not an answer but a way to give one's own: it opens a box of its own to type in
/// (which the card then shows, as a place to type), and what is typed there is the answer.
fn opens_a_box_to_type_in(label: &str) -> bool {
    label.trim().eq_ignore_ascii_case("Other (type your own)")
}

/// What a row of omp's Ask dialog says of itself: whether the cursor is on it, whether it is a box to tick (and not one of
/// buttons of which one is picked), whether it is ticked, and its words.
struct AskRow<'a> {
    cursor: bool,
    boxed: bool,
    ticked: bool,
    label: &'a str,
}

/// A row of the Ask dialog: the cursor, if it is on it, a radio button or a box (ticked or not), and the words. The
/// glyphs are the ones omp has in its unicode set and in its icon-font set.
fn ask_row(line: &str) -> Option<AskRow<'_>> {
    let line = inside(line);
    let (cursor, rest) = match line.chars().next() {
        Some(first @ ('\u{276f}' | '\u{f054}')) => (true, line[first.len_utf8()..].trim_start()),
        _ => (false, line),
    };
    let marker = rest.chars().next()?;
    let (boxed, ticked) = match marker {
        '\u{25cb}' | '\u{f10c}' => (false, false),
        '\u{25c9}' | '\u{f192}' => (false, true),
        '\u{2610}' | '\u{f096}' => (true, false),
        '\u{2611}' | '\u{f14a}' => (true, true),
        _ => return None,
    };
    let label = rest[marker.len_utf8()..].strip_prefix(' ')?.trim();
    (!label.is_empty()).then_some(AskRow { cursor, boxed, ticked, label })
}

/// The keys that the Ask dialog says at its foot: how to move, what Enter does, and how to give up.
fn says_dialog_keys(text: &str) -> bool {
    let text = text.to_lowercase();
    text.contains("cancel")
        && (text.contains("\u{2191}/\u{2193}") || text.contains("\u{2191}\u{2193}"))
        && ["select", "toggle", "submit", "next"].iter().any(|word| text.contains(word))
}

/// The tabs at the top of the Ask dialog when it has more than one page: a tab to each question, and `Submit` after them.
struct Tabs {
    /// How many questions there are.
    questions: usize,
    /// Which of them is open, when the painting of the tabs says it.
    open: Option<usize>,
}

/// The tabs on a line of the marked text, if it is a line of them.
fn tabs(marked: &str) -> Option<Tabs> {
    if let Some(found) = buttons(marked).filter(|found| found.labels.last().is_some_and(|label| label == "Submit")) {
        return Some(Tabs { questions: found.labels.len() - 1, open: Some(found.picked) });
    }
    // Without the painting: words that stand two spaces apart, the last of them `Submit`.
    let unmarked = plain(marked);
    let labels: Vec<&str> = inside(&unmarked).split("  ").map(str::trim).filter(|label| !label.is_empty()).collect();
    (labels.len() > 1 && labels.last() == Some(&"Submit")).then(|| Tabs { questions: labels.len() - 1, open: None })
}

/// omp's own dialog for what its agent asks (its Ask tool), drawn in a box: the tabs if it has more than one page, then
/// the question, a rule, the options (a button or a box to each, and what it is for under it), a rule, and the keys at the
/// foot. Its last page, which sums up the answers, has `Submit` where the options were.
fn ask(screen: &str, lines: &[&str]) -> Option<Menu> {
    let hint = lines.iter().rposition(|line| says_dialog_keys(inside(line)))?;
    // Only what is still being asked: under the keys there is the box's own foot.
    let below = lines[hint + 1..].iter().map(|line| inside(line)).filter(|line| !line.is_empty() && !is_rule(line));
    if below.count() > 2 {
        return None;
    }
    let rule = |from: usize| (0..from).rev().find(|&at| is_rule(inside(lines[at])));
    let foot = rule(hint)?;
    if !lines[foot + 1..hint].iter().all(|line| inside(line).is_empty()) {
        return None;
    }
    let head = rule(foot)?;
    // The top of the box, and between it and the rule: the tabs, and the question.
    let top = (head.saturating_sub(ABOVE)..head).rev().find(|&at| inside(lines[at]).starts_with(['\u{256d}', '\u{250c}']))?;
    let marked: Vec<&str> = screen.lines().collect();
    let mut found: Option<Tabs> = None;
    let mut words: Vec<&str> = Vec::new();
    for at in (top + 1..head).filter(|&at| !inside(lines[at]).is_empty()) {
        match found.is_none().then(|| tabs(marked.get(at).copied().unwrap_or(lines[at]))).flatten() {
            Some(tabs) => found = Some(tabs),
            None => words.push(inside(lines[at])),
        }
    }
    let question = words.join(" ");
    let body = &lines[head + 1..foot];

    let rows: Vec<AskRow> = body.iter().filter_map(|line| ask_row(line)).collect();
    if rows.len() >= 2 {
        let boxed = rows[0].boxed;
        if rows.iter().any(|row| row.boxed != boxed) {
            return None;
        }
        // The cursor is on one of them, and on only one.
        let mut on = rows.iter().enumerate().filter(|(_, row)| row.cursor).map(|(at, _)| at);
        let (cursor, None) = (on.next()?, on.next()) else {
            return None;
        };
        // With several questions the next comes when this is answered, and which of them this is is known by the tabs.
        let questions = found.as_ref().map_or(1, |tabs| tabs.questions);
        let more = questions > 1;
        let question = match found.as_ref().and_then(|tabs| tabs.open) {
            Some(open) if more && open < questions => format!("{question} ({}/{questions})", open + 1),
            _ => question,
        };
        let question = (!question.is_empty()).then_some(question);
        return Some(if boxed {
            let mut options: Vec<String> =
                rows.iter().map(|row| format!("[{}] {}", if row.ticked { "x" } else { " " }, row.label)).collect();
            options.push(if more { "Next" } else { "Send" }.to_string());
            Menu { kind: Kind::Boxes, question, options, cursor: Some(cursor), more }
        } else {
            Menu { kind: Kind::List, question, options: rows.iter().map(|row| row.label.to_string()).collect(), cursor: Some(cursor), more }
        });
    }

    // The page that sums up the answers: what was answered, and `Submit` with the cursor on it.
    if !body.iter().any(|line| inside(line).strip_prefix(['\u{276f}', '\u{f054}']).is_some_and(|rest| rest.trim() == "Submit")) {
        return None;
    }
    let answers: Vec<&str> = body
        .iter()
        .map(|line| inside(line))
        .filter_map(|line| {
            let digits = line.chars().take_while(char::is_ascii_digit).count();
            line[digits..].strip_prefix(". ").filter(|_| digits > 0)
        })
        .collect();
    let question = if answers.is_empty() { question } else { format!("{question}: {}", answers.join("; ")) };
    Some(Menu {
        kind: Kind::Confirm,
        question: Some(question),
        options: vec!["Submit".to_string(), "Cancel".to_string()],
        cursor: None,
        more: false,
    })
}

/// The words in the top edge of a box: `╭─ Custom answer: How? ──────╮` says `Custom answer: How?`.
fn box_title(line: &str) -> Option<&str> {
    let rules = ['\u{2500}', '\u{2501}', '\u{2550}'];
    let line = line.trim().strip_prefix(['\u{256d}', '\u{250c}', '\u{2554}'])?;
    let line = line.trim_start_matches(rules).trim_start();
    let line = line.trim_end_matches(['\u{256e}', '\u{2510}', '\u{2557}']).trim_end_matches(rules).trim_end();
    (!line.is_empty()).then_some(line)
}

/// omp's prompt for an answer of the user's own, which its Ask dialog opens for `Other (type your own)`: a box that says
/// what it is for in its top edge (`Custom answer: <the question>`), with the words typed so far after a `>`, and the
/// keys at its foot (`⏎ or ⌃Q submit  ⎋ cancel`). What is typed is the user's, and it is not read: the card has a field
/// to type it in, and the one thing that is chosen here is the way back to the list.
fn custom_answer(lines: &[&str]) -> Option<Menu> {
    let at = lines.iter().rposition(|line| box_title(line).is_some_and(|title| title.starts_with("Custom answer:")))?;
    let question = box_title(lines[at])?.strip_prefix("Custom answer:")?.trim();
    // The box closes within a few lines, and holds a field and the keys.
    let foot = at + 1 + lines[at + 1..].iter().take(8).position(|line| inside(line).starts_with(['\u{2570}', '\u{2514}', '\u{255a}']))?;
    let inner = &lines[at + 1..foot];
    let keys = inner.iter().any(|line| {
        let line = line.to_lowercase();
        line.contains("submit") && line.contains("cancel")
    });
    let field = inner.iter().any(|line| inside(line).starts_with(['>', '\u{f054}']));
    if !keys || !field {
        return None;
    }
    // Only what is still being asked: under the box there is nothing, or a line or two that omp says there.
    if lines[foot + 1..].iter().map(|line| inside(line)).filter(|line| !line.is_empty() && !is_rule(line)).count() > 2 {
        return None;
    }
    Some(Menu {
        kind: Kind::Text,
        question: (!question.is_empty()).then(|| question.to_string()),
        options: vec!["Back to the choices".to_string()],
        cursor: None,
        // The list is there again when this is given up, and the card that shows it is to stay.
        more: true,
    })
}

fn list(lines: &[&str]) -> Option<Menu> {
    // Every line that is an option, and where.
    let found: Vec<(usize, usize, String, bool)> = lines
        .iter()
        .enumerate()
        .filter_map(|(at, line)| option(line).map(|(number, label, cursor)| (at, number, label, cursor)))
        .collect();
    // The last run that counts from one is the list that is being asked.
    let start = found
        .iter()
        .enumerate()
        .rev()
        .find(|(_, (_, number, ..))| *number == 1)
        .map(|(ix, _)| ix)?;
    let mut run = vec![&found[start]];
    for next in &found[start + 1..] {
        let last = run[run.len() - 1];
        // Descriptions may stand between two options, and little else.
        if next.1 == last.1 + 1 && next.0 - last.0 <= 5 {
            run.push(next);
        } else {
            break;
        }
    }
    if run.len() < 2 {
        return None;
    }
    let first_line = run[0].0;
    let last_line = run[run.len() - 1].0;
    // Only what is still being asked: not a list that was answered and has
    // scrolled up, nor one inside what a program printed.
    let below: Vec<&str> = lines[last_line + 1..]
        .iter()
        .map(|line| inside(line))
        .filter(|line| !line.is_empty() && !is_rule(line))
        .collect();
    if below.len() > TRAILING {
        return None;
    }
    let cursor = run.iter().position(|option| option.3);
    // Without a cursor on it, a numbered list is told apart from a list in
    // the middle of an answer by what is said about choosing from it.
    let hinted = below.iter().any(|line| hints_choosing(line));
    if cursor.is_none() && !hinted {
        return None;
    }
    let question = question_above(lines, first_line);
    let more = question.as_deref().is_some_and(more_follow);
    Some(Menu { kind: Kind::List, question, options: run.iter().map(|option| option.2.clone()).collect(), cursor, more })
}

/// The most options that an unnumbered list is taken to have.
const MOST: usize = 12;

/// The words that name the keys that move through a list: an arrow, `navigate`, `to select`. A line that says only `Enter to confirm` names none.
fn names_the_keys(text: &str) -> bool {
    let text = text.to_lowercase();
    ["↑/↓", "↑↓", "navigate", "arrow keys", "to select"].iter().any(|hint| text.contains(hint))
}

/// The words that say, under a list, which keys move through it. Claude Code's own boxes (the list of models, its settings) draw a cursor on a list with no numbers and end with the line
/// `Enter to confirm · Esc to cancel`, which names no arrow: that line is the hint there (b6015).
fn says_navigation(text: &str) -> bool {
    names_the_keys(text) || text.to_lowercase().contains("enter to confirm")
}

/// A character of an icon font, which some programs draw their cursor with.
fn is_icon(ch: char) -> bool {
    matches!(ch, '\u{e000}'..='\u{f8ff}' | '\u{f0000}'..='\u{ffffd}' | '\u{100000}'..='\u{10fffd}')
}

/// A list with no numbers in it, as omp draws its own: a line to each option,
/// a mark on the one the cursor is on (an arrow, or a glyph of an icon font),
/// and the keys that move through it said right below.
fn unnumbered(lines: &[&str]) -> Option<Menu> {
    let hint = lines.iter().rposition(|line| says_navigation(inside(line)))?;
    // Claude Code's question of trust ends with the same line of keys as its lists and names no arrow: it is no list for a key to move through but the person's to answer, a row that
    // nothing of ours answers (`trust`), for its cursor starts on `No, exit`.
    if !names_the_keys(inside(lines[hint])) && trust(lines).is_some() {
        return None;
    }
    // Only what is still being asked.
    let below = lines[hint + 1..].iter().map(|line| inside(line)).filter(|line| !line.is_empty() && !is_rule(line));
    if below.count() > TRAILING {
        return None;
    }
    // The options are the lines that stand together right above the hint.
    let mut options: Vec<(usize, &str)> = Vec::new();
    for at in (0..hint).rev() {
        let line = inside(lines[at]);
        if line.is_empty() || is_rule(line) {
            if options.is_empty() {
                continue;
            }
            break;
        }
        options.push((at, line));
        if options.len() > MOST {
            return None;
        }
    }
    options.reverse();
    // What omp's Ask dialog draws is read by `ask`, and is not a list of lines with one that is marked: all of its
    // options are, by a button or a box.
    if options.iter().any(|(_, line)| ask_row(line).is_some()) {
        return None;
    }
    let marked = |line: &str| line.chars().next().is_some_and(|ch| CURSORS.contains(&ch) || is_icon(ch));
    // A question right above the options (no line between) is not one of them.
    while options.first().is_some_and(|(_, line)| !marked(line) && line.ends_with(['?', ':'])) {
        options.remove(0);
    }
    if options.len() < 2 {
        return None;
    }
    // The cursor is on one of them, and on only one.
    let mut on = options.iter().enumerate().filter(|(_, (_, line))| marked(line)).map(|(at, _)| at);
    let (cursor, None) = (on.next()?, on.next()) else {
        return None;
    };
    let labels: Vec<String> = options
        .iter()
        .enumerate()
        .map(|(at, (_, line))| if at == cursor { line.chars().skip(1).collect::<String>().trim().to_string() } else { (*line).to_string() })
        .collect();
    if labels.iter().any(|label| label.is_empty() || label.chars().count() > 80) {
        return None;
    }
    Some(Menu { kind: Kind::List, question: question_above(lines, options[0].0), options: labels, cursor: Some(cursor), more: false })
}

/// The most buttons that a row of them is taken to have.
const BUTTONS: usize = 6;

/// How long the words of a button may be.
const LABEL: usize = 32;

/// The words that say, on or under a row of buttons, that one is to be chosen.
fn says_choosing(text: &str) -> bool {
    let text = text.to_lowercase();
    ["select", "confirm", "navigate", "choose", "enter", "arrow keys", "⇆", "↔", "←", "→"]
        .iter()
        .any(|hint| text.contains(hint))
}

/// What a line of the marked text has on it: buttons, which of them is picked,
/// and the rest of what the line says.
struct Buttons {
    labels: Vec<String>,
    picked: usize,
    aside: String,
}

/// How many spaces may stand between two buttons: the padding of each, and the
/// gap between them.
const BETWEEN: std::ops::RangeInclusive<usize> = 2..=4;

/// The words of a key and what it does (`enter confirm`, `ctrl+f fullscreen`):
/// they are put by the buttons, and are not ones.
fn is_key_hint(words: &str) -> bool {
    let mut words = words.split_whitespace();
    let (Some(first), Some(_)) = (words.next(), words.next()) else {
        return false;
    };
    let first = first.to_lowercase();
    ["ctrl+", "alt+", "shift+", "cmd+", "super+"].iter().any(|prefix| first.starts_with(prefix))
        || ["enter", "return", "esc", "tab", "space", "\u{21c6}", "\u{2191}\u{2193}", "\u{2191}/\u{2193}", "\u{2190}\u{2192}", "\u{2190}/\u{2192}"]
            .contains(&first.as_str())
}

/// A word, or some, to stand for a button: not a border, nor a key's hint.
fn is_label(text: &str) -> bool {
    !text.is_empty() && text.chars().count() <= LABEL && !is_rule(text) && !is_key_hint(text)
}

/// The buttons on a line of the marked text. The picked one is told by its
/// marks; the others by standing next to it, a few spaces apart (a button is
/// not always painted in a color of its own, and then there is nothing else to
/// tell it by).
fn buttons(line: &str) -> Option<Buttons> {
    let (before, rest) = line.split_once(PICKED.0)?;
    let (picked, after) = rest.split_once(PICKED.1)?;
    if before.contains(is_mark) || after.contains(is_mark) {
        return None;
    }
    let picked = picked.trim();
    if !is_label(picked) {
        return None;
    }
    // To the right: spaces, a button, spaces, a button...
    let mut right: Vec<String> = Vec::new();
    let mut tail = after;
    loop {
        let gap = tail.len() - tail.trim_start_matches(' ').len();
        let body = &tail[gap..];
        let end = body.find("  ").unwrap_or(body.len());
        if !BETWEEN.contains(&gap) || !is_label(&body[..end]) {
            break;
        }
        right.push(body[..end].to_string());
        tail = &body[end..];
    }
    // To the left, the same the other way.
    let mut left: Vec<String> = Vec::new();
    let mut head = before;
    loop {
        let body = head.trim_end_matches(' ');
        let gap = head.len() - body.len();
        let start = body.rfind("  ").map_or(0, |at| at + 2);
        if !BETWEEN.contains(&gap) || !is_label(&body[start..]) {
            head = body;
            break;
        }
        left.push(body[start..].to_string());
        head = &body[..start];
    }
    left.reverse();
    let found = left.len();
    let mut labels = left;
    labels.push(picked.to_string());
    labels.extend(right);
    (2..=BUTTONS).contains(&labels.len()).then(|| Buttons { labels, picked: found, aside: format!("{head} {tail}") })
}

/// A row of buttons, as OpenCode asks for a permission: one of them is picked,
/// and is painted as nothing else on the row is; where the picked one is, is
/// only in how it is painted, so this wants the marked text. And the words by
/// the row, or under it, that say that one is to be chosen: a row of tabs is
/// not a question.
fn row(screen: &str, lines: &[&str]) -> Option<Menu> {
    if !screen.contains(PICKED.0) {
        return None;
    }
    let marked: Vec<&str> = screen.lines().collect();
    // The last row that has a picked button is the one that is asked.
    let at = marked.iter().rposition(|line| line.contains(PICKED.0))?;
    let found = buttons(marked[at])?;
    // Only what is still being asked.
    let below: Vec<&str> = lines
        .get(at + 1..)?
        .iter()
        .map(|line| inside(line))
        .filter(|line| !line.is_empty() && !is_rule(line))
        .collect();
    if below.len() > TRAILING {
        return None;
    }
    if !says_choosing(&found.aside) && !below.iter().take(2).any(|line| says_choosing(line)) {
        return None;
    }
    Some(Menu {
        kind: Kind::Row,
        question: question_of_row(lines, at),
        options: found.labels,
        cursor: Some(found.picked),
        more: false,
    })
}

/// What a row of buttons is the answer to: the title of the dialog, if it has
/// one (a line begun by a sign of warning or a question, as OpenCode's is), and
/// the line right above, which is what is asked to be done.
fn question_of_row(lines: &[&str], at: usize) -> Option<String> {
    let near: Vec<&str> = lines[at.saturating_sub(ABOVE)..at]
        .iter()
        .rev()
        .map(|line| inside(line))
        .filter(|line| !line.is_empty() && !is_rule(line))
        .collect();
    let nearest = *near.first()?;
    let signs = ['\u{25b3}', '\u{26a0}', '?', '\u{2753}', '!'];
    let title = near
        .iter()
        .take(8)
        .find(|line| line.chars().next().is_some_and(|ch| signs.contains(&ch)))
        .map(|line| line.trim_start_matches(|ch: char| signs.contains(&ch) || ch.is_whitespace()));
    match title {
        Some(title) if !title.is_empty() && !nearest.ends_with(title) => Some(format!("{title}: {nearest}")),
        Some(title) if !title.is_empty() => Some(title.to_string()),
        _ => question_above(lines, at),
    }
}

fn yes_no(lines: &[&str]) -> Option<Menu> {
    // The last lines that say anything.
    let last: Vec<&str> = lines
        .iter()
        .map(|line| inside(line))
        .filter(|line| !line.is_empty() && !is_rule(line))
        .collect();
    let last = &last[last.len().saturating_sub(3)..];
    let question = last.iter().rev().find(|line| asks_yes_or_no(line) && !typed_after_a_mark(line))?;
    Some(Menu {
        kind: Kind::YesNo,
        question: Some((*question).to_string()),
        options: vec!["Yes".to_string(), "No".to_string()],
        cursor: None,
        more: false,
    })
}

/// How many lines may stand under the question of trust: the folder, a sentence of what is at risk, the offers and the keys (six under Grok's, five under Devin's).
const TRUST_BELOW: usize = 10;

/// One offer of the question that an agent asks of a folder it has not met, as its words: not an offer of a numbered list (`option`: a dot or a bracket after the number) and not a button of a row.
/// Grok draws the words and, after a gap at the end of the row, the key that answers (`Yes, proceed      y`); Devin draws a number and the words (`1 Yes, trust`), the one under its cursor
/// behind a mark that `CURSORS` has not (`❭`). Cursor Agent is taken to draw the key that answers before the words, in brackets (`[a] Trust this workspace`): the title of its screen was seen, and a real check pressed `a` at it; the rest of
/// the offers are the shape that was written for them. Claude Code draws neither a number nor a key, only the words, with its cursor's mark before the one it stands on (`❯ No, exit` over `Yes, I trust this folder`): an offer is a short line, with no
/// full stop, that opens with a `Yes, ` or a `No, `.
fn trust_offer(line: &str) -> Option<String> {
    if let Some(rest) = line.strip_prefix('[')
        && let Some((key, words)) = rest.split_once("] ")
        && key.chars().count() == 1
        && key.chars().all(|ch| ch.is_ascii_alphanumeric())
        && !words.trim().is_empty()
    {
        return Some(words.trim().to_string());
    }
    if let Some((words, key)) = line.rsplit_once(char::is_whitespace)
        && words.ends_with(char::is_whitespace)
        && key.len() == 1
        && key.chars().all(|ch| ch.is_ascii_lowercase())
        && !words.trim().is_empty()
    {
        return Some(words.trim().to_string());
    }
    let rest = line.trim_start_matches(|ch: char| !ch.is_alphanumeric()).trim_start();
    let digits = rest.chars().take_while(char::is_ascii_digit).count();
    if digits == 0 || digits > 2 {
        let words = line.trim_start_matches(|ch: char| CURSORS.contains(&ch) || ch.is_whitespace()).trim_end();
        let lower = words.to_lowercase();
        let short = words.chars().count() <= 40 && !words.ends_with(['.', '?', ':']);
        return (short && (lower.starts_with("yes, ") || lower.starts_with("no, "))).then(|| words.to_string());
    }
    let words = rest[digits..].strip_prefix(' ')?.trim();
    (!words.is_empty()).then(|| words.to_string())
}

/// The question that Devin, Grok and Cursor Agent ask of a folder they have not met (`agent_sense::asks_trust`) with its two offers under it. The answer is the person's, for it lets the folder's own hooks, rules and servers run,
/// so the offers are read to tell that the pane waits and no key is made for any of them: a row with no cursor (`answer` presses nothing for it). It is the last reader that is asked, so a list of numbers
/// under the same words (Codex's) is the list that `list` reads.
fn trust(lines: &[&str]) -> Option<Menu> {
    let (at, question) = lines.iter().enumerate().rev().find_map(|(at, line)| crate::agent_sense::asks_trust(inside(line)).map(|words| (at, words)))?;
    // Only what is still being asked: a question that has scrolled up has the conversation under it, and no offers of its own.
    let below: Vec<&str> = lines[at + 1..].iter().map(|line| inside(line)).filter(|line| !line.is_empty() && !is_rule(line)).collect();
    if below.len() > TRUST_BELOW {
        return None;
    }
    let options: Vec<String> = below.iter().filter_map(|line| trust_offer(line)).collect();
    (options.len() >= 2).then(|| Menu { kind: Kind::Row, question: Some(question.to_string()), options, cursor: None, more: false })
}

/// A page of a first run that is chosen from with the arrows and confirmed with Enter, whose line of keys stands at the foot: Antigravity's page of colours has a preview of them
/// between its list and that line, which no reader of a list reaches over. The line of keys and the buttons over it are read, so that the pane is told to wait; the choices are
/// not, and no key is made for any of it (`answer` has no cursor to start from). It is the last reader that is asked, so a list that another one reads is theirs.
fn keyed_page(lines: &[&str]) -> Option<Menu> {
    let filled: Vec<usize> = (0..lines.len()).filter(|&at| !inside(lines[at]).is_empty() && !is_rule(inside(lines[at]))).collect();
    let keys = *filled.iter().rev().take(3).find(|&&at| {
        let line = lines[at].to_lowercase();
        line.contains("navigate") && line.contains("enter confirm")
    })?;
    let buttons = *filled.iter().rev().find(|&&at| at < keys)?;
    let options: Vec<String> = inside(lines[buttons])
        .split('[')
        .skip(1)
        .filter_map(|part| part.split_once(']'))
        .map(|(label, _)| label.trim())
        .filter(|label| !label.is_empty() && label.chars().all(|ch| ch.is_alphabetic() || ch == ' '))
        .map(str::to_string)
        .collect();
    (!options.is_empty()).then_some(Menu { kind: Kind::Row, question: None, options, cursor: None, more: false })
}

/// Whether a row is what a person typed after the mark of an agent's own box (`❯ Continue? [y/N]` in the box of Claude Code, `» ...` in Codex's): the
/// question is theirs and the screen asks nothing. A program that asks begins its line with no such mark, and the box is a few rows from the end of
/// the screen (its hint lines are under it), where the last rows are looked at. Only a question is let go: a numbered first row after the mark has
/// the shape of a real choice (the same mark, the same row), and `vendors::draft_frame` takes it for a choice as well (`is_numbered`).
fn typed_after_a_mark(line: &str) -> bool {
    crate::vendors::draft_frame::marks()
        .iter()
        .any(|mark| line.strip_prefix(mark).is_some_and(|rest| rest.starts_with([' ', '\u{a0}'])))
}

/// `Continue? [y/N]`, `Overwrite (yes/no)?`
fn asks_yes_or_no(line: &str) -> bool {
    let lower = line.to_lowercase();
    ["[y/n]", "(y/n)", "[yes/no]", "(yes/no)"]
        .iter()
        .any(|token| lower.trim_end_matches([' ', '?', ':']).ends_with(token))
}

/// The choice of a menu that a key picks: the number keys pick by place, `y`
/// and `n` answer a yes or no. Nothing for a key that is no choice of this
/// menu.
pub fn choice_of(menu: &Menu, key: &str) -> Option<usize> {
    let at = match key {
        "y" | "Y" if matches!(menu.kind, Kind::YesNo | Kind::Confirm) => 0,
        "n" | "N" if matches!(menu.kind, Kind::YesNo | Kind::Confirm) => 1,
        digit if digit.len() == 1 && digit.as_bytes()[0].is_ascii_digit() => {
            usize::from(digit.as_bytes()[0] - b'0').checked_sub(1)?
        }
        _ => return None,
    };
    (at < menu.options.len()).then_some(at)
}

/// The keys that answer with an option, in the order they are pressed.
pub fn answer(menu: &Menu, option: usize) -> Vec<Press> {
    let option = option.min(menu.options.len().saturating_sub(1));
    match menu.kind {
        Kind::YesNo => vec![
            Press::Text(if option == 0 { "y" } else { "n" }.to_string()),
            Press::Enter,
        ],
        Kind::List => match menu.cursor {
            Some(cursor) => {
                let mut keys: Vec<Press> = if option >= cursor {
                    vec![Press::Down; option - cursor]
                } else {
                    vec![Press::Up; cursor - option]
                };
                keys.push(Press::Enter);
                keys
            }
            // Where the cursor is is not said: the number is.
            None => vec![Press::Text((option + 1).to_string())],
        },
        // The last option is what says that is all; the others are boxes, and are ticked from where the cursor is.
        Kind::Boxes if option + 1 >= menu.options.len() => vec![Press::Enter],
        Kind::Boxes => match menu.cursor {
            Some(cursor) => {
                let mut keys: Vec<Press> = if option >= cursor {
                    vec![Press::Down; option - cursor]
                } else {
                    vec![Press::Up; cursor - option]
                };
                keys.push(Press::Text(" ".to_string()));
                keys
            }
            // Where the cursor is is not known, and a guess would tick what was not meant: no keys.
            None => Vec::new(),
        },
        Kind::Confirm => vec![if option == 0 { Press::Enter } else { Press::Escape }],
        // Giving it up is the way back to the list; the words are not an option, they are typed in the reply.
        Kind::Text => vec![Press::Escape],
        // A Thread is answered by its own words and not by keys: there is no screen to type into.
        Kind::Offered | Kind::OfferedOrWords => Vec::new(),
        // The way is by the arrows from the picked button, the shortest way
        // that does not go round the end: not every program wraps.
        Kind::Row => match menu.cursor {
            Some(cursor) => {
                let mut keys: Vec<Press> = if option >= cursor {
                    vec![Press::Right; option - cursor]
                } else {
                    vec![Press::Left; cursor - option]
                };
                keys.push(Press::Enter);
                keys
            }
            // Where to start is not known, and a guess would answer what was
            // not meant: no keys.
            None => Vec::new(),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CLAUDE_BOXED: &str = "\
╭──────────────────────────────────────────────────────╮
│ Bash command                                         │
│                                                      │
│   cargo test --release                               │
│   Run the unit tests                                 │
│                                                      │
│ Do you want to proceed?                              │
│ ❯ 1. Yes                                             │
│   2. Yes, and don't ask again for cargo commands     │
│   3. No, and tell Claude what to do differently (esc)│
╰──────────────────────────────────────────────────────╯
";

    const CLAUDE_PLAIN: &str = "\
 Bash command

   cargo test --release
   Run the unit tests

 Do you want to proceed?
 ❯ 1. Yes
   2. Yes, and don't ask again for: cargo test:*
   3. No, and tell Claude what to do differently (esc)

 Esc to cancel
";

    const CODEX: &str = "\
  Would you like to run the following command?

  $ cargo test

› 1. Yes, proceed (y)
  2. Yes, and don't ask again for this command (a)
  3. No, and tell Codex what to do differently (esc)

  Press enter to confirm or esc to cancel
";

    /// What Codex 0.160.1 had on its screen when it asked to run a command
    /// outside its sandbox (captured from a run of it, the way `cursio read` shows
    /// it): the question is ten lines above the list.
    const CODEX_REAL: &str = "\
  >_ OpenAI Codex (v0.160.1)
     /private/tmp/work

  Here for a quick fix or the extended edition?


› Run this exact shell command, asking for approval to run it outside the sandbox if it is needed: echo hi >
  approval-test.txt


• I’ll run the exact command with approval, since it writes a file and the sandbox is read-only.

• Running echo hi > approval-test.txt



  Would you like to run the following command?

  Environment: local

  Reason: Do you approve running this exact command outside the read-only sandbox to create
  approval-test.txt?

  $ echo hi > approval-test.txt


› 1. Yes, proceed (y)
  2. Yes, and don't ask again for commands that start with `echo hi > approval-test.txt` (p)
  3. No, and tell Codex what to do differently (esc)

  Press enter to confirm or esc to cancel
";

    /// Codex 0.160.1 telling that it can be updated, as `cursio read` showed
    /// it: the first thing on its screen, with Enter on "Update now".
    const CODEX_UPDATE: &str = "
  Update available · 0.160.1 → 9.9.9
  Release notes: https://github.com/openai/codex/releases/latest

› 1. Update now (runs `npm install -g @openai/codex`)
  2. Skip
  3. Skip until next version

  enter continue · esc skip
";

    /// What omp 18.6.1 had on its screen when it asked to run a command
    /// (captured from a run of it): no numbers, an icon font's chevron on the
    /// option the cursor is on, the keys below. The ends of the long lines are cut.
    const OMP_REAL: &str = "\
 Run the shell command: echo cursio-asks  \u{2014} then tell me, in one short sentence, what it printed.


  \u{f12b7} Echoing test string

\u{256d}\u{2500} Allow tool: bash \u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{256e}
\u{2502}                                                  \u{2502}
\u{2502} Command: echo cursio-asks                        \u{2502}
\u{2502}                                                  \u{2502}
\u{2502}  \u{f054} Approve                                     \u{2502}
\u{2502}    Deny                                          \u{2502}
\u{2502}                                                  \u{2502}
\u{2502} \u{2191}/\u{2193} navigate  \u{f0311} select  \u{f12b7} cancel               \u{2502}
\u{2502}                                                  \u{2502}
\u{2570}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{256f}
 \u{2826} 2m \u{b7} \u{ec19} DeepSeek-V4.1-Flash (auto, off-peak) \u{b7} \u{f014} cursio-live-omp/work
";

    #[test]
    fn what_omp_really_asked_is_read_off_its_screen() {
        let menu = find(OMP_REAL).expect("a list");
        assert_eq!(menu.kind, Kind::List);
        assert_eq!(menu.question.as_deref(), Some("Command: echo cursio-asks"));
        assert_eq!(menu.options, ["Approve", "Deny"]);
        assert_eq!(menu.cursor, Some(0));
        assert_eq!(answer(&menu, 0), [Press::Enter]);
        assert_eq!(answer(&menu, 1), [Press::Down, Press::Enter]);
        // With the cursor moved to the other one.
        let moved = OMP_REAL.replace("  \u{f054} Approve", "    Approve").replace("    Deny   ", "  \u{f054} Deny   ");
        let menu = find(&moved).expect("a list");
        assert_eq!((menu.options.clone(), menu.cursor), (vec!["Approve".to_string(), "Deny".to_string()], Some(1)));
        assert_eq!(answer(&menu, 0), [Press::Up, Press::Enter]);
        // Answered, and gone on: there is more than the hints below it.
        let answered = format!("{OMP_REAL}\n done\n line\n line\n line\n line\n line\n line\n line\n");
        assert_eq!(find(&answered), None);
    }

    #[test]
    fn a_list_with_no_numbers_is_a_question_only_where_the_keys_and_the_cursor_say_so() {
        // An arrow is a cursor too.
        let pi = " Run it?\n \u{2192} Yes\n   No\n\n \u{2191}\u{2193} navigate \u{b7} enter select \u{b7} esc cancel\n";
        let menu = find(pi).expect("a list");
        assert_eq!((menu.options, menu.cursor), (vec!["Yes".to_string(), "No".to_string()], Some(0)));
        assert_eq!(menu.question.as_deref(), Some("Run it?"));
        // No cursor on any of them, or on two of them: not a list to choose from.
        assert_eq!(find(" Run it?\n   Yes\n   No\n\n \u{2191}\u{2193} navigate\n"), None);
        assert_eq!(find(" Run it?\n \u{2192} Yes\n \u{2192} No\n\n \u{2191}\u{2193} navigate\n"), None);
        // No keys said below it: it is text.
        assert_eq!(find(" Run it?\n \u{2192} Yes\n   No\n"), None);
        // One line alone is not a list.
        assert_eq!(find(" Run it?\n \u{2192} Yes\n\n \u{2191}\u{2193} navigate\n"), None);
        // A screen that agents leave when a turn is stopped is not one.
        for screen in [CLAUDE_STOPPED, CLAUDE_STOPPED_NO_DIALOG] {
            assert_eq!(find(screen), None);
        }
    }

    /// A box of Claude Code's own (the list of models, its settings) is a cursor on a list with no numbers and ends with the line of keys `Enter to confirm · Esc to cancel` (b6015). The screens are
    /// stand-ins written from that description; the words of a real run are owed.
    #[test]
    fn a_list_with_no_numbers_that_ends_with_enter_to_confirm_is_a_question_too() {
        let models = " Select model\n Switch between Claude models.\n\n \u{276f} Default (recommended) \u{2714}\n   Opus\n   Haiku\n\n Enter to confirm \u{b7} Esc to cancel\n";
        let menu = find(models).expect("a list");
        assert!(matches!(menu.kind, Kind::List), "{:?}", menu.options);
        assert_eq!((menu.options.len(), menu.cursor), (3, Some(0)), "{:?}", menu.options);
        let settings = " Settings\n\n \u{276f} Auto-compact        true\n   Show tips           true\n   Verbose output      false\n\n Enter to confirm \u{b7} Esc to exit\n";
        assert_eq!(find(settings).expect("a list").cursor, Some(0));
        // The same lines with no keys said under them are text, and two cursors are no list to choose from.
        assert_eq!(find(&models.replace(" Enter to confirm \u{b7} Esc to cancel\n", "")), None);
        assert_eq!(find(&models.replace("   Opus", " \u{276f} Opus")), None);
    }

    /// What Claude Code shows when it is idle: its prompt, and hints at the foot.
    const CLAUDE_STOPPED_NO_DIALOG: &str = "\
\u{276f} Run the shell command: sleep 60. Then say finished.
  Thought for 1s, ran 1 shell command
  \u{23bf}  Interrupted \u{b7} What should Claude do instead?
\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}
\u{276f}
\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}
  ? for shortcuts \u{b7} \u{2191}/\u{2193} to navigate history
";

    const CLAUDE_STOPPED: &str = "\
\u{276f} Run the shell command: sleep 60. Then say finished.
  \u{23bf}  Interrupted \u{b7} What should Claude do instead?
\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}
\u{276f}
\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}
  \u{23f8} manual mode on \u{b7} \u{2190} for agents
";

    #[test]
    fn a_notice_that_wants_a_choice_is_a_question_too() {
        let menu = find(CODEX_UPDATE).expect("a list");
        assert_eq!(menu.question.as_deref(), Some("Update available · 0.160.1 → 9.9.9"));
        assert_eq!(menu.options, ["Update now (runs `npm install -g @openai/codex`)", "Skip", "Skip until next version"]);
        assert_eq!(menu.cursor, Some(0));
        assert_eq!(answer(&menu, 1), [Press::Down, Press::Enter]);
    }

    /// What Claude Code 2.1.289 had on its screen when it asked to run a
    /// command (captured from a run of it): four options, the last of them "No".
    const CLAUDE_REAL: &str = "\
 ▐▛███▛█   Claude Code v2.1.289
▝▜██████▀  deepseek-v4.1-flash · API Usage Billing
 ▝▝   ▝▝   ~/cursio-claude-test

❯ Run this exact shell command and nothing else: echo hi > /tmp/work/perm-test2.txt

⏺ Writing hi to perm-test2.txt
  ⎿  $ echo hi > /tmp/work/perm-test2.txt

──────────────────────────────────────────────────────────────────────────────────────────────────────────────
 Bash command
 Tip: auto mode handles these prompts for you — choose \"switch to auto mode\" below
 Write hi to perm-test2.txt
╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌
 echo hi > /tmp/work/perm-test2.txt
╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌╌
 Do you want to proceed?
 ❯ 1. Yes
   2. Yes, and always allow access to /tmp/work from this project
   3. Yes, and switch to auto mode · auto mode handles these prompts for you
   4. No

 Esc to cancel · Tab to amend
";

    #[test]
    fn what_claude_code_really_asked_is_read_off_its_screen() {
        let menu = find(CLAUDE_REAL).expect("a list");
        assert_eq!(menu.kind, Kind::List);
        assert_eq!(menu.question.as_deref(), Some("Do you want to proceed?"));
        assert_eq!(menu.options.len(), 4);
        assert_eq!(menu.options[0], "Yes");
        assert_eq!(menu.options[3], "No");
        assert_eq!(menu.cursor, Some(0));
        assert_eq!(answer(&menu, 3), [Press::Down, Press::Down, Press::Down, Press::Enter]);
        // Once it was answered, and the agent went on, there is nothing to answer.
        let answered = format!("{CLAUDE_REAL}\n⏺ Done\n  line\n  line\n  line\n  line\n  line\n  line\n  line\n");
        assert_eq!(find(&answered), None);
    }

    #[test]
    fn what_codex_really_asked_is_read_off_its_screen() {
        let menu = find(CODEX_REAL).expect("a list");
        assert_eq!(menu.kind, Kind::List);
        assert_eq!(menu.question.as_deref(), Some("Would you like to run the following command?"));
        assert_eq!(menu.options.len(), 3);
        assert_eq!(menu.options[0], "Yes, proceed (y)");
        assert_eq!(menu.options[2], "No, and tell Codex what to do differently (esc)");
        assert_eq!(menu.cursor, Some(0));
        assert_eq!(answer(&menu, 2), [Press::Down, Press::Down, Press::Enter]);
        // Where nothing asks at the beginning of a paragraph, the question is the paragraph whose end asks, whole: this pin said the end of its
        // wrapped line alone (`exact command?`) until fix91 (b237), which was the fault and not a design.
        let wrapped = "  Reason: Do you approve running this\n  exact command?\n\n› 1. Yes\n  2. No\n";
        assert_eq!(find(wrapped).unwrap().question.as_deref(), Some("Reason: Do you approve running this exact command?"));
    }

    #[test]
    fn a_boxed_dialog_is_read_through_its_walls() {
        let menu = find(CLAUDE_BOXED).expect("a list");
        assert_eq!(menu.kind, Kind::List);
        assert_eq!(menu.question.as_deref(), Some("Do you want to proceed?"));
        assert_eq!(
            menu.options,
            [
                "Yes",
                "Yes, and don't ask again for cargo commands",
                "No, and tell Claude what to do differently (esc)",
            ]
        );
        assert_eq!(menu.cursor, Some(0));
    }

    #[test]
    fn a_plain_dialog_is_read_the_same() {
        let menu = find(CLAUDE_PLAIN).expect("a list");
        assert_eq!(menu.question.as_deref(), Some("Do you want to proceed?"));
        assert_eq!(menu.options.len(), 3);
        assert_eq!(menu.cursor, Some(0));
    }

    #[test]
    fn another_cursor_glyph_and_a_cursor_that_has_moved() {
        let menu = find(CODEX).expect("a list");
        assert_eq!(menu.question.as_deref(), Some("Would you like to run the following command?"));
        assert_eq!(menu.options[0], "Yes, proceed (y)");
        assert_eq!(menu.cursor, Some(0));

        let moved = CLAUDE_PLAIN.replace("❯ 1.", "  1.").replace("  2. Yes", "❯ 2. Yes");
        assert_eq!(find(&moved).expect("a list").cursor, Some(1));
    }

    #[test]
    fn the_keys_that_answer_follow_the_cursor() {
        let menu = find(CLAUDE_PLAIN).unwrap();
        assert_eq!(answer(&menu, 0), [Press::Enter]);
        assert_eq!(answer(&menu, 2), [Press::Down, Press::Down, Press::Enter]);
        let moved = Menu { cursor: Some(2), ..menu.clone() };
        assert_eq!(answer(&moved, 0), [Press::Up, Press::Up, Press::Enter]);
        assert_eq!(answer(&moved, 2), [Press::Enter]);
        // An answer beyond the list is the last option.
        assert_eq!(answer(&menu, 9), answer(&menu, 2));
    }

    #[test]
    fn a_list_whose_cursor_is_not_shown_is_answered_by_number() {
        let screen = "\
 Which one?
   1. First
   2. Second

 Enter to select · ↑/↓ to navigate
";
        let menu = find(screen).expect("a list");
        assert_eq!(menu.cursor, None);
        assert_eq!(answer(&menu, 1), [Press::Text("2".to_string())]);
    }

    #[test]
    fn what_a_thread_offers_is_answered_by_name_and_no_key_is_typed_for_it() {
        for kind in [Kind::Offered, Kind::OfferedOrWords] {
            let menu = Menu { kind, question: Some("Which?".into()), options: vec!["A".into(), "B".into()], cursor: None, more: false };
            for option in [0, 1, 9] {
                assert!(answer(&menu, option).is_empty(), "{kind:?} {option}: a Thread has no screen to type into");
            }
            assert_eq!(choice_of(&menu, "2"), Some(1), "{kind:?}: a number still picks by place");
            assert_eq!(choice_of(&menu, "3"), None, "{kind:?}: and a number past the choices picks nothing");
            assert_eq!(choice_of(&menu, "y"), None, "{kind:?}: a letter is no answer to it");
        }
    }

    #[test]
    fn a_numbered_list_in_an_answer_is_not_a_question() {
        let screen = "\
Here is what I would do:
  1. Read the file
  2. Change the function
  3. Run the tests

> ";
        assert_eq!(find(screen), None);
        // Nor is one that is a single line, or does not count from one.
        assert_eq!(find("❯ 1. Only\n"), None);
        assert_eq!(find("  2. Two\n  3. Three\n  Enter to select\n"), None);
    }

    #[test]
    fn a_list_that_was_answered_and_has_scrolled_up_is_gone() {
        let mut screen = String::from(CLAUDE_PLAIN);
        for line in 0..12 {
            screen.push_str(&format!("output line {line}\n"));
        }
        assert_eq!(find(&screen), None);
    }

    #[test]
    fn the_last_list_on_the_screen_is_the_one() {
        let screen = "\
 Earlier:
 ❯ 1. Old
   2. Older

 Now?
 ❯ 1. New
   2. Newer
";
        let menu = find(screen).unwrap();
        assert_eq!(menu.options, ["New", "Newer"]);
        assert_eq!(menu.question.as_deref(), Some("Now?"));
    }

    #[test]
    fn a_description_may_stand_under_an_option() {
        let screen = "\
 Which database?
 ❯ 1. Postgres
      Robust and boring
   2. SQLite
      Small, and in a file
   3. Other
";
        let menu = find(screen).unwrap();
        assert_eq!(menu.options, ["Postgres", "SQLite", "Other"]);
    }

    #[test]
    fn numbers_that_run_into_words_are_not_options() {
        assert_eq!(option("3.14 is pi"), None);
        assert_eq!(option("1.5x faster"), None);
        assert_eq!(option("12) twelve"), Some((12, "twelve".to_string(), false)));
        assert_eq!(option("123. too many digits"), None);
        assert_eq!(option("› 2. Second"), Some((2, "Second".to_string(), true)));
    }

    #[test]
    fn a_yes_or_no_wants_a_letter() {
        let menu = find("Reading package lists...\nContinue? [Y/n] ").expect("a question");
        assert_eq!(menu.kind, Kind::YesNo);
        assert_eq!(menu.question.as_deref(), Some("Continue? [Y/n]"));
        assert_eq!(answer(&menu, 0), [Press::Text("y".into()), Press::Enter]);
        assert_eq!(answer(&menu, 1), [Press::Text("n".into()), Press::Enter]);
        assert!(find("Overwrite the file (yes/no)?\n").is_some());
        // Said in passing, it is not asked.
        assert_eq!(find("the flag [y/n] is for people\nand then more\nand more\nand more\n"), None);
        assert_eq!(find("$ ls\nfile\n"), None);
    }

    #[test]
    fn keys_have_bytes() {
        assert_eq!(Press::Escape.bytes(false), b"\x1b");
        assert_eq!(Press::Up.bytes(false), b"\x1b[A");
        assert_eq!(Press::Up.bytes(true), b"\x1bOA");
        assert_eq!(Press::Down.bytes(false), b"\x1b[B");
        assert_eq!(Press::Down.bytes(true), b"\x1bOB");
        assert_eq!(Press::Right.bytes(false), b"\x1b[C");
        assert_eq!(Press::Right.bytes(true), b"\x1bOC");
        assert_eq!(Press::Left.bytes(false), b"\x1b[D");
        assert_eq!(Press::Left.bytes(true), b"\x1bOD");
        assert_eq!(Press::Enter.bytes(false), b"\r");
        assert_eq!(Press::Text("hi".into()).bytes(false), b"hi");
    }

    /// What OpenCode 1.2.20 had on its screen when it asked to run a command
    /// (captured from a run of it, the way `cursio read` shows it): the answers
    /// are buttons side by side, and which of them is picked is only in the
    /// color of its background. `picked` puts the marks that
    /// `snapshot::text_marked` puts, where the color is.
    const OPENCODE_REAL: &str = "
  \u{2503}
  \u{2503}  # ok
  \u{2503}

  \u{2503}                                                                                                        \u{2588}
  \u{2503}  FAKE:TOOL echo cursio-asks                                                                            \u{2588}
  \u{2503}                                                                                                        \u{2588}
                                                                                                           \u{2588}
     $ echo cursio-asks                                                                                    \u{2588}
                                                                                                           \u{2588}
     \u{25a3}  Build \u{b7} fake-1                                                                                     \u{2588}

  \u{2503}
  \u{2503}  \u{25b3} Permission required
  \u{2503}    # Runs the command
  \u{2503}
  \u{2503}  $ echo cursio-asks
  \u{2503}
  \u{2503}
  \u{2503}   Allow once   Allow always   Reject                       ctrl+f fullscreen  \u{21c6} select  enter confirm
  \u{2503}
";

    /// The same OpenCode, after \"Allow always\" was chosen: it asks again.
    const OPENCODE_ALWAYS: &str = "
  \u{2503}
  \u{2503}  \u{25b3} Always allow
  \u{2503}
  \u{2503}  This will allow the following patterns until OpenCode is restarted
  \u{2503}
  \u{2503}  - echo *
  \u{2503}
  \u{2503}
  \u{2503}   Confirm   Cancel                                                            \u{21c6} select  enter confirm
  \u{2503}
";

    /// `screen` as `snapshot::text_marked` gives it when `label` is the button
    /// that is painted as the picked one.
    fn picked(screen: &str, label: &str) -> String {
        let at = screen.rfind(label).expect("a button");
        format!("{}{}{label}{}{}", &screen[..at], PICKED.0, PICKED.1, &screen[at + label.len()..])
    }

    #[test]
    fn what_opencode_really_asked_is_read_off_its_screen() {
        let menu = find(&picked(OPENCODE_REAL, "Allow once")).expect("a row of buttons");
        assert_eq!(menu.kind, Kind::Row);
        assert_eq!(menu.question.as_deref(), Some("Permission required: $ echo cursio-asks"));
        assert_eq!(menu.options, ["Allow once", "Allow always", "Reject"]);
        assert_eq!(menu.cursor, Some(0));
        // Where the picked one is is told by the marks, not by the words.
        let menu = find(&picked(OPENCODE_REAL, "Reject")).expect("a row of buttons");
        assert_eq!(menu.options, ["Allow once", "Allow always", "Reject"]);
        assert_eq!(menu.cursor, Some(2));
        // The words alone do not say it.
        assert_eq!(find(OPENCODE_REAL), None);
    }

    #[test]
    fn what_opencode_asks_after_always_is_read_too() {
        for (label, cursor) in [("Confirm", 0), ("Cancel", 1)] {
            let menu = find(&picked(OPENCODE_ALWAYS, label)).expect("a row of buttons");
            assert_eq!(menu.kind, Kind::Row);
            assert_eq!(menu.question.as_deref(), Some("Always allow: - echo *"));
            assert_eq!(menu.options, ["Confirm", "Cancel"]);
            assert_eq!(menu.cursor, Some(cursor));
        }
    }

    #[test]
    fn a_row_of_buttons_is_moved_along_by_the_arrows_from_the_picked_one() {
        let from = |label: &str| find(&picked(OPENCODE_REAL, label)).expect("a row of buttons");
        let keys = |menu: &Menu, option: usize| answer(menu, option);
        let (first, middle, last) = (from("Allow once"), from("Allow always"), from("Reject"));
        assert_eq!(keys(&first, 0), [Press::Enter]);
        assert_eq!(keys(&first, 2), [Press::Right, Press::Right, Press::Enter]);
        assert_eq!(keys(&middle, 0), [Press::Left, Press::Enter]);
        assert_eq!(keys(&middle, 1), [Press::Enter]);
        assert_eq!(keys(&middle, 2), [Press::Right, Press::Enter]);
        assert_eq!(keys(&last, 0), [Press::Left, Press::Left, Press::Enter]);
        // Past the last is the last.
        assert_eq!(keys(&last, 9), [Press::Enter]);
        // Where to start unknown, no key: a guess would answer what was not meant.
        let lost = Menu { cursor: None, ..first };
        assert_eq!(answer(&lost, 1), []);
    }

    #[test]
    fn buttons_whose_keys_are_said_below_them_are_a_row_too() {
        // A narrow window: OpenCode puts the keys under the buttons.
        let screen = "
  \u{2503}  \u{25b3} Permission required
  \u{2503}  $ ls
  \u{2503}
  \u{2503}   Allow once   Allow always   Reject
  \u{2503}
  \u{2503}  \u{21c6} select  enter confirm
";
        let menu = find(&picked(screen, "Allow always")).expect("a row of buttons");
        assert_eq!(menu.options, ["Allow once", "Allow always", "Reject"]);
        assert_eq!(menu.cursor, Some(1));
    }

    #[test]
    fn a_row_of_tabs_is_not_a_question() {
        // The same look, and nothing that says one of them is to be chosen.
        let tabs = "
  \u{2503}
  \u{2503}  Files   Changes   Review
  \u{2503}  src/main.rs
";
        assert_eq!(find(&picked(tabs, "Changes")), None);
        // Nor is one far above what is on the screen now.
        let old = format!("{}{}", OPENCODE_ALWAYS, "\n  next line\n  and another\n  and one more\n  and more\n  and still more\n  the last of them\n  that is the end\n");
        assert_eq!(find(&picked(&old, "Cancel")), None);
    }

    #[test]
    fn a_hint_by_the_buttons_is_not_one_of_them() {
        let screen = "
  \u{2503}   Yes   No   enter confirm   esc cancel
";
        let menu = find(&picked(screen, "Yes")).expect("a row of buttons");
        assert_eq!(menu.options, ["Yes", "No"]);
        // Alone, it is not a row.
        let alone = "
  \u{2503}   Yes                                   enter confirm
";
        assert_eq!(find(&picked(alone, "Yes")), None);
    }

    #[test]
    fn marks_are_taken_out_of_what_is_not_a_row_of_buttons() {
        let marked = picked(CLAUDE_PLAIN, "cargo test");
        let menu = find(&marked).expect("a list");
        assert_eq!(menu.kind, Kind::List);
        assert_eq!(menu.options.len(), 3);
        assert!(menu.options.iter().all(|option| !option.contains(PICKED.0)));
        assert_eq!(plain(&marked).matches(PICKED.0).count(), 0);
    }

    /// What omp 18.6.1 drew when its agent asked two questions (captured from a run of it, in a terminal 100 columns
    /// wide, and cut to 62): the tabs, the question, the options with what each is for under it, and the keys at the foot.
    const OMP_ASK_FIRST: &str = "\
╭─ Ask ──────────────────────────────────────────────────────╮
│  Mode    Parts    Submit                                     │
│ How should the work be done?                                 │
├──────────────────────────────────────────────────────────────┤
│ ❯ ○ Review (Recommended)                                     │
│       Look at the last commits and say what is wrong         │
│   ○ Ship                                                     │
│       Cut a release, with the tests run first                │
│   ○ Wait                                                     │
│       Do nothing, until told                                 │
│   ○ Other (type your own)                                    │
├──────────────────────────────────────────────────────────────┤
│ ⏎ select · n note · ↑/↓ move · ⇥/←/→ · ⎋ cancel              │
╰──────────────────────────────────────────────────────────────╯
";

    /// The second of them, which may have many answers: boxes, with one ticked and the cursor on another.
    const OMP_ASK_BOXES: &str = "\
╭─ Ask ──────────────────────────────────────────────────────╮
│  Mode    Parts    Submit                                     │
│ Which parts should be checked?                               │
├──────────────────────────────────────────────────────────────┤
│   ☑ Tests                                                    │
│       cargo test, all of it                                  │
│ ❯ ☐ Lints                                                    │
│       clippy with warnings denied                            │
│   ☐ Docs                                                     │
│   ☐ Other (type your own)                                    │
│                                                              │
├──────────────────────────────────────────────────────────────┤
│ ␣ toggle · ⏎ next · ↑/↓ move · ⇥/←/→ · ⎋ cancel              │
╰──────────────────────────────────────────────────────────────╯
";

    /// The page after them, which sums up the answers.
    const OMP_ASK_REVIEW: &str = "\
╭─ Ask ──────────────────────────────────────────────────────╮
│  Mode    Parts    Submit                                     │
│ Review answers                                               │
├──────────────────────────────────────────────────────────────┤
│ 1. Mode: Ship                                                │
│ 2. Parts: Tests, Lints                                       │
│                                                              │
│ ❯ Submit                                                     │
│                                                              │
├──────────────────────────────────────────────────────────────┤
│ ⏎ submit · ↑/↓ scroll · ⎋ cancel                             │
╰──────────────────────────────────────────────────────────────╯
";

    /// A question that is the only one: no tabs, and Enter sends it.
    const OMP_ASK_ONE: &str = "\
╭─ Ask ──────────────────────────────────────────────────────╮
│ Which database?                                              │
├──────────────────────────────────────────────────────────────┤
│   ○ Postgres                                                 │
│ ❯ ○ SQLite                                                   │
│   ○ Other (type your own)                                    │
├──────────────────────────────────────────────────────────────┤
│ ⏎ select · n note · ↑/↓ move · ⎋ cancel                      │
╰──────────────────────────────────────────────────────────────╯
";

    /// `screen` as `snapshot::text_marked` gives it when `label` is the tab that is painted as the open one: the first
    /// place that says it is the tab, and not what is said further down.
    fn tab(screen: &str, label: &str) -> String {
        let at = screen.find(label).expect("a tab");
        format!("{}{}{label}{}{}", &screen[..at], PICKED.0, PICKED.1, &screen[at + label.len()..])
    }

    /// The same, as the set of icons of a font draws its marks (as it does in Cursio, which has the font).
    fn nerd(screen: &str) -> String {
        screen.replace('❯', "\u{f054}").replace('○', "\u{f10c}").replace('☑', "\u{f14a}").replace('☐', "\u{f096}")
    }

    #[test]
    fn the_question_omp_asks_in_its_own_dialog_is_read_off_its_screen() {
        for screen in [OMP_ASK_FIRST.to_string(), nerd(OMP_ASK_FIRST)] {
            // With the way the open tab is painted, which says that it is the first of two.
            let menu = find(&tab(&screen, "Mode")).expect("the dialog");
            assert_eq!(menu.kind, Kind::List);
            assert_eq!(menu.question.as_deref(), Some("How should the work be done? (1/2)"));
            assert_eq!(menu.options, ["Review (Recommended)", "Ship", "Wait", "Other (type your own)"]);
            assert_eq!(menu.cursor, Some(0));
            assert!(menu.more);
            // Without it, the same, but for how far it has come.
            let plainly = find(&screen).expect("the dialog");
            assert_eq!(plainly.question.as_deref(), Some("How should the work be done?"));
            assert_eq!(plainly.options, menu.options);
            assert!(plainly.more);
            // Enter takes the option the cursor is on, and the arrows move it.
            assert_eq!(answer(&menu, 0), [Press::Enter]);
            assert_eq!(answer(&menu, 2), [Press::Down, Press::Down, Press::Enter]);
        }
    }

    #[test]
    fn the_cursor_that_has_moved_in_omps_dialog_is_followed() {
        let moved = OMP_ASK_FIRST.replace("│ ❯ ○ Review", "│   ○ Review").replace("│   ○ Wait", "│ ❯ ○ Wait");
        let menu = find(&tab(&moved, "Mode")).expect("the dialog");
        assert_eq!(menu.cursor, Some(2));
        assert_eq!(answer(&menu, 0), [Press::Up, Press::Up, Press::Enter]);
        assert_eq!(answer(&menu, 3), [Press::Down, Press::Enter]);
        // Two cursors, or none, is not a dialog that can be answered.
        assert_eq!(find(&OMP_ASK_FIRST.replace("│   ○ Ship", "│ ❯ ○ Ship")), None);
        assert_eq!(find(&OMP_ASK_FIRST.replace("│ ❯ ○ Review", "│   ○ Review")), None);
    }

    #[test]
    fn omps_boxes_are_ticked_with_the_space_bar_and_ended_with_enter() {
        for screen in [OMP_ASK_BOXES.to_string(), nerd(OMP_ASK_BOXES)] {
            let menu = find(&tab(&screen, "Parts")).expect("the dialog");
            assert_eq!(menu.kind, Kind::Boxes);
            assert_eq!(menu.question.as_deref(), Some("Which parts should be checked? (2/2)"));
            assert_eq!(menu.options, ["[x] Tests", "[ ] Lints", "[ ] Docs", "[ ] Other (type your own)", "Next"]);
            assert_eq!(menu.cursor, Some(1));
            assert!(menu.more);
            // The cursor is on Lints: Space ticks it where it is, and from there Docs is a step down, and Tests a step up.
            assert_eq!(answer(&menu, 1), [Press::Text(" ".into())]);
            assert_eq!(answer(&menu, 2), [Press::Down, Press::Text(" ".into())]);
            assert_eq!(answer(&menu, 0), [Press::Up, Press::Text(" ".into())]);
            // What says that is all is not a box: Enter, wherever the cursor is.
            assert_eq!(answer(&menu, 4), [Press::Enter]);
            // Not knowing where the cursor is, nothing is ticked by a guess; ending it is still Enter.
            let lost = Menu { cursor: None, ..menu };
            assert_eq!(answer(&lost, 2), []);
            assert_eq!(answer(&lost, 4), [Press::Enter]);
        }
        // Of one question that is the only one there is nothing after it: it is sent.
        let alone = OMP_ASK_BOXES
            .replace("│  Mode    Parts    Submit    ", "│  Parts    Submit                  ")
            .replace("⏎ next", "⏎ submit");
        let menu = find(&alone).expect("the dialog");
        assert_eq!((menu.kind, menu.options.last().map(String::as_str), menu.more), (Kind::Boxes, Some("Send"), false));
    }

    #[test]
    fn the_page_that_sums_up_omps_answers_is_submitted_or_given_up() {
        for screen in [OMP_ASK_REVIEW.to_string(), nerd(OMP_ASK_REVIEW)] {
            let menu = find(&tab(&screen, "Submit")).expect("the dialog");
            assert_eq!(menu.kind, Kind::Confirm);
            assert_eq!(menu.question.as_deref(), Some("Review answers: Mode: Ship; Parts: Tests, Lints"));
            assert_eq!(menu.options, ["Submit", "Cancel"]);
            assert!(!menu.more);
            assert_eq!(answer(&menu, 0), [Press::Enter]);
            assert_eq!(answer(&menu, 1), [Press::Escape]);
        }
        // Its numbered lines are not a list that is answered by number.
        assert_eq!(find(OMP_ASK_REVIEW).map(|menu| menu.kind), Some(Kind::Confirm));
    }

    #[test]
    fn a_question_omp_asks_alone_has_nothing_after_it() {
        let menu = find(OMP_ASK_ONE).expect("the dialog");
        assert_eq!((menu.kind, menu.cursor, menu.more), (Kind::List, Some(1), false));
        assert_eq!(menu.question.as_deref(), Some("Which database?"));
        assert_eq!(menu.options, ["Postgres", "SQLite", "Other (type your own)"]);
        assert_eq!(answer(&menu, 0), [Press::Up, Press::Enter]);
    }

    #[test]
    fn omps_dialog_that_has_been_answered_is_gone() {
        let more = "\n done\n line\n line\n line\n line\n";
        assert_eq!(find(&format!("{OMP_ASK_FIRST}{more}")), None);
        // Its hint and its box, with nothing to choose from, are not a question either.
        assert_eq!(find("╭─ Ask ─────╮\n│ Which?       │\n├──────────────┤\n│ ⏎ select · ↑/↓ move · ⎋ cancel │\n╰──────────────╯\n"), None);
    }

    #[test]
    fn the_boxes_of_a_list_and_the_questions_that_go_on_leave_it_open() {
        let boxes = find(&tab(OMP_ASK_BOXES, "Parts")).expect("the dialog");
        // A box that is ticked, and the one that goes on to the next question: the card stays.
        assert!(leaves_it_open(&boxes, 1));
        assert!(leaves_it_open(&boxes, 4));
        let first = find(&tab(OMP_ASK_FIRST, "Mode")).expect("the dialog");
        assert!(leaves_it_open(&first, 2));
        // The last page, and a question that is alone: answering ends it.
        let review = find(OMP_ASK_REVIEW).expect("the dialog");
        assert!(!leaves_it_open(&review, 0));
        assert!(!leaves_it_open(&find(OMP_ASK_ONE).expect("the dialog"), 0));
        // Unless the answer is the row that opens a box to type one's own in: the card goes on to show that box.
        assert!(leaves_it_open(&find(OMP_ASK_ONE).expect("the dialog"), 2));
        // A form that another program prints says how far it has come at the end of its question.
        let form = |at: &str| format!(" Which parts? {at}\n ❯ 1. [ ] Tests\n   2. [ ] Lints\n   3. Send\n\n ↑/↓ to move · enter to select\n");
        let (one, two) = (find(&form("(1/2)")).expect("a list"), find(&form("(2/2)")).expect("a list"));
        assert!(leaves_it_open(&one, 2) && !leaves_it_open(&two, 2));
        // A row that ticks something leaves it open even on the last.
        assert!(leaves_it_open(&two, 0));
    }

    #[test]
    fn a_row_that_ticks_something_says_whether_it_is_ticked() {
        assert_eq!(tick("[ ] Tests"), Some((false, "Tests")));
        assert_eq!(tick("[x] Tests"), Some((true, "Tests")));
        assert_eq!(tick("[X]  Tests"), Some((true, "Tests")));
        assert_eq!(tick("[\u{2713}] Tests"), Some((true, "Tests")));
        assert_eq!(tick("Tests"), None);
        assert_eq!(tick("[1] Tests"), None);
        assert_eq!(tick("[ Tests"), None);
    }

    #[test]
    fn what_an_agent_said_of_its_question_is_not_said_twice() {
        // omp tells its question when it asks it, and the screen counts it among the questions of the form.
        assert!(says_the_question("How should the work be done?", "How should the work be done? (1/2)"));
        assert!(says_the_question("How should the work be done?", "How should the work be done?"));
        assert!(says_the_question("how should the work be done?", "How should the work be done? (2/2)"));
        assert!(says_the_question("Question: Which parts?", "Which parts? (2/2)"));
        // A word about something else is a word of its own.
        assert!(!says_the_question("Wants to use Bash", "Do you want to proceed?"));
        assert!(!says_the_question("", "Which?"));
        assert!(!says_the_question("Which?", ""));
        // A count is a count only when it is two numbers.
        assert!(!says_the_question("Which parts? (a/b)", "Which? (1/2)"));
    }

    #[test]
    fn a_question_that_counts_itself_is_the_question_of_the_list_below_it() {
        // What was answered of a form stands right above the next question, with no line between them.
        let screen = "\
✓ What to work on?: Ship it
Which parts? (2/2)
❯ 1. [ ] Docs
  2. [ ] Tests
  3. [ ] Other (type your own)…
  4. Send
↑/↓ to select · Enter marks or unmarks · the last row sends · Esc to cancel";
        let menu = find(screen).expect("a list is asked");
        assert_eq!(menu.question.as_deref(), Some("Which parts? (2/2)"));
        assert!(!menu.more);
        assert!(leaves_it_open(&menu, 0) && !leaves_it_open(&menu, 3));
        assert!(asks("Which parts? (2/2)") && asks("Which parts?") && asks("Which parts?  "));
        assert!(!asks("Which parts (2/2)") && !asks("Ship it") && !asks("Which parts? (a/b)"));
    }

    /// omp's prompt for an answer of the user's own, as it is drawn (recorded with omp 18.6 in a terminal).
    const OMP_CUSTOM: &str = "\
 Update Available
 New version 18.9.0 is available. Run: omp update
────────────────────────────────────────────────────────────────────────────────────────────────────
╭─ Custom answer: How should the work be done? ────────────────────────────────────────────────────╮
│                                                                                                  │
│ >                                                                                                │
│                                                                                                  │
│ ⏎ or ⌃Q submit  ⎋ cancel  ⌃G external editor                                                     │
│                                                                                                  │
╰──────────────────────────────────────────────────────────────────────────────────────────────────╯
";

    #[test]
    fn omps_prompt_for_an_answer_of_the_users_own_is_a_text_to_type() {
        let menu = find(OMP_CUSTOM).expect("the prompt is read");
        assert_eq!(menu.kind, Kind::Text);
        assert_eq!(menu.question.as_deref(), Some("How should the work be done?"));
        assert_eq!(menu.options, ["Back to the choices"]);
        // What is typed does not change what it is, and the way back is Escape, which the list answers.
        let typed = OMP_CUSTOM.replace("│ >    ", "│ > do it all, twice");
        assert_eq!(find(&typed).map(|menu| menu.kind), Some(Kind::Text));
        assert_eq!(answer(&menu, 0), vec![Press::Escape]);
        assert!(menu.more, "the card stays, for the list that is there again");
        // The list that it came from is the list that it goes back to, and it is not taken for this.
        assert_eq!(find(OMP_ASK_ONE).map(|menu| menu.kind), Some(Kind::List));
    }

    #[test]
    fn a_custom_answer_that_is_only_said_is_not_a_prompt() {
        // In the words of a program, not in the edge of a box with a field in it.
        assert_eq!(find("Custom answer: How should it be done?\nthat is what omp calls it\n").map(|menu| menu.kind), None);
        // A box that has the title and no field and keys is something else.
        let no_field = "╭─ Custom answer: Which? ──────╮\n│ nothing here                 │\n╰──────────────────────────────╯\n";
        assert_eq!(find(no_field).map(|menu| menu.kind), None);
        // One that was given up and has been scrolled away from is not asked any more.
        let old = format!("{OMP_CUSTOM}{}", "output\nmore output\nand more\nand the last of it\n");
        assert_eq!(find(&old).map(|menu| menu.kind), None);
    }

    /// `screen` as a pane that is `width` columns wide shows it. The agents wrap their own words to the width of the pane: a line that is longer is
    /// broken at a space, and what is left goes on the next line at the same indent. What has no space to break at (a rule) is cut where the pane
    /// ends, as a terminal does.
    fn wrapped_at(screen: &str, width: usize) -> String {
        let mut out = String::new();
        for line in screen.lines() {
            let indent = line.chars().take_while(|ch| *ch == ' ').count();
            assert!(indent < width, "a pane that is narrower than the indent of a line is not one");
            let mut rest: Vec<char> = line.trim_end().chars().collect();
            while rest.len() > width {
                let at = rest[..=width].iter().rposition(|ch| *ch == ' ').filter(|at| *at > indent).unwrap_or(width);
                out.extend(&rest[..at]);
                out.push('\n');
                let tail: String = rest[at..].iter().collect();
                rest = " ".repeat(indent).chars().chain(tail.trim_start().chars()).collect();
            }
            out.extend(&rest);
            out.push('\n');
        }
        out
    }

    /// What the stand-in agent of the README's pictures (`fakeagent5/docs_agent.py`) has on its screen when it plays Codex: the stand-in breaks the
    /// question itself, after "run the", and it does so right under the line of what it did, with no blank line between.
    const CODEX_STAND_IN: &str = "\
 >_ codex
 ~/projects/alpha

• Plan
  1. reproduce the crash
  2. run the suite
• Edit src/rows.rs (+9 -2)
  Would you like to run the
  following command?

  $ cargo test --lib

› 1. Yes, proceed (y)
  2. Yes, and do not ask again (a)
  3. No, tell Codex what to do

  enter to confirm, esc to cancel
";

    #[test]
    fn a_question_that_wraps_over_two_or_three_lines_comes_out_whole_from_codex() {
        let whole = Some("Would you like to run the following command?");
        // The premise: at 38 columns the question breaks after "following".
        assert!(wrapped_at(CODEX, 38).contains("Would you like to run the following\ncommand?\n"));
        for width in [38, 60] {
            for (name, screen) in [("CODEX", CODEX), ("CODEX_REAL", CODEX_REAL)] {
                let pane = wrapped_at(screen, width);
                let menu = find(&pane).unwrap_or_else(|| panic!("{name} at {width} columns is a list:\n{pane}"));
                assert_eq!(menu.question.as_deref(), whole, "{name} at {width} columns:\n{pane}");
                assert_eq!((menu.options.len(), menu.cursor), (3, Some(0)), "{name} at {width} columns");
            }
        }
        // Every width from the narrowest at which the list can still be read (the options themselves wrap over more lines than `list` takes
        // between two) to the widest of a captured screen: where the question wraps over two lines and over three, and where the reason, which
        // asks too, wraps. `CODEX_REAL` has the question 16 lines above the list at 24 columns, which `ABOVE` does not reach, so it starts at 28.
        for (name, screen, narrowest) in [("CODEX", CODEX, 17), ("CODEX_REAL", CODEX_REAL, 28), ("CODEX_STAND_IN", CODEX_STAND_IN, 12)] {
            for width in narrowest..=100 {
                let pane = wrapped_at(screen, width);
                let menu = find(&pane).unwrap_or_else(|| panic!("{name} at {width} columns is a list:\n{pane}"));
                assert_eq!(menu.question.as_deref(), whole, "{name} at {width} columns:\n{pane}");
            }
        }
    }

    #[test]
    fn the_stand_in_agents_question_is_whole_and_leaves_out_the_line_of_what_it_did() {
        let menu = find(CODEX_STAND_IN).expect("a list");
        assert_eq!(menu.question.as_deref(), Some("Would you like to run the following command?"));
        assert_eq!((menu.options.len(), menu.cursor), (3, Some(0)));
        assert_eq!(answer(&menu, 1), [Press::Down, Press::Enter]);
    }

    #[test]
    fn a_question_of_claude_code_that_wraps_comes_out_whole_in_a_narrow_pane() {
        let whole = Some("Do you want to proceed?");
        for (name, screen) in [("CLAUDE_PLAIN", CLAUDE_PLAIN), ("CLAUDE_REAL", CLAUDE_REAL)] {
            // Wide enough for the question to be one line: as it was.
            for width in [38, 60] {
                let pane = wrapped_at(screen, width);
                assert_eq!(find(&pane).expect("a list").question.as_deref(), whole, "{name} at {width} columns");
            }
            // Narrow enough for it to wrap, after "want to", down to where the options wrap over more lines than `list` takes between two.
            assert!(wrapped_at(screen, 20).contains(" Do you want to\n proceed?\n"), "{name}");
            for width in if name == "CLAUDE_PLAIN" { 14..=23 } else { 19..=23 } {
                let pane = wrapped_at(screen, width);
                let menu = find(&pane).unwrap_or_else(|| panic!("{name} at {width} columns is a list:\n{pane}"));
                assert_eq!(menu.question.as_deref(), whole, "{name} at {width} columns:\n{pane}");
                assert_eq!(menu.cursor, Some(0), "{name} at {width} columns");
            }
        }
        // A longer question, as Claude Code words one for a fetch, breaks at 38 columns after "fetch".
        let fetch = wrapped_at(" Do you want to allow Claude to fetch content from github.com?\n ❯ 1. Yes\n   2. No\n", 38);
        assert!(fetch.contains(" Do you want to allow Claude to fetch\n content from github.com?\n"));
        assert_eq!(find(&fetch).expect("a list").question.as_deref(), Some("Do you want to allow Claude to fetch content from github.com?"));
        // The box that Claude Code draws around its dialog is not part of what is said, nor of the indent.
        let boxed = "\
╭────────────────────╮
│ Bash command       │
│                    │
│   cargo test       │
│                    │
│ Do you want to     │
│ proceed?           │
│ ❯ 1. Yes           │
│   2. No            │
╰────────────────────╯
";
        assert_eq!(find(boxed).expect("a list").question.as_deref(), whole);
    }

    #[test]
    fn of_two_paragraphs_that_ask_the_one_that_is_not_a_note_is_the_question() {
        let said = |text: &str| Some(text.to_string());
        // Nothing but the reason asks: it is the question, whole (it was its last line alone).
        let only = "  Reason: Do you approve running this\n  exact command?\n\n› 1. Yes\n  2. No\n";
        assert_eq!(find(only).unwrap().question, said("Reason: Do you approve running this exact command?"));
        // Where the reason is nearer to the list, and both wrap: the question is the one that is no note.
        let both = "  Would you like to run the\n  following command?\n\n  Reason: Do you approve running\n  this exact command?\n\n  $ ls\n\n› 1. Yes\n  2. No\n";
        assert_eq!(find(both).unwrap().question, said("Would you like to run the following command?"));
        // Two that are no notes: the nearer, as it always was (what an agent asked a moment ago is not what the dialog asks).
        let two = "  Which database does the\n  service use?\n\n  Would you like to run the\n  following command?\n\n  $ psql\n\n› 1. Yes\n  2. No\n";
        assert_eq!(find(two).unwrap().question, said("Would you like to run the following command?"));
        // A question that begins a paragraph is taken before any that wraps, in a wide pane as it was.
        let wide = "  Reason: Do you approve running this\n  exact command?\n\n  Run it?\n\n› 1. Yes\n  2. No\n";
        assert_eq!(find(wide).unwrap().question, said("Run it?"));
    }

    #[test]
    fn a_line_is_joined_to_the_one_above_only_where_it_goes_on_the_same_sentence() {
        let asked = |above: &str, last: &str| find(&format!("{above}\n{last}\n❯ 1. Yes\n  2. No\n")).expect("a list").question;
        let said = |text: &str| Some(text.to_string());
        // The same indent, nothing between, no end of a sentence above: one question, over two lines and over three.
        assert_eq!(asked("  Do you want to run the", "  following command?"), said("Do you want to run the following command?"));
        assert_eq!(asked("  Do you want to\n  run the following", "  command?"), said("Do you want to run the following command?"));
        // The walls of a box are not part of the indent.
        assert_eq!(asked("│ Do you want to run the │", "│ following command?     │"), said("Do you want to run the following command?"));
        // Another indent: not the same paragraph.
        assert_eq!(asked("Do you want to run the", "  following command?"), said("following command?"));
        assert_eq!(asked("    Do you want to run the", "  following command?"), said("following command?"));
        // What ends a sentence, a question or a label is not the beginning of this line.
        assert_eq!(asked("  Nothing was changed.", "  then run it?"), said("then run it?"));
        assert_eq!(asked("  Nothing was changed!", "  then run it?"), said("then run it?"));
        assert_eq!(asked("  Reason:", "  because it writes?"), said("because it writes?"));
        // What begins an item of its own: a bullet, a number, a prompt sign, the cursor of a list.
        for item in [
            "  • Edit src/rows.rs (+9 -2)",
            "  - Edit src/rows.rs",
            "  * Edit src/rows.rs",
            "  1. Edit src/rows.rs",
            "  2) Edit src/rows.rs",
            "  › Edit src/rows.rs",
            "  ❯ Edit src/rows.rs",
            "  > Edit src/rows.rs",
        ] {
            assert_eq!(asked(item, "  and then run it?"), said("and then run it?"), "{item}");
        }
        // A word that begins with a dash is a word, and not a bullet.
        assert_eq!(asked("  Run cargo test with", "  --release now?"), said("Run cargo test with --release now?"));
        // A title right above a question that begins a sentence of its own is a title.
        assert_eq!(asked(" Bash command", " Do you want to proceed?"), said("Do you want to proceed?"));
        assert_eq!(asked("  Warning: this overwrites the file", "  Continue?"), said("Continue?"));
        // A rule, or a blank line, between.
        assert_eq!(asked("  ────────────────", "  following command?"), said("following command?"));
        assert_eq!(asked("  Do you want to run the\n", "  following command?"), said("following command?"));
    }

    #[test]
    fn a_wrapped_question_is_put_together_within_bounds_whatever_the_screen_holds() {
        let list = "\n❯ 1. Yes\n  2. No\n";
        let asked = |screen: &str| find(&format!("{screen}{list}")).expect("a list").question;
        // A line of 400 characters above its end: joined they are more than a question can be, and only the end is.
        let long = "word ".repeat(80);
        assert_eq!(asked(&format!("  {}\n  and the end?\n", long.trim_end())).as_deref(), Some("and the end?"));
        // Lines of 120 characters: as many as keep it within 400 characters, the ones nearest to the end.
        let rows: Vec<String> = (1..=5).map(|n| format!("  l{n}{}", "x".repeat(118))).collect();
        let question = asked(&format!("{}\n  and the end?\n", rows.join("\n"))).expect("a question");
        assert_eq!(question.chars().count(), 12 + 3 * 121);
        assert!(question.starts_with("l3x") && question.ends_with(" and the end?"));
        // A screen of 14 lines that wrap: the last six.
        let lines: Vec<String> = (1..=14).map(|n| format!("  line{n:02} of one sentence{}", if n == 14 { "?" } else { "" })).collect();
        let question = asked(&format!("{}\n", lines.join("\n"))).expect("a question");
        let last_six: Vec<String> = (9..=14).map(|n| format!("line{n:02} of one sentence")).collect();
        assert_eq!(question, format!("{}?", last_six.join(" ")));
        // A line that is only a question mark goes on the line above, and one that has nothing above it is the question.
        assert_eq!(asked("  Run it\n  ?\n").as_deref(), Some("Run it ?"));
        assert_eq!(asked("  ?\n").as_deref(), Some("?"));
        // A question mark in the middle of a word asks nothing: what stands together right above the list is the title.
        assert_eq!(asked("  Which one?or none\n").as_deref(), Some("Which one?or none"));
        // Nothing but empty lines and rules above the list: nothing is asked.
        assert_eq!(asked("   \n  ────\n   \n"), None);
        // Whatever a stranger wrote, as the end of the question, as the line above it, and as both, in letters of every size.
        for (name, text) in crate::testkit::hostile::texts() {
            for screen in [format!("  start of it\n  {text}?\n"), format!("  {text}\n  end of it?\n"), format!("  {text}\n  {text}?\n"), format!("{text}?\n")] {
                let Some(menu) = find(&format!("{screen}{list}")) else { continue };
                let question = menu.question.unwrap_or_default();
                let whole_line = screen.lines().any(|line| inside(line) == question);
                assert!(question.chars().count() <= 400 || whole_line, "{name}: {} characters over {screen:?}", question.chars().count());
            }
        }
    }

    /// Codex asks a question in the words of Grok's, with numbered offers: that is a list, and the reader of the question of trust takes only what no other reader does.
    #[test]
    fn a_question_of_trust_with_numbered_offers_stays_a_list_and_one_with_offers_by_a_letter_is_read_apart() {
        let numbered = "> You are running Codex in /work/app\n\n  Do you trust the contents of this directory? Working with untrusted contents comes with higher risk of prompt injection.\n\n› 1. Yes, continue\n  2. No, quit\n\n  Press enter to continue\n";
        let menu = find(numbered).expect("a numbered list");
        assert_eq!(menu.kind, Kind::List);
        assert_eq!((menu.options.as_slice(), menu.cursor), (&["Yes, continue".to_string(), "No, quit".to_string()][..], Some(0)));
        let lettered = include_str!("vendors/fixtures/grok_trust_first.txt");
        let menu = find(lettered).expect("the offers that a letter at the end of the row chooses");
        assert_eq!((menu.kind, menu.cursor), (Kind::Row, None));
        // The words of the question alone make no menu: with no offer under it there is nothing to choose from.
        assert_eq!(find("  Do you trust the contents of this directory?\n\n  /work/app\n"), None);
    }

    /// Gemini CLI's start screen has four numbered tips over the box, and while a turn runs its line of work says `esc to cancel, 0s`. Those words say how to stop the turn,
    /// so the tips are not a question that waits for a choice (a Manager's input would be refused, and a person's words not sent, for as long as the tips are on the screen).
    #[test]
    fn the_numbered_tips_of_gemini_over_its_line_of_a_turn_at_work_are_no_question() {
        let at_work = "\n Gemini CLI v0.68.0\n\n Tips for getting started:\n 1. Create GEMINI.md files to customize your interactions\n 2. /help for more information\n 3. Ask coding questions, edit code or run commands\n 4. Be specific for the best results\n\n > Reply with the single word PONG and nothing else.\n ⠋ Thinking... (esc to cancel, 0s)       ? for shortcuts\n ──────────────────────────────────────────\n Shift+Tab to accept edits\n >   Type your message or @path/to/file\n workspace (/directory)       sandbox       /model\n /work/app       no sandbox       gemini-2.5-flash\n";
        assert_eq!(find(at_work), None);
        // A list with no cursor that is chosen from by the way the footer says (a plain `Esc to cancel` among the keys) is still a question.
        let dialog = "\n Which one?\n 1. Keep it\n 2. Drop it\n\n Enter to confirm · Esc to cancel\n";
        assert!(find(dialog).is_some(), "a list that says how to confirm it is a question");
        let only_cancel = "\n Which one?\n 1. Keep it\n 2. Drop it\n\n Esc to cancel\n";
        assert!(find(only_cancel).is_some(), "a dialog that says only how to leave it is still a dialog");
        // The same words with the seconds counted say that something works.
        assert_eq!(find("\n Which one?\n 1. Keep it\n 2. Drop it\n\n ⠋ Working (esc to cancel, 3s)\n"), None);
    }

    /// Cursor Agent stops at a screen titled `Workspace Trust Required` (seen on a real run); its offers are drawn here with the key in brackets, a shape written for them and not yet seen.
    /// The pane waits for the person, and no key of Cursio's is made for either offer.
    #[test]
    fn the_question_of_trust_of_cursor_agent_with_the_keys_of_its_offers_in_brackets_is_a_row_that_no_key_answers() {
        let screen = "\n Workspace Trust Required\n\n Cursor Agent can execute code and access files in this directory.\n\n [a] Trust this workspace\n [q] Quit\n";
        let menu = find(screen).expect("the offers that a key in brackets chooses");
        assert_eq!((menu.kind, menu.cursor), (Kind::Row, None));
        assert_eq!(menu.question.as_deref(), Some("Workspace Trust Required"));
        assert_eq!(menu.options, ["Trust this workspace", "Quit"]);
        for option in 0..menu.options.len() {
            assert!(answer(&menu, option).is_empty(), "the trust of a folder is the person's to give: no key for option {option}");
        }
        // The title alone, or the title with one offer, is no menu.
        assert_eq!(find("\n Workspace Trust Required\n"), None);
        assert_eq!(find("\n Workspace Trust Required\n\n [a] Trust this workspace\n"), None);
    }

    /// Claude Code 2.1 in a folder it has not met, as a real run drew it: the offers have no numbers and no keys, and its cursor starts on `No, exit`, so the Enter that ends a first prompt would end the program.
    /// The typing guard has to read the question, and no key is made for it.
    #[test]
    fn the_question_of_trust_of_claude_code_with_offers_in_plain_words_is_a_row_that_no_key_answers() {
        let screen = "────────────────────────────────────────────────────────────\n Accessing workspace:\n\n /tmp\n\n Quick safety check: Is this a project you created or one you trust?\n\n Claude Code'll be able to read, edit, and execute files here.\n\n Security guide\n\n ❯ No, exit\n   Yes, I trust this folder\n\n Enter to confirm · Esc to cancel\n";
        let menu = find(screen).expect("the question that waits for the person");
        assert_eq!((menu.kind, menu.cursor), (Kind::Row, None));
        assert_eq!(menu.question.as_deref(), Some("Is this a project you created or one you trust?"));
        assert_eq!(menu.options, ["No, exit", "Yes, I trust this folder"]);
        for option in 0..menu.options.len() {
            assert!(answer(&menu, option).is_empty(), "the trust of a folder is the person's to give: no key for option {option}");
        }
        // The question with no offers under it, or with sentences that open with a yes or a no, is no menu.
        assert_eq!(find("\n Quick safety check: Is this a project you created or one you trust?\n\n Security guide\n"), None);
        assert_eq!(find("\n Is this a project you created or one you trust?\n\n Yes, they said so earlier in this thread.\n No, they did not, and that is a long sentence.\n"), None);
    }

    /// Antigravity's first page asks for a colour scheme: a list, a preview of the colours under it, the buttons and the line of keys at the foot. The list is too far above that line for any reader of
    /// a list, so the buttons and the line of keys are read: the pane waits, and no key is made for either button.
    #[test]
    fn a_page_of_a_first_run_with_the_line_of_its_keys_far_below_its_list_is_a_row_that_no_key_answers() {
        let mut page = String::from("\n Welcome to Antigravity CLI!\n Choose your color scheme:      \u{256d}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{256e}\n");
        for (list, preview) in [
            ("> terminal", "you: add a greeting"),
            ("  light", ""),
            ("  dark", "tool: write_file"),
            ("  tokyo night", ""),
            ("", "error: compilation failed"),
            ("", "warning: deprecation"),
            ("", "link: file:///main.go"),
            ("", "accent: highlighted"),
        ] {
            page.push_str(&format!(" {list:<30}\u{2502} {preview:<22}\u{2502}\n"));
        }
        let foot = "                               \u{2570}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{256f}\n";
        let keys = "  \u{2191}/\u{2193} Navigate \u{b7} enter Confirm\n                                     Gemini 3.1 Pro \u{b7} low\n";
        let menu = find(&format!("{page}{foot}    [Next]\n{keys}")).expect("the buttons under the preview");
        assert_eq!((menu.kind, menu.cursor, menu.options.as_slice()), (Kind::Row, None, &["Next".to_string()][..]));
        assert!(answer(&menu, 0).is_empty(), "the choices of a first run are the person's: no key is made");
        // No button over the line of keys, or the line of keys far up the screen under a conversation, is no page of a first run.
        assert_eq!(find("\n Done\n  \u{2191}/\u{2193} Navigate \u{b7} enter Confirm\n"), None);
        assert_eq!(find(&format!("{page}{foot}    [Next]\n{keys}  \n one more line of the conversation\n and another\n")), None);
    }
}

#[cfg(test)]
mod hostile_tests;
