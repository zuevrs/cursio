# Writing a Cursio Plugin (Rust, Python or Node)

A Cursio plugin is a small standalone program in `~/.config/cursio/plugins/<id>/` that the session server starts beside itself and talks to over `stdin` and `stdout` using
newline-delimited JSON. You can write it in Rust, Python or Node: each has a single-file SDK in `src/` (`cursio_plugin.rs`, `cursio_plugin.py`, `cursio_plugin.mjs`) that hides the wire
protocol and gives you callbacks, host calls, and declarative `tsp` surface builders, with the same host calls and the same events in all three.

