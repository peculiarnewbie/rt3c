//! [`Decl`]s to Rust source. rustfmt tidies the result afterwards.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

use crate::ir::{Body, Decl, Field, Literal, Ty, Variant};
use crate::names::serde_name;

pub struct Emit {
    /// `(owner, target)`: `owner` holds `target` by value and they are mutually recursive.
    boxed: BTreeSet<(String, String)>,
    /// Lenient positions printed strict (leniency only works on a field), for the README.
    pub strict: Vec<String>,
}

impl Emit {
    pub fn new(decls: &[Decl]) -> Self {
        Emit { boxed: recursive_edges(decls), strict: Vec::new() }
    }

    pub fn decl(&mut self, d: &Decl) -> String {
        let mut out = String::new();
        doc(&mut out, d.doc.as_deref());
        // Inline types say where they come from; definitions are named as upstream names them.
        if !d.origin.is_empty() {
            if d.doc.is_some() {
                out.push_str("///\n");
            }
            let _ = writeln!(out, "/// Inline schema at {}.", d.origin);
        }
        match &d.body {
            Body::Struct(fields) => self.strukt(&mut out, &d.name, fields),
            Body::Enum(values) => enumeration(&mut out, &d.name, values),
            Body::Tagged { tag, variants, fallback } => {
                self.tagged(&mut out, &d.name, tag, variants, fallback.as_ref())
            }
            Body::Untagged(variants) => self.untagged(&mut out, &d.name, variants),
            Body::Alias(ty) => {
                let t = self.ty(ty, &d.name, true, &d.name);
                let _ = writeln!(out, "pub type {} = {t};", d.name);
            }
        }
        out
    }

    /// `by_value`: the position stores the value inline (a field, a variant, an `Option`), so a
    /// recursive reference needs a `Box`. A `Vec` or map already allocates.
    fn ty(&mut self, ty: &Ty, owner: &str, by_value: bool, path: &str) -> String {
        match ty {
            Ty::Bool => "bool".into(),
            Ty::Int => "i64".into(),
            Ty::Num => "f64".into(),
            Ty::Str => "String".into(),
            Ty::Unit => "()".into(),
            Ty::Empty => "support::Empty".into(),
            Ty::Never => "support::Never".into(),
            Ty::Value => "serde_json::Value".into(),
            Ty::Object => "serde_json::Map<String, serde_json::Value>".into(),
            Ty::Lit(n) => format!("lit::{n}"),
            Ty::Named(n) if by_value && self.boxed.contains(&(owner.to_string(), n.clone())) => {
                format!("Box<{n}>")
            }
            Ty::Named(n) => n.clone(),
            Ty::Option(t) => format!("Option<{}>", self.ty(t, owner, by_value, path)),
            Ty::Vec(t) => format!("Vec<{}>", self.ty(t, owner, false, &format!("{path}[]"))),
            Ty::Map(t) => format!("BTreeMap<String, {}>", self.ty(t, owner, false, &format!("{path}{{}}"))),
            Ty::Lenient(t) => {
                self.strict.push(path.to_string());
                self.ty(t, owner, by_value, path)
            }
        }
    }

    fn strukt(&mut self, out: &mut String, name: &str, fields: &[Field]) {
        out.push_str("#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]\n");
        if fields.iter().any(|f| serde_name(&f.rust) != f.json && camel(&f.rust) == f.json) {
            out.push_str("#[serde(rename_all = \"camelCase\")]\n");
        }
        let _ = writeln!(out, "pub struct {name} {{");
        for f in fields {
            self.field(out, name, f);
        }
        out.push_str("}\n");
    }

    fn field(&mut self, out: &mut String, owner: &str, f: &Field) {
        let path = format!("{owner}.{}", f.json);
        // Upstream's forward-compatible decoders: a value that does not decode is dropped.
        let (ty, with) = match &f.ty {
            Ty::Lenient(inner) => (strip_option(inner).clone().option(), Some("support::lenient")),
            Ty::Vec(item) if matches!(**item, Ty::Lenient(_)) => {
                (Ty::Vec(Box::new(item.clone().strict())), Some("support::lenient_vec"))
            }
            Ty::Option(v) if matches!(&**v, Ty::Vec(item) if matches!(**item, Ty::Lenient(_))) => {
                (v.clone().strict().option(), Some("support::lenient_option_vec"))
            }
            other => (other.clone(), None),
        };
        let (ty, with) = match (f.optional, ty) {
            // `optionalKey(NullOr(T))`: absent is `None`, `null` is `Some(None)`. Commands use
            // `null` to clear a value and absence to leave it alone.
            (true, Ty::Option(t)) if with.is_none() => (Ty::Option(Box::new(Ty::Option(t))), Some("support::present")),
            (true, Ty::Option(t)) => (Ty::Option(t), with),
            // Likewise an optional open value keeps a `null` it was sent.
            (true, Ty::Value) if with.is_none() => (Ty::Option(Box::new(Ty::Value)), Some("support::present")),
            (true, t) if with == Some("support::lenient_vec") => (t.option(), Some("support::lenient_option_vec")),
            (true, t) => (Ty::Option(Box::new(t)), with),
            (false, t) => (t, with),
        };
        let mut attrs: Vec<String> = Vec::new();
        if camel(&f.rust) != f.json {
            attrs.push(format!("rename = {:?}", f.json));
        }
        if f.optional || with.is_some() {
            attrs.push("default".into());
        }
        if f.optional {
            attrs.push("skip_serializing_if = \"Option::is_none\"".into());
        }
        if let Some(with) = with {
            attrs.push(format!("deserialize_with = {with:?}"));
        }
        doc(out, f.doc.as_deref());
        if !attrs.is_empty() {
            let _ = writeln!(out, "#[serde({})]", attrs.join(", "));
        }
        let t = self.ty(&ty, owner, true, &path);
        let _ = writeln!(out, "pub {}: {t},", f.rust);
    }

