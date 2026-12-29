//! Which agent ssh asks for keys when Cursio opens a connection to a computer: the choice that Settings, Computers keeps in `ssh_agent` and `ssh_agent_path`.
//!
//! The choice is applied to every ssh that Cursio starts for a computer (`apply`, from `remote.rs` and `forward.rs`): `System` leaves the environment as it came, so ssh finds the agent
//! that whoever started Cursio gave it; `Mac` gives it the agent that the Mac itself runs for the person who is logged in; `Custom` gives it the socket that `ssh_agent_path` names.

use serde::Deserialize;

/// Where ssh finds the keys that it offers to a computer.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Choice {
    /// What the environment of Cursio says (`SSH_AUTH_SOCK`), as it would for an ssh typed in the shell that started it.
    #[default]
    System,
    /// The agent that the Mac itself runs for the person who is logged in: the one that a key added with `ssh-add --apple-use-keychain` is kept in.
    Mac,
    /// The socket that the person names (`ssh_agent_path`).
    Custom,
}

impl Choice {
    /// The word that the file says.
    pub fn word(self) -> &'static str {
        match self {
            Choice::System => "system",
            Choice::Mac => "mac",
            Choice::Custom => "custom",
        }
    }

    /// The choices that this computer has: the agent that a Mac runs is a thing of macOS.
    pub fn offered() -> &'static [Choice] {
        if cfg!(target_os = "macos") {
            &[Choice::System, Choice::Mac, Choice::Custom]
        } else {
            &[Choice::System, Choice::Custom]
        }
    }
}

/// The socket that ssh is to be given in `SSH_AUTH_SOCK`, or none where ssh is left to find its own way: the environment stays as it came for `System`, for the Mac's agent when it cannot be
/// found, and for a custom one with no path typed yet.
pub fn socket_for(choice: Choice, custom: &str, mac: Option<&str>) -> Option<String> {
    match choice {
        Choice::System => None,
        Choice::Mac => mac.map(str::to_string),
        Choice::Custom => Some(expand(custom)).filter(|path| !path.is_empty()),
    }
}

/// A path as it is typed, with `~/` meaning the home folder.
pub fn expand(typed: &str) -> String {
    let typed = typed.trim();
    match (crate::os_paths::tilde_below(typed), crate::procinfo::home()) {
        (Some(rest), Some(home)) => crate::os_paths::below(&home, rest).display().to_string(),
        _ => typed.to_string(),
    }
}

/// The agent that the Mac runs for the person who is logged in, as the system's launch service knows it, or none where there is none (or this is not a Mac). It is asked of a program, so
/// what it said is kept for half a minute: a window starts a few ssh in a second. A test is told what it says (`say_mac_in_test`) and never starts the program.
pub fn mac_socket() -> Option<String> {
    if !cfg!(target_os = "macos") {
        return None;
    }
    #[cfg(any(test, test_support))]
    {
        MAC_IN_TEST.with(|said| said.borrow().clone())
    }
    #[cfg(not(any(test, test_support)))]
    {
        use std::sync::Mutex;
        use std::time::{Duration, Instant};
        static KEPT: Mutex<Option<(Instant, Option<String>)>> = Mutex::new(None);
        let mut kept = KEPT.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some((when, socket)) = kept.as_ref()
            && when.elapsed() < Duration::from_secs(30)
        {
            return socket.clone();
        }
        let socket = launch_service_says(std::path::Path::new("/bin/launchctl"), LAUNCH_SERVICE_WITHIN);
        *kept = Some((Instant::now(), socket.clone()));
        socket
    }
}

/// How long the launch service is waited for. It answers at once. The ssh that Cursio starts for a computer wait for the answer behind one lock (`mac_socket`), so a service that is stuck
/// and is waited for without an end would leave every computer that is connected after it with a connection that never begins.
#[cfg(not(any(test, test_support)))]
const LAUNCH_SERVICE_WITHIN: std::time::Duration = std::time::Duration::from_secs(3);

