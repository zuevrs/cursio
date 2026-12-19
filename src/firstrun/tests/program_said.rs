//! The first screen shows an agent whose program the person said (`[agent_program]`, which Settings writes) by that program and by no other, as its first Thread starts it. While the file that was
//! said is not there, a valid file of the agent's own name on the PATH is no stand-in for it; once the file is put back the row is that file; when the line names another file the row follows it,
//! and when the line is taken out the agent is the PATH's again with what the session kept of it. Nothing that a line says is run, asked, or given to the person's shell while the screen looks.
//! The programs are files of this test's own (a shell script each, which leaves a mark where it is run), and the folders, the session and the shell are the test's own too.

use super::*;
use std::sync::mpsc;

fn a_session() -> Known {
    Arc::new(Mutex::new(HashMap::new()))
}

/// The lines of a config that say that `program` is the program of `agent`.
fn said(agent: Agent, program: &Path) -> BTreeMap<String, String> {
    BTreeMap::from([(agent.spec().key.to_string(), program.display().to_string())])
}

fn row_of(agent: Agent, dirs: &[PathBuf], session: &Known, lines: &BTreeMap<String, String>) -> Row {
    rows_in(dirs, session, lines).into_iter().find(|row| row.agent == agent).expect("every agent has a row")
}

fn answered(version: &str) -> Probe {
    Probe::Answered { version: Some(version.into()), signed_in: Some(true) }
}

/// What a row says of its program: whether it is here, which file, and what is known of it.
fn shown(row: &Row) -> (bool, Option<PathBuf>, Probe) {
    (row.here, row.program.clone(), row.probe.clone())
}

/// Everything that a look at `rows` tells up to `Done`, asked of what `asking` is made of.
fn told_by(rows: &[Row], asking: Asking) -> Vec<Found> {
    let (tell, told) = mpsc::channel();
    let tell = Mutex::new(tell);
    probe_in_background_with(rows, None, asking, move |found| {
        let _ = tell.lock().unwrap().send(found);
    });
    let mut all = Vec::new();
    loop {
        match told.recv_timeout(Duration::from_secs(60)).expect("the last thing told is Done") {
            Found::Done => return all,
            found => all.push(found),
        }
    }
}

