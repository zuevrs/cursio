//! The questions that an agent's own screen asks before it works in a folder it has not met, and what Cursio makes of each. Two readers look at the screen of a
//! pane whose agent has said nothing yet: `agent_sense::seen`, which gives the tab its sign that the pane waits, and `menu::find`, which the typing guard of the
//! server asks before it lets a Manager's first prompt in (typed into the question it would answer it). Neither makes a key for the person: the offers are read to
//! tell that the pane waits, and the person answers on the agent's own screen, which stays where it is.
//!
//! Droid's and Antigravity's screens are recordings (`real_screens`). Claude Code 2.1's and Gemini CLI 0.68.0's words are those that real runs showed; Codex's and
//! Cursor Agent's are stand-ins written from the shape of their questions, as the tests of the typing guard have them (`waiting_trust_tests.rs`); Devin's and Grok's
//! are in `devin_screens_tests.rs` and `grok_trust_screen_tests.rs`. Whether each program draws its question so in a fresh folder is a real check that is still owed
//! for the stand-ins.

use super::real_screens_tests::{Stream, STREAMS};
use crate::agent_sense::{self, Seen};
use crate::menu::{self, Kind};
use crate::osc::emulator;
use crate::snapshot::{live_screen, text_marked};
use alacritty_terminal::event::{Event, EventListener};
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::term::{Osc52, Term};
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};

struct Size {
    columns: usize,
    lines: usize,
}

impl Dimensions for Size {
    fn total_lines(&self) -> usize {
        self.lines
    }

    fn screen_lines(&self) -> usize {
        self.lines
    }

    fn columns(&self) -> usize {
        self.columns
    }
}

#[derive(Clone)]
struct Quiet;

impl EventListener for Quiet {
    fn send_event(&self, _event: Event) {}
}

/// Plays a recording from its first byte and gives each whole frame that is not the one before it: where in the stream it ended, the screen as text and as the readers
/// of a menu see it (with its marks). A frame is whole when no synchronized update of the agent is half applied. `each` says whether to stop.
fn play(stream: &Stream, mut each: impl FnMut(usize, &str, &str) -> bool) {
    let mut term = Term::new(emulator(1_000, Osc52::Disabled), &Size { columns: stream.columns, lines: stream.rows }, Quiet);
    let mut parser = Processor::<StdSyncHandler>::new();
    let mut before = String::new();
    let mut at = 0;
    while at < stream.raw.len() {
        let end = (at + 64).min(stream.raw.len());
        parser.advance(&mut term, &stream.raw[at..end]);
        at = end;
        if parser.sync_bytes_count() != 0 {
            continue;
        }
        let (screen, _) = live_screen(&term);
        if screen == before {
            continue;
        }
        if each(at, &screen, &text_marked(&term, 0)) {
            return;
        }
        before = screen;
    }
}

/// The first whole frame of a recording that has every one of `words`: the screen as text, and as the readers of a menu see it (with its marks).
fn frame(key: &str, columns: usize, words: &[&str]) -> Option<(String, String)> {
    let stream = STREAMS.iter().find(|stream| stream.key == key && stream.columns == columns)?;
    let mut found = None;
    play(stream, |_, screen, marked| {
        let lower = screen.to_lowercase();
        if words.iter().all(|word| lower.contains(&word.to_lowercase())) {
            found = Some((screen.to_string(), marked.to_string()));
        }
        found.is_some()
    });
    found
}

/// Claude Code's question: the cursor on the first of two numbered offers.
const CLAUDE: &str = "\
 Do you trust the files in this folder?

 /work/app-task-1

 Claude Code may read files in this folder. Reading untrusted files may lead Claude Code to behave in unexpected ways.

 ❯ 1. Yes, proceed
   2. No, exit

 Enter to confirm · Esc to cancel
";