/// The socket that `program` (`launchctl`) says `SSH_AUTH_SOCK` is for the person who is logged in: none when it says nothing, fails, or does not answer within `within` (it is ended then, and
/// whatever it started).
#[cfg(any(not(any(test, test_support)), unix))] // a test of it runs only where there is a Unix program to stand in
fn launch_service_says(program: &std::path::Path, within: std::time::Duration) -> Option<String> {
    let (ok, said, _) = crate::catalogue::output_of_binary_within_up_to(program, &["getenv", "SSH_AUTH_SOCK"], within, 4096)?;
    Some(said.trim().to_string()).filter(|path| ok && !path.is_empty())
}

/// Puts the socket that the choice in the config means into the environment of an ssh that is about to start. Nothing is changed for `System`, which is what a file that says nothing gives.
pub fn apply(command: &mut std::process::Command) {
    #[cfg(any(test, test_support))]
    if let Some((choice, custom)) = CHOICE_IN_TEST.with(|said| said.borrow().clone()) {
        apply_choice(command, choice, &custom, mac_socket().as_deref());
        return;
    }
    let (config, _) = crate::config::Config::load();
    if config.ssh_agent == Choice::System {
        return;
    }
    apply_choice(command, config.ssh_agent, &config.ssh_agent_path, mac_socket().as_deref());
}

/// What ssh is given to print the settings that it would use for a computer (`-G`: read from its configuration, with no connection made): `-G`, the computer's own `ssh_args`,
/// the end of the options and its host, which comes after that end so that a host that begins with a dash is a name and no option (as in `remote::ssh_args`).
pub fn settings_args(machine: &crate::config::MachineConfig) -> Vec<String> {
    let mut args = vec!["-G".to_string()];
    args.extend(machine.ssh_args.iter().cloned());
    args.push("--".to_string());
    args.push(machine.host.trim().to_string());
    args
}

/// `apply` for a choice that is given.
pub fn apply_choice(command: &mut std::process::Command, choice: Choice, custom: &str, mac: Option<&str>) {
    if let Some(socket) = socket_for(choice, custom, mac) {
        command.env("SSH_AUTH_SOCK", socket);
    }
}

mod page;
#[allow(unused_imports)]
pub use page::*;

#[cfg(any(test, test_support))]
thread_local! {
    static MAC_IN_TEST: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
    /// The choice that a test gives `apply` in place of the config's, on the thread of the test: the environment is the whole process's and tests run side by side, so `CURSIO_CONFIG` cannot be set by one.
    static CHOICE_IN_TEST: std::cell::RefCell<Option<(Choice, String)>> = const { std::cell::RefCell::new(None) };
}

/// Makes `apply` use this choice and this custom path until the guard is dropped (a pass or a panic alike).
#[cfg(all(any(test, test_support), unix))] // its one user is the test of the ssh that a computer starts, which is for a Unix
pub fn choice_in_test(choice: Choice, custom: &str) -> ChoiceInTest {
    CHOICE_IN_TEST.with(|said| *said.borrow_mut() = Some((choice, custom.to_string())));
    ChoiceInTest
}

#[cfg(all(any(test, test_support), unix))]
pub struct ChoiceInTest;

#[cfg(all(any(test, test_support), unix))]
impl Drop for ChoiceInTest {
    fn drop(&mut self) {
        CHOICE_IN_TEST.with(|said| *said.borrow_mut() = None);
    }
}

