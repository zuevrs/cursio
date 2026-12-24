# Making the setup program and trying it on a computer that may be changed

`cursio.iss` has never been compiled, and nothing that it would make has ever been run. This page is the work that makes the setup program for real and shows, on a computer that may be changed, that it installs, starts, updates a build that is there and removes itself without taking anything that is not its own. None of it has been done: every box in the table at the end is empty, and the setup program is not called tested until they are filled in. [SETUP.md](SETUP.md) lists what the setup writes, and that list is what the steps below look at.

The zip stays as it is. `package.ps1` makes it, it needs no compiler and no setup program, and nothing here changes it. A computer with no `ISCC.exe` still has the zip.

## What was tried without a compiler

On the Windows PC that builds the zip there is no `ISCC.exe`, and none was installed or fetched. What ran there instead is named by what it is:

- `make_setup.ps1` ran against a stand-in for the compiler (a small program that the tests make): in a folder with a space and Cyrillic letters in its name, it read the stage, the zip and the build, started the stand-in with the arguments that the real compiler gets, refused the stand-in's file because it is not an Inno Setup program, and kept it only as `.SIMULATED` when asked. That is **simulated**. It shows what the script does with what it is given, and says nothing of Inno Setup.
- The text of `cursio.iss` was read against `src/win_install.rs`, `package.ps1` and the removal that the window offers, by tests that read files (`src/win_image_tests/installer.rs`, `src/win_image_tests/setup_build_tests.rs`). A model of its `[Files]` section, with the files put where the script puts them, was read by the code of the window as an install: the code found the build, the pointer and the launcher, an update from the window went on from it, and the removal named the uninstaller. It is a model: the real script was not run.
- The launchers were run over that model folder, in a folder with a space and Cyrillic letters in its name, with a stand-in for `cursio.exe`: `cursio.cmd` of the repository and `cursio-launch.exe` built from `release/windows/cursio_launch.rs` (by the compiler of Rust on its own, not by the build that makes the zip). Both started the build that `current` names, gave it their words, and followed the pointer after the update code of the window moved it; `cursio.cmd` said that a build was not there, and ended with 9009, when `current` named one that is not. The stand-in is not Cursio, and the `cursio-launch.exe` of a release was not started.
- The rows and the `[Code]` of `cursio.iss` were run over a PC that is a map in memory (`src/win_image_tests/setup_model.rs`, `pascal_script.rs`, `setup_model_tests.rs`): a first setup with nobody signed in, the same setup run again, a later version over an earlier one, a setup cut off after each of its steps, a first start and then the uninstaller, a folder that is somebody's own, and a program that holds a file. The way back, the remove button and the record of starts that judge the result are the code of the window. It is a model: Inno Setup was not run. What the model takes from it (the order of the files, `BeforeInstall` right before its file, when the uninstaller is written, no roll-back of a setup that is killed, what a file that a program holds does to a setup and to an uninstaller) is listed at the head of `setup_model.rs`, and P5 and P7 below write down what is so.
- The uninstaller's guard was mended on paper: a setup that was told another folder with `/DIR` leaves that folder's own files alone (SETUP.md, row 12). That is a change of the script that has not been compiled.
- The care of the setup and of the uninstaller for the entry of the Start menu (SETUP.md, row 18) was run in the same model (`src/win_image_tests/setup_model_entry_tests.rs`), over an entry of another install, one that leads to the launcher with arguments added, one that leads nowhere, a file that is no shortcut, one that a program holds and the setup's own, over names beside the entry that an earlier script gave it, and over a file with the name of an old note; over a first install, an update, a second install in a folder that `/DIR` named, an install that an earlier script made and this script updated, one that a setup of an earlier script was run over and a setup of this script after it, and a setup that is cut off at every step. In the model a shortcut is four lines of text (a fifth holds its arguments) and `WScript.Shell` reads the first and the fifth; a row of `[Icons]` with `uninsneveruninstall` is not in the log; the `Check` of that row runs where the model says; the log of a setup is added to the one that is there; and `InitializeUninstall` runs first and ends the uninstaller where it says no. That is what the model takes, and P9 below is where it is so or not. It is a change of the script that has not been compiled.
- The care of the setup and of the uninstaller for what is not Cursio's was run in the same model (`src/win_image_tests/setup_model_foreign_tests.rs`, `setup_model_path_tests.rs`; SETUP.md, rows 7 to 12 and 16 to 17): a verb of the folder menu and a handler of `cursio://` that another program registered, a key with the same name that holds more than the rows write, a `Path` with empty pieces in it, and a folder of the install that holds a person's own files and folders, beside builds that the window put there. It is a model: it takes the `Check` of a `[Registry]` row, `RegDeleteKeyIfEmpty`, `RegDeleteValue` of the default value, `FindFirst` with `FindNext` and `DirExists` from the manual of Inno Setup, and the script is a change that has not been compiled. Section 3a is where it is so or not: `verify_lifecycle.ps1` tells the same story to a real setup program, and was not run.

