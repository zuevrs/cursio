## The Authoring Loop

1. **Scaffold once**:
   ```sh
   cursio plugin new <id> --node --description "What this plugin does"
   ```
   This creates `~/.config/cursio/plugins/<id>/` with `plugin.toml`, `src/cursio_plugin.mjs` (the SDK: leave it as it is), and `src/main.mjs` (your program). The plugin starts **Off**.
2. **Edit `plugin.toml` and `src/main.mjs`**:
   Node 18 or newer and its built-in modules only: the program is run as it is by `node src/main.mjs`, so there is no `npm install`, and the files are ES modules (`import { x } from "./tidy.mjs"`).
   Check the syntax without running it: `node --check src/main.mjs`.
3. **Nothing to build**:
   `cursio plugin build <id>` says so and changes nothing. Go on to step 4.
