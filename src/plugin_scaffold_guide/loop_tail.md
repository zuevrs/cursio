4. **Reload or watch**:
   - If the plugin is already enabled: `cursio plugin reload <id>`
   - Or run `cursio plugin dev <id>` to watch `src/`, `Cargo.toml`, and `plugin.toml`, rebuild on
     every save, and reload automatically when enabled (a Python or Node plugin has nothing to build, so a save only reloads it).
   - Read runtime logs with `cursio plugin logs <id>`. `cursio plugin doctor` says why a plugin is not
     running: after a failed build it names the `build.log` and says to fix the source and run
     `cursio plugin build <id>` again; a build that could not even start (no Rust) says what was missing, and so does a script that could not start (no `python3` or `node`).
   - A plugin that the person turned on stops with **Needs approval** when its `plugin.toml` or the
     program that `run` names changes, and a build changes the program (for a Python or Node plugin the
     program is every script file beside the one that `run` names, the SDK's copy among them). `reload`
     says so; ask the person to turn it on again (step 5).
5. **Ask the person to turn it on**:
   Cursio's own commands keep an agent from turning a plugin on: `cursio plugin enable <id>`
   refuses inside an agent pane (`$CURSIO_PANE`) and asks for a terminal, and the person turns it
   on in **Settings -> Plugins** in the Cursio window or by running that command in their own
   terminal outside any agent pane. You must not look for another way round it. Tell the user
   how to enable it and remind them: *turn on only plugins you wrote or trust*.

