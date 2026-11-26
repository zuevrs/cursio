# Writing a Cursio Plugin (Rust)

A Cursio plugin is a small standalone Rust binary in `~/.config/cursio/plugins/<id>/` that the
session server starts beside itself and talks to over `stdin` and `stdout` using newline-delimited
JSON-RPC 2.0. The single-file SDK in `src/cursio_plugin.rs` hides the wire protocol and gives you
typed callbacks, host calls, and declarative `tsp` surface builders.