Not tried, and what this page is for: a compile with a real `ISCC.exe`, the wizard, the silent setup, a first start of the installed program, a setup over an earlier build, the uninstaller, a standard account, and a profile with a space and Cyrillic letters in its name.

## 1. What the work needs

- A computer that may be changed: a virtual machine with a snapshot to go back to, or a PC that is wiped after. The setup puts the PATH, the Start menu, the menu of Explorer and the address `cursio://` into the profile of whoever runs it, so a PC whose owner has not said yes to that is not one. Windows 10 version 1809 or newer, or Windows 11, 64-bit.
- Two standard accounts (not administrators): one with a plain name, and one whose name has a space and Cyrillic letters. From an administrator's PowerShell, the second one without typing the letters:

```powershell
$name = -join ([char[]](0x418, 0x432, 0x430, 0x43D)) + ' ' + (-join ([char[]](0x41F, 0x435, 0x442, 0x440, 0x43E, 0x432)))
net user $name /add
```

  Sign in once as each, so that Windows makes the profile, and write down `$env:USERPROFILE` (it has to hold the space and the letters). One folder for the notes and the files that are carried over, made once by the administrator so that both accounts can write in it: `New-Item -ItemType Directory C:\SetupTest; icacls C:\SetupTest /grant 'Users:(OI)(CI)M'`.
