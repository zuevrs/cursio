//! The tasks held against what the owners of the parts around them actually hand over: the preview that the grants make for a person to say yes to, the way a window reads, and the runs of an
//! Automation. Each is the real type of the other part, not a copy of its shape, so that a change on either side that breaks the other is found here.

use super::deliver::Ending;
use super::dispatch::Dispatcher;
use super::fakes::Rig;
use super::file::{self, Found};
use super::fixtures::{ACCOUNT, Case, case, child, parent};
use super::hand::Go;
use super::id::{self, OperationId};
use super::phase::Phase;
use super::ports::{Authority, Verdict};
use super::record::{Access, AskKind, Executor, Operation, Origin};
use super::refusal::Refused;
use super::report::End;
use super::store::Tasks;
use crate::assistant_grants::packet::{Basics, Content, Passage, Preview};
use crate::assistant_grants::scope::Class;
use crate::assistants::agent::Part;
use crate::assistants::binding::Identity;
use crate::assistants::permit::Ask;
use std::collections::BTreeSet;
use std::path::PathBuf;

const STATEMENT: &str = "Read src/parser and say whether the error handling is complete.";

/// The preview that the owner of the grants makes for a person to say yes to, from what the assistant's own rules say is true (`permit`) and nothing that the request says.
fn previewed(rig: &Rig, access: Access) -> Preview {
    let people = rig.world.read_people();
    let facts = rig.world.facts();
    let who = Identity { host: String::new(), agent: "codex".to_string(), account: ACCOUNT.to_string() };
    let permit = people.permit(&Ask { assistant: &rig.world.owner, part: Part::Works, folder: &rig.world.root, who: &who, binding: None, facts: &facts }).unwrap();
    let executor = Executor { agent: permit.ready.key.to_string(), model: permit.ready.model.clone() };
    let basics = Basics {
        recipient: &rig.world.owner,
        recipient_name: "Reviewer",
        executor: &executor,
        agent_name: "Codex",
        host: "",
        account: ACCOUNT,
        project: &permit.cleared.project,
        folder: &permit.cleared.folder,
        access,
        held: "it begins in its read only mode",
        isolation: "it works where the project is and changes nothing",
    };
    let passages = [Passage { source: "src/lib.rs", text: "pub fn parse() {}" }];
    Preview::build(&basics, &Content { title: "Check the parser", statement: STATEMENT, passages: &passages, files: &[] }).unwrap()
}

/// What `press` asks for when it asks for the task that `preview` shows.
fn shown(rig: &Rig, preview: &Preview, press: &str) -> Case {
    Case { title: preview.title().to_string(), packet: preview.brief().to_string(), access: preview.access(), folder: PathBuf::from(preview.folder()), ..case(&rig.world, press) }
}

#[test]
fn what_a_person_is_shown_is_the_task_that_is_written_and_the_brief_that_is_started() {
    let rig = Rig::new("compat-preview");
    let preview = previewed(&rig, Access::Read);
    assert!(preview.intact());
    let handed = rig.dispatcher("run-a").hand_out(&shown(&rig, &preview, "press-1").proposal(&rig.world), &rig.here(), Go::IfCovered).unwrap();
    let task = rig.op(&handed.id);
    assert_eq!(preview.is_the_task(&task), Ok(()), "every part of the preview is a part of the task");
    assert_eq!((task.packet.digest.as_str(), task.packet.bytes), (preview.brief_digest(), preview.brief().len() as u64));

    // The Thread is started with the handoff frame round exactly the brief that was shown, in the folder that was shown, with the access that was shown.
    let start = rig.agents.seen().pop().expect("a Thread was started");
    let carried = crate::handoff::carried_from(&start.first_message).expect("the first message is a handoff");
    assert_eq!(carried.from, "Reviewer");
    assert!(start.first_message.ends_with(preview.brief()), "the brief is the last of the message, whole");
    assert_eq!((start.folder.to_string_lossy().into_owned(), start.access), (preview.folder().to_string(), preview.access()));

    // A task that differs in one part from what was shown is not that task, and each part is told apart.
    let differing = [
        Case { title: "Check the lexer".to_string(), ..shown(&rig, &preview, "press-2") },
        Case { access: Access::Edit, ..shown(&rig, &preview, "press-3") },
        Case { packet: format!("{} Then say what to do about it.", preview.brief()), ..shown(&rig, &preview, "press-4") },
    ];
    let named: Vec<_> = differing.iter().map(|other| preview.is_the_task(&rig.op(&rig.proposed_as(other))).unwrap_err()).collect();
    assert_eq!(named.iter().collect::<BTreeSet<_>>().len(), 3, "{named:?}");
}

