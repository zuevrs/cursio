# The Windows guard

Cursio does not run on Windows yet. The Windows work (the `os_*` modules, the native window) is done in many packs at once, and a
guard keeps them from undoing each other and keeps new code from making it worse. This folder is the guard's tools. The rules for
people who write code are in [../../docs/WINDOWS.md](../../docs/WINDOWS.md).

| File | What it is |
| --- | --- |
| `check.sh` | Runs `cargo check` for `x86_64-pc-windows-msvc` from a Mac or Linux machine in one of four shapes and prints ONE line, `SHAPE ERRORS FILES` |
| `ratchet.sh` | Compares the numbers of `check.sh` with `.github/windows-errors.txt`: fails when one grows, says `lower the file to N` when one shrinks |
| `rc-stub.sh` | A stand-in resource compiler, so that the window shapes can be checked on a Mac (see below) |
| `test_check_ratchet.sh` | 62 cases that try the three scripts above on made-up text and a stand-in `cargo`; run by hand, `bash release/windows/test_check_ratchet.sh` |
| `GATE.md` | The lines that put the check into `par gate` and the round, and what each repository variable of the Windows CI does |
| `setup_pc.ps1` | Makes the small Windows 11 PC ready; [../../docs/WINDOWS_PC.md](../../docs/WINDOWS_PC.md) says how |

The workflow is `.github/workflows/windows.yml`. The tables of places that build and are still wrong are in `src/win_rules/tests.rs` (its module is `src/win_rules.rs`).

## The four shapes

| Shape | Cargo flags | What it checks | In the ratchet |
| --- | --- | --- | --- |
| `headless` | `--no-default-features` | The session server that runs on a computer with no window | yes |
| `window` | none | The app: the window and everything under it | yes |
| `tests` | `--no-default-features --tests` | The test code, which is built for Windows too | yes |
| `offscreen` | `--features offscreen` | The app with the scripted harness and PNG output | no: by hand |

On the base these were measured (commit `1166987c2`, which is the base `2a0eb0cfa` and the new files of this folder, nothing of the
app changed): `headless` 404 errors in 68 files, `window` 424 in 78, `tests` 843 in 196, `offscreen` 424 in the same 78 files as
`window`. Every headless file is also in the window list, which has 10 more. That is why `offscreen` is not a number of its own:
it adds no error that `window` does not have. `cargo check` with `--message-format json` gave the same 404 and 843 as the lines of
text that the script counts (an error counts when it has a place: `file:line:column: error`).

## Why two stand-ins for the window shapes

The window shapes build `gpui-pre`, the windowing crate, for Windows on a machine that is not Windows. Two of its build steps
expect a Windows machine, and without a stand-in the check would stop in a build script before it looked at our code.

- **The resource compiler.** The `build.rs` of `gpui-pre-0.3.9` has the feature `windows-manifest`, which calls `embed_resource`,
  which runs a resource compiler (`rc.exe`, or `windres` elsewhere) to put a manifest into the program. There is none on a Mac. The
  script sets `RC_x86_64_pc_windows_msvc` to `rc-stub.sh`, which says `GNU windres` when it is asked its version (that is how
  `embed_resource` recognises a compiler), writes an empty file where it is told to, and exits 0. Nothing is compiled, and nothing
  needs to be: `cargo check` never links, so the resource is never read.
- **The shaders.** The `build.rs` of `gpui-pre-windows` compiles its HLSL shaders with `fxc.exe`, but only on a Windows host and
  only when debug assertions are off, and `directx_renderer.rs` includes the compiled bytes only under `cfg(not(debug_assertions))`.
  The script sets `CARGO_PROFILE_RELEASE_DEBUG_ASSERTIONS=true`, so there is nothing to compile and nothing to include. Our own
  code has no `cfg(debug_assertions)` (`rg debug_assertions src` finds none on this base), so the flag changes what is checked only
  inside the dependencies: where they have a debug flavour and a release flavour, the check sees the debug one.

Neither stand-in lets an error of ours pass. They only take away two failures that are the machine's and not the code's. Run them on
a Windows host and neither is needed: the real tools are there.

## Where the Windows standard library comes from

`cargo check --target` needs the standard library of the target. Two ways, in the order the script tries them:

1. `WIN_SYSROOT=FOLDER`: a folder that holds `lib/rustlib/x86_64-pc-windows-msvc`. The script gives it to rustc as its sysroot with
   `RUSTFLAGS=--sysroot=FOLDER` (with `--target` given, `RUSTFLAGS` reach only the crates of the target, never a build script
   or a proc macro, so the host's own tools are not touched). Take the archive `rust-std-1.95.0-x86_64-pc-windows-msvc.tar.xz`
   from Rust's own distribution (`static.rust-lang.org/dist`; check its sha256, `7c659bdc88646e7e1befa370881bd311be87b26f006933a28b40dcab2f7cc832`
   for 1.95.0), unpack it, and link the folder:

   ```sh
   tar -xf rust-std-1.95.0-x86_64-pc-windows-msvc.tar.xz
   mkdir -p FOLDER/lib/rustlib
   ln -s "$PWD/rust-std-1.95.0-x86_64-pc-windows-msvc/rust-std-x86_64-pc-windows-msvc/lib/rustlib/x86_64-pc-windows-msvc" \
         FOLDER/lib/rustlib/x86_64-pc-windows-msvc
   ```

2. Without it, the toolchain's own: `rustup target add x86_64-pc-windows-msvc` once.

The CI job installs the target with rustup. A worker whose machine refuses `rustup target add` uses the first way.

## What the check does not see

- What fails only at link time or at run time. `cargo check` stops after type checking.
- Code that is under `cfg(not(windows))` or `cfg(unix)`. That code is skipped, and that is the point of the Windows work.
- What builds and is wrong on Windows without a word: a `/`, a read of `HOME`, a child with no console. That is
  `src/win_rules/tests.rs` for three of the twelve kinds, and the list in `docs/WINDOWS.md` for the rest.
- A dependency that has no Windows version or needs a Windows host to build. Apart from the two above, this base had none.
- `cargo deny`: the licences and sources of the Windows targets are checked by `cargo deny`, whose `deny.toml` now lists both
  Windows targets. Advisories need the network and are the Dependencies job's.
