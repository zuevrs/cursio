# Other computers

A computer that is not this one (a Mac mini, a Linux server, a box in the cloud) can be in the same window. Its shells and agents
run there, in its own session server; the window shows them like the ones here, and they keep running when the window is closed.

## How it is reached

Cursio runs `cursio --stdio` on the other computer over `ssh`, which joins its input and output to the session server there. Nothing
but `ssh` is needed between the two, and `ssh` does the login with whatever keys, agent and settings you have for it. The names
of your own `~/.ssh/config` `Host` entries are offered in the palette.

A login that prints text (an `echo` in `~/.zshenv`, a message of the day, `Last login`) is skipped over: Cursio waits for its own
first line and lets what comes before it go by, as far as 64 lines or 64 KiB. A person's login says a few lines and a long message of the
day forty, so more than that is a login that does not stop (a loop, a `tail -f` in a dotfile), which no waiting mends, and the
connection is ended at once with `that computer prints text when a login begins (a line in ~/.zshenv or ~/.zprofile): Cursio cannot
talk through it`, and not after the 25 seconds that a computer that says nothing is given. Print such text only when the shell is
interactive (`[[ -o interactive ]]` in zsh).

The other computer needs a Cursio. On a Linux computer it is the part with no window:

```sh
cargo build --locked --release --no-default-features
```

The app can also put it there: Settings, Computers, "Install there" copies the program for that kind of computer (the bundle has
the two for Linux when `./bundle.sh` was run with the musl targets) and says what it did. `cursio doctor --machines` says, for
each computer of the config, whether it can be reached and which Cursio it has.

```sh
cursio doctor --machines
```

From a terminal, `cursio machine update NAME` does the same for one computer of the config: it compares the build and the kind of
computer with the ones there, sends the program only when they differ, and switches it in one step. `--json` says what was sent and
whether the other side was up to date already. A computer whose entry has a `command` runs that program, so an update cannot change
what it runs: the command says so (`NAME runs PATH: the update did not change it`), asks nothing of the computer, and ends with 1
(`--json` has the same words in `message`, with `sent` and `up_to_date` false), as Settings does.

```sh
cursio machine update devbox
```

## Adding one

Settings, Computers, or by hand in `config.toml`:

```toml
[[machine]]
name = "devbox"
host = "me@devbox.example.com"
```

The other keys of a `[[machine]]` are `command` (the Cursio to run there, when it is not on the path), `ssh_args` (more arguments
for `ssh`) and `watch` (keep an eye on its agents on the rail whether or not it is open). A port of that computer can be shown
on this one with `[[forward]]` (`machine`, `local`, `remote`, `label`).

## When it drops

A computer that drops comes back by itself: Cursio tries again after 1, 2, 4 ... up to 30 seconds, and a connection that goes
silent is cut after 25 seconds. While it is away the chip says Reconnecting, the panes are veiled, and typing is refused, never
sent late. What no waiting mends (a refused login, an unknown host key, no Cursio there) is said once.

## The command line, there

Commands about the computer they run on take `--machine NAME`: the Cursio on that computer runs it, and what it prints is
printed here.

```sh
cursio git --machine devbox status
cursio sessions --machine devbox --json
cursio hooks look --machine devbox
cursio doctor --machine devbox
cursio schedule list --machine devbox
cursio omp-config --machine devbox list --json
```

`cursio worktree` takes it too. These need a computer called `devbox` in the config, so they are examples to adapt.

What the Cursio there says on its error output is printed here as it came, and the exit code there is the exit code here. When `ssh`
itself cannot do its part (a refused login, a host key it does not trust, no route), the command says so in words with what to do, and
ends with 1. When the shell there cannot run Cursio (its `command` is wrong, or Cursio was never put there) the command says that, in
the computer's name, with the shell's own words and the two ways to mend it (the `command` of the computer in Settings, or
`cursio machine update NAME`), and ends with the shell's exit code, 126 or 127.
