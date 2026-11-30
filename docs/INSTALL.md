# Install Cursio

Cursio is a Mac terminal for coding agents. This page is for the app you download. To build it from the source yourself, see the README.

**You need** a Mac with Apple silicon (M1 or newer) and macOS 15 or newer. On macOS 15 the tests of a release run with the window drawn offscreen. Intel Macs and older macOS are not supported.

**Not in the app:** the coding agents. Install the ones you use, such as Claude Code or Codex. Cursio finds them on your Mac. The browser tools for agents also need a Chromium-based browser that you already have (Chrome, Brave, Edge, Chromium or Vivaldi).

**In one line** (macOS 15+, Apple silicon): the installer `release/install.sh` checks the release's disk image against its checksum, puts **Cursio** in Applications and clears the mark that makes macOS stop it the first time, so you can skip sections 1 to 3 and open **Cursio** from Applications. It asks for no password and changes no file of your shell. Nothing serves it from a web address yet, so run it from a copy of the repository with `sh release/install.sh`; until then, take the disk image from the release page, as the sections below say.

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

Open Anyway says that you trust this download, so do the check in section 1 first. Apple describes the same steps on its page "Safely open apps on your Mac".

If you work in Terminal and you trust the file, this does the same as the three steps:

```sh
xattr -dr com.apple.quarantine /Applications/Cursio.app
```

## 4. The first screen

  The first time, Cursio shows **Welcome to Cursio**. It shows a mark for each coding agent it knows. A dot on each mark says whether that agent is ready (green), has to sign in first (amber) or is not installed on your Mac (grey). An agent that is installed and has not said it is signed out counts as ready. There is one switch: **Let Cursio watch and teach my agents**. The switch is on.

When you click **Continue**, Cursio changes only the settings folders of the agents that are ready (for Claude Code that is `~/.claude`, for Codex `~/.codex`). An agent that is not installed, or that has to sign in first, gets nothing: Cursio never writes to it. Each ready agent gets what its own program can take:

- Hooks, which tell Cursio when the agent works, waits or asks you. Every agent has them except omp, which tells Cursio by itself.
- A short skill, which tells the agent how to use Cursio. Every agent has it except Antigravity, Devin, Droid, Gemini CLI, Grok and Hermes Agent, which Cursio watches and does not teach.
- A short note at the start of each session, which tells an agent that runs in a Cursio pane where it is and what it can do. Claude Code, Codex, Cursor Agent and dsh get it. Continue turns the note on; in Settings, on the Agents page, More has a switch for each of its lines.

**What exactly?** lists each file. Turn the switch off to leave your agents alone. Esc and the cross close the screen and set nothing up. Continue also starts putting the adapters of Claude Code, Codex and pi on your Mac, in the background (section 6).

If the history of your agents on this Mac names folders that are still there, a second page, **Pick a folder to start in**, lists up to six of them, the newest first. Choose one and click **Start** to open it as a tab, or click **Skip**.

If Cursio finds no agent, the first screen has **Show how to install**. It shows the line that installs each agent, and **Install in a terminal** beside a line types it into a new tab and leaves the Return to you. Cursio never installs an agent itself.

You can set up an agent later, or take Cursio out of it again, in Settings, on the Agents page: pick the agent in the list and use **Take Cursio out of it**. The palette (⇧⌘P) has **Set up agents** to show the first screen again.

### The cursio command

The app is also a command line (`cursio ps`, `cursio git`, `cursio .` to open a folder). A shell that Cursio starts in a pane finds it: Cursio keeps a link named `cursio` in `~/.cursio/bin`, which stands first on the PATH of its panes. The first time Cursio runs from Applications (`/Applications` or `~/Applications`) it also puts a link named `cursio` where your own terminal finds it, in the first of `~/.local/bin`, `~/bin`, `/usr/local/bin` and `/opt/homebrew/bin` that your shell searches and that Cursio can write to without a password. It does this once, with no question, and never replaces a `cursio` that is not its own link. Settings, on the Terminal page, has a row **Command line** with **Install the cursio command**, **Repair** and **Remove**; after **Remove**, Cursio does not make the link again by itself. Section 8 says how to take it away.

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

