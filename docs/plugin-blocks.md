# Blocks of an answer that a plugin draws

An agent fences a block of its answer with a word, as in ` ```metrics `. Cursio shows such a block as code. A plugin of kind `luau` may draw the blocks of a language instead: a chart for numbers, a table for the result of a run of tests, boxes and arrows for a flow. This page is for the person who writes one. [The page of plugins](plugins.md) says what the code can use, and [`plugins/answer-blocks`](../plugins/answer-blocks) is a plugin that draws three kinds of block, to copy.

## What a plugin says

In `plugin.toml`:

```toml
capabilities = ["blocks"]

[engines]
cursio = "0.1.0-alpha.15"

[[blocks]]
lang = "metrics"
```

- The word `blocks` in `capabilities` is the permission. The person who turns the plugin on is told which languages it draws (`Blocks: metrics`). A plugin that has `[[blocks]]` and not the word is refused, and so is one that is not of kind `luau`: a program draws its blocks with `[[fences]]`.
- `lang` is the word of the fence as an agent writes it: lower-case letters and digits, with `_`, `+`, `.` and `-` after the first, at most 24 long. A block whose word has capitals is asked for in lower case.
- `call` names the function that draws the block. With none, it is `block_` and the language with each letter that a name cannot hold written as `_` (`vega-lite` is drawn by `block_vega_lite`).
- A plugin may name 8 languages. A language may be named once in a plugin, and never also in `[[fences]]`.
- `mermaid`, `mmd`, `svg`, `csv`, `tsv`, `table` and `visual` are drawn by Cursio itself, and no plugin takes them over.
- `engines.cursio` is `0.1.0-alpha.15` or newer. A Cursio that is older would show every block as code and say nothing of why.

## What the code gets and gives

```lua
function block_metrics(request)
    -- request is { lang = "metrics", source = "...", status = "closed" }
    return ui.col{ ui.text("drawn") }
end
```

- The request has these three fields and nothing else: the word of the fence, the source exactly as it was written between the fences (at most 64 KiB), and `status`, which is always `closed`. The code is given no other part of the answer, the Thread, the agent or the project.
- The source is text, and the code reads it as data. Nothing in it is run, fetched or followed, and the page of plugins lists what the code can see.
- The function gives a document made with `ui` (the same as a panel's, held to the same limits), or `nil` to leave the block as code. A document of a block holds no `image`: a block is drawn from words and numbers.
- The window asks once for a block that is closed, and again only when its source changed. A block that the agent is still writing, or never closed, is code, and says so.
- A language that two plugins name is drawn by neither, and the blocks stay code.

## When there is no drawing

The block stays code, with the words of why where there is one, and the block is never lost:

- the plugin is off, was taken away, is unapproved or failed to start;
- the function is not in the code, gives `nil` or `false`, fails, or does not answer in 2.5 seconds;
- the document is refused: it is too large, it is not a document, or it holds a picture;
- the source is longer than 64 KiB.

What a function failed with is in the plugin's log, which the button `Logs` on its card shows. A block that was drawn goes back to code when the plugin is turned off, and is drawn again when it is turned on.

The window keeps what is its own around a drawn block: the switch between `Source` and `Preview`, and the button that copies the source. They give the source exactly as the agent wrote it, whatever the plugin did with it, and a plugin cannot draw over them.

## Two nodes for figures

Two kinds of node are for blocks, and only a plugin's document draws them.

`chart` draws numbers with the window's own painting:

| Prop | What it says |
| --- | --- |
| `type` | `bar` (the default) or `line`. |
| `values` | A list of numbers, for one series. |
| `series` | A list of `{ name, values }`, for more. A value that is not a number is a gap. |
| `labels` | The words under the places, one for each place of the longest series. |
| `unit` | The words after a number. |

At most 6 series of 64 values are drawn, and the chart says when more were given.

`diagram` draws boxes and arrows:

| Prop | What it says |
| --- | --- |
| `nodes` | A list of boxes: a word, or `{ id, label }`. |
| `edges` | A list of arrows. An arrow is `{ "a", "b" }`, `{ "a", "b", "words" }` or `{ from = "a", to = "b", label = "words" }`, with `a` and `b` the ids of boxes and the words optional. |
| `direction` | `down` (the default) or `right`. |

At most 40 boxes and 80 arrows are drawn, and the diagram says when more were given. An arrow to a box that is not there, a second arrow between the same two boxes and an arrow from a box to itself are no arrows. A name, a label and an id are cut to 28 characters.

## Try it

Check a block without a window:

```sh
cursio plugin check plugins/answer-blocks --call block_metrics --with '{"lang":"metrics","source":"[3, 5, 4]","status":"closed"}'
```

The check prints what the function gave. The plugin is not turned on by this, and is not turned on by anything but a person: `plugins/answer-blocks` is in the repository and is not one of the plugins that the app carries.