/// The owner of the grants as it will be: a grant bound to one preview, covering the task that the preview was made for and no other.
struct BoundToPreview(Preview);

impl Authority for BoundToPreview {
    fn check(&self, task: &Operation) -> Verdict {
        match self.0.is_the_task(task) {
            Ok(()) => Verdict::Covered { grant: self.0.digest().to_string() },
            Err(part) => Verdict::Refused(format!("the preview that was said yes to is not this task: {part} differs")),
        }
    }
}

#[test]
fn a_grant_bound_to_a_preview_covers_that_task_and_no_other_all_the_way_to_the_start() {
    let rig = Rig::new("compat-bound");
    let preview = previewed(&rig, Access::Read);
    let bound = BoundToPreview(preview.clone());
    let door = Dispatcher { authority: &bound, ..rig.dispatcher("run-a") };

    let handed = door.hand_out(&shown(&rig, &preview, "press-1").proposal(&rig.world), &rig.here(), Go::IfCovered).unwrap();
    assert_eq!((handed.phase, handed.held.clone()), (Phase::Running, None));
    assert_eq!(rig.op(&handed.id).grant.as_deref(), Some(preview.digest()), "only the id of the grant is kept in the task");

    // Another brief is another task: it is written down, waits for a person, and starts nothing.
    let altered = Case { packet: format!("{} Then say what to do about it.", preview.brief()), ..shown(&rig, &preview, "press-2") };
    let held = door.hand_out(&altered.proposal(&rig.world), &rig.here(), Go::IfCovered).unwrap();
    assert_eq!(held.phase, Phase::Proposed);
    assert!(matches!(held.held, Some(Refused::Grant(_))), "{held:?}");
    assert_eq!(rig.agents.sessions(), 1, "only the task that was shown was started");
    assert!(matches!(door.dispatch(&held.id, &rig.here()).unwrap_err(), Refused::Fault(_)), "and a start cannot be forced on it");
}

#[test]
fn an_automations_run_is_one_task_however_often_it_is_delivered_and_the_grants_class_it_by_its_automation() {
    let rig = Rig::new("compat-automation");
    let run = |name: &str| Case { origin: Origin::Scheduled { automation: "nightly".into(), run: name.into() }, press: String::new(), ..case(&rig.world, "unused") };
    let first = run("run-7");
    let a = rig.dispatcher("run-a").hand_out(&first.proposal(&rig.world), &rig.here(), Go::IfCovered).unwrap();
    assert_eq!(a.phase, Phase::Running);

    // The same run delivered again, by this run of Cursio or after a restart, is the same task and starts nothing more.
    let b = rig.dispatcher("run-b").hand_out(&first.proposal(&rig.world), &rig.here(), Go::IfCovered).unwrap();
    assert_eq!((b.id.clone(), b.fresh, b.phase, b.native.clone()), (a.id.clone(), false, Phase::Running, a.native.clone()));
    assert_eq!(rig.agents.sessions(), 1);

    // Another run of the same Automation is another task, and both are of one class for a rule that is about the Automation.
    let next = run("run-8");
    let c = rig.dispatcher("run-b").hand_out(&next.proposal(&rig.world), &rig.here(), Go::IfCovered).unwrap();
    assert_ne!(a.id, c.id);
    let (one, other) = (rig.op(&a.id), rig.op(&c.id));
    assert_eq!(Class::of(&one.origin), Class::Automation { automation: "nightly".to_string() });
    assert_eq!(Class::of(&one.origin), Class::of(&other.origin));
    assert_ne!(Class::of(&one.origin), Class::of(&rig.op(&rig.proposed("press-1")).origin), "and not of the class of a task that a person asked for");

    // Its result goes to the Thread that the run was in, like any other.
    let native = a.native.expect("a Thread was started");
    rig.dispatcher("run-b").finished(&child(&native), &End { how: Ending::Done, words: "the parser is checked" }).unwrap();
    assert_eq!(rig.parent.heard().iter().map(|told| told.to.as_str()).collect::<Vec<_>>(), ["parent-1"]);
}

