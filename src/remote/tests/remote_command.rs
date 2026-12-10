//! What the arguments of ssh say about a command that a person's ssh config gives a Computer (`RemoteCommand`, with `RequestTTY` beside it for a tmux that it attaches
//! on every login): ssh refuses a command that is given on its line as well (`Cannot execute command-line and remote command.`), so each connection that Cursio makes for
//! its own work says that the config has none, after the person's own options as the others do.

use super::*;

fn devbox() -> MachineConfig {
    MachineConfig { name: "devbox".into(), host: "devbox".into(), command: None, ssh_args: Vec::new(), watch: false }
}

/// Where the option `-o NAME` stands among the arguments.
fn option_at(args: &[String], option: &str) -> Option<usize> {
    args.windows(2).position(|pair| pair[0] == "-o" && pair[1] == option)
}

#[test]
fn the_connections_of_cursio_say_that_the_ssh_config_has_no_command_and_say_it_after_the_persons_own_options() {
    let mut machine = devbox();
    machine.ssh_args = vec!["-p".into(), "2222".into(), "-o".into(), "RemoteCommand=tmux attach".into()];
    let lists = [
        ssh_args(&machine),
        exec_args(&machine, &["ps".to_string()]),
        gitops_ssh_args(&machine, Path::new("/srv/app"), &["status".to_string()]),
    ];
    for args in lists {
        let own = option_at(&args, "RemoteCommand=tmux attach").unwrap_or_else(|| panic!("the person's own option stays: {args:?}"));
        let ours = option_at(&args, "RemoteCommand=none").unwrap_or_else(|| panic!("a connection of Cursio says the config has no command: {args:?}"));
        assert!(own < ours, "ssh keeps the first of an option given twice, so the person's own must be before ours: {args:?}");
        assert!(ours < args.iter().position(|arg| arg == "--").unwrap(), "{args:?}");
    }
    let plain = ssh_args(&devbox());
    assert_eq!(plain.iter().filter(|arg| arg.as_str() == "RemoteCommand=none").count(), 1, "{plain:?}");
}

#[test]
fn the_forward_that_the_window_makes_runs_no_command_and_is_not_told_anything_of_one() {
    let args = crate::forward::args(&devbox(), 4000, 3000);
    assert!(args.iter().any(|arg| arg == "-N"), "{args:?}");
    assert!(!args.iter().any(|arg| arg.contains("RemoteCommand")), "{args:?}");
}

#[test]
fn the_ssh_that_is_there_takes_a_command_on_its_line_for_a_host_whose_config_has_one() {
    // `ssh -G` reads the settings and the line and makes no connection; with the config below and no word about it, it ends with the refusal that a Computer of
    // such a person met on every command. Where there is no ssh the test ends here and nothing else is lost.
    let dir = std::env::temp_dir().join(format!("cursio-remote-command-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a folder to write in");
    let config = dir.join("config");
    std::fs::write(&config, "Host devbox\n  RemoteCommand tmux new -A -s main\n  RequestTTY yes\n").expect("the config is written");
    let ssh = crate::agents::on_path("ssh");
    let ask = |args: &[String]| {
        let out = Command::new(&ssh).arg("-G").arg("-F").arg(&config).args(args).stdin(Stdio::null()).output().ok()?;
        Some((out.status.success(), String::from_utf8_lossy(&out.stderr).into_owned()))
    };
    let args = exec_args(&devbox(), &["ps".to_string()]);
    let said = ask(&args);
    let _ = std::fs::remove_dir_all(&dir);
    let Some((worked, stderr)) = said else { return };
    assert!(worked, "ssh refused the line of a Computer whose config has a RemoteCommand: {stderr}");
}
