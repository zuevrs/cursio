## The Authoring Loop

1. **Scaffold once**:
   ```sh
   cursio plugin new <id> --python --description "What this plugin does"
   ```
   This creates `~/.config/cursio/plugins/<id>/` with `plugin.toml`, `src/cursio_plugin.py` (the SDK: leave it as it is), and `src/main.py` (your program). The plugin starts **Off**.
2. **Edit `plugin.toml` and `src/main.py`**:
   Python 3.8 or newer and its standard library only: the program is run as it is by `python3 -B src/main.py` (`python` on Windows), so there is no `pip install`, and a module that you
   add beside `main.py` is imported by its name (`import tidy`). Check the syntax without running it: `python3 -c "import ast; ast.parse(open('src/main.py').read())"`.
3. **Nothing to build**:
   `cursio plugin build <id>` says so and changes nothing. Go on to step 4.
