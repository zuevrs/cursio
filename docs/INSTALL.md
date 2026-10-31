# Install Cursio

Cursio is a terminal for coding agents. This page is for the app you download. To build it from the source yourself, see the README.

**You need** a Mac with Apple silicon (M1 or newer) and macOS 15 or newer. Cursio is tried on macOS 15 and 26. The window itself has been looked at on macOS 26; on macOS 15 the checks ran without a window (offscreen). Intel Macs and older macOS are not supported.

**Not in the app:** the coding agents. Install the ones you use, such as Claude Code or Codex. Cursio finds them on your Mac. The browser tools for agents also need a Chromium-based browser that you already have (Chrome, Brave, Edge, Chromium or Vivaldi).

## 1. Download

Take `Cursio-<version>-arm64.dmg` and the file `Cursio-<version>-arm64.dmg.sha256` from the release page. To check that the dmg arrived whole, put the two files in one folder and run this in Terminal, in that folder:

```sh
shasum -a 256 -c Cursio-<version>-arm64.dmg.sha256
```

It must print `OK`.

## 2. Install

Double-click the dmg. Drag **Cursio** onto **Applications**. Then eject the disk image (the eject button beside "Cursio" in Finder).

## 3. Open it the first time

This version is not signed with an Apple developer account yet. Apple has not looked at it, so macOS stops it the first time. You allow it once. (The release page says when a version is signed and this step is gone.)

1. Open **Cursio** from Applications. macOS says that it could not verify that Cursio is free of malware. Click **Done**. Do not click Move to Trash.
2. Open **System Settings**, then **Privacy & Security**. Scroll down to **Security**. Cursio is named there: click **Open Anyway**. macOS asks for your password or Touch ID.
3. Open Cursio again. If macOS asks once more, click **Open**.

Open Anyway says that you trust this download, so do the check in step 1 first. Apple describes the same steps on its page "Safely open apps on your Mac".

If you work in Terminal and you trust the file, this does the same as the three steps:

```sh
xattr -dr com.apple.quarantine /Applications/Cursio.app
```

## 4. The first screen

The first time, Cursio shows **Welcome to Cursio**. It shows a mark for each coding agent it found on your Mac, and one switch: **Let Cursio watch and teach my agents**. The switch is on.

When you click **Continue**, Cursio changes only the agents' own settings folders (for Claude Code that is `~/.claude`, for Codex `~/.codex`). It puts in hooks, which tell Cursio when an agent works, waits or asks you, and a short skill, which tells the agent how to use Cursio. **What exactly?** lists each file. Switch it off to leave your agents alone.

You can set up an agent later, or take Cursio out of it again, in Settings, on the Agents page: open the agent's row and use **Take Cursio out of it**. The palette (⇧⌘P) has **Set up agents** to show the first screen again.

## 5. What it asks for, and when

macOS asks you, the first time Cursio needs each of these, and Cursio cannot give itself any of them. You can change each answer later in System Settings, Privacy & Security.

| What | When macOS asks | Why |
|---|---|---|
| Microphone and Speech Recognition | The first time you use dictation: hold Control-Option-V (dictation is on by default). | To turn what you say into text, which is typed into the terminal you are in. It listens while you hold the key. A short tap listens until you stop talking. |
| Notifications | The first time Cursio shows one. It shows them only while its window is behind others. | An agent is done or waiting for you, a command that ran for 10 seconds or more has ended, or a program rang the bell. |
| Screen Recording | The first time a picture is taken of another app's window, or of a frame that you draw with **Point at the screen** (Control-Option-P). | A picture of one window or one frame, never of the whole screen. |
| Accessibility | Only when an agent uses `cursio screen` to click or type. | The mouse and the keyboard, for real. What is done is written to `screen.log` in `~/Library/Application Support/Cursio`, without the words that were typed. |
| Files and Folders (Desktop, Documents, Downloads) | When a program that you run in a pane first reads them. | macOS names Cursio because the program runs inside it. |
| Local Network | Maybe, when a program that you run in a pane, or Cursio itself, first uses your own network. | A program in a pane (ssh to a computer at home, a dev server), and Cursio itself when it connects to a Computer of yours (ssh) or wakes one (wake-on-LAN). |

## 6. What leaves your Mac

Cursio has no server and no account. It sends no analytics and no crash reports.

By itself, Cursio asks the network for two things. The first is which versions are the newest: of Cursio, and of each coding agent that is installed on your Mac. Once a day, when Cursio starts, it asks `github.com` for the address of the latest release of Cursio: one request, made by `curl`, that says `Cursio` as the program's name and carries no version number of yours and no account (GitHub sees your network address, as it does for any request). Cursio reads the version number out of the answer and nothing else. It then does the same for each agent that is installed, one agent at a time: it runs the agent's own `--version` to read which version you have (it starts the agent for nothing else), and makes one request of the same kind to the one place where that agent says its newest version, which is npm (`registry.npmjs.org`) for Gemini CLI, OpenCode, omp and pi, GitHub for Codex, and Anthropic's download page (`downloads.claude.ai`) for Claude Code. An agent that is not installed is not asked about, and neither are the ones whose place Cursio does not know (Cursor Agent, Grok, dsh). If a newer version of Cursio or of an agent is out, Cursio shows a mark in the top bar. This look never downloads or installs anything. It does not ask while an agent is at work in the window, and it does not ask at any time but its start. To turn this look off, switch off **Look for updates** in Settings, on the About page, or put `check_updates = false` in `~/.config/cursio/config.toml`: Cursio then makes none of these asks, runs no `--version` for them and shows nothing. A build that is not a release (one made from the source) does not ask at all.

