//! The proxy that a person's own shell exports reaches the agent of a Thread (`fix217`, b878). A Thread is `cursio acp ... -- AGENT` typed as the start
//! line into the pane's login shell (`wire::Spawn::input`, `Server::start_carrying`), so `cursio acp` begins with what the person's startup files
//! export, a proxy among it, whether Cursio was opened from the Dock, the Finder or a terminal. What is left to hold fast is that the start of the
//! agent does not take it out on the way: `start_agent_logged` hands the environment on whole (less the names of an outer session and the key of the
//! pane, which `adapter_env` pins), and nothing may filter a proxy name there.
//!
//! A test names variables and never prints a value, and none changes the environment of the process that runs it: the test starts itself again as a
//! program of its own with the names in the environment it gives that one, and the second run looks at what the program it starts sees. A stand-in
//! program prints its own names, never a real agent.

#[cfg(unix)]
use super::*;
#[cfg(unix)]
use std::collections::BTreeSet;
#[cfg(unix)]
use std::process::Stdio;
#[cfg(unix)]
use std::sync::Arc;
#[cfg(unix)]
use std::time::Instant;

#[cfg(unix)]
const CHILD: &str = "CURSIO_PROXY_ENV_TEST_CHILD";
#[cfg(unix)]
const THIS: &str = "acp::tests::proxy_env::the_agent_of_a_thread_keeps_every_proxy_name_that_cursio_acp_began_with_in_both_spellings";

/// What a program reads to find its proxy and the hosts that go round it, in the spelling of the capitals and in the lower case that `curl`, `git`
/// and `node` tools take as well.
#[cfg(unix)]
const PROXY_NAMES: [&str; 8] = ["HTTP_PROXY", "HTTPS_PROXY", "ALL_PROXY", "NO_PROXY", "http_proxy", "https_proxy", "all_proxy", "no_proxy"];

#[cfg(unix)]
#[test]
fn the_agent_of_a_thread_keeps_every_proxy_name_that_cursio_acp_began_with_in_both_spellings() {
    if std::env::var_os(CHILD).is_some() {
        let mine: BTreeSet<String> = std::env::vars_os().filter_map(|(name, _)| name.into_string().ok()).collect();
        for name in PROXY_NAMES {
            assert!(mine.contains(name), "the test was not given {name}: what follows would prove nothing");
        }
        // The agent's program is a stand-in that prints the names of its own environment, one on a line.
        let command = vec!["sh".to_string(), "-c".to_string(), "env | cut -d= -f1".to_string()];
        let (tx, rx) = mpsc::channel::<Ev>();
        let backlog = Arc::new(cli::Backlog::new(cli::MOST_QUEUED));
        let agent = cli::start_agent(&command, &std::env::temp_dir(), &tx, &backlog).unwrap();
        let mut theirs: BTreeSet<String> = BTreeSet::new();
        while let Ok(ev) = rx.recv_timeout(crate::testkit::slack_for(Duration::from_secs(20))) {
            match ev {
                Ev::Noise(name) => {
                    theirs.insert(name);
                }
                Ev::Gone(_) => break,
                _ => {}
            }
        }
        drop(agent);
        for name in PROXY_NAMES {
            assert!(theirs.contains(name), "the agent's program lost {name}, which the shell of the pane gave to `cursio acp`");
        }
        return;
    }
    let mut command = std::process::Command::new(std::env::current_exe().unwrap());
    command.args(["--test-threads", "1", "--exact", THIS]).env(CHILD, "1").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    for name in PROXY_NAMES {
        command.env(name, "a-value-of-the-test");
    }
    let child = crate::catalogue::spawn_until(&mut command, Instant::now() + crate::testkit::slack_for(Duration::from_secs(10))).expect("this test binary starts again");
    let out = child.wait_with_output().unwrap();
    let said = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    assert!(out.status.success() && said.contains("1 passed; 0 failed"), "the second run:\n{said}");
}
