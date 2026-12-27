//! A Windows computer as the other end of a window on a Mac or a Linux (build182 t4).
//!
//! What a window asks of another computer is a line of `sh` (`remote::remote_command`, the scripts of `remote_update`). The OpenSSH of Windows gives
//! what it is sent to `cmd`, its default shell (a PowerShell, when an administrator set that), and there is no `sh` there: `'sh' is not recognized as
//! an internal or external command`. So what is asked of a Windows computer is a PowerShell script, sent as ONE word: `powershell -NoProfile
//! -NonInteractive -EncodedCommand <base64 of the script in UTF-16LE>` (`encoded`). That text is letters, digits, `+`, `/` and `=`, which `cmd`,
//! PowerShell and `sh` each read as a word and as nothing else, so how the line is quoted on its way does not matter. What a script holds of a
//! person's own text (the program of a `command`, its words) is written in it as a PowerShell string (`literal`, the rule of `os_shell::PowerShell`)
//! and, where it is the command line of a Windows program, as one (`win_arg`, the rules of `CommandLineToArgvW`).
//!
//! Which computer is a Windows one is told by its `command` (`is_windows_command`): a program as Windows writes one, `cursio.exe` or
//! `C:\...\cursio.cmd`. A computer with no `command` is asked in `sh` as ever, and says `'sh' is not recognized`, which `remote::needs_of` reads as the
//! Cursio that is not there ("give its place as `command`"). The folder of the builds is told the same way: the `dir` of an update
//! (`remote_update::Job`) is `HOME_DIR` below for a Windows computer, and `remote_update` builds a Windows script where its `dir` is one of Windows
//! (`is_dir`).
//!
//! The three scripts of an update are those of `remote_update` in PowerShell. `look_script` says what is there. `send_script` receives the program on
//! its input into the folder `.stage-<build>` (a name that begins with a dot is no version), counts it, runs it with `--build` to see that it says the
//! build that was meant, and only then renames the folder to `<build>`. `switch_script` runs it once more, writes the pointers `previous` and `current`
//! whole and takes away the builds that are not wanted, which a build that runs is not (Windows does not remove a program that runs). The names and the
//! rules are those of `win_install`, which keeps them for this computer: a test says that the two are the same, over a folder, in PowerShell.
//!
//! What was not run here, and is owed to a PC that has a real second computer: the line through the ssh of a Mac to the sshd of Windows. The scripts
//! were run as files (`powershell -File`) over a folder of a test's own, and the line was decoded again by a test; `-EncodedCommand` was not run, for an
//! antivirus on a company PC takes it for what malware does.

use crate::os_shell::{PowerShell, Typed as _};
use crate::remote_update::{MISSING, NOT_THE_BUILD, Plan, SHORT};

/// What a script for a Windows computer begins with (a comment, to PowerShell): `remote::Over` sends a script that has it as `encoded`, and any other
/// as `sh -c`.
pub const MARK: &str = "#cursio-windows\n";

/// The folder of the builds, as the shell there says it: the `dir` of an update of a Windows computer, where `win_install` keeps them.
pub const HOME_DIR: &str = r"%LOCALAPPDATA%\Programs\Cursio";

/// What a script says when there is nothing to run: the command has a character in it that no quoting makes safe, or the line would be too long.
const CANNOT_TYPE: &str = "cursio: the command has a character in it that cannot be sent to a Windows computer";
const TOO_LONG: &str = "cursio: the command is too long to be sent to a Windows computer";
/// What `cmd` takes as one command line is 8191 characters, and the line of ssh has `cmd /c ` and the start of the line in front of the script.
const MOST_LINE: usize = 8000;

/// Whether a text begins with a drive and a path: `C:\` or `C:/`.
fn has_drive(text: &str) -> bool {
    let bytes = text.as_bytes();
    bytes.len() >= 3 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' && matches!(bytes[2], b'\\' | b'/')
}

/// The program of a `command` and what follows it, as a person writes one for Windows: a program in `"` is what is in them; one that is not goes to the
/// end of its first word, or, when it is a path that has a space in it (it begins with a drive, a share or a variable, and no option is in front of the
/// end of its file), to the end of the first `.exe`, `.cmd` or `.bat`.
fn split(command: &str) -> (&str, &str) {
    let command = command.trim();
    if let Some(inner) = command.strip_prefix('"') {
        return match inner.split_once('"') {
            Some((program, rest)) => (program, rest.trim_start()),
            None => (inner, ""),
        };
    }
    let first = command.split_whitespace().next().map_or(0, str::len);
    let a_path = has_drive(command) || command.starts_with(r"\\") || command.starts_with('%');
    let end = if a_path { through_extension(command).filter(|end| !command[..*end].contains(" -")).unwrap_or(first) } else { first };
    (&command[..end], command[end..].trim_start())
}

