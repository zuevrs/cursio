//! The look at this PC: the reading that gives `Facts`. It only reads, and it never asks for more rights than the window has. What Windows says about itself in words of its own language is not read as words: the
//! account's groups and the access list are read as security identifiers, a service's state and a network's kind as the numbers of their types, a network's name as base64 of its UTF-8, so that a Windows in
//! any language gives the same facts.
//!
//! Most of it is read here, by the program itself: who the account is (`whoami`, one call for the groups and one for the number), where Cursio is, the key file, and port 22 (a connection to this PC that
//! reads the first line the server says). What only PowerShell can say, the service, the firewall rule, the networks, the addresses and the access list of the key file, is one script (`SCRIPT`) that prints
//! `key=value` lines; it is started with no profile and no window, reads and writes nothing, and is stopped when it takes longer than `SCRIPT_LIMIT`. The lines are parsed by `Facts::parse`, which is also how
//! a scripted run is given a PC to show (`CURSIO_PC_SETUP_STANDIN`, which only a build for scripts reads).
//!
//! The script is plain commands that PowerShell 5 has on every Windows 10 and 11, in blocks that each stand alone: one that fails (a locked-down PC may refuse a call) leaves the facts of the others and its
//! own as unknown. It has no double quote, so that the one argument it is given to `powershell -Command` is the same on every way of quoting.

use super::{Account, Facts, Keys, Place, Port};
use std::io::Read as _;
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, Instant};

/// The variable that names a file of `key=value` lines to show instead of looking at this PC: read by a build for scripts (`offscreen`) only.
const STAND_IN: &str = "CURSIO_PC_SETUP_STANDIN";

/// How long the script may take. A cold PowerShell and the first call that asks the firewall can take a few seconds.
const SCRIPT_LIMIT: Duration = Duration::from_secs(25);
/// How long a small program of the system (`whoami`) may take.
const SMALL_LIMIT: Duration = Duration::from_secs(5);
/// How long a connection to port 22 of this PC is waited for, and how long the first line of the server.
const PORT_WAIT: Duration = Duration::from_millis(1500);

/// The script. The key file and the account's own number are given as the variables `CURSIO_KEY_FILE` and `CURSIO_SELF_SID`, not written into it.
pub(super) const SCRIPT: &str = r#"$ErrorActionPreference = 'SilentlyContinue'
try {
  $s = Get-Service -Name sshd -ErrorAction Stop
  Write-Output ('sshd=' + [int]$s.Status)
  Write-Output ('sshd_start=' + [int]$s.StartType)
} catch {
  if ($_.FullyQualifiedErrorId -like 'NoServiceFoundForGivenName*') { Write-Output 'sshd=absent' }
}
try {
  $r = Get-NetFirewallRule -Name 'OpenSSH-Server-In-TCP' -ErrorAction Stop
  Write-Output 'rule=present'
  Write-Output ('rule_enabled=' + [int]($r.Enabled.ToString() -eq 'True'))
  Write-Output ('rule_profile=' + [int]$r.Profile)
} catch {
  if ($_.FullyQualifiedErrorId -like '*NotFound*') { Write-Output 'rule=absent' }
}
try {
  foreach ($p in @(Get-NetConnectionProfile -ErrorAction Stop)) {
    $link = @('Subnet', 'LocalNetwork', 'Internet')
    $up = ($link -contains $p.IPv4Connectivity.ToString()) -or ($link -contains $p.IPv6Connectivity.ToString())
    $name = [Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes([string]$p.Name))
    Write-Output ('net=' + $p.InterfaceIndex + '|' + [int]$p.NetworkCategory + '|' + [int]$up + '|b64:' + $name)
  }
  Write-Output 'nets=done'
} catch { }
try {
  foreach ($a in @(Get-NetIPAddress -AddressFamily IPv4 -ErrorAction Stop)) {
    if ($a.AddressState.ToString() -eq 'Preferred' -and $a.IPAddress -notlike '127.*' -and $a.IPAddress -notlike '169.254.*') { Write-Output ('addr=' + $a.IPAddress + '|' + $a.InterfaceIndex) }
  }
} catch { }
$f = $env:CURSIO_KEY_FILE
if ($f -and (Test-Path -LiteralPath $f)) {
  try {
    $acl = Get-Acl -LiteralPath $f -ErrorAction Stop
    $own = @('S-1-5-18', 'S-1-5-32-544', $env:CURSIO_SELF_SID)
    $other = @()
    foreach ($e in $acl.Access) {
      if ($e.AccessControlType -ne 'Allow') { continue }
      $sid = [string]$e.IdentityReference
      try { $sid = $e.IdentityReference.Translate([Security.Principal.SecurityIdentifier]).Value } catch { }
      if ($own -notcontains $sid) { $other += $sid }
    }
    Write-Output ('acl=' + ($other -join ','))
  } catch { }
}
"#;