/// Makes `mac_socket` say this on the thread of the test.
#[cfg(all(any(test, test_support), unix))] // as `choice_in_test`
pub fn say_mac_in_test(socket: Option<&str>) {
    MAC_IN_TEST.with(|said| *said.borrow_mut() = socket.map(str::to_string));
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::OsStr;

    fn socket_of(command: &std::process::Command) -> Option<String> {
        command.get_envs().find(|(name, _)| *name == OsStr::new("SSH_AUTH_SOCK")).and_then(|(_, value)| value).map(|value| value.to_string_lossy().into_owned())
    }

    #[test]
    fn the_system_choice_gives_ssh_nothing_and_leaves_the_environment_as_it_came() {
        assert_eq!(socket_for(Choice::System, "/tmp/x.sock", Some("/tmp/mac.sock")), None);
        let mut command = crate::os_exec::command("ssh");
        apply_choice(&mut command, Choice::System, "/tmp/x.sock", Some("/tmp/mac.sock"));
        assert_eq!(socket_of(&command), None);
    }

    #[test]
    fn the_mac_choice_gives_the_agent_that_the_mac_runs_and_nothing_where_there_is_none() {
        let mut command = crate::os_exec::command("ssh");
        apply_choice(&mut command, Choice::Mac, "/tmp/x.sock", Some("/private/tmp/launch/Listeners"));
        assert_eq!(socket_of(&command).as_deref(), Some("/private/tmp/launch/Listeners"));
        let mut none = crate::os_exec::command("ssh");
        apply_choice(&mut none, Choice::Mac, "/tmp/x.sock", None);
        assert_eq!(socket_of(&none), None, "ssh keeps what it had when the Mac has no agent to give");
    }

    #[test]
    fn the_custom_choice_gives_the_typed_socket_with_the_home_folder_put_in_and_nothing_for_a_blank() {
        assert_eq!(socket_for(Choice::Custom, "  /run/agent.sock ", None).as_deref(), Some("/run/agent.sock"));
        assert_eq!(socket_for(Choice::Custom, "   ", None), None);
        let home = crate::procinfo::home().expect("a home folder");
        assert_eq!(socket_for(Choice::Custom, "~/agent.sock", None), Some(crate::os_paths::below(&home, "agent.sock").display().to_string()));
        assert_eq!(expand("~agent"), "~agent", "only `~/` is the home folder");
    }

    #[test]
    fn the_words_of_the_file_are_the_choices_and_a_file_that_says_nothing_is_the_system() {
        for choice in [Choice::System, Choice::Mac, Choice::Custom] {
            let read: Choice = toml::from_str::<std::collections::BTreeMap<String, Choice>>(&format!("ssh_agent = \"{}\"", choice.word())).expect("a table")["ssh_agent"];
            assert_eq!(read, choice);
        }
        assert_eq!(Choice::default(), Choice::System);
        assert_eq!(crate::config::Config::default().ssh_agent, Choice::System);
    }

    /// A program that stands in for `launchctl` and runs `body`, in a folder of its own.
    #[cfg(unix)]
    fn launch_service(name: &str, body: &str) -> (crate::testkit::scratch::Scratch, std::path::PathBuf) {
        let dir = crate::testkit::scratch::Scratch::new(name);
        let program = crate::testkit::stage::executable(&dir.create().join("launchctl"), format!("#!/bin/sh\n{body}\n"));
        (dir, program)
    }

    #[cfg(unix)]
    #[test]
    fn the_socket_that_the_launch_service_names_is_what_it_prints_and_none_when_it_fails_or_is_silent() {
        let within = crate::testkit::slack_for(std::time::Duration::from_secs(20));
        let (_named, named) = launch_service("launch-service-names", "echo /private/tmp/launch/Listeners");
        assert_eq!(launch_service_says(&named, within).as_deref(), Some("/private/tmp/launch/Listeners"));
        let (_failed, failed) = launch_service("launch-service-fails", "echo /private/tmp/launch/Listeners\nexit 1");
        assert_eq!(launch_service_says(&failed, within), None, "a program that failed has no say");
        let (_silent, silent) = launch_service("launch-service-silent", "exit 0");
        assert_eq!(launch_service_says(&silent, within), None);
        assert_eq!(launch_service_says(std::path::Path::new("/no/such/launchctl"), within), None);
    }

    #[cfg(unix)]
    #[test]
    fn a_launch_service_that_does_not_answer_is_let_go_of_when_its_time_is_up() {
        let (_dir, program) = launch_service("launch-service-stuck", "sleep 30");
        let began = std::time::Instant::now();
        assert_eq!(launch_service_says(&program, std::time::Duration::from_millis(300)), None);
        assert!(began.elapsed() < crate::testkit::slack_for(std::time::Duration::from_secs(20)), "the program was waited for until it ended");
    }
}
