# t3-wire

T3 Code's WebSocket protocol: Effect RPC JSON frames (`envelope`), RFC 9449 ES256 DPoP & OAuth
`/oauth/token` auth (`dpop`, `auth`), `\u{001e}` frame splitting/joining (`framing`), native +
wasm32 WebSocket `RpcSession` (`session`), and lean hand-written forward-compatible wire types
(`rpc`, `types`) for the RPCs rt3c calls.

```rust
use t3_wire::rpc::{OrchestrationSubscribeThread, Rpc, ServerGetConfig};

let tag = ServerGetConfig::TAG; // "server.getConfig"
type Config = <ServerGetConfig as Rpc>::Success; // t3_wire::types::ServerConfig
assert!(OrchestrationSubscribeThread::STREAM); // Chunk items are `<.. as Rpc>::Success`
```

## Design

Wire types in `src/types.rs` are written by hand and decode leniently (`#[serde(default)]`,
ignoring unknown keys, `Unknown(Value)` on tagged unions, `support::lenient_vec` on lists) so
rt3c stays compatible with newer T3 Code Nightly servers without regenerating schemas.

When adding a new RPC:
1. Add its input/output structs to `src/types.rs`, citing upstream `packages/contracts/src/*.ts`.
2. Add a `define_rpc!(...)` entry in `src/rpc.rs`.
3. Add a fixture check in `tests/live_frames.rs` if recorded frames are available.

## Fixtures

`tests/fixtures/*.json` are frames recorded from upstream's server at `UPSTREAM`, started against
a throwaway `--base-dir`, by `tests/fixtures/capture.mjs` (which also sanitizes them).
`tests/live_frames.rs` verifies each fixture decodes cleanly into the corresponding RPC types.
To record again:

```sh
cd <upstream>/apps/server
node src/bin.ts serve --base-dir /tmp/t3-fixture/t3home --host 127.0.0.1 --port 47913 --no-browser /tmp/t3-fixture/project
node src/bin.ts auth session issue --base-dir /tmp/t3-fixture/t3home --token-only > /tmp/t3-fixture/token
node <rt3c>/crates/t3-wire/tests/fixtures/capture.mjs 47913 /tmp/t3-fixture/token /tmp/t3-fixture/t3home
```

Never point `--base-dir` at the T3 Code install you use.
