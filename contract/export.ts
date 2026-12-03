// Writes contract.json: every RPC in upstream T3 Code's `WsRpcGroup` with JSON Schemas for its
// payload, success (or stream item) and error, sharing one `definitions` map.
//
//   node contract/export.ts [path/to/t3code]   (default: ../refs/t3code-upstream next to rt3c)
//
// The checkout must be at the SHA in UPSTREAM and have its dependencies installed (`vp i`).
import { createRequire } from "node:module";
import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const root = resolve(here, "..");
const t3 = resolve(process.argv[2] ?? join(root, "..", "refs", "t3code-upstream"));
const contracts = join(t3, "packages", "contracts");
const req = createRequire(join(contracts, "package.json"));
const load = (spec: string) => import(pathToFileURL(req.resolve(spec)).href);

const Schema = await load("effect/Schema");
const RpcSchema = await load("effect/rpc/RpcSchema");
const { WsRpcGroup } = await import(pathToFileURL(join(contracts, "src", "rpc.ts")).href);

type Json = Record<string, unknown>;
const definitions: Record<string, unknown> = {};
const conflicts = new Set<string>();

function schemaOf(s: unknown): Json {
  const doc = Schema.toJsonSchemaDocument(s);
  for (const [name, def] of Object.entries(doc.definitions ?? {})) {
    const prev = definitions[name];
    if (prev !== undefined && JSON.stringify(prev) !== JSON.stringify(def)) conflicts.add(name);
    definitions[name] = def;
  }
  return doc.schema as Json;
}

const rpcs: Json[] = [];
for (const [tag, rpc] of WsRpcGroup.requests as Map<string, any>) {
  const stream = RpcSchema.isStreamSchema(rpc.successSchema);
  const streamed = stream ? RpcSchema.getStreamSchemas(rpc.successSchema).value : undefined;
  rpcs.push({
    tag,
    stream,
    payload: schemaOf(rpc.payloadSchema),
    success: schemaOf(stream ? streamed.success : rpc.successSchema),
    error: schemaOf(stream ? Schema.Union([rpc.errorSchema, streamed.error]) : rpc.errorSchema),
  });
}
rpcs.sort((a, b) => String(a.tag).localeCompare(String(b.tag)));

const upstream = readFileSync(join(root, "UPSTREAM"), "utf8").trim();
const out = { upstream, rpcs, definitions };
writeFileSync(join(here, "contract.json"), JSON.stringify(out, null, 1) + "\n");
console.log(`contract.json: ${rpcs.length} rpcs, ${Object.keys(definitions).length} definitions`);
if (conflicts.size > 0) console.warn(`definition name conflicts (last one kept): ${[...conflicts].join(", ")}`);
