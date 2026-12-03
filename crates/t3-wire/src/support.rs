//! What the generated types need at runtime: lenient decoders, union dispatch, literal types.

use serde::de::{self, DeserializeOwned};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::Value;

/// `Schema.Struct({})`, the payload of an RPC that takes no arguments. Sent as `{}`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Empty;

impl Serialize for Empty {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        s.serialize_map(Some(0))?.end()
    }
}

impl<'de> Deserialize<'de> for Empty {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        de::IgnoredAny::deserialize(d).map(|_| Empty)
    }
}

/// `Schema.Never`: has no values. An RPC whose `Error` is `Never` has no typed failures.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Never {}

impl Serialize for Never {
    fn serialize<S: Serializer>(&self, _: S) -> Result<S::Ok, S::Error> {
        match *self {}
    }
}

impl<'de> Deserialize<'de> for Never {
    fn deserialize<D: Deserializer<'de>>(_: D) -> Result<Self, D::Error> {
        Err(de::Error::custom("this schema is Never: no value decodes"))
    }
}

/// Upstream's `ForwardCompatibleOptional` / `ForwardCompatibleNullable` / `OmittedWhenNull`:
/// a value that does not decode becomes `None` instead of failing the whole message.
pub fn lenient<'de, D: Deserializer<'de>, T: DeserializeOwned>(d: D) -> Result<Option<T>, D::Error> {
    let v = Option::<Value>::deserialize(d)?;
    Ok(v.and_then(|v| serde_json::from_value(v).ok()))
}

/// Upstream's `ForwardCompatibleArray`: items that do not decode are dropped.
pub fn lenient_vec<'de, D: Deserializer<'de>, T: DeserializeOwned>(d: D) -> Result<Vec<T>, D::Error> {
    let items = Vec::<Value>::deserialize(d)?;
    Ok(items.into_iter().filter_map(|v| serde_json::from_value(v).ok()).collect())
}

/// [`lenient_vec`] for an optional or nullable array.
pub fn lenient_option_vec<'de, D: Deserializer<'de>, T: DeserializeOwned>(
    d: D,
) -> Result<Option<Vec<T>>, D::Error> {
    let items = Option::<Vec<Value>>::deserialize(d)?;
    Ok(items.map(|items| items.into_iter().filter_map(|v| serde_json::from_value(v).ok()).collect()))
}

/// An optional field whose value may be `null`: a key that is there is `Some`, even when it is
/// `null` (`Option<Option<T>>` gets `Some(None)`, `Option<Value>` gets `Some(Value::Null)`).
/// With `#[serde(default)]`, an absent key stays `None`.
pub fn present<'de, D: Deserializer<'de>, T: Deserialize<'de>>(d: D) -> Result<Option<T>, D::Error> {
    T::deserialize(d).map(Some)
}

/// The discriminator of a tagged union member.
pub fn tag<'v>(v: &'v Value, key: &str) -> Option<&'v str> {
    v.get(key)?.as_str()
}

/// Decodes a tagged union member as `T` and wraps it.
pub fn variant<T: DeserializeOwned, U, E: de::Error>(v: Value, wrap: impl FnOnce(T) -> U) -> Result<U, E> {
    serde_json::from_value(v).map(wrap).map_err(E::custom)
}

pub fn unknown_tag<E: de::Error>(ty: &str, key: &str, v: &Value) -> E {
    match v.get(key) {
        Some(t) => E::custom(format!("{ty}: unknown `{key}` {t}")),
        None => E::custom(format!("{ty}: no `{key}` to tell the variant")),
    }
}

#[doc(hidden)]
pub fn expect_literal<'de, D: Deserializer<'de>>(d: D, want: &Value, name: &str) -> Result<(), D::Error> {
    let got = Value::deserialize(d)?;
    if got == *want {
        Ok(())
    } else {
        Err(de::Error::custom(format!("expected {name} = {want}, got {got}")))
    }
}

