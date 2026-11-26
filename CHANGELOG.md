# Changelog

Cursio is in alpha, so a version can change how something works. These notes list what a person gets in each version, in the words of the window; what only the code can see is left out. Each version after the first begins with `In short`, a few lines that the card of an update in the window shows to a person who comes from an earlier version.

## 0.1.0-alpha.5 - 2026-11-22

### In short

- Windows: `Update` and `Restart to update` on the update card, a tray icon and the PC's shells
- A new window is `Glass` with the tab list down the left, and `Tab position` moves it
- A Thread shows changes, a queue, a plan and a commit as cards with `Review` and `Steer`
- A `Browser` tab shows web pages in the window, and its address offers pages you have been to

### Windows

- `Update` on the card of a newer build downloads the zip, checks it against the release's checksum and opens it in a folder beside the one that runs. `Restart to update` then opens the new build and closes the window, the old folder stays for a way back, and nothing restarts by itself.
- On a window of your own, where `Bar when the list is away` is `On hover` (which it is at first), the three caption buttons are not drawn at rest, whatever the tabs are: minimise, maximise and close come as one pill over the top right corner while the pointer is on the top edge there. A window with no tab does the same, and `Always` and a maximised window keep the buttons drawn.
- The plus menu and the palette list the shells of the PC as New Tab rows: PowerShell 7, Windows PowerShell, Command Prompt and Git Bash, as many as the PC has.
- `Tray icon` in Settings: closing the window keeps Cursio running, a click on the icon brings the window back and a right click opens its menu. `Open Cursio at login` works on a PC too.
- A PC starts with no key on `Ctrl+Alt+C`, `Ctrl+Alt+I` and `Ctrl+Alt+Q`, because on some keyboards `Ctrl+Alt` types a letter. The switch `Keys that work from any app` on the Keyboard page turns the three on, and a second Cursio that is started brings the first window forward.
- `Import from another terminal` also reads Windows Terminal's settings: its font, the colours of its scheme, the cursor, the scrollback, the opacity and the keys it binds, and it says once what it left out and why. It finds Alacritty's settings where Alacritty keeps them on a PC, and `cursio import --undo` takes an import back.
- The browser of the agents (`cursio browser`, and the browser tools of `cursio mcp`) runs in the Chrome, Edge, Brave, Chromium or Vivaldi that the PC has, and the Browser pane shows pictures of its page, since the system's own web view is a Mac's only.
- A PC that finds none of the agents is shown a line that PowerShell can run: the `npm` line of Claude Code, and for Cursor Agent its page, https://cursor.com/cli, with the words that say to look there, because no line for it is known to work on Windows. Where a Thread of Claude Code, Codex or pi is offered and `node` is not found, the first screen says that the Thread needs Node.js and where to get it, and the rows of those three agents on the Agents page say so too; the state of a Thread and the card of a side say it where `npx` is what is missing.
- On a PC, the cards of Claude Code, Codex and OpenCode offer their `npm` line, and so do those of Gemini CLI (which no longer offers its Homebrew line there), Grok and pi; the cards of Cursor Agent, Droid, Antigravity and Devin name their page and no line, because none that a Windows shell can run is known.
- `Report a problem` makes one zip file on a PC too and says which Windows it was made on, `cursio completions powershell` prints a completer for PowerShell, and the grey hints in a pane read PowerShell's own history.
- A new file or folder in the Files panel and `Save to file` of a plan refuse a name that Windows cannot hold (a colon, a device name such as `NUL`, one of `< > " | ? *`, a dot or a blank at the end) and say why.
- A Task whose archive stops at a file that another program holds stays on the list as the Task it was, so that it is archived when the program has let go.

### Thread