The second is for Claude Code, Codex and pi. A Thread with one of them talks to the agent through a small program from npm, its adapter (`@agentclientprotocol/claude-agent-acp@0.99.0`, `@agentclientprotocol/codex-acp@2.3.0` and `pi-acp@0.0.34`: the version of each is fixed in Cursio, the one that was tried with the real agent). Cursio puts it on your Mac once, in the folder `adapters` of `~/Library/Application Support/Cursio`, by running `npm install`, so `npm` asks the npm registry (`registry.npmjs.org`) and downloads the package: when you press **Continue** on the first screen, or at the first Thread of that agent (the Thread says `Getting Codex ready (first time only)`). Cursio never asks npm which adapter is the newest (there is no `npm view`, no setting and no check for it): a newer adapter reaches you with a release of Cursio. After a Thread of that agent has started, at most once a day, Cursio only sees that the fixed version is on your Mac, and where an older or newer one is there from before, it installs the fixed one beside it in the background and uses it from the next start. Where Node.js is not found, or an install fails, the Thread starts with `npx`, which asks the registry itself. The switch **Look for updates** and `check_updates = false` do not reach this. To turn it off, give Cursio the environment variable `CURSIO_ADAPTERS=npx`: nothing is installed or looked for then, and the Thread starts with `npx` every time.

It does start programs that you already have. They use the network the way they always do:

- your coding agents: what an agent sends is between you and that agent;
- `gh`, the GitHub command line program, if you have it and are signed in to it: for a Folder with a GitHub remote, while a Thread of that Folder is shown, Cursio asks `gh` about the pull request of the branch and its checks. It asks every 2 minutes, every 15 seconds while the checks run, and not while the window cannot be seen. It also asks when you make, report on or merge a pull request. That is `gh` talking to GitHub with your own sign-in;
- `git`, when you push or pull from Cursio, and when you ask for a plugin by a Git address;
- `ssh`, for a Computer;
- `npm` and `node`, for the adapters of Claude Code, Codex and pi (the second thing above);
- `curl`, when you attach a web address to a message, and for the questions about the newest versions above: the same daily look asks each installed agent's own place (npm, GitHub or the agent's download page) and runs its `--version`, one at a time, and the same switch turns all of it off;
- a Chromium-based browser, when an agent uses the browser tools or you use the browser panel. What you type in the panel's address field that is not an address (a phrase, or one word that is no host) is searched for on DuckDuckGo (`duckduckgo.com`); `cursio browser open` and an agent's browser tool never search.

Dictation is recognized on your Mac when the language is installed for it (System Settings, Keyboard, Dictation) and `on_device` in `[voice]` is on, which it is unless you turned it off. If the language is not installed, or you turned it off, macOS may send the audio to Apple's servers for that use.

**Report a problem...** (open the palette with ⇧⌘P and type it) writes a file for you to read. It takes out what looks like a key, a token or a password, but read it before you send it. Cursio sends nothing: you send the file yourself.

## 7. Update

There is no updater: Cursio never downloads or installs a new version of itself. When a newer one is out it shows a mark in the top bar (section 6 says how it knows, and how to turn that off), and **Update** in the mark's list opens the download page. Then quit Cursio, download the new dmg, drag Cursio onto Applications and choose Replace. Your settings and your sessions stay where they are.

The same list tells you when a coding agent that is installed has a newer version out. **Update** on an agent's row types that agent's own update line (for example `claude update`) into a new Terminal tab and stops there: nothing runs until you press Return, and Cursio never runs an updater itself. An agent that has no update line that Cursio knows is told and has no button. Settings, Agents says the same under the row of an agent that has a newer version (`2.1.9 is out, you have 2.1.2`), with the same **Update**.

While versions are not signed, each one is a new app to macOS. Open it with Open Anyway again (step 3), and macOS asks again for the things in section 5.

## 8. Remove

First, if you let Cursio set up your agents, take it out of them: Settings, Agents, open each agent's row and use **Take Cursio out of it**. Or run this in Terminal:

```sh
/Applications/Cursio.app/Contents/MacOS/cursio hooks uninstall
```

What is left in an agent without Cursio does nothing. Then quit Cursio and drag it from Applications to the Trash.

Cursio keeps your settings and plugins in `~/.config/cursio`, and its state and logs in `~/Library/Application Support/Cursio`. Delete them too if you want it gone entirely.

## Licences

Cursio is under the MIT or the Apache-2.0 licence, at your option. The licences of the software inside it are in `THIRD-PARTY-LICENSES.txt`, which is on the release page and inside the app, in `Cursio.app/Contents/Resources`. See also `NOTICES.md`.
