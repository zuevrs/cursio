## Pick the language

All three speak the same protocol with the same host calls and events (each SDK is one file, copied into `src/`), so the language is a choice about the person's machine, not about Cursio:

1. If the person named a language, use it.
2. Otherwise use the language of the project you are in when it is one of the three and is installed (a `Cargo.toml`, a `package.json`, a `pyproject.toml` or `requirements.txt`), and
   otherwise the first of these that is installed: **Python** (`python3 --version`, 3.8 or newer), **Node** (`node --version`, 18 or newer), **Rust** (`cargo --version`, 1.88 or newer).
   Python and Node have no build step and nothing to fetch, so the plugin works as soon as the person turns it on; Rust makes the smallest and fastest program, and needs the compiler and a build.
3. If none of them is installed, ask the person which to get. Never install a compiler or an interpreter without their word.

Scaffold with `cursio plugin new <id> --python`, `--node` or `--rust` (the default). The memory cap below is the same for every language, and an idle Python plugin holds about 13 MiB, an idle Node
one about 45 MiB and a Rust one a few: choose Python or Rust over Node for a plugin that keeps much in memory. A plugin that only changes how the window looks is none of the three:
it is Luau and pictures, made with `cursio plugin new <id> --luau` (the next section).

