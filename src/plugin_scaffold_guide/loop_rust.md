## The Authoring Loop

1. **Scaffold once**:
   ```sh
   cursio plugin new <id> --description "What this plugin does"
   ```
   This creates `~/.config/cursio/plugins/<id>/` with `plugin.toml`, `Cargo.toml`, `Cargo.lock`,
   `src/cursio_plugin.rs`, and `src/main.rs`. The plugin starts **Off**.
2. **Edit `plugin.toml` and `src/main.rs`**:
   Keep `serde` and `serde_json` as the only dependencies so builds stay fast and offline.
   The scaffold is Rust edition 2024 with `rust-version = "1.88"`: it needs Rust 1.88 or newer, and
   an older Cargo refuses it (`rustup update` brings a newer one).
3. **Build and inspect compiler errors**:
   ```sh
   cursio plugin build <id>
   ```
   Prints at most the first 40 lines of compiler errors (`file:line:col`) and writes the full output
   to `<data_dir>/plugins/<id>/build.log`.
