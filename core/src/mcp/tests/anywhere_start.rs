//! A Manager's call of the tool `agent_start` with `anywhere`, followed from the words of the tool to where the work begins: the tool makes its command, the command is read as `cursio agent start`
//! reads it (`control::anywhere::request_of`), and the request is placed over a pair of Computers that the person allowed (and one that was not), which are simulated. The ledger rules are
//! held by `dispatch/tests`; here is what a Manager is told, call after call, and that one call begins one worker on one Computer. The last tests take the Computers from a settings file that is
//! written as the Computers page of Settings writes it and read as a start reads it, so that what the person presses there is what the next call finds. Nothing is started, reached or asked for real.

use super::*;
use crate::config::Config;
use crate::config_edit::{Pick, apply};
use crate::control::Args;
use crate::control::anywhere::request_of;
use crate::dispatch::facts::Seen as Found;
use crate::dispatch::judge::Why;
use crate::dispatch::ledger::{State, Store, id_from};
use crate::dispatch::{drive, real, words as dispatch_words};
use crate::testkit::dispatch_sim::{FOLDER, Host, Sim, Start};

/// The pane of the Manager that makes the calls.
const MANAGER: u32 = 7;

/// The options of `cursio agent start` that stand alone, and the ones that take a value (`control.rs`, `agent_start`): what the tool's command has to be read with.
const START_FLAGS: &[&str] = &["--wait", "--terminal", "--same-folder", "--json", "--anywhere"];
const START_VALUED: &[&str] = &["--name", "--cwd", "--prompt", "--timeout", "--idem", "--model", "--profile", "--notify"];

/// The project of the Manager: one commit, in a folder of the test's own that is called `app` as the folder on every simulated Computer is.
fn project(name: &str) -> std::path::PathBuf {
    let repo = crate::testkit::scratch::fresh(&format!("anywhere-{name}")).join("app");
    std::fs::create_dir_all(&repo).unwrap();
    crate::testkit::small::git_ok(&repo, &["init", "-q"]);
    std::fs::write(repo.join("a.txt"), format!("one of {name}")).unwrap();
    crate::testkit::small::git_ok(&repo, &["add", "a.txt"]);
    crate::testkit::small::git_ok(&repo, &["commit", "-q", "-m", &format!("first of {name}")]);
    repo
}

/// The commit that the history of the project begins with, and the one it stands at.
fn commits(repo: &std::path::Path) -> (String, String) {
    let Found::Repo { first, head, .. } = real::seen_of(repo) else { panic!("the folder of the Manager is a project") };
    (first, head)
}

/// Every Computer that the person allowed holds the project of the Manager at the commit it stands at, and runs the agent on the account that the Manager's agent runs on.
fn agree_with(sim: &Sim, repo: &std::path::Path) {
    let (first, head) = commits(repo);
    let account = real::account_here("claude", Some(repo));
    let names: Vec<String> = sim.allowed.lock().unwrap().iter().map(|allowance| allowance.name.clone()).collect();
    for name in names {
        sim.with(Some(name.as_str()), |host| {
            host.folders[0].seen = Found::Repo { first: first.clone(), head: head.clone(), dirty: false };
            host.agent.as_mut().unwrap().account = account.clone();
        });
    }
}

/// `cursio` for the tool: what `agent start --anywhere` does with the words it is run with, in the pane of the Manager, over the simulated Computers. The words are read as the command reads them, a
/// place is asked for, and how it stands is said as the command says it: the answer on the output, its note and its refusal on the error stream, and the exit that `control::run` gives a refusal.
fn cursio(sim: &Arc<Sim>, ledger: &Store) -> Arc<Fake> {
    let (sim, ledger) = (Arc::clone(sim), ledger.clone());
    Fake::giving(move |call| {
        assert_eq!(call.argv[..2].to_vec(), words(&["agent", "start"]), "{:?}", call.argv);
        let done = Args::read(&call.argv[2..], START_FLAGS, START_VALUED).and_then(|args| request_of(&args, MANAGER).map(|asked| (args, asked))).and_then(|(args, asked)| {
            let (placed, _new) = drive::request(&ledger, &*sim, asked).map_err(|fault| fault.to_string())?;
            dispatch_words::report(&placed, args.flag(&["--json"])).map(|text| (text, dispatch_words::elsewhere_note(&placed)))
        });
        match done {
            Ok((text, note)) => outcome(0, &format!("{text}\n"), &note.map(|note| format!("cursio: {note}\n")).unwrap_or_default()),
            Err(why) => outcome(if why.starts_with("refused:") { 5 } else { 2 }, "", &format!("cursio: {why}\n")),
        }
    })
}

/// The key of every start that was sent to the Computer.
fn sent_to(sim: &Sim, name: &str) -> Vec<String> {
    sim.of(Some(name), |host| host.sent.clone())
}

fn stands(ledger: &Store, id: &str) -> State {
    ledger.read().unwrap().get(id).unwrap().state.clone()
}

