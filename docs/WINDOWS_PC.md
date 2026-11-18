# The small Windows PC

> For us, the people who set up the Windows PC that builds the zip. To use Cursio on Windows, start at [What does not work yet](WINDOWS.md#what-does-not-work-yet), which has the steps.

One real Windows 11 PC is where the Windows work is tried for real: the compile check on the Mac (`release/windows/check.sh`,
see [WINDOWS.md](WINDOWS.md)) says what does not build, and only a Windows machine can say what does not run. A person or a
script reaches it over ssh, builds there, runs the tests there, and later the CI job `windows` can run on it as a self-hosted
runner. This page is what to do once, by hand, to make the PC ready. The script that does most of it is
`release/windows/setup_pc.ps1`.

**The script was written from memory and has NOT been run.** Read it once before you run it (it is about 250 lines, every step has a
comment), and take the first run for its test: a step that fails says so and does not stop the steps after it, and a second run
changes nothing that is already done.

## What the PC needs

- Windows 11 (64-bit), signed in as the account that will own the checkouts and be used for ssh. An administrator is the plain
  choice: the script puts the key where sshd reads the keys of administrators.
- The network, for the downloads (winget, the OpenSSH capability of Windows Update, rustup).
- Disk: the Visual Studio Build Tools alone are several gigabytes, and a build folder of Cursio is several more (on the Mac one
  worktree's `target` is about 4 GB after check and test builds). Have 50 GB free so that a few build folders fit.
- It should not sleep while it is plugged in, or ssh cannot reach it. That is a setting of yours, not of the script
  (`powercfg /change standby-timeout-ac 0` in a PowerShell as administrator, or Settings > System > Power).

## Once, by hand

1. On the Mac make a key for this PC, if there is none: `ssh-keygen -t ed25519 -f ~/.ssh/cursio_pc -C cursio-pc`. It makes two files.
   Only the one that ends in `.pub` goes to the PC. The other one is the private key and stays on the Mac. The script refuses a
   file that holds a private key.
2. Put two files on the PC, by a USB stick, a shared folder or by pasting their text into Notepad and saving it: the `.pub` file
   and `release/windows/setup_pc.ps1`. Both are plain ASCII.
3. On the PC open PowerShell with Run as administrator, go to the folder of the two files, and run:

   ```powershell
   powershell -ExecutionPolicy Bypass -File .\setup_pc.ps1 -KeyFile .\cursio_pc.pub
   ```

   `-ExecutionPolicy Bypass` lasts for this one run and changes no setting of the PC. The script takes a long time at the Build
   Tools step, which downloads several gigabytes and shows no progress of its own.
4. Restart the PC if the script says a restart is wanted, and run the script again: what is done says so.
5. From the Mac: `ssh YOURNAME@THE-PC` opens Windows PowerShell. `YOURNAME` is the Windows account's name, `THE-PC` its address
   or name on your network.

## What the script does, in this order

| Step | What | Why |
| --- | --- | --- |
| Before | Looks at the Windows build, winget, and the key file | It says so in red when winget is missing or the file is a private key, and the steps after it still run, as they do after any step that fails |
| Git for Windows | `winget install Git.Git` | git, and the `bash` that a CI job on this PC uses |
| Build Tools | Visual Studio 2022 Build Tools with the C++ workload and the Windows 11 SDK | The linker, and `fxc.exe`, which the graphics crate runs at build (it looks at `GPUI_FXC_PATH`, then the PATH, then the SDK folder named in the registry) |
| Rust | `rustup`, the 1.99.1 toolchain with clippy, as the default | The version `Cargo.toml` asks for |
| Python 3 | `winget install Python.Python.3.12` | The stand-in agents of the tests are Python scripts |
| Long paths | The Windows switch, and `git config --system core.longpaths true` | A build folder is deep |
| OpenSSH Server | The Windows capability, started at every boot, port 22 open in the firewall for Private and Domain networks and not for Public ones (a rule of that name that is there already is left as it is, and the output says which networks it is open on) | The way in |
| ssh shell | `HKLM:\SOFTWARE\OpenSSH` `DefaultShell` is Windows PowerShell | `ssh` then opens PowerShell, not `cmd` |
| The key | Appends the public keys of the file to `%ProgramData%\ssh\administrators_authorized_keys` and gives that file the access list sshd demands (Administrators and SYSTEM only) | Login by key |

Every step looks first whether its work is already there. The end lists what the PC has now and any step that failed. Nothing in
the file is a secret, and it never prints an environment or a key.

## What the script does not do

- It does not sign in to any agent. Nothing on this PC needs one: the tests use stand-ins only.
- It does not turn off password login. After the key login works, set `PasswordAuthentication no` in
  `%ProgramData%\ssh\sshd_config` and run `Restart-Service sshd`. Do it in that order, or you lock yourself out.
- It does not add the build folder to Windows Defender's exclusions. Builds are faster with it, and it is your choice to make.
- It does not register a CI runner, and it does not clone the repository. Those are separate steps.
- It does not choose how the Mac reaches the PC: a fixed address in the router, or a Tailscale install on both, is yours.

## Cursio in the session of an administrator

A session that an administrator opens over ssh is elevated: every program in it has the full token of an administrator. The session server that `cursio` starts there stays after the
session is closed, and with that token it would be an administrator's program for good, and so would every program in each of its panes, the agents among them. Its door is a port of
the PC and a key file in the person's folder, which any program of the person's can read, so it would also be a way up for a program that has no such rights.

So `cursio` starts the server with a reduced copy of the token: the same person, with the rights of a terminal that was not run as an administrator (no privilege but the one that every
program has, the administrators group only to deny, the ordinary level of integrity). The copy is looked at before it is used: one that is still elevated, or has a privilege besides
that one, or has the administrators group enabled, counts as one that could not be made. Where the copy cannot be made the server is not started, and the error says to start Cursio
from a terminal that is not run as an administrator; it is never started with the token as it is instead. A server that finds its own token elevated (`cursio --daemon` typed in an
elevated terminal, or one that an older Cursio started) ends at once and says why. Someone who is not an administrator sees no change.

This was written on a PC where the account is not an administrator, so what has run there is the reduction of an ordinary token and the start with it. The case that it is for, an
elevated token made into one that is not, is owed a run on the PC with an administrator account: in an ssh session of that account, in a checkout, run
`cargo test --locked --release --no-default-features os_token -- --nocapture` and
`cargo test --locked --release --no-default-features server::windows_tests::a_server_that_is_started_with_a_reduced_token -- --nocapture`.
The output of the first says `parent elevated=true`, and the tests that follow it say that the copy is not.

## If something fails

- **winget is missing**: update "App Installer" in the Microsoft Store, then run the script again.
- **Build Tools asked for a restart**: restart, run the script again.
- **fxc.exe not found**: open the Visual Studio Installer, add "Windows 11 SDK", or set the machine variable `GPUI_FXC_PATH` to a
  `fxc.exe`.
- **A CI job that says `shell: bash` fails**: the PC has its own `bash.exe` in System32 (the launcher of WSL) and it comes first.
  Put `C:\Program Files\Git\bin` before System32 in the machine's PATH. The script says so at the end when it sees this.
- **ssh asks for a password or refuses the key**: run the script again (it mends the access list of the key file), then read
  `Get-WinEvent -LogName OpenSSH/Operational -MaxEvents 20` on the PC.
- **ssh times out although `sshd` runs on the PC**: the firewall lets port 22 in on Private and Domain networks only, and Windows calls
  most new networks Public until a person changes it. The line `firewall: the rule is already there ... it is open on: ...` of the script
  says which networks the rule is open on (`(Get-NetFirewallRule -Name OpenSSH-Server-In-TCP).Profile` says it at any time). On the PC,
  in a PowerShell as administrator, `Get-NetConnectionProfile` lists each network with its `NetworkCategory`; make the one that the Mac
  reaches the PC by a Private one with `Set-NetConnectionProfile -InterfaceAlias 'Ethernet' -NetworkCategory Private` (`Ethernet` is the
  `InterfaceAlias` of that network in the list: the same command without `-InterfaceAlias` would change every network of the PC). The script
  does not change a rule that is there, and does not change a network.
- **A German or other localized Windows**: the script gives the groups by their numbers, not their names, for that reason.

## After it

The first thing to do from the Mac is `ssh YOURNAME@THE-PC "git --version; rustc --version; py -3 --version"`. If all three answer,
the PC can build. The numbers to expect from the check on the Mac are in [WINDOWS.md](WINDOWS.md).
