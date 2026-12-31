# Changelog

Cursio is in alpha, so a version can change how something works. These notes list what a person gets in each version, in the words of the window; what only the code can see is left out. Each version after the first begins with `In short`, a few lines that the card of an update in the window shows to a person who comes from an earlier version.

## 0.1.0-alpha.15 - 2026-12-31

### In short

- Bots gain memory, Rooms, channels, templates, direct file editing and SSH Computers
- Voice and screen sharing add a floating HUD, resident speech and faster interruption
- Files opens as a clean opaque sheet with adaptive preview and dock resize
- Antigravity shows Gemini and Other models limits separately with pace and reset

### Bots and Rooms

- Bots carry `SOUL.md` persona notes through Threads, Rooms and compaction, with approval-only memory drafts, memory pinning, standing-rule editing, parallel task limits and scoped `Stop all`
- Multi-bot Rooms share the Thread composer margins, multiline input, attachments, dictation, `@file` mentions, `/` commands, follow-up queue, inline approvals, per-speaker Stop and `/compact`
- Bot creation offers 23 templates, portable package export and import with catalog skill installation, per-bot MCP connectors with collision and header diagnostics, authenticated Webhook ingress and reviewed callbacks, opt-in small-model assistance for Look Around and Auto-Memory, and external channel inbox controls for Telegram, Slack, Discord, GitHub and Linear
- Bot Threads stay in a stable order with Home routing, agent and model markers, full row menus on every Thread, direct file editing and creation in Bot Files, horizontal `Bots` menu parity, and five avatar styles including Mono dark and high-contrast Matrix
- Personal bots can target a configured SSH Computer with verified remote launch, targeted reconnect recovery, scoped remote folder checks and versioned `SOUL.md` conflict handling

### Voice and screen sharing

- Screen sharing adds a floating control HUD with action highlights, trail, one-click `Share & Talk`, global shortcut support, strict risk-block enforcement, Chromium and Electron accessibility wake, hover continuity, safer gesture interruption and HWND-isolated Windows Graphics Capture on Windows
- Voice adds a resident on-device transcription helper on Mac, faster verified speaker barge-in, non-muting stop controls in hands-free mode, warm Piper speech reuse across sentences on Mac, and verified WASAPI acoustic echo cancellation checks on Windows
- Windows builds recover locked plugin copy retries and DPI-accurate picture cropping, and align visual scroll units and passive overlay exclusion

### The window

- Floating Files uses a solid sheet surface with a single header row, adaptive compact or two-column preview, notice clearance and dock drag-resize for both regular and bot Files
- Antigravity tracks Gemini and Other models quotas independently in the plan card, ring and sidebar
- The sidebar footer restores separate update icons, and tab and sidebar header hover states align

## 0.1.0-alpha.14 - 2026-12-15

### In short

- Calls, plan limits and agent updates are told in plain words on every agent's rows
- A window no longer waits on a home, a shell, a disk or a folder that does not answer
- Settings give each agent one card, and every typed line is one form
- Double-press the head of a pane to zoom it, and the Files panel's head to fill the window

### Agents

- Every agent: a failed call says it was attempted, a lost one says `Outcome unknown`, a call that waits for approval says so on its row, and a failed computer-use call is not called used
- Every agent: plan limits are kept at hand and asked for in time, a plan window says when it will be full at its pace, and a press on the sign of Cursor Agent's plan says what it starts
- Every agent: calls between agents are told in one voice on the rail, the Board and the Thread, and the row of a call to another agent shows the agent
- Every agent: the model and how much it thinks show in one compact chip, the mode is in the model menu, and the model, effort and mode menu opens from the palette
- Every agent: a session that is opening, or a start that runs on a far Computer, can be left with `Stop waiting`, a stalled turn can be tried again, and the Thread can return to the agent's own session
- Every agent: `/ask` is offered only for an agent whose mode is named Ask
- Every agent: an agent's adapter is fetched once, in the background, when the agent is put on, and the next Thread of Hermes Agent has its adapter held ahead
- Updates page: every state of an agent's update shows, an update that changed nothing is said and not offered again, `Copy details` on a failed one says `Copied`, and old versions are removed with a line on why some stayed
- Two copies of an agent: the window says which one runs and which only stands, and reads the versions again once the shell says which copy it runs
- Claude Code: the rows of `ToolSearch` and `Monitor` show what they were given, and three more credit refusals count as limits of the plan
- Codex: `Shift+Tab` walks Default and Plan in a Thread
- Cursor Agent: its rows use the words of its updated program
- omp: an eval cell and a command worded by intent show their code, a long call is read without copying all of it, and the settings list takes `Home`, `End` and the page keys
- pi: its own screen shows the commands run when a session is opened, and a session that is opened again shows its thoughts and the compactions pi made
- Gemini CLI: the arrow up brings back earlier prompts in a Thread, and the topic of a turn is the row, not its tool call
- Hermes Agent: its skills are offered in the `/` menu of a Thread, a search that found nothing prints no line in its row, and a session is reopened without searching the PATH at each call
- OpenCode: a Thread of OpenCode 2 keeps the model of its tab, and its own screen begins with the session alone unless the program is 1.x
- OpenCode and pi: a typed `!` line is held to the way the other agents have

### Thread

- The context ring holds its last good reading while an agent works, is not drawn for a window the agent never counted, no longer wraps a huge count to nothing, and calms only where motion is shown
- A Thread follows its end while the way back to the latest glides, and a reader keeps their place when a card or a waiting message arrives and when the box of a running command opens
- The window stays quick while a long Thread with big answers loads, and a search of the words of Threads does not pause on a common beginning
- A pasted picture is called by its name and not the hash of its file, dropped file names are quoted so that fish and zsh read them as typed, and the line about hidden characters on the paste card is in plain words
- The pinned message and the context tray are calm cards, the card of an automation says who asks and what each answer did, `Always allow` names its scope even in a narrow card, and a permission card keeps the file at the end of a long path
- A key that does nothing says why: `Command-/` over a Thread with no model menu, the thinking, mode and edit keys, a link that does not open, and a message too long to send
- `Escape` puts away one thing at a time, with the agent's stop last, and a typed Return does not answer a card that comes up under it
- `Stop the agent` is in the palette and the Edit menu and reaches the Thread beside a Terminal

### The window

- A pane zooms on a double press on its head, and the Files panel fills the window on a double press on its head and goes back on `Escape`
- Quitting and closing: one question names the sessions and the program in the quick terminal, the card of an update asks before a restart ends a quick terminal program, and each press-twice question is in plain words
- Settings: each agent has one card with its accounts and plan, every typed line is one form, Customize shows the list and the open thing side by side, and the Russian words are shorter so that no name or hint is cut
- The palette finds profiles and the accounts page by login, logout and sign in, tidies the window with nothing open, has rows to resume at the limit reset and to compact context, keeps `Float pane` and `New floating pane` listed with a reason where a press would do nothing, and finds names typed on the other keyboard layout in more lists
- The keyboard goes back to the previous pane when a pane closes and stays in place when the panes of a helper or a Computer arrive
- Hovered rows, tabs and menu choices draw in one quiet fill, faint text on the picked tab stays readable in light looks, and the thinking bars are wider
- A pane that cannot float is greyed with the whole reason, in the menu and by key, and a head shows only what a pane's name leaves out of its folder
- Before a Worktree is archived the window says which git-ignored files go with it
- A Manager's finished helpers are told as one notice, and a pointed Board card lights by its own tone

### The Browser

- A page that failed says why in one plain sentence, a page's script no longer opens a tab nobody asked for, and a blocked window or an address that leaves the web is said
- The address field says plainly why it refuses a line, the refusal of a link scheme opens with the Browser, and `Back`, `Forward` and `Reload` dim when the page has nowhere to go

### Computers

- An ssh question says that `Esc` puts it away and ssh keeps waiting; the computer comes first when a reconnect fails, and `Retry` on a failed Cursio download fetches the file again
- `Update` and `Install` on a computer name Cursio, a picture or a file that cannot go to another Computer says why, and an update that a server never answered is told

### Speed

- Presses, Thread frames, the lists of agents and Settings, the account of a project, the kind of Cursor Agent and a port opened in the Browser no longer wait on a home, a shell, a state folder or a folder of PATH that does not answer; what the window needs is kept from the last answer

## 0.1.0-alpha.13 - 2026-12-13

### In short

- Commands that agents ran show what they printed, and agents come back with last messages
- A folder or a disk that does not answer no longer holds a click, Settings or Sessions
- Settings are plainer: one `Update automatically` choice, shorter names, screen reader pages
- Find counts every place in an answer, `Copy as Markdown` is new, and a long message folds

### Agents

- Antigravity, Claude Code, Cursor Agent, Devin, Droid, Gemini CLI, Grok, Hermes Agent, OpenCode, omp, pi and dsh: the row of a command or a read shows what it printed and how it ended, with none of the agent's own header, wrapper, tags, line numbers, key hint or notices
- Codex, Droid, Gemini CLI and Hermes Agent: a Thread that is opened again shows what its commands printed, the calls of Gemini CLI from its own chat file and the lines of a Hermes Agent write, where the live Thread showed them and the loaded one did not; a failed Hermes Agent turn is told as a failure and not as an answer
- Every agent: a refused change is named by the words of the menu and not by the agent's ids, a call of a kind Cursio does not know gets the row of a tool of a server, a helper that was stopped reads differently from one that finished, and a helper that has been quiet for ten minutes says so
- Every agent: an exit by a signal says what the signal was, a first install that has brought nothing for a minute is said, and the size of a first fetch is said once, with `Stop` kept in its place
- Every agent: one sign of three dots, turning in step, tells work in the tabs, heads, rail and Board
- Agents page: agents that only the login shell, nix, MacPorts or a version manager knows are found; an agent shows `Found` for a program that has only been seen, `Installed` once it ran, and why it cannot run when it cannot; agents that are not installed and were not asked for fold away
- Agents page: each agent has an `Opens as` choice, a Thread or its Terminal, and a quiet second action on the tile of a new tab opens the other form once; `After a restart` says how it comes back: as it was started, without extra power, or its session alone
- Agents page: `Bring in agents`, under `More`, lists what Cursio would write for each agent and where, writes nothing before you press, and `Take Cursio out of my agents` says where each agent keeps what comes out; both are in the palette
- Devin and Droid: each mode says what it does, and Droid's modes are offered on its page
- Devin and Gemini CLI: `/mcp` and `/logout` of Devin and `/extensions` and `/memory` of Gemini CLI run in the Thread, and the Thread says that Devin is signed out after `/logout`
- Hermes Agent and Devin: an idle Thread sleeps and wakes by loading, as the others do
- Hermes Agent: a refused turn says why in plain words, and the line of a slow start is one short sentence
- pi: a Thread can branch from a chosen message, and a message that pi does not list or a branch that pi cancels is refused in plain words
- Cursor Agent: the last messages of a Thread show while it loads
- OpenCode: a refusal at the free limit is said in the sentence of its provider
- dsh: the preview of a session shows when each message was said

### Thread

- Find counts each place that says the words, not each row, lights the place that is looked at more strongly, lights the words where they stand in an answer, and keeps the find bar in view over a long draft
- `Copy` gives the words as the window shows them, `Copy as Markdown` is new, and the row of a command offers `Copy output`
- A drag selects the lines of a block of code, `Command-A` in a Thread takes the answer that was clicked, and a drag in a text field snaps to whole letters
- A message of 100 KB or more that comes into the field other than by a paste folds into a `Pasted text` chip, and the field stays quick
- Diff hunks say `Keep` and `Undo`, a control that waits says why in a tip, `Undo` says why it is off for a turn when the disk could not keep its files, and a new file that git knows only by name is deleted when it is discarded
- The review counts files, not cards, and drops a card that has been emptied
- One calm page shows while a Thread opens: the bars and one dim line after 400 ms, so a quick open shows nothing, and the seconds and the ways out come together at 30 seconds
- A folder or a disk that does not answer no longer holds the file chips of a message, the frame of a picture, the project menu, the lists of recent paths, `Back` and `Forward`, the file search, Settings, a click, the Sessions list or the project of every pane
- Long Threads: each key, piece and idle wake does less work, rows far from the screen let go of what they made, long outputs draw in place, and the page stays still while a long answer comes into view
- Saved panes, unsent words and stopped commands come back right in a Thread, and its messages stay on screen while its agent wakes
- Sheets draw over the cards at the foot of a Thread, and choices show as a line or one list by their words, not as ragged chips
- Direction marks no longer turn an answer or a file name round, and a line break or a tab in a file name shows as a return or a tab sign

### The window

- Settings: `Update automatically` is one choice, `Off`, `Look`, `Download` or `Install`, where there were three switches; `Reset window sizes` and `Forget saved answers` are on the Diagnostics page; a failed setting shows under the head of its page; every fold is called `Advanced`
- Settings: the pages of Agents, Tools, Projects, Plugins, Keyboard, Appearance and Terminal are plainer, with shorter names and hints, and eight little-used rows left the Terminal page
- Settings and Customize tell a screen reader what they are, and the arrows, `Home` and `End` walk the rows of Customize
- Updates: Cursio reaches GitHub through the computer's proxy, says `No network` when it cannot find GitHub and `Not checked` when GitHub refuses the look, and says how a look failed
- Terminal: the cursor can glide from cell to cell, `Tab menu` is now `Completion menu`, a flood of bells no longer freezes the window, the program of a closed tab is read slowly so a flood stops costing a core, and the history of a wide pane is capped by its memory
- Every command has the same name in the menus, the palette and the keys, every menu line has a picture, `Move to` is one list, and port forwards can be closed and kept from the palette
- Closing: the cross, the tab menu and `Close pane` say what a close does to the work in that tab, and work that runs asks once: stop it, keep it going for a while, or cancel
- Sessions: a `Past sessions` line stands between the last tab of a project and its first past session, past sessions carry a clock, the filter finds sessions of other projects, and an empty list says so in one line
- A pane of a Computer that cannot be reached names the Computer first in its head and says what to do when the connection ends with no word
- The files panel has a `Fill` button in its head, the plate of the rail is softer on light looks, and the rows of lists, switches, menus and buttons light the same way

## 0.1.0-alpha.12 - 2026-12-12

### In short

- Settings are short pages, one line to a setting, with one search and an Updates page
- Every agent's plan is one card, and an agent that cannot start says what to do next
- Files that agents write, patch or delete show their lines, and Undo puts them back
- Long Threads stay quick, and tabs and Threads come back after a crash

### Agents

