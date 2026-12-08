use serde::Serialize;
use time::{Date, Month};

use super::product::{iso, tags};
use crate::error::Result;
use crate::json::{self, Object};
use crate::text;

/// A promotion as listed in a promotion period.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct PromotionSummary {
    /// Promotion id (a numeric string or a code).
    pub id: String,
    /// Title.
    pub title: String,
    /// Subtitle.
    pub subtitle: Option<String>,
    /// The text of each tag, in order.
    pub tags: Vec<String>,
    /// Absolute promotion page URL.
    pub url: Option<String>,
}

impl PromotionSummary {
    pub(crate) fn from_object(data: &Object) -> Result<Self> {
        Ok(Self {
            id: json::string(json::get(data, "id"))?.to_owned(),
            title: json::string(json::get(data, "title"))?.to_owned(),
            subtitle: json::optional_string(json::get(data, "subtitle")),
            tags: tags(json::get(data, "tags"))?,
            url: text::absolute_url(json::get(data, "url")),
        })
    }
}

/// A promotion period (a runtime) with its promotions. The period dates come from the id suffix
/// `_YYYYMMDD-YYYYMMDD` when both are real calendar dates.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct PromotionPeriod {
    /// Period id.
    pub id: String,
    /// Title.
    pub title: Option<String>,
    /// Short title.
    pub short_title: Option<String>,
    /// First day, `YYYY-MM-DD`, from the id.
    pub starts_on: Option<String>,
    /// Last day, `YYYY-MM-DD`, from the id.
    pub ends_on: Option<String>,
    /// The promotions of every section, in order.
    pub promotions: Vec<PromotionSummary>,
}

impl PromotionPeriod {
    pub(crate) fn from_object(data: &Object) -> Result<Self> {
        let id = json::string(json::get(data, "id"))?.to_owned();
        let mut promotions = Vec::new();
        for section in json::optional_objects(json::get(data, "sections"))? {
            for promotion in json::optional_objects(json::get(section, "promotions"))? {
                promotions.push(PromotionSummary::from_object(promotion)?);
            }
        }
        let (starts_on, ends_on) = dates(&id).unzip();

        Ok(Self {
            title: json::optional_string(json::get(data, "title")),
            short_title: json::optional_string(json::get(data, "shortTitle")),
            starts_on,
            ends_on,
            promotions,
            id,
        })
    }
}

/// The two dates of an id ending in `_YYYYMMDD-YYYYMMDD`, when both are real calendar dates.
fn dates(id: &str) -> Option<(String, String)> {
    let suffix = id.get(id.len().checked_sub(18)?..)?;
    let (start, end) = suffix.strip_prefix('_')?.split_once('-')?;

    Some((date(start)?, date(end)?))
}

fn date(digits: &str) -> Option<String> {
    if digits.len() != 8 || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let year: i32 = digits.get(0..4)?.parse().ok()?;
    let month: u8 = digits.get(4..6)?.parse().ok()?;
    let day: u8 = digits.get(6..8)?.parse().ok()?;

    if year < 1 {
        return None;
    }
    Date::from_calendar_date(year, Month::try_from(month).ok()?, day).ok()?;

    Some(format!(
        "{}-{}-{}",
        digits.get(0..4)?,
        digits.get(4..6)?,
        digits.get(6..8)?
    ))
}

/// Promotion detail.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct Promotion {
    /// Promotion id.
    pub id: String,
    /// Title.
    pub title: String,
    /// The group the promotion belongs to.
    pub group: Option<String>,
    /// Whether it is a pick and mix promotion.
    pub is_kies_and_mix: Option<bool>,
    /// Start, ISO 8601 with offset, verbatim.
    pub starts_at: Option<String>,
    /// End, ISO 8601 with offset, verbatim.
    pub ends_at: Option<String>,
    /// The text of each tag, in order.
    pub tags: Vec<String>,
    /// The skus of the products in the promotion.
    pub skus: Vec<String>,
    /// Absolute promotion page URL.
    pub url: Option<String>,
}

impl Promotion {
    pub(crate) fn from_object(data: &Object) -> Result<Self> {
        let skus = json::optional_objects(json::get(data, "products"))?
            .into_iter()
            .filter_map(|product| json::optional_string(json::get(product, "sku")))
            .collect();

        Ok(Self {
            id: json::string(json::get(data, "id"))?.to_owned(),
            title: json::string(json::get(data, "title"))?.to_owned(),
            group: json::optional_string(json::get(data, "group")),
            is_kies_and_mix: json::optional_boolean(json::get(data, "isKiesAndMix")),
            starts_at: iso(data, "start")?,
            ends_at: iso(data, "end")?,
            tags: tags(json::get(data, "tags"))?,
            skus,
            url: text::absolute_url(json::get(data, "url")),
        })
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{PromotionPeriod, dates};

    #[test]
    fn dates_come_from_a_valid_id_suffix_only() {
        let valid = |id: &str| dates(id).map(|(start, end)| format!("{start}/{end}"));

        assert_eq!(
            valid("x_20261207-20261213").as_deref(),
            Some("2026-12-07/2026-12-13")
        );
        assert_eq!(
            valid("_20240229-20240301").as_deref(),
            Some("2024-02-29/2024-03-01")
        );
        for id in [
            "x_20261307-20261213",
            "x_20261207-20261232",
            "x_20250229-20250301",
            "x_00001207-20261213",
            "20261207-20261213",
            "x_20261207-20261213a",
            "x_2026120-20261213",
            "x_2026120a-20261213",
            "short",
            "",
        ] {
            assert_eq!(valid(id), None, "{id}");
        }
        assert!(valid("é_20261207-20261213").is_some());
        assert!(valid("ééé_20261207-20261213").is_some());
        assert!(valid("1é_20261207-20261213").is_some());
        assert_eq!(valid("é20261207-20261213"), None);
    }

    #[test]
    fn a_period_collects_the_promotions_of_every_section() {
        let data = json!({
            "id": "wk_20261207-20261213",
            "sections": [
                {"promotions": [{"id": "1", "title": "A"}]},
                {"promotions": null},
                {"promotions": [{"id": "2", "title": "B", "tags": [{"text": "1+1"}]}]}
            ]
        });
        let period = PromotionPeriod::from_object(data.as_object().unwrap()).unwrap();

        assert_eq!(period.promotions.len(), 2);
        assert_eq!(period.promotions[1].tags, ["1+1"]);
        assert_eq!(period.starts_on.as_deref(), Some("2026-12-07"));
        assert!(period.title.is_none());
    }
}
