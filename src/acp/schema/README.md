# The schema of the Agent Client Protocol (copies of the SDK's own files, unchanged)

These are the JSON schemas of the [Agent Client Protocol](https://agentclientprotocol.com), version 1, as `@agentclientprotocol/sdk` ships them
(`schema/v1/schema.json` and `schema/v1/schema.unstable.json`). The checker reads the copies of SDK 2.6.0 (schema 1.31.0, taken on 2026-11-13 with
`npm pack @agentclientprotocol/sdk@2.6.0`). The copies of SDK 2.1.0, the one that `claude-agent-acp` 0.99.0 validates with, stay beside them and are not
read: a `diff` of the two says what a newer SDK changed, and `STABLE` and `UNSTABLE` can be pointed back at them. All are under the
Apache License 2.0, the licence of the protocol's own repository and SDK; `NOTICES.md` has the notice.

| file | what it is | read |
|---|---|---|
| `v1.schema.sdk-2.6.0.json` | the stable methods and fields, SDK 2.6.0 (schema 1.31.0), taken 2026-11-13 | yes |
| `v1.schema.unstable.sdk-2.6.0.json` | the same, with the methods and fields that are not settled yet (`session/fork`, `providers/*`, `mcp/message`), SDK 2.6.0, taken 2026-11-13 | yes |
| `v1.schema.sdk-2.1.0.json` | the stable methods and fields, SDK 2.1.0 | no |
| `v1.schema.unstable.sdk-2.1.0.json` | the same, with the methods and fields that are not settled yet, SDK 2.1.0 | no |

Who reads them: `src/acp/strict.rs` (`include_str!` in `src/acp/strict/table.rs`), in test builds and in the offscreen app only. The app that is
shipped and the headless server do not hold them: nothing here is compiled in without `cfg(any(test, feature = "offscreen"))`.

Why: the real adapters check every request against the schema of their SDK and answer `-32602 Invalid params` to one that does not fit, and
a stand-in does not. Until r124 the Thread's switch for Codex's fast mode and Claude's ultracode sent `{"configId", "value": true}` with no
`"type": "boolean"`, both real adapters refused it, and every stand-in took it. Strict mode (`CURSIO_ACP_STRICT=off|warn|fail`) refuses what the
schema refuses.

To take a newer copy: put the new file beside these with its SDK's version in the name, point `STABLE` or `UNSTABLE` in `table.rs` at it, and run
`cargo test --locked --release --features offscreen acp::tests::strict`: the test `the_walk_reads_every_keyword_of_both_copies` says when the new
copy brings a keyword that the checker does not read.
