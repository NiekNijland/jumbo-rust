//! Text and number helpers shared by every mapper.

use serde_json::{Number, Value};

/// The canonical origin of the Jumbo website; paths are resolved against it.
pub(crate) const CANONICAL_ORIGIN: &str = "https://www.jumbo.com";

/// Whitespace as defined for [`trim`]: the same set in every port.
const fn is_whitespace(c: char) -> bool {
    matches!(
        c,
        '\u{0009}'..='\u{000D}'
            | '\u{0020}'
            | '\u{0085}'
            | '\u{00A0}'
            | '\u{1680}'
            | '\u{2000}'..='\u{200A}'
            | '\u{2028}'
            | '\u{2029}'
            | '\u{202F}'
            | '\u{205F}'
            | '\u{3000}'
    )
}

/// Removes leading and trailing whitespace (the set above, so also no-break spaces).
pub(crate) fn trim(value: &str) -> &str {
    value.trim_matches(is_whitespace)
}

/// `https://www.jumbo.com` plus a path starting with `/`; `https://` URLs are kept; anything
/// else is `None`.
pub(crate) fn absolute_url(value: Option<&Value>) -> Option<String> {
    let text = value?.as_str()?;

    if text.starts_with('/') {
        return Some(format!("{CANONICAL_ORIGIN}{text}"));
    }

    text.starts_with("https://").then(|| text.to_owned())
}

/// A number as upstream wrote it (an integer stays an integer, a float stays a float). Numeric
/// strings are converted: a string with a decimal point becomes a float, any other digit string
/// an integer of at most 15 characters. Everything else is `None`.
pub(crate) fn number(value: Option<&Value>) -> Option<Number> {
    match value? {
        Value::Number(number) => Some(number.clone()),
        Value::String(text) if is_decimal(text) => {
            if text.contains('.') {
                text.parse::<f64>().ok().and_then(Number::from_f64)
            } else if text.len() > 15 {
                None
            } else {
                text.parse::<i64>().ok().map(Number::from)
            }
        }
        _ => None,
    }
}

/// `-?[0-9]+(\.[0-9]+)?` over the whole text.
fn is_decimal(text: &str) -> bool {
    let unsigned = text.strip_prefix('-').unwrap_or(text);
    let (whole, fraction) = unsigned
        .split_once('.')
        .map_or((unsigned, None), |(whole, fraction)| {
            (whole, Some(fraction))
        });
    let digits = |part: &str| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit());

    digits(whole) && fraction.is_none_or(digits)
}

/// The hour and minute of an upstream UTC time such as `07:00:00.000Z` (seconds, fraction and
/// the `Z` are dropped). `None` for anything that is not `HH:MM`, `HH:MM:SS` or
/// `HH:MM:SS.fff`, optionally followed by `Z`.
pub(crate) fn hour_minute(value: Option<&Value>) -> Option<(u8, u8)> {
    let text = value?.as_str()?;
    let hour = two_digits(text.get(0..2)?, 23)?;
    if text.get(2..3)? != ":" {
        return None;
    }
    let minute = two_digits(text.get(3..5)?, 59)?;
    let rest = text.get(5..)?;
    let rest = rest.strip_suffix('Z').unwrap_or(rest);

    let valid = rest
        .strip_prefix(':')
        .map_or_else(|| rest.is_empty(), is_seconds);

    valid.then_some((hour, minute))
}

/// `SS` or `SS.fff` (at least one fraction digit).
fn is_seconds(seconds: &str) -> bool {
    let (whole, fraction) = seconds
        .split_once('.')
        .map_or((seconds, None), |(whole, fraction)| (whole, Some(fraction)));

    two_digits(whole, 59).is_some()
        && fraction
            .is_none_or(|digits| !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()))
}

fn two_digits(text: &str, max: u8) -> Option<u8> {
    let bytes = text.as_bytes();
    if bytes.len() != 2 || !bytes.iter().all(u8::is_ascii_digit) {
        return None;
    }

    text.parse::<u8>().ok().filter(|value| *value <= max)
}

