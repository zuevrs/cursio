# Writing a Cursio Plugin (Node)

A Cursio plugin is a small standalone Node program in `~/.config/cursio/plugins/<id>/` that the session server starts beside itself (`node src/main.mjs`) and talks to over `stdin` and
`stdout` using newline-delimited JSON. The single-file SDK in `src/cursio_plugin.mjs` hides the wire protocol and gives you callbacks, host calls, and declarative `tsp` surface builders. It needs
Node 18 or newer and nothing else: no `npm install`, no build.