    fn variant_ty(&mut self, owner: &str, v: &Variant) -> String {
        self.ty(&v.ty, owner, true, &format!("{owner}::{}", v.rust))
    }

    fn tagged(&mut self, out: &mut String, name: &str, tag: &str, variants: &[Variant], fallback: Option<&Variant>) {
        out.push_str("#[derive(Clone, Debug, PartialEq, Serialize)]\n#[serde(untagged)]\n");
        let _ = writeln!(out, "pub enum {name} {{");
        // One arm per tag value; a value several variants share tries them in order.
        let mut makes: Vec<(String, String)> = Vec::new();
        for v in variants {
            let t = self.variant_ty(name, v);
            let _ = writeln!(out, "{}({t}),", v.rust);
            let make = if t.starts_with("Box<") {
                format!("|v| Self::{}(Box::new(v))", v.rust)
            } else {
                format!("Self::{}", v.rust)
            };
            makes.extend(v.tags.iter().map(|tag| (tag.clone(), make.clone())));
        }
        let mut arms = String::new();
        let mut done: Vec<&str> = Vec::new();
        for (tag, _) in &makes {
            if done.contains(&tag.as_str()) {
                continue;
            }
            done.push(tag);
            let tries: Vec<&String> = makes.iter().filter(|(t, _)| t == tag).map(|(_, m)| m).collect();
            let (last, first) = tries.split_last().expect("one variant per tag");
            let mut expr = String::new();
            for m in first {
                let _ = write!(expr, "support::variant(v.clone(), {m}).or_else(|_: D::Error| ");
            }
            let _ = write!(expr, "support::variant(v, {last}){}", ")".repeat(first.len()));
            let _ = writeln!(arms, "Some({tag:?}) => {expr},");
        }
        if let Some(f) = fallback {
            if f.ty == Ty::Value {
                let _ = writeln!(out, "/// A `{tag}` this client does not know yet (upstream `ForwardCompatibleUnion`).");
            } else {
                let _ = writeln!(out, "/// Any other `{tag}`, or none.");
            }
            let t = self.variant_ty(name, f);
            let _ = writeln!(out, "{}({t}),", f.rust);
            let _ = writeln!(arms, "_ => support::variant(v, Self::{}),", f.rust);
        } else {
            let _ = writeln!(arms, "_ => Err(support::unknown_tag({name:?}, {tag:?}, &v)),");
        }
        out.push_str("}\n\n");
        let _ = write!(
            out,
            "impl<'de> Deserialize<'de> for {name} {{\n\
             fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {{\n\
             let v = serde_json::Value::deserialize(d)?;\n\
             match support::tag(&v, {tag:?}) {{\n{arms}}}\n}}\n}}\n"
        );
    }

    fn untagged(&mut self, out: &mut String, name: &str, variants: &[Variant]) {
        out.push_str("#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]\n#[serde(untagged)]\n");
        let _ = writeln!(out, "pub enum {name} {{");
        for v in variants {
            let t = self.variant_ty(name, v);
            let _ = writeln!(out, "{}({t}),", v.rust);
        }
        out.push_str("}\n");
    }
}

/// serde's `rename_all = "camelCase"` for a field: `snapshot_sequence` -> `snapshotSequence`.
/// A struct that has no field it changes gets no `rename_all`, and there it is the identity.
fn camel(rust: &str) -> String {
    let mut out = String::new();
    let mut upper = false;
    for c in serde_name(rust).chars() {
        if c == '_' {
            upper = true;
        } else if upper && !out.is_empty() {
            out.push(c.to_ascii_uppercase());
            upper = false;
        } else {
            out.push(c);
            upper = false;
        }
    }
    out
}

fn strip_option(ty: &Ty) -> &Ty {
    match ty {
        Ty::Option(inner) => inner,
        other => other,
    }
}