/// Where the first `.exe`, `.cmd` or `.bat` of a command ends, when a space or the end of the command follows it.
fn through_extension(command: &str) -> Option<usize> {
    let lower = command.to_ascii_lowercase();
    [".exe", ".cmd", ".bat"]
        .into_iter()
        .filter_map(|extension| {
            lower.match_indices(extension).map(|(at, _)| at + extension.len()).find(|end| lower[*end..].chars().next().is_none_or(char::is_whitespace))
        })
        .min()
}

/// Whether a `command` is a program as Windows writes one: it begins with a drive (`C:\`), a share (`\\`) or a variable (`%LOCALAPPDATA%\`), or it ends in
/// `.exe`, `.cmd` or `.bat`. What a `sh` is given (`~/bin/cursio`, `printf '%s\n'`, `$HOME/x`) is none of these.
pub fn is_windows_command(command: &str) -> bool {
    let (program, _) = split(command);
    let lower = program.to_ascii_lowercase();
    has_drive(program)
        || program.starts_with(r"\\")
        || program.strip_prefix('%').is_some_and(|rest| rest.contains('%'))
        || [".exe", ".cmd", ".bat"].into_iter().any(|extension| lower.ends_with(extension))
}

/// Whether a `command` is a Windows one that names Cursio's own program, the one that an update keeps: `cursio.exe` or `cursio.cmd` by name, or the
/// launcher in the folder of the builds (`%LOCALAPPDATA%\Programs\Cursio\cursio.cmd`, or with the variable written out). It runs the build that `current`
/// names when there is one, and so an update changes what it runs; any other program is the person's own, which an update does not touch. A bare
/// `cursio` is no Windows command, and a Computer that says it is what it always was.
pub fn is_ours(command: &str) -> bool {
    let (program, _) = split(command);
    let lower = program.to_ascii_lowercase().replace('/', "\\");
    is_windows_command(command) && (matches!(lower.as_str(), "cursio.exe" | "cursio.cmd") || lower.ends_with(r"\programs\cursio\cursio.cmd"))
}

/// Whether the `dir` of an update is one of a Windows computer.
pub fn is_dir(dir: &str) -> bool {
    let dir = dir.trim();
    dir.starts_with('%') || dir.starts_with(r"\\") || has_drive(dir)
}

/// Whether what a login said is that there is no `sh` (`cmd` says it so, and so does a PowerShell that is the shell of the account).
pub fn lacks_sh(said: &str) -> bool {
    said.to_lowercase().contains("'sh' is not recognized")
}

/// `text` as a PowerShell string: in `'`, with a `'` written twice (and each of the typographic ones, which PowerShell reads as a `'`), as
/// `os_shell::PowerShell` words it. None when it has a control character, which no quoting makes safe (a line end ends the statement that it is in).
fn literal(text: &str) -> Option<String> {
    let word = PowerShell.quote(text)?;
    Some(if word.starts_with('\'') { word } else { format!("'{word}'") })
}

/// One argument as the command line of a Windows program holds it, so that `CommandLineToArgvW` (and the start of every program written in C, and of
/// .NET) reads it back as that word: in `"` when it has a space, a tab or a `"` in it, or is empty, with the backslashes in front of a `"` (and at the end,
/// in front of the one that closes) written twice, and each `"` of the word as `\"`.
pub fn win_arg(arg: &str) -> String {
    if !arg.is_empty() && !arg.contains([' ', '\t', '"']) {
        return arg.to_string();
    }
    let mut word = String::from('"');
    let mut slashes = 0;
    for ch in arg.chars() {
        match ch {
            '\\' => {
                slashes += 1;
                word.push('\\');
            }
            '"' => {
                word.push_str(&"\\".repeat(slashes + 1));
                word.push('"');
                slashes = 0;
            }
            _ => {
                slashes = 0;
                word.push(ch);
            }
        }
    }
    word.push_str(&"\\".repeat(slashes));
    word.push('"');
    word
}

/// A script that says why nothing was done, and ends with 2. The words are its own, never a person's.
fn refusal(words: &str) -> String {
    format!("{MARK}[Console]::Error.WriteLine('{words}')\nexit 2\n")
}

