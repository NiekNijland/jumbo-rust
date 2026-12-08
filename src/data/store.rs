use indexmap::IndexMap;
use serde::Serialize;
use serde_json::{Number, Value};
use time::Date;

use crate::error::Result;
use crate::json::{self, Object};
use crate::support::amsterdam;
use crate::text;

/// The weekday keys of [`OpeningHours`], Monday first.
pub const WEEKDAYS: [&str; 7] = [
    "monday",
    "tuesday",
    "wednesday",
    "thursday",
    "friday",
    "saturday",
    "sunday",
];

/// The opening hours of one weekday.
///
/// The UTC times are what Jumbo sends (`HH:MM`); the local times are Europe/Amsterdam, evaluated
/// for the next occurrence of that weekday (on or after today), so daylight saving time is taken
/// into account.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct DayHours {
    /// Opening time in UTC, `HH:MM`.
    pub opens_at_utc: Option<String>,
    /// Closing time in UTC, `HH:MM`.
    pub closes_at_utc: Option<String>,
    /// Opening time in Amsterdam time, `HH:MM`.
    pub opens_at: Option<String>,
    /// Closing time in Amsterdam time, `HH:MM`.
    pub closes_at: Option<String>,
}

impl DayHours {
    fn from_upstream(day: Option<&Value>, date: Date) -> Result<Self> {
        let hours = json::section(day)?;
        let opens = text::hour_minute(json::get(hours, "opensAt"));
        let closes = text::hour_minute(json::get(hours, "closesAt"));
        let utc =
            |time: Option<(u8, u8)>| time.map(|(hour, minute)| format!("{hour:02}:{minute:02}"));
        let local = |time: Option<(u8, u8)>| {
            time.map(|(hour, minute)| amsterdam::local_hour_minute(date, hour, minute))
        };

        Ok(Self {
            opens_at_utc: utc(opens),
            closes_at_utc: utc(closes),
            opens_at: local(opens),
            closes_at: local(closes),
        })
    }
}

/// The opening hours of a store, keyed by [`WEEKDAYS`] (always all seven, in that order).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub struct OpeningHours(IndexMap<String, DayHours>);

impl OpeningHours {
    fn from_object(upstream: &Object, today: Date) -> Result<Self> {
        let mut days = IndexMap::new();
        for (iso_weekday, weekday) in (1_u8..).zip(WEEKDAYS) {
            days.insert(
                weekday.to_owned(),
                DayHours::from_upstream(
                    json::get(upstream, weekday),
                    amsterdam::next_weekday(today, iso_weekday),
                )?,
            );
        }

        Ok(Self(days))
    }

    /// The hours of one weekday (`monday` to `sunday`).
    #[must_use]
    pub fn day(&self, weekday: &str) -> Option<&DayHours> {
        self.0.get(weekday)
    }

    /// All weekdays in order.
    pub fn days(&self) -> impl Iterator<Item = (&str, &DayHours)> {
        self.0
            .iter()
            .map(|(weekday, hours)| (weekday.as_str(), hours))
    }
}

/// A deviating opening period of a store.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct StoreException {
    /// First day, as upstream wrote it.
    pub starts_on: Option<String>,
    /// Last day, as upstream wrote it.
    pub ends_on: Option<String>,
    /// The reason.
    pub reason: Option<String>,
}

impl StoreException {
    fn from_object(data: &Object) -> Self {
        Self {
            starts_on: json::optional_string(json::get(data, "startsOn")),
            ends_on: json::optional_string(json::get(data, "endsOn")),
            reason: json::optional_string(json::get(data, "reason")),
        }
    }
}

/// The facilities of a store (only the detail query selects all of them).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct StoreFacilities {
    /// How orders can be picked up.
    pub pick_up_type: Option<String>,
    /// The parking situation.
    pub parking: Option<String>,
    /// Whether the store has a pharmacy.
    pub pharmacy: Option<bool>,
    /// Whether the store has self scanning.
    pub self_scan: Option<bool>,
    /// Whether the store has self checkout.
    pub self_checkout: Option<bool>,
}

