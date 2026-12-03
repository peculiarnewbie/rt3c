//! JSON Schema (as `contract/export.ts` writes it) to [`Decl`]s and [`Ty`]s.
//!
//! Named definitions keep their names. Inline objects, enums and unions get a name from where
//! they are used: `<Owner><Field>`, `<Owner><Field>Item` for array items, `<Union><Tag>` for a
//! tagged union's variant, `<Rpc>Payload` / `Success` / `Error` for an RPC's own schemas.

use std::collections::BTreeMap;

use serde_json::{Map, Value};

use crate::ir::{Body, Decl, Field, Literal, Ty, Variant};
use crate::names::{Unique, pascal, snake};

/// Discriminators tried first, in this order, before any other literal property.
const PREFERRED_TAGS: &[&str] = &["_tag", "type", "kind"];

pub struct Lower<'a> {
    defs: &'a Map<String, Value>,
    /// JSON definition name -> Rust type name.
    pub def_names: BTreeMap<String, String>,
    names: Unique,
    pub decls: Vec<Decl>,
    pub lits: BTreeMap<Literal, String>,
    lit_names: Unique,
    /// Where an open schema became `serde_json::Value` (or a map of them).
    pub fallbacks: Vec<String>,
}

impl<'a> Lower<'a> {
    pub fn new(defs: &'a Map<String, Value>, reserved: &[&str]) -> Self {
        let mut names = Unique::default();
        for r in reserved {
            names.reserve(r);
        }
        let mut def_names = BTreeMap::new();
        for json in defs.keys() {
            def_names.insert(json.clone(), names.fresh(&pascal(json)));
        }
        Lower {
            defs,
            def_names,
            names,
            decls: Vec::new(),
            lits: BTreeMap::new(),
            lit_names: Unique::default(),
            fallbacks: Vec::new(),
        }
    }

    /// Reserves a top-level name (a brand alias) so inline types don't take it.
    pub fn reserve(&mut self, name: &str) -> bool {
        self.names.reserve(name)
    }

    pub fn definitions(&mut self) {
        let defs = self.defs;
        for (json, schema) in defs {
            let name = self.def_names[json].clone();
            let body = self.body(&name, schema, json);
            self.decls.push(Decl {
                name,
                doc: describe(schema),
                origin: String::new(),
                body,
            });
        }
    }

    /// The type of an RPC's payload, success or error: a definition, or an inline type named
    /// after the RPC: `ServerGetConfigError`, or `DeviceSimlockIdentityRpcError` when a
    /// definition already has the first name.
    pub fn root(&mut self, schema: &'a Value, rpc: &str, slot: &str) -> Ty {
        let plain = format!("{rpc}{slot}");
        let hint = if self.names.contains(&plain) { format!("{rpc}Rpc{slot}") } else { plain };
        let hint = hint.as_str();
        let ty = self.ty(schema, hint, hint);
        match ty {
            // A plain value root still gets a name, so every RPC's types are guessable.
            Ty::Named(_) | Ty::Unit | Ty::Empty | Ty::Never => ty,
            other => {
                let name = self.names.fresh(hint);
                self.decls.push(Decl {
                    name: name.clone(),
                    doc: describe(schema),
                    origin: format!("`{hint}`"),
                    body: Body::Alias(other.strict()),
                });
                Ty::Named(name)
            }
        }
    }