By itself, Cursio asks the network for three things. The first is which versions are the newest, of Cursio and of each coding agent that is installed on your Mac, and the file of the newest Cursio when it is newer than yours. Once a day, when Cursio starts, it asks `github.com` for the address of the latest release of Cursio. That is one request, made by `curl`, that says `Cursio` as the program's name and carries no version number of yours and no account (GitHub sees your network address, as it does for any request). Cursio reads the version number out of the answer and nothing else. It then does the same for each agent that is installed, one agent at a time. It runs the agent's own `--version` (Grok's program takes `version`) to read which version you have. It starts the agent for nothing else, except that after you press **Update** on an agent's row and the line that Cursio typed has ended, it runs `--version` once more to say what the agent is on now, and asks the network nothing then. It makes one request of the same kind to the one place where that agent says its newest version. That place is npm (`registry.npmjs.org`) for Gemini CLI, Grok, omp, pi and dsh, GitHub for Codex, OpenCode and Hermes Agent, Anthropic's download page (`downloads.claude.ai`) for Claude Code, Factory's download page (`downloads.factory.ai`) for Droid, whose body is the version and nothing else, a small file of JSON for Devin (`static.devin.ai`) and another for Antigravity's `agy` (`antigravity-cli-auto-updater-974169037036.us-central1.run.app`, the file for the kind of computer yours is), of which Cursio reads the version and nothing else, and the page of Cursor's install script (`cursor.com/install`) for Cursor Agent, which Cursio reads as text, one line of it, and never runs. An agent that is not installed is not asked about, and neither is Antigravity on a computer of a kind that it has no file for (it has one for Apple silicon, for an Intel Mac and for Linux on x86-64). If a newer version of Cursio or of an agent is out, Cursio shows a mark in the top bar. A window whose tab list is put away has no top bar and so no mark: section 7 says where the news is then. This look installs nothing. It does not ask while an agent is at work in the window. It asks at two times only: when Cursio starts (once in 24 hours), and when you press **Check for Updates** (in the Cursio menu and the palette, or **Check now** in Settings, on the General page). A press asks at once, at most once a minute, and says what it found. To turn this look off, switch off **Look for updates** in Settings, on the General page, or put `check_updates = false` in `~/.config/cursio/config.toml`. Cursio then makes none of these asks, runs no `--version` for them and shows nothing. A build that is not a release (one made from the source) is told no release page, so it never asks which version of Cursio is the newest. It still makes the look at the installed agents above, and the same switch turns that off.

When the look finds a newer Cursio, Cursio also downloads it, unless you turned that off. It takes two files from the release's page on `github.com`: the checksum of the release's disk image (`Cursio-<version>-arm64.dmg.sha256`) and the image itself (`Cursio-<version>-arm64.dmg`). For each it runs `curl` twice, in the same way as the look (the same program name `Cursio`, no version number of yours, no account and no cookie). First it asks for the head of the page only, because GitHub sends the file on to its own file host (`release-assets.githubusercontent.com` or `objects.githubusercontent.com`) and Cursio reads where. Then it asks for the file itself from that host, when it is a host of GitHub's, and from no other: an address that points anywhere else is not asked at all. The file comes in as a half-file in the folder `updates` of `~/Library/Application Support/Cursio`. It is renamed only when its SHA-256 is the one the release names, and is removed when it is not. A file of more than 400 MB is refused. Only the newest download is kept. A download starts only for a version that is newer than yours, only on a Mac with Apple silicon, only while the look is on and `download_updates` is not `false`, and never while an agent is at work in the window. One that fails says why in one line in Settings, on the General page, is removed, and is tried again the next day. Cursio never opens, mounts, installs or replaces anything: **Show in Finder** (Settings, General) shows the file and the rest is yours (section 7). Switch off **Download updates** in Settings, on the General page, or put `download_updates = false` in `~/.config/cursio/config.toml`, and nothing is downloaded and the folder is emptied. The switch of the look reaches it too.

On Windows it is the same with the zip of the release in the place of the disk image: `cursio-<version>-windows-x64.zip` and `cursio-<version>-windows-x64.zip.sha256`. They are asked for in the same way by `curl` and kept in the folder `updates` of `%LOCALAPPDATA%\cursio`, and the switch is `download_updates` in `%APPDATA%\cursio\config.toml`. Cursio makes the SHA-256 of the zip itself, and it opens nothing by itself. **Update** on the card of the new version opens the zip beside the version that runs, and only **Restart to update** starts the new one (section 7).

The setting **Update channel** (`update_channel`) says which answer the look takes for Cursio. `stable`, the default, is the page of the latest release, which never names a pre-release. `preview` asks the list of the releases of the same repository instead (`releases.atom` on `github.com`, one request in the same way, of which only the first 192 KB are read and only the links to the repository's release tags in it). It takes the newest version in it, a pre-release too. There is no other channel: no build is made for each change. `check_updates = false` asks nothing on either channel.

The second is for Claude Code, Codex and pi. A Thread with one of them talks to the agent through a small program from npm, its adapter (`@agentclientprotocol/claude-agent-acp@0.113.0`, `@agentclientprotocol/codex-acp@2.12.1` and `pi-acp@0.0.34`: the version of each is fixed in Cursio, the one that was tried with the real agent). Cursio puts it on your Mac once, in the folder `adapters` of `~/Library/Application Support/Cursio`, by running `npm install`. So `npm` asks the npm registry (`registry.npmjs.org`) and downloads the package. The package of the Claude adapter brings Anthropic's SDK, which carries its own copy of Claude Code: Cursio tells the adapter to run your own `claude` where it finds one, and where it finds none the adapter runs that copy, with your sign-in. This happens when you press **Continue** on the first screen, or at the first Thread of that agent (the Thread says `Getting Codex ready (first time only)`). Cursio never asks npm which adapter is the newest (there is no `npm view`, no setting and no check for it). A newer adapter reaches you with a release of Cursio. When Cursio starts it only sees that the fixed version is on your Mac. Where an older or newer one is there from before (an earlier Cursio put it), it installs the fixed one beside it in the background, a moment after it starts and with no Thread needed, and uses it from the next Thread. A try that failed is not made again at the next start for half an hour. **Move now**, the button under the agent's row on the Agents page, does it at once and says why when it cannot. Where Node.js is not found, or an install fails for a cause of its own (a folder that npm may not write to, an install that was too slow), the Thread starts with `npx`, which asks the registry itself. Where the install failed for a cause that `npx` would meet again (a certificate that is not trusted, no network, a proxy that wants a sign-in, a registry that refuses, a full disk), the Thread says why within seconds and offers **Try again**. The switch **Look for updates** and `check_updates = false` do not reach this. To turn it off, give Cursio the environment variable `CURSIO_ADAPTERS=npx`. Nothing is installed or looked for then, and the Thread starts with `npx` every time.

The third is a small file. Cursio asks for it while the page of Agents in Settings or the start of a Thread is shown, and at most once an hour. It asks `raw.githubusercontent.com` for one file of the versions of agents that are known not to work with it (`known_bad.json`, at the head of the same repository that the first look asks about). The request is made by `curl` and is of the same kind: no account, no cookie, nothing of yours. It is a list of words: nothing in it is run, installed or opened. Cursio shows the words of a row as one dim line where it shows the agent. The switch **Look for updates** turns it off with the rest of the first look. Where the repository is not open the answer is 404, and Cursio goes on with the list that it has in itself.

It does start programs that you already have. They use the network the way they always do:

- your coding agents: what an agent sends is between you and that agent;
- `gh`, the GitHub command line program, if you have it and are signed in to it: for a Folder with a GitHub remote, while a Thread of that Folder is shown, Cursio asks `gh` about the pull request of the branch and its checks. It asks every 2 minutes, every 15 seconds while the checks run, and not while the window cannot be seen. It also asks when you make, report on or merge a pull request. That is `gh` talking to GitHub with your own sign-in;
- `git`, when you push or pull from Cursio, and when you ask for a plugin by a Git address;
- `ssh`, for a Computer;
- `npm` and `node`, for the adapters of Claude Code, Codex and pi (the second thing above). Both come with Node.js, which Cursio does not install. A Thread of those agents needs it. On Windows the first screen says so when `node` is not found, and shows `https://nodejs.org` as the place to get it (an address that Cursio only shows, and never asks);
- `curl`: when you attach a web address to a message, for the questions about the newest versions above, and for the download of a newer Cursio that is described there. The daily look asks each installed agent's own place (npm, GitHub or the agent's download page) and runs its `--version`, one at a time. The same switch turns all of it off, and the small file of known bad versions with it;
- a Chromium-based browser, when an agent uses the browser tools or you use the Browser tab. What you type in the Browser's address field that is not an address (a phrase, or one word that is no host) is searched for on DuckDuckGo (`duckduckgo.com`), or on the engine that `browser_search` names instead (Settings, Tools, Browser, `Search engine`): Google (`www.google.com`), Bing (`www.bing.com`) or Brave (`search.brave.com`); `cursio browser open` and an agent's browser tool never search. Settings, Tools, Browser says which browser is used, and has `Choose a browser…` (it writes `browser_path` in the config), `Install Chrome` and `Test`.

Dictation is recognized on your Mac when the language is installed for it (System Settings, Keyboard, Dictation) and `on_device` in `[voice]` is on, which it is unless you turned it off. If the language is not installed, or you turned it off, macOS may send the audio to Apple's servers for that use.

**Report a problem...** (open the palette with ⇧⌘P and type it) writes a file for you to read. It takes out what looks like a key, a token or a password, but read it before you send it. Cursio sends nothing: you send the file yourself.

## 7. Update

On a Mac there is no updater that installs: Cursio never installs or replaces a new version of itself, and never restarts itself (on Windows the card does the steps, below). When a newer one is out it shows a mark in the top bar, or at the foot of the tab list, before its `...` button, when the tabs are down the side (section 6 says how it knows, and how to turn that off). It downloads the new dmg in the background and checks it (section 6 says how, and how to turn that off). **Update** in the mark's list opens the download page. A window whose tab list is put away has no top bar, and so no mark. The card that says it comes once all the same. Settings, General lists the newer versions, each with its **Update**, and Settings, Agents says it on the page of each agent that has one. **Show the tab list** in the palette (or the button at the left of the first pane's head) brings the bar and the mark back. In Settings, on the General page, the row of the newer version says `Downloaded and checked` when the file is whole and has **Show in Finder**, which shows it in the folder `updates` of `~/Library/Application Support/Cursio`. Then quit Cursio, open that dmg (or download it from the page), drag Cursio onto Applications and choose Replace. Your settings and your sessions stay where they are. When Cursio shows no mark, or you have a newer file from another place, **By hand**, below, has the steps for a Mac and for Windows.

