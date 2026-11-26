- **A Node plugin**: it is `node src/main.mjs` in the plugin's folder, with the scrubbed environment above, and it has Node's built-in modules only. An idle Node process holds about 45 of the 64 MiB
  that the cap allows, so build no large structures and load no large modules. What the approval pins is every `.mjs`, `.cjs` and `.js` file of `src/` and the folders below it, so the SDK's copy is
  part of what the person approved (`node_modules` is not).