    fn resolve(&self, schema: &'a Value) -> &'a Value {
        let mut s = schema;
        for _ in 0..32 {
            match s.get("$ref").and_then(Value::as_str) {
                Some(r) => s = &self.defs[def_of(r)],
                None => return s,
            }
        }
        s
    }

    fn fallback(&mut self, path: &str, what: &str) {
        self.fallbacks.push(format!("{path} ({what})"));
    }

    fn lit(&mut self, lit: Literal) -> Ty {
        if let Some(name) = self.lits.get(&lit) {
            return Ty::Lit(name.clone());
        }
        let base = match &lit {
            Literal::Str(s) => pascal(s),
            Literal::Bool(b) => if *b { "True" } else { "False" }.to_string(),
            Literal::Num(n) => format!("N{}", n.replace('-', "Minus").replace('.', "Dot")),
        };
        let name = self.lit_names.fresh(&base);
        self.lits.insert(lit, name.clone());
        Ty::Lit(name)
    }

    /// The body of a named type.
    fn body(&mut self, name: &str, s: &'a Value, path: &str) -> Body {
        if s.get("properties").is_some() {
            return Body::Struct(self.fields(name, s, path));
        }
        if let Some(values) = string_enum(s).filter(|v| v.len() > 1) {
            return enum_body(values);
        }
        if let Some(members) = s.get("anyOf").and_then(Value::as_array) {
            let (rest, nullable, lenient) = split(members);
            if !nullable && !lenient && rest.len() > 1 {
                return self.union_body(name, &rest, path);
            }
        }
        Body::Alias(self.ty(s, &format!("{name}Value"), path).strict())
    }

    fn fields(&mut self, owner: &str, s: &'a Value, path: &str) -> Vec<Field> {
        let required: Vec<&str> = s
            .get("required")
            .and_then(Value::as_array)
            .map(|r| r.iter().filter_map(Value::as_str).collect())
            .unwrap_or_default();
        let mut rust_names = Unique::default();
        let mut out = Vec::new();
        for (key, schema) in s["properties"].as_object().into_iter().flatten() {
            let ty = self.ty(schema, &format!("{owner}{}", pascal(key)), &format!("{path}.{key}"));
            out.push(Field {
                json: key.clone(),
                rust: rust_names.fresh(&snake(key)),
                ty,
                optional: !required.contains(&key.as_str()),
                doc: describe(schema),
            });
        }
        out
    }

    /// The type of a schema in a field, item or variant position. Inline objects, enums and
    /// unions become new declarations named `hint`.
    fn ty(&mut self, s: &'a Value, hint: &str, path: &str) -> Ty {
        let Some(obj) = s.as_object() else {
            // `true` / `false` schemas do not occur; treat as open.
            self.fallback(path, "boolean schema");
            return Ty::Value;
        };
        if obj.is_empty() {
            self.fallback(path, "any JSON value");
            return Ty::Value;
        }
        if let Some(r) = obj.get("$ref").and_then(Value::as_str) {
            return Ty::Named(self.def_names[def_of(r)].clone());
        }
        if let Some(not) = obj.get("not") {
            return if not.as_object().is_some_and(Map::is_empty) { Ty::Never } else { Ty::Empty };
        }
        if let Some(members) = obj.get("anyOf").and_then(Value::as_array) {
            return self.union_ty(members, hint, path);
        }
        match obj.get("type").and_then(Value::as_str) {
            Some("null") => Ty::Unit,
            Some("string") => match string_enum(s) {
                Some(v) if v.len() == 1 => self.lit(Literal::Str(v[0].clone())),
                Some(v) => self.inline(hint, path, enum_body(v)),
                None => Ty::Str,
            },
            Some("boolean") => match enum_values(obj).as_deref() {
                Some([Value::Bool(b)]) => self.lit(Literal::Bool(*b)),
                _ => Ty::Bool,
            },
            Some(t @ ("integer" | "number")) => match enum_values(obj).as_deref() {
                Some([n @ Value::Number(_)]) => self.lit(Literal::Num(n.to_string())),
                _ if t == "integer" => Ty::Int,
                _ => Ty::Num,
            },
            Some("array") => {
                let items = obj.get("items").or_else(|| obj.get("prefixItems").and_then(|p| p.get(0)));
                match items {
                    Some(items) => {
                        let item = self.ty(items, &format!("{hint}Item"), &format!("{path}[]"));
                        Ty::Vec(Box::new(item))
                    }
                    None => {
                        self.fallback(path, "array of any JSON value");
                        Ty::Vec(Box::new(Ty::Value))
                    }
                }
            }
            Some("object") => {
                if obj.contains_key("properties") {
                    let name = self.names.fresh(hint);
                    let body = Body::Struct(self.fields(&name, s, path));
                    return self.push(name, s, path, body);
                }
                match obj.get("additionalProperties") {
                    Some(v @ Value::Object(m)) if !m.is_empty() => {
                        let value = self.ty(v, &format!("{hint}Value"), &format!("{path}{{}}"));
                        Ty::Map(Box::new(value))
                    }
                    Some(Value::Object(_)) => {
                        self.fallback(path, "map of any JSON value");
                        Ty::Map(Box::new(Ty::Value))
                    }
                    _ => {
                        self.fallback(path, "object with any properties");
                        Ty::Object
                    }
                }
            }
            _ => {
                self.fallback(path, "schema without a type");
                Ty::Value
            }
        }
    }

    fn inline(&mut self, hint: &str, path: &str, body: Body) -> Ty {
        let name = self.names.fresh(hint);
        self.decls.push(Decl { name: name.clone(), doc: None, origin: format!("`{path}`"), body });
        Ty::Named(name)
    }

    fn push(&mut self, name: String, s: &Value, path: &str, body: Body) -> Ty {
        self.decls.push(Decl { name: name.clone(), doc: describe(s), origin: format!("`{path}`"), body });
        Ty::Named(name)
    }

    fn union_ty(&mut self, members: &'a [Value], hint: &str, path: &str) -> Ty {
        let (rest, nullable, lenient) = split(members);
        let inner = match rest.len() {
            0 if lenient => {
                self.fallback(path, "any JSON value");
                Ty::Value
            }
            0 => Ty::Unit,
            1 => self.ty(rest[0], hint, path),
            _ => {
                let name = self.names.fresh(hint);
                let body = self.union_body(&name, &rest, path);
                self.decls.push(Decl { name: name.clone(), doc: None, origin: format!("`{path}`"), body });
                Ty::Named(name)
            }
        };
        let ty = if nullable { inner.option() } else { inner };
        if lenient && !rest.is_empty() { Ty::Lenient(Box::new(ty)) } else { ty }
    }

    fn union_body(&mut self, name: &str, members: &[&'a Value], path: &str) -> Body {
        if let Some(all) = members.iter().map(|m| string_enum(self.resolve(m))).collect::<Option<Vec<_>>>() {
            let mut values: Vec<String> = Vec::new();
            for v in all.into_iter().flatten() {
                if !values.contains(&v) {
                    values.push(v);
                }
            }
            return enum_body(values);
        }
        if let Some(body) = self.tagged(name, members, path) {
            return body;
        }
        let mut variant_names = Unique::default();
        let mut variants = Vec::new();
        for (i, m) in members.iter().enumerate() {
            let ty = self.ty(m, &format!("{name}Variant{i}"), &format!("{path}|{i}"));
            let label = match &ty {
                Ty::Named(n) => n.strip_prefix(name).filter(|r| !r.is_empty()).unwrap_or(n).to_string(),
                Ty::Lit(n) => n.clone(),
                Ty::Str => "String".into(),
                Ty::Bool => "Bool".into(),
                Ty::Int => "Int".into(),
                Ty::Num => "Number".into(),
                Ty::Vec(_) => "List".into(),
                Ty::Map(_) | Ty::Object => "Map".into(),
                _ => "Other".into(),
            };
            variants.push(Variant { rust: variant_names.fresh(&label), tags: vec![], ty: ty.strict() });
        }
        Body::Untagged(variants)
    }

    /// Objects that all carry one required property holding a literal. Prefers a property whose
    /// values are all distinct; upstream also has two members share one (`kind: "event"` for a
    /// known and a not-yet-known event), and those are tried in order. A member that is itself
    /// such a union takes all its values. At most one member may lack a literal there: it is
    /// the fallback for any other value.
    fn tagged(&mut self, name: &str, members: &[&'a Value], path: &str) -> Option<Body> {
        self.tagged_by(name, members, path, true).or_else(|| self.tagged_by(name, members, path, false))
    }

    /// The values `member` can hold at `key`: `Some(values)`, or `Some(vec![])` for a member
    /// with no literal there (a fallback). `None` if `member` is not an object or such a union.
    fn member_tags(&self, member: &'a Value, key: &str, depth: usize) -> Option<Vec<String>> {
        let m = self.resolve(member);
        if let Some(props) = m.get("properties").and_then(Value::as_object) {
            let required = m.get("required").and_then(Value::as_array).is_some_and(|r| r.iter().any(|k| k == key));
            return Some(props.get(key).filter(|_| required).and_then(|p| string_enum(self.resolve(p))).unwrap_or_default());
        }
        let nested = m.get("anyOf")?.as_array()?;
        if depth > 4 {
            return None;
        }
        let mut all = Vec::new();
        for n in nested {
            let values = self.member_tags(n, key, depth + 1)?;
            if values.is_empty() {
                return None;
            }
            all.extend(values);
        }
        Some(all)
    }

    fn tagged_by(&mut self, name: &str, members: &[&'a Value], path: &str, distinct_only: bool) -> Option<Body> {
        let first_props = members.iter().find_map(|m| self.resolve(m).get("properties")?.as_object())?;
        let mut candidates: Vec<&str> = PREFERRED_TAGS.to_vec();
        candidates.extend(first_props.keys().map(String::as_str));
        for key in candidates {
            // `None`: a member is not an object, or a nested union lacks this key; try the next.
            let Some(tags) = members.iter().map(|m| self.member_tags(m, key, 0)).collect::<Option<Vec<_>>>() else {
                continue;
            };
            let known: Vec<&String> = tags.iter().flatten().collect();
            let fallbacks = tags.iter().filter(|t| t.is_empty()).count();
            let distinct = known.iter().enumerate().all(|(i, t)| !known[..i].contains(t));
            let shared_by_all = tags.iter().all(|t| *t == tags[0]);
            if (distinct_only && !distinct) || shared_by_all || fallbacks > 1 || known.is_empty() {
                continue;
            }
            let mut variant_names = Unique::default();
            variant_names.reserve("Unknown");
            let mut variants = Vec::new();
            let mut fallback = None;
            for (i, values) in tags.into_iter().enumerate() {
                let fallback_member = values.is_empty();
                let label = if fallback_member { "Other".to_string() } else { pascal(&values[0]) };
                let only_tag = self.resolve(members[i])
                    .get("properties")
                    .and_then(Value::as_object)
                    .is_some_and(|p| p.keys().all(|k| k == key));
                let ty = match members[i].get("$ref").and_then(Value::as_str) {
                    // Upstream's `ForwardCompatibleUnion` member is just `{ <tag>: string }`: keep
                    // the whole value.
                    _ if fallback_member && only_tag => Ty::Value,
                    Some(r) => Ty::Named(self.def_names[def_of(r)].clone()),
                    None => {
                        let at = values.first().map_or("*".to_string(), |v| v.clone());
                        self.ty(members[i], &format!("{name}{label}"), &format!("{path}<{at}>"))
                    }
                };
                if fallback_member {
                    let rust = if ty == Ty::Value { "Unknown".to_string() } else { variant_names.fresh(&label) };
                    fallback = Some(Variant { rust, tags: values, ty });
                } else {
                    variants.push(Variant { rust: variant_names.fresh(&label), tags: values, ty });
                }
            }
            return Some(Body::Tagged { tag: key.to_string(), variants, fallback });
        }
        None
    }
}

/// `#/$defs/Foo` -> `Foo`.
fn def_of(r: &str) -> &str {
    r.strip_prefix("#/$defs/").unwrap_or(r)
}

fn describe(s: &Value) -> Option<String> {
    s.get("description").and_then(Value::as_str).map(str::to_string)
}

fn enum_values(obj: &Map<String, Value>) -> Option<Vec<Value>> {
    obj.get("enum").and_then(Value::as_array).cloned()
}

/// The values of a string literal schema (`{"type":"string","enum":[...]}`).
fn string_enum(s: &Value) -> Option<Vec<String>> {
    if s.get("type").and_then(Value::as_str) != Some("string") {
        return None;
    }
    s.get("enum")?.as_array()?.iter().map(|v| v.as_str().map(str::to_string)).collect()
}

fn enum_body(values: Vec<String>) -> Body {
    let mut names = Unique::default();
    Body::Enum(values.into_iter().map(|v| { let n = names.fresh(&pascal(&v)); (v, n) }).collect())
}

/// Splits a union's members into the real ones, "may be null" and "anything else is dropped"
/// (`{}`, see contract/export.ts). Repeated members are kept once.
fn split(members: &[Value]) -> (Vec<&Value>, bool, bool) {
    let null = serde_json::json!({ "type": "null" });
    let mut rest: Vec<&Value> = Vec::new();
    let (mut nullable, mut lenient) = (false, false);
    for m in members {
        if *m == null {
            nullable = true;
        } else if m.as_object().is_some_and(Map::is_empty) {
            lenient = true;
        } else if !rest.contains(&m) {
            rest.push(m);
        }
    }
    (rest, nullable, lenient)
}