The same list tells you when a coding agent that is installed has a newer version out. **Update** on the page of an agent types that agent's own update line (for example `claude update`) into a new Terminal tab and stops there: nothing runs until you press Return, and Cursio runs no updater of its own. One switch changes the Return. **Press Return for me when I update an agent** (Settings, About; `agent_update_return`, off by default) makes **Update** press it for you. It does so only in the tab it has just opened and brought to the front, only for a tab on this Mac, and only for a line of plain words. Its line follows that tab. It says `Updating…` while a program of the line runs, and `The tab was closed` if you close the tab first. Once the line has ended, it runs the agent's own `--version` once more and says `Now on 2.1.9`, `Still on 2.1.3: it did not take` or `The version could not be read` with the reason. A line that has not ended after ten minutes is left alone and the line says `Update did not end: look at the tab`. An agent that has no update line that Cursio knows is told and has no button. Settings, Agents says the same in the version line on the page of an agent that has a newer version (`2.1.9 is out, you have 2.1.2`), with the same **Update**; that line follows the tab that one opens too.

While versions are not signed, each one is a new app to macOS. Open it with Open Anyway again (section 3), and macOS asks again for the things in section 5.

**On Windows** the card does the steps, and it still never restarts by itself unless you turn on **Install updates automatically** (Settings, General; off until you do, and said at the end of this part). When the look finds a newer Cursio it downloads the zip, `cursio-<version>-windows-x64.zip`, and its `.sha256` file in the background, as on a Mac (section 6), by `curl` into the folder `updates` of `%LOCALAPPDATA%\cursio`. Cursio makes the SHA-256 of the zip itself, and a zip that does not match is removed and the card says so. **Update** on the card brings the new version in beside the one that runs, and the card says `Downloading`, `Opening the download` and `Checking the new build` as it goes. The zip is opened into a folder of its own, named like the version, beside the folder of the old one (the folder that holds `cursio-launch.exe`). A name in the zip that leaves that folder refuses the whole zip, and a folder that was only half opened is removed. The new `cursio.exe` is then asked which version it is and which language it speaks to the session server (`cursio --wire`). When all is well the card says `Downloaded and checked` and has **Restart to update**: nothing is written over the version that runs, and nothing starts until you press it. A press makes the file `current` name the new version, opens it and closes this window; the session server and the programs in your panes keep running, and the new window joins them. When the new version speaks another language than the server, the programs in your panes cannot go on in it. The card says so first and has **Not now** and **Update and end the panes**. That ends the server and the programs in your panes, as **Quit and end all panes** does, and then opens the new version. The old version stays in its folder, for a way back (change the line in `current` to its name to go back); a later update removes the oldest folders, and three stay. The launcher `cursio.cmd`, `cursio-launch.exe` and `Read me first.txt` are never replaced from the window: when a release has to change them it says to run the setup again, and the card says so too. **Install updates automatically** (Settings, General, the key `install_updates`) takes the presses away: a file that is whole is opened and checked by itself, and when the new version speaks the same language as the session server and this window cannot be seen (minimized, hidden or behind every other window), it is made current and started and this window closes, as **Restart to update** does, so the programs in your panes keep running. A new version that speaks another language still asks first, and an update that stopped waits for your press of **Update**. A Cursio that does not run from the folders of the zip (one built from the source, run where it was built) keeps an **Update** that opens the page of the release.