#[test]
fn a_call_that_waits_says_why_for_each_allowed_computer_and_the_same_key_begins_it_once_where_it_frees() {
    let repo = project("waits");
    let sim = Arc::new(Sim::new());
    sim.add("alpha", 1).add("beta", 1);
    agree_with(&sim, &repo);
    // This Computer and alpha are at their limit of Threads, and beta cannot be reached.
    for name in [None, Some("alpha")] {
        sim.with(name, |host| {
            host.working = Some(1);
            host.limit = Some(1);
        });
    }
    sim.with(Some("beta"), |host| {
        host.up = false;
        host.why_down = "ssh: connect to host beta port 22: Operation timed out".to_string();
    });
    // A Computer that the person did not allow is as good as the others, and is never asked for anything.
    sim.hosts.lock().unwrap().insert(Some("stranger".to_string()), Host::healthy());
    let ledger = crate::testkit::dispatch_sim::store(&sim, "anywhere-waits");
    let server = server(&Options::default(), &cursio(&sim, &ledger));
    let given = json!({
        "command": "claude --verbose", "anywhere": true, "idem": "build-1", "name": "builder", "prompt": "Build it",
        "cwd": repo.to_str().unwrap(), "model": "fast", "notify": "stuck"
    });
    let id = id_from(MANAGER, "build-1");

    // Nothing fits: the Manager is told so, with a reason for each Computer that the person allowed, and nothing is begun anywhere.
    let first = call_tool(&server, "agent_start", given.clone());
    assert_eq!(first["result"]["isError"], false, "{first}");
    let text = text_of(&first);
    assert!(text.starts_with("waiting:") && text.contains(&id), "{text}");
    for named in ["alpha", "beta"] {
        assert!(text.contains(named), "a reason for {named}: {text}");
    }
    assert!(!text.contains("stranger"), "{text}");
    let item = ledger.read().unwrap().get(&id).unwrap().clone();
    assert_eq!((item.state.clone(), item.manager, item.key.as_deref()), (State::Waiting, MANAGER, Some("build-1")));
    // What the call asked is what the assignment holds: the agent by its program, the model, the project at its commit, and the command line as it was given.
    assert_eq!((item.need.agent.as_str(), item.need.model.as_deref()), ("claude", Some("fast")));
    let (first_commit, head) = commits(&repo);
    let project = item.need.project.clone().expect("the folder of the Manager is a project");
    assert_eq!((project.first, project.head, project.dirty), (first_commit, head, false));
    assert_eq!(item.order.words, words(&["claude --verbose"]));
    assert_eq!((item.order.name.as_deref(), item.order.prompt.as_deref(), item.order.notify.as_deref()), (Some("builder"), Some("Build it"), Some("stuck")));
    assert_eq!(item.reasons.iter().map(|(name, _)| name.clone()).collect::<Vec<_>>(), [None, Some("alpha".to_string()), Some("beta".to_string())], "this Computer, then the ones allowed in the order written");
    assert!(matches!(item.reasons[0].1, Why::HostFull { working: 1, limit: 1 }) && matches!(item.reasons[1].1, Why::HostFull { working: 1, limit: 1 }), "{:?}", item.reasons);
    assert!(matches!(&item.reasons[2].1, Why::Offline { said } if said.contains("timed out")), "{:?}", item.reasons);
    assert_eq!(sim.began(), 0);
    for name in ["alpha", "beta", "stranger"] {
        assert!(sent_to(&sim, name).is_empty(), "{name} was sent nothing");
    }

    // The same call again while nothing is free is the same assignment, and still begins nothing.
    let again = call_tool(&server, "agent_start", given.clone());
    assert!(text_of(&again).starts_with("waiting:") && text_of(&again).contains(&id), "{}", text_of(&again));
    assert_eq!(ledger.read().unwrap().items.len(), 1, "the same key is the same assignment");
    assert_eq!(sim.began(), 0);

    // Beta is reachable again while alpha is still full: the same call is begun on beta, the other candidate, once.
    sim.with(Some("beta"), |host| host.up = true);
    let started = call_tool(&server, "agent_start", given.clone());
    assert_eq!(started["result"]["isError"], false, "{started}");
    let said = text_of(&started);
    assert_eq!(said.lines().next(), Some("10"), "the pane that the start made, as every start says it: {said}");
    assert!(said.contains("beta"), "and where that pane is, for it is not a pane of this Computer: {said}");
    assert!(matches!(stands(&ledger, &id), State::Started { computer: Some(ref name), pane: 10, .. } if name == "beta"));
    assert_eq!(sent_to(&sim, "beta"), vec![id.clone()], "one start, with the key of the assignment");
    assert_eq!(sim.of(Some("beta"), |host| host.began.clone()), vec![(id.clone(), 10, "claude --verbose".to_string(), Some(FOLDER.to_string()))], "in the folder that beta lists, with the command as it was given");
    assert!(sent_to(&sim, "alpha").is_empty() && sent_to(&sim, "stranger").is_empty());
    assert_eq!(sim.of(Some("stranger"), |host| host.looked), 0, "a Computer that was not allowed is not even looked at");

    // Alpha frees later: the Thread that is at work on beta stays where it is, however often the Manager asks again and however often the timer goes through the ledger.
    sim.with(Some("alpha"), |host| {
        host.working = Some(0);
        host.limit = Some(0);
    });
    for _ in 0..2 {
        sim.tick(30);
        drive::tick(&ledger, &*sim).unwrap();
        let once_more = call_tool(&server, "agent_start", given.clone());
        assert_eq!(text_of(&once_more).lines().next(), Some("10"), "{}", text_of(&once_more));
    }
    assert_eq!(ledger.read().unwrap().items.len(), 1);
    assert!(matches!(stands(&ledger, &id), State::Started { computer: Some(ref name), pane: 10, .. } if name == "beta"));
    assert_eq!((sim.began(), sent_to(&sim, "beta"), sent_to(&sim, "alpha")), (1, vec![id.clone()], Vec::<String>::new()), "nothing was begun twice and nothing was moved");
}

