# Plugins that draw by themselves

A plugin is a folder with a `plugin.toml` in it. Most plugins are programs that Cursio starts and talks to. A plugin of kind `luau` is a few files of Luau code instead. Cursio runs the code inside its own window, in a small sandbox, so no program is started and nothing is built.

This page is for the person who writes one. It lists everything the code can use, and it ends with a plugin to copy. The blocks of an answer that a plugin draws, such as a chart, a table or a diagram, have [a page of their own](plugin-blocks.md).

## Where this stands

- The engine, the limits and everything on this page are in Cursio, and `cursio plugin check` runs a plugin of this kind with them.
- The window runs the code of a plugin of this kind that you turned on and approved. It reads the plugin's folder on the computer that the window is on, once, and runs the files that it read: a file that is edited, added or taken away after you approved the plugin is code that nobody approved, so the plugin needs approval again and the changed file never runs in place of the approved one. The same holds before the approval: a yes on the card, or the id typed for `cursio plugin enable`, is for the manifest and the code that were shown, and a plugin that is written again after that is not turned on until you have been shown it as it is now. Nothing is sent from one computer to another. A window that shows another Computer runs none of that Computer's plugins, and their cards say so.
- What the code draws comes to the window as what a program's does: a chip with `cursio.place`, a panel with `cursio.panel`. A button, a chip or a row of the search that names a command of the plugin calls the function of the same name in the code, with `-` written as `_` (`open-board` calls `open_board`), and gives it `{ pane = N }`, the pane it was pressed in. A command that has no function in the code is told to the person as a command that did not run.
- A plugin whose code fails stands `failed` on its card with the words, and is started again after a second, then after two; after three failures within a minute it stays down until you turn it off and on. What it printed is in its log, which the button `Logs` on its card shows.
- A build of Cursio that has no window, the session server of a computer that has none, cannot run the code: the plugin stands `failed` there with the words `this build of Cursio has no window to run Luau code in, so the plugin cannot run here`.
- The code cannot ask the person a question. `ui.input` and `ui.pick`, the line and the list that a plugin may put in the one search, are for plugins that are programs; code that runs in the window has no call for them.
- The scenes of a plugin, its `[[backgrounds]]`, are data. The window reads them from the folder itself, so they work today whether or not the code does.
- A plugin of this kind names `0.1.0-alpha.6` in `engines.cursio`. A Cursio that is older refuses to turn it on and says which one it needs.
- A plugin may also offer its own list of Threads for the side of the window and its own sections for the Board, which a person picks in Settings: [plugin_lists.md](plugin_lists.md) says how.

## A first plugin

Make a folder `hello` with two files in it. This is `plugin.toml`:

```toml
id = "hello"
name = "Hello"
version = "0.1.0"
kind = "luau"
capabilities = ["places"]
engines = { cursio = "0.1.0-alpha.6" }
```

And this is `init.luau`, the file that runs first:

```lua
cursio.place{ place = "pane.chip", data = { text = "hello", tone = "good" } }
print("loaded")
```

Check it before you install it:

```sh
cursio plugin check hello
```

The check reads the folder as an install does, runs the code once, and says what the code drew and which of its calls the host refused. It ends with 0 when all is well and with 1 when anything is wrong, so a script can lean on it. `--json` says the same for a program to read.

A check never starts a program and never writes to your folders. It runs the code in a copy of the host that lives in memory, with an approval that it makes up and does not keep, and the pictures that the code sends are kept in a folder of their own that is taken away at the end. The same function runs in `cargo test`, so a plugin can be tested without a window.

To try a function of the code, name it and give it data:

```sh
cursio plugin check hello --call ground_for --with '{"name":"api","path":"/work/api"}'
```

`--with` is JSON, or nothing for `nil`. The check calls the function once, after the load, and prints what it gave.

### A template to start from

`cursio plugin new my-look --luau` writes a plugin of this kind that works as it stands: `plugin.toml` with one scene of three layers (`img/sky.png`, `img/far.png` and `img/near.png`, from the back to the front, laid as the scenes of `plugins/project-grounds` are: the sky stands and the other two drift), `init.luau` with a chip in the head of each pane, and a `README.md` that is the guide for a coding agent. It starts off. The chip is a control of the window's own and its `tone` is a name of the Theme, so it follows a light or a dark look; take its line out of `init.luau` to keep the scene only. Check the folder with `cursio plugin check` as above, turn the plugin on in Settings, Cursio plugins, and pick its scene in the card that the row `Thread background` opens.

### Changing a plugin with an agent