fn doc(out: &mut String, text: Option<&str>) {
    for line in text.into_iter().flat_map(str::lines) {
        let _ = writeln!(out, "/// {}", line.trim_end());
    }
}

fn enumeration(out: &mut String, name: &str, values: &[(String, String)]) {
    out.push_str("#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]\n");
    let _ = writeln!(out, "pub enum {name} {{");
    for (json, rust) in values {
        let _ = writeln!(out, "#[serde(rename = {json:?})]\n{rust},");
    }
    out.push_str("}\n\n");
    let _ = writeln!(out, "impl {name} {{");
    out.push_str("/// The value on the wire.\npub const fn as_str(self) -> &'static str {\nmatch self {\n");
    for (json, rust) in values {
        let _ = writeln!(out, "Self::{rust} => {json:?},");
    }
    out.push_str("}\n}\n}\n");
}

pub fn literal(name: &str, lit: &Literal) -> String {
    match lit {
        Literal::Str(s) => format!("str_literal!({name}, {s:?});\n"),
        Literal::Bool(b) => format!("bool_literal!({name}, {b});\n"),
        Literal::Num(n) => format!("num_literal!({name}, {n});\n"),
    }
}

/// Positions where a type holds another by value: struct fields, variants, aliases, through
/// `Option` and leniency but not through `Vec` or maps.
fn by_value_refs(ty: &Ty, out: &mut Vec<String>) {
    match ty {
        Ty::Named(n) => out.push(n.clone()),
        Ty::Option(t) | Ty::Lenient(t) => by_value_refs(t, out),
        _ => {}
    }
}

/// Edges inside a strongly connected component of the by-value graph (Tarjan).
fn recursive_edges(decls: &[Decl]) -> BTreeSet<(String, String)> {
    let mut graph: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    for d in decls {
        let mut refs = Vec::new();
        match &d.body {
            Body::Struct(fields) => fields.iter().for_each(|f| by_value_refs(&f.ty, &mut refs)),
            Body::Tagged { variants, fallback, .. } => {
                variants.iter().chain(fallback).for_each(|v| by_value_refs(&v.ty, &mut refs))
            }
            Body::Untagged(variants) => variants.iter().for_each(|v| by_value_refs(&v.ty, &mut refs)),
            Body::Alias(ty) => by_value_refs(ty, &mut refs),
            Body::Enum(_) => {}
        }
        graph.insert(&d.name, refs);
    }
    let comp = components(&graph);
    let mut out = BTreeSet::new();
    for (from, tos) in &graph {
        for to in tos {
            if comp.contains_key(*from) && comp.get(*from) == comp.get(to.as_str()) {
                out.insert((from.to_string(), to.clone()));
            }
        }
    }
    out
}

fn components<'a>(graph: &'a BTreeMap<&'a str, Vec<String>>) -> BTreeMap<&'a str, usize> {
    struct Tarjan<'a> {
        graph: &'a BTreeMap<&'a str, Vec<String>>,
        index: BTreeMap<&'a str, usize>,
        low: BTreeMap<&'a str, usize>,
        stack: Vec<&'a str>,
        on_stack: BTreeSet<&'a str>,
        comp: BTreeMap<&'a str, usize>,
        next: usize,
        comps: usize,
    }
    impl<'a> Tarjan<'a> {
        fn visit(&mut self, v: &'a str) {
            self.index.insert(v, self.next);
            self.low.insert(v, self.next);
            self.next += 1;
            self.stack.push(v);
            self.on_stack.insert(v);
            for w in self.graph.get(v).into_iter().flatten() {
                let Some((&w, _)) = self.graph.get_key_value(w.as_str()) else { continue };
                if !self.index.contains_key(w) {
                    self.visit(w);
                    let lw = self.low[w];
                    let lv = self.low.get_mut(v).expect("visited");
                    *lv = (*lv).min(lw);
                } else if self.on_stack.contains(w) {
                    let iw = self.index[w];
                    let lv = self.low.get_mut(v).expect("visited");
                    *lv = (*lv).min(iw);
                }
            }
            if self.low[v] == self.index[v] {
                // A component of one node only counts if it refers to itself.
                let single = self.stack.last() == Some(&v);
                let self_loop = self.graph[v].iter().any(|w| w == v);
                while let Some(w) = self.stack.pop() {
                    self.on_stack.remove(w);
                    if !single || self_loop {
                        self.comp.insert(w, self.comps);
                    }
                    if w == v {
                        break;
                    }
                }
                self.comps += 1;
            }
        }
    }
    let mut t = Tarjan {
        graph,
        index: BTreeMap::new(),
        low: BTreeMap::new(),
        stack: Vec::new(),
        on_stack: BTreeSet::new(),
        comp: BTreeMap::new(),
        next: 0,
        comps: 0,
    };
    for &v in graph.keys() {
        if !t.index.contains_key(v) {
            t.visit(v);
        }
    }
    t.comp
}