/// The line that is given to ssh for `script`: `powershell` with the script as that option takes it. It is made of what every shell reads alike, and is no
/// more than a line of `cmd` takes: a script that comes to more is not sent, and a short one that says why is sent in its place.
pub fn encoded(script: &str) -> String {
    let line = |script: &str| {
        let bytes: Vec<u8> = script.encode_utf16().flat_map(u16::to_le_bytes).collect();
        format!("powershell -NoProfile -NonInteractive -EncodedCommand {}", crate::mcp::base64(&bytes))
    };
    let whole = line(script);
    if whole.len() <= MOST_LINE { whole } else { line(&refusal(TOO_LONG)) }
}

/// The script that starts `command` with `args` on a Windows computer: the program that the command says, with the words that the command has and then
/// the `args`, given the input and the output of the script itself (what it speaks is the protocol of Cursio, which is bytes), and the script ends with
/// the program's code. Cursio's own program (`is_ours`) is the build that `current` names when there is one, and is looked for on the PATH when there is
/// none. A program that is not there ends with 127, as with `sh`, and the script says `not found` (`remote::needs_of` reads it as the Cursio that is not
/// there).
pub fn start_script(command: &str, args: &[String]) -> String {
    let (program, rest) = split(command);
    let mut words = rest.to_string();
    for arg in args {
        if !words.is_empty() {
            words.push(' ');
        }
        words.push_str(&win_arg(arg));
    }
    let (Some(program), Some(words)) = (literal(program), literal(&words)) else { return refusal(CANNOT_TYPE) };
    let installed = if is_ours(command) {
        "$r = Join-Path $env:LOCALAPPDATA 'Programs\\Cursio'\n\
         $f = Join-Path $r 'current'\n\
         if (Test-Path -LiteralPath $f) {\n\
         \x20 $v = (Get-Content -LiteralPath $f -TotalCount 1).Trim()\n\
         \x20 $e = Join-Path (Join-Path $r $v) 'cursio.exe'\n\
         \x20 if ($v -match '^[0-9A-Za-z][0-9A-Za-z._+-]{0,39}$' -and (Test-Path -LiteralPath $e)) { $c = $e }\n\
         }\n"
    } else {
        ""
    };
    format!(
        "{MARK}$ProgressPreference = 'SilentlyContinue'\n\
         $c = [Environment]::ExpandEnvironmentVariables({program})\n\
         {installed}\
         $i = New-Object Diagnostics.ProcessStartInfo\n\
         $i.FileName = $c\n\
         $i.Arguments = {words}\n\
         $i.UseShellExecute = $false\n\
         try {{ $p = [Diagnostics.Process]::Start($i) }} catch {{\n\
         \x20 if ($_.Exception.GetBaseException().NativeErrorCode -in 2, 3) {{ [Console]::Error.WriteLine('cursio: ' + $c + ': not found') }}\n\
         \x20 else {{ [Console]::Error.WriteLine('cursio: cannot run ' + $c + ': ' + $_.Exception.Message) }}\n\
         \x20 exit 127\n\
         }}\n\
         $p.WaitForExit()\n\
         exit $p.ExitCode\n"
    )
}

/// The line that starts `command` with `args` on a Windows computer.
pub fn start(command: &str, args: &[String]) -> String {
    encoded(&start_script(command, args))
}

/// The folder of the builds as the script that works in it says it: a PowerShell string with the variables of Windows written out.
fn root_of(dir: &str) -> Option<String> {
    Some(format!("[Environment]::ExpandEnvironmentVariables({})", literal(dir.trim())?))
}

/// The folder of a build, from the name of its file there (`cursio-<build>`).
fn folder_of(file: &str) -> Option<String> {
    literal(file.strip_prefix("cursio-").unwrap_or(file))
}

/// Read the build from standard output only. Diagnostics cannot confirm a build.
const SAID: &str = "function Said($e) {\n\
     \x20 try {\n\
     \x20   $i = New-Object Diagnostics.ProcessStartInfo\n\
     \x20   $i.FileName = $e; $i.Arguments = '--build'; $i.UseShellExecute = $false\n\
     \x20   $i.RedirectStandardOutput = $true\n\
     \x20   $p = [Diagnostics.Process]::Start($i)\n\
     \x20   $o = $p.StandardOutput.ReadToEnd()\n\
     \x20   $p.WaitForExit()\n\
     \x20   if ($p.ExitCode -ne 0) { return $null }\n\
     \x20   $o.TrimEnd([char[]]\"`r`n\")\n\
     \x20 } catch { $_.Exception.Message }\n\
     }\n";

