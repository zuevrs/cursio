//! What the arguments of ssh say about forwards: those that a person's ssh config makes for a Computer are never opened by the connections that
//! Cursio makes for its own work (a command, a conversation of its protocol), and the forward that the window makes for a page keeps its `-L`.

use super::*;

fn devbox() -> MachineConfig {
    MachineConfig { name: "devbox".into(), host: "devbox".into(), command: None, ssh_args: Vec::new(), watch: false }
}

/// Where the option `-o NAME` stands among the arguments.
fn option_at(args: &[String], option: &str) -> Option<usize> {
    args.windows(2).position(|pair| pair[0] == "-o" && pair[1] == option)
}

/// What `ssh -G` prints for `args`, a line each: it reads the settings and prints what they come to, and makes no connection. `None` where
/// there is no ssh to run, so that a test of what the real ssh reads is skipped there and nothing else is lost.
fn said_by_ssh_g(args: &[String]) -> Option<Vec<String>> {
    let ssh = crate::agents::on_path("ssh");
    let out = Command::new(ssh).args(["-F", "/dev/null", "-G"]).args(args).stdin(Stdio::null()).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).lines().map(str::to_string).collect())
}

#[test]
fn the_connections_of_cursio_clear_the_forwards_of_the_ssh_config_and_say_it_after_the_persons_own_options() {
    let mut machine = devbox();
    machine.ssh_args = vec!["-p".into(), "2222".into(), "-o".into(), "ClearAllForwardings=no".into()];
    let lists = [
        ssh_args(&machine),
        exec_args(&machine, &["ps".to_string()]),
        gitops_ssh_args(&machine, Path::new("/srv/app"), &["status".to_string()]),
    ];
    for args in lists {
        let own = option_at(&args, "ClearAllForwardings=no").unwrap_or_else(|| panic!("the person's own option stays: {args:?}"));
        let ours = option_at(&args, "ClearAllForwardings=yes").unwrap_or_else(|| panic!("a connection of Cursio clears the forwards: {args:?}"));
        assert!(own < ours, "ssh keeps the first of an option given twice, so the person's own must be before ours: {args:?}");
        assert!(ours < args.iter().position(|arg| arg == "-T").unwrap(), "{args:?}");
    }
    let plain = ssh_args(&devbox());
    assert_eq!(plain.iter().filter(|arg| arg.as_str() == "ClearAllForwardings=yes").count(), 1, "{plain:?}");
}

#[test]
fn the_forward_that_the_window_makes_keeps_its_own_l_and_is_not_told_to_clear_it() {
    let args = crate::forward::args(&devbox(), 4000, 3000);
    assert!(args.iter().any(|arg| arg == "-L"), "{args:?}");
    assert!(!args.iter().any(|arg| arg.contains("ClearAllForwardings")), "{args:?}");
}

#[test]
fn the_ssh_that_is_there_reads_the_option_and_a_computer_can_still_say_otherwise() {
    let mut machine = devbox();
    let Some(said) = said_by_ssh_g(&ssh_args(&machine)) else { return };
    assert!(said.iter().any(|line| line == "clearallforwardings yes"), "ssh does not read it as asked: {said:?}");
    machine.ssh_args = vec!["-o".into(), "ClearAllForwardings=no".into()];
    let said = said_by_ssh_g(&ssh_args(&machine)).expect("the same ssh ran a moment ago");
    assert!(said.iter().any(|line| line == "clearallforwardings no"), "a person's own word is not first: {said:?}");
}