On the card of a plugin in Settings, Cursio plugins, `Change with an agent` makes a personal copy of the plugin and opens a new Thread with a draft on its line, which you finish and send yourself. The card that chooses the Thread background has the same link: `Change with an agent` for the plugin that gives the background that stands, or `Make one with an agent`, which starts from the template above.

The copy has a folder of its own in your plugins and an id of its own (`my-look-copy`, then `my-look-copy-2`). It holds the files of the original and nothing that the original was given: no approval, no turn-on, no settings and nothing that it stored. Links, files that are named for a secret and what a build made stay behind, and the draft says how many. The draft points the agent at that folder alone, and the original is never touched.

A copy starts off, as any plugin that is put in your folder does. Where the agent changed only scenes, the card that chooses the background lists them beside the original's, so that the one that was and the one that is stand in the same card; looking writes nothing and turns nothing on. Choosing the copy's scene opens the card that asks whether to turn the copy on, as it does for any plugin. A change to the code, or to what the plugin asks for, is not shown before that card. A copy that you chose and that stops giving its scene (its manifest does not read, a picture is gone) gives the background back as it was before the copy was made.

## What the code can use

### Entry points

The code runs top to bottom when the plugin loads. The functions it defines at the top level are its entry points: `function ground_for(project) ... end` is a function that the host can call by the name `ground_for`. Data goes in and comes out as JSON, and the host calls one function at a time.

### `cursio.place`

`cursio.place{ place = "pane.chip", data = { ... } }` fills a place of the window. With no `data` it takes away what the plugin put there. The plugin must have `capabilities = ["places"]` in its manifest, or the call is refused with `permission_denied` and the words that say what to write.

| Place | How it is filled | What it takes |
|---|---|---|
| `pane.chip` | `cursio.place` | `{ text?, icon?, tone?, command?, tip?, picture? }` |
| `composer.line` | `cursio.place` | `{ text, icon?, tone?, command?, tip? }` |
| `pane.menu` | `cursio.place` | `{ text, command }` |
| `thread.background` | `[[backgrounds]]` in `plugin.toml` | `{ id, name, layers = [{ picture, depth, opacity?, bleed?, motion? }], parallax = { x, y }, reduced_motion, dark?, twin?, shader? }` |

A chip has at least one of `text`, `icon` and `picture`. `tone` is one of `neutral`, `accent`, `good`, `warn`, `bad` and `info`. A picture is `{ src = "img/dot.png" }`, a file of the plugin's own folder, or `{ data = "..." }`, the bytes in base64. It is a PNG, a JPEG or a WebP, and never an address: Cursio fetches nothing from the web for a plugin.

A line is one quiet line of words in the strip under the field of every Thread. It stands once something has been said in the Thread, never in the empty one, and the first three plugins that put one have theirs. An item is a row in the menu of every pane's head, with the plugin's name beside its words. Neither takes a picture: a key that a place does not take is refused with `bad_params`, and the words say which keys it does. A press runs the plugin's `command` for the pane it was on, and a line with no `command` is only said. The words, the tip and the names have the limits of a chip's, below. Nothing is drawn of a plugin that is off or has failed, and nothing in a window that shows another computer. A plugin keeps one in each place until it sends another or sends none.

A scene is whole or it is left out. Its layers are pictures of the plugin's folder from the back to the front, and each has a `depth` from 0, which stands still, up to 8, which follows the pointer most. The window draws them itself, so the code has no part in how a scene looks. In Settings, Appearance, the row `Thread background` shows the scene that stands behind the Threads, and its `Choose...` opens the card that lists the scenes of the plugins that are on, each as a live thumbnail; the card of the plugin in Settings, Cursio plugins has the same choice in its row `Scene`.

A layer may also move on its own, quietly, behind the empty Thread. Its `motion` is a table: a loop of `period` seconds (2 to 3600) through 2 to 128 `keys`, each a place in the loop (`at`, 0 to 1, the first key at 0 and the last at 1) with a shift of the layer's picture (`x` and `y`, shares of the picture's own width and height, positive to the right and down, no more than a share and a half) and how much of it shows (`opacity`, 0 to 1; what the layer shows at rest where a key says none). Between two keys the pose goes by `ease`: `smooth` (the default, no slope at a key), `linear`, or `steps` (it jumps `steps` times between two keys, at most 240). A loop that is `alternate` goes along the keys and back in one period; one that is not must end where it began, so that no seam shows. `phase` (0 to 1) is how far into the loop the layer is when the scene begins, so a loop can start where the picture lies at rest. The layer's `opacity` is how much of it shows at rest, in the still picture and for a window that asked for less motion: 0 makes a layer that only a moving scene shows (the other drawing of a pattern that swells). A layer that moves and has something at an edge that its shift would uncover is drawn with a `bleed`: the picture holds that share of the window's width and height more on every side (0 to 0.5, within 4 million pixels), and the window places it so that the part it would have shown without a bleed is where it was. Every pose is worked out from one number, the scene's clock, so a layer is in the same place at the same second on every machine; the clock runs only while the empty Thread is in front and the window may move, and a window that asked for less motion, a Thread with a conversation in it or a window behind another draws the scene at rest and asks for no frame. Nothing in a table runs: it is data.

