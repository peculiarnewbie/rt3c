//! Small readers over `serde_json::Value` records.
//!
//! The thread projection is read as JSON: the generated wire types repeat every turn-item shape
//! three times (snapshot `turnItems`, `visibleTurnItems[].item` and the `turn-item.updated`
//! payload), and all three serialize to the same record.

use serde_json::Value;

use super::parse_iso_ms;

/// A string field, `None` when missing or null.
pub(crate) fn str_at<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    v.get(key).and_then(Value::as_str)
}

/// A string field trimmed, `None` when missing, null or blank.
pub(crate) fn trimmed<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    str_at(v, key).map(str::trim).filter(|s| !s.is_empty())
}

pub(crate) fn owned(v: &Value, key: &str) -> Option<String> {
    str_at(v, key).map(str::to_owned)
}

pub(crate) fn i64_at(v: &Value, key: &str) -> Option<i64> {
    v.get(key).and_then(Value::as_i64)
}

pub(crate) fn bool_at(v: &Value, key: &str) -> bool {
    v.get(key).and_then(Value::as_bool).unwrap_or(false)
}

/// An array field, empty when missing.
pub(crate) fn arr_at<'a>(v: &'a Value, key: &str) -> &'a [Value] {
    v.get(key)
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[])
}

/// An ISO timestamp field as Unix ms.
pub(crate) fn ms_at(v: &Value, key: &str) -> Option<i64> {
    str_at(v, key).and_then(parse_iso_ms)
}