impl StoreFacilities {
    /// `None` unless one of the five facility keys is present (even with a `null` value).
    fn from_object(facilities: &Object) -> Option<Self> {
        let known = [
            "pickUpType",
            "parking",
            "pharmacy",
            "selfScan",
            "selfCheckout",
        ];
        if !known.iter().any(|key| facilities.contains_key(*key)) {
            return None;
        }

        Some(Self {
            pick_up_type: json::optional_string(json::get(facilities, "pickUpType")),
            parking: json::optional_string(json::get(facilities, "parking")),
            pharmacy: json::optional_boolean(json::get(facilities, "pharmacy")),
            self_scan: json::optional_boolean(json::get(facilities, "selfScan")),
            self_checkout: json::optional_boolean(json::get(facilities, "selfCheckout")),
        })
    }
}

/// A Jumbo store.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
#[expect(
    clippy::struct_field_names,
    reason = "inStore is the name of the upstream commerce flag, next to homeDelivery and collection"
)]
pub struct Store {
    /// The store id, for example `4735`.
    pub id: String,
    /// Store name.
    pub name: String,
    /// Absolute website URL.
    pub url: Option<String>,
    /// Street.
    pub street: Option<String>,
    /// House number.
    pub house_number: Option<String>,
    /// City.
    pub city: Option<String>,
    /// Postal code.
    pub postal_code: Option<String>,
    /// Latitude in degrees.
    pub latitude: Option<Number>,
    /// Longitude in degrees.
    pub longitude: Option<Number>,
    /// Distance in kilometres (only in nearby results).
    pub distance_km: Option<Number>,
    /// Opening hours per weekday.
    pub opening_hours: OpeningHours,
    /// Deviating opening periods.
    pub exceptions: Vec<StoreException>,
    /// Whether home delivery is offered.
    pub home_delivery: Option<bool>,
    /// Whether collection is offered.
    pub collection: Option<bool>,
    /// Whether in store shopping is offered.
    pub in_store: Option<bool>,
    /// The location type.
    pub location_type: Option<String>,
    /// Phone number (only in the detail query).
    pub phone: Option<String>,
    /// Facilities, `None` when upstream sent none of them.
    pub facilities: Option<StoreFacilities>,
}

impl Store {
    pub(crate) fn from_object(item: &Object, today: Date) -> Result<Self> {
        let location = json::section(json::get(item, "location"))?;
        let address = json::section(json::get(location, "address"))?;
        let hours = json::section(json::get(item, "openingHours"))?;
        let commerce = json::section(json::get(item, "commerce"))?;
        let facilities = json::section(json::get(item, "facilities"))?;
        let contact = json::section(json::get(item, "contact"))?;

        Ok(Self {
            id: json::string(json::get(item, "storeId"))?.to_owned(),
            name: json::string(json::get(item, "name"))?.to_owned(),
            url: text::absolute_url(json::get(item, "websiteURL")),
            street: json::optional_string(json::get(address, "street")),
            house_number: json::optional_string(json::get(address, "houseNumber")),
            city: json::optional_string(json::get(address, "city")),
            postal_code: json::optional_string(json::get(address, "postalCode")),
            latitude: text::number(json::get(location, "latitude")),
            longitude: text::number(json::get(location, "longitude")),
            distance_km: text::number(json::get(item, "distance")),
            opening_hours: OpeningHours::from_object(hours, today)?,
            exceptions: json::optional_objects(json::get(hours, "exceptions"))?
                .into_iter()
                .map(StoreException::from_object)
                .collect(),
            home_delivery: available(commerce, "homeDelivery")?,
            collection: available(commerce, "collection")?,
            in_store: available(commerce, "inStore")?,
            location_type: json::optional_string(json::get(facilities, "locationType")),
            phone: json::optional_string(json::get(contact, "phoneNumber")),
            facilities: StoreFacilities::from_object(facilities),
        })
    }
}

