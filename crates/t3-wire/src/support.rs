//! Wire serialization helpers: `Empty`, `Never`, lenient array decoding, and tagged-union dispatch.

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

/// `Schema.Never`: has no values.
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

/// Upstream's `ForwardCompatibleArray`: items that do not decode are dropped instead of failing
/// the whole message.
pub fn lenient_vec<'de, D: Deserializer<'de>, T: DeserializeOwned>(
    d: D,
) -> Result<Vec<T>, D::Error> {
    let Some(items) = Option::<Vec<Value>>::deserialize(d)? else {
        return Ok(Vec::new());
    };
    Ok(items
        .into_iter()
        .filter_map(|v| serde_json::from_value(v).ok())
        .collect())
}

/// The discriminator of a tagged union member.
pub fn tag<'v>(v: &'v Value, key: &str) -> Option<&'v str> {
    v.get(key)?.as_str()
}

/// Decodes a tagged union member as `T` and wraps it.
pub fn variant<T: DeserializeOwned, U, E: de::Error>(
    v: Value,
    wrap: impl FnOnce(T) -> U,
) -> Result<U, E> {
    serde_json::from_value(v).map(wrap).map_err(E::custom)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_and_never() {
        assert_eq!(serde_json::to_string(&Empty).unwrap(), "{}");
        assert_eq!(serde_json::from_str::<Empty>("{}").unwrap(), Empty);
        assert!(serde_json::from_str::<Never>("null").is_err());
    }

    #[test]
    fn lenient_vec_drops_undecodable_items() {
        #[derive(Deserialize)]
        struct Holder {
            #[serde(default, deserialize_with = "lenient_vec")]
            items: Vec<i64>,
        }
        let h: Holder = serde_json::from_str(r#"{"items":[1,"bad",2,null,3]}"#).unwrap();
        assert_eq!(h.items, vec![1, 2, 3]);
    }
}
