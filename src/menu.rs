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

/// The words that say a list is to be chosen from.
fn hints_choosing(text: &str) -> bool {
    let text = text.to_lowercase();
    ["to select", "to navigate", "to confirm", "↑/↓", "↑↓", "arrow keys", "esc to cancel", "enter to"]
        .iter()
        .any(|hint| text.contains(hint))
}

/// How far above a list its question may be: Codex puts what the command is
/// and why between the two.
const ABOVE: usize = 14;

/// The question a list answers: the nearest line above it that asks one and
/// begins a paragraph (a question can also be the end of a line that was
/// wrapped), or else the nearest that asks one, or else the top of the lines
/// that stand together right above it, which is a title if there is one.
fn question_above(lines: &[&str], before: usize) -> Option<String> {
    let near: Vec<(usize, &str)> = (before.saturating_sub(ABOVE)..before)
        .rev()
        .map(|at| (at, inside(lines[at])))
        .filter(|(_, line)| !line.is_empty() && !is_rule(line))
        .collect();
    let begins = |at: usize| at == 0 || inside(lines[at - 1]).is_empty() || is_rule(inside(lines[at - 1]));
    near.iter()
        .find(|(at, line)| line.ends_with('?') && begins(*at))
        .or_else(|| near.iter().find(|(_, line)| line.ends_with('?')))
        .copied()
        .or_else(|| {
            let (mut top, mut line) = *near.first()?;
            while top > 0 && !inside(lines[top - 1]).is_empty() && !is_rule(inside(lines[top - 1])) {
                top -= 1;
                line = inside(lines[top]);
            }
            Some((top, line))
        })
        .map(|(_, line)| (*line).to_string())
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
    list(&lines)
        .or_else(|| unnumbered(&lines))
        .or_else(|| row(screen, &lines))
        .or_else(|| yes_no(&lines))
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
    Some(Menu {
        kind: Kind::List,
        question: question_above(lines, first_line),
        options: run.iter().map(|option| option.2.clone()).collect(),
        cursor,
    })
}

/// The most options that an unnumbered list is taken to have.
const MOST: usize = 12;

/// The words that say, under a list, which keys move through it.
fn says_navigation(text: &str) -> bool {
    let text = text.to_lowercase();
    ["↑/↓", "↑↓", "navigate", "arrow keys", "to select"].iter().any(|hint| text.contains(hint))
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
    Some(Menu { kind: Kind::List, question: question_above(lines, options[0].0), options: labels, cursor: Some(cursor) })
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
    let question = last.iter().rev().find(|line| asks_yes_or_no(line))?;
    Some(Menu {
        kind: Kind::YesNo,
        question: Some((*question).to_string()),
        options: vec!["Yes".to_string(), "No".to_string()],
        cursor: None,
    })
}

/// `Continue? [y/N]`, `Overwrite (yes/no)?`
fn asks_yes_or_no(line: &str) -> bool {
    let lower = line.to_lowercase();
    ["[y/n]", "(y/n)", "[yes/no]", "(yes/no)"]
        .iter()
        .any(|token| lower.trim_end_matches([' ', '?', ':']).ends_with(token))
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
        // The question is the one that begins a paragraph, not the end of a wrapped line.
        let wrapped = "  Reason: Do you approve running this\n  exact command?\n\n› 1. Yes\n  2. No\n";
        assert_eq!(find(wrapped).unwrap().question.as_deref(), Some("exact command?"));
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
}
