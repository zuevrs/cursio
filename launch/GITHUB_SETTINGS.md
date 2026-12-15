# GitHub settings for `zuevrs/cursio`

What the repository's page is set to when it is opened. Nothing in this file is applied by a script: the owner sets each item by hand, or with the
commands at the end, and reads the two pinned texts and the ten issues before they go up.

## The About box

**Description** (the README's own three sentences, 332 characters; the limit is 350):

```
Cursio is an ADE for the agents you already use: Claude Code, Codex, Gemini CLI, Cursor Agent, Antigravity and eight more coding agents. Each has its Thread and its own terminal one key away, and you keep them side by side, in tabs or floating. It is fast and native, written in Rust, for the Mac and for Windows 11 (a first build).
```

**Website:** `https://cursio.dev`

**Topics** (19; the limit is 20): `rust`, `gpui`, `macos`, `windows`, `agentic-coding`, `developer-tools`, `coding-agents`, `claude-code`, `codex`, `gemini-cli`, `opencode`,
`cursor-agent`, `ai-agents`, `agent-orchestration`, `developer-tools`, `native-app`, `agentic-coding`, `mcp`, `acp`.

**Features:** Issues on. Discussions on. Private vulnerability reporting stays on, because `SECURITY.md` sends people to it.

**Social preview:** Settings, General, Social preview, Edit, then upload `docs/img/social-preview.png` (1280 by 640, under 1 MB; `sh launch/check_preview.sh` checks both).

## Discussions

Four categories, in this order:

| Category | Format | Who posts |
| --- | --- | --- |
| Announcements | Announcement | Maintainers only: a release, a change of plan |
| Q&A | Question and answer | Anyone; an answer can be marked |
| Ideas | Open-ended | Anyone |
| Show and tell | Open-ended | Anyone: a setup, a script, a picture of a Board |

Delete the default "General" and "Polls" so that there are four doors and no more.

## Labels

| Label | Colour | Description |
| --- | --- | --- |
| `bug` | `d73a4a` | Something does not work as it says |
| `enhancement` | `a2eeef` | A new thing, or a better one |
| `good first issue` | `7057ff` | Small, with the file and a test to write: a good first change |
| `help wanted` | `008672` | We would like a hand with this one |
| `agent: Claude Code` | `ededed` | Concerns Claude Code |
| `agent: Codex` | `ededed` | Concerns Codex |
| `agent: Gemini CLI` | `ededed` | Concerns Gemini CLI |
| `agent: Cursor Agent` | `ededed` | Concerns Cursor Agent |
| `agent: OpenCode` | `ededed` | Concerns OpenCode |
| `agent: Grok` | `ededed` | Concerns Grok |
| `agent: omp` | `ededed` | Concerns omp |
| `agent: pi` | `ededed` | Concerns pi |
| `agent: dsh` | `ededed` | Concerns dsh |

The issue forms (`.github/ISSUE_TEMPLATE/bug.yml`, `feature.yml`) put `bug` and `enhancement` on what is sent through them; the nine `agent:` labels are put on by hand.

## Two pinned issues

### Roadmap

Labels: none. Pin it first.

Cursio is an alpha, and this is where it is going. It is short, it has no dates, and it changes when we do.

**Here now.** A Mac with Apple silicon and macOS 15 or newer. Claude Code, Codex, Gemini CLI, Cursor Agent, OpenCode, Grok, omp, pi and dsh, in tabs and panes, as a Terminal or a Thread, and a Board for a Manager and its helpers. Install with `curl -fsSL https://cursio.dev/install.sh | sh`, or take the disk image from Releases.

**Waiting.**
- Signing and notarization with an Apple developer account, so that macOS does not stop the first start. Not yet.
- A Homebrew cask, after signing.
- Windows. A first build for 64-bit Windows 11 exists, and `docs/WINDOWS.md` says what does not work yet.
- A build for Macs with an Intel processor. It is made when somebody asks for it: say so in an issue.

**Not planned.** A window for Linux. A phone app.

**Tell us.** What should come first? Answer here or open an issue. How many people ask for a thing tells us what to do first.

### Which agent should be next?

Labels: none. Pin it second.

Cursio works with Claude Code, Codex, Gemini CLI, Cursor Agent, OpenCode, Grok, omp, pi and dsh. Which coding agent do you use that is not on that list?

Answer in a comment, with whatever of this you know:
- its name, and where to get it;
- the command that starts it;
- how you give it a first message from a terminal;
- whether it speaks the Agent Client Protocol, or has hooks, or neither;
- how often you use it.

A thumbs-up on someone's comment counts as a vote. We read all of it, and we cannot promise an order: how many people ask is what decides.

## Ten first issues

Each is a fault or a small polish that is known to the file and the line, touches one or two files, and has a test that fails before the change. Line numbers are of the tree
at commit `83802c39f` (2026-11-15); if one has moved, search for the name. Each gets the label `good first issue`, and the second label is on its line. How to build and run
a test is in `CONTRIBUTING.md`. Seven carry `bug` and three `enhancement`; none needs a new design.

### 1. `cursio sessions` leaves four of its flags out of the shell completions

Labels: `bug`, `good first issue`

**Where.** `src/completions.rs:171-176` lists the flags of `sessions`. `src/sessions/cli.rs:15-30` is the command's own usage text (the private `USAGE`).

**What happens.** The completion row has `--all`, `--product`, `--json`, `--machine`, `--find` and `--help`. The usage text also has `--root`, `--within`, `--limit` and `--archived`, so a shell offers four flags fewer than the command takes.

**What to do.** Add the four flags to the row.

**The test, written first.** Every `--flag` in the usage text of `sessions` is in its completion row. It fails today. Make `USAGE` `pub(crate)` so that the test can read it.

### 2. The note "No tab was closed lately" is drawn as an error

Labels: `bug`, `good first issue`

**Where.** `src/workspace/tab_ops.rs:1019` and `src/workspace/palette.rs:441`. Both call `say_here("No tab was closed lately".to_string(), true, cx)`. The `true` is `bad` (`src/workspace/attention.rs:840`): it draws the note with the red warning mark and keeps it on screen for the long time of a fault.

**What happens.** Reopen closed tab (⇧⌘T, or the same command in the palette) with no closed tab shows a red error. Nothing went wrong: it is a note.

**What to do.** Pass `false` at the two lines. Leave the other `say_here(.., true, ..)` calls alone unless you can say why they are notes too.

**The test, written first.** After the command, the window's note says `No tab was closed lately` and is not a fault. `note_of` in `src/workspace/agent_switch_refusals_tests.rs:20` reads a note and its `bad` flag; use its shape.

### 3. Customize cuts a description in the middle of a sentence

Labels: `bug`, `good first issue`

**Where.** `src/customize.rs:41` (`MOST_ABOUT = 100`), `clean` at `:418-421`, and the line that draws the first row at `:428-429`.

**What happens.** The first row of Customize shows a description cut at 100 letters with no ellipsis, for example `Use only when the user asks you to`, which reads as if the sentence ended there.

**What to do.** Either keep the line to the row's own limit and let the row's ellipsis cut it, or make `clean` add an ellipsis where it cuts. The smaller change is the better one. Keep cutting with `graphemes::head`, so that an emoji or a letter with its accents is never cut in half.

**The test, written first.** A description of more than 100 letters comes out of `clean` ending in an ellipsis (or whole, with the ellipsis left to the row), and a description of 100 or fewer comes out as it went in.

### 4. The prompt field of New automation only says "Optional"

Labels: `enhancement`, `good first issue`

**Where.** `src/settings_ui/schedule_form.rs:455`: `field("Optional", theme, window, cx)`. The project field two lines above says `Optional, like ~/app`. The same file already has an example of a prompt at `:306` and `:1181`: `Summarize open PRs and failing checks`.

**What happens.** The field under the heading `What` does not say that it is for what the agent should do.

**What to do.** Give it a placeholder that says so, with the example the file already has.

**The test, written first.** The placeholder is not the bare word `Optional`. The window tests of this form are in `src/settings_ui/window_tests/automations.rs`; if the placeholder cannot be read there, put the text in a `const` and test the `const`.

### 5. A message of up to a million parts is still read from an agent

Labels: `bug`, `good first issue`

**Where.** `src/acp/wire.rs:150`: `pub const MOST_PARTS: usize = 1 << 20;`. It is used at `wire.rs:186` and at `src/acp/cli.rs:268-270`. (There is another `MOST_PARTS` in `src/chat_ui/visual.rs`; it is not this one.)

**What happens.** A line counts one part for each `[`, `{` and `,` that is not inside a text, and a line of up to 1,048,576 parts is still read. We measured about 413 MiB held at once for one line of 12 MB, so a single hostile line could use that much.

**What to do.** Lower the constant to 262,144 (about 105 MiB at most), and mend the numbers in the comment above it. A line beyond it is already told as plain talk and not read (`cli.rs:269-270`).

**The test, written first.** A line of 262,145 parts is refused and one of 262,144 is read. The tests for hostile lines are in `src/acp/tests/hostile_bounds.rs`.

### 6. `docs/INSTALL.md` does not mention the one-line installer

Labels: `enhancement`, `good first issue`

**Where.** `docs/INSTALL.md`, sections `## 1. Download` (line 9) and `## 2. Install` (line 19). The line is in the README under `## Install`, and `release/install.sh` is the script.

**What happens.** A person who reads the install page finds the disk image only, and not the one line that does it.

**What to do.** Add the line `curl -fsSL https://cursio.dev/install.sh | sh` to section 1 or 2, with one sentence that says what it does (it fetches the release's own disk image, checks it against its checksum and puts Cursio in Applications, asks for no password and changes no file of your shell) and the words `macOS 15 or newer, Apple silicon`. Keep section 6 true: the script is run by the person, not by Cursio.

**The test, written first.** A test that `docs/INSTALL.md` has the command. Then `sh docs/check_links.sh` and `cargo test --locked --release --features offscreen docs_` stay green (the docs tests hold these pages to short sentences).

### 7. The empty `@` menu shows seven rows and can have more

Labels: `enhancement`, `good first issue`

**Where.** `src/chat_ui.rs:435`: `const OFFERS_SHOWN: usize = 7;`. It is used by `src/chat_ui/newroom.rs:429-441` and by the tests `src/chat_ui/tests/offers_room.rs:17` and `src/chat_ui/window_tests/at_thread.rs:105-122`, whose comment says that seven rows are shown.

**What happens.** With a terminal beside the Thread the empty `@` menu has one more row (`src/chat_ui/view_offers.rs:234` offers `terminal`), and it comes to eight. The list shows seven, so the eighth, `@thread:`, and the files are behind a scroll.

**What to do.** Show eight rows. Mend what says seven, in `at_thread.rs` and in the comments. The pictures of this menu change by one row: a maintainer redraws them when the change is merged, so you do not need to.

**The test, written first.** With a terminal beside the Thread, every row of the empty `@` menu is in sight. It fails while the constant is 7.

### 8. `Cursor Agent` touches the right edge of its tile on the start page

Labels: `bug`, `good first issue`

**Where.** `src/chat_ui/start_page.rs:58` (`TILE_W = 112.0`) and `:66` (`CHIP_RIGHT = 2.0`). The comment above them says a name of 72 points fits in the 75 that are left; the real font is wider. The tile uses both at `:737-740`.

**What happens.** The label `Cursor Agent` ends 2 points from the tile's right edge at every width. The other names have room.

**What to do.** Make the tile 120 points wide, or the right rim 8. Either is fine; check that the row of tiles still fits in the narrowest pane (`most_in_a_row` uses `TILE_W`, `:198`).

**The test, written first.** In a window test, the right edge of the name is at least 6 points inside its tile. Give the name a probe name if it has none (`chat-new-branch` on `:666` shows how).

### 9. Stop answers the questions before it tells the agent to cancel

Labels: `bug`, `good first issue`, `help wanted`

**Where.** `cancel_turn` in `src/acp/engine/turns.rs:450`. It answers the questions that are waiting (`:501`) and the answers it kept (`:506`) and only then queues `session/cancel` (`:524`).

**What happens.** An agent that ends its turn when its question is answered makes the Thread show the turn as finished, though the person pressed Stop.

**What to do.** Queue `session/cancel` before the answers go out.

**The test, written first.** Use a stand-in agent that ends its turn the moment an answer reaches it: today the turn ends as finished, after the change as stopped. The tests of turns are in `src/acp/tests/turns.rs`.

### 10. The menu of a pane's head is cut off in a short window

Labels: `bug`, `good first issue`, `help wanted`

**Where.** `open_menu_lines` in `src/workspace/menus.rs:451`: it builds the menu with `menu.min_w(px(268.0))` (`:457`) and no height. The Customize menu shows the way, in `src/workspace/customize_view.rs:411-414`: the height is what the window leaves under the pointer, and the menu calls `.max_h(px(most)).scrollable(true)`.

**What happens.** The menu behind the `...` in a pane's head is taller than a window 640 points high, and its last lines (Browser, Automations, Usage and limits, Settings, Close pane) cannot be reached.

**What to do.** Give it the same two calls, with the window's height less a margin.

**The test, written first.** Open the menu in a window 640 points high: its bottom is inside the window. Please say in the issue that you take it: this menu is being reworked, and we will tell you where the change should land.

## Release notes

The template of the text of a release (the title is `Cursio VERSION`):

```
One sentence: what this release is for.

### New
- 

### Fixed
- 

### Known problems
- 

### Install
curl -fsSL https://cursio.dev/install.sh | sh

Or take `Cursio-VERSION-arm64.dmg` below, open it and drag Cursio onto Applications. You need a Mac with Apple silicon and macOS 15 or newer.
If this version is not signed yet, macOS stops it once: docs/INSTALL.md has the steps.

### Files
`Cursio-VERSION-arm64.dmg`, `Cursio-VERSION-arm64.dmg.sha256`, `SHA256SUMS`, `THIRD-PARTY-LICENSES.txt` and `INSTALL.md`.
Check the disk image with `shasum -a 256 -c Cursio-VERSION-arm64.dmg.sha256` in the folder that holds both.
```

## To apply later (not run)

```sh
gh repo edit zuevrs/cursio --homepage https://cursio.dev --enable-discussions \
  --description "Cursio is an ADE for the agents you already use: Claude Code, Codex, Gemini CLI, Cursor Agent, Antigravity and eight more coding agents. Each has its Thread and its own terminal one key away, and you keep them side by side, in tabs or floating. It is fast and native, written in Rust, for the Mac and for Windows 11 (a first build)." \
  --add-topic rust --add-topic gpui --add-topic macos --add-topic windows --add-topic agentic-coding --add-topic developer-tools --add-topic coding-agents \
  --add-topic claude-code --add-topic codex --add-topic gemini-cli --add-topic opencode --add-topic cursor-agent --add-topic ai-agents \
  --add-topic agent-orchestration --add-topic developer-tools --add-topic native-app --add-topic agentic-coding --add-topic mcp --add-topic acp
gh label create "agent: Claude Code" --repo zuevrs/cursio --color ededed --description "Concerns Claude Code"
```

The discussion categories, the pinned issues and the social preview are set on the website: `gh` has no command for them.