#[test]
fn what_a_window_lists_is_all_there_to_read_and_reading_it_writes_nothing() {
    let rig = Rig::new("compat-window");
    let proposed = rig.proposed("press-a");
    let (runs, _) = rig.running("press-b");
    let (asks, asks_native) = rig.running("press-c");
    let route = rig.asking(&asks_native, "req-1", AskKind::Question);
    let (done, done_native) = rig.running("press-d");
    rig.dispatcher("run-a").finished(&child(&done_native), &End { how: Ending::Done, words: "checked" }).unwrap();
    rig.parent.close("parent-1", true);
    let (owed, owed_native) = rig.running("press-e");
    rig.dispatcher("run-a").finished(&child(&owed_native), &End { how: Ending::Blocked, words: "needs a decision" }).unwrap();

    let snapshot = || (std::fs::read(&rig.world.tasks_file).unwrap(), rig.book().revision());
    let before = snapshot();
    let book = Tasks::at(rig.world.tasks_file.clone()).read();
    let listed: Vec<(&OperationId, Phase)> = book.of_thread("", "claude", "parent-1").map(|one| (&one.id, one.phase)).collect();
    assert_eq!(listed, [(&proposed, Phase::Proposed), (&runs, Phase::Running), (&asks, Phase::NeedsAnswer), (&done, Phase::Ended), (&owed, Phase::Ended)], "in the order they were made");
    assert_eq!(book.of_thread("", "claude", "parent-2").count(), 0, "a conversation lists the tasks that it handed out and no other's");
    assert_eq!(book.questions_for(&parent("parent-1")), vec![route]);
    assert_eq!(book.all().iter().filter(|one| one.owes_delivery()).map(|one| &one.id).collect::<Vec<_>>(), [&owed], "what is owed to a conversation that is closed");
    assert_eq!((book.unread().len(), book.found()), (0, &Found::Read));

    // What it needs to say of each: where it stands, what it may do, and the Thread that has the rest.
    let places: BTreeSet<&str> = Phase::ALL.into_iter().map(Phase::words).collect();
    assert!(places.len() == Phase::ALL.len() && !places.contains(""), "each place has words of its own: {places:?}");
    assert_ne!(Access::Read.words(), Access::Edit.words());
    let link = &book.get(&done).unwrap().report.as_ref().expect("a result").link;
    assert_eq!((link.agent.as_str(), link.thread.as_str()), ("codex", done_native.as_str()));
    assert_eq!(snapshot(), before, "reading writes nothing");

    // Where the file is for a person, and what one run of Cursio is marked by.
    let _window: fn() -> Tasks = Tasks::here;
    assert!(file::place().ends_with("assistant-tasks/tasks.json"));
    let (one, two) = (id::run_token(), id::run_token());
    assert_ne!(one, two, "a run is known by its own mark");
    assert!(one.strip_prefix("run-").is_some_and(|digits| digits.len() == 16 && digits.bytes().all(|byte| byte.is_ascii_hexdigit())), "{one}");
}