#[cfg(unix)]
#[test]
fn a_file_on_the_path_is_no_stand_in_for_a_program_that_was_said_and_the_row_follows_the_line_as_the_file_comes_and_changes() {
    let (path, away, empty) = (temp("said-path"), temp("said-away"), temp("said-empty"));
    let session = a_session();
    let on_path = stand_in(&path, Agent::Codex.word(), "echo 'codex 1.0'");
    let wanted = away.join("my-codex");
    let row = |lines: &BTreeMap<String, String>| row_of(Agent::Codex, &[path.clone()], &session, lines);
    let here_by_path = row_of(Agent::Codex, &[path.clone()], &a_session(), &BTreeMap::new());
    let not_here = row_of(Agent::Codex, &[empty.clone()], &a_session(), &BTreeMap::new());
    assert!(here_by_path.here && !not_here.here, "the baselines: the file on the PATH is the agent's, and an empty folder has none");

    // Nothing is said: the file on the PATH is the program, and what the session kept of it is told at once.
    session.lock().unwrap().insert(Agent::Codex, Kept { program: on_path.clone(), probe: answered("1.0") });
    assert_eq!(shown(&row(&BTreeMap::new())), (true, Some(on_path.clone()), answered("1.0")));

    // A line names a file that is not there, and the valid file on the PATH is: the agent is not here. Its row says nothing of what the PATH has, and its hooks stand as an agent's that is not here.
    let absent = row(&said(Agent::Codex, &wanted));
    assert_eq!(shown(&absent), (false, None, Probe::NotAsked), "the file of the PATH is no stand-in for the one that was said");
    assert_eq!(absent.hooks, not_here.hooks);

    // The file is put back where the line says: the agent is here by that file, and not by the one on the PATH.
    let restored = stand_in(&away, "my-codex", "echo 'codex 2.0'");
    assert_eq!(restored, wanted);
    let back = row(&said(Agent::Codex, &wanted));
    assert_eq!(shown(&back), (true, Some(wanted.clone()), Probe::NotAsked));
    assert_eq!(back.hooks, here_by_path.hooks, "its hooks stand as an agent's that is here");

    // The line is changed to another file that is there: the row follows it.
    let other = stand_in(&away, "other-codex", "echo 'codex 3.0'");
    assert_eq!(shown(&row(&said(Agent::Codex, &other))), (true, Some(other.clone()), Probe::NotAsked));

    // To a file that is there and cannot be run, to a file that is not there, and to a folder: the agent is not here, though the file before it and the one on the PATH both are.
    let plain = away.join("not-a-program");
    std::fs::write(&plain, "#!/bin/sh\n").expect("a file");
    for (why, program) in [("a file that cannot be run", plain), ("a file that is not there", away.join("no-codex")), ("a folder", away.clone())] {
        assert_eq!(shown(&row(&said(Agent::Codex, &program))), (false, None, Probe::NotAsked), "{why}");
    }

    // The file of the line is taken away: the agent is not here, and the file that was put back is not told by what the one before it said.
    std::fs::remove_file(&restored).expect("a file to remove");
    assert_eq!(shown(&row(&said(Agent::Codex, &wanted))), (false, None, Probe::NotAsked));

    // The line is taken out: the program is the PATH's again, with what the session kept of that file (nothing was kept of the files of the line).
    assert_eq!(shown(&row(&BTreeMap::new())), (true, Some(on_path.clone()), answered("1.0")));
    assert_eq!(session.lock().unwrap().get(&Agent::Codex).map(|kept| kept.program.clone()), Some(on_path), "the session was not touched by the lines");
    for dir in [path, away, empty] {
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[cfg(unix)]
#[test]
fn a_line_of_one_agent_leaves_the_rows_of_the_others_as_they_were() {
    let (path, away) = (temp("said-others"), temp("said-others-away"));
    let session = a_session();
    stand_in(&path, Agent::Codex.word(), "echo 'codex 1.0'");
    stand_in(&path, Agent::Pi.word(), "echo 'pi 0.5'");
    let rows = |lines: &BTreeMap<String, String>| rows_in(&[path.clone()], &session, lines);
    let before = rows(&BTreeMap::new());
    let after = rows(&said(Agent::Codex, &away.join("no-codex")));
    let others = |rows: &[Row]| rows.iter().filter(|row| row.agent != Agent::Codex).cloned().collect::<Vec<_>>();
    assert_eq!(others(&after), others(&before), "the other agents are the PATH's, as they were");
    assert!(after.iter().any(|row| row.agent == Agent::Pi && row.here), "Pi is here by its file on the PATH");
    assert_eq!(after.len(), before.len(), "and no agent has gone from the list");
    for dir in [path, away] {
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[cfg(unix)]
#[test]
fn nothing_that_a_line_says_is_run_and_the_shell_is_not_asked_for_it_while_the_screen_looks() {
    let (path, away) = (temp("said-quiet"), temp("said-quiet-away"));
    let session = a_session();
    let mark = |name: &str| away.join(format!("ran-{name}"));
    let marking = |name: &str| format!("touch '{}'\necho '{name} 1.0'", mark(name).display());
    // A program for each of: the file that the line says, a file of the same agent's own name on the PATH, and an agent that no line is said for, which is asked as it always was.
    let said_file = stand_in(&away, "my-codex", &marking("said"));
    stand_in(&path, Agent::Codex.word(), &marking("path"));
    stand_in(&path, Agent::Pi.word(), &marking("pi"));
    let words: Arc<Mutex<Vec<String>>> = Arc::default();
    let heard = words.clone();
    let asking = Asking {
        shell: Arc::new(move |asked: &[String]| {
            heard.lock().unwrap().extend(asked.iter().cloned());
            agents::ShellHas::default()
        }),
        program: Arc::new(probe),
        used: Arc::new(|_: Agent| None),
        known: session.clone(),
    };

    // Codex is here by the file of its line: the look makes its row, and then asks the programs, really, as the first screen does.
    let rows = rows_in(&[path.clone()], &session, &said(Agent::Codex, &said_file));
    assert_eq!(shown(rows.iter().find(|row| row.agent == Agent::Codex).expect("a row")), (true, Some(said_file.clone()), Probe::NotAsked));
    let told = told_by(&rows, asking.clone());
    assert!(mark("pi").exists(), "the stand-ins leave their mark: the program of an agent that nothing is said of was run, as the first screen runs it");
    assert!(!mark("said").exists(), "the program that the line names was not run");
    assert!(!mark("path").exists(), "the program of the agent's own name on the PATH was not run in its place");
    assert!(told.iter().all(|found| !matches!(found, Found::Probed(Agent::Codex, _) | Found::ByShell(Agent::Codex))), "nothing is told of Codex: {told:?}");
    assert!(!words.lock().unwrap().iter().any(|word| word == Agent::Codex.word()), "the shell was not asked for the program of Codex: {:?}", words.lock().unwrap());

    // The line names a file that is not there: the same, and the program of the agent's own name on the PATH is still not looked for by the shell in its place.
    std::fs::remove_file(&said_file).expect("a file to remove");
    let rows = rows_in(&[path.clone()], &session, &said(Agent::Codex, &said_file));
    assert_eq!(shown(rows.iter().find(|row| row.agent == Agent::Codex).expect("a row")), (false, None, Probe::NotAsked));
    let told = told_by(&rows, asking);
    assert!(!mark("said").exists() && !mark("path").exists(), "nothing that the line names, or that has the name of the agent, was run");
    assert!(told.iter().all(|found| !matches!(found, Found::Probed(Agent::Codex, _) | Found::ByShell(Agent::Codex))), "nothing is told of Codex: {told:?}");
    assert!(!words.lock().unwrap().iter().any(|word| word == Agent::Codex.word()), "the shell was not asked for Codex: {:?}", words.lock().unwrap());
    for dir in [path, away] {
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[cfg(unix)]
#[test]
fn a_line_that_is_no_program_and_its_words_says_nothing_and_is_never_run() {
    let (path, away) = (temp("said-syntax"), temp("said-syntax-away"));
    let session = a_session();
    stand_in(&path, Agent::Codex.word(), "echo 'codex 1.0'");
    let marker = away.join("ran-by-the-line");
    let before = row_of(Agent::Codex, &[path.clone()], &session, &BTreeMap::new());
    assert!(before.here, "the baseline: the agent's own program is on the PATH");
    // What is for a shell (a list, a pipe, a substitution, a redirection), an option for a program, an assignment, and no line at all: each is told by the catalogue and the agent starts as it did, so the first
    // screen says what it says with no line, and nothing of what was written is run.
    let lines = [
        format!("touch {}; {}", marker.display(), Agent::Codex.word()),
        format!("{} | tee {}", Agent::Codex.word(), marker.display()),
        format!("$(touch {})", marker.display()),
        format!("{} > {}", Agent::Codex.word(), marker.display()),
        format!("--acp {}", Agent::Codex.word()),
        format!("A=b {}", Agent::Codex.word()),
        String::new(),
        "   ".to_string(),
    ];
    for line in lines {
        let lines = BTreeMap::from([(Agent::Codex.spec().key.to_string(), line.clone())]);
        assert_eq!(row_of(Agent::Codex, &[path.clone()], &session, &lines), before, "{line:?}");
    }
    assert!(!marker.exists(), "nothing that a line says is run to tell whether it is a program");
    for dir in [path, away] {
        let _ = std::fs::remove_dir_all(dir);
    }
}

fn at(agent: Agent, file: &str, probe: Probe) -> Row {
    Row { agent, here: true, program: Some(PathBuf::from(file)), probe, hooks: Standing::Done }
}

fn absent(agent: Agent, probe: Probe) -> Row {
    Row { agent, here: false, program: None, probe, hooks: Standing::Open }
}

#[test]
fn a_row_that_stands_on_a_line_follows_the_look_whichever_way_it_moved_and_the_others_only_come() {
    let said = |file: &str| at(Agent::Codex, file, Probe::NotAsked);
    let take = |rows: Vec<Row>, now: Vec<Row>| {
        let mut rows = rows;
        take_in(&mut rows, now);
        rows
    };

    // The file of the line is gone, or another file is named: the row follows the look, a file that is there no more as well (the look at one file is exact).
    assert_eq!(take(vec![said("/said/codex")], vec![absent(Agent::Codex, Probe::NotAsked)]), [absent(Agent::Codex, Probe::NotAsked)]);
    assert_eq!(take(vec![said("/said/codex")], vec![said("/other/codex")]), [said("/other/codex")]);
    assert_eq!(take(vec![absent(Agent::Codex, Probe::NotAsked)], vec![said("/said/codex")]), [said("/said/codex")], "the file is put back");
    assert_eq!(take(vec![said("/said/codex")], vec![said("/said/codex")]), [said("/said/codex")], "the same file is the same row");

    // The line is put in naming the file that the PATH had, or taken out when the PATH has that file: the row is not asked the one time and is asked the other, though no file moved.
    let asked = at(Agent::Codex, "/bin/codex", answered("1.0"));
    assert_eq!(take(vec![asked.clone()], vec![said("/bin/codex")]), [said("/bin/codex")], "a line is put in: nothing is run from now");
    assert_eq!(take(vec![said("/bin/codex")], vec![at(Agent::Codex, "/bin/codex", Probe::Pending)]), [at(Agent::Codex, "/bin/codex", Probe::Pending)], "the line is taken out: it is asked");
    // The line is taken out and the PATH has nothing: the agent is not here.
    assert_eq!(take(vec![said("/said/codex")], vec![absent(Agent::Codex, Probe::Pending)]), [absent(Agent::Codex, Probe::Pending)]);

    // A row that no line stands under: an agent that came is taken in, and one that the look does not find stays (a folder that did not answer is no word that it is gone).
    assert_eq!(take(vec![absent(Agent::Pi, Probe::Pending)], vec![at(Agent::Pi, "/bin/pi", Probe::Pending)]), [at(Agent::Pi, "/bin/pi", Probe::Pending)]);
    let pi = at(Agent::Pi, "/bin/pi", answered("0.5"));
    assert_eq!(take(vec![pi.clone()], vec![absent(Agent::Pi, Probe::Pending)]), [pi.clone()]);
    assert_eq!(take(vec![pi.clone()], vec![at(Agent::Pi, "/bin/pi", Probe::Pending)]), [pi.clone()], "the same file keeps what it answered");

    // The row of one agent is the only one that moves.
    let rows = take(vec![said("/said/codex"), pi.clone()], vec![absent(Agent::Codex, Probe::NotAsked), absent(Agent::Pi, Probe::Pending)]);
    assert_eq!(rows, [absent(Agent::Codex, Probe::NotAsked), pi]);
}

#[test]
fn a_row_that_stands_on_a_line_is_never_asked_and_its_agent_is_not_looked_for_by_the_shell() {
    let (session, asked) = (a_session(), Arc::new(Mutex::new(Vec::<PathBuf>::new())));
    let words: Arc<Mutex<Vec<String>>> = Arc::default();
    let (counted, heard) = (asked.clone(), words.clone());
    let asking = Asking {
        shell: Arc::new(move |wanted: &[String]| {
            heard.lock().unwrap().extend(wanted.iter().cloned());
            agents::ShellHas::default()
        }),
        program: Arc::new(move |_: Agent, file: &Path, _: Option<&Path>| {
            counted.lock().unwrap().push(file.to_path_buf());
            answered("9.9")
        }),
        used: Arc::new(|_: Agent| None),
        known: session,
    };
    // Claude Code is here by the file of its line, Codex is not (the file of its line is not there), Pi is here and nothing is said of it, and Gemini CLI is not here and nothing is said of it.
    let rows = [
        at(Agent::Claude, "/said/claude", Probe::NotAsked),
        absent(Agent::Codex, Probe::NotAsked),
        at(Agent::Pi, "/bin/pi", Probe::Pending),
        absent(Agent::Gemini, Probe::Pending),
    ];
    let told = told_by(&rows, asking);
    assert_eq!(told, [Found::Probed(Agent::Pi, answered("9.9"))], "only the agent that nothing is said of is asked");
    assert_eq!(*asked.lock().unwrap(), [PathBuf::from("/bin/pi")], "and no file of a line is asked");
    // A scripted run looks at its own PATH alone and asks no shell at all (`CURSIO_PATH_ONLY`): the one that is not here is asked of the shell everywhere else, and the ones whose line is said are not.
    let only_path = std::env::var_os("CURSIO_PATH_ONLY").is_some_and(|value| !value.is_empty());
    let words = words.lock().unwrap().clone();
    assert_eq!(words, if only_path { Vec::new() } else { vec![Agent::Gemini.word().to_string()] }, "the shell is asked for the agent that is not here and has no line, and for no agent that has one");
}