#[test]
fn a_start_that_a_computer_refuses_ends_the_call_for_good_and_a_call_with_a_new_key_begins_one_worker() {
    let repo = project("refused");
    let sim = Arc::new(Sim::new());
    sim.add("alpha", 1).add("beta", 1);
    agree_with(&sim, &repo);
    sim.with(None, |host| {
        host.working = Some(1);
        host.limit = Some(1);
    });
    let said = "refused: pane 7 may not start agents on alpha";
    sim.with(Some("alpha"), |host| host.start = Start::Refuses(said.to_string()));
    let ledger = crate::testkit::dispatch_sim::store(&sim, "anywhere-refused");
    let server = server(&Options::default(), &cursio(&sim, &ledger));
    let call = |key: &str| json!({ "command": "claude", "anywhere": true, "idem": key, "cwd": repo.to_str().unwrap(), "prompt": "Fix it" });
    let (first, second) = (id_from(MANAGER, "fix-1"), id_from(MANAGER, "fix-2"));

    // Alpha is the first that fits, and it says no: the call fails as every refused start does, with its words, and nothing began.
    let refused = call_tool(&server, "agent_start", call("fix-1"));
    assert_eq!(refused["result"]["isError"], true, "{refused}");
    assert!(text_of(&refused).starts_with(said), "{}", text_of(&refused));
    assert_eq!(stands(&ledger, &first), State::Refused { why: said.to_string() });
    assert_eq!((sim.began(), ledger.read().unwrap().ours_on(Some("alpha"), None)), (0, 0), "nothing began, so no place is held");
    assert_eq!(sent_to(&sim, "alpha"), vec![first.clone()]);
    assert!(sent_to(&sim, "beta").is_empty(), "beta fitted too, and was not asked: a refusal is the one answer of the start");

    // Alpha says yes from now on, and beta is as free as it was. The same key is told the same answer, and nobody is asked again.
    sim.with(Some("alpha"), |host| host.start = Start::Works);
    sim.tick(600);
    drive::tick(&ledger, &*sim).unwrap();
    let again = call_tool(&server, "agent_start", call("fix-1"));
    assert_eq!(again["result"]["isError"], true, "{again}");
    assert!(text_of(&again).starts_with(said), "{}", text_of(&again));
    assert_eq!((sim.began(), sent_to(&sim, "alpha"), sent_to(&sim, "beta")), (0, vec![first.clone()], Vec::<String>::new()));

    // A call with a new key is a new request: it goes to the first Computer that fits and begins one worker there, and the refused one is still what it was.
    let made = call_tool(&server, "agent_start", call("fix-2"));
    assert_eq!(made["result"]["isError"], false, "{made}");
    assert_eq!(text_of(&made).lines().next(), Some("10"), "{}", text_of(&made));
    assert!(matches!(stands(&ledger, &second), State::Started { computer: Some(ref name), pane: 10, .. } if name == "alpha"));
    assert_eq!(stands(&ledger, &first), State::Refused { why: said.to_string() });
    assert_eq!((sim.began(), sent_to(&sim, "alpha"), sent_to(&sim, "beta")), (1, vec![first, second], Vec::<String>::new()), "one worker, and beta was never asked");
}

