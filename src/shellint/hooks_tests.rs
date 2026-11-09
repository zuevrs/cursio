//! Cursio's zsh hooks run over the two command lines that broke another terminal's zsh integration (`fix150`, b467; Tern 0.9.8: "zsh no
//! longer prints `shift count must be <= $#` after `sudo -v` or a bare `env`"), and over what the script is allowed to define. The shell is
//! run as `zsh -f -i -c` with no terminal at all (a new session, standard input empty): nothing is typed and no pty is opened, so this runs
//! where the pty tests of `shellint::tests` do not. `-i` is what the script asks for (`[[ -o interactive ]]`); a `-c` shell draws no prompt,
//! so the driver does what zsh does around each line: the `preexec` hooks, the line, then the `precmd` hooks with the line's status.
//!
//! ble.sh and fast-syntax-highlighting are not installed on the machine that wrote this (no folder of either in the places they are put,
//! and no mention in `.zshrc` or `.bashrc`), so the way they meet these hooks was not run; what the test pins is what makes a meeting
//! impossible for zsh's side: the script defines no widget and wraps no function, and it only adds its own names to the hook lists.

#[cfg(unix)]
use super::*;
#[cfg(unix)]
use crate::atomic_file::kit;
#[cfg(unix)]
use std::process::{Command, Stdio};
#[cfg(unix)]
use std::time::Duration;

/// The driver: with `hooked` as its first argument the integration is read and the first prompt's hooks run; then each other argument is
/// run as a line of its own. The environment of the shell is the same in both modes, so that what `env` says is the same too.
#[cfg(unix)]
const DRIVER: &str = r#"
if [[ $1 == hooked ]]; then
  builtin source -- "$CURSIO_SHELL_INTEGRATION_DIR/zsh/cursio-integration.zsh"
  for hook in $precmd_functions; do $hook; done
fi
run() {
  local line=$1 hook
  for hook in $preexec_functions; do $hook "$line" "$line" "$line"; done
  eval "$line"
  local ended=$?
  for hook in $precmd_functions; do (exit $ended); $hook; done
  return $ended
}
for line in "${(@)argv[2,-1]}"; do run "$line"; done
"#;

#[cfg(unix)]
struct Heard {
    out: Vec<u8>,
    err: String,
    ended_well: bool,
}

#[cfg(unix)]
fn zsh() -> Option<String> {
    ["/bin/zsh", "/usr/bin/zsh", "/opt/homebrew/bin/zsh", "/usr/local/bin/zsh"].iter().find(|path| Path::new(path).exists()).map(|path| path.to_string())
}

/// `script` run by `zsh -f -i -c` with the arguments `args` (`$1` on), in an environment of five names and no terminal.
#[cfg(unix)]
fn run_zsh(zsh: &str, integration: &Path, home: &Path, script: &str, args: &[&str]) -> Heard {
    #[cfg(unix)]
    use std::os::unix::process::CommandExt as _;
    let mut command = Command::new(zsh);
    command
        .args(["-f", "-i", "-c", script, "cursio"])
        .args(args)
        .env_clear()
        .env("HOME", home)
        .env("PATH", "/usr/bin:/bin:/usr/sbin:/sbin")
        .env("TERM", "xterm-256color")
        .env("LANG", "en_US.UTF-8")
        .env("CURSIO_SHELL_INTEGRATION_DIR", integration)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    // A new session has no terminal to ask for a password on: `sudo -v` fails at once instead of waiting for a person.
    // SAFETY: `setsid` is async-signal-safe and touches nothing of the parent.
    unsafe {
        command.pre_exec(|| {
            libc::setsid();
            Ok(())
        });
    }
    let child = command.spawn().expect("zsh starts");
    let pid = child.id();
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = sender.send(child.wait_with_output());
    });
    match receiver.recv_timeout(Duration::from_secs(60)) {
        Ok(Ok(output)) => Heard { out: output.stdout, err: String::from_utf8_lossy(&output.stderr).into_owned(), ended_well: output.status.success() },
        other => {
            // SAFETY: a signal to a process of this test's own making.
            unsafe { libc::kill(pid as i32, libc::SIGKILL) };
            panic!("zsh did not end within a minute: {:?}", other.map(|_| ()));
        }
    }
}

/// The marks of the hooks (`OSC 133` and `OSC 7`) in a shell's output, and the output without them.
#[cfg(unix)]
fn without_marks(out: &[u8]) -> (Vec<String>, Vec<u8>) {
    let (mut marks, mut rest, mut at) = (Vec::new(), Vec::new(), 0);
    while at < out.len() {
        let is_mark = out[at..].starts_with(b"\x1b]133;") || out[at..].starts_with(b"\x1b]7;");
        match (is_mark, out[at..].iter().position(|byte| *byte == 0x07)) {
            (true, Some(end)) => {
                marks.push(String::from_utf8_lossy(&out[at + 2..at + end]).into_owned());
                at += end + 1;
            }
            _ => {
                rest.push(out[at]);
                at += 1;
            }
        }
    }
    (marks, rest)
}

