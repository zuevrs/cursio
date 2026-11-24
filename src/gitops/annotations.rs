//! Why a check failed, as GitHub says it: the annotations that a failing run keeps, a file, a line and a message each, read for the Branch view (b3396).
//! It is one `gh api` call for each failing check of GitHub Actions: the address of such a check names its job (`.../actions/runs/RUN/job/JOB`), and the id of
//! a job is the id of its check run, which the path of the API asks for. A check that is no job of Actions (a service's) has nothing to read here and nothing is
//! asked for it. What comes back is a stranger's text, so it is made safe to draw (`inert`), put on one line and cut before it is kept.
//!
//! The window asks only for a project on this computer: the Cursio on another computer has no verb for it, and the Branch view of a project there goes without.

use super::{Error, NETWORK, actions_run, gh, inert};
use serde_json::Value;
use std::path::Path;

/// How many annotations are asked for in the one call: the most that GitHub gives a page.
const MOST_READ: usize = 50;
/// How much of the words of one annotation is kept: a line of the view is cut to its width, and the tip over it says what is kept.
const MOST_WORDS: usize = 300;

/// How GitHub grades an annotation. The order of the variants is the order that a person wants to read them in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Failure,
    Warning,
    Notice,
}

/// One annotation, cut down to what a line of the view says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Note {
    pub level: Level,
    /// `src/main.rs:12`: the file and the line it starts on; the file alone where GitHub gave no line; nothing for a note of the run as a whole.
    pub place: String,
    /// The title and the message, on one line.
    pub words: String,
}

/// What was read for one check run: the worst notes first (failures, then warnings, then notices), each grade in the order that GitHub gave.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Annotated {
    pub notes: Vec<Note>,
}

fn level_of(word: &str) -> Level {
    match word {
        "failure" => Level::Failure,
        "warning" => Level::Warning,
        _ => Level::Notice,
    }
}

/// The host (for one that is not github.com) and the path of the API that holds the annotations of the job that the address of a check names: none for an address that
/// is no job of GitHub Actions.
fn path_of(link: &str) -> Option<(Option<String>, String)> {
    let run = actions_run(link)?;
    let job = run.job?;
    // `ActionsRun::repo` is `OWNER/REPO`, with the host before it for a host that is not github.com.
    let parts: Vec<&str> = run.repo.split('/').collect();
    let (host, repo) = match parts.as_slice() {
        [owner, name] => (None, format!("{owner}/{name}")),
        [host, owner, name] => (Some((*host).to_string()), format!("{owner}/{name}")),
        _ => return None,
    };
    Some((host, format!("repos/{repo}/check-runs/{job}/annotations?per_page={MOST_READ}")))
}

/// The annotations of the check whose address is `link`, read by `gh api` in the folder `root`: none, with no call, where the address is no job of GitHub Actions.
pub fn check_annotations(root: &Path, link: &str) -> Result<Annotated, Error> {
    let Some((host, path)) = path_of(link) else { return Ok(Annotated::default()) };
    let mut args = vec!["api"];
    if let Some(host) = host.as_deref() {
        args.extend(["--hostname", host]);
    }
    args.push(&path);
    let ran = gh::gh(root, &args, None, NETWORK)?;
    if !ran.ok() {
        return Err(gh::failure(&ran));
    }
    notes_of(&ran.out())
}

/// What `gh api` printed for the annotations of a run, as notes: worst first. Something that is not a list is an error, so that an answer in a shape that is not known
/// is not taken for a run with nothing to say.
fn notes_of(printed: &str) -> Result<Annotated, Error> {
    let Ok(Value::Array(all)) = serde_json::from_str::<Value>(printed.trim()) else {
        return Err(Error::GhFailed { code: None, output: "what GitHub said of the check could not be read".to_string() });
    };
    let mut notes: Vec<Note> = all.iter().filter_map(note_of).collect();
    // A stable sort: inside a grade the order of GitHub's list stays.
    notes.sort_by_key(|note| note.level);
    Ok(Annotated { notes })
}

fn note_of(item: &Value) -> Option<Note> {
    let text = |key: &str| item.get(key).and_then(Value::as_str).map(one_line).unwrap_or_default();
    let (title, message) = (text("title"), text("message"));
    let words = match (title.is_empty(), message.is_empty()) {
        (true, true) => return None,
        (false, true) => title,
        (true, false) => message,
        (false, false) if message.starts_with(&title) => message,
        (false, false) => format!("{title}: {message}"),
    };
    let path = text("path");
    let line = item.get("start_line").and_then(Value::as_u64).filter(|line| *line > 0);
    let place = match (path.is_empty(), line) {
        (true, _) => String::new(),
        (false, Some(line)) => format!("{path}:{line}"),
        (false, None) => path,
    };
    let level = level_of(item.get("annotation_level").and_then(Value::as_str).unwrap_or_default());
    Some(Note { level, place, words: crate::graphemes::head(&words, MOST_WORDS).to_string() })
}