### By hand

The mark, the card and the download above all come from one look at the page of the newest release. When Cursio cannot read that page it shows nothing and downloads nothing: a repository that is not open answers 404 (section 6), and a network that is not there answers nothing. That is not a fault. A newer file that you have from another place (the release page, or whoever made it) goes onto the old one by hand, in the steps below. On Windows the steps are also what is left when the download of the card is refused. The card says why (the file did not come, or its sum is not the one of the release, and the file is removed), and you take the zip from the release page yourself. Which version runs is on Settings, on the About page; the version of a file is in its name, `Cursio-<version>-arm64.dmg` or `cursio-<version>-windows-x64.zip`.

**On a Mac**

1. Check the new dmg as in section 1.
2. Quit Cursio with **Quit and End All Panes** (⌥⌘Q). It ends the session server and the programs in your panes, and forgets which tabs were open, so the new version starts a server of its own. When an agent is working, a Thread is open or a program is running in a pane it asks first, with the count: press the key again to confirm. **Quit Cursio** (⌘Q) alone leaves the server and those programs running, and a window that starts joins a server that is already there: it does not start a new one because the app was replaced. The new version then works with the old server, and what only a newer server does is not there. When the two speak different versions of the server's language, the window refuses the old server, and the new version's `--kill-server` is refused by it in the same way. So if you quit with ⌘Q, end the old server now, before step 3, with the old app: `/Applications/Cursio.app/Contents/MacOS/cursio --kill-server`. The programs in your panes end with it.
3. Open the new dmg, drag **Cursio** onto **Applications** and choose **Replace**. Then eject the disk image.
4. Open **Cursio** from Applications. A version that is not signed is a new app to macOS: allow it with Open Anyway again (section 3), and macOS asks again for the things in section 5.

