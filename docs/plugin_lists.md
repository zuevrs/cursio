# A list of Threads and sections of the Board from a plugin

A plugin of kind `luau` can give the window two things: its own list of Threads at the side, in place of the window's, and its own sections under the lanes of the Board, beside the Board's own. This page is for the person who writes one. The [plugin page](plugins.md) says everything else that the code can use.

Both are only offered by a plugin. Nothing shows until you pick it in Settings, on the plugin's card, and turning a plugin on never picks it for you.

## What stays yours

The plugin chooses what is in the list and in which order. The window draws it.

- The rows are the window's own: the mark and its dot, the title, the ink of the Thread in front, the menu of a right press, the rename of a double press.
- The search at the foot, the button for a new Thread, the keys, the scroll and the Tab key's one stop are the window's. A person who types in the foot narrows the plugin's list by what they typed.
- A press on a row opens that Thread. A row may name one of its panes, and then that pane has the keyboard: a Thread with two agents lands on the one that asks.
- The plugin cannot add a button, a command, a link, a picture or a path to a row. It gives words and an order. The one thing it may ask for is room that other plugins can fill, if a person lets them (below).
- The window's own list is kept as it was. It keeps its scroll and its place while the plugin's list stands, and it is drawn again the moment the plugin's cannot be.

## Offer a list

The manifest declares the word `sidebar.list` and registers each list in a table of its own:

```toml
id = "waiting-first"
name = "Waiting First"
version = "0.1.0"
kind = "luau"
capabilities = ["sidebar.list"]

[engines]
cursio = "0.1.0-alpha.15"

[[sidebar_lists]]
id = "waiting-first"
title = "Waiting first"
description = "The Threads that wait for you at the top, by project, and the rest under them"
api = 1
```

An `id` is a plain word: lower-case letters, digits and `-`, up to 40 long. A plugin may register up to 4 lists, and `api` says which contract the list is written for (this page is `1`). The table is read from `0.1.0-alpha.15`, so the manifest names that in `engines.cursio`. A table with no declared word, a plugin that is not of kind `luau` or an `id` that is not a plain word is refused with the line of the manifest.

The function that answers is named from the id with `-` as `_`: the list `waiting-first` is answered by `sidebar_waiting_first`. Cursio calls it with one table, and it returns one table.

Only one list can stand at the side. Choosing a list in Settings puts aside the one that another plugin had there.

## Offer a section of the Board

A section has its own word, `board.sections`, and its own table:

```toml
capabilities = ["board.sections"]

[[board_sections]]
id = "waiting"
title = "Waiting for you"
description = "The Threads that wait for you, the longest wait first"
api = 1
```

Its function is `board_<id>`: `board_waiting`. A section is a tray under the three lanes of the Board with the name of its `title` and the number of its Threads. It never takes the place of a lane and never hides one: the lanes are laid in the room that it leaves, and a window too short for both shows the lanes only. At most three sections are drawn, and only while the Board is open. A plugin may offer both a list and sections, and each is picked on its own.

## Leave room for add-ons

A list may leave room in each of its rows for what other plugins add, and a person decides which plugins fill it. Name the room in the list's own entry:

```toml
[[sidebar_lists]]
id = "waiting-first"
title = "Waiting first"
api = 1
slots = ["icon", "menu"]
```

`slots` holds `icon`, `menu` or both, each once, and a manifest that says anything else is refused with the line. An `icon` is a small picture at the end of the title's line of every row. A `menu` is a line in the menu of a right press on a row. A list with no `slots` has no room and is given nothing.

Your code is asked nothing for an add-on, and your document is not read or changed for it. An add-on is a plugin of its own that fills the two places that every plugin may fill (`ui.place.set`): its chip beside the title of a pane's head (`pane.chip`) gives the icon, and its item in the menu of a pane's head (`pane.menu`) gives the line. A chip with no icon gives no icon, and an item with no command gives no line. A press on the icon or the line asks the add-on to run its own command for the pane that the row names, or else the one in front of its Thread.

A person puts a plugin into the lists with the switch `List add-on` on the plugin's own card in Settings. The same choice is a key of the plugin's table in `config.toml`, which the plugin cannot write, and turning a plugin on never makes it:

```toml
[plugin.run-tests]
sidebar_add_on = true
```

A row wears at most 3 icons and a menu has at most 4 added lines, from the first plugins in the order of the plugin list. Nothing is added while the window's own list is drawn, and a plugin is never an add-on of its own list.

Each add-on stands apart. A plugin that is off, has failed, waits for approval or is gone has no icon and no line, and the other add-ons and the list itself stay exactly as they were.

## What the window tells the plugin

