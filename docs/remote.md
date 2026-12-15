# Other computers

You can have the shells and agents of another computer in this window: a Mac mini, a Linux server, a box in the cloud. They run there, in that computer's own session server, so they keep running when you close the window or the network drops.

To add one, open Settings, Computers. Or write it in `config.toml`:

```toml
[[machine]]
name = "devbox"
host = "me@devbox.example.com"
```

The other keys of a `[[machine]]` are:

- `command`: the Cursio to run there, when it is not on the path.
- `ssh_args`: more arguments for `ssh`.
- `watch`: keep an eye on its agents on the rail whether or not it is open.

A port of that computer can be shown on this one with `[[forward]]` (`machine`, `local`, `remote`, `label`).

## Put Cursio there

The other computer needs a Cursio. In Settings, Computers, **Install Cursio** copies the program for that kind of computer and says what it did. The bundle has the two programs for Linux when `./bundle.sh` was run with the musl targets, and the program for a Windows PC when it was given the file that a Windows computer built (`CURSIO_WINDOWS_EXE`, [docs/RELEASE.md](RELEASE.md)); without it a Windows PC is told which file it needs. A computer is a Windows one when its entry's `command` is a Windows program (`cursio.exe`); **Install Cursio** then goes the way of **Update Cursio**, which asks in PowerShell and keeps the build in `%LOCALAPPDATA%\Programs\Cursio`. The zip of Cursio for Windows has the two for Linux too, in the folder `remote` beside `cursio.exe`, so a window on Windows can set a Linux computer up. A copy built with `cargo` has no such folder: set the computer up from Cursio on a Mac or on a Linux computer, or build the part with no window on that computer (below). `cursio doctor --machines` says, for each computer of the config, whether it can be reached and which Cursio it has.

```sh
cursio doctor --machines
```

On a Linux computer the Cursio it needs is the part with no window. You can build it there yourself:

```sh
cargo build --locked --release --no-default-features
```

From a terminal, `cursio machine update NAME` updates one computer of the config. It compares the build and the kind of computer with the ones there, sends the program only when they differ, and switches it in one step.

```sh
cursio machine update devbox
```

The program of Cursio goes over `ssh` compressed (as a `gzip` stream, a little over 40% of its size) when Cursio installs or updates itself on a computer that has `gzip` to take it out, as every Mac and Linux computer has: a Mac's program of 105 MB is about 45 MB on the wire, and a program for Linux of 26 or 31 MB is about 12 or 13 MB. A computer that has no `gzip` is sent the program as it is, and so is a Windows computer, and a file that you send yourself.

A computer whose entry has a `command` runs that program, so an update cannot change what it runs. The command says so (`NAME runs PATH: the update did not change it`), asks nothing of the computer, and ends with 1, as Settings does.

## How it is reached

Cursio runs `cursio --stdio` on the other computer over `ssh`, which joins its input and output to the session server there. Nothing but `ssh` is needed between the two. `ssh` does the login with whatever keys, agent and settings you have for it, and the names of your own `~/.ssh/config` `Host` entries are offered in the palette.

A login that prints text (an `echo` in `~/.zshenv`, a message of the day, `Last login`) is skipped over: Cursio waits for its own first line and lets what comes before it go by, as far as 64 lines or 64 KiB. More than that is a login that does not stop (a loop, a `tail -f` in a dotfile), which no waiting mends.

The connection is then ended at once with `that computer prints text when a login begins (a line in ~/.zshenv or ~/.zprofile): Cursio cannot talk through it`, and not after the 25 seconds that a computer that says nothing is given. Print such text only when the shell is interactive (`[[ -o interactive ]]` in zsh).

## A Windows PC as a computer

A Windows PC can be one of the computers too. On that PC, Settings has the page **Set up this PC**, which checks four things while it is open: where Cursio is, OpenSSH Server running with port 22 let in on a network that Windows calls Private, the Mac's key in the file that the server reads with the access list it asks for, and the name and the address to type on the Mac. What is missing comes as commands with **Copy**, to paste into a PowerShell that you opened yourself with Run as administrator. Cursio changes nothing on the PC and asks for no rights of its own. On the Mac you add the PC in Settings, Computers, and put the `command` line that the page shows into its entry in `config.toml`.

## When it drops

A computer that drops comes back by itself. Cursio tries again after 1, 2, 4 ... up to 30 seconds, and a connection that goes silent is cut after 25 seconds. While it is away the chip says Reconnecting, the panes are veiled, and typing is refused, never sent late. What no waiting mends (a refused login, an unknown host key, no Cursio there) is said once.

## The command line, there

Commands about the computer they run on take `--machine NAME`. The Cursio on that computer runs it, and what it prints is printed here.

```sh
cursio git --machine devbox status
cursio sessions --machine devbox --json
cursio hooks look --machine devbox
cursio doctor --machine devbox
cursio schedule list --machine devbox
cursio omp-config --machine devbox list --json
```

`cursio worktree` takes it too. These need a computer called `devbox` in the config, so they are examples to adapt.

What the Cursio there says on its error output is printed here as it came, and the exit code there is the exit code here. When `ssh` itself cannot do its part (a refused login, a host key it does not trust, no route), the command says so in words with what to do, and ends with 1.

When the shell there cannot run Cursio, the command says so, in the computer's name and with the shell's own words, and ends with the shell's exit code, 126 or 127: the `command` is wrong, or Cursio was never put there. Mend it with the `command` of the computer in Settings, or with `cursio machine update NAME`.

**Next:** [scripts.md](scripts.md) drives the window from a file, and [agents.md](agents.md) says how each agent is connected.