Four more choices in the plugin's own `[[settings]]` are answered by the window with no code of the plugin, and appear as rows of Settings, Appearance, under the background while one of its scenes is chosen: `motion` (`off`, `calm`, `normal`: how fast the loops go, half of it for `calm`, none for `off`), `effect` (`none`, `dither`, `ascii`, `halftone`, `scanlines`: a look of the field of letters that the window makes of the scene's own pixels, as the veil leaves them, and draws over them as one picture, fading from the top, where the reading column stands, and the same at rest: a scene that the veil dims wears it as plainly as one that shows whole), `effect_strength` (`subtle`, `medium`, `strong`) and `effect_characters` (`sparse`, `medium`, `dense`: how many letters the `ascii` look draws). A plugin offers the steps it lists, in its own order, with its own default; a plugin that declares none of them has no such row, and its scene moves as it was made and wears nothing.

A scene may say three more things of itself. `dark` (`true` or `false`) is the kind of window it is made for: the card of scenes stands it under `For dark windows` or `For light windows`, and a scene that says nothing stands where the brightness of its first picture puts it. `twin` is the id of the scene of the same plugin that is this scene made for the other kind of window, and the card names it under the list while the scene is pointed at. `shader` is the name of a program that the app itself carries and runs on the graphics card of a Mac: it draws the scene by the pixel, answers the hand in the margins, and takes the scene's first picture for its still picture and for what shows where it cannot run (a window that asked for less motion, a computer with no card, a name that the app does not carry). A plugin ships no program, so nothing of a plugin runs for it; the programs the app carries are the nine of Open Scenes (Duck Pond, Falling Sand, Field Lines, Garden Beetles, Koi Pond, Ripple Tank, Sea Sparkle, Semicolony and Star Chart). A plugin may declare at most 64 scenes.

### `cursio.panel`

`cursio.panel{ panel = "board", doc = ui.col{ ... } }` gives a panel its document. The panel must be listed under `[[panels]]` in `plugin.toml` with an `id` and a `title`, or the call is refused with `bad_params`. With no `doc` the panel is closed. A `title` may go with the call.

A refusal is a Lua error whose text is the name of the call, the code and the words, as in `place: permission_denied: words`. The code may catch it with `pcall`, and `cursio plugin check` still lists the refused call as a problem.

### The nodes of a document

`ui.KIND{ ... }` makes one node of a document. The entries from 1 on are its children, and the named entries are its properties. A child is a node, a list of children, or `false`, which is left out, so `cond and ui.text("x")` works. A kind that shows words takes a plain string for them:

| Kind | A plain string stands for |
|---|---|
| `text`, `md`, `code`, `diff`, `ansi`, `badge`, `toast` | `text` |
| `button`, `item`, `spinner` | `label` |
| `icon` | `name` |

The kinds are `col`, `row`, `card`, `section`, `rule`, `spacer`, `text`, `md`, `code`, `diff`, `ansi`, `kv`, `badge`, `kbd`, `icon`, `spinner`, `elapsed`, `progress`, `list`, `item`, `tabs`, `editor`, `input`, `status`, `seg`, `overlay`, `toast`, `rows`, `button`, `table`, `select`, `switch`, `image`, `chart` and `diagram`.

A node may have an `id`. One that has none is given its place in the tree (`main.1.2`), which moves when the tree does, so name the nodes that a person acts on. A mistake in a call, such as `ui.col{ 3 }`, is raised at the line of the plugin that made it. A document may have 10,000 nodes, 1 MiB of text, ids of 64 bytes and a depth of 64.

### The language

The code is Luau with a short list of names. These are all it can see: `_G`, `_VERSION`, `assert`, `bit32`, `coroutine`, `cursio`, `error`, `getmetatable`, `ipairs`, `math`, `next`, `os`, `pairs`, `pcall`, `print`, `rawequal`, `rawget`, `rawlen`, `rawset`, `require`, `select`, `setmetatable`, `string`, `table`, `tonumber`, `tostring`, `type`, `typeof`, `ui`, `unpack`, `utf8` and `xpcall`.

There is no `io`, no `package`, no `debug`, no `loadstring`, no network and no way to start a program. `os` has the clock and the date only. The one way out of the code is the table `cursio`.