#[test]
fn a_call_that_no_allowed_computer_can_take_is_refused_with_what_each_lacks_and_begins_nothing_until_it_is_mended() {
    let repo = project("lacks");
    let (first_commit, head) = commits(&repo);
    let sim = Arc::new(Sim::new());
    sim.add("alpha", 1).add("beta", 1).add("gamma", 1);
    agree_with(&sim, &repo);
    // This Computer has not the agent. Alpha holds the project at another commit, beta runs the agent on another account, and gamma holds another project under the same name.
    sim.with(None, |host| host.agent.as_mut().unwrap().found = false);
    sim.with(Some("alpha"), |host| host.folders[0].seen = Found::Repo { first: first_commit.clone(), head: "0000000".to_string(), dirty: false });
    sim.with(Some("beta"), |host| host.agent.as_mut().unwrap().account = Some("account-of-beta".to_string()));
    sim.with(Some("gamma"), |host| host.folders[0].seen = Found::Repo { first: "another-history".to_string(), head: "another-head".to_string(), dirty: false });
    sim.hosts.lock().unwrap().insert(Some("stranger".to_string()), Host::healthy());
    let ledger = crate::testkit::dispatch_sim::store(&sim, "anywhere-lacks");
    let server = server(&Options::default(), &cursio(&sim, &ledger));
    // The command is the line as it is typed in a terminal, with what it is given: the agent that is looked for is the program, and never the whole line.
    let call = |key: &str| json!({ "command": "claude --verbose", "anywhere": true, "idem": key, "cwd": repo.to_str().unwrap(), "prompt": "Review it" });
    let (id, mended) = (id_from(MANAGER, "review-1"), id_from(MANAGER, "review-2"));

    let refused = call_tool(&server, "agent_start", call("review-1"));
    assert_eq!(refused["result"]["isError"], true, "{refused}");
    let text = text_of(&refused);
    assert!(text.starts_with("refused:"), "{text}");
    for named in ["alpha", "beta", "gamma"] {
        assert!(text.contains(named), "a reason for {named}: {text}");
    }
    assert!(!text.contains("stranger") && !text.contains("--verbose"), "{text}");
    let item = ledger.read().unwrap().get(&id).unwrap().clone();
    assert!(matches!(item.state, State::Refused { .. }), "every reason is one that waiting does not change: {:?}", item.state);
    assert_eq!(item.reasons.len(), 4, "{:?}", item.reasons);
    assert!(matches!(&item.reasons[0], (None, Why::NoAgent { agent }) if agent == "claude"), "the agent is the program: {:?}", item.reasons[0]);
    assert!(matches!(&item.reasons[1], (Some(name), Why::Revision { there, here, .. }) if name == "alpha" && there == "0000000" && *here == head), "{:?}", item.reasons[1]);
    assert!(matches!(&item.reasons[2], (Some(name), Why::Account { there: Some(there), .. }) if name == "beta" && there == "account-of-beta"), "{:?}", item.reasons[2]);
    assert!(matches!(&item.reasons[3], (Some(name), Why::ProjectMissing { named: Some(_) }) if name == "gamma"), "{:?}", item.reasons[3]);
    assert_eq!(sim.began(), 0);
    for name in ["alpha", "beta", "gamma", "stranger"] {
        assert!(sent_to(&sim, name).is_empty(), "{name} was sent nothing");
    }
    assert_eq!(sim.of(Some("stranger"), |host| host.looked), 0);

    // Asked again with the same key, it is the same refusal, mended or not: the key is the call that was refused.
    sim.with(Some("alpha"), |host| host.folders[0].seen = Found::Repo { first: first_commit.clone(), head: head.clone(), dirty: false });
    let same = call_tool(&server, "agent_start", call("review-1"));
    assert_eq!((same["result"]["isError"].clone(), text_of(&same)), (json!(true), text));
    assert_eq!((ledger.read().unwrap().items.len(), sim.began()), (1, 0));

    // Alpha holds the project at the commit now: a call with a new key begins one worker there, in the folder that alpha lists, and on no other Computer.
    let made = call_tool(&server, "agent_start", call("review-2"));
    assert_eq!(made["result"]["isError"], false, "{made}");
    assert_eq!(text_of(&made).lines().next(), Some("10"), "{}", text_of(&made));
    assert!(matches!(stands(&ledger, &mended), State::Started { computer: Some(ref name), pane: 10, .. } if name == "alpha"));
    assert_eq!(sim.of(Some("alpha"), |host| host.began.clone()), vec![(mended.clone(), 10, "claude --verbose".to_string(), Some(FOLDER.to_string()))]);
    assert_eq!((sim.began(), sent_to(&sim, "alpha")), (1, vec![mended]));
    for name in ["beta", "gamma", "stranger"] {
        assert!(sent_to(&sim, name).is_empty(), "{name} was sent nothing");
    }
}

/// A settings file as a person has it before the Computers page is used: two Computers are known, and no Manager may put work on either.
const SETTINGS: &str = r#"remote_control = true

[orchestration]
enabled = true

[[machine]]
name = "alpha"
host = "me@alpha.example"

[[machine]]
name = "beta"
host = "me@beta.example"
"#;

/// One press on the Computers page of Settings (`Pick::ComputerForWork`), written into the file as Settings writes it. The file is then read as the start that asks next reads it
/// (`real::allowances`, which is what the production world hands over), and the simulated world is given what it says.
fn settings(sim: &Sim, file: &mut String, name: &str, workers: Option<u32>, folders: Option<&[&str]>) {
    let pick = Pick::ComputerForWork { name: name.to_string(), workers, folders: folders.map(|list| list.iter().map(|folder| folder.to_string()).collect()) };
    *file = apply(file.as_str(), &pick.changes()).expect("Settings writes the Computer");
    let config = Config::parse(file.as_str()).unwrap_or_else(|error| panic!("what Settings wrote reads back: {error}\n{file}"));
    *sim.allowed.lock().unwrap() = real::allowances(&config);
}

/// A Manager whose Computer is at its limit of Threads, over two Computers that the person allowed one after the other in Settings, one worker each, in the folder that holds the project there.
fn allowed_in_settings(name: &str) -> (std::path::PathBuf, Arc<Sim>, String) {
    let repo = project(name);
    let sim = Arc::new(Sim::new());
    sim.add("alpha", 1).add("beta", 1);
    agree_with(&sim, &repo);
    sim.with(None, |host| {
        host.working = Some(1);
        host.limit = Some(1);
    });
    let mut file = SETTINGS.to_string();
    for computer in ["alpha", "beta"] {
        settings(&sim, &mut file, computer, Some(1), Some(&[FOLDER]));
    }
    (repo, sim, file)
}

