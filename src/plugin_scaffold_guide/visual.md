## Or no program at all: a plugin that changes how the window looks (Luau)

When the person only wants Cursio to look different (a Thread background, a chip in the head of a pane, a line under the composer) write no program. A plugin of `kind = "luau"` is data and a few lines of Luau that the
window runs itself, in a small sandbox with no files, no network and no way to start a program. `cursio plugin new <id> --luau` writes a working one (`plugin.toml`, `init.luau`, `img/` with the pictures of a first scene and this
guide as `README.md`), and the plugin starts Off.

```toml
id = "my-look"
name = "My Look"
version = "0.1.0"
kind = "luau"
capabilities = ["places"]
engines = { cursio = "0.1.0-alpha.6" }

[[backgrounds]]
id = "dusk"
name = "Dusk"
dark = true
parallax = { x = -24, y = -10 }

[[backgrounds.layers]]
picture = "img/sky.png"
depth = 0.2

[[backgrounds.layers]]
picture = "img/far.png"
depth = 0.5
bleed = 0.05

[[backgrounds.layers]]
picture = "img/near.png"
depth = 0.8
bleed = 0.05
```

```lua
cursio.place{ place = "pane.chip", data = { text = "my look", tone = "accent", tip = "Made with an agent" } }
```

- A Thread background is a `[[backgrounds]]` table: `id`, `name` (32 letters), `dark` (the kind of window it is made for), `parallax` and layers from the back to the front. A layer is `picture` (a PNG, JPEG or WebP file of the
  plugin's own folder, at most 2 MiB, never an address), `depth` (0 stands still, 8 follows the pointer most), and optionally `opacity`, `bleed` and `motion` (a slow loop of `keys`). The window draws a scene itself, so
  the code has no part in how it looks, and a scene works whether or not the Luau runs.
- Chips and lines are the window's own controls: `cursio.place{ place = "pane.chip" | "composer.line" | "pane.menu", data = { text, icon, tone, tip, command } }` with `tone` one of `neutral`, `accent`, `good`, `warn`, `bad`
  or `info`. A plugin never sets a colour, a size or a font: the window draws it in the Theme the person has chosen, light or dark. A panel is `cursio.panel{ panel = "id", doc = ui.col{ ... } }` with the nodes of `ui`
  (`text`, `row`, `col`, `card`, `button`, `badge` and the rest), and the panel is listed under `[[panels]]` in `plugin.toml`.
- A file viewer draws the one file that the person opens with it, from `Open with TITLE` in the menu of a file. The plugin says `capabilities = ["file_viewers"]` and `engines = { cursio = "0.1.0-alpha.15" }` and lists up to 8
  `[[file_viewers]]` tables: `id` (a letter, then letters, digits and `_`), `title` (40 letters), and `extensions` (lower case, no dot) and `filenames`, 16 of each at most. Its code is the function `view_ID(input)`:
  `input.file` is `{ name, ending, size, cut, text }`, the head of that one file as text (256 KiB at most, with `cut` set when the file is bigger, and a file that is not text is never given), and `input.state` holds what the
  person typed into the fields of the document it drew last, by their `id`. It returns a document of `ui` nodes with no `image`, and it is called again after each change in a field. Try it on data you make up with
  `cursio plugin check <dir> --call view_ID --with JSON`.
- The code sees `cursio`, `ui` and the standard library without `io`, `debug`, `package` and `os` beyond the clock. It gets no transcript, no files of the person's (a file viewer is given the one file that the person opens
  with it, and nothing else), no shell and no agent. Calls are limited (2 s a call, 64 MiB).
- Check it with `cursio plugin check <dir>`: it loads the folder as an install does, runs the Luau once in memory, lists each scene it read and each call it refused, writes nothing of the person's and ends with 1
  when anything is wrong. Fix what it says and check again.
- Never turn the plugin on yourself. The person does it in Settings -> Plugins, which shows what it asks for, and a change to any file of it needs that approval again. Never touch `approved.json`, the settings, what the plugin
  stored or any other plugin.
- To change a plugin that already exists, work only in the folder you were given for it: a copy with its own id. Never edit the original, keep every file you did not need to change as it is, and change a picture by
  writing a new file under the same name or by naming a new one in the scene.