The argument is a picture of the Threads that the list shows now (for a section, the Threads that have an agent in them, as the Board's cards do):

```lua
{
  api = 1,
  front = "t2",            -- the Thread in front, when it is in the picture
  cut = 0,                 -- how many Threads the picture left out for being over 400
  threads = {
    {
      id = "t1", title = "Refactor the parser", state = "waiting",
      limit = false, unread = true, pinned = false, front = false, agents = 1,
      project = "p-0a1b2c3d4e", project_name = "parser",   -- none for a Thread of no project
      minutes = 42,                                        -- how long it has been in this state
      parent = "t7",                                       -- the Thread that began it
      panes = { { id = "p11", state = "waiting", focused = false } },
    },
  },
}
```

`state` is one of `waiting`, `working`, `failed`, `done` and `idle`. The ids are made by the window (`t12`, `p3`) and say nothing else. A project's key is the same for the same folder and names no path.

There is no transcript, no last message, no file, no command line, no branch, no environment and no account in it. The Threads that the list leaves out (another project's, when the list is scoped to one, or what a search leaves out) are not in it either, and a window of another Computer never asks a plugin. A plugin sees what the person sees.

## What the plugin answers

```lua
return {
  items = {
    { group = "waiting", title = "Waiting for you", items = {
      { thread = "t1", pane = "p11", note = "parser", badge = "42m", tone = "warn" },
    } },
    { text = "Nothing else waits", tone = "good" },
  },
  empty = "No Threads yet",   -- said where no Thread is left
}
```

A line is one of three things.

| Line | Fields |
|---|---|
| A group | `group` (its own id), `title`, `folded` (the way it opens), `items` (lines under it) |
| A Thread | `thread` (an id from the picture), `pane`, `title`, `note`, `badge`, `tone`, `items` (Threads that stand under it as a stack) |
| Words | `text` and `tone`, a line that nothing opens |

`tone` is one of `neutral`, `accent`, `good`, `warn`, `bad` and `info`. A group is folded or opened by a press, and the window remembers that over what the plugin says.

The window holds the answer to what it told. A document that is not made as this page says (a line that is none of the three, a word where a table goes, a tone that is not one of the six, two groups of one id, more lines or levels than the limits) is refused whole, with the words that say where. What only goes stale between the question and the draw is left out: a Thread that is gone (it was closed), an id that the window did not give, a pane that the Thread does not have, a Thread named twice and a group with nothing left in it. A Thread that was opened after the question is added at the end of the list until the plugin has answered again, so no Thread is ever missing.

The limits: 600 lines, 4 levels of groups and stacks, 80 letters in a group's title, 120 in a Thread's, 160 in a note, 12 in a badge and 200 in words.

## When the plugin fails

The window's own list is drawn again in the very frame that a plugin's list cannot be: it errors, it does not answer in 4 seconds, its document is refused, it is turned off, it crashes or it is taken away. A strip under the list says so and offers `Try again` and `Use the standard list`; the second takes the choice out of the file. A plugin that is started again is trusted again. Another plugin that goes, comes back or fails does not make the window ask a list again that has failed: only `Try again`, or a change of the list's own plugin, does.

A section whose plugin fails is a tray with one quiet line that says why and `Try again`. The Board is what it was.

The plugin is asked when the picture changes, never once for each frame, one question at a time and at least a quarter of a second apart. A Board that is shut asks nothing.

## Pick it

In Settings, Plugins, the card of the plugin has a row `Thread list` (`Standard`, or a list of the plugin), a switch for each section, and, for a plugin that fills the places of the window, the switch `List add-on`. The same choice is a key of the plugin's table in `config.toml`, which the plugin cannot write:

```toml
[plugin.waiting-first]
sidebar_list = "waiting-first"

[plugin.waiting-board]
board_sections = ["waiting"]
```

## Two examples to copy

[`plugins/waiting-first`](../plugins/waiting-first/plugin.toml) is a list that puts the Threads that wait for you first, in a group for each project with the longest wait on top, and the rest under them. [`plugins/waiting-board`](../plugins/waiting-board/plugin.toml) is a section that lists what waits, the longest wait first, each row landing on the pane that asks. Each folder has `fixtures` with invented Threads to try them with, and a check calls the function with one:

```sh
cursio plugin check plugins/waiting-board --call board_waiting --with '{"api":1,"threads":[{"id":"t1","title":"Fix the login","state":"waiting","limit":false,"unread":true,"pinned":false,"front":false,"agents":1,"panes":[{"id":"p1","state":"waiting","focused":false}],"project_name":"api","minutes":12}]}'
```

It prints what the function gave. The window then holds that answer to the same rules as above, so a document that the check shows is a document the window takes.