#[test]
fn two_computers_allowed_in_settings_fill_in_the_order_written_and_a_raised_count_begins_the_waiting_call_once() {
    let (repo, sim, mut file) = allowed_in_settings("filling");
    // The file is all that is left of the page once its window is closed: read again, it allows the same two, in the order they were allowed.
    let restored: Vec<(String, u32)> = real::allowances(&Config::parse(&file).unwrap()).into_iter().map(|one| (one.name, one.workers)).collect();
    assert_eq!(restored, [("alpha".to_string(), 1), ("beta".to_string(), 1)], "{file}");
    let ledger = crate::testkit::dispatch_sim::store(&sim, "anywhere-filling");
    let server = server(&Options::default(), &cursio(&sim, &ledger));
    let call = |key: &str| json!({ "command": "claude", "anywhere": true, "idem": key, "cwd": repo.to_str().unwrap(), "prompt": "Build it" });
    let ids: Vec<String> = ["fill-1", "fill-2", "fill-3"].iter().map(|key| id_from(MANAGER, key)).collect();

    // This Computer is at its limit, so the first call goes to alpha, which was allowed first. Alpha has the one worker it was given, so the second call goes to beta.
    for (at, computer) in [(0usize, "alpha"), (1, "beta")] {
        let made = call_tool(&server, "agent_start", call(&format!("fill-{}", at + 1)));
        assert_eq!(made["result"]["isError"], false, "{made}");
        assert_eq!(text_of(&made).lines().next(), Some("10"), "{}", text_of(&made));
        assert!(matches!(stands(&ledger, &ids[at]), State::Started { computer: Some(ref name), .. } if name == computer), "{computer}");
    }

    // Each has the workers it was given: the third call waits, says why for each Computer that the person allowed, and begins nothing.
    let waiting = call_tool(&server, "agent_start", call("fill-3"));
    assert_eq!(waiting["result"]["isError"], false, "{waiting}");
    let text = text_of(&waiting);
    assert!(text.starts_with("waiting:") && text.contains(&ids[2]), "{text}");
    for named in ["alpha", "beta"] {
        assert!(text.contains(named), "a reason for {named}: {text}");
    }
    let item = ledger.read().unwrap().get(&ids[2]).unwrap().clone();
    assert_eq!(item.state, State::Waiting);
    assert_eq!(
        item.reasons,
        [
            (None, Why::HostFull { working: 1, limit: 1 }),
            (Some("alpha".to_string()), Why::OwnerFull { ours: 1, workers: 1 }),
            (Some("beta".to_string()), Why::OwnerFull { ours: 1, workers: 1 })
        ]
    );
    assert_eq!(sim.began(), 2);

    // The person raises alpha to two workers (the stepper of its row). The timer of the window goes through what waits and begins the call on alpha, without the Manager asking again. Asked again,
    // the Manager is told that pane, and the two Threads that were at work stay where they are.
    settings(&sim, &mut file, "alpha", Some(2), None);
    sim.tick(60);
    drive::tick(&ledger, &*sim).unwrap();
    assert!(matches!(stands(&ledger, &ids[2]), State::Started { computer: Some(ref name), pane: 11, .. } if name == "alpha"));
    for _ in 0..2 {
        let again = call_tool(&server, "agent_start", call("fill-3"));
        assert_eq!(again["result"]["isError"], false, "{again}");
        assert_eq!(text_of(&again).lines().next(), Some("11"), "{}", text_of(&again));
        sim.tick(30);
        drive::tick(&ledger, &*sim).unwrap();
    }
    assert!(matches!(stands(&ledger, &ids[2]), State::Started { computer: Some(ref name), pane: 11, .. } if name == "alpha"));
    assert!(matches!(stands(&ledger, &ids[0]), State::Started { computer: Some(ref name), pane: 10, .. } if name == "alpha"));
    assert!(matches!(stands(&ledger, &ids[1]), State::Started { computer: Some(ref name), pane: 10, .. } if name == "beta"));
    assert_eq!((sim.began(), sent_to(&sim, "alpha"), sent_to(&sim, "beta")), (3, vec![ids[0].clone(), ids[2].clone()], vec![ids[1].clone()]));
}

