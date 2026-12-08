//! Strict accessors over generic JSON values.
//!
//! The semantics follow the reference implementation: a JSON `null` is treated like a missing
//! key, an empty list is accepted where an object is expected, and wrongly typed required
//! fields fail the whole call.

use std::sync::LazyLock;

use serde::Serialize;
use serde_json::{Map, Number, Value};

use crate::error::{Error, Result};

pub(crate) type Object = Map<String, Value>;

static EMPTY: LazyLock<Object> = LazyLock::new(Map::new);

/// The empty object used for absent sections.
pub(crate) fn empty() -> &'static Object {
    &EMPTY
}

/// Looks up `key` and treats JSON `null` like a missing key.
pub(crate) fn get<'a>(object: &'a Object, key: &str) -> Option<&'a Value> {
    object.get(key).filter(|v| !v.is_null())
}

/// A value that must be an object. An empty list counts as an empty object.
pub(crate) fn object(value: &Value) -> Result<&Object> {
    match value {
        Value::Object(map) => Ok(map),
        Value::Array(items) if items.is_empty() => Ok(empty()),
        _ => Err(Error::malformed()),
    }
}

/// An optional section: absent is the empty object, anything present must be an object.
pub(crate) fn section(value: Option<&Value>) -> Result<&Object> {
    value.map_or_else(|| Ok(empty()), object)
}

/// A required object: an absent or `null` value is malformed.
pub(crate) fn required(value: Option<&Value>) -> Result<&Object> {
    object(value.ok_or_else(Error::malformed)?)
}

/// A required list of objects: an absent or `null` value is malformed.
pub(crate) fn required_objects(value: Option<&Value>) -> Result<Vec<&Object>> {
    objects(value.ok_or_else(Error::malformed)?)
}

/// A value that must be a list of objects.
pub(crate) fn objects(value: &Value) -> Result<Vec<&Object>> {
    value
        .as_array()
        .ok_or_else(Error::malformed)?
        .iter()
        .map(object)
        .collect()
}

/// A list of objects, where an absent value is an empty list.
pub(crate) fn optional_objects(value: Option<&Value>) -> Result<Vec<&Object>> {
    value.map_or_else(|| Ok(Vec::new()), objects)
}

pub(crate) fn string(value: Option<&Value>) -> Result<&str> {
    value.and_then(Value::as_str).ok_or_else(Error::malformed)
}

/// A required non-negative integer.
pub(crate) fn unsigned(value: Option<&Value>) -> Result<u64> {
    value.and_then(Value::as_u64).ok_or_else(Error::malformed)
}

/// An optional non-negative integer (also a digit-only string or an integral float).
pub(crate) fn optional_unsigned(value: Option<&Value>) -> Option<u64> {
    optional_integer(value).and_then(|n| u64::try_from(n).ok())
}

/// The string members of a list; an absent or wrongly typed value is an empty list and other
/// members are skipped.
pub(crate) fn optional_strings(value: Option<&Value>) -> Vec<String> {
    match value {
        Some(Value::Array(items)) => items
            .iter()
            .filter_map(|item| item.as_str().map(str::to_owned))
            .collect(),
        _ => Vec::new(),
    }
}

/// Integer cents exactly as upstream sent them: `None` when absent, negative or not whole.
pub(crate) fn cents(value: Option<&Value>) -> Option<i64> {
    optional_integer(value).filter(|cents| *cents >= 0)
}

/// A string, or `None` when the value is absent or not a string.
pub(crate) fn optional_string(value: Option<&Value>) -> Option<String> {
    value.and_then(Value::as_str).map(str::to_owned)
}

/// An integer (also a digit-only string or an integral float), or `None`.
pub(crate) fn optional_integer(value: Option<&Value>) -> Option<i64> {
    match value? {
        Value::Number(number) => number
            .as_i64()
            .or_else(|| number.as_f64().and_then(integral)),
        Value::String(text) => digits_to_integer(text),
        _ => None,
    }
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "the value is integral and below 1e15, so it fits an i64 exactly"
)]
fn integral(value: f64) -> Option<i64> {
    (value.is_finite() && value.fract() == 0.0 && value.abs() < 1e15).then_some(value as i64)
}

fn digits_to_integer(text: &str) -> Option<i64> {
    let digits = text.strip_prefix('-').unwrap_or(text);
    if digits.is_empty() || digits.len() > 15 || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }

    text.parse().ok()
}

/// A finite number as the upstream wrote it (an integer stays an integer), or `None`.
pub(crate) fn optional_number(value: Option<&Value>) -> Option<Number> {
    match value? {
        Value::Number(number) => Some(number.clone()),
        _ => None,
    }
}

