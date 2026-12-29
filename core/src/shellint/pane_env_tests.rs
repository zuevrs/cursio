//! What a program that is typed into a pane's shell sees of the person's own files (`fix150`, b468; Tern 0.9.6 fixed "Agent blocks, Carly and
//! git's AI help see what your `.zshrc` exports, such as API keys"). A Thread's agent is started this way (`cursio acp --name X -- AGENT` is
//! typed into the login shell of the pane and the engine starts the agent with the environment it has, `acp::cli::start_agent_in`, which
//! clears nothing), so the name the person exported in `.zshrc` alone has to be in the agent's environment. The stand-in is a script that says
//! what it sees: no agent runs. This opens a pty and starts a real zsh, as `shellint::tests::a_real_zsh_says_its_marks_and_reads_the_persons_files`
//! does, so it is one of the pty tests (it is skipped where a pty cannot be opened; its whole path:
//! `shellint::pane_env_tests::a_program_typed_into_the_shell_of_a_pane_sees_what_the_persons_zshrc_zprofile_and_zshenv_export`).

#[cfg(unix)]
use super::*;
#[cfg(unix)]
use crate::atomic_file::kit;

/// What the pane shows after `line` is typed at its first prompt and the shell is left.
#[cfg(unix)]
fn shown_after_typing(shell: &str, home: &Path, line: &str) -> String {
    use std::io::Write as _;
    let base = kit::folder("pane-env-run");
    let integration = install_in(&base).unwrap();
    let plan = plan(shell, true, &integration, &|_| None);
    let extra: Vec<(&str, String)> = vec![("HOME", home.to_string_lossy().into_owned())];
    let size = crate::pty::Size { cols: 100, rows: 30, cell_w: 8, cell_h: 16 };
    let spawned = crate::pty::spawn_shell(shell, Some(home), size, &extra, false, &plan).unwrap();
    let mut master = spawned.master.try_clone().unwrap();
    let mut said = Vec::new();
    let mut buffer = [0_u8; 4096];
    let began = std::time::Instant::now();
    let (mut typed, mut last_new) = (false, std::time::Instant::now());
    while began.elapsed() < std::time::Duration::from_secs(20) {
        match crate::pty::read_timeout(&spawned.master, &mut buffer, 100) {
            Ok(Some(0)) | Err(_) => break,
            Ok(Some(count)) => {
                said.extend_from_slice(&buffer[..count]);
                last_new = std::time::Instant::now();
            }
            Ok(None) => {}
        }
        // The first prompt is up when it has said `B`, and nothing more has come for a moment.
        if !typed && String::from_utf8_lossy(&said).contains("\x1b]133;B") && last_new.elapsed() > std::time::Duration::from_millis(300) {
            master.write_all(line.as_bytes()).unwrap();
            master.write_all(b"exit\r").unwrap();
            typed = true;
        }
    }
    let mut child = spawned.child;
    let _ = child.kill();
    let _ = child.wait();
    let _ = std::fs::remove_dir_all(&base);
    String::from_utf8_lossy(&said).into_owned()
}

#[cfg(unix)]
#[test]
fn a_program_typed_into_the_shell_of_a_pane_sees_what_the_persons_zshrc_zprofile_and_zshenv_export() {
    let Some(zsh) = ["/bin/zsh", "/usr/bin/zsh", "/opt/homebrew/bin/zsh", "/usr/local/bin/zsh"].iter().find(|path| Path::new(path).exists()) else {
        eprintln!("SKIPPED: zsh is not on this machine");
        return;
    };
    let home = kit::folder("pane-env-home");
    std::fs::write(home.join(".zshenv"), "export CURSIO_PROBE_ENV=3\n").unwrap();
    std::fs::write(home.join(".zprofile"), "export CURSIO_PROBE_PROFILE=2\n").unwrap();
    std::fs::write(home.join(".zshrc"), "PS1='$ '\nexport CURSIO_PROBE=1\n").unwrap();
    // The stand-in for a Thread's agent: it says what it sees of three names that only the files of the person set.
    let agent = home.join("agent.sh");
    std::fs::write(&agent, "#!/bin/sh\nprintf 'agent-sees:%s:%s:%s\\n' \"${CURSIO_PROBE-none}\" \"${CURSIO_PROBE_PROFILE-none}\" \"${CURSIO_PROBE_ENV-none}\"\n").unwrap();
    // The control: a program that is started by something that is not their shell sees none of the three. They are in no environment but the files'.
    let outside = std::process::Command::new("/bin/sh").arg(&agent).env_remove("CURSIO_PROBE").output().unwrap();
    assert_eq!(String::from_utf8_lossy(&outside.stdout).trim(), "agent-sees:none:none:none", "the names are in the environment of the test");
    let shown = shown_after_typing(zsh, &home, &format!("/bin/sh {}\r", agent.display()));
    assert!(shown.contains("agent-sees:1:2:3"), "{shown:?}");
    let _ = std::fs::remove_dir_all(&home);
}
