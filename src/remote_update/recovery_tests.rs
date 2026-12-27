#![cfg(unix)]

use super::*;
use std::cell::Cell;
use std::fs;
use std::io::Write;
use std::process::{Command, Stdio};

/// Execute only the generated scripts in a private local installation.
#[derive(Default)]
struct Local {
    cut: Cell<bool>,
    redirect: Cell<bool>,
    disconnect: Cell<bool>,
    lose_reply: Cell<bool>,
}

impl Ssh for Local {
    fn run(&self, script: &str) -> Result<Executed, String> {
        if self.disconnect.replace(false) {
            return Err("connection lost".into());
        }
        let done = self.put(script, &mut std::io::empty())?;
        if script.contains("./current --build") && self.lose_reply.replace(false) {
            assert_eq!(done.code, 0);
            return Err("interrupted reply".into());
        }
        Ok(done)
    }

    fn put(&self, script: &str, body: &mut dyn Read) -> Result<Executed, String> {
        let mut bytes = Vec::new();
        body.read_to_end(&mut bytes).unwrap();
        if !bytes.is_empty() && self.cut.replace(false) {
            bytes.truncate(bytes.len() / 2);
        }
        let node = if self.redirect.get() { "alternate" } else { "selected" };
        let script = format!("id() {{ echo 501; }}\nuname() {{ if [ \"$1\" = -n ]; then echo {node}; else command uname \"$@\"; fi; }}\n{script}");
        let mut child = Command::new("/bin/sh").arg("-c").arg(script).env_clear().env("PATH", "/usr/bin:/bin")
            .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
        child.stdin.take().unwrap().write_all(&bytes).unwrap();
        let out = child.wait_with_output().unwrap();
        Ok(Executed {
            code: out.status.code().unwrap(),
            stdout: String::from_utf8(out.stdout).unwrap(),
            stderr: String::from_utf8(out.stderr).unwrap(),
        })
    }

    fn get(&self, _: &str, _: &mut dyn Write) -> Result<Executed, String> {
        panic!("unexpected download")
    }
}