Your settings (`~/.config/cursio`), what Cursio keeps (`~/Library/Application Support/Cursio`) and the sessions that your agents keep in their own folders are not in the app. Replacing it leaves all of them as they are.

**On Windows**

These steps are the fallback for the card (section 7, above): use them when the card does not come, because the page of the releases is not open to Cursio, or when its download is refused. They fit after an update from the card too, because the folders of the versions stand side by side in the same way.

1. Check the zip against its `.sha256` file, as for the first one: `(Get-FileHash .\cursio-<version>-windows-x64.zip).Hash`.
2. Close Cursio with **Quit and end all panes** (Alt+Shift+Q): it ends the session server and the programs in your panes too. Closing the window, or Quit (Ctrl+Shift+Q), leaves the server running, as on a Mac (step 2 above); then end it with `cursio.cmd --kill-server`, run in the folder of the old `cursio.cmd`, before step 3.
3. Unpack the new zip into the same folder as the old one, the folder that holds `cursio.cmd` (in Explorer, Extract All asks where: give it that folder). The zip holds `cursio.cmd`, `cursio-launch.exe`, `Read me first.txt`, `current` (one line: the name of the version to run) and one folder named like the version, which holds `cursio.exe` and the licences. It adds the folder of the new version beside the old one and does not touch the old one, so nothing that runs is written over. It replaces `cursio.cmd`, `cursio-launch.exe`, `Read me first.txt` and `current`, so say yes when it asks; `current` then names the new version.
4. Start `cursio-launch.exe` (double-click it; in a terminal `cursio.cmd` does the same): it runs the version that `current` names. SmartScreen asks once again for the new build: More info, then Run anyway.
5. When the new version works, delete the folder of the old one.