/// Claude Code 2.1's question in a folder it has not met, as a real run drew it: no numbers, and the cursor starts on `No, exit`.
const CLAUDE_NEW: &str = "\
────────────────────────────────────────────────────────────
 Accessing workspace:

 /work/app-task-1

 Quick safety check: Is this a project you created or one you trust?

 Claude Code'll be able to read, edit, and execute files here.

 Security guide

 ❯ No, exit
   Yes, I trust this folder

 Enter to confirm · Esc to cancel
";

/// Codex's question, with its own marks.
const CODEX: &str = "\
> You are running Codex in /work/app-task-1

  Do you trust the contents of this directory? Working with untrusted contents comes with higher risk of prompt injection.

› 1. Yes, continue
  2. No, quit

  Press enter to continue
";

/// Codex's own screen that offers a newer version, drawn at every start until it is answered: the words are those of a real run, the layout is a stand-in.
const CODEX_UPDATE: &str = "\
  Update available \u{b7} 0.166.0 \u{2192} 0.167.0
  Release notes: https://github.com/openai/codex/releases/latest

\u{203a} 1. Update now
  2. Skip
  3. Skip until next version

  Press enter to continue
";

/// Gemini CLI's question, with three numbered offers.
const GEMINI: &str = "\
 Do you trust this folder?

 ● 1. Trust folder (app-task-1)
   2. Trust parent folder (work)
   3. Don't trust

 Use Enter to select
";

/// Gemini CLI 0.68.0's question with the words of a real run: it asks of the files in the folder.
const GEMINI_FILES: &str = "\
 Do you trust the files in this folder?

 ● 1. Trust folder (app-task-1)
   2. Trust parent folder (work)
   3. Don't trust
";

/// Cursor Agent's screen: the title is what its screen says in a folder it does not trust yet, the offers are drawn with the key in brackets.
const CURSOR: &str = "\
 Workspace Trust Required

 Cursor Agent can execute code and access files in this directory.

 [a] Trust this workspace
 [q] Quit
";

/// What the readers say of a screen that asks, in the order of the table: the tab's sign, the kind of the menu, the words that say what is asked, and the offers.
struct Asked {
    agent: &'static str,
    screen: String,
    marked: String,
    kind: Kind,
    question: &'static str,
    offers: &'static [&'static str],
}

fn stand_in(agent: &'static str, screen: &str, kind: Kind, question: &'static str, offers: &'static [&'static str]) -> Asked {
    Asked { agent, screen: screen.to_string(), marked: screen.to_string(), kind, question, offers }
}

/// The screens of a first run that the tests below read, as the stand-ins and the recordings have them, with what each is expected to say. A recording that has no frame with the words
/// of its question adds a line to `wrong`.
fn first_run_table(wrong: &mut Vec<String>) -> Vec<Asked> {
    let mut table = vec![
        stand_in("Claude Code", CLAUDE, Kind::List, "trust the files in this folder", &["Yes, proceed", "No, exit"]),
        stand_in("Claude Code 2.1", CLAUDE_NEW, Kind::Row, "one you trust", &["No, exit", "Yes, I trust this folder"]),
        stand_in("Codex", CODEX, Kind::List, "trust the contents of this directory", &["Yes, continue", "No, quit"]),
        stand_in("Codex (a newer version)", CODEX_UPDATE, Kind::List, "Update available", &["Update now", "Skip", "Skip until next version"]),
        stand_in("Gemini CLI", GEMINI, Kind::List, "trust this folder", &["Trust folder", "Trust parent folder", "Don't trust"]),
        stand_in("Gemini CLI 0.68.0", GEMINI_FILES, Kind::List, "trust the files in this folder", &["Trust folder", "Trust parent folder", "Don't trust"]),
        stand_in("Cursor Agent", CURSOR, Kind::Row, "Workspace Trust Required", &["Trust this workspace", "Quit"]),
    ];
    // What the recordings show: Droid's box, and the question that Antigravity asks of a project.
    for (agent, key, words, kind, question, offers) in [
        ("Droid", "droid", &["Trust this folder?", "Exit without trusting"], Kind::List, "Trust this folder?", &["Trust this folder", "Exit without trusting"]),
        ("Antigravity", "antigravity", &["Do you trust the contents of this project?", "Yes, I trust this folder"], Kind::List, "trust the contents of this project", &["Yes, I trust this folder", "No, exit"]),
    ] {
        match frame(key, 110, words) {
            Some((screen, marked)) => table.push(Asked { agent, screen, marked, kind, question, offers }),
            None => wrong.push(format!("{agent}: no whole frame of the recording has {words:?}")),
        }
    }
    table
}

