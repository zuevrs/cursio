# Early access

The facts for the message to the first people who try Cursio, before the repository is public. Copy what a message needs; nothing here is marketing.

## What they get

A folder behind a link that only they have. It holds `install.sh`, `Cursio-<version>-arm64.dmg`, `Cursio-<version>-arm64.dmg.sha256` and a file `latest` with the version in one line. It is not access to the repository: nobody who gets the link can read the code or the issues. In the lines below `LINK` is that folder's address.

## Install

One line, as it will be. It needs the `--base` option of the installer, and `release/install.sh` has no such option yet: the job `fix_launch_install_base_option` adds it, and until that has landed the line stops with `I do not know the word --base`. Use the way by hand below meanwhile. Once the option is there, `sh install.sh --help` lists it.

```sh
curl -fsSL LINK/install.sh | sh -s -- --base LINK
```

It fetches the disk image from the folder, checks it against its `.sha256`, copies **Cursio** into Applications (or `~/Applications` when that is not writable) and removes the quarantine mark from the copy. It asks for no password and changes no file of the shell.

Or by hand, with the two files from the folder in one folder of the Mac:

```sh
shasum -a 256 -c Cursio-<version>-arm64.dmg.sha256
```

It must print `OK`. Open the disk image, drag **Cursio** onto **Applications**, then, because this version is not signed with an Apple developer account:

```sh
xattr -dr com.apple.quarantine /Applications/Cursio.app
```

`docs/INSTALL.md` has the same steps with the clicks in System Settings instead of the last line.

## Three things to try in ten minutes

1. Open two tabs and start a coding agent in each, as in any terminal. Each tab says whether its agent is working, needs you, has failed or is done, and ⌘J goes to the next pane that needs you.
2. In one agent's tab press ⌃⌘T. The same session is now a Thread: rows for what the agent reads, edits and runs, and its questions as cards with Allow and Reject. Press ⌃⌘T again to go back to the agent's own screen.
3. Press ⇧⌘\ for the Board: every tab that has an agent, in lanes (Needs you, Working, Review, Done).

## What does not work yet

- It is an alpha, `0.1.0-alpha.4`.
- It needs a Mac with Apple silicon (M1 or newer) and macOS 15 or newer. Intel Macs and older macOS are not supported.
- It is not signed with an Apple developer account, so macOS stops it the first time.
- The window has been looked at on macOS 26. On macOS 15 the checks ran without a window, so nobody has looked at the window there.
- The coding agents are not in the app: install the ones you use.
- Windows has a first build for 64-bit Windows 11, and it has been run on no other Windows: `docs/WINDOWS.md` lists what does not work yet.

## How to report

Write to the person who sent the link, and paste the output of `cursio doctor` (it only looks, and prints what is set up and what is not). Read it first and take out what you would rather not share.

## The one ask

An honest reaction: what you tried, what you thought, and that you could not make it work, if that is what happened. There is nothing to publish, post or share.

## Before the message goes

- The job `fix_launch_install_base_option` has landed: `rg -n -- '--base' release/install.sh` finds the option.
- The folder holds the four files named above, and `latest` names the version whose files are there.
- `curl -fsSL LINK/install.sh | sh -s -- --base LINK` was run once in a scratch account or `--prefix` before it was sent, with `--dry-run` first.