#[test]
fn recover_a_known_computer_without_losing_its_active_build() {
    let root = std::env::temp_dir().join(format!("cursio-recovery-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let bin = root.join("remote bin");
    let dir = quote(bin.to_str().unwrap());
    let ssh = Local::default();
    let job = Job { ssh: &ssh, host: "fixture", dir: &dir };
    let ours = look(&job).unwrap().platform.unwrap();
    let exe = root.join("candidate");
    let install = |build: &str| update(&job, &ours, &exe, &[], build, &mut |_| {});
    let active = || fs::read_link(bin.join("current")).unwrap();
    let put = |body: &str| fs::write(&exe, format!("#!/bin/sh\n{body}\n")).unwrap();
    put("echo old");
    assert!(install("old").unwrap().sent);
    put("echo next");
    let before = fs::read_dir(&bin).unwrap().count();
    ssh.cut.set(true);
    assert!(install("next").is_err());
    assert!(!bin.join("cursio-next").exists());
    assert_eq!(fs::read_dir(&bin).unwrap().count(), before);
    put("echo next; exit 1");
    assert!(install("next").is_err());
    assert!(!bin.join("cursio-next").exists());
    put("echo next");
    let foreign = Platform::parse("Other cpu").unwrap();
    assert!(update(&job, &foreign, &exe, &[], "next", &mut |_| {}).is_err());
    assert_eq!(active(), Path::new("cursio-old"));
    assert!(update(&job, &ours, &exe, &[], "next", &mut |step| {
        if step == Step::Switching {
            ssh.disconnect.set(true);
        }
    }).is_err());
    assert_eq!(active(), Path::new("cursio-old"));
    assert!(!install("next").unwrap().sent);
    assert!(install("next").unwrap().nothing);
    let other_bin = root.join("other");
    let other_dir = quote(other_bin.to_str().unwrap());
    let other = Job { ssh: &ssh, host: "other", dir: &other_dir };
    put("echo independent");
    update(&other, &ours, &exe, &[], "independent", &mut |_| {}).unwrap();
    let stale = look(&job).unwrap();
    let mut changed = stale.clone();
    changed.platform = Some(foreign);
    let kept = bin.join("cursio-old");
    let original = fs::read(&kept).unwrap();
    fs::write(&kept, "#!/bin/sh\ntouch wrong-target\necho old\n").unwrap();
    assert!(switched(&job, &plan_rollback(&changed).unwrap(), &changed, true, None, None).is_err());
    assert_eq!(active(), Path::new("cursio-next"));
    assert!(!bin.join("wrong-target").exists());
    assert!(roll_back(&job, &mut |_| {}).is_err());
    assert!(!bin.join("wrong-target").exists());
    fs::write(&kept, original).unwrap();
    let plan = plan_rollback(&stale).unwrap();
    let before = fs::read(bin.join("cursio-next")).unwrap();
    put("echo next; exit 0");
    let bytes = fs::read(&exe).unwrap();
    let attempt = ssh.put(&send_script(&dir, "next", bytes.len() as u64), &mut bytes.as_slice()).unwrap();
    assert_eq!(attempt.code, STALE);
    assert_eq!(fs::read(bin.join("cursio-next")).unwrap(), before);
    put("echo third");
    install("third").unwrap();
    assert!(switched(&job, &plan, &stale, true, None, None).is_err());
    assert_eq!(active(), Path::new("cursio-third"));
    fs::write(bin.join("cursio-third"), "#!/bin/sh\necho third\nexit 1\n").unwrap();
    assert!(install("third").is_err());
    assert_eq!(roll_back(&job, &mut |_| {}).unwrap().build, "next");
    assert_eq!(active(), Path::new("cursio-next"));
    assert!(roll_back(&job, &mut |_| {}).is_err());
    assert_eq!(active(), Path::new("cursio-next"));
    assert_eq!(look(&other).unwrap().current_build(), Some("independent"));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn retry_after_a_lost_switch_reply_reopens_only_the_selected_installation() {
    use crate::config::MachineConfig;
    use crate::control::machine_update_said;

    let root = std::env::temp_dir().join(format!("cursio-reply-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let bin = root.join("first");
    let dir = quote(bin.to_str().unwrap());
    let other = quote(root.join("second").to_str().unwrap());
    let exe = root.join("candidate");
    let machine = MachineConfig { name: "dev".into(), host: "fixture".into(), command: None, ssh_args: vec![], watch: false };
    let ssh = Local::default();
    let job = Job { ssh: &ssh, host: &machine.host, dir: &dir };
    let ours = look(&job).unwrap().platform.unwrap();
    let install = |over: &Local, folder: &str, build: &str| {
        update_machine_with(&machine, over, &ours, &exe, &[], build, folder, &mut |_| {})
    };
    fs::write(&exe, "#!/bin/sh\ncase $1 in --build) echo old;; session) echo ready; read request || exit 1; echo old;; *) exit 2;; esac\n").unwrap();
    install(&ssh, &dir, "old").unwrap();
    install(&ssh, &other, "old").unwrap();
    let mut session = Command::new(bin.join("current")).arg("session").env_clear()
        .stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    let mut output = std::io::BufReader::new(session.stdout.take().unwrap());
    let mut ready = String::new();
    std::io::BufRead::read_line(&mut output, &mut ready).unwrap();
    assert_eq!(ready, "ready\n");
    fs::write(&exe, "#!/bin/sh\necho old\necho next >&2\n").unwrap();
    assert!(install(&ssh, &dir, "next").is_err());
    assert_eq!(look(&job).unwrap().current_build(), Some("old"));
    let probe = "#!/bin/sh\n[ \"$1\" = --build ] || exit 2\ncase $0 in */current) if [ -f fail ]; then echo old; exit 0; fi;; esac\necho next\n";
    fs::write(&exe, probe).unwrap();
    ssh.lose_reply.set(true);
    assert!(install(&ssh, &dir, "next").is_err());
    assert_eq!(fs::read_link(bin.join("current")).unwrap(), Path::new("cursio-next"));
    session.stdin.take().unwrap().write_all(b"version\n").unwrap();
    assert_eq!(std::io::read_to_string(output).unwrap(), "old\n");
    assert!(session.wait().unwrap().success());
    fs::remove_file(&exe).unwrap();

    let restarted = Local::default();
    let result = install(&restarted, &dir, "next").unwrap();
    let (out, err, status) = machine_update_said(&machine, &result, true);
    assert_eq!((err, status), (String::new(), 0));
    assert_eq!(out, r#"{
  "machine": "dev",
  "host": "fixture",
  "build": "next",
  "previous": "old",
  "sent": false,
  "up_to_date": true,
  "pruned": 0,
  "message": null
}"#);
    assert_eq!(look(&Job { ssh: &restarted, host: "second", dir: &other }).unwrap().current_build(), Some("old"));
    let fresh = Job { ssh: &restarted, ..job };
    assert_eq!(roll_back(&fresh, &mut |_| {}).unwrap().build, "old");
    fs::write(bin.join("fail"), b"").unwrap();
    assert!(install(&restarted, &dir, "next").is_err());
    assert!(install(&restarted, &dir, "next").is_err());
    assert_eq!(roll_back(&fresh, &mut |_| {}).unwrap().build, "old");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_concurrent_switch_during_the_active_probe_invalidates_even_a_no_op() {
    let root = std::env::temp_dir().join(format!("cursio-active-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let dir = quote(root.to_str().unwrap());
    let ssh = Local::default();
    let job = Job { ssh: &ssh, host: "local", dir: &dir };
    let platform = look(&job).unwrap().platform.unwrap();
    let candidate = root.join("candidate");
    let install = |build: &str| update(&job, &platform, &candidate, &[], build, &mut |_| {});
    fs::write(&candidate, "#!/bin/sh\necho stable\n").unwrap();
    install("stable").unwrap();
    let body = "#!/bin/sh\ncase $0 in */current) if [ -f race ]; then\n\
                ln -s cursio-stable replacement && mv -f replacement current || exit 1\n\
                fi;; esac\necho pending\n";
    fs::write(&candidate, body).unwrap();
    install("pending").unwrap();
    fs::write(root.join("race"), b"").unwrap();
    assert!(install("pending").is_err());
    assert_eq!(look(&job).unwrap().current_build(), Some("stable"));
    fs::remove_file(root.join("race")).unwrap();
    fs::remove_file(&candidate).unwrap();
    assert!(!install("pending").unwrap().sent);
    assert!(install("pending").unwrap().nothing);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_matching_stamp_cannot_authorize_changed_bytes_or_a_redirected_alias() {
    let root = std::env::temp_dir().join(format!("cursio-integrity-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let bin = root.join("remote");
    let dir = quote(bin.to_str().unwrap());
    let ssh = Local::default();
    let job = Job { ssh: &ssh, host: "fixture", dir: &dir };
    let ours = look(&job).unwrap().platform.unwrap();
    let exe = root.join("candidate");
    let install = |build: &str, tell: &mut dyn FnMut(Step)| update(&job, &ours, &exe, &[], build, tell);
    fs::write(&exe, "#!/bin/sh\necho original\n").unwrap();
    install("original", &mut |_| {}).unwrap();
    let original = fs::read(bin.join("current")).unwrap();
    let ran = root.join("executed");
    let good = format!("#!/bin/sh\n: {}\necho upgrade\n", quote(ran.to_str().unwrap()));
    let bad = good.replace(": ", "> ");
    assert_eq!(good.len(), bad.len());
    fs::write(&exe, &good).unwrap();
    assert!(install("upgrade", &mut |step| {
        if matches!(step, Step::Sending { sent: 0, .. }) {
            fs::write(&exe, &bad).unwrap();
        }
    }).is_err());
    assert!(!ran.exists());
    assert!(!bin.join("cursio-upgrade").exists());
    fs::write(&exe, &good).unwrap();
    assert!(install("upgrade", &mut |step| {
        if matches!(step, Step::Sending { sent: 0, .. }) {
            ssh.redirect.set(true);
        }
    }).is_err());
    ssh.redirect.set(false);
    assert!(!bin.join("cursio-upgrade").exists());
    let kept = bin.join("cursio-upgrade");
    assert!(install("upgrade", &mut |step| {
        if step == Step::Switching {
            fs::write(&kept, &bad).unwrap();
        }
    }).is_err());
    assert!(install("upgrade", &mut |_| {}).is_err());
    assert!(!ran.exists());
    assert_eq!(fs::read(bin.join("current")).unwrap(), original);
    fs::write(&kept, &good).unwrap();
    assert!(install("upgrade", &mut |step| {
        if step == Step::Switching {
            ssh.redirect.set(true);
        }
    }).is_err());
    ssh.redirect.set(false);
    assert_eq!(fs::read(bin.join("current")).unwrap(), original);
    assert!(!install("upgrade", &mut |_| {}).unwrap().sent);
    fs::write(&kept, &bad).unwrap();
    fs::remove_file(&exe).unwrap();
    assert!(install("upgrade", &mut |_| {}).is_err());
    assert!(!ran.exists());
    roll_back(&job, &mut |_| {}).unwrap();
    assert_eq!(fs::read(bin.join("current")).unwrap(), original);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn failed_active_launch_restores_both_commands_before_retry_and_rollback() {
    let root = std::env::temp_dir().join(format!("cursio-links-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let dir = quote(root.to_str().unwrap());
    let ssh = Local::default();
    let job = Job { ssh: &ssh, host: "local", dir: &dir };
    let platform = look(&job).unwrap().platform.unwrap();
    let exe = root.join("candidate");
    let install = |build: &str| update(&job, &platform, &exe, &[], build, &mut |_| {});
    let links = || ["current", "previous"].map(|name| fs::read_link(root.join(name)).ok());
    let launch = || {
        let reply = Command::new(root.join("current")).env_clear().arg("--build").output().unwrap();
        assert!(reply.status.success());
        String::from_utf8(reply.stdout).unwrap().trim().to_owned()
    };
    fs::write(&exe, "#!/bin/sh\ncase $0 in */current) [ ! -f broken ] || exit 9;; esac\necho first\n").unwrap();
    fs::write(root.join("broken"), []).unwrap();
    assert!(install("first").is_err());
    assert_eq!(links(), [None, None]);
    fs::remove_file(root.join("broken")).unwrap();
    assert!(!install("first").unwrap().sent);
    fs::write(&exe, "#!/bin/sh\necho second\n").unwrap();
    install("second").unwrap();
    // Lose the shell between the two publications. Exercise the same
    // EXIT handler as an interrupted connection, with the original status.
    let snapshot = look(&job).unwrap();
    let plan = plan_rollback(&snapshot).unwrap();
    let script = switch_checked(&dir, &plan, &snapshot_guard(&snapshot, None), None);
    let interrupted = format!(r#"mv() {{
        command mv "$@" || exit 1
        if [ "$(readlink current)" = "$(readlink previous)" ]; then exit 23; fi
    }}
    {script}"#);
    let initial = links();
    assert_eq!(ssh.run(&interrupted).unwrap().code, 23);
    assert_eq!(links(), initial);
    assert_eq!(launch(), "second");
    fs::write(root.join("broken"), []).unwrap();
    assert!(roll_back(&job, &mut |_| {}).is_err());
    assert_eq!(links(), initial);
    assert_eq!(launch(), "second");
    fs::write(&exe, "#!/bin/sh\ncase $0 in */current) [ ! -f broken ] || { echo other; exit 0; };; esac\necho third\n").unwrap();
    assert!(install("third").is_err());
    assert_eq!(links(), initial);
    assert_eq!(launch(), "second");
    fs::remove_file(root.join("broken")).unwrap();
    assert!(!install("third").unwrap().sent);
    assert_eq!(launch(), "third");
    roll_back(&job, &mut |_| {}).unwrap();
    assert_eq!(launch(), "second");
    fs::remove_dir_all(root).unwrap();
}
