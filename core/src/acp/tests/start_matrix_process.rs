//! The start matrix where a program is really run, with the programs that Windows has to stand in for an agent (a file that is no program, `cmd`, a script of the kind that npm leaves): the cells whose
//! stand-ins elsewhere are Unix programs. What the start hears of them is what a Thread is told by, and that is put through the engine here. No agent is run.

#[cfg(windows)]
use super::*;
#[cfg(windows)]
use std::sync::Arc;

/// What a start hears of a program that was run, until it is gone: what it said on its output and on its error, and its end.
#[cfg(windows)]
fn heard_of(command: &[&str]) -> Vec<Ev> {
    heard_and_then(command, |_| {})
}

/// The same, and `at_the_end` is run when the end is told (before what comes after it is waited for), with the time from the last thing that was heard before it to the telling: where a test looks
/// at what the program left behind, or lets it go. The wait for each thing that is heard is the end of a hang and no pace that is pinned: a program of the system can take seconds to start on a busy
/// machine, and the start of two of them is waited for here.
#[cfg(windows)]
fn heard_and_then(command: &[&str], at_the_end: impl FnOnce(Duration)) -> Vec<Ev> {
    let command: Vec<String> = command.iter().map(|word| word.to_string()).collect();
    let (tx, rx) = mpsc::channel::<Ev>();
    let backlog = Arc::new(cli::Backlog::new(cli::MOST_QUEUED));
    let Ok(agent) = cli::start_agent(&command, &std::env::temp_dir(), &tx, &backlog) else {
        panic!("a program of this computer was not run");
    };
    let mut heard = Vec::new();
    let mut at_the_end = Some(at_the_end);
    let mut last_heard = std::time::Instant::now();
    while let Ok(ev) = rx.recv_timeout(crate::testkit::slack_for(Duration::from_secs(60))) {
        let (gone, since_the_last) = (matches!(ev, Ev::Gone(_)), last_heard.elapsed());
        last_heard = std::time::Instant::now();
        heard.push(ev);
        if gone {
            if let Some(then) = at_the_end.take() {
                then(since_the_last);
            }
            break;
        }
    }
    // What is said after its end is not heard, and its end is told once.
    while let Ok(ev) = rx.recv_timeout(crate::testkit::slack_for(Duration::from_millis(600))) {
        assert!(!matches!(ev, Ev::Gone(_)), "the end is told once: {heard:?}");
    }
    drop(agent);
    heard
}

/// The Thread of an agent that is told what a start heard, after its own start.
#[cfg(windows)]
fn told_by(heard: Vec<Ev>) -> Talk {
    let mut talk = Talk::new(Options { command: vec!["agentprog".into(), "acp".into()], name: Some("Agent".into()), ..chatty() });
    talk.ev(Ev::Start);
    for ev in heard {
        talk.ev(ev);
    }
    talk
}

/// The red words of a Thread, in the order they came.
#[cfg(windows)]
fn red_words(talk: &Talk) -> Vec<String> {
    talk.chat.iter().filter_map(|event| if let chat::Event::Note { text, bad: true } = event { Some(text.clone()) } else { None }).collect()
}

/// How many times a Thread was told that it is over.
#[cfg(windows)]
fn ends(talk: &Talk) -> usize {
    talk.chat.iter().filter(|event| matches!(event, chat::Event::Over)).count()
}

#[cfg(windows)]
#[test]
fn a_program_that_prints_its_usage_and_ends_is_told_with_the_first_it_printed_and_its_code_once() {
    let heard = heard_of(&["cmd", "/c", "echo error: unknown option>&2 & exit /b 2"]);
    assert!(matches!(heard.last(), Some(Ev::Gone(Some(2)))), "{heard:?}");
    assert!(heard.iter().any(|ev| matches!(ev, Ev::Log(line) if line.trim() == "error: unknown option")), "{heard:?}");
    let talk = told_by(heard);
    assert_eq!(red_words(&talk), ["the agent ended (exit code 2); the first it printed was: error: unknown option"], "{:?}", talk.chat);
    assert_eq!(ends(&talk), 1, "{:?}", talk.chat);
    assert_eq!(talk.restarts, 0);
}