#[test]
fn a_computer_taken_back_in_settings_and_one_at_another_commit_make_the_call_wait_with_both_reasons_until_one_is_given_back() {
    let (repo, sim, mut file) = allowed_in_settings("taken-back");
    let (first_commit, head) = commits(&repo);
    // Beta is taken back with its switch: its entry stays in the file, with no workers and the folder it had. Alpha holds the project at another commit.
    settings(&sim, &mut file, "beta", Some(0), None);
    let kept: Vec<(String, u32, Vec<String>)> = sim.allowed.lock().unwrap().iter().map(|one| (one.name.clone(), one.workers, one.folders.clone())).collect();
    assert_eq!(kept, [("alpha".to_string(), 1, vec![FOLDER.to_string()]), ("beta".to_string(), 0, vec![FOLDER.to_string()])], "{file}");
    sim.with(Some("alpha"), |host| host.folders[0].seen = Found::Repo { first: first_commit.clone(), head: "0000000".to_string(), dirty: false });
    let ledger = crate::testkit::dispatch_sim::store(&sim, "anywhere-taken-back");
    let server = server(&Options::default(), &cursio(&sim, &ledger));
    let call = |key: &str| json!({ "command": "claude", "anywhere": true, "idem": key, "cwd": repo.to_str().unwrap(), "prompt": "Review it" });
    let (first, second) = (id_from(MANAGER, "back-1"), id_from(MANAGER, "back-2"));

    // This Computer being full is the one reason that waiting mends, so the call waits, and says what is the matter with each of the three.
    let waiting = call_tool(&server, "agent_start", call("back-1"));
    assert_eq!(waiting["result"]["isError"], false, "{waiting}");
    let text = text_of(&waiting);
    assert!(text.starts_with("waiting:") && text.contains(&first), "{text}");
    for named in ["alpha", "beta"] {
        assert!(text.contains(named), "a reason for {named}: {text}");
    }
    let item = ledger.read().unwrap().get(&first).unwrap().clone();
    assert_eq!(item.state, State::Waiting);
    assert_eq!(item.reasons.len(), 3, "{:?}", item.reasons);
    assert!(matches!(item.reasons[0].1, Why::HostFull { working: 1, limit: 1 }), "{:?}", item.reasons);
    assert!(matches!(&item.reasons[1], (Some(name), Why::Revision { there, here, .. }) if name == "alpha" && there == "0000000" && *here == head), "{:?}", item.reasons);
    assert!(matches!(&item.reasons[2], (Some(name), Why::NotAllowed) if name == "beta"), "{:?}", item.reasons);
    assert_eq!(sim.began(), 0);

    // The person gives beta back with its switch, to the one worker it had: the same call begins on beta, once, and alpha is not touched.
    settings(&sim, &mut file, "beta", Some(1), None);
    for _ in 0..2 {
        let made = call_tool(&server, "agent_start", call("back-1"));
        assert_eq!(made["result"]["isError"], false, "{made}");
        assert_eq!(text_of(&made).lines().next(), Some("10"), "{}", text_of(&made));
    }
    assert!(matches!(stands(&ledger, &first), State::Started { computer: Some(ref name), pane: 10, .. } if name == "beta"));
    assert_eq!((sim.began(), sent_to(&sim, "alpha"), sent_to(&sim, "beta")), (1, Vec::<String>::new(), vec![first.clone()]));

    // Alpha holds the project at the commit later: a call with a new key goes to alpha, the first that fits, and the worker on beta stays where it is.
    sim.with(Some("alpha"), |host| host.folders[0].seen = Found::Repo { first: first_commit.clone(), head: head.clone(), dirty: false });
    let made = call_tool(&server, "agent_start", call("back-2"));
    assert_eq!(made["result"]["isError"], false, "{made}");
    assert!(matches!(stands(&ledger, &second), State::Started { computer: Some(ref name), pane: 10, .. } if name == "alpha"));
    assert!(matches!(stands(&ledger, &first), State::Started { computer: Some(ref name), pane: 10, .. } if name == "beta"));
    assert_eq!((sim.began(), sent_to(&sim, "alpha"), sent_to(&sim, "beta")), (2, vec![second], vec![first]));
}

#[test]
fn a_call_is_refused_when_nothing_that_settings_allowed_can_take_it_and_a_new_call_begins_once_a_computer_is_given_back() {
    let (repo, sim, mut file) = allowed_in_settings("nothing-left");
    let (first_commit, head) = commits(&repo);
    // This Computer has not the agent, alpha holds the project at another commit and beta is taken back: none of the three is a reason that waiting mends.
    sim.with(None, |host| host.agent.as_mut().unwrap().found = false);
    sim.with(Some("alpha"), |host| host.folders[0].seen = Found::Repo { first: first_commit.clone(), head: "0000000".to_string(), dirty: false });
    settings(&sim, &mut file, "beta", Some(0), None);
    let ledger = crate::testkit::dispatch_sim::store(&sim, "anywhere-nothing-left");
    let server = server(&Options::default(), &cursio(&sim, &ledger));
    let call = |key: &str| json!({ "command": "claude", "anywhere": true, "idem": key, "cwd": repo.to_str().unwrap(), "prompt": "Fix it" });
    let (first, second) = (id_from(MANAGER, "none-1"), id_from(MANAGER, "none-2"));

    let refused = call_tool(&server, "agent_start", call("none-1"));
    assert_eq!(refused["result"]["isError"], true, "{refused}");
    let text = text_of(&refused);
    assert!(text.starts_with("refused:"), "{text}");
    for named in ["alpha", "beta"] {
        assert!(text.contains(named), "a reason for {named}: {text}");
    }
    let item = ledger.read().unwrap().get(&first).unwrap().clone();
    assert!(matches!(item.state, State::Refused { .. }), "{:?}", item.state);
    assert_eq!(item.reasons.len(), 3, "{:?}", item.reasons);
    assert!(matches!(&item.reasons[0], (None, Why::NoAgent { agent }) if agent == "claude"), "{:?}", item.reasons);
    assert!(matches!(&item.reasons[1], (Some(name), Why::Revision { there, here, .. }) if name == "alpha" && there == "0000000" && *here == head), "{:?}", item.reasons);
    assert!(matches!(&item.reasons[2], (Some(name), Why::NotAllowed) if name == "beta"), "{:?}", item.reasons);
    assert_eq!((sim.began(), sent_to(&sim, "alpha"), sent_to(&sim, "beta")), (0, Vec::<String>::new(), Vec::<String>::new()));

    // The person gives beta back. The call that was refused is that refusal still (its key is that call), and a call with a new key begins one worker on beta, the only Computer that fits.
    settings(&sim, &mut file, "beta", Some(1), None);
    let same = call_tool(&server, "agent_start", call("none-1"));
    assert_eq!((same["result"]["isError"].clone(), text_of(&same)), (json!(true), text));
    assert_eq!((ledger.read().unwrap().items.len(), sim.began()), (1, 0));
    let made = call_tool(&server, "agent_start", call("none-2"));
    assert_eq!(made["result"]["isError"], false, "{made}");
    assert_eq!(text_of(&made).lines().next(), Some("10"), "{}", text_of(&made));
    assert!(matches!(stands(&ledger, &second), State::Started { computer: Some(ref name), pane: 10, .. } if name == "beta"));
    assert_eq!((sim.began(), sent_to(&sim, "alpha"), sent_to(&sim, "beta")), (1, Vec::<String>::new(), vec![second]));
}