- Every agent: the plan comes as one card with the same buttons, and a Thread that cannot start names the agent and the next step, says when the agent is too old for the way Cursio starts it, and has `Copy details`
- Every agent: `Stop` always ends a turn or a start, a silence that goes on is told after a while, and a Thread that waits says how long it has waited and how to leave the wait
- Every agent: Cursio offers to install Node.js when an agent needs it and it is missing, and a first download that is still going after a minute is said
- Claude Code: a first prompt waits while its box asks `Enter to confirm`, and a turn stays open while its adapter says it is working
- Codex: a pane starts without waiting on a slow login shell, and session titles and file links hold beside East Asian text
- Gemini CLI: its last words show early with what is starting, a personal Google account that Google refuses no longer asks you to sign in again, the card says why it is still signed out after its own screen, and side questions are offered
- Grok: a Thread starts on its own agent even when leader mode is on
- Hermes Agent: a signed-out agent shows as a sign-in with its own line, a helper stays at work after a `Stop` and the Thread says so, a slow start says what it waits for after five seconds, and the change you approved shows on its write rows
- OpenCode: a start with no model to use says so and offers `Sign in`
- pi: a Thread can ask several questions at once, ask on the side in a read-only pi, and fork a pi session
- omp: its background jobs show as rows, and Grok and omp show their limits
- dsh, Grok, Droid, Devin and Antigravity: the last messages of a session show while its Thread loads back

### Thread

- Files that agents write, patch or delete show their lines on the changes card: a file written whole shows the lines that differ, a patch that moves a file tells it under its new name, two far-apart edits of a long file are two edits, and a failed edit leaves no lines
- `Reject` takes away a file that a whole write created, an undo refuses to put back a change from a line that was cut short and says which files it leaves outside the project, and every chip that was taken off comes back, one `Undo` for each
- Find reads `^` and `$` as the start and end of each line and stays cheap in long Threads, and `Copy` gives the words as the window shows them
- A streamed answer comes at a steady pace, and a message you send goes to the top of the Thread without jumps
- Links in an answer open in more cases: files with a line, `~/name`, files with a space, a `#` or `%20` in the name, files under `[id]` and `(group)` route folders, a Ruby backtrace, and macOS screenshots named in the words
- Long Threads stay quick: a Thread forgets the cards it has not drawn for ten minutes, and the message box stays quick in big projects
- A Thread that did not open says why, whether it is a disk, a folder, git or the server, and offers `Try again`
- A message sent into a stopped turn goes back to the field, a `Stop` gives back each waiting message once, and unsent words stay when a closed Thread is opened again
- Wide tables in the Thread keep whole, with soft edges, and clear of the swipe

### The window

- Settings: the pages are short, one line to a setting, with one search; Agents, Accounts, Customize, Tools, Projects, Computers, Automations, Plugins, About, Diagnostics and Permissions are calmer
- Updates is a page of its own in Settings: it says each update fact once and shows every state, and the session server is updated in place
- Tabs and Threads come back after a crash, a kill or a power cut
- Old versions of the agents' adapters are removed, and Storage shows them
- The app icon you choose shows in Finder and Launchpad, not only in the Dock
- A double click takes a whole Greek, Hebrew, Arabic or Armenian word, and the keys of Ukrainian and Belarusian letters work with Control
- Terminal: programs are told when the colours turn dark or light, `Close other tabs` and `Close tabs to the right` show only when they act, a new tab can go to a folder, and Option characters work under the kitty keyboard
- Notices fade out where they stood, and the wash of the pointer on rows, chips and buttons is easier on the eye

## 0.1.0-alpha.11 - 2026-12-09

### In short

- Long Threads and streaming answers draw more smoothly
- Codex shows a command's output in its row, and its helpers end as done
- Gemini CLI's plan comes as a card that asks you to approve it
- `End all panes` ends a server that is stuck, and says when it stays

### Agents

- Codex: the row of a command shows the output that the command printed, as it is printed, and Cursio tells Codex that the Thread takes command output that way
- Codex: a helper that answered and was closed ends its card as done, where it read as stopped
- Gemini CLI: the plan that its plan mode writes is the card that asks you to approve it, taken from the file that the session wrote last, and the title of the card names no path; a card whose file no call of the session wrote stays as it was
- Gemini CLI: a command run in the background ends when its process goes away, and no update is offered for a version that is known not to work
- Hermes Agent: a command put in the background has its row stopped when your next turn begins, and the Thread says that the command is not known to run; the first turn says how to find Cursio's tools and which one starts another agent, so a helper that you ask for shows as a helper
- Hermes Agent and Antigravity: while `/compress` or `/compact` runs, the Thread shows its live line for as long as the command takes and ends with one note, `Context compacted`, with the amount where the agent says one; a command that you stop says nothing of the kind
- Antigravity: the card says what a slow start waits for
- Droid, Antigravity, Gemini CLI and Grok: a Thread of theirs that was put to sleep is loaded again when it wakes, and the agent keeps what its first turn was given
- A start of the window removes old adapter versions for every agent

### Thread

- Long Threads and streaming answers draw more smoothly: a turn with thousands of changed files no longer has them read again in every frame, and blocks of an answer that arrive in one frame ease in together, where the upper one came at once
- A Thread on another computer says when nothing was put back: going back to a message, or sending an edited one, leaves the files as the agent changed them, and the Thread keeps a line that says so
- The card of a Computer that cannot be reached shows what to do first; a changed host key used to fill it with ssh's own lines, so the advice was out of sight

### The window

- `End all panes` ends every program that the server runs in three steps (hang-up, terminate, kill) and the server exits within a fixed time, whatever stalls; the window asks again over a new connection when the first ask is not heard, and stays open with a message in About when the server did not end, where it quit as if it had
- After an update the Server line in Settings reads `Another version` and says on hover that your panes are kept, and the row in About names this window's version and says that ending all panes and opening Cursio again starts a server of this version
- The first screen keeps the legend of its dots in view beside the switch
- Leftovers stop growing: a copy of a folder that holds no checkpoint and that nothing has written to for a day is taken away, at the start and every six hours, the compile cache of the adapters is held to its size, and the agents' browser keeps at most 50 MiB of the pages it loaded

## 0.1.0-alpha.10 - 2026-12-09

### In short

- The first screen names its dots: a mark for each agent, one switch and Continue
- An agent can ask for an Automation, and a GitHub pull request can start one
- Background helpers of Droid, dsh, Hermes Agent and Antigravity stay at work in the Thread
- Claude Code and Codex are offered only where their own program is installed

### Agents

- Claude Code and Codex are listed as installed or ready only where their own program is: a bundled adapter no longer makes an agent look installed or ready, the menus, the palette, the Agents page and the first screen follow the agent's own program, and no adapter is fetched for an agent that is not on the Mac; an older version of an agent's adapter is removed once a newer one runs, where it used to stay on the disk
- A first start in a new home can take minutes: dsh and Hermes Agent are waited for past the usual time while they print or say they are preparing, for a quarter of an hour at most; their start counts its seconds from the first one, where every other agent's start shows nothing for six seconds; a slow start says what the agent printed last, and a signed-out dsh is told to sign in
- dsh: a helper that runs in the background stays at work in the list of helpers, and its parent is no longer called done while it works, until the agent lists its agents, a wait ends or the turns close it; `Stop` ends the turn and not the helper, a note under it says that the helper goes on and who ends it, and the end of the next turn that goes well closes its row as stopped
- dsh over its SDK (`[agent_route]`, `dsh = "sdk"`): a note says what woke the agent (a settled subagent, a job or a message), a `Stop` ends its helpers with the process, and the Thread says that dsh starts again after a `Stop` and that what you type waits until it is open
- A dsh with no key for its model route is told as `dsh is not signed in` on its terminal screen, in the rail and in the footer, as its Thread already did, and a tool's own words about a missing API key are no longer taken for an agent that is not signed in
- Droid: a helper that runs in the background shows as a helper at work and its card ends with its report, a command it ran in the background is no longer shown as stopped when its turn ends or you press `Stop` and its row ends when the command's process is gone, and a side question (`Ask on the side`) is answered in its spec mode, which only reads
- Hermes Agent and Antigravity: a command put in the background shows as a helper at work, even past the turn that began it; the row of Antigravity ends with the command, and the row of Hermes Agent stands until your next turn closes it, because Hermes says nothing of its end
- Hermes Agent and Droid show the agent's own line under each mode, and `Shift+Tab` skips full access there too; Hermes Agent's default mode wears the plain dot and not the lock, because it asks before edits only, and Accept Edits and Don't Ask wear the pencil
- omp: a deck of yes/no cards is one question row for each card, and a card you skip is left out of the answer; the words half typed in omp's own box reach the Thread in all eight shapes that box can be drawn in, and `cursio agent explain` finds its prompt in each; and what omp says after a helper has ended shows as a turn of its own
- Claude Code: `Escape` in the agent's own screen ends the pane's turn from version 2.1.335 on, and a start that the agent refuses for an invalid settings file ends at once with the agent's own sentence naming the file, the key and the fix, and no longer asks again with fewer tool servers
- Codex: a Guardian Review that approves a command has no row under it in the Thread, and none while its verdict is awaited; a review with any other verdict still has one
- OpenCode: its terminal manager is no longer listed as a program that a command left running, so a Thread can sleep once the command has ended
- Gemini CLI, Grok and Droid: a command whose permission you refused is shown as stopped and not as broken, and counts as no failure, in a Thread that is loaded again too
- A Gemini CLI from 0.66.0 to 0.72.1 runs no hooks over ACP: the Agents page says that a Thread works as usual without them and that only the agent's own screen reports through hooks, and where the newest version that the check found has the same fault, the row stands as an agent that works, with no `Update` and no `Needs an update`, and says `The newest, 0.72.1, has this too, so an update does not help until a newer one is checked`
- Grok's sign-in says to open the page and confirm the code, and Hermes Agent and Devin keep the name the agent gives after a first turn that was stopped or failed
- Mended: `Send now` on a Thread of Codex works again (Codex's adapter starts a short-lived thread beside the chat to write its title, the window took it for the chat's own, and the message was refused with `no active turn to steer` and came back to wait); omp's question with ticks is one card and no longer a new card for each tick (omp 19.0 puts the number of ticked rows in front of its question); a Thread of Hermes Agent that is closed while a turn is at work says its `Stop` first and waits a moment, so the command that the turn started ends with it; an approval mode that you pick in omp while the last pick is being written stays on its chip when that write is refused; and the answer of a Cursor Agent helper loses only the closing blocks that the program adds to it, not the helper's own words that quote them

### Automations

- An agent can ask for an Automation with `cursio automation add`, `edit` or `remove`, or with three tools of `cursio mcp`: nothing is saved until you say yes on a card (`Not now` is the row that `Enter` takes), it can start no more than the agent may start itself, and an Automation that a run began never makes another
- `on github pr_opened` (a pull request is opened), `on github review_requested` (a review is asked of you) and `on github checks_failed` (the checks of one of your own pull requests fail) start an Automation: Cursio asks the `gh` you are signed in with, in the entry's project, about once a minute, and calls no GitHub address itself, reads no token and opens no port; each new pull request starts one run and the agent is told its number and what happened, and nothing that a person wrote on GitHub; a pull request that was open before is no news, and a `gh` that cannot answer is said once in the history
- An Automation is switched off after three failed runs in a row and its card says so; a check line (`only_if`) can run first before a run that starts by itself, and when it prints nothing the agent is not woken and the run is told as `Quiet`; the form takes the check and a line of what the Automation is for (`about`), the palette opens it with `New standing agent`, and each run ends in one word, `Said`, `Quiet`, `Failed`, `Missed` or `Skipped`, with `Quiet` in grey
- `Talk to NAME` stands over the limits in the tab list for each Automation that starts an agent, at most three, in the order of the file: a press brings forward the newest Thread that a run of it began and that is still open, and with none starts a new Thread of the agent in the folder the Automation works in
- A Thread that an Automation started says so in one muted line under its field (`Started on its time`, `Started by pull request #12 being opened`), and the Board's `Needs you` column can be filtered to one Automation under `From`

### Thread

- `Needs you` lists what waited longest first among what stands alike, and a finish that nobody looked at counts as seen after a day; a finished helper no longer moves a working Manager out of its place; a waiting helper is answered from its row with `Deny`, `Allow once` or a choice, and what asks for more than a press is still answered in the Thread's own card
- A Thread whose agent holds a wakeup or a repeating loop wears the quiet moon in the tab lists, the rail and the palette, and says `Idle until next run`
- A start that finds every place for helpers taken waits for one, in the order the starts asked, and says how many starts are before it; a start whose owner is gone drops out of the line, and a `cursio pane split --run` waits the same way
- When an agent's servers cannot be reached, the Thread says in one plain sentence what happened and whose side it is, with the servers named for an agent whose own program talks to one company's servers (`Cursio cannot reach Claude’s servers from this network`); omp, pi, OpenCode, dsh and Hermes Agent, which talk to any provider you name, keep the general line
- `Resume Thread` and `Try again` work as soon as the agent has ended, and no longer say that something else is running in the pane while the Thread's own program is still on its way out
- Mended: the tray of programs left running stays under the card of a failed turn; a draft that is put aside keeps its chips; `Clear` and `Stop all` in the list of helpers follow the helpers they name, so a helper that works again is listed when it ends and `Stop all` never confirms for helpers that began after you were asked; and a closed Thread no longer holds on to its field, with its words and history, in the window

### The window

