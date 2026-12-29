//! What the session keeps of an agent is the answer of the file that gave it. An agent whose program is now another file (a path that was mended, a copy that is first on the PATH now, the
//! one that the person's shell has) is asked afresh and is never answered by what an earlier file said, whether that was a success or a failure; the same file is still told at once, and
//! what is kept of the other agents stays. The programs are stand-ins that count which files they are asked (nothing is run) and the session, the shell and the folders are the test's own.

use super::*;
use std::sync::mpsc;

type Asked = Arc<Mutex<Vec<PathBuf>>>;

fn here_at(agent: Agent, file: &str) -> Row {
    Row { agent, here: true, program: Some(PathBuf::from(file)), probe: Probe::Pending, hooks: Standing::Done }
}

fn not_here(agent: Agent) -> Row {
    Row { agent, here: false, program: None, probe: Probe::Pending, hooks: Standing::Open }
}

fn answered(version: &str) -> Probe {
    Probe::Answered { version: Some(version.into()), signed_in: Some(true) }
}

fn broken() -> Probe {
    Probe::Broken("it ended with exit code 127: a program that it needs was not found".into())
}

fn a_session() -> Known {
    Arc::new(Mutex::new(HashMap::new()))
}

fn files(asked: &Asked) -> Vec<String> {
    asked.lock().unwrap().iter().map(|file| file.display().to_string()).collect()
}

