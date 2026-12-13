//! What a close of a Thread says to its agent first (`engine/close_cancel.rs`, `acp/close_cancel.rs`). Hermes Agent runs the commands of its tools where nothing of Cursio's looks, so a Thread that was closed with a
//! command at work left `sleep 301` running (the real check of 2026-12-09), and only the agent's own Stop, `session/cancel`, ends it. What is proved here, with stand-ins and no real agent: the engine has the line only for a
//! card that says so and only while a turn is at work, and it is the line of a Stop; the end of the loop says it before the agent is ended and waits a bounded moment, and waits for nothing where there is nothing to say; and
//! where the program is hung up, as the window's close does, the handler says it first and gives the agent the moment, which is proved with this test binary started again as the program that is hung up (`agent_commands.rs`
//! does the same for the commands that an agent started). A program that is killed outright cannot say anything, and is no part of what is proved.

use super::*;
#[cfg(unix)]
use crate::acp::close_cancel as closing;
use crate::vendors::{self, VendorId};

/// What a close says first: the line of a Stop, as the engine writes it for the session `s1` of these Threads.
const CANCEL: &str = r#"{"jsonrpc":"2.0","method":"session/cancel","params":{"sessionId":"s1"}}"#;

/// A Thread of Hermes Agent as a Thread starts it: the card's own start line, and a session `s1` that the stand-in handshake gives.
fn hermes() -> Talk {
    let mut talk = Talk::new(Options { command: vec!["hermes".into(), "acp".into()], ..chatty() });
    talk.up();
    talk.heard();
    talk
}

fn say(talk: &mut Talk, words: &str) {
    talk.says(chat::Input::Say { text: words.into(), files: Vec::new() });
    assert_eq!(talk.sent_methods().last().map(String::as_str), Some("session/prompt"), "the words began a turn: {:?}", talk.sent_methods());
}

#[test]
fn only_the_card_that_says_its_stop_is_what_ends_its_commands_has_a_close_that_says_it_first() {
    let saying: Vec<VendorId> = vendors::all().iter().copied().filter(|id| id.spec().acp_quirks.commands_end_only_by_cancel()).collect();
    assert_eq!(saying, [VendorId::Hermes], "its terminal tool starts commands outside the agent's tree; every other agent's commands are found under it or left by its Stop");
}