#[test]
fn a_call_that_waits_is_begun_by_the_timer_where_the_person_allows_it_then_and_is_never_begun_twice_or_moved() {
    let (repo, sim, mut file) = allowed_in_settings("admitted");
    // Nothing has room: this Computer is at its limit of Threads, and so are alpha and beta, the two that the person allowed.
    for name in ["alpha", "beta"] {
        sim.with(Some(name), |host| {
            host.working = Some(1);
            host.limit = Some(1);
        });
    }
    let ledger = crate::testkit::dispatch_sim::store(&sim, "anywhere-admitted");
    let server = server(&Options::default(), &cursio(&sim, &ledger));
    let call = |key: &str| json!({ "command": "claude", "anywhere": true, "idem": key, "cwd": repo.to_str().unwrap(), "prompt": "Build it" });
    let (first, second) = (id_from(MANAGER, "admit-1"), id_from(MANAGER, "admit-2"));

    // The call waits, says why for each of the two Computers, and begins nothing.
    let waiting = call_tool(&server, "agent_start", call("admit-1"));
    assert_eq!(waiting["result"]["isError"], false, "{waiting}");
    let text = text_of(&waiting);
    assert!(text.starts_with("waiting:") && text.contains(&first), "{text}");
    for named in ["alpha", "beta"] {
        assert!(text.contains(named), "a reason for {named}: {text}");
    }
    assert_eq!(sim.began(), 0);

    // While it waits the person takes alpha back, and then alpha and beta both have room. The timer of the window goes through what waits: what was allowed when the call was made is read
    // again, alpha is not allowed any more, and the call begins on beta, the only Computer that is. Alpha is never asked to start anything.
    settings(&sim, &mut file, "alpha", Some(0), None);
    for name in ["alpha", "beta"] {
        sim.with(Some(name), |host| {
            host.working = Some(0);
            host.limit = Some(0);
        });
    }
    sim.tick(60);
    drive::tick(&ledger, &*sim).unwrap();
    assert!(matches!(stands(&ledger, &first), State::Started { computer: Some(ref name), pane: 10, .. } if name == "beta"));
    assert_eq!((sim.began(), sent_to(&sim, "alpha"), sent_to(&sim, "beta")), (1, Vec::<String>::new(), vec![first.clone()]));

    // The Manager asks again and the timer goes on: the same call is the same Thread on beta, and nothing is begun a second time or moved.
    for _ in 0..2 {
        let again = call_tool(&server, "agent_start", call("admit-1"));
        assert_eq!(text_of(&again).lines().next(), Some("10"), "{}", text_of(&again));
        sim.tick(30);
        drive::tick(&ledger, &*sim).unwrap();
    }
    assert_eq!((ledger.read().unwrap().items.len(), sim.began(), sent_to(&sim, "alpha"), sent_to(&sim, "beta")), (1, 1, Vec::<String>::new(), vec![first.clone()]));

    // A second call finds beta at the one worker it was given, alpha taken back and this Computer full: it waits, and the reason for each is the one that is true now.
    let waits = call_tool(&server, "agent_start", call("admit-2"));
    assert_eq!(waits["result"]["isError"], false, "{waits}");
    let item = ledger.read().unwrap().get(&second).unwrap().clone();
    assert_eq!(item.state, State::Waiting);
    assert_eq!(
        item.reasons,
        [
            (None, Why::HostFull { working: 1, limit: 1 }),
            (Some("alpha".to_string()), Why::NotAllowed),
            (Some("beta".to_string()), Why::OwnerFull { ours: 1, workers: 1 })
        ]
    );

    // The person gives alpha back, to one worker. The timer begins the second call there, once, and the Thread that is at work on beta stays where it is.
    settings(&sim, &mut file, "alpha", Some(1), None);
    sim.tick(60);
    drive::tick(&ledger, &*sim).unwrap();
    assert!(matches!(stands(&ledger, &second), State::Started { computer: Some(ref name), pane: 10, .. } if name == "alpha"));
    assert!(matches!(stands(&ledger, &first), State::Started { computer: Some(ref name), pane: 10, .. } if name == "beta"));
    assert_eq!((sim.began(), sent_to(&sim, "alpha"), sent_to(&sim, "beta")), (2, vec![second.clone()], vec![first.clone()]));
}