/// Everything that a look at `rows` tells up to `Done`, over `session`, with the programs that `says` of each file, and with `shell` for what the person's shell has. The files that were asked
/// are put in `asked`, in the order that they were asked.
fn told_of_a_look(rows: &[Row], session: &Known, shell: agents::ShellHas, says: impl Fn(&Path) -> Probe + Send + Sync + 'static, asked: &Asked) -> Vec<Found> {
    let counted = asked.clone();
    let program: AskProgram = Arc::new(move |_: Agent, file: &Path, _: Option<&Path>| {
        counted.lock().unwrap().push(file.to_path_buf());
        says(file)
    });
    let asking = Asking { shell: Arc::new(move |_: &[String]| shell.clone()), program, used: Arc::new(|_: Agent| None), known: session.clone() };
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

fn look(rows: &[Row], session: &Known, says: impl Fn(&Path) -> Probe + Send + Sync + 'static, asked: &Asked) -> Vec<Found> {
    told_of_a_look(rows, session, agents::ShellHas::default(), says, asked)
}

#[test]
fn an_answer_kept_of_one_file_is_told_of_that_file_at_once_and_is_not_told_of_another_file_of_the_same_agent() {
    let (session, asked) = (a_session(), Asked::default());
    let first = look(&[here_at(Agent::Codex, "/stand-in/old/codex")], &session, |_| answered("1.0"), &asked);
    assert_eq!(first, [Found::Probed(Agent::Codex, answered("1.0"))]);

    // The same file: the session's answer, and the program is not asked again, whatever it would say now.
    let same = look(&[here_at(Agent::Codex, "/stand-in/old/codex")], &session, |_| answered("9.9"), &asked);
    assert_eq!(same, first, "the same file is the session's answer");
    assert_eq!(files(&asked), ["/stand-in/old/codex"], "and it was asked once");

    // Another file: the agent's program is not the one that gave the answer, so it is asked, and what it says is told.
    let other = look(&[here_at(Agent::Codex, "/stand-in/new/codex")], &session, |_| answered("2.0"), &asked);
    assert_eq!(other, [Found::Probed(Agent::Codex, answered("2.0"))], "not the old file's success");
    assert_eq!(files(&asked), ["/stand-in/old/codex", "/stand-in/new/codex"]);
}

#[test]
fn a_file_that_could_not_be_run_is_asked_again_and_the_mended_file_answers_and_is_kept_for_itself() {
    let (session, asked) = (a_session(), Asked::default());
    // The path that was given cannot be run: it is told, and nothing is kept of it, for the person may mend it.
    let typed = look(&[here_at(Agent::Pi, "/stand-in/typed/pi")], &session, |_| broken(), &asked);
    assert_eq!(typed, [Found::Probed(Agent::Pi, broken())]);
    let again = look(&[here_at(Agent::Pi, "/stand-in/typed/pi")], &session, |_| broken(), &asked);
    assert_eq!(again, typed);
    assert_eq!(files(&asked).len(), 2, "a failure is asked again each time");

    // The mended path answers, and is kept.
    let mended = look(&[here_at(Agent::Pi, "/stand-in/mended/pi")], &session, |_| answered("0.5"), &asked);
    assert_eq!(mended, [Found::Probed(Agent::Pi, answered("0.5"))]);
    let calm = look(&[here_at(Agent::Pi, "/stand-in/mended/pi")], &session, |_| broken(), &asked);
    assert_eq!(calm, mended, "the mended file is told at once");
    assert_eq!(files(&asked).len(), 3);

    // The file that could not be run is not answered by the success of the one that could: it says what it says now.
    let typed = look(&[here_at(Agent::Pi, "/stand-in/typed/pi")], &session, |_| broken(), &asked);
    assert_eq!(typed, [Found::Probed(Agent::Pi, broken())], "the success of the mended file is not the typed file's");
    assert_eq!(files(&asked).len(), 4, "the typed file was asked");
}

#[test]
fn a_changed_file_of_one_agent_leaves_what_is_kept_of_the_others_as_it_was() {
    let (session, asked) = (a_session(), Asked::default());
    let rows = [here_at(Agent::Claude, "/stand-in/claude"), here_at(Agent::Codex, "/stand-in/old/codex")];
    look(&rows, &session, |_| answered("1.0"), &asked);
    assert_eq!(files(&asked).len(), 2);

    let rows = [here_at(Agent::Claude, "/stand-in/claude"), here_at(Agent::Codex, "/stand-in/new/codex")];
    let told = look(&rows, &session, |_| answered("2.0"), &asked);
    assert_eq!(told.len(), 2, "{told:?}");
    assert!(told.contains(&Found::Probed(Agent::Claude, answered("1.0"))), "Claude Code's file did not change: {told:?}");
    assert!(told.contains(&Found::Probed(Agent::Codex, answered("2.0"))), "{told:?}");
    assert_eq!(files(&asked)[2..], ["/stand-in/new/codex"], "only the agent whose file changed was asked");
}

fn the_shell_has(word: &str, file: &str) -> agents::ShellHas {
    agents::ShellHas {
        found: std::iter::once(word.to_string()).collect(),
        ways: std::iter::once((word.to_string(), PathBuf::from(file))).collect(),
        ..agents::ShellHas::default()
    }
}

#[cfg(unix)]
#[test]
fn an_agent_that_the_shell_has_at_another_file_than_before_is_asked_again_and_the_same_file_is_not() {
    let (session, asked) = (a_session(), Asked::default());
    let hermes = Agent::of_program("hermes").expect("Hermes Agent has a card");
    let by_shell = |file: &str, says: Probe, asked: &Asked| told_of_a_look(&[not_here(hermes)], &session, the_shell_has("hermes", file), move |_| says.clone(), asked);

    let first = by_shell("/stand-in/old/hermes", answered("1.0"), &asked);
    assert_eq!(first, [Found::ByShell(hermes), Found::Probed(hermes, answered("1.0"))]);
    let same = by_shell("/stand-in/old/hermes", answered("9.9"), &asked);
    assert_eq!(same, first, "the same file is the session's answer");
    assert_eq!(files(&asked), ["/stand-in/old/hermes"]);

    let other = by_shell("/stand-in/new/hermes", answered("2.0"), &asked);
    assert_eq!(other, [Found::ByShell(hermes), Found::Probed(hermes, answered("2.0"))], "the shell has another file now, and it is asked");
    assert_eq!(files(&asked), ["/stand-in/old/hermes", "/stand-in/new/hermes"]);
}

#[test]
fn what_the_session_kept_of_a_file_that_is_gone_is_let_go_and_the_file_put_back_is_asked_again() {
    let dir = temp("program-gone");
    let session = a_session();
    let row_of = |agent: Agent| rows_in(&[dir.clone()], &session, &BTreeMap::new()).into_iter().find(|row| row.agent == agent).expect("every agent has a row");
    let pi = stand_in_for(&dir, "pi", "echo 'pi 0.5'", "echo pi 0.5");
    stand_in_for(&dir, "codex", "echo 'codex 1.0'", "echo codex 1.0");

    // The session knows what each of two files said: each row is told at once.
    for (agent, version) in [(Agent::Pi, "0.5"), (Agent::Codex, "1.0")] {
        let file = row_of(agent).program.expect("its file is in the folder");
        session.lock().unwrap().insert(agent, Kept { program: file, probe: answered(version) });
    }
    assert_eq!(row_of(Agent::Pi).probe, answered("0.5"));
    assert_eq!(row_of(Agent::Codex).probe, answered("1.0"));

    // The file of one is taken off the disk: it is not here, and what was kept of it is let go. The other one's file is there, and its answer stays.
    std::fs::remove_file(&pi).unwrap();
    let gone = row_of(Agent::Pi);
    assert_eq!((gone.here, gone.probe), (false, Probe::Pending));
    assert!(session.lock().unwrap().get(&Agent::Pi).is_none(), "nothing is kept of a file that is gone");
    assert_eq!(row_of(Agent::Codex).probe, answered("1.0"), "the other agent's file is still there");

    // The same path is put back, as another build of the agent: it is asked, and it is not told by what the build that was there said.
    stand_in_for(&dir, "pi", "echo 'pi 0.6'", "echo pi 0.6");
    let back = row_of(Agent::Pi);
    assert_eq!((back.here, back.probe), (true, Probe::Pending), "a file that is put back is asked again");
    let _ = std::fs::remove_dir_all(dir);
}