- The first screen is a mark and a dot for each agent (green where the agent's program is on your Mac, amber where it said it has to sign in, grey where it is not installed, and the same in words when the pointer rests on the mark), one dim line under the marks that names the dots, each colour once and only the colours that stand (`Ready or found`, `Needs sign-in`, `Not installed`, and `Setup failed` after a refusal; none while the programs are still asked), one sentence that is also the words of its one switch, `Set up my agents so Cursio can tell me when one needs me`, and `Continue`; it has no links, text blocks or sign-in buttons, `What exactly?`, the line about what macOS may ask and the card of your own keys are gone from it, you sign in to an agent in its own Thread, and `Esc` goes to the first tab and sets nothing up
- On the first screen a reason that several agents share is one red line, with up to three agents named and more counted (`13 agents could not be set up` and then the reason), and a refusal ends with `Continue tries again, then goes on.`; the line for no agent found is `No agent found on this Mac. Settings, Agents shows how to install one.`, and the line for agents that have to sign in names every one of them (`Claude Code needs sign-in. You can sign in from Settings, Agents.`)
- The switch, the sentence and `Continue` of the first screen stay in view while only the marks scroll, the marks stand in even rows, `Tab` and `Shift+Tab` walk the screen and the switch flips once, and the line that says why `Continue` was refused is scrolled into view
- Menus are one clean layer with one edge, and an open chip is told by its fill alone, with no lighter line along its top; the project menu has no line over its button and no second edge inside it, it stands as wide as the list under it, and the Sessions card has the same flat filter row
- Capsules, tab chips, the project chip and the `Update` chip share one height along the top and at the foot, a capsule's shadow is no longer cut at its own edge, and at the foot the shadow falls toward the panes and the open tab's lift turns over
- The menu button of the bar wears a small number for the buttons that the bar has no room for, a person's own hiding not counted, and its tooltip says `More: the bar has no room for all its buttons`
- `Move pane to tab...` lists the window's other tabs, and a name typed there that no tab has makes a new tab for the pane; `Change cursor blink interval...` asks for the time in milliseconds in the palette and no longer opens Settings
- The update card says that Cursio starts the new build by itself when you are away and nothing is running or waiting for you, and that `Later` holds that back until you open Cursio again, where `Later` used to put only the card away (`Update` and `Install update when idle` are not held); with `Install updates automatically` off it keeps its old sentence, and the `Download updates` row of `About` says that Cursio restarts by itself only through `Install updates automatically`, which is on until you turn it off
- Mended: a floating pane's grip follows the pointer into the pane and lets go where the button comes up; the tab strip no longer flickers, with its list of all tabs coming and going, when all its tabs fit or while its last tab closes; a text field that is closed with the keyboard in it no longer stays the window's place of the keyboard; a folder on a mount that does not answer no longer holds the window while the palette's list of paths or a crumb of the file viewer reads it; and a pane with no folder keeps its agent when it is brought back

### The command line

- `cursio pane equalize` gives the splits of a tab even shares, `pane park` puts a pane aside and keeps it running, `pane float` floats it or sets it back, and `pane focus` takes `--next`, `--previous`, `--left`, `--right`, `--up` or `--down`; `cursio tab move` moves a tab a place along the row, `tab pin` and `tab unpin` pin it, and `tab reopen` brings back the tab that was closed last; each arranging command takes `--json`
- An agent can equalize, park and float panes and move, pin and unpin tabs through six more tools of `cursio mcp`, and a window that is older than its server says so and asks for a restart instead of ignoring the new commands
- `cursio events` also tells renames, new parents, Manager marks and new tabs, and a listener that falls behind is told how many events it missed
- Usage lines and tab completion name `cursio worktree --cow` and `--no-cow` and `cursio screen --out`

## 0.1.0-alpha.9 - 2026-12-08

### In short

- A Thread lists an agent's subagents in one list, each with a view of its words
- A closed tab keeps its programs for ten minutes, and `Reopen Closed Tab` brings them back
- The tab search is a tree of Projects, tabs and panes, and `Go to a pane` finds any pane
- A downloaded update installs by itself, but only when nothing is running

### Updates and install

- The disk image is a plain drag: `Cursio.app`, an arrow and a link to Applications; the app no longer copies itself out of the image, and the `Installing Cursio` window is gone
- `Install updates automatically` is on unless you turn it off: a downloaded update is put in place only when the window cannot be seen, no turn is running, no question or command waits and nobody has typed or clicked for three minutes, and never for a build that cannot replace itself (a source build, a disk image, a read-only folder)
- A release's list of checksums can be signed with the project's own key: the updater checks the signature before it keeps a download and again before it puts one in place, a release made before signing still updates and says it is not signed, and `About` has an `Official build` row that says whether this program's checksum is in the newest release's signed list
- Each release also carries its disk image and its zip under names that never change
- An agent's update that ends well but leaves its version as it was is told once and not offered again for that version, OpenCode 1's row says what `opencode upgrade --major` does and opens it in a Terminal tab (typed, never run for you), a newer Gemini CLI or dsh has an `Update` that runs its npm line in place, and a failed update no longer lights a dot on the pane's `…` while the update list is open

### Agents

- Where Cursor Agent and Grok Build are one program on an updated computer, the palette, the Automation chips, the Agents page, the agent menu and the first screen list it once, as Grok Build, and what you saved under the old name still applies
- The card of Cursor Agent tells Cursor's own build from the unified program by its version line and starts it, lists its models and offers its sign-in in the words of the one that is installed; the unified program gives its plan usage to the card, is followed in its own session folder, answers a side question in a session of its own, shows the subagents it runs in the background, and is no longer told that a newer build is out when the two builds have no order
- Grok Build's start words, plan mode and sessions are read as the new program says them, its question tool is a card answered in its own shape, and its usage ring is drawn
- OpenCode 2's installer is offered first on its card with the old lines after it; its own questions are the Thread's ask card, its reads show as the lines of the file, the steps of a subagent stay under the call that started it, the turns it starts itself are followed, a wait for a provider that does not answer is said, `Send now` stops the turn while one of its commands runs, and its pane tells how it is doing from its own screen
- A Thread of pi runs on pi's own protocol through Cursio's own bridge unless you ask for the adapter in the settings file, `Stop` gives up pi's waiting questions at once, and pi has accounts in Settings with `Sign in again` and `Sign out`
- dsh can run over its own SDK (`[agent_route]`, `dsh = "sdk"`; off by default): a message can go into a turn that is running, `Stop` ends the process and resumes the same session, its subagents are listed with their state and end, and the Thread has a plan mode, a goal line with `Pause`, `Resume` and `Clear`, `compact`, permission presets and dsh's plan review as the plan card
- Claude Code starts with its tool search on, in a Thread and in a terminal pane, unless you set that variable yourself; `@agent-` lists your Claude Code subagents as mentions; a switch asks for summaries of its thoughts, which a Thread shows as a `Thought`; a loop made with `/loop` is told in the Thread when it is made and when it ends; once you ask `/context`, the usage ring takes the window it gives; and a subagent's card ends with its report
- Codex's hooks that it skips until you trust them are named on the `Customize` page, where you can tell Codex to trust one or `Trust all`; `/recap` asks Codex for a recap in words; the finding of Codex's review shows once; and the card of a Codex subagent shows the model it runs on
- omp Threads have an approval mode chip and a row for the context breakdown in the usage tray, an omp turn stays open through a pause that its session continues, and omp's list of subagents says how many it left out
- A personal Google account that Gemini CLI turns away is said in plain words on its sign-in row and card, with what still works: a Gemini API key, Vertex AI or Antigravity
- Hermes Agent has a question card, offers its setup where it has no provider yet in place of ending with `Internal error`, and says once that its first start takes about a minute
- Antigravity's plan card shows for any file it marks for feedback, Devin's sign-in is read from its own status command as Cursor Agent's is, and a Droid's own screen says that it starts without Cursio's tools while its Thread says they are back
- A command that Droid, Hermes Agent, Grok, Gemini CLI or Devin left running in the background is listed with the session's background work, and Grok, Hermes Agent and Gemini CLI tool results read the way people read them
- A word that belongs to an agent's own screen is never sent to the model: Antigravity, Devin, Gemini CLI and Grok list the commands of their own screens, thirty-one more commands of Cursor Agent's, `/debug` and `/llama` of pi's and `/highlights` of OpenCode's say `Open in Terminal`, and `/mcp`, `/mcps` and `/connectors` open the MCP servers sheet
- The tool calls, reads and picks of the six newer agents, and what a person typed in the own screens of seven more agents, are read as those agents really send them
- When an agent stops you, the dsh sign-in card, the Agents page and the first screen lead with what to do and carry one door: `Open Settings, Agents`, `Set up` or `Update`
- The agents that a Manager starts are named in one way everywhere (the window, the guide and the text written for agents), and an agent's own subagents are called `Subagent` on the cards of omp, Claude Code, dsh and Cursor Agent and on the `Customize` page
- Mended: Hermes Agent subagent goals and Antigravity subagent workspaces are cut between whole letters and never split a flag or an accented letter; a pi turn that never said it settled is asked again when a compaction ends or a retry gives up; Devin's subagent steps end, Gemini CLI's question row no longer shows its whole call, Hermes Agent's title request no longer names the tab, Grok's folder listing has its output and OpenCode's subagent steps no longer take their task's name; a subagent's late words no longer replace the last words of a turn; a typed `/yolo` no longer turns off Hermes Agent's approvals; a Claude Code turn ends at its answer while a subagent runs in the background; and OpenCode's tall input box is read up to a third of the window

### Thread

- The chip over the field counts the subagents and programs at work and opens one list, working first and then what ended, with `Stop`, `Stop all` and `Clear`; a press on a subagent opens its words in a panel over the Thread that follows it live, `Back` returns to the list, and an agent that sends no words shows its steps and says so
- A subagent has a card of its own for Devin, Antigravity, Hermes Agent, Gemini CLI and Grok Build, the card of a subagent of Cursor Agent or OpenCode shows what it says and thinks, a running subagent of Claude Code, Codex, Cursor Agent or dsh has `Ask to stop` and `Ask to steer`, and the row of a unified Cursor Agent subagent has a `Stop`
- The ring of the usage opens one tray with a bar of the used and the free tokens and a row for each fact the agent gave, such as the cost or the cache numbers of a Claude Code turn; compacting stays the one quiet action, and only where `/compact` exists
- `Control-G` edits the draft in your own editor and `Control-S` puts it aside; `Option-P`, `Option-T` and `Option-O` switch the model, how much it thinks and fast mode; `/upgrade` updates the agent in place; a second `Escape` edits the last message
- `Control-R` searches the project's earlier prompts in a Claude Code or Codex Thread, and the arrow up recalls them in a new Thread
- A message that begins with `!` goes to Claude Code or Codex as `/shell` does, so the agent runs it by its own leave and the window runs nothing
- Going back to before a message in a Claude Code or Codex Thread, or forking at an earlier turn, forks the agent's own session at its last answer before the cut: the agent remembers the real history up to there and nothing after it
- A model menu for a catalogue of hundreds lists the model in use, the starred ones and the first of the rest, and says how many it left out
- The question card is redrawn with a letter tile and a soft band for each row and a title line (`Questions` where the agent gave none), and a plan approval asks `Approve this plan?`
- The to-do list is a quiet tray, and the pills of the Thread are restyled
- Every row has one gap after it, a long line that a command printed wraps and a long line of a diff or a read moves sideways, and the line that says an agent has not stopped has a `Force stop` button
- The end of a turn comes in by the same glide as the rest of the list, a plan card's steps open and shut like other cards, a half-typed word waits up to a second and a half for its rest, and the messages stop blinking while an agent streams
- The first start of an agent by `npx` says what it fetches and how much, has `Stop`, and a failed start has one card that names the last line the program printed
- An agent gets longer to start on a busy computer: the wait for its first answer grows with the load, up to four times as long, and stays 30 seconds on a computer that is not busy
- Every notice is one card in one column, at the place you chose: an error stays until you put it away, other notices wait while the pointer is on them, and a long message opens in place
- The empty Thread of Codex or Gemini CLI in a folder with no rules file offers to create one, as one plain message through the Thread, and `Add folder…` in the Thread's menu gives the next Thread one more folder where its agent takes them
- Mended: the Thread no longer jumps when a streaming answer reaches the bottom, follows the end again when a small scroll leaves it near the end, lets go of the list after a short scroll up, and eases the end in; a block of code that is being said no longer shrinks while its closing fence is typed; the keys of the window do not act behind an open menu; `Enter` on `res` runs `resume` and not `fireworks`; a shell command that waits for leave no longer shows its description as output; going back over turns whose checkpoints cannot be read stops before the cut and says how many; a Thread that wakes keeps the model chip of the sleeping one; and the card of the chips shuts when a press lands beside them

### Review, Files and Changes

- A review is one list of file cards: a card's head stays at the top while its lines scroll under it, a card folds to its head, the place comes back when the review is closed and opened again, and the reviewer's findings stand between the lines they name with `Fix with Agent`, `Dismiss` and a thumb up or down
- A file picked in the dock opens its diff in the `Changes` tab, beside the list, under it or alone in the tab, and the Thread keeps its room; `Esc` or the cross puts the change away and brings the list back
- About 130 file types have a picture of their own, found by a file's name or ending, in the Files tree, in `Changes`, in the Files search, in the palette, in chips and in cards
- The file viewer marks the lines changed since the last commit with a bar and shows a file's folders and name as crumbs in its head, where a press on one lists the files beside it; the Files tree lists git-ignored entries dimmed and reads a folder such as `target` only when it is opened
- The Files tree keeps the folders that hold its top in view while it scrolls, shows a chain of folders that hold one folder each as one line `a/b/c`, has `Collapse all folders`, keeps its open folders and its place when a tab comes back, and takes typed letters, `Cmd+A`, `Shift+Home` and `Shift+End`
- `Changes` has a filter (`Deleted files`, `Viewed files`, `Test files`, `Only files owned by`), the menu of a pull request has `Copy SHA` and `Edit pull request`, Peek shows a submodule's change with what changed inside it and `Exit submodule`, and a line picked in Peek (`Shift`-click picks the lines between) is copied with `Copy the picked lines`

### The window

- The tab search lists Projects, their tabs and the panes of each tab as a tree with fold signs and lines: `Left` and `Right` fold and unfold, typed words show what they found with the rows it hangs from, `Go to a pane` opens the same tree with every level in sight and the pane in front lit, a Computer that stopped answering has a `Reconnect` row, typing finishes the word in faint letters, `Esc` and `Backspace` go back one page, and a tab's row shows a dot while its agent works and how long it has run
- Closing a tab keeps its programs alive, in no window, for ten minutes (`closed_tab_keep_secs`; 0 is the old way), `Reopen Closed Tab` puts the same panes back in the layout the tab had so a program goes on, and the list of closed tabs says that they still run and for how long
- The close of a tab is one larger cross wherever tabs stand, and it says `Close tab`, adding for a tab that holds an agent that its session stays in Past sessions
- A tab's own colour lies quietly over its whole pill and row; a tab whose agent was let go of shows a crescent after its name in the list and the strip, at the corner of its tile in the rail and on the Board, and says `Asleep` or `Waking` in place of `Done` or `Idle`; a strip that scrolls rests on a whole tab; and a Browser tab shows the picture and colour chosen with `Mark agent`
- Idle tabs sleep sooner and cost less while they sleep: idle agents past a count that grows with memory, and subagents that have finished, sleep after two minutes; `Sleep` in a pane's menu and in the palette puts one to sleep at once or says why it cannot; and an agent on a terminal screen sleeps and wakes like a Thread does
- The Browser lets go of its pages after ten minutes out of sight and opens its tabs again when it is next shown, the window gives memory back when the system asks and when a tab or a pane goes, and a local server's address opens in a new Browser pane on the first click
- Putting the tab list away is one control, one key and one pair of palette commands wherever the tabs stand; the top of the sidebar is one row that is always drawn (the traffic lights, the list toggle and the Projects button); the top row of the tab list lies over the list, folding a Project folds its past sessions and every Project shows three of them
- `Archive these N` beside `More (N)` puts away at once what the first rows leave out, with one Undo; `Archive` says that the session is kept and not deleted; the sessions of agents that keep no file are listed as a Project opens; a row's `Delete…` asks the agent that keeps the session; and a rename goes to it where it lists a title
- A floating pane starts at its tile's size and moves as one card with its chip, the palette moves the floating pane that has the keyboard to the next corner, and a pane whose program ended gets a card (`Terminal ended`, `Terminal failed` or `Terminal lost`) with a button that closes it
- The palette is a floating panel with its own rows, puts whole words in any order above a title that has only their letters, lists the folder that a typed path names and completes it with `Tab`, and has `Fold other projects`, `Rename project…`, `Go to recent project`, `Back in project`, `Open usage and limits`, `Open tools for agents`, `Sleep idle tabs`, `Copy diagnostics report` and the two orders of the activity list
- Cursor trail style, animation style, scrollbar, display language, cursor style, option key behavior and Quick Terminal display each list their values in the palette with the one in use ticked, and the palette sets the terminal's font family and size, character spacing, padding, padding fill, the strength and opacity of the active pane's highlight and the selection's colours, and imports a theme file or another terminal's settings
- The status dots are glossy beads, a tab's second line slides to its next words and shows its reason in a tinted well, and after `Back` a badge says how many places back
- The Board's header drops the sentence that said what waits, a card in `Needs you` says what it asks and not the heading's word again, and the palette has one row for the Board, `Show the board`
- Every field, the composer and the rest, shares one dark fill and one border; the model menu is as tall as its list, so every model can be reached by wheel and keys; and the filter of the sidebar has a clear button and closes with `Escape`
- The Dock menu lists the agents at work, the menu bar list shows how the session server stands, and a banner that has an agent's picture shows the tab's name under a program's own title
- Mended: a Thread that pops out while the tab list slides in no longer redraws for ever, a new Browser tab no longer flashes white while its blank page loads, the shadow of the bar at the foot falls up, the shadow of the picked tab's pill is not cut at the end of a strip that scrolls, and typing that goes on across the end of a row in a Computer pane stays shown ahead

### Computers

- The heading of a Computer in the sidebar says `Connecting`, `Reconnecting` or why it is down, a press on it shows the reason and what to do with `Try again`, a Tailscale that is signed out says so and not that it is off, and a lost link is picked up again when Cursio comes to the front
- When a Computer's session server is replaced, the panes that went with the old one come back in their last folder with their screen, name and place, and each agent that was in one goes back to its own session by itself, never started twice; one quiet line names what resumed
- An ssh host that Cursio has not met gets a card with its fingerprint to `Trust and Connect` or cancel, and `Remove NAME` in the palette takes a Computer off the list after one question

### Settings

- What holds for all agents (the default agent, the note they are told, what they may do, the agents they start, custom instructions, profiles) stands on one page at the top of the list and on no agent's own page; an agent's page says how it stands once, keeps its own rows and puts what is rarely changed behind one fold, `More`; and the agents are one row of marks over the page
- An agent's page has a `Sign in` door only where the agent needs one, and an agent with an account gets one quiet row in `More` (`Signed in`, with `Use another account`); `Sign out` stands beside `Sign in again` on `Accounts`, asked over the agent's own protocol or typed as its own line
- The `Allowed` group lists each permission rule of the agent's own settings file and what it answers, and what Cursio answered for the Thread, read only, with `Forget`; a rule of Cursor Agent can be taken out, with `Undo`; and Cursor Agent's Vim keys, thinking and line numbers and pi's theme and hiding of thinking change with one press, written in the agent's own file
- `Press Return for me when I update an agent` moved from About to `More` on the Agents page, `After a merge` and `Clean up` are two cards, and the button `Add a computer` under an empty list is gone
- About has a `Server log` card with the end of the session server's log, `Read again` and `Copy`, with keys and tokens taken out
- The first screen says only what Cursio knows: `Ready` for an agent that said it is signed in, `Found` for one that is here and cannot say, and a quiet `Sign in` on the row of each that is not ready; `Install in a terminal` brings it back when that tab's program ends; `Skip` stands where the cross was and fetches the adapters of the agents that are here, as `Continue` does; and a line at its end names the four things macOS may ask for later
- The Screen Recording and Accessibility rows of the macOS permissions page carry Cursio's icon to drag into System Settings, and the first card names three keys from your own keymap
- Mended: agents that were installed while Settings was open are found, and a failed install says that it did not finish and opens its terminal tab

### The command line

- `cursio pane split`, `focus`, `zoom`, `move`, `swap` and `resize` and `cursio tab rename` let a script or a Manager arrange the panes it started: the window that holds the panes carries each one out and answers, the same verbs are tools of `cursio mcp` held to the Manager's power so that an agent never rearranges a pane that a person started, and with no window open they say so and exit with 3
- `cursio events` prints a line for each pane that appears or is closed, each change of an agent's state, each bell, title and folder change and each program that ends, as words or as JSON; `--pane` and `--kind` keep only some, and it ends with one plain line and exit code 1 when the session server does
- `cursio pane split --json` says where the new pane works (folder, Worktree, whether it shares a folder) and why
- `cursio://settings` and `cursio://diagnostics` open Settings

### Windows

- The window of the rail has no line and no shadow of Windows' own by default, which had shown as a pale capsule around the rail
- Windows reports a memory pressure level (normal, warning or critical) from how much memory and commit limit are left and from the system's own low-memory notice, and the session server lets go of idle panes sooner when memory runs short, as it does on a Mac

### Scenes

- Koi Pond and Falling Sand play an ambience and short cues for a sent message, a finished turn, a waiting agent and an error (the sand also ticks for each tool call), and a tap on the backdrop makes its own sound; sound is off until the speaker in the Thread's head turns it on, and its menu sets the volume and keeps the cues without the ambience
- `/fireworks` sets off a show, and one goes off by itself when the agent says "merged" or a pull request is merged; `/fireworks auto off` stops that
- A scene's own clock runs behind a conversation too, not only in the empty Thread
- A scene can be a small program that the app draws by the pixel on the graphics card, behind the scene plugin interface (Field Lines and Semicolony are the first), and the card of scenes lists each one under `For dark windows` or `For light windows`

### Smaller things

- Cursio is under the Apache License 2.0 alone: `LICENSE` is the one licence file, and the MIT licence file is gone
- Two Automations that each start when the other's agent finishes a turn stop after three starts each, and the history says why the next one was skipped
- A Thread that is out of sight and has not been read for a minute and a half is written to a file and its memory is given back; the first read, a scroll up to an old row or a find brings it back whole under the same numbers, and a window left alone has fewer timers, polls and redraws
- The guide, the install page and the reference say what the app does today, and the guide's six animations are drawn again from the app
- Mended: a Thread that went to its file is not read back by the window's own looks (the sign-in check, the Changes panel's last kept turn and which answer is being written), and a look named for a Windows device (`Nul`, `Con`, `Com1`) is saved under an id that is no device there

