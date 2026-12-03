# t3-wire

T3 Code's WebSocket protocol: Effect RPC JSON frames (`envelope`) and a Rust type for every RPC
payload, success, stream item and error in upstream's `WsRpcGroup` (`rpc`, `types`, `lit`).

```rust
use t3_wire::rpc::{OrchestrationSubscribeThread, Rpc, ServerGetConfig};

let tag = ServerGetConfig::TAG; // "server.getConfig"
type Config = <ServerGetConfig as Rpc>::Success; // t3_wire::types::ServerConfig
assert!(OrchestrationSubscribeThread::STREAM); // Chunk items are `<.. as Rpc>::Success`
```

## Regenerate

From the repo root, with upstream checked out at `../refs/t3code-upstream` (next to this checkout or
next to the main one when this is a worktree; `node contract/export.ts <dir>` overrides) at the SHA in
`UPSTREAM`, its dependencies installed:

```sh
node contract/export.ts && cargo run -p t3-wire-codegen
```

(Where several agents share one machine, run the cargo half under the shared build lock with
`flock`.) Running it twice changes nothing. It rewrites:

- `contract/contract.json`: `{ upstream, rpcs, definitions, brands }`. Every RPC with JSON Schemas of
  the *encoded* side (what is on the wire), every named schema under `definitions`, the names of
  branded ids under `brands`.
- `src/generated/`: `types/` (one type per definition, plus inline structs and unions named after
  where they appear), `lit/` (one zero-sized type per string, boolean or number literal), `rpcs/`
  (one marker per RPC, plus `rpcs::ALL`). Rustfmt'd and split into `part_NN.rs` files of at most 800
  lines. Never edit them by hand.
- The fallback table at the end of this file.

## How the export works (`contract/export.ts`)

- RPCs come from `WsRpcGroup.requests`, schemas through `Schema.toCodecJson`, which is what
  `RpcSerialization.layerJson` puts on the wire. A stream's error is the union of the RPC's error and
  the stream's error.
- References instead of inlining: a schema upstream exports keeps its export name (`ServerConfig`).
  A schema with no export of its own but an identifier keeps that (`*Encoded` stripped). That took
  the file from 6 MB to about 1.8 MB and is how the `OrchestrationTurnDiffRange` clash went away:
  two different schemas no longer compete for one inlined name.
- `withRecordIdTable` is loaded as the identity (a module hook patches its source). Its compact-id
  wire form is opt-in per request (`acceptCompactIds`) and rt3c never opts in, so the wire carries
  the plain record shape.
- Upstream's forward-compatible decoders (`ForwardCompatibleOptional`, `ForwardCompatibleNullable`,
  `OmittedWhenNull`, `ForwardCompatibleArray`, `ForwardCompatibleUnion`) export as `anyOf[T, {}]`
  ("`T`, or anything, which we drop"). Codegen turns that into `support::lenient*`: a value that does
  not decode becomes `None` or is dropped from its array, as upstream does, instead of failing the
  whole message.
- `ModelSelection` is the one schema whose source side differs from what servers send; the export
  uses its decoded struct everywhere (`WIRE_IS_DECODED_SIDE`).
- HttpApi modules (`environmentHttp.ts`, `relay.ts`, `index.ts`) are not read: they derive codecs at
  import time, before the rewrites above could apply. Nothing in `WsRpcGroup` needs them.

## Rust shapes

| Schema | Rust |
| --- | --- |
| `Struct` | `struct`, `#[serde(rename_all = "camelCase")]`, snake_case fields |
| `optionalKey(T)` / `optional(T)` | `Option<T>`, omitted when `None` |
| `NullOr(T)` | `Option<T>`, sent as `null` when `None` |
| `optional(NullOr(T))` | `Option<Option<T>>`: absent is `None`, `null` is `Some(None)` (commands use `null` to clear and absence to leave alone) |
| `Record(String, T)` | `BTreeMap<String, T>` |
| `Literal("x")` | `lit::X` (only decodes `"x"`); a union of string literals is a plain `enum` with `as_str()` |
| union tagged by `_tag`, `type` or `kind` | `enum` with one tuple variant per member; decoding dispatches on the tag. `ForwardCompatibleUnion` adds `Unknown(Value)` for tags this build does not know |
| other unions | `#[serde(untagged)] enum`, tried in order |
| brands (`ThreadId`, `ProjectId`, …) | `pub type ThreadId = String;`: Effect erases brands from the AST, so ids of different kinds are the same type here |
| recursion | `Box` on the edges that need it (`KeybindingWhenNode`) |
| `Struct({})` payload | `support::Empty`, sent as `{}` |
| `Void` success | `()`, sent as `null` |
| `Never` error | `support::Never`, which nothing decodes into |