Your settings (`%APPDATA%\cursio\config.toml`) and what Cursio keeps (`%LOCALAPPDATA%\cursio`, its logs in the folder `logs`) are not in the folder of the program and stay where they are.

## 8. Remove

Cursio takes itself out with one command. Run it first as a dry run, which says what each step would do and what stays, and changes nothing; then run it:

```sh
/Applications/Cursio.app/Contents/MacOS/cursio uninstall --dry-run
/Applications/Cursio.app/Contents/MacOS/cursio uninstall
```

The second says the same and asks once (`--yes` does not ask, for a script). These are its steps, in this order. Each says that it is done, or why it could not be, and the next one runs anyway.

1. It takes Cursio out of your agents, before anything is deleted: the hooks (`cursio hooks uninstall`), the `cursio` skill (`cursio library uninstall cursio`), Cursio's tools on an agent's list (`cursio mcp uninstall`) and Claude Code's status line (`cursio hooks uninstall claude --usage`, which puts your own back). The agents come first because the link that gives an agent the `cursio` skill points into `~/Library/Application Support/Cursio`: if that folder goes first, the link is left in the agent's folder and points at nothing.
2. It takes out the completions that `cursio completions install` wrote. `cursio completions uninstall` does only this step, and `--dry-run` says what it would take out. They are the script (zsh: `_cursio` in a folder of your `fpath` that is yours to write in, else `~/.zsh/completions`; bash: `~/.local/share/bash-completion/completions/cursio`; fish: `~/.config/fish/completions/cursio.fish`) and, if you said yes when it asked, a comment "Added by `cursio completions install`" with the lines under it, at the end of `~/.zshrc` (for bash, `~/.bash_profile`). Every other line of those files stays as it is, a file that is a link stays a link, and the folders stay.
3. It takes away the link that gives your terminal the `cursio` command, if Cursio made one (section 4 says when). It removes only a link that goes to a Cursio app. Settings, on the Terminal page, the row **Command line**, **Remove**, does the same.
4. It switches **Open Cursio at login** off, if you turned it on. Where macOS does not say whether it is on (Cursio is not run from Applications), the command says so and leaves it to you: Settings, General, or System Settings, General, Login Items.
5. It ends the session server and the programs in your panes, the same as `cursio --kill-server`. Run from one of Cursio's own panes it leaves this step to you and says so, because ending the server there would end the command before it was done: quit Cursio with **Quit and End All Panes** (⌥⌘Q), or run `cursio --kill-server` in a terminal that is not one of its panes.