#[test]
fn a_call_that_waited_and_is_refused_where_it_was_admitted_ends_there_and_is_not_tried_on_the_other_computer() {
    let (repo, sim, _file) = allowed_in_settings("refused-late");
    for name in ["alpha", "beta"] {
        sim.with(Some(name), |host| {
            host.working = Some(1);
            host.limit = Some(1);
        });
    }
    let ledger = crate::testkit::dispatch_sim::store(&sim, "anywhere-refused-late");
    let server = server(&Options::default(), &cursio(&sim, &ledger));
    let call = json!({ "command": "claude", "anywhere": true, "idem": "late-1", "cwd": repo.to_str().unwrap(), "prompt": "Fix it" });
    let id = id_from(MANAGER, "late-1");

    let waiting = call_tool(&server, "agent_start", call.clone());
    assert_eq!(waiting["result"]["isError"], false, "{waiting}");
    assert!(text_of(&waiting).starts_with("waiting:"), "{}", text_of(&waiting));

    // While it waits what the Manager may do is taken back, and alpha, which has room first, says no to a start for it. The start is rechecked by the Computer it goes to: the call ends there
    // as every refused start does, nothing began, and beta, which could have taken it, is not tried: a refusal for want of access is final.
    let said = "refused: pane 7 may not start agents on alpha";
    sim.with(Some("alpha"), |host| {
        host.start = Start::Refuses(said.to_string());
        host.working = Some(0);
        host.limit = Some(0);
    });
    sim.tick(60);
    drive::tick(&ledger, &*sim).unwrap();
    assert_eq!(stands(&ledger, &id), State::Refused { why: said.to_string() });
    assert_eq!((sim.began(), sent_to(&sim, "alpha"), sent_to(&sim, "beta")), (0, vec![id.clone()], Vec::<String>::new()), "alpha was asked once and said no");

    // Beta has room too, the timer goes on and the Manager asks again: it is told that refusal again, and nothing more is asked of either Computer.
    sim.with(Some("beta"), |host| {
        host.working = Some(0);
        host.limit = Some(0);
    });
    for _ in 0..2 {
        sim.tick(60);
        drive::tick(&ledger, &*sim).unwrap();
        let again = call_tool(&server, "agent_start", call.clone());
        assert_eq!(again["result"]["isError"], true, "{again}");
        assert!(text_of(&again).starts_with(said), "{}", text_of(&again));
    }
    assert_eq!((ledger.read().unwrap().items.len(), sim.began(), sent_to(&sim, "alpha"), sent_to(&sim, "beta")), (1, 0, vec![id.clone()], Vec::<String>::new()));
}

#[test]
fn a_call_that_asks_to_wait_and_to_go_anywhere_is_refused_whole_before_anything_is_queued() {
    let (repo, sim, _file) = allowed_in_settings("no-wait");
    let ledger = crate::testkit::dispatch_sim::store(&sim, "anywhere-no-wait");
    let server = server(&Options::default(), &cursio(&sim, &ledger));
    let call = |wait: bool| json!({ "command": "claude", "anywhere": true, "wait": wait, "idem": "wait-1", "cwd": repo.to_str().unwrap(), "prompt": "Build it" });
    let id = id_from(MANAGER, "wait-1");

    // A call cannot wait for the worker and be placed anywhere: it is refused with the way to see how it stands, and no assignment is made, so nothing waits for a Computer behind its back.
    let refused = call_tool(&server, "agent_start", call(true));
    assert_eq!(refused["result"]["isError"], true, "{refused}");
    let text = text_of(&refused);
    assert!(text.contains("does not wait") && text.contains("--idem"), "{text}");
    assert_eq!((ledger.read().unwrap().items.len(), sim.began()), (0, 0), "nothing was queued and nothing began");

    // The same call without it is placed: this Computer is full, so it goes to alpha, the first that was allowed, once.
    let made = call_tool(&server, "agent_start", call(false));
    assert_eq!(made["result"]["isError"], false, "{made}");
    assert_eq!(text_of(&made).lines().next(), Some("10"), "{}", text_of(&made));
    assert!(matches!(stands(&ledger, &id), State::Started { computer: Some(ref name), pane: 10, .. } if name == "alpha"));
    assert_eq!((ledger.read().unwrap().items.len(), sim.began(), sent_to(&sim, "alpha"), sent_to(&sim, "beta")), (1, 1, vec![id], Vec::<String>::new()));
}