/// A stranger's text on one line: what a terminal would act on is left out, and every run of white space is one space.
fn one_line(text: &str) -> String {
    inert(text).split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    #[cfg(unix)]
    use super::super::tests::Place;
    use super::*;

    const PRINTED: &str = r#"[
        {"path":"src/lib.rs","start_line":12,"end_line":12,"annotation_level":"warning","title":"Lint","message":"unused variable `x`"},
        {"path":".github","start_line":1,"end_line":1,"annotation_level":"failure","title":null,"message":"Process completed with exit code 1."},
        {"path":"src/main.rs","start_line":3,"end_line":4,"annotation_level":"failure","message":"expected `;`,\n   found `}`\u001b[31m"},
        {"path":"","start_line":0,"annotation_level":"notice","message":"the run as a whole"},
        {"path":"README.md","annotation_level":"failure","title":"Docs","message":"Docs are out of date"}]"#;

    fn said(note: &Note) -> (Level, &str, &str) {
        (note.level, note.place.as_str(), note.words.as_str())
    }

    #[test]
    fn the_notes_come_worst_first_each_with_its_place_and_its_words_on_one_line() {
        let read = notes_of(PRINTED).expect("a list");
        let all: Vec<_> = read.notes.iter().map(said).collect();
        assert_eq!(
            all,
            [
                (Level::Failure, ".github:1", "Process completed with exit code 1."),
                (Level::Failure, "src/main.rs:3", "expected `;`, found `}`"),
                (Level::Failure, "README.md", "Docs are out of date"),
                (Level::Warning, "src/lib.rs:12", "Lint: unused variable `x`"),
                (Level::Notice, "", "the run as a whole"),
            ],
            "failures first and each grade as GitHub listed it; a message that begins with its title says it once; a line of 0 is no line"
        );
    }

    #[test]
    fn what_is_not_a_list_is_an_error_and_a_list_with_nothing_to_say_is_none() {
        assert!(matches!(notes_of("no such run"), Err(Error::GhFailed { .. })));
        assert!(matches!(notes_of(r#"{"message":"Not Found"}"#), Err(Error::GhFailed { .. })));
        assert_eq!(notes_of("[]"), Ok(Annotated::default()));
        assert_eq!(notes_of(r#"[{"path":"a","message":"  "}]"#), Ok(Annotated::default()), "a note with no words says nothing");
        let long = format!(r#"[{{"message":"{}"}}]"#, "x".repeat(1000));
        assert_eq!(notes_of(&long).expect("a list").notes[0].words.chars().count(), MOST_WORDS);
    }

    #[test]
    fn only_the_job_of_an_actions_run_has_a_path_to_ask_and_a_host_of_its_own_is_named() {
        assert_eq!(
            path_of("https://github.com/acme/widgets/actions/runs/123/job/456?pr=7"),
            Some((None, "repos/acme/widgets/check-runs/456/annotations?per_page=50".to_string()))
        );
        assert_eq!(
            path_of("https://ghe.example.com/acme/widgets/actions/runs/1/job/2"),
            Some((Some("ghe.example.com".to_string()), "repos/acme/widgets/check-runs/2/annotations?per_page=50".to_string()))
        );
        assert_eq!(path_of("https://github.com/acme/widgets/actions/runs/123"), None, "a run with no job has no check run to ask for");
        assert_eq!(path_of("https://ci.example.com/d/1"), None, "a service's page");
        assert_eq!(path_of("not an address"), None);
    }

    #[cfg(unix)]
    #[test]
    fn one_call_of_gh_api_reads_the_annotations_of_the_job_that_the_link_names() {
        let Some(place) = Place::new("annotations-job") else { return };
        let repo = place.repo("r");
        place.fake_gh();
        place.gh_says(PRINTED, "", 0);
        let read = check_annotations(&repo, "https://github.com/acme/widgets/actions/runs/123/job/456?pr=7").expect("notes");
        assert_eq!(place.gh_args(), [["api", "repos/acme/widgets/check-runs/456/annotations?per_page=50"]]);
        assert_eq!(read.notes.len(), 5);
        assert_eq!(read.notes[0].place, ".github:1");
        place.gh_forget();
        check_annotations(&repo, "https://ghe.example.com/acme/widgets/actions/runs/1/job/2").expect("notes");
        assert_eq!(place.gh_args(), [["api", "--hostname", "ghe.example.com", "repos/acme/widgets/check-runs/2/annotations?per_page=50"]]);
    }

    #[cfg(unix)]
    #[test]
    fn a_check_that_is_no_job_asks_nothing_and_what_goes_wrong_is_said_as_it_is() {
        let Some(place) = Place::new("annotations-wrong") else { return };
        let repo = place.repo("r");
        place.fake_gh();
        place.gh_says(PRINTED, "", 0);
        assert_eq!(check_annotations(&repo, "https://ci.example.com/d/1"), Ok(Annotated::default()));
        assert_eq!(check_annotations(&repo, "https://github.com/acme/widgets/actions/runs/123"), Ok(Annotated::default()));
        assert!(place.gh_args().is_empty(), "no call for a check that has no job: {:?}", place.gh_args());
        let job = "https://github.com/acme/widgets/actions/runs/1/job/2";
        place.gh_says("", "To get started with GitHub CLI, please run:  gh auth login", 4);
        assert_eq!(check_annotations(&repo, job), Err(Error::GhNotSignedIn));
        place.gh_says("", "gh: Not Found (HTTP 404)", 1);
        assert!(check_annotations(&repo, job).is_err(), "gh failing is an error and not a run with nothing to say");
        place.gh_says("not json", "", 0);
        assert!(matches!(check_annotations(&repo, job), Err(Error::GhFailed { .. })), "an answer that is no list is no empty run");
        place.no_gh();
        assert_eq!(check_annotations(&repo, job), Err(Error::GhMissing));
    }
}
