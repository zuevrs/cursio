//! What the far end does while a folder of its disk does not answer (`far::stalled`), asked as a window asks it: line by line over a connection, with the numbers that the questions carry. A folder that does
//! not answer is a stand-in that holds the call where the program asks the disk (`testkit::disk_watch::Watch::stalling`), and the folders are real ones that a test makes for itself: no computer is reached.

use super::stalled::{self, Ask, NOT_ANSWERING};
use super::*;
use crate::os_socket::Stream as UnixStream;
use crate::stuck_disk::{hold_out, until_back};
use crate::testkit::disk_watch::Watch;
use crate::testkit::scratch;
use crate::testkit::slack_for;
use std::collections::BTreeMap;

/// A project of a test's own under `base`: a folder that is on the branch `branch`.
fn project_of(base: &Path, name: &str, branch: &str) -> std::path::PathBuf {
    let dir = base.join(name);
    std::fs::create_dir_all(dir.join(".git")).unwrap();
    std::fs::write(dir.join(".git/HEAD"), format!("ref: refs/heads/{branch}\n")).unwrap();
    std::fs::write(dir.join("Cargo.toml"), "").unwrap();
    dir
}

/// The far end of a test, written to a line at a time as a window writes to it and heard a line at a time in whichever order the answers come: each answer is kept with the number it carried.
struct Wire {
    ask: UnixStream,
    told: mpsc::Receiver<Told>,
    heard: Vec<Told>,
}

impl Wire {
    fn new() -> Wire {
        let (window, far) = UnixStream::pair().unwrap();
        let (far_out, window_out) = UnixStream::pair().unwrap();
        std::thread::spawn(move || {
            let _ = serve(far, far_out);
        });
        let (tell, told) = mpsc::channel();
        std::thread::spawn(move || {
            let mut lines = BufReader::new(window_out);
            let mut line = String::new();
            loop {
                line.clear();
                if !matches!(lines.read_line(&mut line), Ok(count) if count > 0) {
                    return;
                }
                if line.starts_with(READY) {
                    continue;
                }
                let Ok(told) = serde_json::from_str::<Told>(line.trim_end()) else { continue };
                if tell.send(told).is_err() {
                    return;
                }
            }
        });
        Wire { ask: window, told, heard: Vec::new() }
    }

    fn ask(&mut self, id: u64, question: Question) {
        let mut line = serde_json::to_string(&Asked { id, question }).unwrap();
        line.push('\n');
        self.ask.write_all(line.as_bytes()).unwrap();
    }

    /// The answer of the question that carried `id`, as it came: what comes before it is kept with the rest.
    fn answer_to(&mut self, id: u64) -> Told {
        loop {
            if let Some(at) = self.heard.iter().position(|told| told.id == id) {
                return self.heard[at].clone();
            }
            let told = self.told.recv_timeout(slack_for(Duration::from_secs(10))).unwrap_or_else(|_| panic!("the question {id} was not answered; heard {:?}", self.numbers()));
            self.heard.push(told);
        }
    }

    /// What is said while nothing is asked, for a moment: a late line for a question that was answered shows here.
    fn settle(&mut self) {
        std::thread::sleep(Duration::from_millis(300));
        while let Ok(told) = self.told.try_recv() {
            self.heard.push(told);
        }
    }

    /// How many answers carried each number, in order of the numbers.
    fn numbers(&self) -> BTreeMap<u64, usize> {
        let mut counted = BTreeMap::new();
        for told in &self.heard {
            *counted.entry(told.id).or_insert(0) += 1;
        }
        counted
    }
}

/// Each of the numbers once: what `Wire::numbers` says of a far end that answered every question one time and said nothing more.
fn once_each(ids: impl IntoIterator<Item = u64>) -> BTreeMap<u64, usize> {
    ids.into_iter().map(|id| (id, 1)).collect()
}