macro_rules! literal {
    ($name:ident, $value:literal, $doc:expr) => {
        #[doc = $doc]
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub struct $name;

        impl $name {
            pub fn value() -> ::serde_json::Value {
                ::serde_json::json!($value)
            }
        }

        impl ::serde::Serialize for $name {
            fn serialize<S: ::serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
                ::serde::Serialize::serialize(&::serde_json::json!($value), s)
            }
        }

        impl<'de> ::serde::Deserialize<'de> for $name {
            fn deserialize<D: ::serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                $crate::support::expect_literal(d, &::serde_json::json!($value), stringify!($name)).map(|()| $name)
            }
        }
    };
}

/// A string literal: `str_literal!(Snapshot, "snapshot")`. Use it as `lit::Snapshot`.
macro_rules! str_literal {
    ($name:ident, $value:literal) => {
        $crate::support::literal!($name, $value, concat!("The string `\"", $value, "\"`."));

        impl $name {
            pub const VALUE: &'static str = $value;
        }
    };
}

macro_rules! bool_literal {
    ($name:ident, $value:literal) => {
        $crate::support::literal!($name, $value, concat!("The boolean `", stringify!($value), "`."));
    };
}

macro_rules! num_literal {
    ($name:ident, $value:literal) => {
        $crate::support::literal!($name, $value, concat!("The number `", stringify!($value), "`."));
    };
}

pub(crate) use {bool_literal, literal, num_literal, str_literal};

#[cfg(test)]
mod tests {
    use super::*;

    str_literal!(Snapshot, "snapshot");
    bool_literal!(True, true);
    num_literal!(N1, 1);

    #[test]
    fn literals_round_trip_and_reject_other_values() {
        assert_eq!(serde_json::to_string(&Snapshot).unwrap(), r#""snapshot""#);
        assert_eq!(serde_json::from_str::<Snapshot>(r#""snapshot""#).unwrap(), Snapshot);
        assert!(serde_json::from_str::<Snapshot>(r#""event""#).is_err());
        assert_eq!(serde_json::from_str::<True>("true").unwrap(), True);
        assert!(serde_json::from_str::<True>("false").is_err());
        assert_eq!(serde_json::to_string(&N1).unwrap(), "1");
        assert_eq!((Snapshot::VALUE, Snapshot::value()), ("snapshot", Value::from("snapshot")));
        assert_eq!((True::value(), N1::value()), (Value::from(true), Value::from(1)));
        assert!(serde_json::from_str::<N1>("2").is_err());
    }

    #[test]
    fn empty_and_never() {
        assert_eq!(serde_json::to_string(&Empty).unwrap(), "{}");
        assert_eq!(serde_json::from_str::<Empty>(r#"{"a":1}"#).unwrap(), Empty);
        assert!(serde_json::from_str::<Never>("{}").is_err());
    }

    #[test]
    fn lenient_drops_what_does_not_decode() {
        #[derive(Deserialize)]
        struct S {
            #[serde(default, deserialize_with = "lenient")]
            a: Option<u8>,
            #[serde(default, deserialize_with = "lenient_vec")]
            b: Vec<u8>,
        }
        let s: S = serde_json::from_str(r#"{"a":"x","b":[1,"y",3]}"#).unwrap();
        assert_eq!(s.a, None);
        assert_eq!(s.b, vec![1, 3]);
        let s: S = serde_json::from_str("{}").unwrap();
        assert_eq!((s.a, s.b), (None, vec![]));
    }

    #[test]
    fn present_tells_null_from_absent() {
        #[derive(Debug, PartialEq, Deserialize, Serialize)]
        struct S {
            #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "present")]
            a: Option<Option<u8>>,
        }
        for (json, a) in [("{}", None), (r#"{"a":null}"#, Some(None)), (r#"{"a":1}"#, Some(Some(1)))] {
            let s: S = serde_json::from_str(json).unwrap();
            assert_eq!(s.a, a);
            assert_eq!(serde_json::to_string(&s).unwrap(), json);
        }
    }
}
