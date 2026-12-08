//! Validation of caller input. Every failure is an error with reason `invalid_argument`, raised
//! before any I/O.

use std::collections::BTreeSet;

use crate::error::{Error, Result};
use crate::text;

/// The most skus one batch lookup may carry.
pub(crate) const MAX_SKUS: usize = 50;

/// Search terms: not blank after trimming and at most 200 characters. Returns the trimmed text.
pub(crate) fn terms(value: &str) -> Result<String> {
    let trimmed = text::trim(value);

    if trimmed.is_empty() {
        return Err(Error::invalid_argument(
            "The search terms must not be blank.",
        ));
    }
    if trimmed.chars().count() > 200 {
        return Err(Error::invalid_argument(
            "The search terms must be at most 200 characters.",
        ));
    }

    Ok(trimmed.to_owned())
}

pub(crate) fn limit(value: u32, max: u32) -> Result<u32> {
    range(value, 1, max, "The limit")
}

pub(crate) fn page(value: u32) -> Result<u32> {
    range(value, 0, 50, "The page")
}

pub(crate) fn depth(value: u32) -> Result<u32> {
    range(value, 1, 4, "The depth")
}

pub(crate) fn portions(value: u32) -> Result<u32> {
    range(value, 1, 50, "The portions")
}

pub(crate) fn max_pages(value: u32, max: u32) -> Result<u32> {
    range(value, 1, max, "The maxPages")
}

pub(crate) fn latitude(value: f64) -> Result<f64> {
    if !value.is_finite() || !(-90.0..=90.0).contains(&value) {
        return Err(Error::invalid_argument(
            "The latitude must be between -90 and 90.",
        ));
    }

    Ok(value)
}

pub(crate) fn longitude(value: f64) -> Result<f64> {
    if !value.is_finite() || !(-180.0..=180.0).contains(&value) {
        return Err(Error::invalid_argument(
            "The longitude must be between -180 and 180.",
        ));
    }

    Ok(value)
}

/// 1 to 12 digits followed by 2 to 5 capital letters.
fn is_sku(value: &str) -> bool {
    let digits = value.bytes().take_while(u8::is_ascii_digit).count();
    let letters = value.len().saturating_sub(digits);

    (1..=12).contains(&digits)
        && (2..=5).contains(&letters)
        && value.bytes().skip(digits).all(|b| b.is_ascii_uppercase())
}

pub(crate) fn sku(value: &str) -> Result<&str> {
    if !is_sku(value) {
        return Err(Error::invalid_argument(
            "Supply a product sku such as 771364CAN.",
        ));
    }

    Ok(value)
}

/// A list of 1 to 50 distinct valid skus.
pub(crate) fn skus<S: AsRef<str>>(skus: &[S]) -> Result<Vec<String>> {
    if skus.is_empty() || skus.len() > MAX_SKUS {
        return Err(Error::invalid_argument("Supply 1 to 50 product skus."));
    }

    let valid = skus
        .iter()
        .map(|candidate| sku(candidate.as_ref()).map(str::to_owned))
        .collect::<Result<Vec<_>>>()?;
    let distinct: BTreeSet<&String> = valid.iter().collect();
    if distinct.len() != valid.len() {
        return Err(Error::invalid_argument("Product skus must be distinct."));
    }

    Ok(valid)
}

/// 1 to 40 ASCII letters, digits, underscores and hyphens.
fn is_id(value: &str) -> bool {
    (1..=40).contains(&value.len())
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
}

/// 1 to `max` ASCII digits.
fn is_numeric(value: &str, max: usize) -> bool {
    (1..=max).contains(&value.len()) && value.bytes().all(|b| b.is_ascii_digit())
}

pub(crate) fn category_id(value: &str) -> Result<&str> {
    if !is_id(value) {
        return Err(Error::invalid_argument(
            "Supply a category id such as 1460967906576.",
        ));
    }

    Ok(value)
}

pub(crate) fn promotion_id(value: &str) -> Result<&str> {
    if !is_id(value) {
        return Err(Error::invalid_argument(
            "Supply a promotion id such as 3022915.",
        ));
    }

    Ok(value)
}

pub(crate) fn store_id(value: &str) -> Result<&str> {
    if !is_numeric(value, 10) {
        return Err(Error::invalid_argument("Supply a store id such as 4735."));
    }

    Ok(value)
}

pub(crate) fn recipe_id(value: &str) -> Result<&str> {
    if !is_numeric(value, 12) {
        return Err(Error::invalid_argument(
            "Supply a recipe id such as 1001408.",
        ));
    }

    Ok(value)
}