`require("lib/cards")` loads `lib/cards.luau` from the plugin's own folder. A name is letters, digits, `-` and `_` in parts joined by `/`, with no `.`, no `..` and no extension, and a link that leads out of the folder is refused. A module runs once and what it returns is kept.

`print` writes to the plugin's log, which keeps the newest 200 lines of 400 letters each. A check prints them.

Values cross between the code and the host as JSON: numbers, text, lists and tables whose keys are all text. A function, a table with a hole, a table that holds itself and text that is not UTF-8 are refused with the place where they were found.

### The limits

| What | Limit |
|---|---|
| Memory of the code | 64 MiB |
| One call into the code | 2 seconds |
| The load, with every file it requires | 5 seconds |
| One `.luau` file | 1 MiB |
| `print` | 200 lines of 400 letters |
| A place or a panel set again within 100 ms | held, and the newest held one is sent after it |
| The words of a chip | 120 letters |
| The tip of a chip | 200 letters |
| The name of an icon or a command | 64 letters |
| A picture | 2 MiB |

A script that runs past its deadline is stopped at the next call or loop of the code, so `pcall` cannot take it further. The window never waits for a script: the code runs on a thread of its own.

## Open a file with your own viewer

A plugin of kind `luau` can add a line `Open with TITLE` to the menu of a file, in the Files panel (a row of the tree, and the three dots in the head of the file that is read) and on a file chip in a Thread (the right button). The file's own `Open` stays where it was and no viewer takes its place: a file that no viewer is for has no line more, and a person who never turns the plugin on sees nothing of it.

A viewer is registered in `plugin.toml`. The plugin says the word `file_viewers` in `capabilities`, names the build that first reads the table in `engines.cursio` (a plugin that has the table and does not is refused), and lists up to eight viewers:

```toml
capabilities = ["file_viewers"]

[engines]
cursio = "0.1.0-alpha.15"

[[file_viewers]]
id = "table"
title = "Table"
extensions = ["csv", "tsv"]
filenames = ["Makefile.data"]
```

- `id` is the viewer's name for good: a letter and then letters, digits and `_`, up to 32 bytes. With the plugin's own id it is the viewer's identity, which a title, an order or another viewer never changes. Its code is the function `view_ID`, here `view_table`.
- `title` is what the line says after `Open with` (40 letters at most). Where two lines carry one title, the plugin's name follows it.
- `extensions` (the ending in lower case, without the dot) and `filenames` (the whole name, capitals and all) say which files the viewer is for, and nothing else does: a viewer is for a kind of file, never a folder, a path or a pattern. Each list holds sixteen at most, and at least one of the two is there.
- Where several viewers are for one file the lines come in a fixed order: those that name the file's exact name first, then by the plugin's id and the viewer's id. Twelve lines are shown at most.

The function is called with the head of the ONE file that the person chose, read as text, and what they have typed in the fields of the document that it drew last:

```lua
function view_table(input)
  -- input.file  = { name = "people.csv", ending = "csv", size = 1204, cut = false, text = "..." }
  -- input.state = { filter = "ann" }
  return ui.col{ ui.input{ id = "filter", placeholder = "Filter rows" }, ui.text("...") }
end
```

It returns the document, a tree of the nodes of a panel, and the peek shows it in front of the file, with the file as it is written one switch away. It is called again after each change in a field of the document that has an `id`; what was typed is in `input.state` under that id, and a field that is given no `text` of its own keeps what the person typed.