- The changes of a turn, the queue and a plan are the Thread's cards. The card of the changes says `12 Files Changed` with what was added and taken away and `Review` at its right, lists the first four files at once with `Show 8 more` under them, and ends with `Undo all` and `Keep all`.
- The queue is a card that says `2 Queued`, with one cut line for each message and `Steer` or `Send now` at its right. A line is taken by its grip and let go on another line, and `Move to side` is in its menu.
- A message that is taken into the running turn stays your own row, with the quiet mark `Steered`, and does not become a second row.
- A turn that committed ends with one card: `Committed 3f9a2c1` with the number of files and lines, `Copy hash` and `View commit`; with more commits it says `Committed 3 commits`.
- When the checks of a pull request that an agent opened or pushed to end, the Thread says so in one quiet line, `CI green on #37 · 14 checks` or `CI failing on #37 · 2 of 14 checks`, with a `Fix` that puts what failed on the agent's line. `thread_ci_lines` turns it off.
- A plan that the agent asks you to approve is answered in the field: the card says `Plan ready · 8 steps · 3 risks` with `Keep planning` and `Implement`. Return on the empty field implements, words you type tell the agent what to change, and the arrow of `Implement` offers `Implement here`, `Implement in a new Thread` and `Copy plan`.
- Under a plan that is decided, `Implement in a new Thread` has an arrow that lists the other agents that are here (the same plan lands in the new Thread's field, nothing sent), and `Save to file…` writes the plan as Markdown into `plans/` of the Thread's folder.
- A question that went away while you were answering it gives your words back: one quiet line over the field with `Restore answer` (the words go into the field, nothing is sent) and `Dismiss`, never for a secret and never after a Stop. A set of questions you answered is one card, `3 questions`, with a row for each.
- A model that the agent changes by itself is said once in the Thread as a warm `Model fallback` line with `Dismiss`, and an effort that it changes as a quiet line.
- A switch to another agent that would end what the old agent left running asks first, in one card over the field with `Keep` and `Switch anyway`.
- A Stop that the agent has not heard for ten seconds becomes `Force stop`, and the line over the field says that the agent has not stopped.
- A turn that stops or fails says how long it ran: `Stopped after 3m 12s`, `Failed after 3m 12s`.
- A finished turn keeps a line for each batch of calls with its words, in place of the one closed line `Worked for 3m`, and how long the turn took is in the title of the stamp under its answer.
- A failed turn says why in one calm sentence, whichever agent or provider said it, and the way out of the newest failed turn is a card over the field with the one button that mends it: `Switch model`, `Sign in`, `Try again`, or `New Thread` for a Thread that is too long. A shape of failure that Cursio does not know says that the agent stopped with an error, and the raw words stay whole behind `more`. A Cloudflare block page is sent again like the service's other failures and is no longer taken for a sign-in problem.
- After your own Stop, the last `Stopped` line offers `Continue` beside `Try again`, and a press goes on from where the agent stopped. One press on `last command failed` opens the turn straight on the first command that failed, with its output open and in view.
- A Thread whose session the agent no longer has offers `New Thread` beside `Try again`, and a program too old for the protocol, or a missing dsh, offers `Open Agents` beside `Try again`.
- After a restart, a message typed in a Thread whose agent had ended resumes the Thread and goes when it is ready. A palette row and a second button on the strip, `Continue all 3`, continue every Thread that the restart cut, two seconds apart and never by themselves.
- `Continue where it stopped` asks the agent to check before it repeats a step that its cut turn began and that may have taken effect, for every agent but omp.
- The first model menu has a row of agent tabs, and a model under another agent's tab continues the Thread with that agent. Lighting the tab of an agent that no Thread has run reads its models at once (`Reading the models`), with a week-old list shown while it is asked again.
- A card that asks you to sign in has `Continue with` the agent's name beside `Sign in`, and a new Thread or a split passes over an agent whose Thread asked to sign in.
- A new Thread of an agent whose plan is full says so before the first message, with the button of an agent that is ready.
- `/btw` and `/side` typed in a Thread open the side card with the question, or say why no side can be asked. `/copy` copies the last answer in a Thread of any agent, and `/help` shows a card of the commands of this Thread.
- The `/` menu of a Claude Code Thread no longer offers the twelve commands that Claude Code's own screen hides; typing one by hand still goes to the agent.
- `Copy Thread as markdown` in the head menu of a Thread pane puts the Thread on the clipboard as one document.
- The right button on a Thread opens the menu of the pane; with words selected it offers `Copy` and `Ask agent`, and in the field it offers `Paste`.
- Formulas in an answer are typeset: a display formula is a card with a `TeX` button, and a formula in a line is part of the line.
- A block of shell code in an answer has `Run` before `Copy`, and a press types it into a new Terminal tab.
- A Thread that is read away from its end comes back to the same message after a trip to the agent's own screen, and the wait of the switch is said in the pane's head, with `Esc` to go back, and covers nothing.
- A Thread that goes back to an OpenCode session shows its last exchanges from the agent's own database at once.
- The live line says what the agent does now in its own words (`Planning next moves` before its first word and between its steps, the title a thought gave itself beside `Thinking`), and a Manager's line names the helper that works.
- The buttons of a question or a permission say their keys in a quiet cap where the line has room: `Allow` with `Return`, `Reject` with `Escape`, `Skip`, `Submit`. `Esc` and `Reject` are the same act.
- A compaction of the agent's conversation is a hairline in the Thread with its numbers (`84k → 22k tokens`) and the time, and a failed one is one warm line with `Try again`.
- The comments that you write on diff lines go to the agent as one named chip, `Review · 3 comments · 2 files`, in the field and in the message that is sent, and a hover lists `file:line · L/R · the words`. A note stays on its line after it went to the agent, says `sent to` and the agent's name, and an edit makes it ready again.
- What the agent predicts that you write next shows grey in the empty field with a quiet `Tab`, which puts the words in the field and sends nothing. The empty field also says how the next message goes: `Send follow-up` after the first message, `Steer without interrupting` while a turn takes it in.
- The plus of the field is a small menu: attach files, mention a file, commands. `@git:` in the `@` menu names a commit or a branch of the project's clone, which goes along as what git says of it.
- The access chip is always in the bar for an agent with a mode (`Supervised`, `Auto-accept edits`, `Full access`), and the context ring is always there where the agent says its window: calm grey, a warning from 75 percent, red from 90, and a tip that says how much of how much.
- One quiet line over the field says that a message will move the Thread when its folder is on another branch than the Thread's. It is told and never acted on.
- A command that only looks is a `Read`, `Listed` or `Searched` row, and its shell and folder are not its words.
- A message of yours of more than three and a half lines is cut with a fade, or with `Show more` where the pane lets the desktop through.
- A restarted Thread asks the new session for the model, effort and mode that it had.
- `Add to the Thread` under a finished answer of a side quotes it into the Thread's field as a draft. A side card that was put out of sight leaves a chip over the field that says how its answer stands (on its way, come or failed), and the card keeps its place and size.
- A Terminal pane where an agent's name was typed offers that agent's Thread in the same pane, as one quiet line with one button.

### Terminal

- The find bar of a Terminal has `Aa` (match case) and `.*` (regular expression), says when a pattern does not parse, and the pane keeps the switches between openings. A Thread's find has the same three switches (Option with C, W and R).
- `New floating pane` floats a new shell over the pane under the keyboard, in the next free corner.
- `Cursor glow` in Settings, Terminal, Cursor (off until it is turned on) is a soft light in the cursor's colour behind a solid cursor, with a wider, brighter flash of it for half a second when the keyboard comes to a pane. Where the system is asked for less motion it is left out.
- `Open web links in` in Settings, Terminal says where a click on a web link opens: the system browser, as it always did, or a tab of Cursio's own Browser. A Thread's links ask the same setting.
- The arrow keys that move a divider move it a twentieth of its split and not 24 points, a divider dragged near the middle takes the middle, `Equalize panes` gives a row of three a third each, and a pane that is carried wears a closed hand.

### Sessions and the one search

- With the tab list on the screen, the sessions are its last group, `Earlier 12`: shut it is one row that says the count, open it holds the body of the Sessions panel in place (the filter with its funnel and the older sessions, paged in place), and the funnel's menu holds `This project`, `All folders` and `Show archived`. The panel at the left is not drawn beside such a list.
- In the Sessions panel, where it is drawn (tabs along the top or at the foot, a list that is put away, a narrow window), the group `Running` lists the sessions that run on this computer right now and that no pane of this window holds, such as an agent you began in your own terminal. A row says what the agent says it does, and a press goes back to it as for an earlier session.
- `Join a session...` in the palette and in the menu of the plus lists the sessions that run now and opens the agent's own screen on the one you pick, in a new pane, or says in one line why it cannot.
- The one search looks into the text of the project's files: `%` and two letters or more list each file that says the words with the lines that say them, and Return opens the file at that line, on this computer or on the Computer it is on.
- Sessions that Codex packed into compressed files are listed and read like the others.

### Files and Changes

- The Changes panel lists the stashes (`Stashes · 3`) and can put the changes aside, bring one back or drop it. It lists the tags too, names this commit and deletes a tag, and the menu of a file lists the commits that touched it.
- `Create pull request` is offered beside a pull request that is over.
- Files and Changes are one panel. Its head is one row, the tree has a root row with the folder and the branch that folds it, an empty folder says `Nothing here yet` and a folder with nothing changed says `No changes`, with its branch under it. With the tab list at the right the panel stands at the left of the panes, so that each edge has one sidebar.
- Open in Editor finds 18 editors where they live, from Cursor and VS Code to Zed, Sublime Text, the JetBrains editors and Xcode. `Auto`, the first choice, is the editor that Open in Editor started last, else the one `$VISUAL` or `$EDITOR` names, else the first that is installed, and Settings, Projects has the row `Editor`.

### Tasks and Worktrees

- `Worktree for each new Task` in Settings, Projects says whether a Task gets a Worktree of its own: `Ask` starts each Task with the Worktree and a chip that turns it off for that Task, `Always` keeps it on and the Thread has no chip, `Never` starts the Task in the folder itself and the chip can turn a Worktree on. The first Task says once, in a line under its field, that a Worktree is made.

### Settings

- Settings has three new pages: `Usage and limits`, `Diagnostics` and, on a Mac, `macOS permissions`. A line of the page's own words stands under every title.
- `Diagnostics` says in the window what `cursio doctor` and `cursio plugin doctor` say: for each agent whether its hooks are installed, silent or stale and its version against the newest one Cursio knows, whether the session server runs and which folder it keeps its panes in, where the logs are (with `Show folder`), and how each plugin stands. `Check again` reads it anew, and `Copy report` puts the whole of it, with no secret in it and your home folder as `~`, on the clipboard for an issue.
- `macOS permissions` says, for Screen Recording, Accessibility, Microphone and Notifications, whether Cursio has it and what works because of it, and has a button that opens the pane of System Settings where it is switched on.
- `Text contrast` in Settings, Appearance is `Normal` or `Higher`: `Higher` pulls the window's words further from what is behind them, most where a Glass look lies over a busy desktop.
- `Sound volume` in Settings, Notifications is `Quiet` (half as loud), `Normal` or `Loud` (twice as loud), and a tone that the grid switches off stays off. `Stay quiet in a Focus`, on at first, keeps Cursio's own chime silent while a Focus of the Mac is on.
- In Settings, Agents, More: `Hide calls` leaves out of a Thread's rows the calls that ended well, every call, or the calls and the thoughts, so that what the agent says and what you say is what is left (a call that failed or that asks is never left out); `Thread width` is `Narrow`, `Normal` or `Wide`; and `Wrap long lines` wraps code, a command's output and a diff.
- In Settings, Agents, More: `Send a message with` is `Return` or `⌘Return`, and `While the agent works` says whether the key that sends queues the message or steers the turn.
- `Custom instructions` in Settings, Agents, More is one text of up to 4,000 characters that is added to what every agent is told, and `Threads working at once` in Settings, Agents limits how many Threads work on this computer: a message past the limit waits in its Queue and says what it waits for.
- The Tools page says what the level of Cursio's tools costs, for example `Cursio adds 44 tools, about 11,600 tokens`.
- `Tell the agent where it runs` on the Tools page, on at first, gives Claude Code and Codex one short paragraph as the system prompt of a Thread: that the agent is in Cursio, in a tab with other panes where other agents may run, and which of Cursio's tools it has.
- `Draw visuals in replies` in Settings, Agents, More (off at first) lets a reply draw a chart, a mockup or a demo in place: a code block whose language is `visual` becomes a card with a web view that has no network, no files, no clipboard and no cookies.
- Hovering a look in Settings tries it on, a click keeps it and Escape puts it back.
- `Settings, About` says which build the session server is. A server older than the window says so in one line, with a button that asks before it ends every pane and restarts the server.

### Agents

- Droid, Hermes Agent, Antigravity and Devin are agents Cursio knows, with a card and a mark each, so that there are thirteen. Each can go between a Thread and its own screen in the same session, and the first screen keeps the marks of all thirteen in one row.
- `cursio hooks install` puts Cursio's hook commands into the settings of Droid, Antigravity and Devin, so that their tabs say when the agent works, waits or asks, and a pane of Droid or Antigravity that has none offers `Set up Droid` or `Set up Antigravity` on its head.
- Settings, Agents has one page for each agent: a list of the agents at the left, and for the one you pick its version and where it was found, how it stands in one word and, only where it cannot be used as it is, the one button that mends that. The page has the frames `How it starts` (model, effort and mode), `Cursio in` the agent (its hooks and skill, the level of Cursio's tools, what a helper may do, how it opens, the default, the model for small jobs, the accounts), `What it has` (skills, servers, rules, commands, hooks, subagents and plugins, each with its names and a press to customize) and `Sessions`. It replaces the card that opened under a row and the sheet that a Thread opened over itself, and the doors of a Thread open this page.
- `New Thread starts with` in the card of the Profiles names the profile that a New Thread starts, and each account of an agent has `Rename` and `Remove`.
- The line `The adapter is 2.3.0, this Cursio uses 2.6.0` on an agent's row has one button, `Move now`, that moves the adapter in the background, and a window that starts moves a pinned adapter by itself.
- omp: a Thread of omp signs omp in itself, over omp's own login; omp's IRC messages are quiet notes with who wrote and what, its tables are tables, and a slash reply such as `/context` is a card titled with the command. A multi-tick question of omp 19 is one card with its ticks, answered with `Send`, and an ask that omp 19.1.0 makes in a way this build does not know is cancelled and the Thread says so.
- Where Cursio's tools are on for a Thread, Cursor Agent is given Cursio's own question tool at the Thread's address, so that a question with ticks and a line of your own comes as a card and not as a paragraph of its reply.
- The adapter that Claude Code speaks through is now `claude-agent-acp` 0.112.0 (it was 0.102.0) and the one of Codex is `codex-acp` 2.12.0 (it was 2.6.0). The two list a Thread's options in another order than before, and Cursio finds the mode, the model, the effort and Fast mode by what each is and never by where it stands in the list.

### Browser

- The Browser is a kind of tab, as the Terminal is: its tile on the new tab's page, or `New Browser tab` in the palette, makes one, with the address in its head. Beside a Thread it is a pane, and a link in a Thread opens the page there when the pane has the room for both, and in a tab of its own when it has not.
- A page that an agent opens with its browser tools makes a Browser tab behind the one you are in and says so in a note with a way to it. It never takes the keyboard, and `browser_panel = "manual"` turns it off.
- On a Mac, the pages you open yourself are drawn by the system's own web view, where your logins stay between runs, with tabs, find, zoom, history and settings in the `...` menu, and `Clear browsing data`. On a PC the Browser shows pictures of the page that the agent's browser draws, and `browser_view = "mirror"` asks a Mac for pictures too.
- The address offers the pages you have been to and a search for the words, in a card under it while you type. The head at rest is the tile and the address only, and back, forward and reload come in at the left of the address with the pointer on the head.
- The first line of the `...` menu says how far the page is zoomed, with `Zoom in`, `Zoom out` and `Actual size`. A page's alert, confirm and prompt are answered with a sheet of the window, and a file field opens the system's file panel.
- `Select an element` on the Browser's head lets you point at an element of the page; it goes to the prompt of the Thread as a numbered chip that the agent is told as data. Shift-click picks more than one, and Escape ends the picking.
- While an agent drives a page of its own, the pane says `Agent's browser`, and `Your browser` goes back to your pages.
- `Choose a browser`, `Install Chrome`, `Test` and `Use the one Cursio finds` in Settings, Tools, Browser say how the browser of the agents stands, and a Browser pane with no browser says why in one sentence and has the same buttons.

### Helpers and Managers

- From three helpers on, the helpers that a turn started one after the other are one card where the first began: `Started 6 helpers` while any works and `Ran 6 helpers` when none does, `2 working · 12s`, a row for each helper with what it does now, `Stop all` and then `Confirm`, and the ones that are over folded under `2 more done`.
- The strip under the field of a Thread has one chip, `Agents 3`, that counts every helper that was started, with one dot for the state that most wants a look, and the card of the helpers is its open state.
- A helper opens as a tab of its own, listed one step in under its Manager's row in the tab list, where `Helpers open` in Settings, Agents is `In tabs`, which it is at first; folded, the Manager's row says how many helpers it has and how many ask. `Beside the Manager` keeps a helper beside it.
- A helper's pane head says whose helper it is and a press goes to its Manager. A helper beside its Manager has `To tab`, which gives it a tab of its own, and the menu of a helper's tab has `Show beside` the Manager.
- `Close finished helpers` in Settings, Agents closes the tab of a finished helper 5 minutes, 30 minutes or an hour after it finished and what it said was looked at; it never does by default, and never closes a tab that is pinned, in front, holds another pane, or whose helper still has something at work.
- A helper that Codex tells of (`subagent_update`) is a card with the helper's role and title, with a place in the roster and in the rail, its calls as the steps of that card.
- A helper's own Thread opens with `Helper of Claude Code`, the brief as a card, and ends with `Delivered to Claude Code · 14:02`.

### Usage and limits

- Usage left the foot of the Sessions panel: a line of limits stands under the field of a Thread whose agent told its limits, one card says how the plan stands, and `Usage and limits` in Settings has the rest.
- `Show what is left` on that page turns every bar of a plan's limits from how much is used to how much is left. `Warn when a limit is near` in Settings, Notifications makes the Thread of Claude Code or Codex say once, in one plain line, that a window of its plan is 80 percent used.
- The line of a limit offers `Resume at 18:40`, which makes this Thread go on by itself when its limit resets, and says `Resuming at 18:40` with `Cancel` while it waits.
- A Claude Code Thread that you go back to after its prompt cache went cold (an hour or more since it was last written to) asks first, in one card over the field that says `Last used 3h ago`, with `Resume` and `Not now`; the question is asked once for a Thread and `Ask before an old Thread` in Settings, Agents, More turns it off. One quiet line over the field also says when the cache has run out where the context is large.
- A command at work in a Claude Code Thread has `Move to background` in its row, which tells the agent to let it go on in the background.

### Computers

- Settings, Computers lets you put the Computers in the order you like, by hand, with `Move up` and `Move down` in the menu of a line.
- `Only online` in Settings, Computers makes the tab list name only the Computers that are connected now (the Computer in front, and one that has a tab in this window, stay), and one quiet line at the foot says how many are left out, `2 computers hidden`. The palette has `Show only online computers` and `Show every computer`.
- A Computer whose login only a person can make (a password, a passphrase, a yes to a new host key) has `Set up in a Terminal`, a tab that types its ssh line and leaves the Return to you.

### Tools, plugins and Automations

- A plugin can bring scenes of its own for the room of an empty Thread (data only: layers of pictures, with a parallax that follows the pointer). Settings, Appearance lists them with a small preview before each name, and `Scene parallax` stands under the background while one is chosen.
- A plugin's panel can hold an image, and a plugin can put one chip beside the title of a pane's head.
- `cursio plugin remove` and a `Remove` button take a plugin away for good, which only a person outside an agent pane may do.
- A plugin can be a Python or a Node script: `cursio plugin new ID --python` or `--node` makes one that runs as it is (Python 3.8 or newer, Node 18 or newer, no compiler and nothing to build), with the same host calls and events as a Rust one, and `cursio plugin --skill` and the `cursio-plugins` skill of the Library tell an agent which language to pick. `--rust` is still the default.
- What you turn on of a Python or a Node plugin is its script files, the copy of the SDK among them, so one that has script files beside its program asks to be turned on once more, and one edit of any of them asks again.
- A plugin can ask to check each turn at its end (`checks_turns` in its manifest): the server keeps `Done` while the plugins are asked, a hold is `Needs you` with its reason on the rail and in the Thread, and `Done anyway` is the one release. A plugin can say No, and only No, at a helper's permission ask, and its notice can carry a button that runs one of its commands once.
- An agent with Cursio's tools can ask you for a secret with `request_secret`: a card takes each one in a hidden line and writes it to a `.env` file of the project, and the agent is told the names and never a value.

### The window

- With nothing said in your file, a window of your own opens as `Glass` with the tab list down the left. A file that says `classic` or `horizontal` keeps what it says.
- `Tab position` in Settings, Appearance is one choice for where the tabs stand: `Top`, `Bottom`, `Left` or `Right`. At the foot the strip is the last row of the window and can hide until the pointer is at its edge, and at the left or the right the Files and Changes panel goes to the other edge.
- `Tab list` in Settings, Appearance is `Always`, `On hover` or `Hidden`. `On hover` brings the list over the panes, as a drawer, when the pointer is at the left edge. `Hidden` keeps it away, and `Reveal the tabs` in the palette, `Show or Hide Tab List` in the View menu, `F6` and a swipe of two fingers bring it by hand.
- `Bar when the list is away` in Settings, Appearance is `Always` or `On hover` (`On hover` at first) and says what the window's top buttons do while the tab list is put away. `On hover` draws the panes alone and brings the window's own buttons, the way back for the list and Sessions as a pill over the top left corner while the pointer is in the top row of the window (42 points high); a window in full screen, a window under 700 points wide and a window with the list shown and the tabs along the top keep them drawn.
- `Resize the window with the tab list` in Settings, Appearance is off at first. On, a list that is put away takes its width off the window and a list that comes back gives it again.
- The filter `Only what the agents do` is a funnel button at the left of the foot of the tab list, with the new-tab button at its right, and it is always drawn with the list.
- A command takes the window to full screen and back: `Enter full screen`, `⌃⌘F`. `⌘N` also opens a new Thread, `⌘E` shows what changed, `⌥⌘Return` floats a pane, `⌃⌘I` types a recent path and `⌘Return` splits a Terminal pane along its longer side.
- The row of a tab in the vertical list wears the mark of the pane that names the tab, and the list and the Sessions panel hold their order while the pointer is on them.
- The breathing dot, the word that shimmers and the animations of the empty window draw half the frames on a Mac's battery and a quarter in Low Power Mode or when the Mac is hot.

### The rail

- At rest the rail is a thin sliver at the edge of the screen with one dot while an agent asks or has failed. Point at it and it opens into one plate with a mark and a dot for every coding agent that runs in Cursio.
- When an agent finishes or asks while Cursio is behind, a small plate with its tile and name comes out of the rail for a few seconds; the pointer on it keeps it, and a click opens the card. `peeks` in the `[rail]` table turns it off.
- Pull the plate away from the edge and let go far enough, and the rail stays out when the pointer leaves; pull it again and it goes back to rest. `haptics` (on) is the soft tap of the trackpad at the point where the pull counts and at the pin and the unpin.
- `⌃⌥1` to `⌃⌥9` open the card of the first nine marks from any app, and `Keys for the tiles` in Settings, Rail turns them off.
- Files dragged over a tile light it and say so, and files let go on it open its card with their paths in the reply, unsent.
- The tile of an agent with helpers has one dot, and the number at its foot counts the helpers at work and their panes. Its card has one folded row, `3 helpers done`, that opens one list.

### Capture

- One key, `⌃⌥W`, takes a picture of the window in front, of any app, and puts it on the line of the Thread that has the focus, with the name of the app and the title of the window. Nothing is sent: you say what it is about. It is off until you switch it on in Settings, `macOS permissions`, which also asks macOS to let Cursio record the screen.
- `Attach` the app and `Choose another window` are in the plus of the field. The words that the window shows can go with the picture for the agent to read, as a switch of their own that asks for Accessibility and leaves out the fields for passwords, and a short tone says that a picture is made where a sound is on in Notifications.

### The empty Thread

- `Thread background` in Settings, Appearance is now `Empty Thread background`, and its `Off` is called `Plain`. `Aurora` (three soft colours that drift very slowly), `Dot grid` (small dots that come up and grow near the pointer) and `Dusk` (a violet top that goes down to a warm foot) join the field of glyphs. Each is as quiet as the words over it allow in both looks, comes and goes as the field does, and is a still picture when the window asked for less motion.

### Language

- The window's words go through a language layer. `language` in the file is `auto`, `en` or `ru`: `auto` follows the system's list of languages and takes the first one that Cursio has words for. Russian is a first draft of about a hundred texts, and a text without Russian words stays English.

### The first run and the update

- After an update the card lists up to three lines of what changed since the version that ran last, the `In short` lines of this file.
- The disk image opens with a picture behind the icons, drawn in Cursio's own look.
- A one-line installer, `release/install.sh`, checks the release's disk image against its checksum and puts Cursio in Applications. Nothing serves it from a web address yet, so it runs from a clone of the repository: `sh release/install.sh`.

### The command line

- `cursio server status`, `start`, `stop` and `logs` look after the session server of this computer: `status` says in one line whether it runs and ends with 1 when it does not, `stop` ends it and everything it runs, and `logs` writes the last 40 lines of its log (`-n` for another number, `--follow` to go on).
- `cursio git stash` saves, lists, applies and drops stashes, `cursio git tag` lists the tags, names a commit and deletes a tag, and `cursio git log FILE` gives the commits that touched a file as data.
- `cursio sessions --find WORDS` lists the Threads, in every folder, in which you or an agent said all of the words (of three letters or more) in one message, each with the line that says them: the ones that the search of the window gives, with `--json`, and in a build with no window too.

## 0.1.0-alpha.4 - 2026-11-12

### In short

- Windows: a first build for Windows 10 and 11, an unsigned zip that you unpack and start
- A new tab is a page of tiles that chooses what runs in it, an agent or a Terminal
- `Review with…` lets another agent read a turn in a side Thread that only reads
- An agent's own screen starts with the model, the effort and the mode of the Thread

### Windows

- A first build for 64-bit Windows 10 (version 1809 or newer) and Windows 11 is a zip that is not signed. Unpack it, double-click `cursio-launch.exe` (or run `cursio.cmd` in a terminal) and, when SmartScreen stops it, choose `More info`, then `Run anyway`.
- It is a rough first look: the README lists what does not work yet, and Worktrees and Changes need Git for Windows. No person has looked at the window on a PC yet, so its caption, keys, look, menus and taskbar below are written and tested without a screen.
- A pane on Windows runs the shell that `SHELL` names, else the first of PowerShell 7, Windows PowerShell and `cmd` that is there; `terminal_command` names another program. Typing, output and `Ctrl+C` work in its pseudo-console, and its tab is called `Windows PowerShell`, `Command Prompt` or `Git Bash` until the program sets a title.
- PowerShell, `cmd`, Git Bash and bash in WSL mark their prompts, so `Go to the previous prompt` (`Ctrl+Up`) finds the one before. `cmd` cannot say where a command starts or ends, and the marks of Git Bash and WSL were written and tested without those shells.
- As on a Mac, closing the window leaves the session server and your programs running, and `Alt+Shift+Q` ends them too. A program that Cursio starts for an agent, a setup or a helper opens no console window and is ended with everything it started.
- A Thread of omp, pi, OpenCode or Claude Code (installed with npm) starts, answers and stops on one PC that was tried, with a model behind a router of ours and not a person's own login; Codex's Thread starts and stops there with a made-up model, and the screens of omp and pi answer in a pane. Only omp tells its tab how it stands there, pi and OpenCode show no state yet, and the cards of Codex and OpenCode offer their `npm` line there.
- An agent that npm made a `.cmd` shim of is started through `cmd` in a PowerShell pane, so a computer that has not allowed scripts no longer refuses the `.ps1` beside it.
- A PC has its own keys, as Windows Terminal has them: `Ctrl+Shift` where a Mac has ⌘, so `Ctrl+Shift+T` opens a tab and `Ctrl+Shift+P` the palette, `Ctrl+F4` closes a tab, and `Alt` with an arrow moves the keyboard to the pane on that side. The palette, the menus, the tips and the Keyboard page say these keys in a PC's words, the two commands that end the app say `Exit`, and a pane leaves `Alt+F4`, `Alt+Space`, `Alt+Esc` and `Ctrl+Esc` to Windows.
- In a pane `Ctrl+C` copies while something is selected and otherwise interrupts the program, `Ctrl+V` pastes except in a program that has the whole screen, and `Ctrl+Shift+C` and `Ctrl+Shift+V` always copy and paste. A right click copies the selection or pastes when nothing is selected, and in a Thread `Ctrl+C` stops an agent at work.
- The bar is the window's caption on Windows: one row with the minimize, maximize and close buttons at its right end, quiet when the window is not in front. A window that was maximized comes back maximized on the screen it was on, or in the middle of the main screen when that monitor is gone.
- On Windows 11 the `Classic` look sits on Mica and on Windows 10 it is solid, and `Glass` is the system's acrylic on both, following Windows' own switches for transparency. `Auto` follows Windows' light or dark, and High contrast gives the firmer edges and dividers that Increase contrast gives on a Mac.
- While the window is not in front, the taskbar button flashes where a Mac's Dock would bounce and carries the number that the Dock would carry. The tone of the state plays as it does on a Mac.
- A pane's scroll bar stays shown when Windows' `Always show scroll bars` is on. A new tab opens in the folder that a Git Bash or WSL pane says it is in, and taking away a look of your own puts its file in the Recycle Bin.
- In the Files menu `Show in Explorer` selects the file in its folder, and `Open` opens a document with what Windows has for its kind. A program, a script or a shortcut is shown as text in Notepad and never run, and an editor you named opens the file.
- On Windows a folder is one place whichever case its letters are in and whichever way its parts are parted (`C:\Work\App` and `c:/work/app`), so the sessions of Claude Code, omp, pi and Cursor Agent are found for a project.
- Most words that name a Mac say a PC on Windows (`This PC`, `No agent found on this PC`), and a few still say `this Mac`. What only a Mac has (dictation, the menu bar icon, the keys that work from any app) says `Not available on Windows` or is left out of its page.
- A PC is only told that a newer build is out, and the notice opens the page of the release; nothing is downloaded on Windows.
- `cursio doctor` on Windows says where Cursio keeps its files and its logs, which shell a pane starts and which shells mark their prompts. `cursio screen`, `cursio rail`, `cursio --voice`, `cursio app-server` and `cursio browser` say that they are not there yet and end with 3.
- A Stop that you press in a Thread of Claude Code or Codex ends the commands that the turn started, and the Thread says `Stopped. The command it started was ended.`; a closed pane ends the programs under it. The Stop was tried with the real agents on a Mac, driven by a script and not by a person's hands: the command was gone within two seconds, also when it was one program and no shell stood above it. A closed pane was tried with stand-in programs.
- `cursio run`, and `cursio -e COMMAND` with `--wait` or `--close`, run in a pane of PowerShell too: the command is typed as a line of the shell that the pane itself runs, PowerShell or `cmd`, and a Git Bash and a pane of another computer are still typed the script of `sh`.
- An agent that npm or its own installer put on the PATH of a PC as a script (`.cmd`, `.bat` or `.ps1`) is given ten seconds to say its version, a plain program three, so the version of one that starts slowly is no longer shown as unknown (the script of Cursor Agent takes over two seconds when it is warm). A Mac keeps three seconds for every program.
- A bare `cursio` that starts the window, and any command that starts the session server, no longer keeps open the pipe of the shell or of an agent's tool that ran it, so `x=$(cursio ...)` comes back when the command ends and not when the window is closed. This was tried with stand-in programs.

### Thread

- An agent's own screen starts with the model, the effort and the mode that the Thread had, where the agent's own help names a flag for each. A mode that would lift what the agent asks before it acts is never put on the line, and Codex's screen begins at the level of its Thread, not the one in `config.toml`.
- A Thread that opens after an agent's own screen shows what you set there: its model, its effort and its mode. These are read from the agent's own files (Claude Code, Codex, omp, pi, OpenCode, Cursor Agent and dsh have them) and, before a first message has made a file, from the screen of Claude Code, Codex, Cursor Agent or OpenCode. A Thread that goes on from there, or from `Fork from here`, has the agent told these before your first words go, so the first turn runs at the mode the chip says (a mode of `Plan` used to run its first turn as `Default`), a mode you pick in its first seconds is not put back to the old one, and words you send at once after `Show Thread` are no longer left in the field as well.
- A switch to an agent's own screen shows a card that says the agent is opening in Terminal until the program has drawn, so a bare shell is never seen. A switch back shows the Thread from its first frame, with the end of its session and its field at the foot; pressed while the screen is still opening, it gives the Thread the rows above its session too, where the agent has written no file, and on a screen that is only starting up again after a restart it no longer asks for a second press to break a turn off.
- The messages that waited in an agent's queue when a switch broke its turn off come back in the field of the Thread, in front of the words you had typed, and a held switch key counts as one press. A switch says once what it could not carry: that the folder `is not there any more, so this pane started somewhere else`, or that choices made on a screen on another Computer are not read here.
- A Thread that comes back from its session shows its last answer with the buttons and the time, does not move when the replay swaps in, and keeps its field at the foot when the session loads empty. A pane that you switch between the Thread and the agent's own screen keeps the name of its session, also when the window is closed and opened again and when a closed tab is brought back, and the way back to the Thread no longer takes a session file that is not the screen's: where it cannot tell which is, the Thread begins anew.
- omp's facts about what it connected are one quiet notice in `Notices`, `Connected to MCP servers: ...`, and no longer rows of `xd://: mounted ...`.
- Where Claude Code's own settings force a level of effort, the Thread says the level in force with `Set in your Claude settings` and offers no slider. Where Claude Code ran at another level than the one picked, the chip says the level that ran, and one quiet line in the model menu says `Claude ran max`.
- On Claude Code's own screen the one-time question `Make auto mode your default permission mode?` is no longer answered by the first prompt that Cursio types. That prompt used to answer yes, change your `settings.json` to `auto` and never reach the model; the start line carries your own mode in a flag, and Cursio writes nothing in your files.
- A Thread of Claude Code begins in `auto`, as the adapter 0.102.0 starts a session that names no mode, and shows no `Auto` chip for it. A helper of Claude Code that names no mode counts as one that changes files, so a Manager that only asks no longer lets it through.
- A command that ends with a code other than zero ends its row with the quiet word `exit 101`, and what it printed stays one press away. A change longer than a card keeps is cut stretch by stretch and says how many lines it leaves out, and a call that changed several files is one row that opens to a diff for each.
- A search of the web is a row of its own, `Searched the web`, with how many places it found and a line for each when it opens. A search of files is said as its pattern and where it looked, and a call that updates the agent's to-do list is no row because the plan card draws it.
- A call that a model printed as text is one quiet block, `A call printed as text, not run`, that opens to its text, and a plan that you approved keeps one line in the Thread: `Plan`, `Approved` or `Not approved`. A compaction that failed says `Context compaction failed:` and the reason, and Claude Code's own compaction of an idle session shows as work, with a Stop.
- In an answer a rule (`---`) is one hairline, a table has a sign under it, `Copy the table`, that copies it as Markdown, and a line of code longer than the pane moves along and fades at its edge. A picture after words is a paragraph of its own, a picture on the web is a line with its host and path (nothing is fetched), and an audio block or a file says what it is in one line.
- In an answer, math (`$x$` and `$$ ... $$`) is set as code and `<details>` is a fold with its summary, shut unless its tag says `open`. A read of a picture opens to the picture (at most four thumbnails), a command's output keeps its colours, and two calls with one id are two rows.
- The Thread has one left edge: your message, a carried card and the field stand at the edge of the column, the rows of words at the text edge, and an answer of only blanks has no row. A time of an earlier day says the day (`Nov 8, 14:53`; `Nov 8, 2025, 14:53` for another year), and a moment of today stays the clock.
- A helper's report in a Manager's Thread is a row to press: its name opens its pane, a chevron unfolds all of it, and a shut roster names the newest question. The head of the roster says `All 3 done` or `2 done, 1 failed`, with `Review` (it opens the Board on this family) and `Close done`, and `New Manager` in the palette starts a Thread marked Manager.
- Claude Code's newer wordings for a refused turn (`hit your limit`, `out of usage`, a seat type, a usage allocation) are read as a limit, and a reset worded as a clock with its zone (`resets 6:20pm (Asia/Calcutta)`) is waited for. Claude Fable 5.2 and Mythos 5.2 have a price in the usage numbers.
- A press on the `Latest` pill over one of your messages no longer opens the message for editing, and the tray of the ask dock rises with the first question of a set and not with the next ones. A wake note of a helper is one line with `Details`, a cut-off escape sequence in a command's output no longer prints its rest as words, and a Thread in a narrow window has `Processes` in the menu of its pane.
- A new Thread takes the agent that was used last in its project, else the one used last anywhere, and only then the one you chose with `Make default` in Settings, Agents. Where `New tab opens` says Thread, a new tab (the `+`, the New Tab key, the first tab of a window, the tab a window puts back when its last one is closed, a split beside a Thread, and a window with no tab) is a page of its own, `New tab`, and not a Thread with tiles in its room: one quiet line, `Choose what runs in it`, two chips for the folder and the Computer, a tile for each agent that is here and a last one for `Terminal`, each with a mark, a name and a quiet line (`Ready`, or `Sign in`), and a line of what the keys do. The arrows move a ring over the tiles and Return takes the ringed one, a digit takes the Nth, the first letter you type (or the words you paste) starts the Thread with it, and a click takes the tile pressed (with ⌥ held it opens in a new tab and leaves the page as it is). A narrow pane has smaller tiles in two columns and then rows, a pane too low for the grid has the smaller tiles in as many columns as the width holds, and where nothing fits the column scrolls. The agent of the lit tile starts under the page, so the first message is as quick as before, and a layout that was saved with a page nobody had answered brings the page back.
- A new Thread opens quietly: for its first two seconds nothing says that the agent is starting, and after that one line does (`Starting Claude Code…`). A start that takes too long is one sentence in the Thread, `Claude Code did not start in time`, with `Try again` and `Open in Terminal`, and what the agent printed stays behind `Details`. The card that asks you to sign in says `pi is not signed in` and has `Sign in` and no `Not now`; for a signed-out Claude Code or OpenCode `Sign in` now signs you in from the Thread, where it ran a line that signed no one in.
- `Notices` in the `...` menu of a pane (also in the View menu and in the palette) keeps what the window told once and let go: what the line at the foot of the window said, what an agent said of the tool servers it was given (omp's `Connected to MCP servers: ...`, and a server that did not start), a command that ran long and ended in a pane you were not looking at, and how an agent's own update ended (`Claude Code is now on 2.1.3`). A problem that you have not seen puts its count in the row, `Notices (2)`, and a dot on the `...`, and a fact never does; a notice opens to its `Details`, `Dismiss` lets one go, `Clear all` empties the list, and an empty list says `Nothing to tell.`
- A permission that the agent gave no words asks `Allow this action?`, a message that the agent did not take while it works says `Your message is back in the queue.` and why, an answer that picks a choice the question does not have says `That is not one of the choices`, and a command of a plugin that did not run says so and then why, in one plain sentence.
- Behind the room of an empty Thread there is a field of letters and digits in the quietest ink, changing over time, in which a few soft rings light up and travel while you are at the window. A click on the bare room sends one big ring out from where you pressed, and moving the pointer, a drag or a press that a control took sends none. The first message dissolves it, it rests after 20 seconds without a key, the pointer or a scroll, and with reduced motion it is not drawn. `Thread background` in Settings, Appearance (`thread_background`) is `Glyphs` at first, and `Off` is the plain ground.
- `⌘↑` and `⌘↓` walk between your messages in a Thread with a short glide (`Go to your previous message` and `Go to your next message`, also in the palette; `Ctrl+Up` and `Ctrl+Down` on Windows) while the keyboard is on the Thread and not in its field, and the `⌘↓` that has no message after it goes to the end. The card that sticks to the top while you read an answer takes the list back to your message when you press it, and from above the way back to the end is the `Latest` pill.
- `Review with…` stands in the strip under the last answer of a turn that changed a file or said code, and in the message's menu. It lists the agents that are ready, your Thread's own agent last and marked `same agent`; the one you pick reads the turn in a side Thread that only reads, and an agent with no way to only read is a row that cannot be chosen. The answer comes back as one card under the turn, `Reviewed by Codex`, with `Open`, `Send to Claude Code` (it puts the findings in the field and sends nothing) and `Dismiss`; a turn has one review at a time (`Review under way`), the agent that reviewed it shows `reviewed` until you dismiss its card, and the cards come back when the session is opened again.
- `Ask on the side` answers the moment a question goes: its card has the Thread's own field with a round send button, the field empties and says `Waiting for the answer…` (`Next question waits…` for a second one typed meanwhile), the arrow becomes a stop square, the mark in the head breathes and one dim line under the question says what the side does, with its time. The answer streams into its own row under its thought with its copy button after it, and the card stays inside its pane at any width from 300 to 1200 points and ends above the Thread's own send button, as the sheet over a pane under 480 points does. A question with no answer for a minute says `No answer yet` with a `Stop` and goes on waiting, and a side that failed is one quiet card with its reason, the agent's own words behind `Details`, and `Try again`, which asks for another side with the last question held.
- In an answer the block under a heading stands 4 points under it and a list 8 points under the paragraph that brings it in, where both stood a full block gap, and a heading is set on a line of whole points, so that no box of the Thread is half a point high. The words of the field begin 12 points in from the column's edge at every width, where the words of every row begin, and the `+` stands among the chips at the right of the text.

### Terminal

- A ⌘-click on a link that opens another program (`vscode://`, `slack://`, `ssh://`, `mailto:`) asks first, with `Open`, `Always open this kind` and `Cancel`. `Trusted links` in Settings, Terminal lists the kinds you answered `Always` for.
- `Insert recent path...` in the palette lists the folders of the panes of the tab in front and the folders and files that your last commands were about, newest first. Return types the one picked, quoted for the pane's shell (as `@path` where an agent has the keyboard).
- `Cursor trail` in Settings, Terminal (off unless you ask) lets a cursor that jumped leave a short trail of fading cells for 160 milliseconds.

### Sessions and the one search

- The group `Earlier` of the tab list is the door to the Sessions panel: with the panel open it lists no session, only how many there are, `All sessions` and `Archived (N)`. `Archived sessions` is a row of the palette.
- Sessions with no title no longer fill the list: each takes its agent's name and all of them wait behind one row, `No title (N)`.
- The Sessions panel opens with the last list it had and not with `Reading sessions`, and draws no `Load` row for Claude Code, Codex, omp and pi, whose sessions are files. A list that hit its bound says how many of the newest it shows, as in `Newest 200 shown`, and `More sessions` becomes `Show fewer` once it is pressed.
- Agents that did not tell their sessions are one line with one `Retry`, and `All folders` says in one quiet line which agents show only the folders you opened here. The `Earlier` group reads what Cursor Agent, OpenCode and dsh said before, without the panel having been opened.
- A Codex session that went on in a second file is one session, found by its id and listed once. The summary of a compacted Claude Code session is no message of yours, and the sessions of a Claude Code project whose path is over 200 letters are found.
- A row of a Claude Code session in the Sessions panel, in the palette and in `cursio sessions` wears the name of its session: the name you gave it with `/rename`, else the title Claude Code wrote, else the first words of your first message. A name that Claude Code wrote late in a long file is found too, and `cursio sessions --json` says `named`.
- The card of the one search keeps its foot, and the keys it says, inside a low window: its list is as tall as the room under the card leaves, never under a row and a half, where a window under about 540 points high had the foot under its edge.

### Files and Changes

- The Files and Changes panel begins 280 points wide, not 244, and a width that you dragged stays. The line over the list of staged files adds up the lines of those files and not of all the changes.

### Tasks and Worktrees

- On the Board the blue button says `New Thread` (or `New Terminal` where `New tab opens` says so) and does what the New Tab key does, in a git repository too: it no longer says `New task`, because where a Thread's work runs is the chip over its field.
- A new Thread in a folder that is a git repository with a commit, on this Mac, has a chip in the row over its field: `This folder` or `New worktree`, with `Start from` and the branches to start from in its menu. On `New worktree` the first message makes the Worktree on a branch of its own while the line under the field says `Making the worktree` (with `Cancel`), and the Thread goes on in it; a Worktree that cannot be made is said in the Thread and your words stay in the field. `New task` in the bar, `New task...` in the palette and `New Task…` in Quick Entry open a new Thread with the chip already on `New worktree`, and the sheet that `New task` used to open is gone.

### Settings

- The pages of Settings are calmer: Appearance is five cards of eight rows or fewer, with `Light` and `Dark` as one choice each, and the first card of Terminal is three headed cards. The sentence under `How each state is told` is one line.
- A command can have a key sequence of two or three chords one after another, written `ctrl-a>c` or `cmd-k>cmd-s>z`. A small chip at the bottom lists what can come next, `Esc` ends the wait, and the first chord alone still does what it did, after a second and a half.
- `[[key_mode]]` names a set of keys that is on only for a while, as vim's modes are. One quiet chip with its name stands in the bar while it is on; a click on it leaves the mode, and `Esc` ends it.
- `[[key_run]]` runs a program of your own from a key: in the background, in a new pane or in a new Terminal tab. The first run of each command line asks once, and a failure is told in one quiet line.
- `Edit...` and `New scheme...` in Settings, Appearance open a sheet that edits a colour scheme, with the window as its live preview. A pair of colours that is hard to read is told (`Some text is hard to read`) and not refused, and `Save` writes the look as a file marked `Yours`.
- `Tab list side` in Settings, Appearance (`tabs_side` = `left` or `right`) puts the vertical tab list at the right edge of the window, with its resize edge, drawer and swipe mirrored. Each side keeps the width it was given, and a pane's head stays in its card when the list is at the right.
- `General` is the first page of Settings and holds the four startup rows that left Appearance (`New tab opens`, `Menu bar icon`, `Open Cursio at login`, `Keep the Mac awake`). Each page in the list wears a 16 point line icon, and the name of a group (`Personal`, `Work`, `Agents`, `Integrations`, `Automation`) stands in faint type over its first page.

### Agents

- The open card of an agent on the Agents page has four groups, `Use`, `Account`, `Setup` and `About`, and one filled button. The closed row says `Heard 2m ago` or `Not heard yet` from what the session server keeps of each pane, and the second press of `Remove` asks `Sure? It leaves the list`.
- A pi whose version its card knows not to work says `Needs an update` with an amber dot, and its `Update` button types the card's fix line into a new tab.
- omp's Thread has no `off` among its levels of thinking for a model whose entry says that thinking needs an effort. omp sends the lowest level for `off` and goes on saying `off`.
- A Stop over a turn of dsh that ran a command as a background job, or that waits for a job an earlier turn began, says `Stopped, may still be running`, and a moment after it Cursio ends the shells that the turn started and says so under it (`Stopped. The command it started was ended.`); before, the Thread said only `Stopped` while the job ran on.
- A checklist that a subagent of Claude Code keeps no longer takes the place of the Thread's own list of steps in the plan card, and the removal of that checklist no longer empties it.
- `Send now` puts a message into the running turn of an OpenCode 2 that says it takes one (OpenCode 1.19 still stops the turn and sends it), and the tip of OpenCode's row in the list of agents no longer says `stops to send`. This was written from OpenCode's own source and has not run against a real OpenCode 2. OpenCode's settings sheet has no `Sharing` row any more, since OpenCode took session sharing out in 1.19.1.
- A Claude limit that names a clock and a zone (`resets 6:20pm (Asia/Calcutta)`) now gives the real reset time to the rotation of accounts, and a profile that is kept as exhausted with no time is let back into the rotation after six hours.

### Computers

- A port forward whose ssh is told `address already in use` for a port that nothing has a moment later is started once more after a pause. It no longer stays `Failed` for good.

### Tools, plugins and Automations

- `Customize agents...` (in the palette, the Cursio menu and the Agents page) opens one sheet of what your agents can use: `Skills`, `MCP`, `Rules`, `Commands`, `Hooks`, `Subagents` and `Plugins`. Each thing has a row with a mark for each agent that has it; the sheet reads everywhere and changes an agent's own files only when you give a thing to an agent or take it back.

### The window

- `Show All Tabs` is `Show the Board` (⇧⌘\), and the Board is the one overview: the List, Grid and Timeline views are gone, and a saved choice of one of them opens the Board.
- A card on the Board says its title, its state with its age and one line, and has a button only where something is to do. A lane with nothing folds into its head, and a card that changes lane fades in where it stands in 150 ms, or is simply there when motion is reduced.
- On Windows, with the tab list at the left, the head of a pane stands in the bar's row, one row of 44 points (38 compact) and not two.
- A floating pane can be minimized with the minus on its head or with `Minimize floating pane` and `Minimize all floating panes` in the palette. A chip in a strip along the foot stands for each one put away, with a `+N` chip for what has no room.
- `Agent icons` in Settings, Appearance has two choices: `Plain`, which is what you get until you choose (a quiet tile with the logo in the colour of the text), and `Colour` (the logo in the agent's own colours). The older words in your file (`brand`, `tile`, `cards`) are read as `Colour`, a tab of several panes is a stack of up to three cards in both looks, and the mark of Gemini CLI is the blue of its sparkle.
- Moving the keyboard from pane to pane inside a tab is quiet: the new pane gets no strip along its top and the stack does not swing, there is only a fade of 120 ms. The line `Only what the agents do` in the bar's menu keeps its words and shows a check at its right while the list is filtered.
- The card that opens from a rail tile is a quiet column: a one-line head with a bare mark, one line of facts with the cost last, the exchange in two rows, and the reply in a field.
- The app icon is the corner creature of an empty Thread on a matte plate: the white one on the dark plate and the black one on the light plate.
- The window has one ground: the rim round the cards is the colour of the sidebar, the list has one border line, and the system's glass no longer shows in the list, the bar or the gaps of `Classic`. The Board card that the keys are on gives its quiet button a fill, the primary pill of a pane's head no longer has dark words on grey, and a menu line that opens a list ends in a chevron.
- Cursio is built on `gpui-kit` 0.8 and needs Rust 1.99.1 or newer to build from the source, where it was 1.95. In the Files tree a folder is selected and opened when the press is released.
- On a Mac `Glass` and `Classic` lay the window out the same way: every card (a pane, Files, Changes, Sessions and the card of the Browser) has four corners rounded by 10 points and one gutter of 8 round it and between cards, with none where it meets the tab list, whose column is the ground. With the list at the left no row of the window stands over the cards: the bar's buttons stand at the right end of the head of the card at the window's right edge, and every pane keeps its head in its card; with the list at the right or away, or the tabs along the top, the same gutter and corners hold. The head of Files keeps room for its switch and its close, and a head with no room for the search gives it to the menu. `Glass` has no line round a card in a light look, only a fill one step off the ground, and a hairline in a dark one, and `Classic` keeps its solid fills and its hairline. The small pictures of `Interface style` in Settings, Appearance draw the same, and a window on Windows keeps its own ground.

### The first run and the update

- `Settings, About` has one quiet line under the version that says how to update by hand: the disk image onto the old app on a Mac, the zip into the old folder on Windows. The one filled button there is `Update`, then `Show in Finder` once the file is whole.

### The command line

- `--notify end|stuck|off` on `cursio agent start` says when a helper wakes its Manager, the line `Tell the Manager` on a helper's row says the same in the window, and `cursio whoami` says what is set.

## 0.1.0-alpha.3 - 2026-11-07

### In short

- The vertical tab list is one list, and `Hide the tab list` makes it a drawer over the panes
- A failure says its kind: signed out, limit, model gone, service busy or connection lost
- `⌃⌘T` goes to an agent's own screen and back, in the same session
- `Interface style` in Settings, Appearance is `Glass` or `Classic`

### Thread

- After a turn that changed files, a quiet line over the field offers `Commit`, then `Push` once the branch is ahead, then `Create pull request` once it is pushed and has none; each button does a step that the Changes panel already has. `/stage` and `/commit` in the slash menu do the same by words.
- The strips that stood over the message field are one row of chips (`Plan`, `Agents`, `Queue`, `Files`, `Changes`, `Branch` and `Ports`), each there only while it has something to say. A press opens its card over the row, a narrow pane folds the rest into `+N`, a helper's own question opens the card of `Agents` by itself, and a Manager keeps a quiet `Agents` chip while its panes are open.
- A switch of agent in a Thread whose last turn ended well and whose field is empty no longer starts a turn: the Thread shows `Continued with Codex` and a card of what was carried, and the pointer to the brief goes with your next message. `switch_carries` (`everything`, `summary` or `plan`; `When I switch agent, carry` in Settings, Agents, More) says what goes along where you chose nothing for that Thread, and `handoff_starts_at_once` brings the old way back.
- The list of agents in a Thread shows only the agents that are here and that Cursio has a card for (and your own), each as one line: its mark, its name, how many panes run it and, only where there is something to do or something wrong, one word (`Sign in`, `Failed`). What an agent cannot do (`Ask on the side`, `Send now`, the numbers of its plan) is in the tip of its row. The last line, `Add an agent…`, opens Settings, Agents, where every agent that Cursio knows stands with the line that installs it. It says what a choice carries in one line, and in an empty Thread `Terminal`, `a plain shell, no agent`, stands first.
- A switch finds the earlier session by its id wherever its agent filed it. When a Thread goes to its agent's own screen and the agent cannot find the session, one plain line says `could not find the session of this Thread, so its own screen starts a new one`, and a Thread with no messages yet says that the agent starts empty.
- While an agent works, a run of two or more thoughts or calls is one closed line that a press opens (`Explored 4 files, ran 1 command`), and a thought is one dim line whose words wait behind a press. `Calls in a Thread` in Settings, Agents, More (`thread_calls`: `grouped` or `every`) brings back a row for each call.
- A Thread that stopped at its agent's limit is amber and says `Limit · back in 2h` (the time only where the agent said it), not a red failure. Where no account of its agent is ready, the button is `Continue with Codex`, the next agent that is ready, in place of `Try again`.
- A permission card says the command once (`Run this command?`) and names the file in a dim line when an agent words the call as a phrase such as `Read File`. A remembered command covers plain words only, so a word with `*`, `?` or `[` in it, or one that begins with `~`, is asked about again.
- The card that asks you to approve a plan shows the plan itself, cut after twelve lines with `show all` and `show less`, and not only its title; the plans of Claude Code and Codex are drawn as a document, and one that comes again is drawn once. The plan card of Cursor Agent no longer jumps between one step and three while it works, and a plan belongs to the turn it was told in.
- A link to an issue or a pull request of the project's own GitHub, and plain words such as `owner/repo#12` that name one, become a small `#N` chip with a dot for its state and a card with its title once GitHub has answered. A link to another repository stays a link.
- A call has one label in its row, in the pill at the field and in the live line, and its time leaves out the wait for your Allow. A command at work shows the last five lines it has printed under its shut row, the closed line of a turn says `· last command failed` when its last command did, and a Stop that leaves a command running says `The command goes on.` first.
- `Ask on the side` starts in the Thread's own folder, not in `/`; a Thread whose folder is gone has no side, and the card says why. A question typed while the side opens is kept: the card says `Your question goes as soon as the side is open.` and it goes once.
- The newest words of an answer that is being written come in faint and clear over 150 ms, and at once where the window moves less. Rows come whole, with no fade or rise of their own, and the list follows the end with a short ease only while the agent works.
- `Undo off` is the last chip of the row over the field, not a bare grey word under it; a press opens a card that says why Undo is off and what to do, with the program's own words under `Details`.
- The right button on a link in a Thread opens a small menu (`Open link`, `Copy link`), and on a picture one with `Copy image`, `Save image as…` and, where the picture is a file, `Open in default app`; a double click on a picture opens a sheet that zooms and pans it. A diagram's menu has `Copy Mermaid source`.
- Resting the pointer for 400 ms on a helper's row in a Thread opens a card with everything it was sent to do. A helper's row in the card of `Agents` has a quiet second line with its model and effort in the agent's own words, where the agent tells them.
- A quiet line (`Today`, `Yesterday` or the date) stands over the first message of a new day. A single line break inside a reply stays a line break, also while the reply streams, and words in angle brackets that are not tags stay as they were written.
- `Fork from here` carries what the parent had: the fork is named as its parent is and gets its model, effort, mode and other options.
- An edit that was asked about and allowed ends with its diff on the finished row of the Thread, where the row said only the file's name.
- The name of the agent in a Thread's head is a plain label where the footer's model menu has the row `Agent`, and the head no longer says `1 running` for what its agent keeps for itself, such as its hooks and its shell. A starting Thread has the head its footer will have from the first frame.
- A Thread says once, in one dim row with a `New Thread` button, that an instruction file changed after its session began, because an agent reads such files only when a session begins.
- A model that reads text only says so in one plain line, the message goes back to the field, and the next picture is left out.
- A session that is read back, loaded or forked no longer rings, shows a banner or marks the tab for the title its agent gives it. A title given in the middle of a turn, while a question is open or in a turn that fails never makes that turn ring a second time.
- Pasted pictures and the pictures of the history are kept in Cursio's data folder, at most 512 MiB in each of the two folders, and a message whose picture is gone says `The picture is no longer on the disk`.
- In a big folder the words of a turn and the Stop button come at once and no longer wait for the snapshot of the folder. The first snapshot is waited for up to 10 seconds, and one that is late is said once in the footer (`Undo is off for this turn: the folder was slow to read.`).
- A slow scroll up from the end of a Thread no longer begins with a jump of 40 points, and a bar that comes over the field no longer moves the text of a tall pane. A reader a few points from the end who opens or shuts a row stays at the end.
- While an agent works, `Return` queues your next message behind the turn and `⌘Return` takes it into the turn at once (`Steer`), where the agent can take a message into a turn: Codex, omp and, where its adapter says so, Claude Code. Where it cannot, `⌘Return` queues the message as `Return` does and never stops the turn, and the tip of the send button says what each key does now (`Send`, `Queue` or `Steer`).
- A star on a model's row in a Thread's list of models puts the model first in its group. The stars are kept for each agent, and a model that the agent no longer lists marks nothing.
- Words that you typed on an agent's own screen and did not send come with you to the Thread's field when you press `Show Thread`, for Claude Code, Codex and omp; an empty box says nothing. A `Show Terminal` that never came up keeps a way back.
- A change of the model, of how much the agent thinks, of the mode or, where the agent has the choice, of the size of its window, made from the chip's menu, leaves one quiet line in the Thread in the same words as `/model`, `/thinking` and `/mode` (`Model set to Claude Opus 4.1.`, `Thinking set to High.`, `Mode set to Plan.`). The next change of the same setting changes that line and adds no second one.
- After a turn that failed, the messages that waited behind it wait on and none is lost: the Thread says once `1 message is waiting. Send it now or take it back.` (`N messages are waiting. Send them now or take them back.`), and a new message sets the queue going again. They used to follow the failed turn at once and fail the same way.
- `Go on when a limit resets` (Settings, Notifications, off at first) lets a Thread that stopped at its agent's limit say `continue` to itself when the limit resets, only where the agent said exactly when, never for an agent that may do everything without asking, and at most six times a day. A line in the Thread says that it went on; a message of your own, a Stop, a draft left in the field or closing the window before the reset cancels it.
- A prompt that another agent sent, such as a Manager's to a helper, has a head with the sender's name (`pane 2` where its pane has no name) over its card, so a helper's Thread says whose words it is reading, and your own messages have none.
- After a switch of agent, the card of what was carried and its pointer to the brief stand once for each switch, also after a trip to the agent's own screen and back and after reopening the Thread, where they could stand twice. The brief that a fork or a switch carries no longer says that the files of a turn you undid were touched.
- A picture file that you copied in the Finder, or words that are only its path, goes along with the message in a Thread as a dropped picture does, and is no longer pasted as its path; other files and folders stay paths. On an agent's own screen `⌘V` with only a picture gives the agent its own `Ctrl+V`, and in a program that Cursio does not know as an agent it says once, in a quiet line, that the picture was not pasted and that a file dropped on the pane types its path.
- At 410 points the list of models stays inside the pane, a model name too long for its row is cut whole with an ellipsis, and the long head of a hunk card is cut in the middle of its path, so that the name of the file stays.
- The working line and the chips over the field (`Plan`, `Agents`, `Queue`, `Files`, `Changes`, `Branch`, `Ports` and `Undo off`) stand in one line on the top edge of the field's card, so nothing moves, and the Thread above does not rise, when a chip comes or goes.
- The `Undo off` chip is gone from the row over the field: a Thread whose undo is off has the same row as one whose undo works, and undo itself is unchanged.

### Terminal

- A path, `path:line` or `path:line:col` in a terminal's output is a link while ⌘ is held, when the file is there; a ⌘-click opens it in the viewer with that line picked, and nothing is sent to the program.
- The `More` list of a command block shows the output of `cargo tree`, `npm why`, `pnpm why` and `bun why` as a tree (`Show as Tree`), and that of `ls -l`, `ls -m`, `eza --git` and `lsd -l` as a table (`Show as Table`); `Show as Text` brings the words back. Settings, Terminal has a switch for each of the older lenses: `Format JSON`, `Fold stack frames` and `Fold long output`.
- A program can name a picture by a file or by shared memory (Kitty graphics), and one that asks whether the terminal draws pictures is answered. The cursor moves past a picture, so the line after it stands under it.
- The `Symbols Nerd Font Mono` of the Nerd Fonts comes with Cursio as the last fall-back of the pane font, so a prompt shows its icons on a Mac with no patched font.
- `option_as_meta` takes `alt`, `special`, `left`, `right` or `auto`, so one Option key can type characters while the other sends Alt. `cursor_blink_speed` (`slow`, `normal`, `fast` or `custom`, with `cursor_blink_interval` from 100 to 2000 ms) sets how fast a blinking cursor blinks, and `copy_flash`, on unless you turn it off, lights up the cells that were copied for a moment.
- `cell_width` and `thicken` in `[font]` change the width of a cell and the weight of the stroke, and `weight` also takes a number from 100 to 900. `padding` sets the room round the text in points and `scrollbar` says when the bar shows (`automatic`, `always` or `never`); each has a row in Settings, and `cursio import` carries `cell_width` and `thicken` from Ghostty.
- A pane can wear the colour of a program that paints its whole screen in one (`match_program_background`), carry the colour of its edge cells into the padding (`padding_colour`: `extend`), and round the corners of a selection and colour it as you like (`selection_round`, `selection_bg`, `selection_fg`). `extended_palette` takes colours 16 to 255 from the look and `force_palette` draws 24-bit and 256-colour text in the nearest of its 16; all of these are off until you turn them on.
- Keys typed into a restored pane before its shell has started are held and sent once.
- A program in a pane can say how it is with `OSC 7501`, the Program Status Protocol: `idle`, `working`, `done`, `blocked` (on a permission, a question or a login) or `error`, with a line of its own. The rail shows it in the words of an agent's hook (`Working`, `Needs approval`, `Needs you`, `Sign in`, `Done`, `Failed`), a program that asks whether it is heard is answered, and a failure that a program reports after its `done` replaces the `done`. The line is only text: it is never read as markup, typed into anything or given to a model.

### Sessions and the one search

- A search finds a letter in both of its spellings (written whole, or as a letter and its mark apart), and the one search no longer lists an open tab only because the letters you typed are scattered through its name.
- Typing the whole word of a command lists the rows that have the word first (`changes` puts `Show what changed` above `Change interface style`), and `Tab` takes the highlighted row in the palette, the one search and the model's menu, as `Return` does. A Thread's row in the one search wears its agent's mark.

### Files and Changes

- A file can be opened read only as it was at a revision (`HEAD`, the base branch or one of the last ten commits that touched it): `Open file at revision...` in the palette and `View at HEAD` in the menu of a changed file's row, and the head says `path @ abc1234`.
- The panel at the right keeps its width and its page (Files, Changes or Branch) for each tab, and a new tab begins with the width and the page last used.
- ⌘L also does `Add to prompt` in the change and in the file that you are looking at, as a key only, with no second button.
- A file inside an agent's own home folder is not counted as your work: the turn's card, the offer to commit, the chip `Files` and Undo leave it out.
- `File icons` in Settings, Appearance (`file_icons`: `Calm` or `Colour`, `Calm` at first, and `Use colour file icons` in the palette) tints the icon of each file in the Files tree and in the Changes list by what the file is (Rust, Python, JSON, Markdown, a picture, a lock file and the like, and the folders `src`, `docs`, `tests` and `assets`), as little as it takes to read on the panel in every look. In `Colour` a row of the Changes list also has its icon before the name.

### Branch and pull requests

- A branch switch that a hook of yours stopped halfway is told once, with the command that puts the files back and a `Copy` button, and the Commit buttons stay off while the note stands.
- Merge merges only the commit that you looked at, in the Board, in the Branch view and in `cursio git pr merge NUMBER --yes --head SHA`: if a newer commit landed after you looked, it says `A new commit landed after you looked. Look again, then merge.` and merges nothing.
- The loop of a pull request (`Fix failing checks and comments`) now also looks after a Task whose agent runs in its own Terminal pane: Claude Code, Codex and omp, where Cursio can read what is typed in the agent's box. It waits while words of yours stand there or you have just typed, tells a conflict with the base once for each head and base, and where the program does not keep a paste as one piece it sends one line that names the failing checks and the command that reads them, never a line of a log or of a reviewer. For every other agent it sends nothing, and the fix stays yours from the Branch view.
- The Board puts a card where its pull request says. For an open pull request that is not a draft, failing checks or changes asked for are `Needs you` (`Failing: ci / clippy` or `Changes requested on #12`, with `Fix CI` or `Fix review`) and anything else is `Review` (`Merge` where it can be merged, otherwise `Ship`); a merged or closed one is `Done`. An agent at work or with a question keeps its card in `Running` or `Needs you`, and the pull request is read only while the Board, the List or the Timeline is open.

### Tasks and Worktrees

- The Archive Task sheet and a Task's card say how much room its Worktree takes (`Worktree 1.2 GB, build output 900 MB`), and `Clear build output` takes the build folders out of it; the palette has `Clear build output of this Worktree` and the command line has `cursio worktree clear-build NAME`. Both refuse while an agent is at work in the Worktree.
- A helper that nobody said the end of is stopped when its turn ends (as `Stopped`, never `Done`), and the roster over the field goes with it.
- A Manager and its helpers raise one banner when one of them asks and another ends: the end of a pane is not told to the system while another pane of its family asks or has failed, as the Board counts them once.

### Settings

- `Interface style` in Settings, Appearance is two cards, `Glass` and `Classic`, each a small live picture of the window (`interface_style`). Glass lets the desktop show faintly through the strip, the sidebar, the panels and the panes, with the controls as lighter washes on it; menus, sheets and the text of a terminal stay solid.
- Change Theme lists 25 looks, nine more than before: six light (`One Light`, `Rose Pine Dawn`, `Tokyo Night Day`, `Everforest Light`, `Kanagawa Lotus`, `Ayu Light`) and three dark (`Monokai`, `GitHub Dark`, `Slate`). A look of your own is a hand-written `schemes/NAME.toml` read at the start and when the file changes, and the picker can delete a look of your own.
- `theme_light` and `theme_dark` name two looks, and `Auto` follows the system between them; plain `Auto` with no pair wears Cursio's own Light or Dark and turns with the system.
- Settings, Notifications has a grid of how each state is told: `Working`, `Needs you`, `Error` and `Done`, each by `Mark`, `Banner`, `Badge` and `Sound`. The `Badge` cells decide the number on the Dock icon, and `dock_badge_counts` (`waiting` or `waiting_and_done`) is only the default of the `Error` and `Done` cells.
- Settings, Appearance, Import reads the keys that another terminal or multiplexer left on this Mac (tmux, zellij, kitty, Herdr, WezTerm, Alacritty, Ghostty and iTerm2; read, never run) and lists each beside the command of Cursio's that it would be, or says why it has none (`No counterpart in Cursio`). `Add these keys` is the only button that writes, into `[keys]`; `cursio import --keys` prints the same plan as text, `Let my agent finish this` hands the rest to an agent of your own, and the first screen lists up to five of the keys that came along.
- Every on and off switch of the Terminal and Notifications pages is a palette command, found by typing `set` and its words (`Enable done sound`, `Disable visual bell`) and named by what the switch is now; one that hangs under a switch that is off says so and changes nothing. `Change keybinding...` in the palette opens Settings, Keyboard with the row of the command you pick, recording.
- Settings, Appearance has a row `New tab opens` (Thread or Terminal; `new_tab`), and the tab that a window puts back when its last tab is closed is the tab that ⌘T makes. `terminal_command` sets the program that a new Terminal pane runs in place of your login shell.
- `remote_control` is a master switch for what a program in a pane may ask of Cursio (on by default): off, no agent may bring a tab to the front or start agents, and the agent of a Thread is given none of Cursio's tools. The five lines of the note that tells an agent where it is are five switches (`tell_where`, `tell_act`, `tell_plugins`, `tell_pictures`, `tell_sender`) under `tell_agents`, and Settings, Agents, More has a switch for each.
- A value of the config file that its key does not take is left out and told with its key and place in one line, and the rest of the file is used, where one such value used to cost the whole file. A theme, colour or key file saved as UTF-16 says why it was not read.
- `Model under Threads` in Settings, Appearance (`list_rows` = `with_model`, off at first) adds one quiet line under a Thread's name in the vertical tab list and in the Sessions panel, with the agent's word and the model it runs on (`Claude Code, Sonnet 5.5`). A row with that line is as tall as the row of the eye.
- `Model for small jobs` in Settings, Agents picks, among the models that you starred for an agent, the model that writes the words of a commit and of a pull request when you press `Write it for me`. Not set, it is the model that the Thread started with.
- A paste that Cursio asks about has the button `Paste anyway`, adding a Computer that is already there says `Already added as NAME`, and some small words of Settings and of lists with nothing in them were made plainer.

### Agents

- Settings, Agents has a card `Find an agent`. `Open` reads the official list of agents that speak the Agent Client Protocol once and keeps the list for a day, a search narrows it, and `Add` fills in the form of an agent of your own without installing anything.
- `Install in a terminal` on the first screen, on the Agents page and on the card of a Thread whose agent is not installed types the agent's install line into a new Terminal tab, and you press Return to run it; Cursio never runs an install by itself. A program built for another CPU says so and is no longer called missing, and an agent found through Nushell, tcsh, elvish or xonsh is no longer skipped.
- Cursor Agent keeps a Thread and its own screen in two places that do not see each other, so Cursio carries the session across when a pane goes to the agent's own screen and back, and the other form opens it, not an empty one. A failure that Cursor Agent says as its answer (`Please sign in to continue`) fails the turn instead of ending `Done`, its Task row keeps the title it began with, and a `CURSOR_CONFIG_DIR` set where Cursio runs reaches the pane.
- Where omp's own `--help` lists `--mode rpc-ui`, a Thread starts omp in that mode, so omp's questions reach the Thread. A question of omp is answered in omp's own form, so its question tool no longer fails and no turn is left hanging on it.
- omp goes back to a session by its own `--resume` and says in words what it cannot open. The card of a failed load is drawn for omp's words too, and a note that says a session cannot be opened in a Thread has a `New tab` button that opens that very session.
- omp's fallback model, the answer that a rule cut and the todos that omp cleared are told to the Thread as notes. A new omp Thread in your home folder works there and no longer moves to `/tmp`, `Send now` with a file stops the turn and sends the message with its file, and `Ask on the side` runs on a duplicate of the session, with no tools.
- A Thread says when Codex waits for an answer that its adapter never asks for (`Codex may be waiting for your answer: press Stop, then write it in the field`), and a question of Codex no longer shows a spare row `None of the above` beside the note field. A question that Codex or omp took back is taken off the screen and answered as cancelled, with one quiet line.
- A helper of Claude Code is seen while it works, Claude Code's own account of its allowance feeds the limit chip with no statusline hook, and the stop that Claude Code writes into its session is no longer shown as a message of yours.
- At its free usage limit an OpenCode Thread no longer says `Working` for minutes: Cursio reads the error from OpenCode's own log and ends the turn with the agent's sentence, its link and `Switch model`. pi's retry lines are notes, a turn whose retries ran out is a failed turn with `Try again`, and a pi older than 1.0.0 gets one dim line on the Agents page.
- A failure is read by the kind that the agent says (signed out, limit, model gone, service busy, connection lost) and by its words only where it says none. A login that ran out says that you are not signed in, with the way to sign in, an error with no words says `The agent gave no reason`, and an agent that shuts its output and keeps running ends the turn with words and offers `Restart`.
- The adapters that Claude Code, Codex and pi speak through are pinned to the versions tried with real agents (`claude-agent-acp` 0.99.0, `codex-acp` 2.3.0 and `pi-acp` 0.0.34), a newer version is never taken by itself, and `cursio doctor` says each pin.
- In a running omp Thread, a pick in `/resume` of a session made in another folder opens it in a new tab, in the folder where it was made, and the Thread says `Opened in a new tab: TITLE (FOLDER)`. The row of such a session names its folder, and its button reads `New tab`.
- An agent that a Thread ends is ended gently: its input is closed and it has 1.5 seconds to save its login and what it holds, then it is asked to end, and what it started is stopped last (4.5 seconds at the most, where a second was before).
- Cursio started from the shell of a Claude Code session no longer hands that session's own names (`CLAUDECODE`, its session ids and the key and socket that message it) on to every pane and agent it starts, where a Claude Code started in Cursio took itself for a session of the outer one and behaved differently from the terminal you came from.
- A new Thread of Cursor Agent that is refused once with `Failed to initialize session services` (it was, under a heavy load of the machine) asks once more after two seconds without a word; a second refusal is told as every failed start is.
- An agent that you added under `[[agents]]` is listed under its own name on the Agents page, in `cursio agent list` and in the tool `agent_list`, also where its program is one of the nine's (`codex --profile fast`), and never twice; an entry that has one of the nine's own names is that agent, started as the entry says.
- The Agents page and the words of a start that stays silent say in one dim line when the pi that is installed is older than 1.0.0 (`This pi may be too old to start`). A small file, `known_bad.json`, in the repository that the look for updates asks about can name more such versions without a new Cursio; it is read at most once an hour where `check_updates` is not off, and nothing in it is run.
- Long first words for an agent in a Terminal pane (over 1,000 bytes: those of a New Task, and the brief that `Moving in` hands to your own agent to bring your keys in) go by a file: they are saved in Cursio's folder `briefs` and typed as one short line that the shell reads and removes, so a slow shell no longer loses the end of them and the agent starts. `fish` has a line of its own, and so have `csh` and `tcsh` for words of one line; for `nu` and any shell that Cursio does not know the words are typed whole and a quiet line says so. A Computer's window types them whole as before.

### Computers

- A busy pane on a slow line no longer cuts the window that looks at it, and a pane of a Computer whose screen is slow to come says `Loading from NAME` until it arrives.
- When two windows look at one pane, the pane keeps the size that the window which asked last wants; the other window shows it at that size and says so in one quiet line, with `Use this window's size` to take the size back.

### Tools, plugins and Automations

- A page in the browser block can be opened in your own browser from a button in the address bar, and a card says so when a page asks for a passkey. The upload button of a page opens the system's file picker for your own click, never for an agent's.
- The Automation form shows the agents that are here as chips. A word that no card names (a slip such as `claudee`) runs as a command, and the form and `cursio schedule list` say so (`agent_known` in `--json`).
- An Automation can run once: a time written `at YYYY-MM-DD HH:MM` is one moment on the clock of its zone, and the pill `Once` in the form writes tomorrow at 09:00 for you to change. The list says `Once` with the day and the time and, after the run, `Ran once` with them. The form refuses a moment that has gone by or is more than ten years ahead, a run missed while the session server was off is made up within 12 hours, and a changed time is a new moment.
- `[[service]]` entries in the config file (`name`, `command` and the `project` folder) are commands of your own for the Services card of a pane: the card of a pane in that folder, or in one inside it, lists them before what the folder's files give, and a press types the command into the pane. Cursio never runs one by itself, an entry that is wrong is left out and told, and the others hold.
- A Manager can read the names of your Computers: the tool `machines` (and `cursio machine list`) gives each one's name, its kind (`ssh` or `program`) and `watch`, and never a host, a command or a key. With `probe` it asks each Computer once, all at the same time and for 5 seconds at most, with a question that starts nothing there.

### The window

- The vertical tab list is one list: rows 32 points high with the title only (the x and the age show under the pointer), one flat fill for the chosen row, and project headings that fold on a press (`Fold all projects` in the palette folds them all). Its last group is `Earlier`, closed at first, and the Sessions section is gone from the column.
- The head's first button puts the whole tab list away, and then there is no bar: the heads of the panes are the one row at the top of the window. The first of them has the room of the window's buttons, then the button that brings the list back and Sessions, and holds the lines of the bar's menu (`Browser`, `Automations`, `Customize view`, `Settings` and any button you hid) in its `...`; a new tab, the search and the files keep their keys and their lines in the menus. With `tabs_hide` = `auto` (Settings, Appearance, `Hide the tab list`) the list is a drawer that comes over the panes from the left edge, from the list button, with `F6` or with a two-finger swipe (`sidebar_swipe`), and a mark at the edge says that a tab waits for you.
- The head of the tab list has two buttons at first, the one that puts the list away and Sessions. The layout button and the eye are hidden until you open `Customize view`, and they stay in it, in the `...` menu, in the palette (`Switch to vertical tabs`, `Show only what the agents do in the tab list`) and in the View menu.
- `Customize view` (at the end of a tab's menu and of the right-click menu of the plus button, in the palette and in Settings) hides the buttons of the bar and of a pane's head that you do not use (`bar_buttons_hidden`, `pane_buttons_hidden`). The icon buttons of the frame rest in a quieter ink.
- `Back` and `Forward` go through the places you have been in (the palette, the Window menu, ⌥⌘[ and ⌥⌘]), and Settings has two quiet buttons of its own for the pages you visited. `F6` and `⇧F6` (⌥F6 in a terminal) move the keyboard from one area to the next (the tab list, Sessions, the panes, the Files panel) with a ring round it, and ⌘, pressed again closes Settings.
- ⌘-click and ⇧-click choose several tabs, and the x of a chosen tab or ⌘W closes them all. `Move tab up` and `Move tab down` (keys and palette) move a tab in the vertical list, a whole project can be dragged by its heading, and closing the tab in front shows the tab you came from.
- `autobalance_panes` keeps a tab's panes even as they open and close, `fade_inactive` fades the panes that are not in front, and `focus_follows_mouse` gives a pane the keyboard when the pointer moves over it. `focus_border_color`, `focus_border_strength` and `focus_border_animation` set the line round the pane in front, and `pane_style` (`comfortable` or `compact`) sets the height and padding of a pane's head.
- `tab_icon_colour` (`always`, `active_panes`, `active_tabs` or `never`) says when the icon of a tab shows its colour, `tabs_fill` stretches the tabs of the strip to equal widths, and `shell_icons` (`drawn` or `plain`) says what a pane with no agent wears; twelve more programs have a drawn icon. `tab_numbers` shows the number of its key on each of the first nine tabs once ⌘ has been held for 0.7 s, and is on at first; `tab_bounce` hops the icon of a tab behind when its agent ends its turn or asks, and is off at first.
- `Mute tab` and `Unmute tab` (after `Pin tab` in a tab's menu) mute one tab: a crossed bell shows on its chip or row, and it gives no banner, sound or Dock number while its dot stays.
- The eye's list can be ordered by session or with what needs you first (`Group by` in the eye's menu, `eye_group`). `activity_idle` keeps a tab for a program that runs or ended unseen, and `activity_each_process` lists a line for each busy pane of a tab; both are off at first.
- A name that you typed is never replaced by `cursio name`, `agents_name_tabs` (off at first) asks an agent to name its own tab, and `tab_title` (`shell` or `generated`) says whether a tab takes the program's own title or the running program and its folder. A program run through `sudo`, `env`, `nice`, `nohup`, `caffeinate`, `doas`, `time` or `command` is called by the command it runs.
- A tab says why its program waits: `Needs you` and then a password, an answer or a permission.
- A Project can be given one of eight colours from a row of swatches, or `No colour`, in its menu; the chip in the bar and the group in the vertical list wear it.
- A saved layout that names a missing pane, or one pane twice, loads and is mended with one quiet line (`A saved layout named a pane that was missing or in two places. It is mended.`). A state file cut short by a crash loads the tabs that were whole, a tab split very many times is saved as a shallower tree, and a second Cursio on the same data folder no longer overwrites what the first one changed.
- Each card of the overview names the Computer its session runs on (nothing for this Mac), and `h`, `j`, `k` and `l` move through the overview like the arrows. The card of a tab whose program ended says so, with `Restart`, and is not drawn as if it ran.
- The x is drawn on the tab in front as well as on the one the pointer is on, and it follows the title, 6 points from its last letter; the hover card of a tab is drawn in the look the window has now.
- The grey line of a pane's head and of a tab is the first words of the answer, not the marks of a table or a fence that came first, and a title that you asked an agent for in its own screen is shown.
- `Copy pane number` in a pane's menu and in the palette puts on the clipboard the number that `cursio ps` and `cursio whoami` print, and `Copy Version Info` in the Help menu and the palette puts one line about this build there.
- Until you choose, the window is calm: `New task` and the Board (which comes back with its number while something waits for you) are left out of the bar, and Zoom, both splits, Picture in picture and the switch between a Thread and a Terminal are left out of a pane's head. Each is a line of the `...` menu, with its key where it has one, and `Customize view` shows any of them.
- The key `⌃⌘T` switches a pane between its Thread and the agent's own screen, and so do a line of the palette and a line of the pane's `...` menu. The icon of the pane's head, `Show Thread` or `Show Terminal`, stays out of the calm head until `Customize view` turns it on.
- A tab's mark is a raised card with the program's own look: `Agent icons` in Settings, Appearance has a new choice, `Tile`, which is what you get until you choose, and `Plain`, `Brand` and `Colour` are the older looks. A tab of several panes is a stack of up to three cards, one for each pane, with the pane that has the keyboard in front and a quiet `+N` for the panes beyond three; the list of tabs and the overview show the same stack. The card that opens when you rest the pointer on a tab has a row for each pane (its name, what its agent said last, its folder and how it stands), and a press on a row brings that pane in front. When the keyboard moves to another pane the two cards swap places in 320 ms, where the window moves. In the older looks a tab of several panes is one tile and a quiet `+N`.
- Every icon of the window is drawn from one set, Hugeicons (Stroke Rounded), at one stroke weight; the few that the set lacks are drawn by hand on the same grid, and the icons of files in the Files tree and the Changes list were redrawn.
- The window writes one line for each thing that happened to it into `window.log` in Cursio's data folder: that it started, that it ended as it should, that a thread of it panicked (where, and the first words), that the Mac went to sleep and woke, and, at the next start, that the run before it never said that it ended. The file never holds a prompt, a secret or the path of one of your files, it stays under 256 KB, and `cursio doctor` says where it is.

### The first run and the update

- The welcome page lists a folder that two agents spell as `/tmp` and `/private/tmp` once, and the app and the install page say why Cursio uses the local network: it wakes a Computer and connects to one.
- `Check for Updates…` in the Cursio menu and in the palette, and the `Check now` button of the row `Look for updates` in Settings, About, ask GitHub at once and answer in one sentence that stays on the row and in one line of notice (`Cursio is up to date (VERSION)`, `VERSION is out`, `Could not reach GitHub: why`, `Updates are off`). A press is never silent, asks at most once a minute, and while an agent of the window is at work says so and does not ask.
- When a newer Cursio is out, it is downloaded in the background (`Download updates` in Settings, About, on unless you turn it off, and only while `Look for updates` is on, never while an agent of the window is at work). The dmg of the release and its checksum come from GitHub through `curl`, the file is checked against the checksum before it has its name, and it is kept in Cursio's own data folder, one version at a time. The row of the newer version says `Downloading`, `Downloaded and checked` (with `Show in Finder`) or, in one sentence, why it failed, and the list of updates and the card say the same in one word. Cursio never opens, installs or replaces itself with it.
- **Update** on an agent's row follows the tab it opened. The row says `Updating…` while the line runs and, once the line has ended, asks the agent for its version once more and says `Now on 2.1.9`, `Still on 2.1.3: it did not take` or `The version could not be read` with the reason; if you close the tab it says `The tab was closed`, and a line that has not ended after ten minutes is left with `Update did not end: look at the tab`. Return is still yours: the switch `Press Return for me when I update an agent` (`agent_update_return`, Settings, About, off) presses it for you, only in the tab it has just opened and brought to the front, on this Mac, and only for a line of plain words.
- `update_channel` (`stable` or `preview`, a row of Settings, About): `preview` reads the list of the releases and also takes a version that is marked as a pre-release. No preview release exists today. Where `check_updates` is off, nothing is asked on either channel.
- The row of an agent on the Agents page of Settings says what its update did in the same words as the list of updates (`Updating…`, `Now on` and the version, `Still on` and the version), and an update line that was typed and never run is told once, `The update line was not run`, where it was let go in silence after ten minutes. A line that ends in a shell that sends no prompt marks is seen to end when its prompt is back and the tab has gone quiet.

### The command line

- The shell of every pane has a folder of Cursio's own first on its PATH, with a `cursio` in it, so `cursio ps` works in a pane of any Cursio. The first time a Cursio that stands in `/Applications` or `~/Applications` runs, it also makes the `cursio` link on your own PATH, quietly and once; the `Command line` row in Settings and `cursio doctor` say so, and `Remove` takes the link away and Cursio never makes it again.
- `cursio notify TEXT` (with `--title`, `--pane N` and `--json`) shows a banner of the window that has the pane, with the tab's name over the words and a click that goes to the tab. A pane may send five a minute, and with no window the command ends with 3.
- `cursio actions` lists every verb of the command line and every tool of the MCP server in one list (`--json` for a script).
- `cursio -e COMMAND --close` ends the tab when the program ends well.
- `cursio completions` offers pane ids, tab ids and machine names while you type.
- `cursio run [--timeout SECONDS] [--cwd DIR] [--json] -- COMMAND` runs a command in a pane of its own, waits for it to end, prints what it wrote (the last 64 KB) and ends with its code. `--timeout` ends it and closes its pane (exit 124), `--json` gives `exit`, `output`, `truncated` and `timed_out` on one line, and a command that asks for more power than its Manager has is refused (exit 5). The MCP tool `run` does the same.
- `cursio machine list [--json] [--probe]` says the Computers that are set up, `cursio schedule check "at YYYY-MM-DD HH:MM"` says when a moment runs, and `cursio project services` lists the commands that the Services card of a project offers.

## 0.1.0-alpha.2 - 2026-10-30

### In short

- A new tab opens a Thread with the agent you used last in the project
- `Ask on the side` asks a question about a Thread without adding it to the Thread
- The one search also finds a message by the words that were said in a Thread

### Thread

- A new tab, the plus button, ⌘T and the empty window now open a Thread with the agent you used last in the project instead of a shell; New Terminal is ⌥⌘T, New Thread is ⌥⌘N, and `new_tab = "terminal"` in the config file gives ⌘T back to the Terminal.
- The agent is chosen inside the Thread (the `Agent` row of the model menu, the agent's name in the pane's head, or the line over the field of an empty Thread), and a Thread that has already begun goes on in the same pane with the new agent: the old messages stay above a `Continued with Codex` divider with a folded card of what was carried over, and ⌥ while choosing opens a new tab as before.
- In the model list of an agent that offers models of many companies (omp, OpenCode, Pi, Cursor Agent or a router), each model wears the mark of its company, and Claude Code, Codex and Gemini CLI, whose models are all of one company, show none.
- A Thread opened on an earlier session of Claude Code, Codex, omp or pi shows the last eight exchanges of the conversation at once, read from the agent's own file, and the agent's replay takes their place when it arrives.
- A turn that fails before the agent has said anything is sent again by itself, after 8, 16 and 32 seconds at most (the working line says `Retrying in 8s` and `Retry 1 of 3`, with a Stop); `Retry when the server fails` in Settings, Agents, More (`retry_failed_turns`, on by default) turns it off.
- A Thread that has been quiet for 30 minutes lets its agent's program go to save memory and shows an `Asleep` chip; your next message, or a press on the chip, brings it back in the same session, and `Let idle Threads sleep` in Settings, Agents, More (`thread_sleep`: `off`, `10m` or `30m`, the default) sets the time.
- `Ask on the side` (⌘;, the palette and the pane's menu) opens a card over a Thread where you ask a question in a read-only fork of its session, so that the question and its answer are not added to the Thread; it is there for every agent but pi and Grok.
- Typing `@` in a Thread's field also offers the project's earlier Threads (`@thread:` lists only them); the one you pick becomes a `Thread: NAME` chip and the agent gets a bounded excerpt of it, and an agent that is given Cursio's tools can read the last rows of an earlier Thread with `thread_read`.
- A Thread that did not open gets a `Continue from a summary` button (and a palette command) that starts a new session of the same agent in the same pane with a summary in the field, not sent; `Switch account` on a limit's line now does the same on the other account, where it used to repeat the failed turn.
- The card of an agent's question has an Attach button and takes a pasted picture or dropped files, at most 5 files of 10 MB for the answer, and the agent is told their paths once; a paged set of questions takes files for each question.
- When an agent is at work and has said nothing for a minute, the line under the Thread now says so (`no word from Claude Code for 1m 5s`), so a turn that has gone quiet no longer looks the same as one that is busy.
- A Thread that cannot load its session says why in plain words for each agent, and a session that omp does not have is told as that and no longer opens as an empty Thread that looks like the old one.

### Terminal

- Settings, Terminal, Cursor sets the cursor's Shape (`cursor_shape`: auto, block, rounded, bar or underline), Blink (`cursor_blink`, off by default) and Fade (`cursor_fade`, on), and the importers bring the cursor from Ghostty, Alacritty, iTerm2, Terminal and WezTerm.
- Settings, Terminal, Scrolling has `Scroll speed` (`scroll_speed`, a quarter to five times), `Smooth scrolling` (`smooth_scroll`, off by default: a trackpad moves a pane by the pixel and the notches of a wheel glide) and `Overscroll` (`overscroll`, off, only with smooth scrolling), and Option on the wheel scrolls five times as far.
- Secure Keyboard Entry (the Cursio menu, the palette and Settings, Terminal; `secure_keyboard_entry`, off by default) keeps other programs from reading what you type, and `Protect password prompts` (`auto_secure_input`, on by default) turns it on by itself while a pane waits for a password, though not inside tmux.
- A program that reports its progress with the standard escape code (`OSC 9;4`) now shows it as a bar on its pane's head and as a percent in the rail.
- `Fold or unfold long output` in the palette folds a finished block of output that is longer than two screens to its first and last eight rows with one row that says how many are left out, and copy, find and the selection still see every row.
- `Restart shell` (the pane's menu, the palette and `cursio restart`) ends a Terminal pane's shell and starts a fresh one in the same folder, place and name, with the old screen kept above a dim `Shell restarted` line; a pane that runs an agent or a command, and a Thread, are refused in words.
- `Open scrollback in editor` (the palette and the pane's menu) writes what a Terminal pane shows, with what has scrolled off, to a file and opens it in your editor, and a pane that looks into its history has a round button at its lower right that brings the live screen back.
- A program that was killed in the middle of the kitty keyboard protocol no longer leaves the next shell typing `9;5u` for Control-C: the end of each command lets go of the keyboard flags it left on.

### Sessions and the one search

- The one search also finds a message by the words that were said in a Thread (the prefix `"`, under `In Threads`) and opens that Thread at the message, lit for 2.5 seconds; `Search the words of Threads` in Settings, Agents, More (`search_threads_mb`, 0 is off) bounds the index.
- A session can carry a note of your own (`Session note` in the palette), shown on its row in Sessions and found by the one search; it is kept in a file of Cursio's own and no agent is ever told it.
- A Thread opened from the one search puts the message that was found a third of the way down the pane, and the foot of the search drops its key hints in order of worth when the card is narrow.

### Files and Changes

- A CSV or TSV file opens in the viewer as a table and a PDF as its pages, and the Files tree has an icon for each; a long name in the Files panel is cut in the middle and keeps its extension.
- In the diff of a change, `z` opens twenty more lines on each side of the piece you are reading and ⇧`z` opens every stretch whole, as far as there is room (`Show more lines` in the palette does the first), at most 600 lines open, and `cursio git diff --context N` does the same on the command line.
- The Changes panel has a picker of the Thread's turns (`Turn 3 of 7`, with arrows and a menu): an older turn shows what that turn changed, read only, and the newest shows what is changed now.
- A file in Changes can be ticked as viewed: its row goes quiet, the head says `n of m viewed`, a file that changed since it was viewed counts as not viewed again, and ⌥⌘V goes to the next file that is not viewed.
- The viewer's Open button no longer runs a `.command`, `.app`, `.pkg` or other program file when it is pressed: such a file is opened as text or shown in Finder.

### Branch and pull requests

- A pull request can look after itself with two switches of its own, both off until you turn them on: `Fix failing checks and comments` asks the Thread of the branch to mend what is red or what reviewers wrote, and `Merge when green` squash-merges it when every check has passed and nothing is open.
- The sheet that commits or opens a pull request has `Write it for me`, which asks an agent for the message, or the title and description, from what the branch adds, in a hidden session that is thrown away and left out of the agent's own list.
- `Clean up branches` (the palette and a button in the Branch view) lists the local branches that are merged or whose upstream is gone and takes the ticked ones away after a second question; one call brings them back, and `cursio git branches --gone --merged` only shows them until `--yes`.
- The dot of a pull request now follows one rule in the chip over the field, the Branch view and the Changes panel, set by the loudest thing that holds it back: a failed check is red; running checks, a conflict, a review waited for or changes asked for are waiting; a merged one is done; and a draft, a closed one, one with no checks and one whose checks are not known are a quiet grey.
- A diff is read right whatever `diff.noprefix` or `diff.mnemonicPrefix` says, Unstage all no longer ends a merge that waits for its message, and a file whose name begins with a dash can be discarded or staged.
- Switching, making a branch and pulling say that git is busy before they move anything when a lock stands, and a push that a hook or the remote declined says what it said.

### Tasks and Worktrees

- A helper that may write, started by a Manager in a folder that is a git repository, now works in a Worktree of its own (a Task on the Board with its own diff) so that two agents no longer overwrite each other; a helper that only reads shares the folder, and where no Worktree can be made it shares it too and says why in one line.
- A helper never starts with more power than its Manager has now: the limit follows the current mode of the Manager's Thread where the agent's card knows it, and a refusal names the mode.
- The cap on helpers counts only the ones at work (starting, working or waiting) and a second ceiling of four times the cap, never over 64, bounds the ones kept open; an agent that ended before it ever spoke takes no place, and both refusals say so in words.
- Under a Manager's card the Board lists its helpers that are over, the newest six, each with its agent, how it ended and how long ago and a `Bring back` button that starts it again in the session it was in; a small file remembers who started whom, so a restart does not forget the family.

### Settings

- Settings has a Keyboard page: every command is a row whose keys you record by pressing them, and add, take away or put back (a key that another command has says which and offers to take it), presets bring the keys of Ghostty, kitty or tmux after showing what would change, and `keymap_prefix` makes a prefix key and the key after it a command, as in tmux.
- A command's key can also be a modifier tapped twice (`double-cmd`, `double-alt`, `double-ctrl` or `double-shift` in `[keys]`, which the Keyboard page records when you tap it twice): the two taps are 300 ms apart at most, no command has one until you give it, and it works in Cursio's own windows only.
- Some settings can differ for one Project: the Notifications, Agents and Tools pages offer `All projects | This project: NAME` for eight of them (the default agent of a new Thread, Cursio's tools for Threads, checkpoints and five notification settings), kept under `[projects."/folder"]` in the config file, and a Project can lower Cursio's tools but not raise them.
- Cursio follows the system's Reduce transparency (it turns the window's glass off) and Increase contrast (firmer edges and dividers), and `reduce_motion = "auto"`, `"on"` or `"off"` in the config file says what to do about motion over what the system asks.
- `Keep the Mac awake` in Settings, Appearance (`keep_awake`, off by default) stops the Mac's idle sleep while any agent is working; closing the lid still sleeps it.
- The effort slider takes up to eight levels instead of six, so it now also appears for an agent whose top level stands above `max` (Codex's `ultra`), and Claude's handle is a small pixel creature with its own show at the top stop.
- A banner for an agent that waits has buttons: Open, and Allow and Deny where the ask is a short permission; `Buttons on banners` in Settings, Notifications (`notifications.banner_buttons`, on by default) turns them off.
- When a Thread stopped because the agent's limit was reached and the agent said when it resets, Cursio tells you once, when it has reset, with `Continue` and `Open`, and keeps the wait across a restart; `Tell me when a limit resets` in Settings, Notifications (`notifications.limit_reset`, on by default) turns it off.

### Agents

- In an omp Thread, `/resume`, `/model` and `/settings` open sheets of omp's own windows over the Thread (sessions to go back to, models with their facts, its settings), a session picked there opens in the same Thread, and 28 other commands of omp's screen that its protocol cannot run are held with a note instead of going to the model.
- In an omp Thread, `/history` (or Control-R in the field) lists every prompt typed in any of its sessions, newest first, to put one back in the field without sending it, and `/session`, `/usage`, `/jobs` and `/hotkeys` open small windows that say what the Thread knows of each.
- In an omp Thread, `/tree`, `/branch` and Escape twice on an empty field open one list of the session's turns, titled `Session tree` for the first and `Rewind` for the other two, and Return on a turn takes the Thread back to just before it and puts that turn's words in the field; a turn that cannot be gone back to says why and the list stays open.
- A Thread of dsh now gets Cursio's tools at an address, which its profile takes where it refused a program, and an agent that has no question tool of its own can ask you through Cursio's `ask_user_question`, as a card like any other question.
- When a helper is refused because of the cap on helpers or because it would start with more power than its Manager, the refusal is one plain sentence that names the limit and where to change it, and what goes to an agent never tells it to change a limit.

### Computers

- A Computer that does not answer says so in the pane's head, quietly, three seconds after a key that has no word back (`No answer for a few seconds`), and its chip says `No answer` with a `Retry now` button, before the 25 second cut-off.
- What you type on a Computer's pane shows at once, dim and underlined, while the link is slow, and the host's reply replaces it; `Echo at once on remote panes` in Settings, Terminal (`remote_echo`) is on by default.
- A Thread that runs on another Computer is no longer offered `Switch account` on the line of a limit, where the new account could not reach it.

### Tools, plugins and Automations

- A plugin you approved needs approving again when a program file it runs changes, not only its manifest.
- Turning a plugin on says how it builds and where it came from, and an agent in a pane can no longer build or develop a plugin that has a source.
- The address field of the browser panel searches the web for what is not an address (DuckDuckGo), a bare address of your own computer or network is opened as http and every other name as https, and the back and forward buttons of a mouse go back and forward.
- `cursio plugin new` makes a plugin that builds (Rust edition 2024, Rust 1.88 or newer), `cursio plugin list` says `build failed` for a plugin whose last build did not work and `cursio plugin doctor` names the log to read; the shell completions offer every subcommand of `cursio plugin`.

### The window

- `Park pane` (⌃⇧↓, or dropping a pane on the pile) takes a pane out of its tab and leaves its program running: it stands as a card in a pile in the corner (the six newest and a count), a click on a card, or ⌃⇧↑ to fan the pile and Up to deal one, brings it back, and the pile is kept across a restart.
- `Picture in picture` (⌃⌘P, a button in the pane's head and a line of the pane's menu; `Pop out pane` in the palette) lets a pane stand over the others in a corner of its tab, in its own frame, still running and taking keys, and the same key, `Return to split`, puts it back.
- A pane can be resized with ⌃⌘ and an arrow and moved with ⌥⇧⌘ and an arrow, and a pane carried by its head shows the half it would take, swaps places when dropped on the middle of another, and merges a tab's only pane into the tab it is dropped on.
- A right click on a pane's screen or on its head opens one menu with a small picture on each line and its key where it has one (for a Terminal pane: Copy and Ask agent when text is selected, Paste, Select all, Split right, Split down, Picture in picture, Zoom pane, `Move to…`, Find, Open scrollback in editor, Clear screen, Restart shell and Close pane), and the head's menu has all of them plus the lines that only the head has.
- Closing the last tab no longer quits Cursio: the window stays open and says `No tabs open`, with New Thread (⌘T) and New Terminal (⌥⌘T) beside it, and Quit still ends the app.
- The menu of a tab has a Color row of eight colours, Rename Tab has a key (⇧⌘R), and a tab moves along the strip with ⌃⇧, to the left and ⌃⇧. to the right.
- `Lock tabs` in the menu of a Project's name (a right click on its chip in the bar or its group in the sidebar), and `Lock project tabs` in the palette, make its tabs close like a pinned tab does, after one ask; a small padlock shows it and the lock is kept for the folder.
- A split grows the new pane out of the old one and a closed pane melts into its neighbour in about 0.2 seconds, and a pane whose agent finished out of sight wears a ring in its dot's colour until you come to it (neither moves with reduced motion).
- ⌘1 to ⌘9 select a tab on a French AZERTY keyboard without Shift.
- The pulse, the turning ring and the grid of dots that show an agent at work are drawn 24, 24 and 12 times a second on a timer instead of at every refresh of the display (a test window measured 60 or 120 frames a second before and 23.5 and 11.5 after).
- A window with many tabs no longer lets its tab strip flicker between showing and hiding the list of all tabs when the width is a few points short for both; the strip decides once, from the room without the list, and a window that is at rest asks for no more frames.

### The first run and the update

- The first start after an update to a newer version shows one card that says `Cursio updated to` and the version, with `What's new`, which opens that version's page in the browser, and `Close`; `Release Notes` in the Help menu and the palette opens the same page at any time.
- `Continue` on the first screen puts the adapters of Claude Code, Codex and pi on your Mac in the background, and a Thread started before that says `Getting Claude Code ready (first time only)` with the seconds that have gone by, instead of looking stuck.

### The command line

- `cursio .`, `cursio PATH`, `cursio open` and a `cursio` typed alone in a terminal open a folder as a new tab with a Terminal in it, or show a file in the viewer, in the window of this Mac and start Cursio when it is not running, and `cursio -e COMMAND` runs the command in a new tab in the folder you are in, named by the command, with `--wait` to end with its exit code.
- A `Command line` row in Settings and a palette command put the `cursio` command on your PATH, and `Open in Cursio` appears in the Services menu of Finder for a folder.
- `cursio git` can wait for the checks of a pull request (`checks --wait`, with `--timeout SECONDS`, ending at once when a check fails), show more lines around a change (`diff --context N`) and clean up branches (`branches --gone --merged`, a dry run until `--yes`, and `restore`).
- Every `cursio` command answers `--help`, says in words when no server answers, ends quietly on a closed pipe, refuses an option it does not have, and prints `--json` with one set of keys.
- `cursio restart PANE` restarts a pane's shell, and `cursio adapters` lists and puts on this Mac the adapters of Claude Code, Codex and pi.
- `cursio agent list` asks every agent at the same time, so nine agents that each take 0.3 s answer in about 0.4 s, and in 0.04 s when it was asked a moment before.
- A file, a folder or a program that cannot be opened is told in words (`no such file`, `permission denied`) and never as `(os error 2)`; the same words stand in the plugin, hook, worktree and Computer commands.
- When the network is down the commands that talk to GitHub say that GitHub could not be reached, and the loop that watches a pull request waits for the connection to come back instead of giving up; `cursio checkpoint` says what it did in plain words for each of its verbs, with the same exit codes.

## 0.1.0-alpha.1 - 2026-10-26

- Claude Code, Codex, Gemini CLI, Cursor Agent, OpenCode, omp and other agents run side by side in one window, each in a pane of its own, and a tab says whether its agent is working, needs you, failed or is done.
- Show All Tabs (⇧⌘\) puts every tab on one screen as a live miniature, in four views: Board, List, Grid and Timeline; ⌘J goes to the next pane that needs you, and Cursio speaks up through the system when the window is behind another app.
- A pane is a Terminal or a Thread: the same agent drawn as messages and rows of what it read, edited and ran, with its questions as cards and, at the end of a turn, the files it changed with Review, Undo all and Keep all.
- A Task is a git Worktree with an agent started in it, a Manager can start helpers, and the Board lays the tabs out in the columns Needs you, Running, Review and Done.
- Sessions, at the left (⇧⌘S), lists the sessions that agents had in the project; Files and Changes, at the right (⌘B), show the project's files and what has changed in them, including a Branch view with its pull request, checks and one button.
- Programs keep running when the window is closed, because a session server holds them, and a Computer reached over plain `ssh` can be in the same window and comes back by itself when the connection drops.
- An Automation starts an agent or a command on a time or an event, such as `every 30m`, `daily 09:00` or `on agent_done`.
- A command line drives it all: `cursio ps`, `send`, `read`, `wait` and `answer` for panes and agents, `cursio git`, `cursio worktree` and `cursio checkpoint`, and `cursio mcp` gives agents Cursio's panes and browser as tools.
- The first screen sets up each agent (a dot says whether it is ready, has to sign in or is not installed), Settings holds the rest, and `cursio import` brings a look from Ghostty, WezTerm, iTerm2, Alacritty or Terminal.
- Keys that work from anywhere: ⌃⌥C shows or hides Cursio, ⌃⌥V is dictation, ⌃⌥P points at the screen, ⌃⌥Q is a quick-entry bar and ⌃⌥I opens the card of the agent that wants you most.
- Once a day Cursio asks which versions of itself and of the agents are the newest and shows a mark when one is out; it installs nothing by itself, and `cursio doctor` and `cursio report` say what is set up and write a file you can send with a bug report.
