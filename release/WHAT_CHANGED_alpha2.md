## What changed

- A new tab, the plus button and ⌘T now open a Thread with the agent you used last in the project; a Terminal is ⌥⌘T, and `new_tab = "terminal"` in the config file gives ⌘T back to the Terminal.
- The agent is chosen inside the Thread, and a Thread that has already begun goes on in the same pane with another agent, with the old messages kept above a `Continued with` divider.
- `Ask on the side` (⌘;) asks a question about a Thread in a read-only fork of its session, so the question and its answer are not added to the Thread.
- `@` in a Thread's field also offers the project's earlier Threads, and the one you pick goes to the agent as a short excerpt.
- A turn that fails before the agent has said anything is sent again by itself, after 8, 16 and 32 seconds at most, and a Thread that has been quiet for 30 minutes lets its agent go to save memory; both can be turned off in Settings, Agents, More.
- A Thread opened on an earlier session of Claude Code, Codex, omp or pi shows its last eight exchanges at once.
- The one search also finds a message by the words said in a Thread and opens that Thread at the message.
- Changes has a picker of a Thread's turns, files that can be ticked as viewed (⌥⌘V goes to the next), and more lines around a change with `z`; a CSV file opens as a table and a PDF as its pages.
- A pull request can fix its failing checks and comments, and merge when green, with two switches that are off until you turn them on; `Write it for me` writes the message of a commit or pull request, and `Clean up branches` takes away the merged ones.
- A helper that may write now works in a Worktree of its own, the Board lists a Manager's finished helpers with a `Bring back` button, and a helper never starts with more power than its Manager has now.
- Terminal: the cursor's shape, blink and fade, smooth scrolling and its speed, Secure Keyboard Entry, a progress bar for programs that report one, `Restart shell`, `Open scrollback in editor` and folding of long output.
- Settings: a Keyboard page with presets of Ghostty, kitty and tmux and keys that are a modifier tapped twice, settings that can differ for one Project, `Keep the Mac awake`, buttons on banners, and a notice when an agent's limit resets.
- Panes: `Park pane`, `Picture in picture` and one menu on a right click, keys to resize and move a pane, a lock for a Project's tabs, and a window that stays open when the last tab is closed.
- omp has windows of its own for `/resume`, `/model`, `/settings`, `/history` and `/tree` with its rewind, dsh is given Cursio's tools and can ask you questions, and the models of routers show the mark of their company.
- A Computer that does not answer says so quietly and offers `Retry now`, and what you type there shows at once, dim, while the link is slow.
- A plugin you approved needs approving again when a program file it runs changes, and the first Thread in a folder whose `.mcp.json` names tool programs asks once before they start.
- On the command line, `cursio .` and `cursio -e COMMAND` open a folder or run a command in a tab, the `Command line` row in Settings puts `cursio` on your PATH, `cursio git checks --wait` waits for the checks of a pull request, and every command answers `--help`.
- `Continue` on the first screen puts the adapters of Claude Code, Codex and pi on your Mac, and the first start after an update shows what is new.

Everything: CHANGELOG.md