- Inno Setup 6.3 or newer, only on the computer that makes the setup program. Take it from where the owner of the build says, check its hash and signature, and do not run its own setup on a computer that is not to be changed: it writes the registry. [README.md](README.md) says how a release was looked at and that its compiler can be unpacked without running it (`innoextract`, on a Mac or a Linux machine). `make_setup.ps1` prints the compiler's file version and signature, so what was used is in the record.
- Git for Windows: on the first passes, and a pass without it.
- The scripts of this folder, run with the PowerShell that Windows has: `package.ps1`, `make_setup.ps1` (makes the setup program), `check_install.ps1` (writes down what changed; it only reads, and it writes the one file it is given) and `verify_lifecycle.ps1` (runs the whole life of the setup program on the machine that may be changed and checks what is not Cursio's; section 3a).

## 2. Make the setup program

On the computer that has the compiler, in the tree of the commit that is to be tried:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File release\windows\package.ps1 -OutDir C:\cp\out
powershell -NoProfile -ExecutionPolicy Bypass -File release\windows\make_setup.ps1 -OutDir C:\cp\out -CheckOnly
powershell -NoProfile -ExecutionPolicy Bypass -File release\windows\make_setup.ps1 -OutDir C:\cp\out
```

Skip the first line when the stage and the zip of this commit are there. A tree with changes that were not committed needs `-AllowDirty` on the first and the third, and then the setup program is for a look, never a release.

- The second line compiles nothing: it reads the stage against `cursio.iss`, the zip, the build and the compiler, and ends with 0 when all is ready, with 3 when there is no compiler (nothing is then made, and the zip is as good as before), and with 1 for anything else, with the words that say what to mend.
- The third line has to end with `setup: GENUINE: ... cursio-VERSION-windows-x64-setup.exe`, then `UNSIGNED` and `NOT RUN`. `SIMULATED` is not a setup program. Beside the zip it leaves `cursio-VERSION-windows-x64-setup.exe`, its `.sha256`, its `.txt` record (the compiler, the build, the hash of every file it carries, and what was not done) and its `.log`.
- A compile error is a finding: write the compiler's line down and stop. The script has not been compiled before. Never use `-AllowSimulated` here: it is for the tests of the script, and keeps a stand-in's file as `.SIMULATED`.
- Do it once more with the stage copied to a folder with a space and Cyrillic letters in its name (`-Stage`), to see the compiler take the path as one word.

Copy to `C:\SetupTest` on the computer that may be changed: the setup program and its `.sha256`, the zip of the same version (for another Cursio to keep), `check_install.ps1`, and for section 3a `verify_lifecycle.ps1` and a second setup program of a later version. Check `Get-FileHash -Algorithm SHA256` of the setup program against the `.sha256`. A file copied without a browser has no mark that makes SmartScreen ask. When one asks: **More info**, **Run anyway**.

## 3. Before each pass: what must not change

Do this as the account that runs the pass. The files are made up for the test:

```powershell
$work = 'C:\SetupTest'                       # notes go here, never into a folder that is kept
$project = "$env:USERPROFILE\Projects\demo"  # a person's project
$named = "$env:USERPROFILE\Work\Cursio"      # a folder that is called Cursio and is somebody's own
$zipcopy = "$env:USERPROFILE\Cursio-zip"     # another Cursio, unpacked from the zip
New-Item -ItemType Directory -Force $work, $project, $named, "$env:APPDATA\cursio", "$env:LOCALAPPDATA\cursio" | Out-Null
Set-Content "$project\notes.txt" 'my work'
Set-Content "$named\project.txt" 'my work'
Set-Content "$env:APPDATA\cursio\a.txt" 'a setting'
Set-Content "$env:LOCALAPPDATA\cursio\b.txt" 'a setting'
Expand-Archive -LiteralPath C:\SetupTest\cursio-VERSION-windows-x64.zip -DestinationPath $zipcopy
reg add HKCU\Environment /v Path /t REG_EXPAND_SZ /d "%USERPROFILE%\bin;C:\Tools" /f   # a Path with a name that has a variable in it
$keep = ($project, $named, $zipcopy, "$env:APPDATA\cursio", "$env:LOCALAPPDATA\cursio") -join ','
$app = "$env:LOCALAPPDATA\Programs\Cursio"
$check = 'C:\SetupTest\check_install.ps1'
```

Then, and again after every step that is named below as a snapshot:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File $check -Snapshot "$work\1-before.txt" -Keep $keep -Install $app -Registry
powershell -NoProfile -ExecutionPolicy Bypass -File $check -Compare "$work\1-before.txt,$work\2-installed.txt"
```

A compare ends with 0 for no difference, 1 when only `install`, `reg` or `menu` lines differ (what an install or an uninstall is expected to do), and 2 when a `keep` line differs: a project, a setting, a copy from the zip or a folder that is called Cursio was changed, taken away or added to. A 2 is a failure of the setup program, whatever else the pass says.

## 3a. One run of the whole life, with the things of other programs planted

`verify_lifecycle.ps1` tells the story of P1, P2, P5 and P10 by script, for a repeat run: the setup program, silent, with the task of the PATH off; the same setup program again, with it on; a later setup program over it; the window started from the entry of the Start menu and `cursio --version` run in a terminal after each; the silent uninstaller. Before the first setup it plants things that are not Cursio's, under names that the setup writes or looks at, and after every step it says whether each is as it was:

- in `Programs\Cursio`: `my-notes.txt` and `My Backup\keep.txt` (a person's own), a folder `0.0.1-extra` that holds a `cursio.exe` and the folder `.stage-0.0.2` (what the window leaves when it updates, which the uninstaller takes, each after a look);
- `HKCU\Software\Classes\Directory\Background\shell\Cursio\command` with the command of another program (the setup has a verb of that name for the background of a folder: it must leave this one as it is, and so must the uninstaller), and the key `HKCU\Software\CursioLifecycle`, which is nobody's of Cursio's;
- two values under `Run`: `CursioLifecycleOther`, and `Cursio` that leads to another folder (the login item of another install);
- `HKCU\Environment`, `Path`, as the plain string `%USERPROFILE%\bin;;C:\Tools;` (empty pieces, nothing expanded): the setup with the task off leaves it, the one with the task on puts the folder after the last semicolon and expands nothing, and the uninstaller gives back that very text.

The terminal check requires a successful exit and the exact version. Opening the shortcut must start a new `cursio.exe` from that version's folder with a main window within 40 seconds. A launcher, a background server or a window left open from an earlier step cannot pass this check.

It takes away only what it planted, by those names, and writes `Path` back as it was. It writes no machine-wide key, fetches nothing and starts only the setup programs, the uninstaller, `cmd.exe` for the version, the window from its entry and `cursio.cmd --kill-server`. It refuses, with 2 and with nothing changed, unless it is told `-ThisPcIsDisposable`, as an administrator, and where Cursio or a name that it plants is already there.

What it needs:

- the machine of section 1: a virtual machine with a snapshot to go back to, Windows 10 version 1809 or newer or Windows 11, 64-bit, signed in as a standard account, with no Cursio on it and none of the planted names (a second run on the same machine without going back to the snapshot is refused);
- two setup programs of two versions, made by `make_setup.ps1` (section 2) and named as it names them, `cursio-VERSION-windows-x64-setup.exe`; the later is `-Newer`; the versions are read from the names; the script and both files are copied to `C:\SetupTest`;
- a display for the steps that start the window: a virtual machine with no display adapter may not start it, and then `-SkipWindow` leaves those steps out, as `SKIP`; Git is not needed;
- the window may do on its own what it does at a first start, which is the window's own and the script neither starts nor stops it by any other way than closing it and `cursio.cmd --kill-server`.

```powershell
$verify = 'C:\SetupTest\verify_lifecycle.ps1'
powershell -NoProfile -ExecutionPolicy Bypass -File $verify -Setup C:\SetupTest\cursio-0.1.0-alpha.1-windows-x64-setup.exe -Newer C:\SetupTest\cursio-0.1.0-alpha.2-windows-x64-setup.exe -Work C:\SetupTest\lifecycle -ThisPcIsDisposable
```

It prints `PASS:`, `FAIL:` and `SKIP:` lines and keeps them, the logs of the setup programs and the log of the uninstaller (`/LOG`) in `-Work`. It ends with `RESULT: PASS` and 0, `RESULT: FAIL` and 1, `RESULT: INCOMPLETE` and 3 (a step was left out: no `-Newer`, or `-SkipWindow`), or `REFUSED:` and 2. A `FAIL` that names one of the planted things is a loss of what is not Cursio's, a failure of the setup program whatever else the run says. `-NoCleanup` leaves what it planted for a look; go back to the snapshot after. The script has never been run, and only a test on a Windows computer reads it with the parser of PowerShell: the first run may find a mistake in the script before it finds one in the setup program, and that is written down as that. It does not take the place of P1 to P10: no wizard, no standard account with Cyrillic letters, no Git, and no cut-off setup.

## 4. The passes

Write down for each one: the exit code of Setup (0 is done), whether a box asked for an administrator (none may), the boxes that did show, and the compare lines.

**P1, wizard, plain account, Git there.**
1. Snapshot `1-before`. Run the setup program. There is no page for a folder, the task "Put Cursio on my PATH" is ticked, no administrator is asked for. Untick "Start Cursio" at the end.
2. Snapshot `2-installed` and compare `1-before` with it. Expect no `keep` line, the rows of SETUP.md (files under `Programs\Cursio`, the Uninstall key, the folder menu and `cursio` keys, the start-menu entry, `Path` with the folder added once) and no `HKLM` line.
3. In a new terminal: `cursio --version` answers (the PATH), and `Get-Content "$env:LOCALAPPDATA\Programs\Cursio\current"` is the version, one line.
4. Start menu, Cursio: the window opens with no console window before it, and its taskbar button is the Cursio one. This is the first start: look at the first-run sheet, then close the window. Right-click a folder in Explorer, **Open in Cursio**: the window opens at that folder. `cursio://` in a browser's address bar opens it.
5. Settings, Apps: one Cursio, with this version. Remove it there. Snapshot `3-removed` and compare `1-before` with it: no `keep` line, `Programs\Cursio` gone, the keys gone, `Path` as it was written (a `Path` that was a plain string comes back as an expandable one: write it down if so), no entry in the Start menu.
6. Install again, start Cursio, and remove it from the window: Settings, About, under More, **Remove Cursio**. The window quits and starts `unins000.exe`, which asks once more. The same compare as in step 5.

**P2, silent.** Setup with the switches below and then the uninstaller, `Programs\Cursio\unins000.exe`, with `/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /LOG="C:\SetupTest\unins.log"`. No box, no window, and `Path` the same after the setup as before it. Snapshots and compares as in P1. The quotes inside a word are what a profile with a space in its name needs, so the words are given as a list:

```powershell
$setup = 'C:\SetupTest\cursio-VERSION-windows-x64-setup.exe'
$run = Start-Process -Wait -PassThru -FilePath $setup -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', '/TASKS="!path"', '/LOG="C:\SetupTest\setup.log"'
$run.ExitCode
```

**P3, the account with a space and Cyrillic letters.** All of P1, and in step 4 also a folder with Cyrillic letters in its name under Documents, opened with **Open in Cursio**. The program, the launcher and the uninstaller all have that profile in their path.

**P4, Git.** On a computer where `git.exe` is not on the PATH and Git for Windows is not installed, a wizard setup ends with the box that says where to get it, and a silent one with none. With Git on the PATH there is no box either way.

**P5, an update over an earlier build.** Needs two setup programs of two versions: the earlier release's, or a build of the same tree with the version in `Cargo.toml` lowered (in a copy of the tree, with `-AllowDirty`). Install the earlier one, start Cursio from the Start menu, leave the window open, then run the later setup program over it.
1. No box asks to close a program. `Programs\Cursio` has the folder of each version, `current` names the later one and `previous` the earlier one on its first line (each with a line end of Windows; over an install that already had an earlier build, `previous` keeps that build on a second line, which only a cut between the two files makes the window read), and `cursio --version` in a new terminal says the later.
2. Snapshots before and after: no `keep` line. Close the window, start Cursio again from the Start menu: it is the later build.
3. Run the later setup program again, over itself, with the window open. The comment of `cursio.iss` says that no file of a program that runs is written over, because each build has a folder of its own; the same version twice is the one case where that is not so. Write down what Windows and Setup say.
4. Make three things in `Programs\Cursio`: the folder `0.0.1-extra` with a file `cursio.exe` in it (a build that the window put there), the folder `.stage-0.0.2` with `cursio.exe` in it (a try of the window that stopped), and the folder `My Backup` with a file in it (the person's own). Then uninstall: the first two go, one after a look at each, with the pointer `previous` (SETUP.md, row 12); `My Backup`, its file and the folder `Programs\Cursio` that holds them stay, and no `keep` line appears. A folder called `0.0.1-extra` that holds no `cursio.exe` is not a build and stays too: write down whether it did. Section 3a does the same in one run.
5. Cut the later setup off. On a snapshot, end the setup program in the task manager while it copies: once before the files are all there, and once after `current` is written. Each time `current` names a build that starts, and `previous` names the earlier one (the model says so after every step of the setup; where the cut falls between the write of `previous` and the write of `current`, which the model tells apart from the files and a real kill hits rarely, `previous` names the build that is current and its second line the build before, which is the one that the window offers). Run the later setup again: the result is the one of step 1. Write down whether `unins000.exe` is there after the second cut, and whether the program that was being written is whole.

**P6, a folder that is called Cursio and is somebody's own.** With `$named` made as above, run the setup as in P2 with `"/DIR=`"$named`""` added to the list, and then its uninstaller. The folder is one of the kept ones, so the compare after the setup shows the files of the setup as added `keep` lines (the 2 is right there), and the compare after the uninstaller has to show none: `project.txt` is there, unchanged, the files that Setup put there are gone, and the folder and its own files stay. `Programs\Cursio` is never made by this pass. Run the setup without `/DIR` after it: it goes to `Programs\Cursio`, as `UsePreviousAppDir=no` says.

**P7, the uninstaller with the window open.** Install, start Cursio, leave the window open and uninstall. Write down what Setup says and what is left. Nothing of a person's may differ (`keep`), and what is left of the program is written down, not argued with.

**P8, the machine.** After P1: `Get-ChildItem 'C:\Program Files','C:\Program Files (x86)','C:\ProgramData' -Filter Cursio*` finds nothing and the `HKLM` lines of the snapshots do not differ. `whoami /groups` of the account has no administrators group enabled.

**P9, an entry of the Start menu that is not the setup's.** The setup and the uninstaller (SETUP.md, row 18) leave a `Cursio.lnk` that does not lead to `{app}\cursio-launch.exe`, or that has arguments, and rename, move, look at or trust nothing beside it. This pass owes what the model takes from the manual of Inno Setup: that `uninsneveruninstall` keeps the entry out of the log of the uninstaller, that the `Check` of an icon runs as the model says, that the log of a setup is added to the one that is there, that `{app}`, `Log` and the box are there in `InitializeUninstall` and an uninstaller that is answered no there ends with nothing changed, and that `WScript.Shell` gives the path and the arguments as they were written. Start from a snapshot, and write another program's shortcut under the name of the entry where a step says so:

```powershell
$entry = "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\Cursio.lnk"
Remove-Item $entry
$link = (New-Object -ComObject WScript.Shell).CreateShortcut($entry)
$link.TargetPath = 'C:\SetupTest\other\cursio-launch.exe'
$link.Save()
```

1. A first setup of this script (as in P2) over the other program's shortcut: the shortcut is still there and still leads to `C:\SetupTest\other\cursio-launch.exe` (`(New-Object -ComObject WScript.Shell).CreateShortcut($entry).TargetPath`), the log of the setup (`/LOG`) says that the entry is not shown to belong to this install, and all the other files of the setup are there. Then remove Cursio in Settings, Apps: the uninstaller ends at its start with a box that names `Cursio.lnk` and says that nothing was changed, and no file, key or shortcut differs. Move the shortcut away and remove Cursio again: it goes to its end, and nothing of the person's is taken. Put the shortcut back after it. Write down whether the box is shown, and whether Inno Setup adds a box of its own.
2. The same with a file that is no shortcut (`Set-Content $entry 'not a shortcut'` in place of the lines above), with a shortcut that is saved with no `TargetPath`, with a shortcut to `$app\cursio-launch.exe` that has arguments (`$link.TargetPath = "$app\cursio-launch.exe"; $link.Arguments = '--new-window'`), and with the shortcut held open by another program (`$held = [IO.File]::Open($entry, 'Open', 'Read', 'None')` in a PowerShell that stays open). The setup over each goes to its end and leaves it as it was, and the uninstaller stops as in step 1.
3. A first setup where no entry stands, then the uninstaller: the entry goes, as in P1 step 5, by the code of the uninstaller and not by a record of the log (the log of the uninstaller, from `unins000.exe /LOG=...` run from a command line, shows which). If `Cursio.lnk` stays, the uninstaller could not read where it leads, or read a path that is not the one of `$app\cursio-launch.exe` (a short name, a link in the path): write down what `TargetPath` and `Arguments` say. The same after the setup is run again over itself (an update, as in P5): the entry is written again and goes the same way.
4. A downgrade: the setup program of this script, the setup program of the earlier script over it, and the one of this script again (as in P5, with the versions in that order). Write another program's shortcut under the name and remove Cursio: the uninstaller stops as in step 1, though the log of the folder now holds a record that takes `Cursio.lnk` by its name (the earlier setup program added it). Write down which `unins000.exe` is there after each setup, and whether the log that the uninstaller reads is the one that was added to.
5. An install that an earlier script made and this script updated (the setup programs of the earlier script and of this one, as in P5) stops as in step 1. An install that the earlier script made and no update reached, and an install of this script with a setup program of the earlier script run over it last, have the uninstaller of the earlier script, which takes `Cursio.lnk` by its name whatever stands there: that is the earlier script, and it is written down as that.
6. A file called `entry-not-in-log.txt` in `$app`, with any words in it, made by hand before the setup, the update and the uninstaller: it changes nothing in steps 1 to 5, and none of them writes, changes or deletes it (in a folder that `/DIR` named it is the one file that stays).
7. Names beside the entry written by hand (`Cursio.lnk.kept` to `Cursio.lnk.kept9`, each a real shortcut or a file that is no shortcut), with the entry as the setup wrote it, with another program's shortcut under the name, and with none: after the setup and after the uninstaller each of them is as it was, none was given back as the entry, none was deleted and none was made.
8. A setup or an uninstaller that is ended in the task manager at any moment leaves the entry as it was or, if it is the setup's own, written or deleted: never under another name. Write down whether it did.

**P10, settings of other programs that the setup and the uninstaller must leave alone.** On the machine that may be changed only, from a snapshot, as the account of the pass. Plant the three values, then run the silent setup of P2 with the task of the PATH off (`/TASKS="!path"`), then its uninstaller, and snapshot and compare as in P1:

```powershell
$run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
New-ItemProperty -Path $run -Name OtherTool -Value '"C:\Other\tool.exe" --background' -PropertyType String -Force | Out-Null
New-ItemProperty -Path $run -Name Cursio -Value '"C:\Other\Cursio\cursio-launch.exe"' -PropertyType String -Force | Out-Null   # the login item of another install
New-ItemProperty -Path 'HKCU:\Environment' -Name Path -Value '%USERPROFILE%\bin;;C:\Tools;' -PropertyType String -Force | Out-Null   # a plain string with empty pieces
```

1. After the setup: `Path` is the planted text and still a plain string (`(Get-Item HKCU:\Environment).GetValueKind('Path')` says `String`), and both `Run` values are as planted.
2. After the uninstaller: the same, and the compare of `1-before` with `3-removed` ends with 0 and lists no line. The uninstaller used to write the `Path` again, as an expandable string without its empty pieces, though the setup had put nothing in it (`RemoveFromUserPath` now writes only a value that holds the folder); a line `reg|HKCU\Environment|value|Path` in that compare is that fault back.
3. With the task left on (the default) the `Path` after the uninstaller is the planted one without its empty pieces and as an expandable string: that change is the documented one, and is written down as such.

## 5. After

Go back to the snapshot of the machine, or delete the accounts and their profiles. Keep `$work`: the snapshots, the compares, the two logs and the record of the setup program are the evidence.

## 6. What to say afterwards

| Pass | Done on (machine, Windows build, Inno Setup version) | Setup exit | Compare exit | Result |
| --- | --- | --- | --- | --- |
| Compile (section 2) | | | | |
| P1 | | | | |
| P2 | | | | |
| P3 | | | | |
| P4 | | | | |
| P5 | | | | |
| P6 | | | | |
| P7 | | | | |
| P8 | | | | |
| P9 | | | | |
| P10 | | | | |
| L1 to L4 (section 3a) | | | | |

A pass that was not done is "not tried", written as that. A setup program that was only compiled is a compiled file, a setup program that ran once is not an update, and one that ran with the window shut says nothing of what it does with the window open.

No pass here covers the update that the window makes itself, from a release that it downloads (`src/win_install.rs` puts the new build in a folder beside the others and moves `current`): it needs a release to download. What the tests run of it is the code of `src/win_install.rs` against a model of the folder that Setup would leave (`src/win_image_tests/setup_build_tests.rs`), which is not an install. It is a pass of its own once a release can be had. Nor does a pass sign the setup program: it is unsigned, and SmartScreen asks about it.
