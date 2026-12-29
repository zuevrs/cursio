//! Whose a file chooser is, and which files a page may be given for it.
//!
//! A page that wants a file (an `<input type=file>` that was pressed, or a script that clicks one) opens a chooser. The browser is told to
//! hold it (`Page.setInterceptFileChooserDialog`) and says so instead of showing the system's own picker, so what comes next is ours.
//! Two things may be behind it. The person pressed in the panel: the window opens the system's picker and the files it brings back are
//! given to that input. Or a script of the page or a click of the agent did: nothing is shown and nothing is given, as it always was.
//! The event does not say which, so it is read from who acted last, and in doubt the chooser is nobody's: the agent's tool never makes a
//! picker appear on the person's screen and never puts a file of the person's in a page.

use std::path::Path;
use std::time::{Duration, Instant};

/// How long after the person's press, or key, in the panel a chooser that opens is taken for what that asked for. A page opens it in the
/// same event, a few milliseconds on; the rest is for a slow page.
pub const PRESS_OPENS_WITHIN: Duration = Duration::from_millis(1500);
/// How long a chooser that a window was shown waits for the window's answer: a person looks through folders in the picker for minutes.
pub const ANSWER_WITHIN: Duration = Duration::from_secs(10 * 60);
/// The most choosers that wait for an answer at once (all windows together): the oldest is forgotten first.
const MOST_WAITING: usize = 8;
/// The most files that one answer gives a page.
pub const MOST_FILES: usize = 64;
/// The most letters of a file's name that are said to a person.
const NAME_SHOWN: usize = 40;

/// Whose a chooser is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Whose {
    /// The person of this view pressed in the panel just now, and the agent has begun nothing since.
    Person,
    /// The person of another window did: it is theirs, and this view says nothing of it.
    Another,
    /// No press of a person is behind it, or a command of the agent is: it is dismissed.
    Nobody,
}

/// A chooser that a window was shown and has not answered.
struct Waiting {
    view: u64,
    node: i64,
    session: String,
    at: Instant,
}

/// What tells the two apart, and the choosers that wait for a window's answer.
#[derive(Default)]
pub struct Choosers {
    /// Which view's person last pressed a button of the mouse or a key in the panel, and when.
    pressed: Option<(u64, Instant)>,
    /// When a command of the agent that acts on the page last began.
    acted: Option<Instant>,
    waiting: Vec<Waiting>,
}

impl Choosers {
    /// The person of `view` pressed a button of the mouse or a key in the panel.
    pub fn pressed(&mut self, view: u64, now: Instant) {
        self.pressed = Some((view, now));
    }

    /// A command of the agent that acts on the page began.
    pub fn acted(&mut self, now: Instant) {
        self.acted = Some(now);
    }

    /// Whose a chooser that opens at `now` is, as `view` asks (`None`: whoever's it is).
    pub fn whose(&self, view: Option<u64>, now: Instant) -> Whose {
        let Some((by, at)) = self.pressed else { return Whose::Nobody };
        let lately = now.saturating_duration_since(at) <= PRESS_OPENS_WITHIN;
        let last_to_act = self.acted.is_none_or(|acted| acted <= at);
        match (lately && last_to_act, view) {
            (false, _) => Whose::Nobody,
            (true, Some(view)) if view != by => Whose::Another,
            (true, _) => Whose::Person,
        }
    }

    /// A window was shown the chooser of `node` on the page of `session`: only that window may answer it, and once.
    pub fn offer(&mut self, view: u64, node: i64, session: &str, now: Instant) {
        self.waiting.retain(|held| !(held.view == view && held.node == node) && now.saturating_duration_since(held.at) < ANSWER_WITHIN);
        self.waiting.push(Waiting { view, node, session: session.to_string(), at: now });
        if self.waiting.len() > MOST_WAITING {
            self.waiting.remove(0);
        }
    }

    /// The page that the chooser of `node` was opened on, when `view` was shown it and it has not been answered or run out of time. The
    /// chooser is answered by this call, whatever it comes to.
    pub fn answer(&mut self, view: u64, node: i64, now: Instant) -> Option<String> {
        let at = self.waiting.iter().position(|held| held.view == view && held.node == node)?;
        let held = self.waiting.remove(at);
        (now.saturating_duration_since(held.at) < ANSWER_WITHIN).then_some(held.session)
    }

    /// A view went away: what it was shown is answered by nobody, and its press is no press.
    pub fn closed(&mut self, view: u64) {
        self.waiting.retain(|held| held.view != view);
        if self.pressed.is_some_and(|(by, _)| by == view) {
            self.pressed = None;
        }
    }
}

/// A file's name as it is said to a person: one line, and cut in its middle when it is long, so that the end of it, which says what kind
/// of file it is, stays.
fn named(path: &str) -> String {
    let name = Path::new(path).file_name().map_or_else(|| path.to_string(), |name| name.to_string_lossy().into_owned());
    let name = crate::browser_protocol::squash(&name);
    if name.is_empty() { "that file".to_string() } else { crate::graphemes::middle(&name, NAME_SHOWN) }
}