- The grant is read-only and is the file and nothing else: its name (never its folder), its ending, how many bytes it has, and the first 256 KiB of it as text. `cut` is true when the file is bigger and `text` is its head, which ends at a whole letter. A file with a NUL byte or bytes that are not UTF-8 is not text, and the viewer is not called: the peek says so in a line.
- The code has no path, cannot ask for another file or a folder, and cannot write or run anything in the name of what the file holds. A file of another Computer is never fetched for a viewer, and a window that shows another Computer offers none.
- The file is looked at again when the line is chosen, on the disk as it is then: a file that is gone, or that is not inside the project of the Files panel once links are followed, or that is not a plain file, is not given to the viewer. A plugin that was turned off while the menu stood open is asked nothing.
- The document is taken as a panel's is (ids, the budget of a panel), and it holds no `image`: a viewer is given no folder to draw a picture from.
- A viewer that fails, does not answer in time (the limits above, and two and a half seconds for the first answer, the file's read included), or draws a document that is not taken leaves the peek as the file's own, with one quiet line that says why. Esc or the cross gives the asking up, and an answer that comes after it is dropped. At most one asking is out at a time: what is typed meanwhile is asked once more when the answer comes.

`cursio plugin check DIR --call view_table --with JSON` runs the function once on data that you make up (the `input` above, as JSON), as the window would. The plugin `plugins/csv-table` is a viewer to copy: quoted fields, commas and line breaks inside quotes, text in any language, and a filter that finds words and never reads them as a pattern.

## Draw the messages of a Thread

A plugin of kind `luau` can set the messages of a Thread in a layout of its own: what a person said and what an agent said, one message at a time. Cursio draws every message as it always did until a person turns the plugin's switch on. The card of a plugin that has the table below shows the switch `Draw the messages of Threads`, which is off, and `messages = true` under `[plugin.ID]` in the config file is the same choice. Installing, updating or turning a plugin on never turns it on. One plugin draws at a time: with two switches on none draws, and the log of each says so. Turning the switch off, or the plugin off, gives the Thread back to Cursio.

A plugin asks for this in `plugin.toml`. It says the word `messages` in `capabilities`, names `0.1.0-alpha.15` or newer in `engines.cursio` (a Cursio that is older would ignore the table, and this way it refuses the plugin and says which Cursio it needs), and has the table itself:

```toml
capabilities = ["messages"]

[engines]
cursio = "0.1.0-alpha.15"

[messages]
api = 1
roles = ["agent", "user"]
```

- `api` is the version of this contract that the plugin was written for. It is `1`, and a plugin that names another is refused.
- `roles` says which messages it draws, `"agent"`, `"user"` or both. A table with no `roles` means both.

The code is the function `render_message`. It is called when a message that is complete comes into view, and again when the words of the message change. It is given the message as it is lent to a plugin, and nothing more:

```lua
function render_message(subject)
  -- subject.role   = "agent" or "user"
  -- subject.id     = "9f3a01c2-14"    the same each time for the same message of the same Thread
  -- subject.agent  = "omp"            who is speaking, for a message of an agent, when it is known
  -- subject.text   = "..."            the words of the message, subject.cut is true when they were cut short
  -- subject.words  = 120              how many words the message has, subject.bytes how many bytes
  -- subject.blocks = { { index = 1, kind = "prose", text = "..." }, { index = 2, kind = "code", lang = "lua", text = "..." } }
  -- subject.files  = { "shot.png" }   the names, never the paths, of what went along with a message of a person
  return { kind = "col", gap = "sm", children = { { kind = "text", text = "A reply", style = "caption" }, { kind = "body" } } }
end
```

`subject.blocks` lists what the message is made of, in the order it stands: `prose`, `heading` (with `level`), `code` (with `lang`), `quote`, `list`, `call`, `rule` and `fold`. Each has the `text` it holds and `cut`, which is true when the text of the block was cut short. The function returns a tree, and the Thread draws it where the message stood. A tree is one node, which holds the others.

The kinds are `col`, `row`, `text`, `badge`, `icon`, `rule`, `space`, `body` and `block`.

- `col` and `row` hold `children`, one under another or side by side. They take `gap`, `pad`, `pad_x`, `pad_y`, `align`, `justify`, `width`, `fill`, `tone`, `edge` and `round`. `pad` is the room inside on every side, and `pad_x` and `pad_y` say it for the two directions.
- `text` takes `text`, `style`, `weight`, `italic`, `ink`, `lines` (a whole number from 1 to 20, the rest is cut with an ellipsis) and `align`. `badge` takes `text` and `ink`.
- `icon` is one drawn sign (`name`, `ink`), `rule` is a line across (`tone`) and `space` is room (`size`).
- `body` is the whole message, drawn by Cursio as it draws it without a plugin. `block` (with `index`, from 1) is one block of `subject.blocks`, drawn the same way. Use `body` or blocks, never both, and place a block once.

A property has no number, colour or font. It takes one of a few words, each a step of a scale that Cursio keeps, in the colours of the theme in use.

- `gap`, `pad`, `pad_x`, `pad_y` and `size` take one of `none`, `xs`, `sm`, `md` and `lg`.
- `align` of a box takes one of `start`, `center`, `end` and `stretch`.
- `justify` takes one of `start`, `center`, `end` and `between`.
- `width` takes one of `fill`, `fit`, `half` and `wide`.
- `tone` takes one of `neutral`, `accent`, `ok`, `warn` and `danger`.
- `fill` takes one of `none`, `quiet` and `tint`.
- `edge` takes one of `none`, `start`, `end`, `top` and `bottom`.
- `round` takes one of `none`, `small` and `card`.
- `ink` takes one of `normal`, `dim`, `faint`, `accent`, `ok`, `warn` and `danger`.
- `style` takes one of `body`, `small`, `caption`, `title`, `heading` and `code`.
- `weight` takes one of `normal` and `strong`.
- `align` of a text takes one of `start`, `center` and `end`.
- `name` of an icon takes one of `agent`, `check`, `alert`, `star`, `sparkles`, `file`, `code`, `think`, `zap`, `pin`, `eye`, `chat`, `terminal`, `globe` and `pencil`.

A tree is read once, and strictly. A kind or a property that is not listed, a word that is not one of the steps, a second `body`, a block that the message does not have, or a tree over the limits refuses the whole tree, in words that say which node is wrong, and the message stays as Cursio draws it. A tree may have 160 nodes, 8 levels, 2 KiB of words in a node and 16 KiB in all, and may place 64 blocks.

What a plugin is given and what it cannot do:

- It is given the one message and nothing else: no other message, no transcript, no path, no file, no shell, no network and no agent. The subject holds 24 KiB of the words of a message, 1 KiB of each block, 64 blocks and 8 file names at most. A message of more than 16 KiB, one that has no words, and one that still waits in the queue are drawn by Cursio.
- A message that is still being written is drawn by Cursio as it comes in, and is offered to the plugin when it is complete. Until the tree arrives a message is Cursio's, and it changes when the tree comes, with the Thread keeping its place. An answer that comes late, or for words that have changed since, is dropped.
- A tree draws and nothing else. It has nothing to press, type in or drag, and no node that is laid over another or leaves the box of its message. Its own words are plain: no Markdown, no link and no picture, and the characters that move or hide words are left out.
- The buttons of a message, its menu, the questions that wait for an answer, the permissions, the warnings, a failure and the end of a turn are Cursio's. They are never offered to a plugin, and no tree can stand in for one of them or cover it.
- The words of a message stay the message's. `body` and `block` are the real views, so selecting, searching, links, code blocks, copy and quote work as they do without a plugin, and copy gives the words as they were said, whatever the tree sets round them.

A plugin has 400 ms to answer for a message. 6 asks are out at once, 64 wait, and the last 256 trees are kept. A plugin that is late or fails 3 times within a minute is set aside for 2 minutes: every message is Cursio's, the log of the plugin says why, and it is asked again after that. A plugin that is turned off, that does not load, or that the window stops for running too long gives the Thread back at once.

`cursio plugin check DIR --call render_message --with JSON` runs the function once on a message that you make up (the `subject` above, as JSON), as the window would, and reads the tree it gives as the window does: a line `tree` says that it is taken, or the check fails and says which node is wrong. The plugin `plugins/thread-layouts` is a layout to copy: it sets an answer under a name line and a rule, block by block, with the headings of a long answer in one line, and it sets what a person said under a small label with the names of the files that went along.

## Rewrite the draft or run a line on a message

A plugin of kind `luau` can add a line to three menus of a Thread, and only when a person picks it: the button `More` on the bar that comes up over the words selected in ONE message, the menu of a message (the right button on it), and the menu of the field (the right button in it). A line has no button of its own and nothing runs by itself: no key, no timer and no change in the Thread asks a plugin anything. A plugin that was not turned on, or that was turned off while a menu stood open, is offered nowhere, and a person who never turns one on sees nothing of it.

A line is registered in `plugin.toml`. The plugin says the word `actions` in `capabilities` (Cursio keeps the word and says it on the turn-on card), names the build that first reads the tables in `engines.cursio` (a plugin that has a table and does not is refused), and lists up to eight lines in each table:

```toml
capabilities = ["actions"]

[engines]
cursio = "0.1.0-alpha.15"

[[message_actions]]
id = "task"
title = "Task draft from this plan"
on = ["selection", "message"]
roles = ["agent"]
to = "new_thread"

[[draft_transforms]]
id = "report"
title = "Bug report from notes"
on = ["draft", "selection"]
```

- `id` is the line's name for good: a letter and then letters, digits and `_`, up to 32 bytes. With the plugin's own id it is the line's identity, which a title, an order or another line never changes. Its code is the function `act_ID` for a line of a message (`act_task`) and `transform_ID` for a rewrite of the draft (`transform_report`).
- `title` is what the line says (40 letters at most). Where two lines of one menu carry one title, the plugin's name follows it.
- `on` says what the line is for. For a message it is `selection` (the words selected in one message) and `message` (the whole of one message); for the draft it is `draft` (all of it) and `selection` (the words selected in the field). None said is all of them. `roles` is `agent` and `user`, the message that the line is offered on; none said is both.
- `to` is where the words that the line makes may go, and the host holds it: `draft` (the field of this Thread, after what is written), `new_thread` (the field of a new Thread of the same agent and folder, which nothing is sent from) or `clipboard`; none said is `draft`. A rewrite of the draft always takes the place of the words that it was given. A plugin cannot name another place, and its answer has no key for one.
- Where several lines are offered they come in a fixed order, by the plugin's id and the line's id. Twelve lines are shown in a menu at most.

The function is called with ONE table, made by Cursio from the words that the person chose and nothing else of the Thread:

```lua
function act_task(input)
  -- input = { api = 1, action = "task", on = "message", role = "agent", text = "...", cut = false }
  return { text = "Task: ...", note = "3 steps" }
end

function transform_report(input)
  -- input = { api = 1, transform = "report", on = "draft", text = "...", cut = false,
  --           anchors = { { mark = "...", kind = "file", label = "trace.txt" } } }
  return "the new words"
end
```

- It is given the selected words, or the one message, or the draft, and nothing near them: no earlier or later message, no thought, no tool call, no file and no path. A whole message of the agent is its Markdown as it wrote it, the words selected in one message are the plain words that the window shows, and a person's are as they typed them. Up to 24 KiB go: a longer stretch is not given and not cut, and the Thread says so in a line.
- The chips of a draft (a file, a picture, pasted text, a quoted passage) are not in `text`: each stands there as ONE mark, a character of its own, and `anchors` lists the marks with the kind of chip and the name that it shows, never a path. The words that come back must hold every mark exactly once, and Cursio puts each chip back where its mark stands. An answer that drops a mark, says one twice or makes one up is refused whole.
- The answer is a string (the words), or a table with `text` and `note` (one short line, which the card says as the plugin's own: `NAME says: ...`), or nothing (`nil`, a table with only a `note`) where there is nothing to make. A table with any other key is refused: there is no key for a place, a file, a program or a message to send. Up to 64 KiB come back, and a longer answer is refused and not cut. A character that shows nothing (a joiner that joins nothing, a mark that turns the text round, a hidden tag) or that is a control is left out, and the card says how many.
- A card stands over the field first with the words, where they would go, what the plugin was given and a button `Cancel`, and with the main button that puts them there. Nothing is changed, copied or sent until that button is pressed, and Esc gives it up. A rewrite of the draft shows the words that it replaces. Once it is written in, a card says `Draft changed by NAME` with `Undo`, which puts the draft back as it stood, once, while the draft is as the rewrite left it; the next Undo is the field's own, and a letter typed takes that card away.
- The card is for ONE Thread, one start of its agent, the account that the agent is on, the words that were chosen and the selection that was made. If any of them has changed when the answer comes, or the plugin no longer offers the line, or the Thread was closed or another stands in its pane, the answer is dropped with a line and nothing is written, copied or sent, and the draft keeps what the person wrote meanwhile. The same is done at once, without waiting for the answer, when the plugin is turned off, fails, is taken away, waits for a yes again because its folder was written again, or is approved again as other code: what waits for it and its card are put away in every Thread of every window, an answer that comes after finds nobody, and the Undo of a rewrite that was made before stays. A menu that stood open while its message changed (told over, cut back or gone) asks the plugin nothing and says so in a line. A function that fails, is not there, does not answer in two seconds (the limits above) or answers with something that is not words is told in the host's own words and changes nothing. A Thread waits six seconds for an answer in all.
- Nothing here sends a message. A line that goes to a new Thread leaves its words in the field of that Thread, for the person to read and send, or not. A window that shows another Computer offers no line, for what is given is words of a Thread of this Mac.

`cursio plugin check DIR --call transform_report --with JSON` runs the function once on data that you make up (the `input` above, as JSON). The plugins `plugins/bug-report` (turns the rough notes of a draft into a bug report, keeping its chips and its blocks of code) and `plugins/plan-to-task` (turns a plan, or the selected part of it, into a task draft with a checklist, for a new Thread) are lines to copy: notes and plans in any language, and nothing is sent.

## An example to copy

The folder [`plugins/project-grounds`](../plugins/project-grounds/plugin.toml) is a plugin of this repository to copy from; the app does not carry it (the scenes that come with the app are those of Open Scenes). It gives the Threads a choice of grounds: twelve painted scenes, each in three layers (a sky, a far layer and a near one) that move a little with the pointer, and the far and the near one also drift slowly on their own. The row `Scene parallax`, under the background in Settings, Appearance, says how far (Off, Subtle, Normal or Deep): it is the choice `parallax` in the plugin's own `[[settings]]`, and the step that a person picks is kept in `[plugin.project-grounds]`. It also has a few lines of Luau that choose a ground for a project. A project that is named in `grounds.luau` gets the scene that is written there, and any other gets one by the letters of its folder's name, so a project keeps its ground from one day to the next.

The files are `plugin.toml` (twelve scenes of three layers), [`init.luau`](../plugins/project-grounds/init.luau) (the function `ground_for`) and [`grounds.luau`](../plugins/project-grounds/grounds.luau) (the choice, loaded with `require("grounds")`). The pictures are in `img/`, and `tools/make_scenes.py` draws them again, the same each time (it needs Python with Pillow and numpy, and the app does not carry it). Dusk, night, fjord, forest, lanterns and city are painted for a dark look, and dawn, paper, dunes, harbor, ink wash and cloud sea for a light one: the window veils a scene until the words of the Thread read on it, so a picture that is bright in a dark look, or dark in a light one, shows only faintly. Check the plugin, and ask for the ground of a project:

```sh
cursio plugin check plugins/project-grounds --call ground_for --with '{"name":"api","path":"/work/api"}'
```

It prints this. The time and the memory on the `loaded` line, and the weight of each scene's pictures, differ when the pictures are drawn again, and a Cursio older than `0.1.0-alpha.6` adds a line that begins with `note` and says the plugin needs a newer one. The check goes on all the same.

```text
Project Grounds 0.4.0 (project-grounds): Luau code, which runs in the window and starts no program
  loaded   init.luau, grounds.luau in 1 ms, 703 KiB held
  called   ground_for({"name":"api","path":"/work/api"}) gave {"key":"project-grounds/dusk","scene":"dusk"}
  scene    dawn (Dawn): 3 layers, 159286 bytes
  scene    dusk (Dusk): 3 layers, 768287 bytes
  scene    night (Night): 3 layers, 762716 bytes
  scene    paper (Paper): 3 layers, 299580 bytes
  scene    fjord (Fjord): 3 layers, 861049 bytes
  scene    dunes (Dunes): 3 layers, 125534 bytes
  scene    harbor (Harbor): 3 layers, 69045 bytes
  scene    forest (Forest): 3 layers, 905125 bytes
  scene    inkwash (Ink Wash): 3 layers, 236104 bytes
  scene    cloudsea (Cloud Sea): 3 layers, 487762 bytes
  scene    lanterns (Lanterns): 3 layers, 824256 bytes
  scene    city (City): 3 layers, 650628 bytes
ok
```

Install the folder with `cursio plugin install plugins/project-grounds`, turn it on with `cursio plugin enable project-grounds`, and pick one of its scenes in the card that the row `Thread background` opens, where it stands after the scenes that come with the app. (A Cursio from the app bundle lists Open Scenes in Settings, Cursio plugins as `Included` and turns it on at the first start; you can turn it off there, which writes its id under `disabled` in `[plugins]` of your config file, and it comes back only when you turn it on.) The choice by project is a person's: the window starts the code, and nothing in the window asks it for a ground, so the scene of a project is the one that a person picks for it (`This project: NAME` in the card, which is written to the project's own table of the config file; `This Thread` is the same for one Thread).

## Share a theme as one file

The scenes of a plugin, with the pictures that they use and the few choices of motion and effect that the window answers by itself, go into one file that holds no code and no permission. `cursio plugin theme export my-look` says what the file would hold and what would not be in it, and writes nothing; `--out my-look.cursio-theme` writes the file (`--scene` chooses scenes, `--force` replaces a file that is there). The pictures lose what they say of their maker (words, places and times that a camera or an editor wrote into them); the code, the program and the access of the plugin stay where they are, and the words say what that was before anything is written, so that nobody finds out by the look that a chip or a command is missing.

`cursio plugin theme check FILE` says what a file holds and what is not in it, and writes nothing. `cursio plugin theme import FILE --yes` adds it as a plugin of its own, switched off, under an id that nothing stands under: a plugin that is there is never replaced, and nothing that you have is changed. Without `--yes` it only says what it would add, and a command that runs in an agent's pane is told to run it in a terminal of your own. Turn the theme on as you turn on any plugin: it asks first, and its card says that the plugin is data only, with no code and no program, and names only the ground behind an empty Thread among the places (the places that only code could fill are said of plugins that have code). A plugin that has scenes and code too, as Open Scenes does, is told by its code. A file that names code, a program, a permission, a place outside its own folder or a picture that is none is refused whole before anything is written, and nothing in a file is ever run.

In Settings, Appearance, `Import theme` takes the same file, and so does `Import theme file…` in the command palette, which opens Settings at Appearance for it. A sheet says what it holds and what is not in it, in the same words, before anything is added, and nothing is added until you press `Add`; `Cancel`, Escape and a click beside the sheet leave everything as it was, and the file you chose is never changed. The theme is added switched off, as the command adds it.