#[test]
fn a_folder_that_does_not_answer_does_not_stop_the_far_end_from_answering_the_others() {
    let base = scratch::fresh("far-stalled-others");
    let (stuck, well) = (project_of(&base, "stuck", "dev"), project_of(&base, "well", "main"));
    let (stuck_text, well_text) = (text_of(&stuck), text_of(&well));
    // A call that asks the stuck folder does not come back. The far end lets go of the folder after a moment that a test can wait for (the real one is a second).
    let stall = Watch::stalling(&stuck);
    stalled::quickly(&stuck_text, Duration::from_millis(300));
    let mut wire = Wire::new();
    // More questions about the stuck folder than are answered at once: a window asks it again whenever its patience is gone.
    let most = AT_ONCE as u64 + 2;
    for id in 1..=most {
        wire.ask(id, Question::Project { dir: stuck_text.clone() });
    }
    wire.ask(100, Question::Project { dir: well_text.clone() });
    wire.ask(101, Question::Home);
    // Each of them is answered, and the one that is not the stuck folder's is its own. (A far end that waits for the stuck folder never reads the line of the folder that is well.)
    for id in 1..=most {
        let told = wire.answer_to(id);
        assert_eq!(told.error.as_deref(), Some(NOT_ANSWERING), "question {id} was told that the folder is not answering");
        assert_eq!((told.root, told.branch), (None, None), "and nothing of a project, which is not known");
    }
    let well_told = wire.answer_to(100);
    assert_eq!(well_told.error, None);
    assert_eq!(well_told.branch.as_deref(), Some("main"));
    assert_eq!(well_told.root.as_deref().map(Path::new).map(|root| root.ends_with("well")), Some(true), "the project of the folder that was asked: {:?}", well_told.root);
    assert!(wire.answer_to(101).home.is_some());
    // The stuck folder holds one call of the disk, however often it was asked: it is not asked again while the first is out.
    stall.until_held(1);
    assert_eq!(stall.stalled_calls(), 1, "one stuck folder holds one call");
    wire.settle();
    assert_eq!(wire.numbers(), once_each((1..=most).chain([100, 101])), "each question was answered once, with its own number");
}

#[test]
fn without_the_guard_a_stuck_folder_holds_the_thread_that_reads_the_questions() {
    // The control of the test above: the same stall, with the far end that answered on the thread that reads once all its answering threads were held. If the stand-in held nothing, the test above would pass for any far end.
    let base = scratch::fresh("far-stalled-before");
    let (stuck, well) = (project_of(&base, "stuck", "dev"), project_of(&base, "well", "main"));
    let (stuck_text, well_text) = (text_of(&stuck), text_of(&well));
    let stall = Watch::stalling(&stuck);
    stalled::as_before(&stuck_text);
    let mut wire = Wire::new();
    let most = AT_ONCE as u64 + 1;
    for id in 1..=most {
        wire.ask(id, Question::Project { dir: stuck_text.clone() });
    }
    // Every answering thread is held, and so is the one that reads: it answered the next question itself.
    stall.until_held(AT_ONCE + 1);
    wire.ask(100, Question::Project { dir: well_text });
    wire.ask(101, Question::Home);
    // Nothing is read while the reader is held: a window that asks about another folder hears nothing, and nor does the heartbeat that is the same line.
    assert!(wire.told.recv_timeout(Duration::from_millis(400)).is_err(), "something was answered while the reader was held");
    stall.open();
    for id in [1, most, 100, 101] {
        wire.answer_to(id);
    }
    assert!(wire.answer_to(100).branch.is_some(), "after the stall, the questions that waited are answered");
}