/// The files a person chose, as the page is given them: each the absolute address of a file that is there, at most `MOST_FILES`, none
/// twice. Says in words for the person what is wrong when one is not: a folder is no file, and a file that went while the picker was open
/// is gone. Nothing at all is a choice too (the picker was cancelled).
pub fn checked(paths: &[String]) -> Result<Vec<String>, String> {
    if paths.len() > MOST_FILES {
        return Err(format!("{} files are too many for a page (at most {MOST_FILES})", paths.len()));
    }
    let mut files: Vec<String> = Vec::with_capacity(paths.len());
    for path in paths {
        let at = Path::new(path);
        if path.contains('\0') || !at.is_absolute() {
            return Err(format!("{} is not the address of a file", named(path)));
        }
        match std::fs::metadata(at) {
            Ok(meta) if meta.is_file() => {}
            Ok(meta) if meta.is_dir() => return Err(format!("{} is a folder, not a file", named(path))),
            Ok(_) => return Err(format!("{} is not a file", named(path))),
            Err(_) => return Err(format!("{} is not there any more", named(path))),
        }
        if !files.contains(path) {
            files.push(path.clone());
        }
    }
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;

    const LATELY: Duration = Duration::from_millis(40);

    #[test]
    fn a_chooser_that_opens_just_after_the_press_of_the_person_is_the_persons_and_of_nobody_else() {
        let start = Instant::now();
        let mut choosers = Choosers::default();
        assert_eq!(choosers.whose(Some(1), start), Whose::Nobody, "nothing was pressed");
        choosers.pressed(1, start);
        assert_eq!(choosers.whose(Some(1), start + LATELY), Whose::Person);
        assert_eq!(choosers.whose(None, start + LATELY), Whose::Person, "the watcher of the agent's notes asks for whoever it is");
        assert_eq!(choosers.whose(Some(2), start + LATELY), Whose::Another, "the press was in another window");
        assert_eq!(choosers.whose(Some(1), start + PRESS_OPENS_WITHIN), Whose::Person, "the edge is in");
        assert_eq!(choosers.whose(Some(1), start + PRESS_OPENS_WITHIN + Duration::from_millis(1)), Whose::Nobody, "a press that is old is no press");
        assert_eq!(choosers.whose(Some(2), start + Duration::from_secs(60)), Whose::Nobody);
    }

    #[test]
    fn a_command_of_the_agent_that_began_after_the_press_takes_the_chooser_away_from_the_person() {
        let start = Instant::now();
        let mut choosers = Choosers::default();
        choosers.pressed(1, start);
        choosers.acted(start + LATELY);
        assert_eq!(choosers.whose(Some(1), start + LATELY * 2), Whose::Nobody, "the agent clicked after the person pressed");
        // The person presses again after that: the press is the last act, and what it opens is theirs.
        choosers.pressed(1, start + LATELY * 3);
        assert_eq!(choosers.whose(Some(1), start + LATELY * 4), Whose::Person);
        // A command of the agent that began before the press does not take away what the press opened.
        let mut earlier = Choosers::default();
        earlier.acted(start);
        earlier.pressed(1, start + LATELY);
        assert_eq!(earlier.whose(Some(1), start + LATELY * 2), Whose::Person);
        // And with nothing pressed, the agent alone is never a person.
        let mut alone = Choosers::default();
        alone.acted(start);
        assert_eq!(alone.whose(Some(1), start + LATELY), Whose::Nobody);
        assert_eq!(alone.whose(None, start + LATELY), Whose::Nobody);
    }

    #[test]
    fn a_chooser_that_was_shown_is_answered_once_by_the_window_that_was_shown_it_and_never_late() {
        let start = Instant::now();
        let mut choosers = Choosers::default();
        choosers.offer(1, 7, "S1", start);
        assert_eq!(choosers.answer(2, 7, start), None, "another window was not shown it");
        assert_eq!(choosers.answer(1, 8, start), None, "another input was not offered");
        assert_eq!(choosers.answer(1, 7, start + LATELY).as_deref(), Some("S1"), "the page it was opened on comes with the answer");
        assert_eq!(choosers.answer(1, 7, start + LATELY), None, "an answer is taken once");
        choosers.offer(1, 9, "S2", start);
        assert_eq!(choosers.answer(1, 9, start + ANSWER_WITHIN), None, "out of time");
        assert_eq!(choosers.answer(1, 9, start), None, "and an answer that came too late took it away");
    }

    #[test]
    fn two_choosers_wait_side_by_side_and_only_eight_are_kept() {
        let start = Instant::now();
        let mut choosers = Choosers::default();
        choosers.offer(1, 1, "S1", start);
        choosers.offer(1, 2, "S2", start);
        assert_eq!(choosers.answer(1, 2, start).as_deref(), Some("S2"));
        assert_eq!(choosers.answer(1, 1, start).as_deref(), Some("S1"));
        for node in 0..20 {
            choosers.offer(1, node, "S1", start);
        }
        assert_eq!(choosers.answer(1, 0, start), None, "the oldest went");
        assert_eq!(choosers.answer(1, 11, start), None);
        assert_eq!(choosers.answer(1, 12, start).as_deref(), Some("S1"), "the last eight stay");
        assert_eq!(choosers.answer(1, 19, start).as_deref(), Some("S1"));
        // The same input offered again is one chooser, not two.
        choosers.offer(3, 5, "S1", start);
        choosers.offer(3, 5, "S3", start);
        assert_eq!(choosers.answer(3, 5, start).as_deref(), Some("S3"));
        assert_eq!(choosers.answer(3, 5, start), None);
    }

    #[test]
    fn a_view_that_went_away_leaves_no_chooser_and_no_press_behind() {
        let start = Instant::now();
        let mut choosers = Choosers::default();
        choosers.pressed(1, start);
        choosers.offer(1, 7, "S1", start);
        choosers.offer(2, 8, "S1", start);
        choosers.closed(1);
        assert_eq!(choosers.answer(1, 7, start), None);
        assert_eq!(choosers.whose(Some(1), start), Whose::Nobody, "its press is gone with it");
        assert_eq!(choosers.answer(2, 8, start).as_deref(), Some("S1"), "the other window keeps its own");
        // A press of another window stays when this one goes.
        choosers.pressed(2, start);
        choosers.closed(1);
        assert_eq!(choosers.whose(Some(2), start), Whose::Person);
    }

    fn folder(name: &str) -> std::path::PathBuf {
        let folder = std::env::temp_dir().join(format!("cursio-chooser-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).expect("a folder");
        folder
    }

    fn file(folder: &Path, name: &str) -> String {
        let at = folder.join(name);
        std::fs::write(&at, b"words").expect("a file");
        at.to_string_lossy().into_owned()
    }

    #[cfg(unix)]
    #[test]
    fn files_that_are_there_pass_whatever_their_names_and_come_once_each() {
        let folder = folder("pass");
        let plain = file(&folder, "report.pdf");
        let spaces = file(&folder, "a quarter  report (final).txt");
        let unicode = file(&folder, "\u{43e}\u{442}\u{447}\u{451}\u{442} \u{437}\u{430} 1 \u{43a}\u{432}\u{430}\u{440}\u{442}\u{430}\u{43b} \u{1f4c4}.txt");
        let quotes = file(&folder, "it's \"here\"; $HOME `x`.md");
        let all = vec![plain.clone(), spaces.clone(), unicode.clone(), quotes.clone(), plain.clone()];
        assert_eq!(checked(&all), Ok(vec![plain, spaces, unicode, quotes]), "each once, in the order chosen, names untouched");
        assert_eq!(checked(&[]), Ok(Vec::new()), "nothing chosen is a choice: the picker was cancelled");
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn what_is_not_a_file_that_is_there_is_told_in_words_and_nothing_is_given() {
        let folder = folder("refuse");
        let real = file(&folder, "real.txt");
        let inner = folder.join("pictures");
        std::fs::create_dir_all(&inner).expect("a folder");
        let inner = inner.to_string_lossy().into_owned();
        let gone = file(&folder, "gone.txt");
        std::fs::remove_file(&gone).expect("removed");
        assert_eq!(checked(&[real.clone(), inner]), Err("pictures is a folder, not a file".to_string()), "one folder among files refuses all");
        assert_eq!(checked(&[gone, real.clone()]), Err("gone.txt is not there any more".to_string()));
        assert_eq!(checked(&["relative/report.pdf".to_string()]), Err("report.pdf is not the address of a file".to_string()));
        assert_eq!(checked(&["/tmp/a\0b".to_string()]), Err("a b is not the address of a file".to_string()), "a control character is a space in what is said");
        // The root of the system that runs the test: a slash alone is no folder on Windows, where the root has a drive.
        let root = if cfg!(windows) { "C:\\".to_string() } else { "/".to_string() };
        assert_eq!(checked(std::slice::from_ref(&root)), Err(format!("{root} is a folder, not a file")), "a root has no name of its own");
        let many: Vec<String> = (0..=MOST_FILES).map(|n| format!("/tmp/{n}")).collect();
        assert_eq!(checked(&many), Err(format!("{} files are too many for a page (at most {MOST_FILES})", MOST_FILES + 1)));
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[cfg(unix)]
    #[test]
    fn a_long_name_is_cut_in_its_middle_and_a_name_with_a_line_break_is_one_line() {
        let long = format!("/tmp/{}.pdf", "very-long-name-".repeat(8));
        let said = checked(&[long]).expect_err("not there");
        assert!(said.ends_with(".pdf is not there any more"), "{said}");
        assert!(said.contains('\u{2026}'), "the middle is taken out: {said}");
        assert!(said.chars().count() < 80, "{said}");
        let said = checked(&["/tmp/line\nbreak.txt".to_string()]).expect_err("not there");
        assert_eq!(said, "line break.txt is not there any more");
    }
}