/// Formats a coordinate for a variable: `.` separator, at most six decimals, no trailing zeros,
/// `-0` as `0`.
pub(crate) fn coordinate(value: f64) -> String {
    let text = format!("{value:.6}");
    let trimmed = text.trim_end_matches('0').trim_end_matches('.');

    if trimmed == "-0" { "0" } else { trimmed }.to_owned()
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::{absolute_url, coordinate, hour_minute, number, trim};

    fn rendered(value: &Value) -> String {
        number(Some(value)).map_or_else(|| "null".to_owned(), |n| n.to_string())
    }

    #[test]
    fn it_makes_urls_absolute() {
        let url = |value: Value| absolute_url(Some(&value));

        assert_eq!(
            url(json!("/producten/x-1AB")).as_deref(),
            Some("https://www.jumbo.com/producten/x-1AB")
        );
        assert_eq!(
            url(json!("https://www.jumbo.com/dam-images/a.png")).as_deref(),
            Some("https://www.jumbo.com/dam-images/a.png")
        );
        assert_eq!(
            url(json!("https://recipe-service.prod.cloud.jumbo.com/a")).as_deref(),
            Some("https://recipe-service.prod.cloud.jumbo.com/a")
        );
        assert_eq!(
            url(json!("//evil.example/x")).as_deref(),
            Some("https://www.jumbo.com//evil.example/x")
        );
        for value in [
            json!(null),
            json!(5),
            json!([]),
            json!("http://www.jumbo.com/x"),
            json!("producten/x"),
            json!(""),
        ] {
            assert_eq!(url(value.clone()), None, "{value}");
        }
        assert_eq!(absolute_url(None), None);
    }

    #[test]
    fn it_reads_numbers_in_their_upstream_form() {
        let cases = [
            (json!(5), "5"),
            (json!(0.55), "0.55"),
            (json!(100.0), "100.0"),
            (json!("0.55"), "0.55"),
            (json!("1.10"), "1.1"),
            (json!("3.00"), "3.0"),
            (json!("12"), "12"),
            (json!("-1.5"), "-1.5"),
            (json!("1234567890123456"), "null"),
            (json!("abc"), "null"),
            (json!("1,5"), "null"),
            (json!("1e5"), "null"),
            (json!(""), "null"),
            (json!(" 1"), "null"),
            (json!("1."), "null"),
            (json!(".5"), "null"),
            (json!("-"), "null"),
            (json!(null), "null"),
            (json!(true), "null"),
            (json!([1]), "null"),
        ];

        for (value, expected) in cases {
            assert_eq!(rendered(&value), expected, "{value}");
        }
        assert!(number(None).is_none());
    }

    #[test]
    fn it_trims_unicode_whitespace_only_at_the_edges() {
        assert_eq!(trim("\u{a0} a  b \u{2003}\n"), "a  b");
        assert_eq!(trim(" \t"), "");
        assert_eq!(trim("x"), "x");
        assert_eq!(
            trim("\u{85}\u{1680}\u{2028}\u{2029}\u{202f}\u{205f}\u{3000}x"),
            "x"
        );
    }

    #[test]
    fn it_reads_hours_and_minutes() {
        let cases = [
            (json!("07:00:00.000Z"), Some((7, 0))),
            (json!("19:30:00Z"), Some((19, 30))),
            (json!("09:05"), Some((9, 5))),
            (json!("23:59Z"), Some((23, 59))),
            (json!("00:00:00.000Z"), Some((0, 0))),
            (json!("24:00:00.000Z"), None),
            (json!("07:60:00.000Z"), None),
            (json!("07:00:60Z"), None),
            (json!("07:00:00."), None),
            (json!("07:00:00.xZ"), None),
            (json!("07:00ZZ"), None),
            (json!("07:00:0"), None),
            (json!("7:00"), None),
            (json!("2026-12-08T07:00:00Z"), None),
            (json!(""), None),
            (json!(null), None),
            (json!(700), None),
        ];

        for (value, expected) in cases {
            assert_eq!(hour_minute(Some(&value)), expected, "{value}");
        }
        assert_eq!(hour_minute(None), None);
    }

    #[test]
    fn it_formats_coordinates_for_a_variable() {
        assert_eq!(coordinate(52.0919), "52.0919");
        assert_eq!(coordinate(5.1229), "5.1229");
        assert_eq!(coordinate(52.123_456_78), "52.123457");
        assert_eq!(coordinate(5.0), "5");
        assert_eq!(coordinate(-0.5), "-0.5");
        assert_eq!(coordinate(-0.000_000_1), "0");
        assert_eq!(coordinate(0.0), "0");
        assert_eq!(coordinate(100.0), "100");
    }
}