It does not delete the app, the folders of Cursio's settings and state, or your projects. At the end it lists what stays, with the size of each folder and the line that takes it away; the list below is the same one. Then drag Cursio from Applications to the Trash yourself. **Quit Cursio** (⌘Q) alone leaves the session server and the programs in your panes running.

To do it by hand, or where the command is not there, these are the same steps in the same order, and the agents come first for the reason in step 1. In Settings, Agents, pick an agent and use **Take Cursio out of it** to take it out of one agent.

```sh
/Applications/Cursio.app/Contents/MacOS/cursio hooks uninstall
/Applications/Cursio.app/Contents/MacOS/cursio library uninstall cursio
/Applications/Cursio.app/Contents/MacOS/cursio mcp uninstall
/Applications/Cursio.app/Contents/MacOS/cursio hooks uninstall claude --usage
/Applications/Cursio.app/Contents/MacOS/cursio completions uninstall
/Applications/Cursio.app/Contents/MacOS/cursio --kill-server
```

Cursio keeps your settings and plugins in `~/.config/cursio`, and its state and logs in `~/Library/Application Support/Cursio` (the adapters of section 6 are in its folder `adapters`, and the folder of each Thread that began with no project is in its folder `scratch`: one with files in it is kept when the Thread closes, so copy out what you want from it first). The link that its own panes use for the `cursio` command is in `~/.cursio/bin`. Delete them too if you want it gone entirely.

**What stays.** The command touches none of it, and deleting those folders does not take away what Cursio wrote outside them. Each line says how to take it away by hand, where there is a way.

- Copies of agent files: beside each agent file that Cursio changed, it keeps the file as it was before the last change, named `NAME.cursio-backup` (`settings.json.cursio-backup` beside Claude Code's `settings.json`). They stay on purpose, as the way back, and the one that `hooks uninstall` leaves still has Cursio's hooks in it. Delete the ones you do not want.
- What Cursio wrote into an agent's own settings, because you asked it to. The model roles that you picked for omp are in omp's `config.yml` (in `~/.omp/agent`), and `config.yml.cursio-backup` beside it is the file as it was before the first change. Codex's page in Settings, Agents writes four keys of Codex's own `~/.codex/config.toml` when you change them there: `approval_policy`, `sandbox_mode`, `network_access` and `model_reasoning_effort`. omp and Codex go on reading what is there, so edit those by hand to what you want.
- In each project: checkpoints are commits kept under `refs/cursio/checkpoints/` in the project's own `.git`. `cursio checkpoint prune`, run in the project with `--keep 0 --days 0`, removes them all (alone it keeps the last 50 turns and what is under 7 days old). A Task's Worktree is the folder `<project>-worktrees/<task>` next to the project (unless `worktree_dir` says another place), on a branch `cursio/<task>`: `cursio worktree archive <task>` takes the folder away, and the branch with it when it is merged.
- On each Computer that you gave a build with **Install there** (Settings, Computers): the builds are in `~/.cursio/bin` on that computer (`cursio-<build>`, the last three, and the link `current`). Delete that folder there. A Windows PC keeps its builds in `%LOCALAPPDATA%\Programs\Cursio`.
- Pictures from **Point at the screen**: each frame that you drew is a picture in `~/Library/Caches/Cursio/points`, which is not in either folder above. Cursio puts the older pictures away as new ones come and nothing takes the last ones away. Delete `~/Library/Caches/Cursio`.
- Spotlight: the names of up to 300 of your newest Threads, with the agent and the project, are in Spotlight's index. Cursio gave each a life of ninety days, so they go by themselves; it has no button or command that takes them out sooner.
- Privacy: macOS keeps what you allowed (section 5) under the name of the app. `tccutil reset All dev.cursio.terminal`, run in Terminal, takes all of it back; or take each one out in System Settings, Privacy & Security.

## Licences

Cursio is under the MIT or the Apache-2.0 licence, at your option. The licences of the software inside it are in `THIRD-PARTY-LICENSES.txt`, which is on the release page and inside the app, in `Cursio.app/Contents/Resources`. See also `NOTICES.md`.