/// Whether a scripted run was given a PC to show: the page is listed then, on any system, and its look is the file's.
pub fn stood_in() -> bool {
    cfg!(feature = "offscreen") && std::env::var_os(STAND_IN).is_some()
}

/// The facts of the file that a scripted run names, when it names one.
fn stand_in() -> Option<Facts> {
    if !cfg!(feature = "offscreen") {
        return None;
    }
    let file = std::env::var_os(STAND_IN)?;
    Some(Facts::parse(&std::fs::read_to_string(file).ok()?))
}

/// What a variable of the environment says, or nothing.
fn env_text(name: &str) -> String {
    std::env::var_os(name).map(|value| value.to_string_lossy().into_owned()).unwrap_or_default()
}

fn env_path(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).map(PathBuf::from).filter(|path| path.is_absolute())
}

/// The system folder of this Windows, where `SystemRoot` says it is.
fn system_dir() -> PathBuf {
    env_path("SystemRoot").unwrap_or_else(|| PathBuf::from(r"C:\Windows")).join("System32")
}

/// Looks at this PC. It waits for programs and for the disk, so it is run off the window's thread.
pub fn gather() -> Facts {
    if let Some(facts) = stand_in() {
        return facts;
    }
    let whoami = system_dir().join("whoami.exe");
    let (account, elevated) = account_of(&run(&whoami, &["/groups", "/fo", "csv", "/nh"], &[], SMALL_LIMIT).unwrap_or_default());
    let sid = sid_of(&run(&whoami, &["/user", "/fo", "csv", "/nh"], &[], SMALL_LIMIT).unwrap_or_default());
    let (key_path, key_shared) = key_file_of(account, env_path("USERPROFILE").as_deref(), env_path("PROGRAMDATA").as_deref());

    let powershell = system_dir().join("WindowsPowerShell").join("v1.0").join("powershell.exe");
    // The access list of a person's own file may name the person, and the list of the shared file may not.
    let own = if key_shared { String::new() } else { sid.clone().unwrap_or_default() };
    let said = run(
        &powershell,
        &["-NoProfile", "-NonInteractive", "-Command", SCRIPT],
        &[("CURSIO_KEY_FILE", key_path.display().to_string()), ("CURSIO_SELF_SID", own)],
        SCRIPT_LIMIT,
    )
    .map(|text| Facts::parse(&text))
    .unwrap_or_default();

    Facts {
        pc: env_text("COMPUTERNAME"),
        user: env_text("USERNAME"),
        sid,
        account,
        elevated,
        cursio: place_of(std::env::current_exe().ok().as_deref()),
        sshd: said.sshd,
        port: port_of(SocketAddr::from(([127, 0, 0, 1], 22)), PORT_WAIT),
        rule: said.rule,
        networks: said.networks,
        key_path: key_path.display().to_string(),
        key_shared,
        keys: if key_path.as_os_str().is_empty() { Keys::Unknown } else { look_at_key_file(&key_path) },
        acl: said.acl,
        addresses: said.addresses,
    }
}

/// Runs a program with no input and no window, with these variables added, and gives what it printed; none when it could not be started or did not end within `limit` (it is stopped then). What it printed
/// is waited for a few seconds after it ends, not for ever: a program that it started and that is still running holds the end of the pipe open.
pub(super) fn run(program: &Path, args: &[&str], envs: &[(&str, String)], limit: Duration) -> Option<String> {
    let mut command = crate::os_exec::command(program);
    command.args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
    for (name, value) in envs {
        command.env(name, value);
    }
    let mut child = command.spawn().ok()?;
    let mut out = child.stdout.take()?;
    let (send, receive) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = out.by_ref().take(256 * 1024).read_to_end(&mut bytes);
        let _ = send.send(bytes);
    });
    let deadline = Instant::now() + limit;
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(25)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
    receive.recv_timeout(Duration::from_secs(3)).ok().map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
}

/// Whether the account is an administrator, and whether this window has the full rights of one, from `whoami /groups /fo csv /nh`: the groups of the window's own token, each by its number, so that a Windows in
/// any language says the same. A member of Administrators who is not elevated has the group in the list too, marked as one that only denies (that is what the check wants: the account IS an administrator, and
/// sshd reads the shared file for it), and the level of trust says whether the window runs elevated (High is `S-1-16-12288`, System `S-1-16-16384`).
pub(super) fn account_of(groups: &str) -> (Account, bool) {
    if !groups.contains("\"S-1-") {
        return (Account::Unknown, false);
    }
    let has = |sid: &str| groups.contains(&format!("\"{sid}\""));
    let account = if has("S-1-5-32-544") { Account::Administrator } else { Account::Standard };
    (account, has("S-1-16-12288") || has("S-1-16-16384"))
}