## 0.1.0-alpha.8 - 2026-12-02

### In short

- `Update` on an agent's row runs there and says how it goes, with no tab
- The first menu shows the models of every ready agent
- Cursio can be taken out of your agents, or off this Mac, from Settings
- The Thread draws one kind of thing one way, and its lines of work are quiet

### Updates and install

- `Update` on the row of an agent in the list, on its card and on the Agents page runs the agent's own update line where the button is: the row says `Updating` with a quiet arc and then what it updated to, and no tab opens and nothing is typed
- An update that needs you (a password, a question, a refusal, a timeout, a failure) says so in plain words and offers `Open in Terminal`, which types the line into a tab and follows it, as `Update` did before
- `Update all` runs the rows one after the other in the order of the list, a failure does not stop the next, and the head says `Updating 2 of 5`
- An update that the system refuses to put in place takes nothing away: the way back that the update before it kept stays until an exchange has been made
- The first install is told the way the image goes: double-click Cursio, it copies itself into Applications, macOS stops the first open of a build that is not signed, and `Open Anyway` lets it through

### Taking Cursio out

- Two sheets in Settings take Cursio out: of all your agents (Agents, More) and from this Mac (About); the button of one agent takes its status line and its skill out
- `cursio uninstall` runs its steps one agent at a time for the window, names each link of the `cursio` command that was refused and each that was taken, and run from a pane leaves the link that the panes use and says so
- A failed `Set up` takes back only a hooks file that holds nothing but what it put there, and says when it keeps one
- INSTALL says what a plain drag of the app to the Trash leaves

### Settings

- Eleven places that said one thing twice are one way each: one row of motion, one row of stroke weight, one choice of bold and italic, and one switch `Compact layout` in place of `Density` and `Pane style`; the older keys are read as ever
- `What a Thread shows` is one choice in place of `Show thinking`, `Calls in a Thread` and `Hide calls`
- `Tab list` is one row for the list put away, and `Bar when the list is away` is gone; `Show activity in tabs` stands in the card `Tab behaviour`
- `Logs` is one row with the folder and the window's log; `Visual bell` stands beside `Bell` on the Notifications page; one door makes a new colour scheme; the two rows that tell an agent where it runs say which channel each one is
- A search by an older title of a joined row finds the row that took its place
- A schedule is not written under a name that the reader takes for another one's, a computer is not added under a name that another has with a dash for a space, and two names of looks that read alike are one name for the editor

### Thread

- Every block of the Thread stands on one surface, with one tint for a diff and one hairline; the block of code, a table (written as a table or as CSV), the card of a plan, the permission card's foot and the pinned prompt are drawn as one family
- The lines of work are as quiet as Cursor's: a batch line ends at its stat and says no time, a call of a tool of a server says `Ran search_issues in github`, an opened thought does not say its title again, and the notes `Steered` and `last command failed` are no louder than their lines
- The exit code of a command stands under what its box scrolls and not on its row; a failure's dot is as vivid as a success's; a turn ends with the air that a line inside a turn has
- The first menu shows the models of every ready agent on its tab, read before the menu opens, with the settings that agent said under them; a read that failed says why and has `Try again`; Devin, Gemini CLI, Droid, Hermes Agent and Antigravity say `Models appear when a Thread opens.`
- A change of thousands of lines in Peek scrolls and opens at once, and typing in a Thread's field no longer stops at each pause
- A suggested file is attached as any file is, so the limits and a remote Thread hold; a line of the queue that is not at its place any more is not moved, edited or sent aside from that place
- Rejecting one hunk in a Thread on another computer marks nothing as put back, and `Keep all` on a turn that was put back keeps nothing

### Agents

- The cells of the agents' cards that said `Unknown` are read: Droid's skills, rules, commands and custom droids, Devin's skills, rules and custom subagents, Hermes Agent's rules and dsh's rules, from the folders and files their documentation names; what is not read says so
- The first screen says why an agent is watched and not taught, and the Agents page says `None` with the card's reason or `Not read yet` for every kind of what an agent has
- Auto-clean keeps a Worktree that any program works in, and a branch that has a commit nobody looked at is kept when its task is archived
- A length of time in an Antigravity report that has a fraction (`1.5 hours`) or that no calendar holds is no longer read as another one
- A project whose path holds an emoji is found in the folder Claude Code makes for it

### The window

- A pane's head and the buttons of a float's head are painted over the scene behind the Thread, a head is lit only by a move of the pointer, and the Browser's address is drawn as the field it is
- A cell of an agent that is ready on the new-tab page has no green dot, and one that waits says what for
- The side question's card stands on the edges of its field, and the card of a hovered row is painted over the cards docked over a field
- A capsule at the right end of the bar that has no room is dropped whole and never cut by the window's edge
- The Sessions panel has one left edge, and the badge of a tab in the list is one small dot in a box of its own beside the mark

### Scenes

- The Open Scenes move more like their originals: the veil lies only under the words, the plotter's pen, the range's beam and the blueprint's orbit are played, the koi bend, the paper garden stirs, the departure board turns each letter after the one before it, the night reef's glow pulses and the aurora's ribbons stretch
- A scene is drawn on the whole of its view box, so a window of any shape sees what the scene's own shows, and a plugin scene may have ninety-six layers

### Smaller things

- A draft or a queue that the saver writes is one that its reader reads back, and the oldest lines go first when it is too long
- The Quick Terminal, the Library and the plugin log no longer wait for the disk, and lines of the plugin log written at the same time are all kept
- A schedule whose runs are years apart (a 29th of February that is a Sunday) is found, a pane that is restarted twice at once is restarted once, and the global shortcut is installed again when the first try failed
- Undo of an import with no backup keeps a file that its person saved in between
- The model menu's notes and the notes of the Terminal and the Browser are said in the language of the window

## 0.1.0-alpha.7 - 2026-12-01

### In short

- A Mac installs its own updates, and the app copies itself into Applications
- Settings is a window of its own, and one choice says where the tabs stand
- Scenes move and wear an effect, and one card shows every scene live
- A second key shows a Quick Terminal over any app, and a tab moves to another project

### Updates and install

- On a Mac the card of an update does the same steps as on Windows: `Update`, `Restart to update`, `Update and end the panes`, `Not now` and `Install updates automatically`; it says why in one sentence where it cannot, and the next start says that a build did not come up
- A Mac keeps the old app as the way back: the new one is copied out of the disk image and asked who it is, the swap keeps the old copy, and a helper starts the new app after this window ends and puts the old one back if it does not come up
- The app that is opened from its disk image copies itself into Applications: a small window says `Installing Cursio` with a bar, the copy is opened and the image is let go, and where it cannot go on it says why and offers `Try again` and `Open from the disk image`
- The disk image shows one big Cursio icon and says `Double-click Cursio to open`
- `cursio uninstall` takes Cursio back out of a computer and `cursio completions uninstall` takes out what `cursio completions install` wrote and nothing else; both say what stays
- General opens with a `Software Update` card (the version in one word with `Check now`, the daily look, the download and the update channel); About keeps one line that points to it

### Settings