fn available(commerce: &Object, key: &str) -> Result<Option<bool>> {
    let section = json::section(json::get(commerce, key))?;

    Ok(json::optional_boolean(json::get(section, "available")))
}

/// A page of stores, nearest first, ten per page.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct StorePage {
    /// The stores of this page.
    pub stores: Vec<Store>,
    /// The total number of stores.
    pub total_count: u64,
    /// The total number of pages.
    pub total_pages: u64,
    /// This page, starting at 0.
    pub page: u64,
}

impl StorePage {
    pub(crate) fn from_object(search: &Object, requested_page: u32, today: Date) -> Result<Self> {
        Ok(Self {
            stores: json::optional_objects(json::get(search, "stores"))?
                .into_iter()
                .map(|store| Store::from_object(store, today))
                .collect::<Result<_>>()?,
            total_count: json::unsigned(json::get(search, "totalCount"))?,
            total_pages: json::unsigned(json::get(search, "totalPages"))?,
            page: json::optional_unsigned(json::get(search, "page"))
                .unwrap_or_else(|| u64::from(requested_page)),
        })
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use time::{Date, Month};

    use super::{OpeningHours, Store, StoreFacilities, WEEKDAYS};

    fn today() -> Date {
        Date::from_calendar_date(2026, Month::December, 8).unwrap()
    }

    #[test]
    fn opening_hours_always_have_seven_days_in_order() {
        let hours = OpeningHours::from_object(&serde_json::Map::new(), today()).unwrap();
        let days: Vec<_> = hours.days().map(|(day, _)| day).collect();

        assert_eq!(days, WEEKDAYS);
        assert!(hours.day("monday").unwrap().opens_at.is_none());
        assert!(hours.day("funday").is_none());
    }

    #[test]
    fn local_times_follow_daylight_saving_per_weekday() {
        let upstream = json!({
            "tuesday": {"opensAt": "07:00:00.000Z", "closesAt": "19:00:00Z"},
            "saturday": {"opensAt": "bad", "closesAt": null}
        });
        let hours = OpeningHours::from_object(upstream.as_object().unwrap(), today()).unwrap();
        let tuesday = hours.day("tuesday").unwrap();

        assert_eq!(tuesday.opens_at_utc.as_deref(), Some("07:00"));
        assert_eq!(tuesday.opens_at.as_deref(), Some("08:00"));
        assert_eq!(tuesday.closes_at.as_deref(), Some("20:00"));
        assert!(hours.day("saturday").unwrap().opens_at_utc.is_none());
    }

    #[test]
    fn facilities_exist_when_any_key_is_present_even_null() {
        let facilities =
            |value: serde_json::Value| StoreFacilities::from_object(value.as_object().unwrap());

        assert!(facilities(json!({"locationType": "x"})).is_none());
        assert!(facilities(json!({})).is_none());
        assert!(facilities(json!({"parking": null})).is_some());
        assert_eq!(
            facilities(json!({"pharmacy": true})).unwrap().pharmacy,
            Some(true)
        );
    }

    #[test]
    fn a_store_needs_an_id_and_a_name() {
        let store =
            |value: serde_json::Value| Store::from_object(value.as_object().unwrap(), today());

        assert!(store(json!({"name": "x"})).is_err());
        assert!(store(json!({"storeId": "1"})).is_err());
        assert!(store(json!({"storeId": "1", "name": "x", "location": "bad"})).is_err());
        assert!(store(json!({"storeId": "1", "name": "x", "commerce": {"inStore": 1}})).is_err());
        let found = store(
            json!({"storeId": "1", "name": "x", "commerce": {"inStore": {"available": true}}}),
        )
        .unwrap();
        assert_eq!(found.in_store, Some(true));
        assert!(found.facilities.is_none());
    }
}