/// `remote_update::look_script` for a Windows computer: the platform, the pointers that name a build, and the folders that hold a program, the newest
/// first (by the time of the stamp `.kept`, or of the folder when it has none, and then by the name, the later first).
pub fn look_script(dir: &str) -> String {
    let Some(root) = root_of(dir) else { return refusal(CANNOT_TYPE) };
    format!(
        "{MARK}$ProgressPreference = 'SilentlyContinue'\n\
         $r = {root}\n\
         'platform Windows ' + $env:PROCESSOR_ARCHITECTURE.ToLower()\n\
         'target ' + [Environment]::MachineName + ':' + $r\n\
         foreach ($k in 'current', 'previous') {{\n\
         \x20 $f = Join-Path $r $k\n\
         \x20 if (Test-Path -LiteralPath $f) {{ $v = (Get-Content -LiteralPath $f -TotalCount 1).Trim(); \"$k cursio-$v\" }}\n\
         }}\n\
         if (Test-Path -LiteralPath $r) {{\n\
         \x20 Get-ChildItem -LiteralPath $r -Directory |\n\
         \x20   Where-Object {{ Test-Path -LiteralPath (Join-Path $_.FullName 'cursio.exe') }} |\n\
         \x20   Sort-Object @{{ Expression = {{ $s = Join-Path $_.FullName '.kept'; if (Test-Path -LiteralPath $s) {{ (Get-Item -LiteralPath $s).LastWriteTimeUtc }} else {{ $_.LastWriteTimeUtc }} }}; Descending = $true }}, @{{ Expression = {{ $_.Name }}; Descending = $true }} |\n\
         \x20   ForEach-Object {{ 'version cursio-' + $_.Name }}\n\
         }}\n\
         exit 0\n"
    )
}

/// `remote_update::send_script` for a Windows computer: the program that comes on the input is kept in `.stage-<build>`, counted, run with `--build`, and
/// only then renamed to the folder of the build. It ends with `SHORT` when fewer than `size` bytes came and with `NOT_THE_BUILD` when the program does
/// not say `build`, and says which on its error output; whatever else happens, what was half made is taken away. What a try that was killed (the
/// connection broke, and nothing of the script ran after that) left of another build is taken away by the next send once it is a day old, as
/// `win_install` does for the folders of its own tries: a younger one may be the try of a second window, and a link is never followed.
pub fn send_script(dir: &str, build: &str, size: u64) -> String {
    send_verified(dir, build, size, None, None)
}

fn target_guard(target: Option<&str>) -> Option<String> {
    let Some(target) = target else { return Some(String::new()) };
    let stale = crate::remote_update::STALE;
    Some(format!("  if (([Environment]::MachineName + ':' + $r) -cne {}) {{ exit {stale} }}\n", literal(target)?))
}