#[cfg(unix)]
#[test]
fn the_hooks_leave_what_zsh_says_of_sudo_v_and_a_bare_env_as_the_plain_shell_says_it() {
    let Some(zsh) = zsh() else {
        eprintln!("SKIPPED: zsh is not on this machine");
        return;
    };
    let base = kit::folder("zsh-hooks");
    let integration = install_in(&base).unwrap();
    let home = base.join("home");
    std::fs::create_dir_all(&home).unwrap();
    let lines = ["sudo -v", "env", "sudo -v; env"];
    let plain = run_zsh(&zsh, &integration, &home, DRIVER, &[&["plain"], &lines[..]].concat());
    let hooked = run_zsh(&zsh, &integration, &home, DRIVER, &[&["hooked"], &lines[..]].concat());
    // What the plain shell says to the person is what the hooked one says: the same words on standard error, the same end.
    assert_eq!(hooked.err, plain.err, "standard error differs");
    assert!(!hooked.err.contains("shift count"), "{}", hooked.err);
    assert_eq!((hooked.ended_well, plain.ended_well), (true, true), "zsh ended badly: {}", hooked.err);
    // Standard output differs by the marks and by nothing else (what `env` printed is not shown here: it is the environment).
    let (marks, rest) = without_marks(&hooked.out);
    assert!(rest == plain.out, "standard output without the marks differs from the plain shell's ({} and {} bytes)", rest.len(), plain.out.len());
    assert!(without_marks(&plain.out).0.is_empty(), "the plain shell marks nothing");
    // Each of the three lines began and ended once, and the end of `env` says that it was well.
    let began = marks.iter().filter(|mark| mark.starts_with("133;C")).count();
    let ended: Vec<&String> = marks.iter().filter(|mark| mark.starts_with("133;D")).collect();
    assert_eq!((began, ended.len()), (3, 3), "{marks:?}");
    assert_eq!(ended[1], "133;D;0;cursio", "{marks:?}");
    assert_eq!(ended[2], "133;D;0;cursio", "{marks:?}");
    let _ = std::fs::remove_dir_all(&base);
}

/// What the script adds to a shell: the names of its functions before and after, and the hook lists a person had begun with.
#[cfg(unix)]
#[test]
fn the_script_defines_only_its_own_functions_and_puts_its_hooks_around_the_persons_and_wraps_nothing() {
    let Some(zsh) = zsh() else {
        eprintln!("SKIPPED: zsh is not on this machine");
        return;
    };
    let base = kit::folder("zsh-hooks-names");
    let integration = install_in(&base).unwrap();
    let home = base.join("home");
    std::fs::create_dir_all(&home).unwrap();
    let script = r#"
my_precmd() { :; }
my_preexec() { :; }
precmd_functions=(my_precmd)
preexec_functions=(my_preexec)
before=(${(k)functions})
widgets_before=(${(k)widgets})
builtin source -- "$CURSIO_SHELL_INTEGRATION_DIR/zsh/cursio-integration.zsh"
for hook in $precmd_functions; do $hook; done
added=()
for name in ${(k)functions}; do (( ${before[(Ie)$name]} )) || added+=($name); done
print -r -- "added: ${(j: :)${(o)added}}"
print -r -- "precmd: $precmd_functions"
print -r -- "preexec: $preexec_functions"
new_widgets=()
for name in ${(k)widgets}; do (( ${widgets_before[(Ie)$name]} )) || new_widgets+=($name); done
print -r -- "widgets: ${(j: :)${(o)new_widgets}}"
"#;
    let heard = run_zsh(&zsh, &integration, &home, script, &[]);
    assert!(heard.ended_well, "{}", heard.err);
    let (_, said) = without_marks(&heard.out);
    let said = String::from_utf8_lossy(&said).into_owned();
    let line = |name: &str| said.lines().find_map(|line| line.strip_prefix(name)).unwrap_or_else(|| panic!("no `{name}` in {said:?}")).trim().to_string();
    let added: Vec<String> = line("added:").split_whitespace().map(str::to_string).collect();
    assert!(!added.is_empty() && added.iter().all(|name| name.starts_with("__cursio_")), "functions that are not its own: {added:?}");
    assert_eq!(line("precmd:"), "__cursio_first my_precmd __cursio_last", "its hooks stand first and last, and the person's between them");
    assert_eq!(line("preexec:"), "my_preexec __cursio_preexec");
    assert_eq!(line("widgets:"), "", "no widget of the line editor was added, and none of its own was taken over");
    // And in the text: no widget, no wrapper of a command, no `shift` (which was what failed for the other terminal).
    let text = FILES.iter().find(|(path, _)| *path == "zsh/cursio-integration.zsh").map(|(_, text)| *text).unwrap();
    let code: String = text.lines().filter(|line| !line.trim_start().starts_with('#')).collect::<Vec<_>>().join("\n");
    for word in ["zle", "bindkey", "add-zle-hook-widget", "shift", "alias ", "functions["] {
        assert!(!code.contains(word), "the script uses `{word}`");
    }
    let _ = std::fs::remove_dir_all(&base);
}