#[test]
fn every_question_of_trust_that_an_agent_asks_makes_the_tab_say_that_the_pane_waits_and_holds_back_a_first_prompt() {
    let mut wrong = Vec::new();
    let table = first_run_table(&mut wrong);
    for row in &table {
        if agent_sense::seen(&row.screen) != Some(Seen::Asking) {
            wrong.push(format!("{}: the tab does not say that the pane waits (seen {:?})\n{}", row.agent, agent_sense::seen(&row.screen), row.screen));
        }
        match menu::find(&row.marked) {
            None => wrong.push(format!("{}: no menu is read, so a first prompt would be typed into the question\n{}\n{}", row.agent, row.screen, row.marked.escape_debug())),
            Some(menu) => {
                let question = menu.question.clone().unwrap_or_default();
                let offers_read = menu.options.len() == row.offers.len() && menu.options.iter().zip(row.offers).all(|(read, offer)| read.contains(offer));
                if menu.kind != row.kind || !question.contains(row.question) || !offers_read {
                    wrong.push(format!(
                        "{}: read as {:?} {:?} {:?}, expected {:?} {:?} {:?}\n{}",
                        row.agent, menu.kind, question, menu.options, row.kind, row.question, row.offers, row.screen
                    ));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The rail says the question of a first run beside its sign that the pane waits (`agent_sense::question`), read of the screen as the reader of a menu sees it: its words on one line, for each of
/// the stand-ins and the recordings, so that no first run is left with the sign alone where the screen has a question to say.
#[test]
fn every_question_of_a_first_run_has_its_own_words_for_the_rail_beside_its_sign_that_the_pane_waits() {
    let mut wrong = Vec::new();
    for row in &first_run_table(&mut wrong) {
        match agent_sense::question(&row.marked) {
            Some(question) if question.contains(row.question) && !question.contains('\n') => {}
            other => wrong.push(format!("{}: the rail is given {other:?}, expected one line with {:?}\n{}", row.agent, row.question, row.screen)),
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The rail is given a question as one line: the spaces that a pane drew between its words are one space, and a question that runs on is cut to what a row of the rail can use.
#[test]
fn the_question_for_the_rail_is_one_line_with_single_spaces_and_no_longer_than_the_rail_holds() {
    let drawn = "\n Do you   trust\tthe files   in this folder?\n\n \u{276f} 1. Yes, proceed\n   2. No, exit\n\n Enter to confirm \u{b7} Esc to cancel\n";
    assert_eq!(agent_sense::question(drawn).as_deref(), Some("Do you trust the files in this folder?"));
    let runs_on = format!("\n Do you want to let the agent {}in this folder?\n\n \u{276f} 1. Yes, proceed\n   2. No, exit\n\n Enter to confirm \u{b7} Esc to cancel\n", "read and write and run ".repeat(20));
    let cut = agent_sense::question(&runs_on).expect("a question that runs on is a question");
    assert!(cut.chars().count() <= 200, "{} letters", cut.chars().count());
    assert!(cut.starts_with("Do you want to let the agent read and write"), "{cut}");
}

#[test]
fn a_screen_that_is_ready_for_the_first_prompt_asks_nothing_of_the_person() {
    let ready = "\n Welcome to the agent\n\n > \n";
    assert_eq!(agent_sense::seen(ready), None);
    assert_eq!(menu::find(ready), None);
    assert_eq!(agent_sense::question(ready), None, "no question is made up for the rail");
}

/// The pages of Antigravity's first run (its colours, its terms with a box that is ticked or not by the person, and its question of trust) end with the same line of keys. Each makes the tab say
/// that the pane waits and is a menu for the typing guard, so that a Manager's first prompt is held back from it (its spaces would tick the box of the terms); none is answered by a key of
/// Cursio's. The page of colours has a preview between its list and its buttons, so what is read of it is its button.
#[test]
fn each_page_of_the_first_run_of_antigravity_makes_the_tab_say_that_the_pane_waits_and_holds_a_prompt_back() {
    let mut wrong = Vec::new();
    for (columns, page, words, buttons) in [
        (110, "colours", &["Choose your color scheme", "[Next]", "enter Confirm"][..], Some(&["Next"][..])),
        (110, "terms", &["Terms of Service & Data Use", "enter Confirm"][..], None),
        (110, "trust", &["Do you trust the contents of this project?", "enter Confirm"][..], None),
        (70, "trust", &["Do you trust the contents of this project?", "enter Confirm"][..], None),
    ] {
        let Some((screen, marked)) = frame("antigravity", columns, words) else {
            wrong.push(format!("{columns} columns, {page}: no whole frame of the recording has {words:?}"));
            continue;
        };
        if agent_sense::seen(&screen) != Some(Seen::Asking) {
            wrong.push(format!("{columns} columns, {page}: the tab does not say that the pane waits (seen {:?})\n{screen}", agent_sense::seen(&screen)));
        }
        match (menu::find(&marked), buttons) {
            (None, _) => wrong.push(format!("{columns} columns, {page}: no menu is read, so a first prompt would be typed into the page\n{screen}")),
            (Some(menu), Some(buttons)) if menu.kind != Kind::Row || menu.cursor.is_some() || menu.options != buttons => {
                wrong.push(format!("{columns} columns, {page}: read as {:?} {:?} {:?}, expected a row {buttons:?}", menu.kind, menu.cursor, menu.options));
            }
            (Some(menu), _) => {
                for option in 0..menu.options.len() {
                    if menu.kind == Kind::Row && menu.cursor.is_none() && !menu::answer(&menu, option).is_empty() {
                        wrong.push(format!("{columns} columns, {page}: a key is made for {option}"));
                    }
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// What a frame says when a reader is right to take it for a question of a first run: the folder question of Droid, Gemini CLI and Antigravity, and the line of keys and the button that
/// the pages of Antigravity's first run have (`↑/↓ Navigate · enter Confirm`, which a frame that is drawn half way may have cut short).
const QUESTIONS: [&str; 4] = ["trust this folder?", "do you trust", "navigate", "[previous]"];

/// A frame of an agent at work or ready for a message that is read as a question would hold back a Manager's input and stop a person's words from being sent. Gemini CLI's
/// numbered tips over its box were such a frame while a turn ran; the recordings (21 of them, from the start of the program) are the evidence that no other is.
#[test]
fn of_all_the_recordings_only_the_frames_with_a_question_of_a_first_run_are_read_as_asking() {
    let mut wrong = Vec::new();
    for stream in STREAMS.iter() {
        play(stream, |at, screen, marked| {
            let seen = agent_sense::seen(screen);
            let menu = menu::find(marked);
            let lower = screen.to_lowercase();
            if (seen == Some(Seen::Asking) || menu.is_some()) && !QUESTIONS.iter().any(|words| lower.contains(words)) {
                let rows: Vec<&str> = screen.lines().filter(|row| !row.trim().is_empty()).collect();
                let tail = rows[rows.len().saturating_sub(8)..].join("\n");
                wrong.push(format!("{} @{at}: seen {seen:?}, menu {:?}\n{tail}", stream.stem(), menu.map(|menu| (menu.question, menu.options))));
            }
            false
        });
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n\n"));
}
