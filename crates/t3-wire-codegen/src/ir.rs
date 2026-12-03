//! What the codegen knows about a type before it is printed.

/// A type in a field, variant, item or alias position.
#[derive(Clone, Debug, PartialEq)]
pub enum Ty {
    Bool,
    Int,
    Num,
    Str,
    /// `{"type":"null"}`: `()`.
    Unit,
    /// `{"not":{"type":"null"}}` (`Schema.Struct({})`): `support::Empty`.
    Empty,
    /// `{"not":{}}` (`Schema.Never`): `support::Never`.
    Never,
    /// An open schema: `serde_json::Value`.
    Value,
    /// An object with no declared properties: `serde_json::Map<String, Value>`.
    Object,
    /// A literal with one value: a zero-sized type in `lit`.
    Lit(String),
    /// A generated type: a definition, or an inline struct, enum or union.
    Named(String),
    Option(Box<Ty>),
    Vec(Box<Ty>),
    Map(Box<Ty>),
    /// Upstream decodes it leniently (`ForwardCompatibleOptional`, `ForwardCompatibleArray`
    /// items): if the value is not the inner type, treat it as absent.
    Lenient(Box<Ty>),
}

impl Ty {
    pub fn option(self) -> Ty {
        match self {
            Ty::Option(_) | Ty::Unit | Ty::Value => self,
            Ty::Lenient(inner) => Ty::Lenient(Box::new(inner.option())),
            other => Ty::Option(Box::new(other)),
        }
    }

    /// Drops leniency where it can't be expressed (inside a map, an alias).
    pub fn strict(self) -> Ty {
        match self {
            Ty::Lenient(inner) => inner.strict(),
            Ty::Option(inner) => Ty::Option(Box::new(inner.strict())),
            Ty::Vec(inner) => Ty::Vec(Box::new(inner.strict())),
            Ty::Map(inner) => Ty::Map(Box::new(inner.strict())),
            other => other,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Field {
    /// The JSON key.
    pub json: String,
    /// The Rust field name (`r#type`, `snapshot_sequence`).
    pub rust: String,
    pub ty: Ty,
    /// The key may be absent (not in `required`).
    pub optional: bool,
    pub doc: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Variant {
    pub rust: String,
    /// The discriminator values that select this variant (tagged unions only).
    pub tags: Vec<String>,
    pub ty: Ty,
}

#[derive(Clone, Debug)]
pub enum Body {
    Struct(Vec<Field>),
    /// A union of string literals.
    Enum(Vec<(String, String)>),
    /// Objects told apart by one property holding a literal. `fallback` takes any other value
    /// (or none): upstream's `ForwardCompatibleUnion` member (`Unknown(serde_json::Value)`), or
    /// a member without a literal there.
    Tagged { tag: String, variants: Vec<Variant>, fallback: Option<Variant> },
    /// Anything else: serde tries each variant in order.
    Untagged(Vec<Variant>),
    Alias(Ty),
}

#[derive(Clone, Debug)]
pub struct Decl {
    pub name: String,
    pub doc: Option<String>,
    /// For an inline type, where it is used (`` `ServerConfig.providers[]` ``); empty for a definition.
    pub origin: String,
    pub body: Body,
}

/// One kind of literal: its Rust type name in `lit` and its JSON value.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Literal {
    Str(String),
    Bool(bool),
    Num(String),
}
