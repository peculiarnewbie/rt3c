// Writes contract.json: every RPC in upstream T3 Code's `WsRpcGroup` with JSON Schemas for its
// payload, success (or stream item) and error, all sharing one `definitions` map.
//
//   node contract/export.ts [path/to/t3code]
//
// The default checkout is ../refs/t3code-upstream next to rt3c (or next to the main checkout when
// this is a linked git worktree). It must be at the SHA in UPSTREAM and have its dependencies installed (`vp i`).
//
// The schemas describe the wire: the encoded side of `Schema.toCodecJson`, which is what
// `RpcSerialization.layerJson` uses for every payload, exit and chunk. All roots go through one
// `SchemaRepresentation.toRepresentations` call, so a named schema is emitted once and every RPC
// refers to it with `{"$ref": "#/$defs/<Name>"}`.
//
// Names: a schema upstream exports keeps its export name (`ServerConfig`), a tagged error its
// identifier; anything else stays inline and the codegen names it from where it is used. Brands
// (`ThreadId`) are erased by Effect, so they are listed separately under `brands`.
//
// Then `cargo run -p t3-wire-codegen` turns this file into crates/t3-wire/src/generated/.
import { execFileSync } from "node:child_process";
import { createRequire, registerHooks } from "node:module";
import { existsSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const root = resolve(here, "..");
// `../refs/t3code-upstream` next to the main checkout (a linked worktree lives elsewhere).
const mainCheckout = dirname(
  resolve(root, execFileSync("git", ["rev-parse", "--git-common-dir"], { cwd: root, encoding: "utf8" }).trim()),
);
const t3 = resolve(
  process.argv[2] ??
    [root, mainCheckout].map((r) => join(r, "..", "refs", "t3code-upstream")).find(existsSync) ??
    join(root, "..", "refs", "t3code-upstream"),
);
const contracts = join(t3, "packages", "contracts");
const req = createRequire(join(contracts, "package.json"));
const load = (spec: string) => import(pathToFileURL(req.resolve(spec)).href);

// `withRecordIdTable(schema)` (orchestrationV2IdTable.ts) wraps a schema in an opaque
// `ParsedJson` declaration so a client that sends `acceptCompactIds: true` gets ids interned into
// an `ids` table. rt3c never opts in, and then the wire form is the inner schema's. It also derives
// `toCodecJson(schema)` while the module loads, which would fix Effect's codec memo before the
// rewrites below. So load that module with `withRecordIdTable` as the identity.
let idTablePatched = false;
registerHooks({
  load(url, context, nextLoad) {
    const out = nextLoad(url, context);
    if (!url.endsWith("/packages/contracts/src/orchestrationV2IdTable.ts")) return out;
    const src = String(out.source);
    const decl = "export const withRecordIdTable = <S extends Schema.Top>(";
    if (!src.includes(decl)) throw new Error("orchestrationV2IdTable.ts changed: update export.ts");
    idTablePatched = true;
    const patched = src.replace(decl, "export const withRecordIdTable = <S,>(s: S, _c: unknown) => s;\nconst _original = <S extends Schema.Top>(");
    return { ...out, source: patched };
  },
});

const Schema = await load("effect/Schema");
const SchemaAST = await load("effect/SchemaAST");
const SchemaRepresentation = await load("effect/SchemaRepresentation");
const SchemaGetter = await load("effect/SchemaGetter");
const RpcSchema = await load("effect/rpc/RpcSchema");
const { WsRpcGroup } = await import(pathToFileURL(join(contracts, "src", "rpc.ts")).href);
if (!idTablePatched) throw new Error("orchestrationV2IdTable.ts was not loaded through the hook");

type Json = Record<string, unknown>;

// `Schema.Void` encodes as `null` under `toCodecJson`; write void roots as `{"type":"null"}`.
// (`Schema.Struct({})`, which payload-less RPCs use, is `{"not":{"type":"null"}}`: any object.)
const isVoid = (s: any) => s.ast._tag === "Void";
const isNever = (s: any) => s.ast._tag === "Never";

// The JSON codec's AST: its encoded side is exactly what goes on the wire.
const wire = (s: any) => Schema.toCodecJson(s).ast;

interface Entry {
  tag: string;
  stream: boolean;
  roots: { payload: any; success: any; error: any };
}

const entries: Entry[] = [];
for (const [tag, rpc] of WsRpcGroup.requests as Map<string, any>) {
  const stream = RpcSchema.isStreamSchema(rpc.successSchema);
  const streamed = stream ? RpcSchema.getStreamSchemas(rpc.successSchema).value : undefined;
  const errors = [rpc.errorSchema, ...(stream ? [streamed.error] : [])].filter((e) => !isNever(e));
  const error =
    errors.length === 0 ? Schema.Never : errors.length === 1 ? errors[0] : Schema.Union(errors);
  entries.push({
    tag,
    stream,
    roots: { payload: rpc.payloadSchema, success: stream ? streamed.success : rpc.successSchema, error },
  });
}
entries.sort((a, b) => a.tag.localeCompare(b.tag));

// Skip modules that build Effect `HttpApi` endpoints (and `index.ts`, which re-exports them):
// endpoints derive JSON codecs while loading, which would fix Effect's codec memo before the
// rewrites below. Nothing in `WsRpcGroup` comes from them (rpc.ts does not import them).
const modules = readdirSync(join(contracts, "src"))
  .filter((f) => f.endsWith(".ts") && !f.endsWith(".test.ts") && f !== "index.ts")
  .filter((f) => !readFileSync(join(contracts, "src", f), "utf8").includes('"effect/http-api/'))
  .sort();
// Exports that are not names of their own AST:
// - brands (`ThreadId = makeEntityId("ThreadId")`): Effect erases brands, so every id shares
//   `TrimmedNonEmptyString`'s AST. They go to `brands`, for type aliases;
// - plain aliases (`export const IsoDateTime = Schema.String;`), which would rename the original.
const brandNames = new Set<string>();
const aliasNames = new Set<string>();
for (const file of modules) {
  const src = readFileSync(join(contracts, "src", file), "utf8");
  for (const m of src.matchAll(/export const (\w+)\s*=([^;]*?)(?:Schema\.brand|makeEntityId)\(/g)) {
    if (!m[2].includes("export const")) brandNames.add(m[1]);
  }
  for (const m of src.matchAll(/export const (\w+)\s*=\s*([\w.]+);/g)) aliasNames.add(m[1]);
}
// Lenient decoders. Upstream's `ForwardCompatibleOptional(X)`, `ForwardCompatibleNullable(X)` and
// `OmittedWhenNull(X)` decode from `Schema.Unknown` and drop a value that is not an X, so their
// wire schema is `{}`. The server only ever sends an X. Rewrite each to "X, or anything":
// `anyOf: [X, ..., {}]`, the same shape `ForwardCompatibleArray` items already have. The codegen
// reads a trailing `{}` member as "decode X; if that fails, treat as absent". This mutates the
// upstream ASTs in this process only, before anything derives a codec from them.
//
// `ModelSelection` decodes leniently from a struct of unknowns but always encodes as
// `{ instanceId, model, options? }`, which the decoder also accepts: export that.
const WIRE_IS_DECODED_SIDE = new Set(["ModelSelection"]);
const LenientAny = Schema.Unknown;
const passthrough = { decode: SchemaGetter.passthrough(), encode: SchemaGetter.passthrough() };
const visited = new Set<unknown>();
const swap = (ast: any) => {
  const decoded = decodedSides.get(SchemaAST.getContextOwner(ast));
  return decoded === undefined ? ast : SchemaAST.replaceContext(decoded, ast.context);
};
const relax = (ast: any): void => {
  if (ast === undefined || visited.has(ast)) return;
  visited.add(ast);
  // Replace every use of the source struct (or a contextual copy of it, as `withDecodingDefault`
  // and `optionalKey` make) with the decoded struct: in encoding links, unions and fields.
  for (const link of ast.encoding ?? []) link.to = swap(link.to);
  if (ast.types) ast.types = ast.types.map(swap);
  for (const ps of ast.propertySignatures ?? []) ps.type = swap(ps.type);
  const last = ast.encoding ? SchemaAST.getLastEncoding(ast) : undefined;
  if (last?._tag === "Unknown" && !["Undefined", "Unknown", "Any", "Declaration"].includes(ast._tag)) {
    const target = Schema.make(SchemaAST.replaceEncoding(ast, undefined));
    const optional = last.context?.isOptional === true;
    const from = Schema.Union([target, LenientAny]);
    const marked = (optional ? Schema.optionalKey(from) : from).pipe(
      Schema.decodeTo(optional ? Schema.optionalKey(target) : target, passthrough),
    );
    ast.encoding = marked.ast.encoding;
  }
  for (const ps of ast.propertySignatures ?? []) relax(ps.type);
  for (const is of ast.indexSignatures ?? []) (relax(is.parameter), relax(is.type));
  for (const e of [...(ast.elements ?? []), ...(ast.rest ?? []), ...(ast.types ?? [])]) relax(e);
  for (const p of ast.typeParameters ?? []) relax(p);
  if (ast._tag === "Suspend") relax(ast.thunk());
  // Codecs are derived from a contextual copy's owner (`optionalKey(X)`'s X): rewrite it too.
  relax(SchemaAST.getContextOwner(ast));
  for (const link of ast.encoding ?? []) relax(link.to);
};
// Source struct of unknowns -> the decoded struct, with no encoding of its own.
const decodedSides = new Map<unknown, unknown>();
const decodedNames = new Map<unknown, string>();
for (const file of modules) {
  const mod = await import(pathToFileURL(join(contracts, "src", file)).href);
  for (const [name, value] of Object.entries(mod)) {
    if (!Schema.isSchema(value) || !WIRE_IS_DECODED_SIDE.has(name)) continue;
    const ast = (value as any).ast;
    const decoded = SchemaAST.replaceEncoding(ast, undefined);
    // `withDecodingDefault` encodes to `toEncoded(ast)`, a copy of the source: swap that too.
    for (const source of [ast.encoding.at(-1).to, SchemaAST.toEncoded(ast)]) decodedSides.set(source, decoded);
    decodedNames.set(decoded, name);
  }
}
for (const file of modules) {
  const mod = await import(pathToFileURL(join(contracts, "src", file)).href);
  for (const value of Object.values(mod)) if (Schema.isSchema(value)) relax((value as any).ast);
}
for (const rpc of (WsRpcGroup.requests as Map<string, any>).values()) {
  relax(rpc.payloadSchema.ast);
  relax(rpc.successSchema.ast);
  relax(rpc.errorSchema.ast);
}

// Name every exported schema after its export, so the Rust type has the name a reader sees in
// packages/contracts. Map each AST that can stand for the export: the schema and its JSON codec.
const namesByAst = new Map<unknown, string[]>();
const exportByValue = new Map<unknown, string>();
const brands: Record<string, unknown> = {};
for (const file of modules) {
  const mod = await import(pathToFileURL(join(contracts, "src", file)).href);
  for (const [name, value] of Object.entries(mod).sort(([a], [b]) => a.localeCompare(b))) {
    if (!Schema.isSchema(value)) continue;
    if (brandNames.has(name)) {
      brands[name] = Schema.toJsonSchemaDocument(value).schema;
      continue;
    }
    if (aliasNames.has(name)) continue;
    if (!exportByValue.has(value)) exportByValue.set(value, name);
    const codec = wire(value);
    // The encoded side of a composite (a class's struct, a union of transformed members) is the
    // export's own. A primitive's may be shared (a trimmed string encodes as plain `string`).
    const encoded = SchemaAST.toEncoded(codec);
    const asts = [(value as any).ast, codec];
    if (["Objects", "Union", "Arrays"].includes(encoded._tag)) asts.push(encoded);
    for (const ast of new Set(asts)) namesByAst.set(ast, [...(namesByAst.get(ast) ?? []), name]);
  }
}
for (const [ast, name] of decodedNames) {
  const codec = wire(Schema.make(ast));
  for (const a of new Set([ast, codec, SchemaAST.toEncoded(codec)])) namesByAst.set(a, [name]);
}
const exportNames = new Map<unknown, string>();
const ambiguous: string[] = [];
for (const [ast, names] of namesByAst) {
  const unique = [...new Set(names)];
  // Shared by unrelated exports: a primitive (`Schema.String`) or a factory's cached result.
  if (unique.length > 1) {
    ambiguous.push(unique.join("="));
    continue;
  }
  exportNames.set(ast, unique[0]);
}

// Derive the roots after the exports: a schema first derived nested inside another can come out as
// a different AST from the standalone derivation, and would lose its name.
const slots = ["payload", "success", "error"] as const;
const asts = entries.flatMap((e) => slots.map((k) => wire(e.roots[k])));

// Unexported schemas with an identifier (tagged errors: `FooErrorEncoded`) keep it without the
// `Encoded` suffix. RPC payload classes (`effect/rpc/Rpc/<tag>`) stay inline: the codegen names
// them after the RPC. Anything else anonymous stays inline and is named from where it is used.
const requested = new Map<string, number>();
const referencePolicy = ({ ast, identifier }: { ast: unknown; identifier?: string }) => {
  let name = exportNames.get(ast);
  if (name === undefined && identifier && !identifier.startsWith("effect/rpc/")) {
    name = identifier.replace(/Encoded$/, "");
  }
  if (name !== undefined) requested.set(name, (requested.get(name) ?? 0) + 1);
  return name;
};
const reps = SchemaRepresentation.toRepresentations(asts, { referencePolicy });
const doc = SchemaRepresentation.toJsonSchemaMultiDocument(reps);

// A recursive schema reached in a context that re-derives it (inside `ForwardCompatibleArray`)
// comes out as a new AST, and Effect gives it a synthetic name (`Union_`). Find the export it
// came from by compiling each named recursive export alone and comparing the definition.
const synthetic = Object.keys(doc.definitions).filter((n) => /^[A-Z][A-Za-z]*_\d*$/.test(n));
const renames = new Map<string, string>();
if (synthetic.length > 0) {
  const lone = (n: string) => JSON.stringify(doc.definitions[n]).replaceAll(`"#/$defs/${n}"`, '"#"');
  const wanted = new Map(synthetic.map((n) => [lone(n), n]));
  // Synthetic names start with the AST's tag (`Union_` is a Union): only compile those exports.
  const tags = new Set(synthetic.map((n) => n.replace(/_\d*$/, "")));
  for (const [ast, name] of exportNames) {
    if (!tags.has((ast as any)._tag)) continue;
    const one = SchemaRepresentation.toJsonSchemaMultiDocument(
      SchemaRepresentation.toRepresentations([ast], { referencePolicy }),
    );
    const root = (one.schemas[0] as Json).$ref as string | undefined;
    const def = root?.startsWith("#/$defs/") ? root.slice(8) : undefined;
    if (def !== name && !/_\d*$/.test(def ?? "")) continue;
    const text = JSON.stringify(one.definitions[def!]).replaceAll(`"#/$defs/${def}"`, '"#"');
    const hit = wanted.get(text);
    if (hit && !renames.has(hit) && !(name in doc.definitions)) renames.set(hit, name);
  }
}
const renamed = (v: unknown): unknown => {
  if (Array.isArray(v)) return v.map(renamed);
  if (v === null || typeof v !== "object") return v;
  return Object.fromEntries(
    Object.entries(v).map(([k, x]) => {
      if (k === "$ref" && typeof x === "string") {
        const n = x.slice(8);
        return [k, renames.has(n) ? `#/$defs/${renames.get(n)}` : x];
      }
      return [k, renamed(x)];
    }),
  );
};
for (const [from, to] of renames) {
  doc.definitions[to] = doc.definitions[from];
  delete doc.definitions[from];
}
doc.definitions = renamed(doc.definitions);
doc.schemas = renamed(doc.schemas);

// The same export reached as two candidates (its codec and its encoded side) can be emitted
// twice, the second as `Foo_1`. Fold copies that are identical into the first.
const same = new Map<string, string>();
for (let changed = true; changed; ) {
  changed = false;
  for (const name of Object.keys(doc.definitions)) {
    const base = name.replace(/_\d+$/, "");
    if (base === name || !(base in doc.definitions)) continue;
    const text = (n: string) => JSON.stringify(doc.definitions[n]).replaceAll(`"#/$defs/${n}"`, '"#"');
    if (text(name) !== text(base)) continue;
    same.set(name, base);
    renames.set(name, base);
    delete doc.definitions[name];
    changed = true;
  }
  // Folding one copy can make the copies that refer to it identical too.
  doc.definitions = renamed(doc.definitions);
  doc.schemas = renamed(doc.schemas);
}

// A root that is an upstream export but came out inline (a top-level union is not a reference
// candidate) becomes a definition under the export's name.
entries.forEach((e, i) => {
  slots.forEach((k, j) => {
    const name = exportByValue.get(e.roots[k]);
    const schema = doc.schemas[i * 3 + j] as Json;
    if (name === undefined || "$ref" in schema || isVoid(e.roots[k])) return;
    if (name in doc.definitions && JSON.stringify(doc.definitions[name]) !== JSON.stringify(schema)) return;
    doc.definitions[name] = schema;
    doc.schemas[i * 3 + j] = { $ref: `#/$defs/${name}` };
  });
});
const unnamed = synthetic.filter((n) => !renames.has(n) && !same.has(n));
if (unnamed.length > 0) console.warn(`synthetic names left (no export matched): ${unnamed.join(", ")}`);

const rpcs = entries.map((e, i) => {
  const out: Json = { tag: e.tag, stream: e.stream };
  slots.forEach((k, j) => {
    out[k] = isVoid(e.roots[k]) ? { type: "null" } : doc.schemas[i * 3 + j];
  });
  return out;
});

const upstream = readFileSync(join(root, "UPSTREAM"), "utf8").trim();
const definitions = Object.fromEntries(
  Object.entries(doc.definitions ?? {}).sort(([a], [b]) => a.localeCompare(b)),
);
const out = { upstream, rpcs, definitions, brands };
writeFileSync(join(here, "contract.json"), JSON.stringify(out, null, 1) + "\n");
console.log(`contract.json: ${rpcs.length} rpcs, ${Object.keys(definitions).length} definitions, ${Object.keys(brands).length} brands`);
if (process.env.VERBOSE) console.log(`left unnamed (one AST, several exports): ${ambiguous.join(", ")}`);
// Two different schemas asked for one name: Effect suffixed the later one (`Foo_1`).
const clashes = [...requested].filter(([n]) => `${n}_1` in definitions).map(([n]) => n);
if (clashes.length > 0) console.warn(`renamed on clash (later ones get _1, _2...): ${clashes.join(", ")}`);