pub(crate) fn send_verified(dir: &str, build: &str, size: u64, expected: Option<&str>, target: Option<&str>) -> String {
    let stale = crate::remote_update::STALE;
    let Some(guard) = target_guard(target) else { return refusal(CANNOT_TYPE) };
    let (check, receipt) = if let Some(expected) = expected {
        let damaged = crate::remote_update::DAMAGED;
        let Some(sum) = literal(expected) else { return refusal(CANNOT_TYPE) };
        let check = format!(
            "  if ((Get-FileHash -LiteralPath $e -Algorithm SHA256).Hash -ne {sum}) {{\n\
                 Remove-Item -LiteralPath $stage -Recurse -Force; exit {damaged}\n\
             }}\n"
        );
        (check, format!("  [IO.File]::WriteAllText((Join-Path $stage '.sha256'), {sum})\n"))
    } else {
        (String::new(), String::new())
    };
    let (Some(root), Some(build)) = (root_of(dir), literal(build)) else { return refusal(CANNOT_TYPE) };
    format!(
        "{MARK}$ProgressPreference = 'SilentlyContinue'\n\
         $ErrorActionPreference = 'Stop'\n\
         {SAID}\
         try {{\n\
         \x20 $r = {root}\n\
         \x20 $b = {build}\n\
         {guard}\x20 $stage = Join-Path $r ('.stage-' + $b + '-' + [Guid]::NewGuid().ToString('N'))\n\
         \x20 New-Item -ItemType Directory -Force -Path $r | Out-Null\n\
         \x20 Get-ChildItem -LiteralPath $r -Directory -ErrorAction SilentlyContinue | Where-Object {{ $_.Name -like '.stage-*' -and -not ($_.Attributes -band [IO.FileAttributes]::ReparsePoint) -and $_.LastWriteTimeUtc -lt [DateTime]::UtcNow.AddDays(-1) }} | ForEach-Object {{ Remove-Item -LiteralPath $_.FullName -Recurse -Force -ErrorAction SilentlyContinue }}\n\
         \x20 New-Item -ItemType Directory -Path $stage | Out-Null\n\
         \x20 $e = Join-Path $stage 'cursio.exe'\n\
         \x20 $in = [Console]::OpenStandardInput()\n\
         \x20 $out = [IO.File]::Create($e)\n\
         \x20 try {{ $in.CopyTo($out) }} finally {{ $out.Close() }}\n\
         \x20 $got = (Get-Item -LiteralPath $e).Length\n\
         \x20 if ($got -ne {size}) {{ [Console]::Error.WriteLine(\"only $got of {size} bytes came\"); Remove-Item -LiteralPath $stage -Recurse -Force; exit {SHORT} }}\n\
         {check}\x20 $s = Said $e\n\
         \x20 if ($s -cne $b) {{ [Console]::Error.WriteLine($s); Remove-Item -LiteralPath $stage -Recurse -Force; exit {NOT_THE_BUILD} }}\n\
         {check}{receipt}\x20 [IO.File]::WriteAllText((Join-Path $stage '.kept'), [string][DateTime]::UtcNow.Ticks)\n\
         \x20 $d = Join-Path $r $b\n\
         \x20 if (Test-Path -LiteralPath $d) {{ Remove-Item -LiteralPath $stage -Recurse -Force; exit {stale} }}\n\
         \x20 [IO.Directory]::Move($stage, $d)\n\
         }} catch {{\n\
         \x20 [Console]::Error.WriteLine($_.Exception.Message)\n\
         \x20 if ($stage -and (Test-Path -LiteralPath $stage)) {{ Remove-Item -LiteralPath $stage -Recurse -Force -ErrorAction SilentlyContinue }}\n\
         \x20 exit 1\n\
         }}\n\
         exit 0\n"
    )
}

/// `remote_update::switch_script` for a Windows computer: the build is run with `--build` first; `previous` and `current` are each written whole, as a new
/// file that is renamed over the old one (a pointer is never half made); and the builds that are not wanted any more are removed, unless a pointer names
/// them or a program runs from them (Windows refuses to remove it, and it is kept for the next update).
pub fn switch_script(dir: &str, plan: &Plan) -> String {
    switching(dir, plan, None, None, None).unwrap_or_else(|| refusal(CANNOT_TYPE))
}

pub(crate) fn switch_after_look(dir: &str, plan: &Plan, there: &crate::remote_update::There, expected: Option<&str>, target: Option<&str>) -> String {
    switching(dir, plan, Some(there), expected, target).unwrap_or_else(|| refusal(CANNOT_TYPE))
}