#[test]
fn a_late_answer_of_a_folder_is_told_to_the_next_question_under_its_own_number_and_to_no_other() {
    let base = scratch::fresh("far-stalled-late");
    let (stuck, beside) = (project_of(&base, "stuck", "dev"), project_of(&base, "beside", "feature"));
    let (stuck_text, beside_text) = (text_of(&stuck), text_of(&beside));
    let stall = Watch::stalling(&stuck);
    stalled::quickly(&stuck_text, Duration::from_millis(200));
    let mut wire = Wire::new();
    wire.ask(1, Question::Project { dir: stuck_text.clone() });
    assert_eq!(wire.answer_to(1).error.as_deref(), Some(NOT_ANSWERING));
    // The stall ends: what the disk says now is the answer of a question that was let go of. It is no line of its own.
    stall.open();
    // A folder beside it is asked in the meantime, and gets what is its own.
    wire.ask(2, Question::Project { dir: beside_text });
    let own = wire.answer_to(2);
    assert_eq!(own.branch.as_deref(), Some("feature"), "what is told of the other folder is of the other folder: {own:?}");
    // The stuck folder is asked again, and is told what it said, under the number that is asked now (it may take another try while the first read is on its way).
    let until = Instant::now() + slack_for(Duration::from_secs(10));
    let mut id = 10;
    let retried = loop {
        wire.ask(id, Question::Project { dir: stuck_text.clone() });
        let told = wire.answer_to(id);
        if told.error.is_none() {
            break told;
        }
        assert_eq!(told.error.as_deref(), Some(NOT_ANSWERING));
        assert!(Instant::now() < until, "the folder was never answered after the stall ended");
        id += 1;
        std::thread::sleep(Duration::from_millis(10));
    };
    assert_eq!(retried.id, id);
    assert_eq!(retried.branch.as_deref(), Some("dev"), "the retried question is told the project of the folder");
    assert!(retried.root.as_deref().is_some_and(|root| Path::new(root).ends_with("stuck")), "{:?}", retried.root);
    // Nothing is said under the number of a question that was answered: every number came once, and the first was not answered again when the folder came back.
    wire.settle();
    let numbers = wire.numbers();
    assert_eq!(numbers.get(&1), Some(&1), "the question that was let go of was answered once, with the error: {numbers:?}");
    assert!(numbers.values().all(|times| *times == 1), "{numbers:?}");
}

#[test]
fn the_questions_that_read_a_folder_are_each_let_go_of_when_it_does_not_answer_and_answered_when_it_does() {
    let base = scratch::fresh("far-stalled-kinds");
    let app = project_of(&base, "app", "dev");
    let text = text_of(&app);
    let mut wire = Wire::new();
    let questions = [
        (Ask::Project, Question::Project { dir: text.clone() }),
        (Ask::Root, Question::Root { dir: text.clone() }),
        (Ask::List, Question::List { dir: text.clone() }),
        (Ask::Branch, Question::Branch { root: text.clone() }),
        (Ask::Gone, Question::Gone { root: text.clone(), names: vec!["Cargo.toml".to_string(), "nothing.rs".to_string()] }),
    ];
    // A question about a folder that has one out already is let go of at once, whatever it is: the place of each is its own.
    let held: Vec<_> = questions.iter().map(|(ask, _)| hold_out(&stalled::place(*ask, &text))).collect();
    for (at, (_, question)) in questions.iter().enumerate() {
        wire.ask(at as u64 + 1, question.clone());
    }
    for id in 1..=5 {
        let told = wire.answer_to(id);
        assert_eq!(told.error.as_deref(), Some(NOT_ANSWERING), "question {id}");
        assert!(told.gone.is_empty(), "a folder that does not answer says no file is gone: question {id}");
    }
    // The folder comes back: the same questions, asked again with numbers of their own, are answered from the disk.
    drop(held);
    for (ask, _) in &questions {
        until_back(&stalled::place(*ask, &text));
    }
    for (at, (_, question)) in questions.iter().enumerate() {
        wire.ask(at as u64 + 11, question.clone());
    }
    let (project, root, list, branch, gone) = (wire.answer_to(11), wire.answer_to(12), wire.answer_to(13), wire.answer_to(14), wire.answer_to(15));
    for told in [&project, &root, &branch] {
        assert_eq!(told.error, None);
        assert_eq!(told.branch.as_deref(), Some("dev"));
    }
    assert!(project.root.is_some() && root.root.is_some());
    assert_eq!(list.error, None);
    assert!(list.items.iter().any(|item| item.name == "Cargo.toml"), "{:?}", list.items);
    assert_eq!(gone.error, None);
    assert_eq!(gone.gone, ["nothing.rs"], "the file that is there is not told, and the one that is not is, as of the answer and not as of the question that was let go of");
    wire.settle();
    assert_eq!(wire.numbers(), once_each((1..=5).chain(11..=15)));
}