Names: a definition keeps upstream's name (`OrchestrationV2ThreadStreamItem`). An inline type is
named after its owner and field (`ServerConfigProvidersItem`) or its tag (`OrchestrationV2CommandThreadCreate`).
An RPC's marker is its tag in PascalCase (`orchestration.subscribeThread` →
`OrchestrationSubscribeThread`); an inline payload, success or error is `<Marker>Payload` /
`Success` / `Error` (or `<Marker>Rpc…` when that name is taken).

## Fixtures

`tests/fixtures/*.json` are frames recorded from upstream's own server at the SHA in `UPSTREAM`,
started against a throwaway base dir, by `tests/fixtures/capture.mjs` (which also sanitizes them).
`tests/live_frames.rs` decodes each frame into its RPC's types, encodes it again and checks the JSON
is unchanged: `server.getConfig`, `server.getSettings`, `server.probe`, `projects.ensureScratch`,
`orchestration.dispatchCommand` (`thread.create`), a `subscribeShell` snapshot, a `subscribeThread`
snapshot, `subscribeServerLifecycle`, a typed failure and a rejected payload. To record again:

```sh
cd <upstream>/apps/server
node src/bin.ts serve --base-dir /tmp/t3-fixture/t3home --host 127.0.0.1 --port 47913 --no-browser /tmp/t3-fixture/project
node src/bin.ts auth session issue --base-dir /tmp/t3-fixture/t3home --token-only > /tmp/t3-fixture/token
node <rt3c>/crates/t3-wire/tests/fixtures/capture.mjs 47913 /tmp/t3-fixture/token /tmp/t3-fixture/t3home
```

Never point `--base-dir` at the T3 Code install you use.

A clean `cargo build -p t3-wire` takes about two minutes and one rustc peaks around 3.2 GB.

## Where the types are open

<!-- fallbacks:start -->
128 positions fall back to `serde_json::Value` (or a map of them), because upstream's schema is open there:

| Field | Schema | Count | Example |
| --- | --- | --- | --- |
| `cause` | any JSON value | 81 | `AcpRegistryOperationError.cause` |
| `config` | any JSON value | 4 | `ClientServerSettingsPatch.secretProviders{}.config` |
| `input` | any JSON value | 4 | `OrchestrationV2ThreadHistoryPage.items[].item<dynamic_tool>.input` |
| `output` | any JSON value | 4 | `OrchestrationV2ThreadHistoryPage.items[].item<dynamic_tool>.output` |
| `outputSchema` | object with any properties | 3 | `OrchestrationV2Command<thread.create>.initialMessage.outputSchema` |
| `1` | object with any properties | 2 | `DeviceActionInput<sendPush>.payload|1` |
| `address` | any JSON value | 2 | `WorkflowRunReference.address` |
| `colors` | object with any properties | 2 | `EnvironmentTheme.colors` |
| `content` | array of any JSON value | 2 | `McpAppCallToolResult.content` |
| `env` | object with any properties | 2 | `TerminalAttachInput.env` |
| `result` | any JSON value | 2 | `WorkflowRun.result` |
| `worktreeSubmodules` | any JSON value | 2 | `ServerSettings.projectSettingsOverrides{}.worktreeSubmodules` |
| `ProviderUserInputAnswers` | object with any properties | 1 | `ProviderUserInputAnswers` |
| `SourceControlHostSettings` | object with any properties | 1 | `SourceControlHostSettings` |
| `_meta` | any JSON value | 1 | `McpAppCallToolResult._meta` |
| `arguments` | object with any properties | 1 | `McpAppCallToolInput.arguments` |
| `contents` | array of any JSON value | 1 | `McpAppReadResourceResult.contents` |
| `dark` | object with any properties | 1 | `EnvironmentTheme.variants.dark` |
| `disabledSkills` | any JSON value | 1 | `ServerSettings.projectSettingsOverrides{}.disabledSkills` |
| `environmentIcon` | any JSON value | 1 | `ServerSettings.environmentIcon` |
| `hiddenThreadTags` | array of any JSON value | 1 | `ServerSettings.hiddenThreadTags` |
| `light` | object with any properties | 1 | `EnvironmentTheme.variants.light` |
| `mcpServers` | any JSON value | 1 | `ServerSettings.projectSettingsOverrides{}.mcpServers` |
| `payload` | any JSON value | 1 | `OrchestrationV2ThreadStreamItem<event>.event.payload` |
| `records` | array of any JSON value | 1 | `OrchestrationMessageContext.records` |
| `request` | any JSON value | 1 | `WorkflowQuestion.request` |
| `structuredContent` | any JSON value | 1 | `McpAppCallToolResult.structuredContent` |
| `structuredContent` | object with any properties | 1 | `McpAppUpdateModelContextInput.structuredContent` |
| `tool` | any JSON value | 1 | `McpAppToolInfo.tool` |
| `value` | any JSON value | 1 | `OrchestrationV2RunOutput.value` |

Every lenient position is a struct field or an array, so the forward-compatible decoding described above holds everywhere.
<!-- fallbacks:end -->