- Settings is a window of its own, with the window's buttons on the list of pages, `Search Settings`, one capsule of back and forward over a page, and its place kept between runs; `Escape`, `⌘W` and `⌘,` put it away, and no press outside it does
- Settings remember their place: the next opening gives back how far the page was scrolled, the words of the search, the folds that were open and the project that `This project` meant
- Appearance has ONE choice for where the tabs stand: `Tab position` (Top, Bottom, Left or Right, with a small picture of each) under `Theme`; the row `Tabs` with Horizontal and Vertical is gone, and a search for vertical, horizontal, sidebar, strip or layout finds that one row
- The tab switches of Rail have a strip of three sample tabs over them, an agent at work, a Terminal and a Browser, that follows every switch as it is turned
- A number that has a stepper can be pulled sideways: one step for each 6 points, ten with `Shift` and a tenth of a step with `Option`, and `Escape` while it is held puts it back
- A switch says ON by being the louder of its two states, a choice of two or three is one pill in one frame, and the list of pages is one neutral family with the open page in the one blue
- The row `App icon artwork` has six tiles: Automatic, Light and Dark, and three colourways of the Cursio creature, Ember, Moss and Slate; the Dock follows the choice while the app runs
- The editor of a look has a dice that makes up a two-word name for a new look, and asks `Discard unsaved theme changes?` when it is left with a change that was not saved
- One row says how fast the cursor blinks, in time; the row of four speeds is gone, `Dock badge counts` is gone (the Badge cells say what the number counts), and `Click on the menu bar icon` and `Browsers found` are rows only where there is something to choose
- The six rows about what a tab shows are one card of Appearance with the other rows about tabs, and the three output lenses say their one sentence once under the heading of their card
- The page of an agent never hides the one sentence that says what to do, and a form of Automations has its text and boxes on one left edge

### Scenes

- The twenty painted scenes of the plugin `Open Scenes` (adapted from Anthropic's theme examples, Apache-2.0, credited on the plugin's card) and the twelve grounds of `Project Grounds` move: each scene is cut into parts that move each in its own way, a tail, a flipper, a leaf about its stem, stars in their own rhythms, bubbles that rise, with a clock of its own
- `Open Scenes` has four scenes more, Snow Pines, Departure Board, Deep Water and Ember, and a scene at rest shows the picture as its own first frame, so the creatures lie where the drawing puts them
- `Project Grounds` has four scenes more, Ink Wash, Cloud Sea, Lanterns and City, and Dunes and Paper are drawn again with depth
- A scene can wear an effect, dither, ASCII, halftone or scanlines, as one picture over its layers that fades where the reading column stands
- The scenes are chosen in place: the palette's `Scene...` and the `Choose...` of the row `Thread background` open one card over the Thread with every background as a live thumbnail; the pointer or an arrow key tries one behind the card, `Return` or a click chooses it and `Escape` puts the old one back
- A project can have a scene of its own: the card has `All projects` and `This project: NAME`, and `Reset to general` takes the project's own out
- A picture of the list and a plugin's scene stay behind the whole Thread instead of dissolving at the first message
- The card of a plugin that gives scenes has the row `Scene` above its settings, which opens the same card

### Quick Terminal

- A second key shows one terminal in a floating panel at the edge of the screen over any app, a full-screen one too; the same key, `⌘W` or a click elsewhere puts it away at once with its shell still alive
- It is off until it is switched on in Settings, Keyboard, where its key, the screen it opens on, the edge it is pinned to, its width and height, whether it hides when focus is lost and whether it stays out of screen sharing are set; the palette has `Show Quick Terminal`, `Change Quick Terminal display`, `Pin Quick Terminal to...` and `Keep Quick Terminal on top`

### The tab list, the bar and the one row

- A tab, or the tabs that are chosen with it, can be moved to another project: dropped on the project's heading, by `Move tab to project...` in the palette (with `Move tab to previous project` and `Move tab to next project`) and by the same line in the tab's menu; the pill says `Move to NAME` while a heading is lit and the line after a move names the tab and the project
- A tab list that hides at the edge, and one that is put away, are one row with no bar over the cards, at either edge of the window; the corner's door brings the list or its drawer back and the update mark has a place in the row
- The drawer of a list that hides itself has a pin that keeps the list open, and the row `Tab list` says so
- `Bottom` puts the whole bar, the project, the tabs, the search, the buttons and the menu, at the foot of the window as the last row
- With the list at the right, Files and Changes stands at the left of the panes while the list does whatever it does at its edge, and each button is at the edge of the panel it opens
- The whole row of the bar hides with the tab strip as the toolbar of Rex Beta does, a bar that is away takes no room and comes over the panes, and the row `Bar when the list is away` is not shown while the tabs are along the top
- The horizontal bar is one shape: the project pill, the tabs, the helpers chip and the round buttons are capsules of one height with one hairline, and the tab in front is the only fill; the sizes of the plates and chips follow Rex Beta's
- In the horizontal bar the tab in front is one plate inside the capsule of the tabs with one gap on every side, the bar at the foot is the top turned over, a title that does not fit goes out in a fade that never leaves half a letter, a Manager's helpers are one quiet chip that opens a list in the rows of the app's list, and a strip in a capsule fades where a chip is cut, with the capsule's round end
- The strip folds a Manager's helpers behind their chip until the person opens them, and a Manager and its helpers look like one family wherever they are listed, with one quiet connector
- In the vertical tab list the arrow of a Manager's helpers is drawn only where a press would put a helper away: a Manager whose helpers all wait for a look shows their count and no arrow
- The rows of the vertical tab list fade in over 220 ms and glide over 280 ms, a row that goes stays under the others until its fade ends, and the ground of the list goes away with its rows
- A tab list sorted by title and the heads of the projects stand as a Russian dictionary has them (`ё` beside `е`, `й` for `и` with a breve); a name is one section in either spelling of its letters
- The lists of earlier sessions no longer offer a session that a live tab carries, and a Thread that was continued with another agent keeps the ids of the sessions whose talk it carries
- A Computer over ssh can be disconnected without being removed: `Disconnect` on its row, in Settings, Computers and in the palette keeps the entry and moves it to a `Disconnected` section at the foot of the list, shut at first, with a `Connect` for each; a computer that answers has no dot and no word on its line

### Thread

- The three blocks that close an answer follow Cursor's: one card of the changed files (`N Files Changed`, with `Undo all`, `Keep all` and `Review`, a row for each file with its icon and `+N` `-N`, five rows at most and over five four rows and `Show N more`), the time under an answer (`Just now`, `20m ago`, `yesterday`, with its date and `Worked for ...` on a card), and a command as one box with its words, coloured, and what it printed under it
- The cards between a Thread's last row and its field are one family (leaving, budget, continuing, compact, lost, notice, the cache line, the edit banner, the dictation strip and the programs left running) with one gap to the field and a head that wraps where its line has no room, down to a pane of 360
- Over the field there is nothing unless something asks the person: the pills (the agents at work, the offered files) stand over it as outline pills and a press opens one tray over them
- The list that `@` and `/` open is a small popover at the word that is being completed, with the sentence only on the picked row, and it keeps inside the pane and the window at every width
- The line of git over the field is one pill that is pressed as a whole, the digits of every pill stand in one width, and the composer's box does not step back while the agent works
- A stopped turn says it in one line with the ways and the time under it in a narrow pane, the helpers' card has one mark for each state, and a hunk's head ends 12 from the card's edge
- A Thread or a screen that begins anew after a switch between them says why in one plain sentence, and one that begins because nothing was asked says that and nothing more
- A helper whose turn ends with background tasks still running is done for now and not finished, and its Manager is told how many will wake it
- The strip of agent tabs at the head of the model menu stays inside its card at any number of ready agents: tabs narrow down to their mark
- The code in a Thread is coloured in eleven more languages: PowerShell, Protobuf, Scala, Groovy, Gradle, CMake, INI, Properties, R, Perl and LaTeX
- `Find` in a page and in a file finds a line that spells a letter the other way (`é` as `e` and a mark), the case and whole-word switches read the two spellings as one letter, a Greek word that ends in a final sigma is found where it stands, and text search reads a file that begins with the byte order mark of UTF-16
- The `not signed in` card no longer shows the shell's prompt and Cursio's start line

### Marks, cards and menus

- The menus, lists and popovers that float over the window are one family: a row is one column with its note under the name, the corner is 16 (the palette and the sheets 14, the tip 6), a Thread's head menu says the one mark that applies, the model's menu stands clear of the card that its chip is in, and the palette says its mode once, on its chip, picks its row in the accent with white words and ends its list on a whole row
- The Board's mark stands in the same square as the mark of every agent, the head of a card of the rail and the tile of an agent that is gone or outside draw the mark in the one ink that every place gives it, and `Working` is said one way, the ring of work and the word
- At the narrowest tray a Board card keeps the words of its state and drops the project, and on the start page the title and the first column of cells begin at one left edge
- In Cursio Light the `+N` and `-N` numerals, the words of a state and the dots for needs you and ready are green, red and amber again and not near-black, the rows of a patch are pale pink and green tints with the head of a hunk on the page's own ground, a pane that is not in front fades less, and the quiet icons of the frame read more clearly; Dark does not move

### Agents