/// A program that ends while a child of it still holds its pipes (a launcher that leaves what it started behind) is told gone with the end it had, and the Thread does
/// not wait for the child to let go. The child holds the pipes from its start, says nothing on them, and ends only once the test lets it go (it looks for a file once a second); the program
/// starts it, says `bye` on its error output and ends. What tells an end that is told at once from one that waited for the child (up to the 30 s of `LAST_WORDS_AT_MOST`) is the time from `bye`
/// to its telling, and not the time from the start of the program, which is the start of two programs and no pace at all on a busy machine (b2723: a bound of 4 s on it was red once, at 8.9 s, on a
/// machine that was kept at 99% by other runs; and a program that looked for a file once a second with `ping` started a program for each look, which took six seconds each in a slow spell there).
#[cfg(windows)]
#[test]
fn a_program_that_ends_while_a_child_of_it_holds_its_pipes_is_told_gone_with_its_code_and_does_not_wait_for_the_child() {
    /// Lets the child go however the test ends, and waits for it to say that it ended (`ended`): the folder of the test is taken away only then. A folder that is taken away at once takes
    /// `release` with it before the child, which looks for it once a second, has seen it, and a child that did not see it looks for it for two minutes, with the pipes of whoever reads what
    /// this program says in its hands (b2723: one run in twelve left such a child).
    struct LetGo {
        release: std::path::PathBuf,
        ended: std::path::PathBuf,
    }
    impl LetGo {
        /// A folder that is gone (the test took it away after the child had ended) has nothing of the child left to wait for.
        fn wait_for_the_child(&self) -> bool {
            let folder = self.release.parent().expect("the folder of the files");
            let until = std::time::Instant::now() + crate::testkit::slack_for(Duration::from_secs(60));
            while !self.ended.exists() && folder.exists() && std::time::Instant::now() < until {
                std::thread::sleep(Duration::from_millis(25));
            }
            self.ended.exists()
        }
    }
    impl Drop for LetGo {
        fn drop(&mut self) {
            let _ = std::fs::write(&self.release, "");
            self.wait_for_the_child();
        }
    }
    let scratch = crate::testkit::scratch::Scratch::new("start-matrix-child");
    let folder = scratch.create().to_path_buf();
    let (release, ended) = (folder.join("release"), folder.join("let-go"));
    // The child ends within a second of `release` being there (or of two minutes, which no test waits for) and says nothing on the pipes (`>nul`, and files); the program starts it, says `bye` and ends
    // with 3. None of them runs in the folder: the one place that they name is the folder of their files.
    std::fs::write(folder.join("child.cmd"), "@echo off\r\nfor /l %%i in (1,1,120) do if not exist \"%~dp0release\" ping -n 2 127.0.0.1 >nul\r\necho.>\"%~dp0let-go\"\r\n").expect("a script");
    let agent = folder.join("agent.cmd");
    std::fs::write(&agent, "@echo off\r\nstart /b \"\" cmd /c \"%~dp0child.cmd\"\r\necho bye 1>&2\r\nexit /b 3\r\n").expect("a script");
    let let_go = LetGo { release: release.clone(), ended: ended.clone() };
    let program = agent.to_string_lossy().into_owned();
    let heard = heard_and_then(&[program.as_str()], |since_bye| {
        println!("the end was told {since_bye:?} after the last words of the program");
        assert!(!ended.exists(), "the child had ended when the end of the program was told: it did not hold the pipes at that time");
        let most = crate::testkit::slack_below(Duration::from_secs(10), Duration::from_secs(30));
        assert!(since_bye < most, "the end was told {since_bye:?} after the last words of the program, while the child held the pipes and said nothing: it waited for the child");
        std::fs::write(&release, "").expect("the child is let go");
    });
    assert!(matches!(heard.last(), Some(Ev::Gone(Some(3)))), "{heard:?}");
    assert!(heard.iter().any(|ev| matches!(ev, Ev::Log(line) if line.trim() == "bye")), "the time of the end is taken from the last words of the program, and they were not heard: {heard:?}");
    assert!(let_go.wait_for_the_child(), "the child did not end after it was let go");
    // The folder is taken away with the test, which takes a moment where a program is still in it.
    let free = std::time::Instant::now() + crate::testkit::slack_for(Duration::from_secs(10));
    while std::fs::remove_dir_all(&folder).is_err() && std::time::Instant::now() < free {
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// A script of the kind that npm leaves on Windows for an agent: a `.cmd` file, which the system runs through its command interpreter.
#[cfg(windows)]
#[test]
fn a_script_of_the_kind_that_npm_leaves_for_an_agent_is_told_when_it_prints_its_usage_and_ends_like_any_program() {
    // In a folder whose name has a space and a parenthesis in it, as the folder of a person with a name of two words has (`C:\Users\Some Person\AppData\Roaming\npm`).
    let scratch = crate::testkit::scratch::Scratch::new("start-matrix-shim");
    let folder = scratch.create().join("Some Person (work)");
    std::fs::create_dir_all(&folder).expect("a folder");
    let file = folder.join("agent.cmd");
    std::fs::write(&file, "@echo error: unknown option 1>&2\r\n@exit /b 2\r\n").expect("a script");
    let program = file.to_string_lossy().into_owned();
    let heard = heard_of(&[program.as_str()]);
    assert!(matches!(heard.last(), Some(Ev::Gone(Some(2)))), "{heard:?}");
    let talk = told_by(heard);
    assert_eq!(red_words(&talk), ["the agent ended (exit code 2); the first it printed was: error: unknown option"], "{:?}", talk.chat);
    assert_eq!(ends(&talk), 1, "{:?}", talk.chat);
    assert_eq!(talk.restarts, 0);
}

#[cfg(windows)]
#[test]
fn a_file_that_is_no_program_is_told_in_words_with_the_name_of_the_file_and_no_template_of_the_system() {
    let scratch = crate::testkit::scratch::Scratch::new("start-matrix-no-program");
    let file = scratch.create().join("agent.exe");
    std::fs::write(&file, "this is text and no program").expect("a file");
    let program = file.to_string_lossy().into_owned();
    let (tx, _rx) = mpsc::channel::<Ev>();
    let backlog = Arc::new(cli::Backlog::new(cli::MOST_QUEUED));
    let Err(error) = cli::start_agent(std::slice::from_ref(&program), &std::env::temp_dir(), &tx, &backlog) else {
        panic!("a file of text was run");
    };
    let options = Options { command: vec![program.clone()], name: Some("Agent".into()), ..chatty() };
    let (code, technical, events) = cli::spawn_failure_events(&options, &program, &error);
    assert_eq!(code, 126, "a file that is there and is no program is not one that is not installed: {technical}");
    assert!(technical.starts_with(&format!("cursio: acp: cannot run {program}: ")), "{technical}");
    assert!(!technical.contains("%1"), "a place that the system leaves for the name of the file is no words for a person: {technical}");
    assert!(!technical.contains("os error"), "{technical}");
    assert!(matches!(&events[2], chat::Event::Note { text, bad: false } if *text == technical), "what could not be run is behind Details: {events:?}");
}

#[cfg(windows)]
#[test]
fn a_program_that_is_not_on_this_computer_is_told_as_not_there_with_the_code_of_a_shell() {
    let program = "cursio-start-matrix-no-such-program".to_string();
    let (tx, _rx) = mpsc::channel::<Ev>();
    let backlog = Arc::new(cli::Backlog::new(cli::MOST_QUEUED));
    let Err(error) = cli::start_agent(std::slice::from_ref(&program), &std::env::temp_dir(), &tx, &backlog) else {
        panic!("a program that is not here was run");
    };
    let options = Options { command: vec![program.clone()], name: Some("Agent".into()), ..chatty() };
    let (code, technical, _) = cli::spawn_failure_events(&options, &program, &error);
    assert_eq!(code, 127, "{technical}");
    assert_eq!(technical, format!("cursio: acp: cannot run {program}: it is not there"));
}
