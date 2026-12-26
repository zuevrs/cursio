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
    disconnect: Cell<bool>,
}

impl Ssh for Local {
    fn run(&self, script: &str) -> Result<Executed, String> {
        if self.disconnect.replace(false) {
            return Err("connection lost".into());
        }
        self.put(script, &mut std::io::empty())
    }

    fn put(&self, script: &str, body: &mut dyn Read) -> Result<Executed, String> {
        let mut bytes = Vec::new();
        body.read_to_end(&mut bytes).unwrap();
        if !bytes.is_empty() && self.cut.replace(false) {
            bytes.truncate(bytes.len() / 2);
        }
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
    ssh.cut.set(true);
    assert!(install("next").is_err());
    assert!(!bin.join("cursio-next").exists());
    assert_eq!(fs::read_dir(&bin).unwrap().count(), 2);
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
    assert!(switched(&job, &plan_rollback(&changed).unwrap(), &changed, true).is_err());
    assert_eq!(active(), Path::new("cursio-next"));
    let plan = plan_rollback(&stale).unwrap();
    let before = fs::read(bin.join("cursio-next")).unwrap();
    put("echo next; exit 0");
    let bytes = fs::read(&exe).unwrap();
    let attempt = ssh.put(&send_script(&dir, "next", bytes.len() as u64), &mut bytes.as_slice()).unwrap();
    assert_eq!(attempt.code, STALE);
    assert_eq!(fs::read(bin.join("cursio-next")).unwrap(), before);
    put("echo third");
    install("third").unwrap();
    assert!(switched(&job, &plan, &stale, true).is_err());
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
