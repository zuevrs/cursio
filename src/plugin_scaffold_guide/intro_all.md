# Writing a Cursio Plugin (Rust, Python, Node or Luau)

A Cursio plugin is a small standalone program in `~/.config/cursio/plugins/<id>/` that the session server starts beside itself and talks to over `stdin` and `stdout` using
newline-delimited JSON. You can write it in Rust, Python or Node: each has a single-file SDK in `src/` (`cursio_plugin.rs`, `cursio_plugin.py`, `cursio_plugin.mjs`) that hides the wire
protocol and gives you callbacks, host calls, and declarative `tsp` surface builders, with the same host calls and the same events in all three. A plugin that only changes how the window looks
(a Thread background, a chip) is no program: it is pictures and a few lines of Luau, and the section on Luau below is the whole of it.

