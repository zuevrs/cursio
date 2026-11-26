# Writing a Cursio Plugin (Python)

A Cursio plugin is a small standalone Python program in `~/.config/cursio/plugins/<id>/` that the session server starts beside itself (`python3 -B src/main.py`) and talks to over `stdin` and
`stdout` using newline-delimited JSON. The single-file SDK in `src/cursio_plugin.py` hides the wire protocol and gives you callbacks, host calls, and declarative `tsp` surface builders. It needs
Python 3.8 or newer and nothing else: no `pip install`, no build.