fn switching(dir: &str, plan: &Plan, snapshot: Option<&crate::remote_update::There>, expected: Option<&str>, target: Option<&str>) -> Option<String> {
    literal(&plan.file)?;
    let (root, build) = (root_of(dir)?, literal(&plan.build)?);
    let mut script = format!(
        "{MARK}$ProgressPreference = 'SilentlyContinue'\n\
         $ErrorActionPreference = 'Stop'\n\
         {SAID}\
         try {{\n\
         \x20 $r = {root}\n\
         \x20 $b = {build}\n\
         \x20 $d = Join-Path $r $b\n\
         \x20 $e = Join-Path $d 'cursio.exe'\n\
         \x20 if (-not (Test-Path -LiteralPath $e)) {{ [Console]::Error.WriteLine($e); exit {MISSING} }}\n\
         \x20 function Point($n, $v) {{\n\
         \x20   $t = Join-Path $r ('.' + $n + '.new'); $f = Join-Path $r $n\n\
         \x20   [IO.File]::WriteAllText($t, \"$v`r`n\")\n\
         \x20   if (Test-Path -LiteralPath $f) {{ [IO.File]::Replace($t, $f, [NullString]::Value) }} else {{ [IO.File]::Move($t, $f) }}\n\
         \x20 }}\n\
         \x20 function Drop($n) {{\n\
         \x20   foreach ($k in 'current', 'previous') {{\n\
         \x20     $f = Join-Path $r $k\n\
         \x20     if ((Test-Path -LiteralPath $f) -and ((Get-Content -LiteralPath $f -TotalCount 1).Trim() -eq $n)) {{ return }}\n\
         \x20   }}\n\
         \x20   $p = Join-Path $r $n\n\
         \x20   try {{ Remove-Item -LiteralPath (Join-Path $p 'cursio.exe') -Force; Remove-Item -LiteralPath $p -Recurse -Force }} catch {{}}\n\
         \x20 }}\n"
    );
    if snapshot.is_some() {
        script.push_str(&target_guard(target)?);
        let sum = literal(expected.unwrap_or_default())?;
        let damaged = crate::remote_update::DAMAGED;
        script.push_str(&format!(
            "$h={sum}\n\
             $m=Join-Path $d '.sha256'\n\
             if(Test-Path -LiteralPath $m){{\n\
                 $v=[IO.File]::ReadAllText($m)\n\
                 if($v.Length -ne 64 -or ($h -and $v -ne $h)){{exit {damaged}}}\n\
                 $h=$v\n\
             }}\n\
             function Verify {{\n\
                 if((Get-Item -LiteralPath $e).LinkType -or ($h -and (Get-FileHash -LiteralPath $e).Hash -ne $h)){{exit {damaged}}}\n\
             }}\n"
        ));
    }
    // Require one pointer line, the one start_script reads. The build probe can
    // outlive another switch, including on an already-current retry.
    script.push_str("  function Pointer($n) {\n\
                     \x20   $f = Join-Path $r $n\n\
                     \x20   if (Test-Path -LiteralPath $f) { $v = @(Get-Content -LiteralPath $f); if ($v.Count -ne 1) { exit 1 }; return $v[0].Trim() }\n\
                     \x20   return ''\n\
                     \x20 }\n\
                     \x20 function Active { if ((Pointer 'current') -cne $b) { exit 1 } }\n");
    if let Some(there) = snapshot {
        let stale = crate::remote_update::STALE;
        if let Some(platform) = &there.platform {
            let arch = literal(&platform.arch)?;
            script.push_str(&format!("  if (($env:PROCESSOR_ARCHITECTURE -replace '^AMD64$', 'x86_64' -replace '^ARM64$', 'aarch64') -ne {arch}) {{ exit {stale} }}\n"));
        }
        let current = folder_of(there.current.as_deref().unwrap_or(""))?;
        let previous = folder_of(there.previous.as_deref().unwrap_or(""))?;
        script.push_str(&format!(
            "  function Check {{ if ((Pointer 'current') -cne {current} -or (Pointer 'previous') -cne {previous}) {{ exit {stale} }} }}\n  Check\n"
        ));
    }
    if snapshot.is_some() {
        script.push_str("  Verify\n");
    }
    script.push_str(&format!(
        "  $s = Said $e\n\
         \x20 if ($s -cne $b) {{ [Console]::Error.WriteLine($s); exit {NOT_THE_BUILD} }}\n"
    ));
    if snapshot.is_some() {
        script.push_str("  Check\n  Verify\n");
    }
    let mut verify = String::from("  Active\n\
                                   \x20 $actual = Said $e\n\
                                   \x20 if ($actual -cne $b) { exit 1 }\n\
                                   \x20 Active\n");
    if snapshot.is_some() {
        verify.push_str("  Verify\n");
    }
    verify.push_str("  [Console]::WriteLine($actual)\n");
    if plan.nothing {
        script.push_str(&verify);
        script.push_str("} catch { [Console]::Error.WriteLine($_.Exception.Message); exit 1 }\nexit 0\n");
        return Some(compact(&script));
    }
    if plan.renew {
        script.push_str("  [IO.File]::WriteAllText((Join-Path $d '.kept'), [string][DateTime]::UtcNow.Ticks)\n");
    }
    if let Some(previous) = &plan.previous {
        script.push_str(&format!("  Point 'previous' {}\n", folder_of(previous)?));
    }
    script.push_str("  Point 'current' $b\n");
    script.push_str(&verify);
    for old in &plan.prune {
        script.push_str(&format!("  Drop {}\n", folder_of(old)?));
    }
    script.push_str("} catch { [Console]::Error.WriteLine($_.Exception.Message); exit 1 }\nexit 0\n");
    Some(compact(&script))
}

fn compact(script: &str) -> String {
    // Keep the guarded script within cmd's limit. No quoted value can contain a newline.
    script.lines().map(str::trim_start).collect::<Vec<_>>().join("\n")
}

#[cfg(test)]
pub(crate) mod tests;
#[cfg(all(test, windows))]
mod run_tests;