#[test]
fn a_hermes_thread_with_a_turn_at_work_has_the_line_of_a_stop_to_say_first_and_a_quiet_one_has_none() {
    let mut talk = hermes();
    assert_eq!(talk.engine.close_cancel(), None, "a Thread with no turn at work is closed with no word and no wait");
    say(&mut talk, "run sleep 301");
    let first = talk.engine.close_cancel().expect("a turn is at work");
    assert_eq!(first, CANCEL);
    // It is what the Stop of the same Thread says.
    talk.says(chat::Input::Cancel);
    assert_eq!(serde_json::from_str::<Value>(&first).expect("a line of JSON"), *talk.sent.last().expect("a line went"), "the close says what a Stop says: {:?}", talk.sent_methods());
    // The turn ends as the agent says it did, and there is nothing to say again.
    let prompt = last_prompt(&talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": prompt, "result": {"stopReason": "cancelled"}}));
    assert_eq!(talk.engine.close_cancel(), None, "the turn is over");
}

#[test]
fn a_thread_that_has_no_session_yet_has_nothing_to_say_first() {
    let mut talk = Talk::new(Options { command: vec!["hermes".into(), "acp".into()], ..chatty() });
    talk.ev(Ev::Start);
    assert_eq!(talk.engine.close_cancel(), None, "the agent has been asked `initialize` and nothing else");
}

#[test]
fn an_agent_whose_card_does_not_say_it_has_nothing_to_say_first_with_a_turn_at_work() {
    for command in [vec!["/opt/fake/agent".to_string(), "--acp".to_string()], vec!["opencode".to_string(), "acp".to_string()]] {
        let mut talk = Talk::new(Options { command: command.clone(), ..chatty() });
        talk.up();
        talk.heard();
        say(&mut talk, "run sleep 301");
        assert_eq!(talk.engine.close_cancel(), None, "{command:?}: its commands are found under it and ended with it, or its Stop leaves them, and nothing waits for it");
    }
}

#[cfg(unix)]
mod hung_up {
    use super::*;
    use crate::os_process::{self, Pid};
    use crate::testkit::scratch::Scratch;
    use std::os::unix::process::CommandExt;
    use std::process::{Child, Command, Stdio};
    use std::sync::Arc;

    /// Set in the program that is hung up: the folder that it works in.
    const KILLED: &str = "CURSIO_TEST_CLOSE_CANCEL_FOLDER";
    /// What it keeps for the handler: `turn` is a Thread of Hermes with a turn at work, `quiet` one with none.
    const STATE: &str = "CURSIO_TEST_CLOSE_CANCEL_STATE";
    /// The whole path of the test that is the program that is hung up, as the test binary is asked for it.
    const THE_PROGRAM: &str = "acp::tests::close_says_stop::hung_up::the_program_that_is_hung_up";

    /// An agent that writes what it is told, a line each, and the end that it is asked for (`TERM`), to `frames`, in the order that each comes. It reads its input from a shell of its own, as a program that reads
    /// it while it waits does, and does not end with its input.
    const HERMES: &str = r#"dir=$1
put() { printf '%s\n' "$2" > "$dir/$1.part" && mv "$dir/$1.part" "$dir/$1"; }
note() { printf '%s\n' "$1" >> "$dir/frames"; }
trap 'note TERM; exit 0' TERM
trap '' HUP
exec 3<&0
( while IFS= read -r line; do note "$line"; done ) <&3 &
put adapter.pid $$
echo ready
while :; do sleep 0.05; done
"#;

    fn slack() -> Duration {
        crate::testkit::slack_for(Duration::from_secs(10))
    }

    /// Waits until `ready` says so, looking every 10 ms; a test that waits for what never comes fails with `what`.
    fn within(what: &str, mut ready: impl FnMut() -> bool) {
        let deadline = Instant::now() + slack();
        while !ready() {
            assert!(Instant::now() < deadline, "{what}");
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// A file in `folder`, written whole by a rename so that nothing reads half of it (a script is staged the same way: one that is started while it is still being written is refused, `ETXTBSY`).
    fn put(folder: &Path, name: &str, text: &str) -> PathBuf {
        let part = folder.join(format!("{name}.part"));
        std::fs::write(&part, text).expect("the file is written");
        std::fs::rename(&part, folder.join(name)).expect("and put in its place");
        folder.join(name)
    }

    /// What the stand-in has written to `frames` so far, a line each, in the order that each came.
    fn frames(folder: &Path) -> Vec<String> {
        std::fs::read_to_string(folder.join("frames")).unwrap_or_default().lines().map(str::to_string).collect()
    }

    /// The stand-in Hermes in `folder`, started as the Thread's agent is.
    fn start_the_stand_in(folder: &Path) -> (cli::Agent, mpsc::Receiver<Ev>) {
        let staged = put(folder, "stand-in.sh", HERMES);
        let (tx, rx) = mpsc::channel();
        let backlog = Arc::new(cli::Backlog::new(cli::MOST_QUEUED));
        let command = vec!["/bin/sh".to_string(), staged.display().to_string(), folder.display().to_string()];
        let agent = cli::start_agent(&command, folder, &tx, &backlog).expect("the stand-in starts");
        (agent, rx)
    }

    /// The program that is hung up. Run as a test of its own it does nothing; the tests below start this binary again for it, with `KILLED` set. It starts the stand-in, keeps for the handler what the loop of
    /// `cursio acp` keeps after a step of the engine (`close_cancel::keep`: the line of a Stop for `turn`, nothing for `quiet`), puts the handler of a signal in as that loop does, and says that it is ready, last. Then it
    /// waits for as long as the test that started it takes to hang it up. What it holds is kept to the end of the function, so that nothing is let go of before it is signalled.
    #[test]
    fn the_program_that_is_hung_up() {
        let Some(folder) = std::env::var_os(KILLED).map(PathBuf::from) else {
            return;
        };
        let (agent, _rx) = start_the_stand_in(&folder);
        within("the stand-in is up", || folder.join("adapter.pid").exists());
        cli::AGENT.store(agent.pid, std::sync::atomic::Ordering::Relaxed);
        let line = (std::env::var(STATE).as_deref() == Ok("turn")).then(|| CANCEL.to_string());
        closing::keep(Some(&agent), line);
        for signal in [libc::SIGTERM, libc::SIGHUP, libc::SIGINT] {
            // SAFETY: the handler only calls what is safe in one.
            unsafe {
                libc::signal(signal, cli::ended_by as *const () as libc::sighandler_t);
            }
        }
        put(&folder, "ready", "1\n");
        std::thread::sleep(Duration::from_secs(120));
        drop(agent);
    }

    /// Ends the group of the stand-in, if it is still there, whatever happens to the test: the stand-in goes on until it is ended, and does not end with its input.
    struct EndsGroup(Pid);

    impl Drop for EndsGroup {
        fn drop(&mut self) {
            if os_process::is_group_alive(self.0) {
                let _ = os_process::kill_hard_group(self.0);
            }
        }
    }

    /// The program that is hung up, the group of the stand-in, and the folder that they worked in, whatever happens to the test.
    struct Victim {
        program: Child,
        stand_in: Pid,
        folder: Scratch,
    }

    impl Drop for Victim {
        fn drop(&mut self) {
            let _ = self.program.kill();
            let _ = self.program.wait();
            if os_process::is_group_alive(self.stand_in) {
                let _ = os_process::kill_hard_group(self.stand_in);
            }
        }
    }

    /// This test binary started again for `the_program_that_is_hung_up` in `state`, in a group of its own (a handler that ended the group of the program would end this one), and waited for until it is ready.
    fn victim(state: &str) -> Victim {
        let folder = Scratch::new("close-cancel");
        folder.create();
        let said = std::fs::File::create(folder.path().join("said")).expect("a file for what it says");
        let mut command = Command::new(std::env::current_exe().expect("the test binary"));
        command
            .args(["--exact", THE_PROGRAM, "--nocapture", "--test-threads=1"])
            .env(KILLED, folder.path())
            .env(STATE, state)
            .env("TMPDIR", folder.path())
            .stdin(Stdio::null())
            .stdout(said.try_clone().expect("the file is shared"))
            .stderr(said)
            .process_group(0);
        let program = crate::catalogue::spawn_until(&mut command, Instant::now() + slack()).expect("this test binary starts again");
        let mut victim = Victim { program, stand_in: 0, folder };
        let (ready, adapter) = (victim.folder.path().join("ready"), victim.folder.path().join("adapter.pid"));
        let deadline = Instant::now() + slack();
        while !ready.exists() {
            if let Ok(Some(ended)) = victim.program.try_wait() {
                let said = std::fs::read_to_string(victim.folder.path().join("said")).unwrap_or_default();
                panic!("{state}: the program that is to be hung up ended by itself ({ended:?}): {said}");
            }
            assert!(Instant::now() < deadline, "{state}: the program that is to be hung up has not made what it holds");
            std::thread::sleep(Duration::from_millis(20));
        }
        victim.stand_in = std::fs::read_to_string(adapter).expect("the stand-in said its number").trim().parse().expect("a number");
        victim
    }

    /// Hangs the program up, as the window's close does, and says when each of the stand-in's frames came, looking every 5 ms until the program has ended: the times since the hang-up of the line of a Stop and of the
    /// request to end, none where it did not come.
    fn hung_up(victim: &mut Victim) -> (Option<Duration>, Option<Duration>, Duration) {
        let folder = victim.folder.path().to_path_buf();
        let began = Instant::now();
        // SAFETY: a signal to the program of this test's own.
        unsafe {
            libc::kill(victim.program.id() as libc::pid_t, libc::SIGHUP);
        }
        let (mut said, mut asked, mut over) = (None, None, None);
        let deadline = began + slack();
        while over.is_none() {
            assert!(Instant::now() < deadline, "the program that was hung up was still running {:?} after it: {:?}", slack(), frames(&folder));
            let seen = frames(&folder);
            if said.is_none() && seen.iter().any(|frame| frame == CANCEL) {
                said = Some(began.elapsed());
            }
            if asked.is_none() && seen.iter().any(|frame| frame == "TERM") {
                asked = Some(began.elapsed());
            }
            if victim.program.try_wait().expect("it can be waited for").is_some() {
                over = Some(began.elapsed());
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        (said, asked, over.expect("it ended"))
    }

    /// A Thread of Hermes that is closed with a turn at work: the handler says the Stop and does not end the agent for the moment that it gives it (`closing::WAIT`), and then ends it. The frames of the stand-in
    /// are the proof of the order: the line of a Stop, then the request to end, and nothing else.
    #[test]
    fn a_hangup_with_a_turn_at_work_says_the_stop_first_and_gives_the_agent_a_moment_before_it_is_ended() {
        let mut victim = victim("turn");
        let (said, asked, over) = hung_up(&mut victim);
        let (said, asked) = (said.expect("the Stop was said to the agent"), asked.expect("the agent was asked to end"));
        assert_eq!(frames(victim.folder.path()), [CANCEL, "TERM"], "the Stop first, and the request to end after it");
        assert!(said < crate::testkit::slack_for(Duration::from_secs(1)), "the Stop was said at once, not at the end of the moment: {said:?}");
        let moment = asked.saturating_sub(said);
        assert!(moment >= closing::WAIT - Duration::from_millis(300), "the agent was ended {moment:?} after the Stop, and it is given {:?}", closing::WAIT);
        assert!(over <= crate::testkit::slack_for(closing::WAIT + Duration::from_secs(3)), "the program took {over:?} to end");
    }

    /// A Thread with no turn at work is closed as it always was: nothing is said, and nothing is waited for (the program is hung up by the same signal and ends the agent at once).
    #[test]
    fn a_hangup_with_no_turn_at_work_says_nothing_and_waits_for_nothing() {
        let mut victim = victim("quiet");
        let (said, asked, over) = hung_up(&mut victim);
        assert_eq!(said, None, "{:?}", frames(victim.folder.path()));
        let asked = asked.expect("the agent was asked to end");
        assert!(asked < closing::WAIT, "the agent was asked to end {asked:?} after the hang-up: a quiet Thread waited for what it had no word to say");
        assert!(over <= crate::testkit::slack_for(Duration::from_secs(3)), "the program took {over:?} to end");
        assert_eq!(frames(victim.folder.path()), ["TERM"]);
    }

    /// The end of the loop with a turn at work says the Stop to the agent and gives it the moment before it is let go of, and with nothing to say it waits for nothing: what `cursio acp` does when the keyboard goes
    /// away or a second Ctrl-C leaves.
    #[test]
    fn the_end_of_the_loop_says_the_stop_to_the_agent_and_waits_a_moment_and_with_nothing_to_say_waits_for_nothing() {
        let folder = Scratch::new("close-cancel-end");
        folder.create();
        let (agent, _rx) = start_the_stand_in(folder.path());
        within("the stand-in is up", || folder.path().join("adapter.pid").exists());
        let _ends = EndsGroup(std::fs::read_to_string(folder.path().join("adapter.pid")).expect("it said").trim().parse().expect("a number"));
        let began = Instant::now();
        closing::say_at_end(&agent.to, None);
        assert!(began.elapsed() < crate::testkit::slack_below(closing::WAIT / 2, closing::WAIT), "a Thread with nothing to say waited {:?}", began.elapsed());
        assert!(frames(folder.path()).is_empty(), "{:?}", frames(folder.path()));
        let began = Instant::now();
        closing::say_at_end(&agent.to, Some(CANCEL.to_string()));
        assert!(began.elapsed() >= closing::WAIT, "the agent was given {:?} to end its commands", began.elapsed());
        within("the stand-in has been told to stop", || frames(folder.path()) == [CANCEL]);
        // Only now is the agent let go of, and it is asked to end after it was told.
        agent.retire();
        within("the stand-in was asked to end", || frames(folder.path()) == [CANCEL, "TERM"]);
    }
}
