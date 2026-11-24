# tmux

A tmux that you start in a Terminal pane is an ordinary program there: it gets the keys, and Cursio draws what it prints. Cursio's tabs and panes are its own, and tmux's windows are not shown as tabs. This page is about the other way round: Cursio can take tmux's prefix and keys for its own tabs and panes, and can read the keys of your `~/.tmux.conf`.

## A prefix, as in tmux

`keymap_prefix` is a key that is pressed first and followed, within a second and a half, by a second key that runs a command. In `[keys]` that second key is written `prefix` and the key:

```toml
keymap_prefix = "ctrl-a"

[keys]
split-right = ["cmd-d", "prefix |"]
```

Now ⌃A and then `|` splits the pane to the right, and ⌘D still does. A small card near the foot of the panes lists the keys that can come next while the second one is waited for; Esc ends the wait, and so does a key that is none of them. Not set, nothing is listened for and no key changes.

The prefix is heard in a Terminal pane only (a Thread's field keeps ⌃B for itself), and while one is set a program in a pane no longer gets that key by itself. Pressing the prefix twice sends the key to the program, as tmux's `send-prefix` does. So when tmux runs in a pane, give Cursio a prefix that is not tmux's (`ctrl-a` if tmux keeps its `C-b`), or press ⌃B twice for tmux.

## The tmux keys at once

Settings, Keyboard has a row **Preset**. Choosing tmux sets `keymap_prefix = "ctrl-b"` and gives these commands a key after it:

| After the prefix | Command |
| --- | --- |
| `c` | new tab |
| `&` | close tab |
| `n`, `p` | next tab, previous tab |
| `,` | rename tab |
| `%` | split right |
| `"` | split down |
| `x` | close pane |
| `z` | zoom pane |
| `o` | next pane |
| the arrows | the pane beside |

The page says what would change before anything is written. The keys that a command has stay, and Back to Cursio takes the new ones out and turns the prefix off again. tmux's digits, its resize keys and `l` are not in the set.

## Key modes, for tmux's key tables

A key mode is a set of keys that is on only for a while. It is a `[[key_mode]]` table, and a line of `[keys]` turns it on:

```toml
[[key_mode]]
name = "panes"

[key_mode.keys]
h = "focus-pane-left"
l = "focus-pane-right"
z = "zoom-pane"

[keys]
"key-mode:panes" = "ctrl-o"
```

⌃O turns on `panes`: a chip with its name stands in the bar, `h`, `l` and `z` run their commands, and Esc ends it. A mode never takes a key in a Thread's field or in a Terminal pane that runs a program of its own, which is where tmux is, unless the mode says `takes_input = true`. The palette has a line `Key mode: panes` that turns it on without its key.

## Copy mode, as in tmux

⇧⌘E (Alt-Shift-E on Windows; `copy-mode` in `[keys]`, `Copy mode` in the palette) turns a Terminal pane's keys into a cursor over what the pane keeps, as tmux's `prefix [` does with `mode-keys vi`. A badge at the top right of the pane says that it is on, what is selected and where the cursor is in the history; the same key leaves it.

| Keys | What they do |
| --- | --- |
| `h` `j` `k` `l`, the arrows | move one cell or row |
| `w` `b` `e`, `W` `B` `E` | by word, and by blanks |
| `0` `^` `$` | to the start, the first letter, the end of the line |
| `H` `M` `L` | to the top, the middle and the foot of the screen |
| `gg` `G` | to the oldest line and to the live screen |
| `Ctrl-b` `Ctrl-f`, `Ctrl-u` `Ctrl-d` | a page and a half page back or on |
| `{` `}` | to the paragraph before or after |
| a number, then a key | repeats it that many times |
| `v` `V` `Ctrl-v` | begin a selection by character, by line, by block (the same key again ends it) |
| `o` | swaps the ends of the selection |
| `y` or Return, `Y` | copy the selection, copy to the end of the line |
| `f` `F` `t` `T`, then a letter | find the letter in the line; `;` and `,` repeat it, the same way or back |
| `/` `?`, then words and Return | search the history (small letters find both, a capital makes it exact); `n` and `N` go on and back |
| Escape | lets the selection go, then ends the mode and puts the pane back where it was |
| `q`, `Ctrl-c` | end the mode at once |

A copy ends the mode with what was copied still selected and in sight, as `copy-selection-and-cancel` does. A press of the pointer or a paste ends it too. These keys are fixed: there is no setting for them, and the `copy-mode-vi` table of a tmux.conf is not read. To open it by tmux's own key, set a prefix and give the command a key after it: `copy-mode = ["cmd-shift-e", "prefix ["]`.

## Bring your tmux.conf along

`cursio import --keys` reads the keys that tmux left on this Mac (`~/.tmux.conf` or `~/.config/tmux/tmux.conf`) and says, for each, the command of Cursio's it is for and the line of `[keys]` it would be. A key that has no counterpart (a key inside tmux's copy mode, which has fixed keys here, a key table, a key that types text) is listed apart, with the reason. It only reads: nothing is written and no program is run.

```sh
cursio import --keys --from tmux
cursio import --keys --from tmux --file ~/dotfiles/tmux.conf
cursio import --keys --from tmux --json
```

Settings, Appearance, Import shows the same plan. Its button **Add these keys** is the only thing that writes: it adds each key to the row of its command in `[keys]`, and for a key after a prefix (tmux's `C-a c`) it also sets `keymap_prefix` when there is none.

For every key and setting, see [REFERENCE.md](REFERENCE.md).