pub(crate) fn optional_boolean(value: Option<&Value>) -> Option<bool> {
    value.and_then(Value::as_bool)
}

/// Serialises a value as canonical JSON.
///
/// Keys keep their declared order, the indent is two spaces, slashes and unicode (including
/// U+2028 and U+2029) are not escaped, numbers keep their upstream form and a newline follows.
/// This is the format of the `golden/` files.
///
/// # Errors
///
/// Returns [`Error`] with reason `invalid_response` when the value cannot be serialised.
pub fn to_canonical_json<T: Serialize + ?Sized>(value: &T) -> Result<String> {
    let mut json = serde_json::to_string_pretty(value).map_err(|_error| Error::malformed())?;
    json.push('\n');

    Ok(json)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{
        object, objects, optional_integer, optional_number, optional_strings, optional_unsigned,
        section, string, to_canonical_json, unsigned,
    };

    #[test]
    fn it_accepts_an_empty_list_as_an_empty_object_only() {
        assert!(object(&json!([])).unwrap().is_empty());
        assert!(object(&json!({})).unwrap().is_empty());
        assert!(object(&json!([1])).is_err());
        assert!(object(&json!("x")).is_err());
        assert!(section(None).unwrap().is_empty());
        assert!(section(Some(&json!(3))).is_err());
    }

    #[test]
    fn it_requires_lists_of_objects() {
        assert_eq!(objects(&json!([{"a": 1}, []])).unwrap().len(), 2);
        assert!(objects(&json!({"a": 1})).is_err());
        assert!(objects(&json!([1])).is_err());
        assert!(objects(&json!(null)).is_err());
    }

    #[test]
    fn it_reads_typed_required_values() {
        assert_eq!(string(Some(&json!("x"))).unwrap(), "x");
        assert!(string(Some(&json!(1))).is_err());
        assert!(string(None).is_err());
        assert_eq!(unsigned(Some(&json!(0))).unwrap(), 0);
        assert!(unsigned(Some(&json!(-1))).is_err());
        assert!(unsigned(Some(&json!(1.0))).is_err());
        assert!(unsigned(None).is_err());
    }

    #[test]
    fn it_reads_optional_integers_leniently() {
        assert_eq!(optional_integer(Some(&json!(4))), Some(4));
        assert_eq!(optional_integer(Some(&json!("12"))), Some(12));
        assert_eq!(optional_integer(Some(&json!("-12"))), Some(-12));
        assert_eq!(optional_integer(Some(&json!(7.0))), Some(7));
        for value in [
            json!(7.5),
            json!("1.5"),
            json!("1234567890123456"),
            json!("-"),
            json!(""),
            json!("12a"),
            json!(1e15),
            json!(true),
            json!(null),
            json!([1]),
            json!(u64::MAX),
        ] {
            assert_eq!(optional_integer(Some(&value)), None, "{value}");
        }
        assert_eq!(optional_integer(None), None);
        assert_eq!(optional_unsigned(Some(&json!("3"))), Some(3));
        assert_eq!(optional_unsigned(Some(&json!(-3))), None);
    }

    #[test]
    fn it_reads_the_string_members_of_a_list() {
        assert_eq!(
            optional_strings(Some(&json!(["a", 1, null, "b"]))),
            ["a", "b"]
        );
        assert_eq!(optional_strings(Some(&json!("a"))).len(), 0);
        assert_eq!(optional_strings(Some(&json!({"k": "a"}))).len(), 0);
        assert_eq!(optional_strings(None).len(), 0);
    }

    #[test]
    fn it_keeps_number_literals_in_their_upstream_form() {
        let value: serde_json::Value =
            serde_json::from_str(r#"{"a": 3.9, "b": 100.0, "c": 4}"#).unwrap();
        let numbers: Vec<_> = ["a", "b", "c"]
            .iter()
            .map(|key| optional_number(value.get(key)).unwrap())
            .collect();

        assert_eq!(
            to_canonical_json(&numbers).unwrap(),
            "[\n  3.9,\n  100.0,\n  4\n]\n"
        );
        assert!(optional_number(Some(&json!("1"))).is_none());
    }

    #[test]
    fn it_writes_canonical_json_without_escaping() {
        let json =
            to_canonical_json(&json!({"url": "https://a/b", "t": "é\u{2028}\u{2029}<&>"})).unwrap();

        assert_eq!(
            json,
            "{\n  \"url\": \"https://a/b\",\n  \"t\": \"é\u{2028}\u{2029}<&>\"\n}\n"
        );
    }
}
