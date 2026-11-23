# Plugins that draw by themselves

A plugin is a folder with a `plugin.toml` in it. Most plugins are programs that Cursio starts and talks to. A plugin of kind `luau` is a few files of Luau code instead. Cursio runs the code inside its own window, in a small sandbox, so no program is started and nothing is built.

This page is for the person who writes one. It lists everything the code can use, and it ends with a plugin to copy.

## Where this stands

- The engine, the limits and everything on this page are in Cursio, and `cursio plugin check` runs a plugin of this kind with them.
- The window does not start Luau code yet. A plugin of this kind that you turn on stands `failed` with the words `this Cursio has no engine for Luau code yet, so the plugin cannot run`, and none of its code runs.
- The scenes of a plugin, its `[[backgrounds]]`, are data. The window reads them from the folder itself, so they work today whether or not the code does.
- A plugin of this kind names `0.1.0-alpha.6` in `engines.cursio`. A Cursio that is older refuses to turn it on and says which one it needs.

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

## What the code can use

### Entry points

The code runs top to bottom when the plugin loads. The functions it defines at the top level are its entry points: `function ground_for(project) ... end` is a function that the host can call by the name `ground_for`. Data goes in and comes out as JSON, and the host calls one function at a time.

### `cursio.place`

`cursio.place{ place = "pane.chip", data = { ... } }` fills a place of the window. With no `data` it takes away what the plugin put there. The plugin must have `capabilities = ["places"]` in its manifest, or the call is refused with `permission_denied` and the words that say what to write.

| Place | How it is filled | What it takes |
|---|---|---|
| `pane.chip` | `cursio.place` | `{ text?, icon?, tone?, command?, tip?, picture? }` |
| `thread.background` | `[[backgrounds]]` in `plugin.toml` | `{ id, name, layers = [{ picture, depth }], parallax = { x, y }, reduced_motion }` |

A chip has at least one of `text`, `icon` and `picture`. `tone` is one of `neutral`, `accent`, `good`, `warn`, `bad` and `info`. A picture is `{ src = "img/dot.png" }`, a file of the plugin's own folder, or `{ data = "..." }`, the bytes in base64. It is a PNG, a JPEG or a WebP, and never an address: Cursio fetches nothing from the web for a plugin.

A scene is whole or it is left out. Its layers are pictures of the plugin's folder from the back to the front, and each has a `depth` from 0, which stands still, up to 8, which follows the pointer most. The window draws them itself, so the code has no part in how a scene looks. In Settings, Appearance, the row `Empty Thread background` lists the scenes of the plugins that are on, each by its name.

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

The kinds are `col`, `row`, `card`, `section`, `rule`, `spacer`, `text`, `md`, `code`, `diff`, `ansi`, `kv`, `badge`, `kbd`, `icon`, `spinner`, `elapsed`, `progress`, `list`, `item`, `tabs`, `editor`, `input`, `status`, `seg`, `overlay`, `toast`, `rows`, `button`, `table`, `select`, `switch` and `image`.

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

## An example to copy

The folder [`plugins/project-grounds`](../plugins/project-grounds/plugin.toml) gives the empty Thread a ground that depends on the project. It has four scenes in its manifest, and a few lines of Luau that choose one for a project. A project that is named in `grounds.luau` gets the scene that is written there, and any other gets one by the letters of its folder's name, so a project keeps its ground from one day to the next.

The files are `plugin.toml` (four scenes and one panel), [`init.luau`](../plugins/project-grounds/init.luau) (the function `ground_for` and the panel) and [`grounds.luau`](../plugins/project-grounds/grounds.luau) (the choice, loaded with `require("grounds")`). Check it, and ask for the ground of a project:

```sh
cursio plugin check plugins/project-grounds --call ground_for --with '{"name":"api","path":"/work/api"}'
```

It prints this. The time and the memory on the `loaded` line differ from run to run, and a Cursio older than `0.1.0-alpha.6` adds a line that begins with `note` and says the plugin needs a newer one. The check goes on all the same.

```text
Project Grounds 0.1.0 (project-grounds): Luau code, which runs in the window and starts no program
  loaded   init.luau, grounds.luau in 1 ms, 737 KiB held
  panel    grounds: 6 nodes, 104 bytes of text
             col
               text "A ground for each project"
               list
                 item "cursio: night"
                 item "docs: paper"
               text "Any other project gets one of: dawn, dusk, night, paper"
  called   ground_for({"name":"api","path":"/work/api"}) gave {"key":"project-grounds/dusk","scene":"dusk"}
  scene    dawn (Dawn): 2 layers, 784 bytes
  scene    dusk (Dusk): 2 layers, 895 bytes
  scene    night (Night): 2 layers, 941 bytes
  scene    paper (Paper): 2 layers, 722 bytes
ok
```

On a Cursio that reads this kind, install the folder with `cursio plugin install plugins/project-grounds`, turn it on with `cursio plugin enable project-grounds`, and pick one of its scenes in the row `Empty Thread background`. The choice by project is the code's part, and it waits for the window to start the code.