fn range(value: u32, min: u32, max: u32, what: &str) -> Result<u32> {
    if !(min..=max).contains(&value) {
        return Err(Error::invalid_argument(format!(
            "{what} must be between {min} and {max}."
        )));
    }

    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::{
        category_id, depth, latitude, limit, longitude, max_pages, page, portions, promotion_id,
        recipe_id, sku, skus, store_id, terms,
    };

    fn message<T: std::fmt::Debug>(result: crate::error::Result<T>) -> String {
        result.unwrap_err().message().to_owned()
    }

    #[test]
    fn terms_are_trimmed_and_bounded() {
        assert_eq!(terms("  melk\t\n").unwrap(), "melk");
        assert_eq!(terms("\u{a0}melk\u{3000}").unwrap(), "melk");
        assert_eq!(terms(&"é".repeat(200)).unwrap(), "é".repeat(200));
        assert_eq!(terms("halfvolle melk").unwrap(), "halfvolle melk");
    }

    #[test]
    fn invalid_terms_have_documented_messages() {
        for blank in ["", "   ", "\u{2003}\u{a0}"] {
            assert_eq!(message(terms(blank)), "The search terms must not be blank.");
        }
        for long in ["a".repeat(201), "é".repeat(201)] {
            assert_eq!(
                message(terms(&long)),
                "The search terms must be at most 200 characters."
            );
        }
    }

    #[test]
    fn ranges_have_documented_messages() {
        assert_eq!(limit(1, 100).unwrap(), 1);
        assert_eq!(limit(100, 100).unwrap(), 100);
        assert_eq!(page(0).unwrap(), 0);
        assert_eq!(page(50).unwrap(), 50);
        assert_eq!(depth(4).unwrap(), 4);
        assert_eq!(portions(50).unwrap(), 50);
        assert_eq!(max_pages(20, 20).unwrap(), 20);

        assert_eq!(
            message(limit(0, 100)),
            "The limit must be between 1 and 100."
        );
        assert_eq!(
            message(limit(101, 100)),
            "The limit must be between 1 and 100."
        );
        assert_eq!(
            message(limit(51, 50)),
            "The limit must be between 1 and 50."
        );
        assert_eq!(message(page(51)), "The page must be between 0 and 50.");
        assert_eq!(message(depth(0)), "The depth must be between 1 and 4.");
        assert_eq!(message(depth(5)), "The depth must be between 1 and 4.");
        assert_eq!(
            message(portions(0)),
            "The portions must be between 1 and 50."
        );
        assert_eq!(
            message(portions(51)),
            "The portions must be between 1 and 50."
        );
        assert_eq!(
            message(max_pages(21, 20)),
            "The maxPages must be between 1 and 20."
        );
        assert_eq!(
            message(max_pages(0, 20)),
            "The maxPages must be between 1 and 20."
        );
    }

    #[test]
    fn coordinates_must_be_finite_and_in_range() {
        assert!((latitude(-90.0).unwrap() + 90.0).abs() < f64::EPSILON);
        assert!((longitude(180.0).unwrap() - 180.0).abs() < f64::EPSILON);

        for value in [-90.1, 90.1, f64::NAN, f64::INFINITY] {
            assert_eq!(
                message(latitude(value)),
                "The latitude must be between -90 and 90."
            );
        }
        for value in [-180.1, 180.1, f64::NAN, f64::NEG_INFINITY] {
            assert_eq!(
                message(longitude(value)),
                "The longitude must be between -180 and 180."
            );
        }
    }

    #[test]
    fn the_sku_pattern() {
        for valid in [
            "771364CAN",
            "47869PAK",
            "614386ZK",
            "1ABCDE",
            "123456789012AB",
            "1AB",
            "0000000XX",
        ] {
            assert_eq!(sku(valid).unwrap(), valid);
        }
        for invalid in [
            "CAN",
            "771364",
            "771364C",
            "1ABCDEF",
            "1234567890123AB",
            "771364can",
            " 771364CAN",
            "771364CAN\n",
            "771364-CAN",
            "",
            "CAN771364",
            "771364CAn",
            "771364CAN1",
            "7713\u{e9}CAN",
        ] {
            assert_eq!(
                message(sku(invalid)),
                "Supply a product sku such as 771364CAN.",
                "{invalid:?}"
            );
        }
    }

    #[test]
    fn sku_lists_are_one_to_fifty_distinct_valid_skus() {
        assert_eq!(skus(&["771364CAN", "778088ZK"]).unwrap().len(), 2);
        let fifty: Vec<String> = (1..=50).map(|i| format!("{i}AB")).collect();
        assert_eq!(skus(&fifty).unwrap(), fifty);

        let fifty_one: Vec<String> = (1..=51).map(|i| format!("{i}AB")).collect();
        let none: [&str; 0] = [];
        assert_eq!(message(skus(&none)), "Supply 1 to 50 product skus.");
        assert_eq!(message(skus(&fifty_one)), "Supply 1 to 50 product skus.");
        assert_eq!(
            message(skus(&["771364CAN", "bad"])),
            "Supply a product sku such as 771364CAN."
        );
        assert_eq!(
            message(skus(&["771364CAN", "771364CAN"])),
            "Product skus must be distinct."
        );
    }

    #[test]
    fn ids_have_documented_messages() {
        assert_eq!(category_id("1460967906576").unwrap(), "1460967906576");
        assert_eq!(category_id("SG8HG1_1").unwrap(), "SG8HG1_1");
        assert_eq!(promotion_id("wa45_spellen").unwrap(), "wa45_spellen");
        assert_eq!(promotion_id("3022915").unwrap(), "3022915");
        assert_eq!(store_id("4735").unwrap(), "4735");
        assert_eq!(recipe_id("1001408").unwrap(), "1001408");

        let category = "Supply a category id such as 1460967906576.";
        assert_eq!(message(category_id("")), category);
        assert_eq!(message(category_id("/producten/zuivel/")), category);
        assert_eq!(message(category_id(&"a".repeat(41))), category);
        assert_eq!(message(category_id("a\n")), category);
        let promotion = "Supply a promotion id such as 3022915.";
        assert_eq!(message(promotion_id("a b")), promotion);
        assert_eq!(message(promotion_id("3022915\n")), promotion);
        let store = "Supply a store id such as 4735.";
        assert_eq!(message(store_id("abc")), store);
        assert_eq!(message(store_id("12345678901")), store);
        assert_eq!(message(store_id("")), store);
        let recipe = "Supply a recipe id such as 1001408.";
        assert_eq!(message(recipe_id("R1")), recipe);
        assert_eq!(message(recipe_id("1234567890123")), recipe);
    }
}