- Every agent is told the same facts about Cursio, from one place, in the start hook, the Thread, the skill and the tool server; an agent can open a folder or an earlier Thread as a tab behind the front one with `cursio open` and the tool `open`, and in front only where the person allowed it
- pi and omp carry the briefing in their system prompt when they run in a Cursio pane
- Claude Code starts its Thread on `claude-agent-acp 0.113.0` and Codex on `codex-acp 2.12.1`, and the card of Claude Code says which commands of its screen run in a Thread
- When the install of an adapter cannot be done, the Thread says why within seconds (a company's certificate, no network, a proxy that wants a sign-in, a registry that refuses, a full disk), offers one `Try again` and no longer waits a minute and a half; a company network that re-signs HTTPS no longer stops the install of Claude Code's and Codex's adapters
- Antigravity's card shows its quotas from the report its program prints, flags a version before 1.5.1 with an `Update`, and says how Cursio reaches it and that it reads no sign-in; `SECURITY.md` answers `Will I be banned?` for each of the thirteen agents, and the switch that moves to the next account at a limit says in one sentence why a vendor may mind
- Pages that show Gemini CLI say that its own README moved its free and paid access, and our words about a login say what we know and what stays open
- The empty page `Accounts` says what accounts are for and where the limits of the agent in use are
- Hermes has no hooks on Windows, so its row says why and has no `Set up` to press
- A review of the code found faults that could take away what a person has, and they are mended: `Archive Task` keeps a task whose commits or changes git could not count and asks git without `--force`, the status line of a usage meter keeps the first copy of the person's settings, undoing an import leaves a look that the person changed since, and `Set up` takes a skill folder or an old link for Cursio's own only when it carries Cursio's mark

### Windows

- The three buttons of the window are one flush strip, 46 points wide and as tall as the bar, in the bar and over the corner when they come; Close is the system's red with a white cross
- A maximized window hides its buttons at rest and brings them back at the top right corner
- A program that is a shim of `npm` is started through `cmd /c` in a status line, in the setup of a Task and in its made and removed commands, a line that begins in quotes gets PowerShell's call operator, a program named by a drive path with spaces is found, `cursio doctor` says when a status line written for bash will not run, and `cursio` typed bare in a terminal opens the folder
- The shortcut recorder no longer takes an AltGr press that types a character for the chord of the letter it sits on

### Terminal and panes

- Copy mode is ten commands of the palette with a sentence each, listed while a Terminal pane is in front
- A pane holds the colour it wears for half a second after its grid was made another size, so the redraw of a program does not flash the pane through its own colour
- A `cursio wait` on several panes asks the server for those panes only and looks every second once what they say has stood still for ten seconds
- A pane that has no room for two halves is not split and the person is told before a new pane is started; a tab opened with several panes is whole or not at all
- A picture whose head says a side over 16384 pixels is refused by the direct Kitty way and by iTerm2

### Language

- The window's files, the Thread and its states, the palette and the one search speak Russian: about 4,000 rows more, and every text that the code asks for has a row or is listed with its reason as one that stays English
- The bundle lists the languages the window speaks (`en`, `ru`), so the open panel and the permission asks of the system speak Russian where the system does
- The months of a date are said in Russian as Russian says them, and the names a person types are one name in either spelling of a letter
- A cron day field that begins with a star, a step or not, makes a day have to be in both day fields, and a clock that is put back no longer starts a moment twice

### Smaller things

- The in-app browser's name ends with `Cursio/VERSION` after Safari's part
- A server that the Library wrote into the list of an agent that is running says in one quiet line that it counts from the agent's next session
- The omp side panel waits for an answer that is coming before it sends a second `/btw`, and on a PC `Ctrl+C` in the side card copies what is selected and stops the answer only when nothing is
- A stop that did not go through when a Task's budget was spent is asked again at the next look until it does
- The page of Set up this PC cuts the banner of a server between whole letters

## 0.1.0-alpha.6 - 2026-11-27

### In short

- Windows: `Set up this PC`, updates that install themselves, and keys that fit a PC
- Sessions are rows of the tab list, and Files and Changes share one panel at the right
- The Thread field has a bar of buttons, spell check, dictation and a screen reader
- An agent's pane keeps a tape you can replay, and any tab can be torn out into a window

### Windows

- Settings has a page `Set up this PC` (in `Integrations`) that checks four things while it is open: where Cursio is, OpenSSH Server running with port 22 let in, the Mac's key, and the name and address to type on the Mac; what is missing comes as commands with `Copy`, and Cursio changes nothing on the PC
- `Install updates automatically` (Settings, About; off at first) opens a downloaded and checked update beside this version and starts it while the window cannot be seen: panes and agents keep running, and a version that would end the panes still asks first
- `Ctrl+Tab` and `Ctrl+Shift+Tab` open the list of recent agents, so next and previous tab are `Ctrl+PageDown` and `Ctrl+PageUp`; the first start of this version asks once about each key that moved
- New commands have keys of their own on a PC: `Alt+Shift+Z` for Zen mode, `Alt+Shift+E` for Copy mode, `Alt+Shift+I` for Mark as unread, `Alt+Shift+K` to go back from the field of a Thread, `Ctrl+Shift+I` for `Show only what the agents do in the tab list`
- Settings, Computers says in one quiet line that an antivirus or a Dev Drive may be what slows git, when git is much slower than the size of the projects needs; it is measured from calls that are made anyway and nothing is written to the system
- A clone that git for Windows refuses for the disk (`Filename too long`, not enough space, write protected) is told in the words of the disk, as on a Mac
- Devin's sessions are found where its docs put its folder on a PC, and a stroke of a drawing is taken back with `Ctrl+Z`, not with the Windows key
- On a PC, `Install update when idle` (`Alt+Shift+U`) is offered in the palette while an update waits, and brings the new build in beside this one and starts it as soon as no agent of the window is at work; a line says what it will do, or why it will not
- AltGr types on a PC: the character that a layout gives with it (`@`, `{`, `[`, `#`) reaches the message when the keyboard is on the card of a question that waits, and the digit key under AltGr types and no longer ticks a row of the question

### Thread

- The field has a bar of ten buttons over the selected words (marks, lists, blocks and a link) and five keys for marks and lists; each change is one step of undo
- The `Link` button opens a `Link URL` box over the selected words unless an address is copied, and an address pasted over selected words makes a link
- `⇧Return` at the end of a list item begins the next item and an empty item ends the list; `Backspace` at the start of an empty field takes back the last chip of the row above it
- A chosen `@` mention stands in the words as one chip, and so does a chosen `/` command or skill; `/plan` and `/model` act at once
- The `/` menu also finds a command by letters that stand in its name in the order you typed them, though not side by side, so `cpt` finds `compact`; the rows it offered before keep their places
- Messages that wait in the queue have keys: `Return` or `Space` sends the line that is lit, `⌘⌫` takes it out, `→` takes it back into the field to be changed, `Esc` leaves the lines and `↑` walks into them
- While the agent works, the tip of the send button says why a command of the agent's screen such as `/compact` waits for the turn to end: `A / command waits for the turn to end`
- A message of yours of more than 100,000 characters is not laid out and its card says so; a long one opens in a box of its own with `Show less`
- While one of your messages is edited the others dim and are whole again under the pointer, and the message whose turn runs has a spinner that turns into `Stop` under the pointer
- A table in an answer has `Expand` under it, inline code that names a file is a chip, and a diagram opens large in the viewer of pictures with a menu that copies it as an image
- A web address in the Thread's words is not opened by a press at once: a card says where it leads, whole, with `Open Link` and `Cancel` (`Open external link?`), and a file link has `Add to the Thread` in its menu
- A right press on a command's row opens a menu, and so does one on a call of a server's tool; a shut search, fetch or web-search row opens to a card of what it found
- Where a server's tool answers in JSON, the result folds into entries that open
- The diff card of a change by Claude Code or Codex shows old and new line numbers, from the exact patch that the agent sends
- The names and signs of a shell command have colours in its row, a flag such as `--release` has a hue of its own, and the rows that follow a long command keep their place between frames
- The line of a batch of calls names the one file it is about, and counts the files where there are more
- The head of a run of helper calls says its steps beside the agents it counts (`Started 2 agents, 4 steps`), and over the field the live words count the helpers once (`Running 2 subagents`)
- A failure is said once, in the card over the field; the line of the turn keeps its place and does not repeat the card's words
- A turn that failed behind a proxy says `The proxy on your network wants a sign-in first` or `The proxy on your network blocked the connection`, and one that failed because the disk is full says `The disk is full` and `Free some space, then try again`; a Thread that is too long for its model offers `New Thread with summary`, which starts the agent again in a new Thread with the summary in its field, not sent
- `Stop` while a question waits ends the turn as stopped, not as finished well
- The model menu says once, as its last quiet row, that the list is cut and how many models the agent offered
- The scroll bar's thumb of a long Thread says how long the Thread is and holds as you climb two screens, and the way back to the latest comes from the list's own numbers
- A Thread's column no longer steps 24 points to the right at its second message
- The seconds of the live line, and the counts of a start and of a stop, change once a second in place and no longer roll
- The mark of an agent at work is the pebble of the app's icon with its eyes cut out, looking from side to side in one loop of 1.9 seconds, in place of the turning dots; it stands still where motion is not wanted
- A review that you ask for begins at once in view: the line under its turn says `Reviewing with` and the reviewer's name, the card shows the mark and the seconds since the press, and its one button says what it does: `Stop`, `Dismiss`, `Open` or `Send to`
- The field has spell check (`spell_check`, off at first), and a right press in it offers spelling guesses for the word at the cursor
- A screen reader reads the Thread: every row has a kind and a name
- Dictated words are typed into the field of the Thread in front, and the strip over the field shows a chart of the microphone, the words so far and `Cancel recording`, `Stop recording` and `Send voice input`
- A pencil on a picture's thumbnail opens its sheet with a pen, and `Done` keeps a PNG copy in the picture's place
- Find in a Thread lights the steps of an open plan that say what it looks for; `F3` and `Return` go on through them, `⇧F3` goes back, and `Esc` shuts the find before anything else
- The plan of the card that asks you to approve it can be shown as the Markdown it was written in
- `⇧Return` on a permission card presses `Always allow` and the button says the key; the buttons of a shell command say what will happen: `Run`, `Always run` and `Skip`
- `⌘Return` on an empty field keeps all the changes of the turn that ended, and `⇧⌘I` edits the nearest message of yours
- A Thread's name crosses into its new words, in the tab strip and in the list at the side, when its agent names the session
- A stream that has told nothing for three minutes is said to have stalled, and the empty Thread has a quiet line of tips under its field with a cross that turns it off (`show_tips`)
- The line over the field that says the folder is on another branch has a `Checkout` button, which asks `Stash`, `Commit` or `Discard` where changes stand in the way
- `Continue` stands beside `Try again` on the card of a failed turn that wrote something; `⇧⌘/` goes to the next level of how much the agent thinks, `⌘.` opens the menu of the access, and `/shell LINE` is asked of the agent in words
- A call of computer use is a row of its own, `Using computer`, with a caption and the place of the pointer under its picture; while an agent works with a computer a small card shows the windows it looks at, which `Show the windows the agent looks at` in Settings turns off
- The card that asked before an old Thread of Claude Code opened is gone: the Thread opens at once, and one quiet line about the prompt cache is all that stays
- `Ask on the side` lists the Thread's earlier questions when it is asked for again, says that the side may not have the newest words while the Thread works, and in a Thread of omp it is omp's own side question (the same key, `/side` and `/btw`)
- `⇧⌘'` shows every picture that the Thread holds, side by side in one sheet, the newest first
- The `Tools` chip stands in the foot row of a Thread and goes behind the overflow when the row has no room, and what was allowed and the words of what is off are in the foot row too
- While the `Agents` card stands the strip has no chip `Agents N`, and the head of the card is the name, a press on which shuts the card
- `Calls in a Thread` (Settings, Agents, More) has two choices more: `Diff focus`, where the edits open, and `Detailed`, where the commands open too
- `Show the status bar in a Thread` (Settings, Agents, More; on at first) keeps or takes away the first three chips of the line under the field, which say where the Thread works with its branch, where the work will run and on which computer
- `Offer to compact a quiet Thread` (Settings, Agents, More; on at first): a Thread that has been quiet for a while and holds a large part of what its agent can read offers one card over the field with `Compact` and a second button that puts the card away until the Thread goes quiet again; nothing is sent until you press `Compact`, which says `/compact` to the agent, and it is offered only for an agent that compacts
- A skill or a command in the `/` menu has a tip that ends with where it came from, `From the Library` or `From the agent`; a command of the window's own says none
- `Export Thread...` and `Export Thread as markdown...` (the palette and the pane head's menu) write the Thread in front to a file, and `Import Thread...` opens such a file in a tab of its own with its rows and no agent until you choose one; the file holds what was said and what the agent did, not what it thought or what a command printed
- When the agent took pictures of a page during a turn and its work is behind a shut line, the last picture is shown again under the answer as the same small picture, and a press opens it
- A message that waits for its turn can be pulled back into the field and changed: the empty field says `Editing queued message...` and a banner over the card says the same with a `Cancel`; `Esc` does what `Cancel` does and does not stop the agent, and `Send` puts the message back at its old place in the queue; the objective of a goal is changed the same way (`Editing goal...`)

### Terminal

- `⇧⌘E` in a Terminal pane (the palette row `Copy mode`) puts a block cursor and a corner badge over the screen and the history, and Vim's keys move it, select by character, line or block, search, find a letter and copy
- A pane that is dragged to a new size keeps the last line of a shell's screen against the lower edge, and can slide the lines into their new places or dissolve the old lines into the new when the width changes (`Anchor the last line while resizing`, `Slide lines while resizing`, `Re-wrap while resizing`)
- `⌘End` takes a pane's history to its newest line and `⌘Home` to its oldest
- `Go to recent folder...` lists the folders that the panes of the tab are in and that the last commands ran in or named; Return makes the shell change into one, and `⌘G` does it where a shell waits for a command; `Go to folder...` (`⇧⌘G` while no find is open) takes a shell to a folder the same way, from the same list with the files left out and the pane's own folder left off
- The room round a Terminal pane's text is 10 points at the sides and 6 under the last row (two numbers, with `Reset padding`), and the padding of Ghostty, WezTerm and a Windows Terminal profile comes in with `Import`
- A face of the Terminal font can be chosen by its name, `Force bold and italic styles` (off at first) draws the bold and the italic of a family that has no face of its own for them by hand, and `Bold and italic` says which of the two a pane draws a program's text in
- `Trail style` has ten named looks for the cursor's trail, with a sample (`Cursor preview`) under the Cursor rows that plays each one
- The find bar of a Terminal is a panel of its own over the pane, and a Terminal's menu has `Show in Finder` and `Preview`
- `⌘Y` Quick Looks the files that the screen names and `⇧⌘H` lists the links on the screen (a web address, a link a program marked, the path of a file that is there), the one nearest the foot first
- The session server keeps a tape of each agent pane (the last hour of its output, at most 64 MB, owner-only, gone with the pane; `Keep a tape of each agent pane` in Settings, Terminal turns it off), and `cursio read PANE --at 10m` gives the screen as it stood that long ago
- `Show replay bar` in the palette puts a bar under the Terminal pane in front: a track along the last hour of the tape with a tick wherever the program began to print again, a handle to pull, how far back it stands, and `Live`
- `Option-click moves the cursor` (Settings, Terminal; on at first; `Alt-click moves the cursor` on a PC): at a shell prompt, a click with Option held inside the line being typed moves the cursor there by the arrow keys, never past the last typed character; an Option-drag still selects a block, and an editor, a program that takes the mouse and a pane that looks into its history move nothing
- `Smooth resizing` (Settings, Terminal; off at first; `Enable smooth resizing` and `Disable smooth resizing` in the palette): while a pane is dragged to a new size its text follows the edge at every frame, and the program in the pane is told the size once it has stood still for about a tenth of a second, so a prompt or a full-screen program draws itself once
- `Terminal anchoring` (Settings, Terminal; experimental; `Top` or `Bottom`) says where the spare height of a pane that is not a whole number of rows tall goes: under the last row, or above the first one so that the last row keeps its place against the foot of the pane
- `Use Display P3` (Settings, Terminal; a Mac only; on at first) draws the window in the wide colours of the screen, and off draws it in sRGB, which is duller on a wide screen; the palette has `Enable Display P3` and `Disable Display P3`
- `Reversed selection` (Settings, Terminal; off at first) draws a selection in the colours of the cells under it, so that a red word is selected in red, and keeps a colour you gave for the selection
- `Show recently used paths` (Settings, Terminal; on at first) says whether `Insert recent path...` also lists the paths that the commands you ran named, after the folders of your panes; off lists the folders of the panes only
- `Match the head` (Settings, Terminal) says whether the head of a pane wears the program's colour too, and does nothing while `Match the program's background` is off
- `Open a link on the screen...` (`⇧⌘H`, `Alt+Shift+H` on a PC) lists the web addresses, the links a program marked and the paths of files that exist, read from the Terminal in front, and the one you pick opens as a click on it in the Terminal does; a Thread or a Browser has no screen to read, and its key says so in the corner there

### Panes

- The head of a pane can be `Always` drawn, drawn `On hover` or `Hidden` (Settings, Appearance, `Pane head`), and `Reveal pane head` shows it for three seconds
- `Split pane left` is `⇧⌘←` and `Split pane up` has no key of its own; a divider can be taken from a zone 16 points wide, a dragged divider keeps its share, a tap on one snaps it to the middle, and dragging the point where two dividers meet moves both
- `Go to recent pane` and `Focus back` walk the places you have been in, in the tab and in the window; `Rename pane` gives a pane a name from its menu, the palette or a pencil in its head, and `Reset terminal` and `Close other panes` are lines of the menu
- Zen mode (`⌃⌘Z`) puts one pane over the whole window with the list, the panels and the bar put away, and brings them back as they were
- A pane comes in and goes out with motion: it pops in about its own centre, a closed one shrinks and clears, and the others glide on a spring
- The tile of a pane's head shows a small picture of where the pane stands among the others, and resting on a head opens the pane's card with its mark, how it stands, its folder, what its agent said and the programs that run in it
- A ring on the card of a pane says how far its program has got where the program tells (a progress ring), and a program that cannot say has the working dots on its tab's mark
- Parked panes can be put away as capsules at any of four corners, with a Settings row and a palette command
- `Pane buttons at rest` (Settings, Terminal; off at first) keeps the buttons of a pane's head in sight, faint, while the pointer is elsewhere, and whole once it is on the head; it does nothing where `Pane head` is `Hidden` or `Always`, nor in a Browser pane

### Sessions and the one search

- The left Sessions panel and the `Earlier` group are gone: the sessions that agents had in the project are plain rows under the tabs of their project in the list, the newest first with how long ago at the right
- Twelve rows show at first and `Show 8 more` lists the next ones; a row goes back to its session, its menu has `Open as Thread`, and `⌥⌘S` takes you to the rows and to the filter at the foot of the list
- The funnel at the foot of the list has a key, `⌥⌘I` (`Show only what the agents do in the tab list`), and a right press on it opens a menu: `Past sessions` under `Keep in the list` puts the rows away, `Show archived` lists the sessions that were put away, and `Group by` has `Session` and `Needs you first`
- The funnel's list is grouped by `Needs you` at first (what asks, what failed, what finished unseen, what works, the rest), and a tab with several busy panes lists each of them on a line of its own; `Each process in a tab` in Settings, Rail turns that off
- The menu of a session's row has `Mark as read` and `Mark as unread`, `Copy branch`, `Copy pull request link`, `Copy session as markdown` and `Archive older sessions`, and the funnel has `Archive all` and `Mark all as read`
- `⇧⌘E` in a Thread puts its session away (`Archive session`; `Unarchive session` brings it back); `Undo` stays for five seconds after an archive and `⌘Z` takes an archive back for seven, and `⇧⌘Z` puts it away again, as does `Redo` in the palette, which is listed straight after an Undo (a PC has the row and no key)
- A card on an earlier session's row lists its folder, computer, Worktree, agent with its model and where it was
- The tabs of the list can be put in order by `Manual`, `Updated`, `Created` or `Title`, the projects in order by hand, recent or created, and you can make sections of your own (`New section`) with a heading that renames in place
- A Thread that starts where no project is works in a folder of its own, and `Turn into project` makes that folder a project
- `⌥↓` and `⌥↑` walk from agent to agent in the order of the tabs, and `⌃Tab` opens a list of the recent agents that keeps its lit row while `⌃` is held
- `⌥⇧Tab` (on a PC `Alt+Shift+K`) goes back from the field of a Thread to the chips over it and, where there are none, to the strip of your messages, whichever agent it is; `⇧Tab` stays the key of the agent's mode
- `Recently used tabs, newest first` and `Recently used tabs, oldest first` list the open tabs by when they were in front; they have no key until you give one, and `Go to recent tab` goes back to the tab before
- `⇧⌘F` searches the text of the files of the project (words selected in a pane are typed for you), and `F4` and `⇧F4` walk the lines it found
- `⌘]` and `⌘[` step the one search to the next and the previous narrowing with the words kept, and `⇧⌘O`, `⌘O`, `⇧⌘S`, `⇧⌘B` and `⌘R` open it on tabs, projects, sessions, a file and the history of your commands
- Every row of the Settings pages is a line of the palette, `Keep the last text in the palette` lets the palette open with the last words selected, and a `Set shortcut` chip on a lit command gives it a key and says so at the foot with `Undo`
- The palette has `Focus filter`, `Refresh sessions`, `Set update channel...`, `Set update automation...` and `Copy debug info`, and `Show keyboard shortcuts` (`⌃⇧/`) lists every key of the window in the palette's own list
- A session that two files tell of, or that an agent lists twice, is one row and one Thread, the copy with the later time
- A Thread with no project shows its own folder as two words in the chip, the tab, the Sessions list and the `Turn into project` line, and the chip's tip says when the folder was made
- `Show panes in the palette` (Settings, Keyboard; off at first) lists the panes of a tab that has several, a row each, found by the pane's name, agent, folder or project and listed under `#` with the tabs

### Files and Changes

- One panel sits at the right beside the panes, with a switch between `Files` and `Changes`; `⌘B` opens it and `⇧⌘M` makes it fill the window
- The `...` in the head of that panel has `New file` and `New folder` on the Files tab, and `Fill the window` (then `Put the panel back`) on both tabs
- The Branch view says where the branch stands against its base: its pull request, whether it is ready to merge, the commits of its graph and what the checks say; one button says `Create pull request`, `Resolve conflicts` or `Merge`, and a quiet line has `Mark ready` or `Back to draft`
- The changes of the branch that you add to a Thread as context are read against the base you picked in the Branch view, and the line says which base
- A press on a commit of the graph shows the files it changed and then what it did to one of them, and `Into main` opens a menu of the other branches to compare with; a file that a commit or the branch renamed is one row with both paths
- `⌘F` over a change, or over a file or Markdown page that is open over the panes, opens a bar that counts and lights the places, with `Aa`, whole word and pattern switches; `Return` goes to the next place and `⇧Return` to the one before
- `⌘A` picks every line of a file or of a change, `⌃G` goes to a line of the file, and `Show git blame` puts who wrote each line beside the lines; `Copy remote URL` takes the picked lines with it
- `Previous file` stands beside `Next unviewed file` in the palette, `⌥J` goes to the next piece of a change, and `W` hides the lines that differ only in whitespace and says how many are hidden
- A long Markdown page has a list of its headings beside it, and the head of a turn's changes card opens or puts away every diff
- `⌥⌘.` opens the list of branches with the keyboard in its field
- `Changes` in a folder with no repository has a button that asks and starts one, and `Show ignored files` in Settings brings the ignored files into the Files panel
- A link in the Files tree is listed as a link, with a small chain after its name
- A file opens in the `Files` tab of the panel, at the right of the tree, and never covers its Thread at any width; one that has changed is read there as its diff, the same as in `Changes`
- `Open in` knows seven more editors, VSCodium, Trae, Positron, Void, Lapce, BBEdit and TextMate, in the Files panel's menu too, and an editor that is not installed still does not show
- Under the line about the checks, a failing check of an open pull request shows the first five notes that GitHub holds for it, a file, a line and a message each, with `More on GitHub` where there are more (the first three failing checks are read); a press on the chip of a pull request or a branch that the system cannot open says `Cursio could not open` and the address, never nothing
- In a folder that is in no git repository the Changes panel has a button `Start a git repository`, which asks first (the same press again) and makes the repository there; it is offered for a folder of this computer that is not the home folder or the top of a disk, and for other folders the words say what to run

### Tasks and Worktrees

- `Run task`, `Test task` and `Build task` (the palette, or the `…` menu of a pane in a Task) start the project's `dev`, `test` or `build` command in the Task's Worktree, in a tab of its own; Run gives each Task a port of its own in `PORT` and opens the Browser on it when the server is up, and `Stop task run` ends it
- A Task can begin on a branch that is there already (the third way of the chip in a new Thread, and `cursio worktree new NAME --on BRANCH`), and `Archive task` keeps a branch that Cursio did not make
- A Worktree that nobody has used for a number of days is cleaned up on the terms of the caps (nothing uncommitted, no commit that no remote has, not locked, no tab open): `worktree_idle_days`, off at 0, with `Clean up idle Tasks` and `Days without use` in Settings, Projects and a number of its own for each project
- A Project can cap how many Worktrees of Tasks it keeps and how much room they take together; both are off until a number is set
- The question of `Archive task` adds a line that says `It also stops` and how many programs the Threads of the Task left running and that go with it, names the first three and counts the rest
- Settings, Projects has `Command for a new Worktree`, which runs in each new Worktree once it is made and after the project's own setup (for ten minutes at most), and `Command before a Worktree is removed`, which runs in it just before it is taken away (two minutes at most); both see `CURSIO_WORKTREE`, `CURSIO_ROOT` and `CURSIO_TASK`, the Worktree is kept or taken away whether the command ends well or not, and a file of a project can never say either
- Settings, Projects has two caps on the Worktrees of Tasks, `Most Worktrees for each Project` and `Most room for all Worktrees, in GB`, both off at first: a look every half hour takes away the one used longest ago, only where Archive task would take it without asking (nothing uncommitted, no commit that no remote has, not locked, no tab open in it, not used in the last day), and its branch stays

### Settings

- A number or a choice that is not at its default has a `Reset` beside it, and `Copy link` on a found setting copies a `cursio://settings/PAGE/ROW` link that opens Settings at that row
- `Diagnostics` has four cards that stay shut until opened and read nothing while shut: `Events` (what the window, its links and the agents did, with `Copy` and `Clear`), `GPU`, `Connections` (every session server, this Mac and each Computer: up or being picked up again, since when, how fast it answers) and `Server console`
- `Diagnostics` has a `Storage` group that says how much disk Cursio keeps, by kind, and the rows `Log level` and `Window log`
- `Accounts` is a page of its own, with each agent's accounts in the order they are tried and how much of its limits each has used; `Show limits in the tab list` pins one line of limits for each agent at the foot of the list
- A project can work on an account of its own: in Settings, Agents the last row of the account block of an agent with two accounts or more picks a project and the account it works on, and `Same as the one in use` takes it back; a limit that a Thread of the project meets is noted against that account and does not move the account in use
- General has `Use trackpad gestures`, one switch for the pinch that zooms a pane and the swipe that puts the vertical tabs away, `Show app icon` (`Dock and menu bar`, `Dock only` or `Menu bar only`; with the last the Dock icon is there only while the window is shown), `Show window on launch`, `App icon artwork` and `Hide emails and custom model names`; the list of pages ends with `Docs`, and a round number stands on pages that have something to look at
- Appearance has `Diff colours`, `Glass amount`, `Interface font`, `Button order`, `Tint with theme` and `Animation style` (`Snappy`, `Natural` or `Off`), and Terminal has `Thinner text` and `Code font` with `Code size`
- The scheme sheet shows the contrast ratio of each pair, edits the sixteen colours of the terminal too and has a colour picker with a plane and two bars; `Import theme` keeps the colours of any file as a look, and the palette has `Change light theme...` and `Change dark theme...`
- Rows for the Thread: `Project order` (`By hand`, `Recent` or `Created`), `Diff view` (unified or split), `Thread text size` (`Small`, `Normal` or `Large`), `Pin the message at the top`, `Pin the to-dos at the top`, `Suggest next message` and the words of the commit and pull request asks
- `queue_send_now` says what `Send now` on a message that waits does: stop the turn and send it first, or take it into the turn at once
- The line round the pane in front is two points thick at first; in Settings, Terminal `Highlight the pane in front` turns it off, `Opacity of the line` draws it with less of its colour and `Rim light on the line` lets it run from its own colour at the top left corner of the pane to a lighter one at the bottom right
- Notifications has `Send a test` and a sound for each state, chosen from a list of eight with a `Play` button; Dictation has `Input device`, listens in the language of the keyboard and has a block `Words that send`
- `Notice position` (Settings, Notifications) puts the line that says what the window just did, with its `Undo` where it has one, at the bottom or the top of the panes, at the left, the middle or the right; it stays at the bottom middle until you change it
- A finish that nobody looked at makes one banner and one tone: the next finish of that pane makes none, while a question or a failure tells every time
- Keyboard has a filter box, and a key typed into it lists the commands that have it; every command of the palette can be given a key, and the key recorder says when a chord is one that the system keeps
- Agents has the order of the `+` menu and the agents left out of it, the models an agent shows and a typed model id, an agent's own program and flags, and a command that runs when a Worktree is made or taken away
- Settings has the Browser's search engine and default zoom, the branch prefix of new Tasks, the folder that holds the Worktrees, `Show ignored files` and a switch that leaves the agent's `Co-Authored-By` line out of a merge
- Projects has a name and a logo that are drawn wherever a project is drawn, a way to take a project out of Cursio's list and put it back, and which program opens each kind of file
- `Help and feedback` and `Open source licenses` are on the About page, and a computer can be renamed from its line
- An error field flashes red for a moment, and a select at the foot of a short page opens whole over the window's room
- `Help` has `Copy Diagnostics` (the palette's `Copy debug info`), a short text of what lately happened to the window for the clipboard, and a frame over 32 ms while a Thread scrolls is told in a log of slow frames in the window's data folder
- The list of pages in Settings begins with a line that says how the session server stands (`Server`, a dot and `Running`, `This window`, `Older build` or `Other build`), and each page has an icon tile in the colour of its group
- `cursio setting` reads and writes the settings file by each setting's id: `list` says each setting with what it is now (`--changed` only the ones the file sets, words narrow by the id), `get ID` says one, `set ID VALUE...` writes it as Settings does and refuses a value the file cannot take (nothing is written, exit 1), `reset ID` takes it out of the file so that its default answers, and `--json` is the same for a program to read
- `Open diagnostics` (`⇧⌘,`; `Alt+Shift+,` on a PC) opens Settings at the Diagnostics page
- `Ask first` in General has three switches, all off at first: `Ask before closing a running terminal`, `Ask before unpinning a tab` and `Ask before archiving a session`; the first press says what would happen and changes nothing, and the same press again, within a few seconds, goes on
- `Text smoothing` (Settings, Appearance; a Mac only; `System` or `Thinner`) says how a Mac draws pale text on a dark look: `Thinner` gives it the weight of its font, which is lighter, from the next start
- The palette has `Change line height...`, which asks for the adjustment in percent, `Change Terminal font weight...`, `Change Terminal font style...`, `Change sound volume...` and `Change notification position...`, which open a list of the values with the one in use ticked, and `Change cursor style`, which opens Settings at the Shape row
- The Settings window opens up to 1040 by 731 points where it used to stop at 820 by 680, and the page of an agent is as wide as its card leaves it, so the words beside a button break into fewer lines

### The window

- A right-click on the Cursio icon in the Dock (on a PC its button in the taskbar, as a Jump List) lists `New Thread` and `New Terminal`, then `Needs you` with up to six agents that wait, a press going to its pane, and `Recent Projects` with up to eight, a press opening one as a tab
- On a Mac, Spotlight finds the 300 newest Threads of the agents that keep session files by their name and their project, and Enter opens the Thread; only the name, the agent and the project are given to it, never the rest of the Thread
- Select words in any program and choose Services, `Ask the agent in Cursio` to start a Thread with them on its line; pick files and choose `Attach to a Cursio Thread` to send them with that Thread's next message
- A link that begins with `cursio://` opens a folder, starts a Thread of a named agent with a text, or goes to a Thread, a review, a setting or a server of tools; `cursio ADDRESS` does the same from a terminal, and `⇧⌘C` copies the link of a Thread, which may name a message
- `Move to window` takes an agent out of the window into a window of its own, with its words and its place kept; closing that window gives the agent back as a tab where its tab stood
- A tab of a shell, a Thread or a Browser let go far from its row becomes a window of its own, with its program held and its page kept; closing the window gives it back, and the picture of the tab grows into the window it would become
- `Mark as unread` on any tab or pane (`⌥⌘U`; its line is in the menu of a tab and of a pane's head) gives its tab the dot and the count that an agent's mark has, until you look at the pane again; the marks are kept over a restart
- A tab that is not in front asks before it is closed about an answer that was not seen, a mark by hand and new output of a shell, one line each, besides the agents that wait or work
- A whole tab can be put into the tab in front with `Move into current tab` in a tab's menu, or from an offer over the panes while a tab is carried, and a pane let go on the strip lands as a plate
- A strip that hides comes as capsules, the tabs in one and the project's chip and the buttons in one each
- A tab behind says its agent's line in the place of its title for five seconds, and a capsule after a tab's title says the state in a word
- The pill of the picked tab is one plate that glides from tab to tab, and a carried tab stays with its row on a rubber band
- `⌥⌘B` shows what the window hides at the top for three seconds (a Mac only), `⌥⇧⌘T` draws the head of every pane whole for three seconds (a Mac only), and a pane can stand on a layer of glass of its own (`Pane glass`, tried on the panes first)
- The View menu has submenus of choices with a tick on what the window wears now
- On macOS 26 the window's three round buttons are drawn at 14 points, as in the system's own windows, where they were 12, and they stand in the middle of their capsule, where they were a point below it; a Mac with an older system draws nothing differently
- The Help menu has a `Cursio Guide` line, which opens the guide that `Open the guide` opens in the palette
- The one search finds a row by words typed in any order when no field holds them whole, so `tab new` finds `New tab` (at most eight words)
- The `Quick Entry` bar says `That pane has gone: sending to` and where the words will go, when the pane you picked ended before you sent, instead of switching to another agent without a word
- On the first screen the cross says `Skip` with `Esc` when you rest on it, the line `Looking for your agents` has a ring that turns until they have answered, and a `Return` or `Space` that is held acts once, not at every repeat

### The rail

- Every pane of a tab is a row under it in the list, the rows of a heading fold and unfold over 200 ms, and the foot of the list is a filter pill whose words narrow the tabs, the other computers and the sessions
- A tab that is carried leaves the list and a hole opens where a drop would put it, the rows move aside and the row settles when it is let go, and tabs that are marked together travel as one block in the list and in the strip
- A right press on one of several chosen tabs opens the menu of the group: `Mute 2 tabs` (or `Unmute 2 tabs`), `Move 2 tabs up` and `Move 2 tabs down` in the list or `left` and `right` along the strip, `Move 2 tabs into current tab` and `Close 2 tabs`; the lines that are for one tab alone are not offered
- `Sidebar text size` (Settings, Appearance) sets the text of the list's rows from 11 to 15 points, the system's size until you pick one; the list fades its rows at an edge that more rows continue past, and puts a row it scrolls to 22 points in from the edge, clear of the fade
- Tab icons have `Tab icon tint` and `Tab icon count`, the word `Ink` on Shell icons, `Show activity in tabs` and `Words on tabs`, and a picture of a stack of three cards under `Icons` in Appearance
- A tab's title waits out a burst of changes and the first real title comes in with a fade
- The number of a pull request and a tick stand after a tab's name in the list
- `Switch tabs with the wheel` (Settings, Appearance; off at first) lets a scroll over the vertical tab list walk the tabs, one for each notch of a wheel or each 40 points of a trackpad, and stop at the first and the last; a click that only wakes the window leaves the selection alone, and `Esc` puts one layer away
- The list folds and opens on one curve of 300 ms and the panes follow its edge frame by frame, the program in a pane being told its new size once
- With the window's top buttons shown on hover, the first row of the list stands at the top of the window at rest and slides down when the pointer brings the buttons
- Holding `⌘` for 0.7 seconds (it was 0.4) shows the number of its key on each of the first nine tabs, and `tab_numbers` is on at first
- `Tab position` (Settings, Appearance) is four cards, a small window of the look in use for `Top`, `Bottom`, `Left` and `Right`, and a note says that `Tabs` and `Tab position` are one choice, seen two ways
- `Show back and forward buttons` (`nav_buttons`, Settings, Appearance; off at first) puts a capsule of Back and Forward in the top bar and in the head of the vertical list: a press goes one place as `⌥⌘[` and `⌥⌘]` do, a press held for 0.4 seconds lists the places that way, the tab and the pane of each with the nearest first, and a badge counts the steps of a run of presses for two seconds
- A tab's menu has `Move tab left` and `Move tab right` (the menu of a row in the list has `Move tab up` and `Move tab down`); they move the tab the menu was opened on, and a tab that has no place to go that way does not get the line
- Closing tabs one after another keeps the others at their widths until the pointer leaves the strip, so the next close button is under it; a tab carried to either end of the strip scrolls it by itself, faster nearer the end; and a pane let go on the strip or on the list shows where its tab will stand and puts it there
- With the tabs along the top, the bar has an `Activity` button (an eye) that opens a card of what the agents do, with the rows of the funnel's list; a press on a row brings that tab to the front, and a pull of the card's head takes it off the bar, to stay where you let go, with a close of its own
- Closing a tab or a pane that has an agent at work asks with a card under the tab's chip (at the pointer where the tabs are a list) instead of one line in the pane: `Close this tab?` (or `Close this pane?`) names each program and how it stands, what waits first, then what works, then what ended unseen, and has `Cancel` (`Esc`), `Go to pane` (`Return`) and `Close`; the tab is dimmed while the card is up
- On the Board a middle press on the card of an agent that works or waits asks `Close this tab?` and the Board stays under the question: `Cancel` and `Esc` give the keyboard back to the Board, and `Close` leaves it standing with the next tab in front

### Agents

- Claude Code and Codex run on newer adapters (0.112.0 and 2.12.0), which list a Thread's options in another order, so Cursio finds the mode, the model, the effort and Fast mode by what each is and never by where it stands in the list; the model list says each model's own levels of effort before the model is picked
- `Fence OpenCode, omp and Pi` (Settings, Agents, More) starts the three agents that have no sandbox of their own inside a Mac's Seatbelt profile
- A press of a switch that cannot switch says why in one quiet line, naming the agent
- `Show Thread` on an agent's own screen waits up to 20 seconds for the agent to say which conversation the screen was in, and a Thread that begins anew says what happened; an Antigravity screen whose turn was refused on the account is not at work
- `/exit` and `/quit` close the pane of the Thread as a press on its cross does, and omp's `/logout` opens a window of the accounts it has a login for and signs the one you pick out
- A subagent that an agent runs by itself is one card from the first one, in place of a group card
- The commands that Cursor Agent runs in sessions of their own end with its Thread: when the agent is let go of, when a signal ends its program, when its program ends and when the server hangs up its pane
- `Show agents that run outside Cursio` (Settings, Rail; off at first) lists on the rail the agents that tell Cursio about themselves through hooks, such as chats of Cursor and sessions in iTerm or over ssh, and a chat of Cursor that runs Claude's hook is told as Cursor Agent
- Grok's models are read from its answer to initialize, so its menu lists them before a Thread of it exists, and its MCP group is on its card, so Customize lists its servers and the Library gives it servers
- Hermes Agent has hooks (not on a PC): `cursio hooks install` writes one block of its own settings file between two marker lines and adds only its own pairs of event and command to the file that Hermes reads before it runs a hook, so that its tabs say when it works, waits or asks; Cursio never turns on Hermes's own automatic accept, refuses in words where the file has a `hooks:` of its own, and `uninstall` takes out only what it put in; a Hermes Thread is given up to two minutes to start
- Hermes Agent is given Cursio's tools as one entry between two marker lines in its own list of servers, written only where it has none of its own (it says so in words where it has), Customize lists its servers, the sessions that a person had in Hermes's own screen are listed too, and a Thread of Hermes is given up to two minutes to start, since its launcher first syncs its dependencies
- The notice of a newer agent now covers Droid, Hermes Agent, dsh, Devin and Antigravity: each is asked at its own place for its newest version, and the card's line to update is `droid update`, `hermes update`, `devin update` or `agy update` (dsh has none)
- omp 19.1.0 asks with a form that is a page of HTML: Cursio shows it as one card, checks the answer by omp's own rules before anything is sent, and a form that is cancelled says in the Thread that the turn is over
- For Grok, Antigravity, Gemini CLI and Devin the sign-in page ends in a code that a Thread has no place for, so `Sign in` on their cards runs the agent's own sign-in line in the pane's terminal, where the code goes in, and the Thread is back when the line ends (a key of your own is still asked in the Thread); while an agent signs itself in, a line over the field says so and offers `Sign in at the terminal` for a page that asks for a code
- When omp ends at once because its Bun is too old, the Thread says which Bun omp needs, which one it found and the way to upgrade it (`bun upgrade`), in place of omp's own line
- A Claude Code Thread whose agent has asked to be woken later or has set a job that repeats is not put to sleep by `Let idle Threads sleep` while one is still to come

### Usage and limits

- A Task can have a budget (Settings, `Usage and limits`, `Task budget`): its agent is stopped once the Task has cost that much, and the Thread asks before it sends more
- `Show limits in the tab list` pins one quiet line of limits for each agent whose plan Cursio reads at the foot of the list: its mark, a thin meter and the two windows that press most; a press on it opens `Usage and limits`
- The limits card of Antigravity (Settings, `Usage and limits`) has a refresh sign: a press runs the agent's own usage report once, for thirty seconds at most, and shows its quotas folded into the windows by when they reset (within five hours, within a week, later); a report with no quota line says no quotas, and no sign-in, no answer in time and an error of the program are said in words on the card's head
- A Claude Code that runs in a Terminal pane on one of the profiles of `Accounts` gives that account its usage bars too, where only a Thread's run did

### Helpers and Managers

- A Manager keeps notes for each Project: `cursio project notes` reads them and `notes add` puts a line in, and Cursio adds a line when a helper starts, finishes, fails or asks, so a Manager that comes back after a restart knows where the work was
- A Terminal Manager's head has a chip that counts its helpers and those that ask, with a card of them in the order of need, `Beside` and `To tab` to open one, and `Close done helpers` on its tab
- The strip of tabs along the top has one chip after a Manager's tab that counts its helpers and those that ask; it opens a list of them in the order of need, and quiet helpers leave the strip while those that ask stay
- Several chosen agent tabs carried together onto a Manager join it one after the other, as one tab does

### Browser

- A thin line along the foot of the address shows while a page loads, `Ask agent` stands beside `Try again` on a page that did not load, and `Shift` with the reload key reloads from the server (`Hard reload` in the palette)
- A page that could not be reached says `Can't reach` and the host of its address, with the reason in one line under it (`This page could not be opened` where the address has no host)
- The element picker picks a button that is disabled, a pick that is on ends when another page of the Browser comes in front, and a press on a control of the window ends it as `Esc` does, saying `Stopped selecting an element`
- The element picker (`Select an element`) in a Browser tab that has no Thread copies the element's words, says `Copied the element: this tab has no Thread to add it to`, and hints `Click an element to copy it`; with a Thread in the tab the hint is `Click an element to add it to the Thread`
- A Browser pane that is first drawn after an agent opened a page stands on the agent's browser, and the chip that goes to the agent's browser has a dot while the agent is at work in it and your pages are in front
- With the list put away, the globe at the left of a Browser pane's head is not drawn at rest

### Computers

- A right press on a computer's heading in the list opens a menu to reconnect it, answer ssh in a Terminal tab, edit it in Settings or remove it, and the fold of a heading is kept by the computer's name
- ssh's own question (a password, a passphrase, a yes to a new host key) is answered in the window, and Cursio's own ssh leaves out the port forwards that your ssh config names
- `Open SSH config file` is a line of the palette, and a new tab asks nothing about where: a Computer is a place you go to
- Settings, Computers has a picture for each computer, a field over the list from five computers on, `Show in the tab list` for each, and the SSH agent block with `System`, `On this Mac` and `Custom`; while this Mac is the only computer the page says what a computer is for
- The funnel's menu has a block for computers: `All computers`, `Only online` and a line for each computer that shows it or leaves it out
- `New Thread on computer...` (`⌥⇧⌘N`; no key on a PC) lists the front computer first, then this Mac and the others in the order of Settings; a pick brings that computer to the front, or opens it, and starts a New Thread there; it is a line of the Shell menu too

### Plugins and tools

- A plugin can be a few files of Luau code with no program and no build (`kind = "luau"`): the window runs it in a small sandbox, it draws chips and panels, and `cursio plugin check DIR` loads a plugin's folder as an install does and runs the code once
- A plugin can be a Python or a Node script: `cursio plugin new ID --python` or `--node` makes one that runs as it is (Python 3.8 or newer, Node 18 or newer, nothing to build), with the same host calls and events as a Rust one; `--rust` is still the default, and `cursio plugin --skill` and the `cursio-plugins` skill of the Library tell an agent which language to pick
- A plugin may put one quiet line under the field of every Thread and an item in the menu of every pane's head, and a plugin that is a program can ask for a line or a choice in the one search
- Project Grounds comes with the app and stands as `Included` in Settings, Plugins, with `Turn off` and no `Remove`: eight painted scenes (dawn, dusk, night, paper, fjord, dunes, harbor, forest) for the empty Thread, and `Scene parallax` (`Off`, `Subtle`, `Normal`, `Deep`) says how far the layers follow the pointer
- Settings, Tools lists every agent, the ones on this Mac first: one that is not installed says `Not installed`, one that is here and cannot be given Cursio's tools says why in one line under its name, and Droid, Antigravity and Gemini CLI can now be given them, each by its own `mcp add` command
- `cursio workflow` keeps where a run of several steps stands in the session server, so that it outlives a restart of Cursio (a run that was at work then is read back as `interrupted`, and its agent takes it up again with `cursio workflow resume`), and the Thread shows the run in its `Agents` card with `Stop` and `Continue`
- The scripting guide has a recipe for the Shortcuts app: its `Run Shell Script` action runs `cursio ps`, `cursio send` and `cursio run` to list the panes, type into one and read what a command wrote
- What you turn on of a Python or a Node plugin is its script files, the copy of the SDK among them, so one that has script files beside its program asks to be turned on once more, and an edit of any of them asks again

### Keys

- On a Mac `Close tab` is `⌥⌘W` and `⇧⌘W` is `Close window`, next and previous tab are `⇧⌘]` and `⇧⌘[`, and `⌃Tab` opens the list of recent agents; the first start of this version asks for each of them that you did not change, `Keep` the old key or `Use` the new one
- One key can run several commands one after another (`[[key_commands]]`), `Key sequence hints` (Settings, Keyboard) turns off the small card that lists what the next key does, and the key recorder says when a chord is one that the system keeps
- `⌃J` and `⌃K` move the highlight of the palette's lists as `⌃N` and `⌃P` do, and `⌘Return` on a command that has a key goes to the recorder of that key

### Looks

- Eight looks of Cursio's own colours (Ember, Moss, Graphite, Amethyst, Rosewood, Lagoon, Wisteria, Pebble) join the list, and Cursio Dark has a neutral grey with a light blue accent
- The looks of the window are one block in Settings, Appearance, with a strip of cards for Light Mode and one for Dark Mode
- The panes of a tab can stand on one `Sheet` cut by thin lines (`Panes stand on` in Settings, Terminal; the other choice is `Cards`): `Lines of a sheet` runs them `Between panes` or `Top to bottom` of the window and `Tone of the lines` makes them `Automatic`, `Darker` or `Lighter` than the surface; a Classic card casts one soft shadow in Dark and in Light
- `Extended palette in dark themes` and `Extended palette in light themes` (Settings, Terminal) make the colours 16 to 255 of a program's palette from the look in use, in place of xterm's fixed ones

### Language

- The window's words are English unless `Display language` (Settings, General; `language` in the file) says `Русский` or `Automatic`, and Russian covers about half of the window's texts (3,800 rows in place of about 140); a place that has no Russian words yet stays English
- `Display language` (Settings, General) is `English`, `Русский` or `Automatic`, and a quiet line under it says that the choice applies the next time Cursio opens

### Updates

- General opens with an `Updates` card that checks for updates and says when it last checked, and `Update channel` says under it the line of the channel that is chosen, in place of one line for both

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
- `tab_icon_colour` (`always`, `active_panes`, `active_tabs` or `never`) says when the icon of a tab shows its colour, `tabs_fill` stretches the tabs of the strip to equal widths, and `shell_icons` (`drawn` or `plain`) says what a pane with no agent wears; twelve more programs have a drawn icon. `tab_numbers` shows the number of its key on each of the first nine tabs while ⌘ is held for 0.4 s, and `tab_bounce` hops the icon of a tab behind when its agent ends its turn or asks; both are off at first.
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