/// The number of the account, from `whoami /user /fo csv /nh` (`"PC\name","S-1-5-21-..."`).
pub(super) fn sid_of(user: &str) -> Option<String> {
    user.split(['"', ',']).map(str::trim).find(|part| part.strip_prefix("S-1-").is_some_and(|rest| !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit() || c == '-'))).map(str::to_string)
}

/// Where a Mac finds Cursio: the launcher of the install, which names the build that is current and so stays the same through every update, when this program is a build of an install that has it; else
/// the program that runs now.
pub(super) fn place_of(exe: Option<&Path>) -> Option<Place> {
    let exe = exe?;
    if let Some(root) = exe.parent().and_then(Path::parent)
        && crate::win_install::version_that_runs(root, exe).is_some()
    {
        let launcher = root.join(crate::win_install::LAUNCHER);
        if launcher.is_file() {
            return Some(Place { path: launcher.display().to_string(), launcher: true });
        }
    }
    Some(Place { path: exe.display().to_string(), launcher: false })
}

/// Whether anything of this path is there for this window to see: a file that it may not open is there all the same.
fn is_there(path: &Path) -> bool {
    match std::fs::metadata(path) {
        Ok(_) => true,
        Err(error) => error.kind() == std::io::ErrorKind::PermissionDenied,
    }
}

/// The file that sshd reads the keys of this account from, and whether it is the one that the administrators share: that one for an administrator, the account's own `.ssh` file for anyone else, and where the
/// account is not known the shared file if it is there and the own file if it is not.
pub(super) fn key_file_of(account: Account, profile: Option<&Path>, program_data: Option<&Path>) -> (PathBuf, bool) {
    let shared = program_data.map(|folder| folder.join("ssh").join("administrators_authorized_keys"));
    let own = profile.map(|folder| folder.join(".ssh").join("authorized_keys"));
    match account {
        Account::Administrator => (shared.unwrap_or_default(), true),
        Account::Standard => (own.unwrap_or_default(), false),
        Account::Unknown => match (shared, own) {
            (Some(shared), _) if is_there(&shared) => (shared, true),
            (_, Some(own)) => (own, false),
            (Some(shared), None) => (shared, true),
            (None, None) => (PathBuf::new(), false),
        },
    }
}

/// How the key file stands for this window: not there, there and closed to it (the access list of the shared file does that to any program that is not an administrator's, and is what sshd wants), or read.
pub(super) fn look_at_key_file(path: &Path) -> Keys {
    use std::io::ErrorKind::{NotFound, PermissionDenied};
    let meta = match std::fs::metadata(path) {
        Ok(meta) => meta,
        Err(error) if error.kind() == NotFound => return Keys::Missing,
        Err(error) if error.kind() == PermissionDenied => return Keys::Closed { len: None },
        Err(_) => return Keys::Unknown,
    };
    let read = std::fs::File::open(path).and_then(|file| {
        let mut bytes = Vec::new();
        file.take(1024 * 1024).read_to_end(&mut bytes).map(|_| bytes)
    });
    match read {
        Ok(bytes) => Keys::Readable { keys: count_keys(&String::from_utf8_lossy(&bytes)) },
        Err(error) if error.kind() == PermissionDenied => Keys::Closed { len: Some(meta.len()) },
        Err(_) => Keys::Unknown,
    }
}

/// How many lines of a key file are a public key: a type of key (`ssh-ed25519`, `ecdsa-sha2-nistp256`, `sk-ssh-ed25519@openssh.com`, `ssh-rsa`) followed by its base64 (which begins `AAAA`), after any
/// options that the line starts with. A comment, a blank line and a line of anything else are not one, and a private key is none (a line of its text does not begin so).
pub(super) fn count_keys(text: &str) -> usize {
    text.lines()
        .filter(|line| {
            let words: Vec<&str> = line.split_whitespace().collect();
            !line.trim_start().starts_with('#')
                && words.iter().enumerate().any(|(at, word)| {
                    ["ssh-", "ecdsa-", "sk-"].iter().any(|kind| word.starts_with(kind)) && words.get(at + 1).is_some_and(|next| next.starts_with("AAAA"))
                })
        })
        .count()
}

/// What answers on `addr`: ssh when the first line that the server says begins with `SSH-` (it says it at once, so a server that says nothing is no ssh), something else when it is listening and says other
/// words or none, and nothing when no connection is made.
pub(super) fn port_of(addr: SocketAddr, wait: Duration) -> Port {
    let Ok(mut stream) = TcpStream::connect_timeout(&addr, wait) else { return Port::Silent };
    let _ = stream.set_read_timeout(Some(wait));
    let mut first = [0_u8; 256];
    let got = stream.read(&mut first).unwrap_or(0);
    let said = String::from_utf8_lossy(&first[..got]);
    match said.lines().next().map(str::trim) {
        Some(line) if line.starts_with("SSH-") => Port::Ssh(crate::graphemes::head(line, 80).to_string()),
        _ => Port::Other,
    }
}
