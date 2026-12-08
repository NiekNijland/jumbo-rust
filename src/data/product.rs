use serde::Serialize;
use serde_json::{Number, Value};

use crate::error::Result;
use crate::json::{self, Object};
use crate::text;

/// Price per unit in cents (for example 100 cents per litre).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct UnitPrice {
    /// Price per unit in integer cents.
    pub price_cents: i64,
    /// The unit, for example `l`, `kg` or `pieces`.
    pub unit: Option<String>,
    /// The quantity the price applies to, as upstream wrote it.
    pub quantity: Option<String>,
}

impl UnitPrice {
    /// `None` when there is no unit price object or its price is not a whole number of cents.
    pub(crate) fn from_value(value: Option<&Value>) -> Result<Option<Self>> {
        let Some(value) = value else {
            return Ok(None);
        };
        let unit = json::object(value)?;

        Ok(
            json::cents(json::get(unit, "price")).map(|price_cents| Self {
                price_cents,
                unit: json::optional_string(json::get(unit, "unit")),
                quantity: json::optional_string(json::get(unit, "quantity")),
            }),
        )
    }
}

/// A promotion attached to a product. Multi-buy deals (`1+1 gratis`) appear as tags, the price
/// stays unchanged.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct ProductPromotion {
    /// Promotion id (a numeric string or a code).
    pub id: String,
    /// The text of each tag, in order.
    pub tags: Vec<String>,
    /// Start, ISO 8601 with offset, verbatim.
    pub starts_at: Option<String>,
    /// End, ISO 8601 with offset, verbatim.
    pub ends_at: Option<String>,
}

impl ProductPromotion {
    pub(crate) fn from_object(data: &Object) -> Result<Self> {
        Ok(Self {
            id: json::string(json::get(data, "id"))?.to_owned(),
            tags: tags(json::get(data, "tags"))?,
            starts_at: iso(data, "start")?,
            ends_at: iso(data, "end")?,
        })
    }
}

/// The `text` of each tag object, in order.
pub(crate) fn tags(value: Option<&Value>) -> Result<Vec<String>> {
    Ok(json::optional_objects(value)?
        .into_iter()
        .filter_map(|tag| json::optional_string(json::get(tag, "text")))
        .collect())
}

/// The `iso` member of a `{ iso }` section.
pub(crate) fn iso(data: &Object, key: &str) -> Result<Option<String>> {
    let section = json::section(json::get(data, key))?;

    Ok(json::optional_string(json::get(section, "iso")))
}

/// The fields search cards, batch results and product detail have in common.
struct Common {
    sku: String,
    title: String,
    subtitle: Option<String>,
    brand: Option<String>,
    url: Option<String>,
    image_url: Option<String>,
    price_cents: Option<i64>,
    promo_price_cents: Option<i64>,
    unit_price: Option<UnitPrice>,
    available: Option<bool>,
    availability_reason: Option<String>,
    promotions: Vec<ProductPromotion>,
    weight_measure: Option<String>,
    net_content: Option<Number>,
}

impl Common {
    fn from_object(data: &Object) -> Result<Self> {
        let price = json::section(json::get(data, "price"))?;
        let availability = json::section(json::get(data, "availability"))?;

        Ok(Self {
            sku: json::string(json::get(data, "sku"))?.to_owned(),
            title: json::string(json::get(data, "title"))?.to_owned(),
            subtitle: json::optional_string(json::get(data, "subtitle")),
            brand: json::optional_string(json::get(data, "brand")),
            url: text::absolute_url(json::get(data, "link")),
            image_url: text::absolute_url(json::get(data, "image")),
            price_cents: json::cents(json::get(price, "price")),
            promo_price_cents: json::cents(json::get(price, "promoPrice")),
            unit_price: UnitPrice::from_value(json::get(price, "pricePerUnit"))?,
            available: json::optional_boolean(json::get(availability, "isAvailable")),
            availability_reason: json::optional_string(json::get(availability, "reason")),
            promotions: json::optional_objects(json::get(data, "promotions"))?
                .into_iter()
                .map(ProductPromotion::from_object)
                .collect::<Result<_>>()?,
            weight_measure: json::optional_string(json::get(data, "weightMeasure")),
            net_content: json::optional_number(json::get(data, "netContent")),
        })
    }
}

/// A product as seen in search results, category listings and batch lookups. Prices are integer
/// cents.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct ProductSummary {
    /// The product sku, for example `771364CAN`.
    pub sku: String,
    /// Product title.
    pub title: String,
    /// Subtitle, usually the pack size.
    pub subtitle: Option<String>,
    /// Brand.
    pub brand: Option<String>,
    /// Absolute product page URL.
    pub url: Option<String>,
    /// Absolute image URL.
    pub image_url: Option<String>,
    /// Price in cents.
    pub price_cents: Option<i64>,
    /// Promotional price in cents, when a promotion lowers the price.
    pub promo_price_cents: Option<i64>,
    /// Price per unit.
    pub unit_price: Option<UnitPrice>,
    /// Whether the product can be ordered.
    pub available: Option<bool>,
    /// The reason it cannot be ordered, when it cannot.
    pub availability_reason: Option<String>,
    /// Promotions on the product.
    pub promotions: Vec<ProductPromotion>,
    /// The measure of the net content (`ml`, `g`, `pieces`).
    pub weight_measure: Option<String>,
    /// The net content, in its upstream number form.
    pub net_content: Option<Number>,
}

impl ProductSummary {
    pub(crate) fn from_object(data: &Object) -> Result<Self> {
        let common = Common::from_object(data)?;

        Ok(Self {
            sku: common.sku,
            title: common.title,
            subtitle: common.subtitle,
            brand: common.brand,
            url: common.url,
            image_url: common.image_url,
            price_cents: common.price_cents,
            promo_price_cents: common.promo_price_cents,
            unit_price: common.unit_price,
            available: common.available,
            availability_reason: common.availability_reason,
            promotions: common.promotions,
            weight_measure: common.weight_measure,
            net_content: common.net_content,
        })
    }
}

/// A category a product belongs to. The id is what [`Categories::products`] needs.
///
/// [`Categories::products`]: crate::resources::Categories::products
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct ProductCategory {
    /// Category id (for example `1460967906576` or `SG8`).
    pub id: String,
    /// Category name.
    pub name: String,
    /// Path of the category page.
    pub path: Option<String>,
}

impl ProductCategory {
    fn from_object(data: &Object) -> Result<Self> {
        Ok(Self {
            id: json::string(json::get(data, "id"))?.to_owned(),
            name: json::string(json::get(data, "name"))?.to_owned(),
            path: json::optional_string(json::get(data, "path")),
        })
    }
}

/// Allergen lists as Jumbo sends them (lower case words; entries are kept verbatim, some carry
/// a leading space).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct Allergens {
    /// Allergens the product contains.
    pub contains: Vec<String>,
    /// Allergens the product may contain.
    pub may_contain: Vec<String>,
}

impl Allergens {
    fn from_value(value: Option<&Value>) -> Result<Self> {
        let allergens = json::section(value)?;

        Ok(Self {
            contains: json::optional_strings(json::get(allergens, "contains")),
            may_contain: json::optional_strings(json::get(allergens, "mayContain")),
        })
    }
}

/// The untyped nutrition table exactly as Jumbo sends it: a header row and string rows.
///
/// Units live inside the strings, the energy row is split over two rows (kJ, kCal), cells can be
/// empty or `null` and a footnote can be a one cell row.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct NutritionTable {
    /// The header cells.
    pub columns: Vec<Option<String>>,
    /// The rows; they can be shorter than the header.
    pub rows: Vec<Vec<Option<String>>>,
}

impl NutritionTable {
    /// `None` when the table is absent or is not a header list plus a list of cell lists.
    fn from_value(value: Option<&Value>) -> Option<Self> {
        let Value::Object(table) = value? else {
            return None;
        };
        let columns = cells(json::get(table, "columns")?)?;
        let rows = json::get(table, "rows")?
            .as_array()?
            .iter()
            .map(cells)
            .collect::<Option<Vec<_>>>()?;

        Some(Self { columns, rows })
    }
}

fn cells(value: &Value) -> Option<Vec<Option<String>>> {
    value
        .as_array()?
        .iter()
        .map(|cell| match cell {
            Value::Null => Some(None),
            Value::String(text) => Some(Some(text.clone())),
            _ => None,
        })
        .collect()
}

/// A product image.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct ProductImage {
    /// Absolute image URL.
    pub url: String,
    /// Image type, for example `IDShot`.
    #[serde(rename = "type")]
    pub kind: Option<String>,
}

impl ProductImage {
    /// `None` when the entry has no usable image URL.
    fn from_object(data: &Object) -> Option<Self> {
        Some(Self {
            url: text::absolute_url(json::get(data, "image"))?,
            kind: json::optional_string(json::get(data, "type")),
        })
    }
}

/// The manufacturer of a product.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct Manufacturer {
    /// Postal address.
    pub address: Option<String>,
    /// Phone number.
    pub phone: Option<String>,
    /// Website.
    pub website: Option<String>,
}

impl Manufacturer {
    fn from_value(value: Option<&Value>) -> Result<Option<Self>> {
        let Some(value) = value else {
            return Ok(None);
        };
        let manufacturer = json::object(value)?;

        Ok(Some(Self {
            address: json::optional_string(json::get(manufacturer, "address")),
            phone: json::optional_string(json::get(manufacturer, "phone")),
            website: json::optional_string(json::get(manufacturer, "website")),
        }))
    }
}

/// How many units can be ordered at once. The numbers keep their upstream form (`99.0` stays
/// `99.0`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct QuantityLimits {
    /// Minimum amount.
    pub min: Option<Number>,
    /// Maximum amount.
    pub max: Option<Number>,
    /// Step between amounts.
    pub step: Option<Number>,
    /// Default amount.
    pub default: Option<Number>,
}

impl QuantityLimits {
    fn from_value(value: Option<&Value>) -> Result<Option<Self>> {
        let Some(value) = value else {
            return Ok(None);
        };
        let quantity = json::object(value)?;

        Ok(Some(Self {
            min: json::optional_number(json::get(quantity, "minAmount")),
            max: json::optional_number(json::get(quantity, "maxAmount")),
            step: json::optional_number(json::get(quantity, "stepAmount")),
            default: json::optional_number(json::get(quantity, "defaultAmount")),
        }))
    }
}

/// Product detail: the summary fields plus EAN, categories, ingredients, allergens and more.
///
/// Prices are integer cents. The nutrition table is Jumbo's untyped string table (there is no
/// parsed view).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct Product {
    /// The product sku, for example `771364CAN`.
    pub sku: String,
    /// Product title.
    pub title: String,
    /// Subtitle, usually the pack size.
    pub subtitle: Option<String>,
    /// Brand.
    pub brand: Option<String>,
    /// Absolute product page URL.
    pub url: Option<String>,
    /// Absolute image URL.
    pub image_url: Option<String>,
    /// Price in cents.
    pub price_cents: Option<i64>,
    /// Promotional price in cents, when a promotion lowers the price.
    pub promo_price_cents: Option<i64>,
    /// Price per unit.
    pub unit_price: Option<UnitPrice>,
    /// Whether the product can be ordered.
    pub available: Option<bool>,
    /// The reason it cannot be ordered, when it cannot.
    pub availability_reason: Option<String>,
    /// Promotions on the product.
    pub promotions: Vec<ProductPromotion>,
    /// The measure of the net content (`ml`, `g`, `pieces`).
    pub weight_measure: Option<String>,
    /// The net content, in its upstream number form.
    pub net_content: Option<Number>,
    /// The GTIN (EAN-13).
    pub ean: Option<String>,
    /// The categories the product belongs to.
    pub categories: Vec<ProductCategory>,
    /// The name of the root category.
    pub root_category: Option<String>,
    /// Ingredients as sent (allergens are capitalised inside the text).
    pub ingredients: Vec<String>,
    /// Allergens.
    pub allergens: Allergens,
    /// Storage instructions.
    pub storage: Option<String>,
    /// The nutrition table, `None` when absent or unusable.
    pub nutrition: Option<NutritionTable>,
    /// The Nutri-Score value, `None` for most products.
    pub nutri_score: Option<String>,
    /// Product images.
    pub images: Vec<ProductImage>,
    /// The manufacturer.
    pub manufacturer: Option<Manufacturer>,
    /// Order quantity limits.
    pub quantity: Option<QuantityLimits>,
}

impl Product {
    pub(crate) fn from_object(data: &Object) -> Result<Self> {
        let common = Common::from_object(data)?;
        let nutri_score = json::section(json::get(data, "nutriScore"))?;

        Ok(Self {
            sku: common.sku,
            title: common.title,
            subtitle: common.subtitle,
            brand: common.brand,
            url: common.url,
            image_url: common.image_url,
            price_cents: common.price_cents,
            promo_price_cents: common.promo_price_cents,
            unit_price: common.unit_price,
            available: common.available,
            availability_reason: common.availability_reason,
            promotions: common.promotions,
            weight_measure: common.weight_measure,
            net_content: common.net_content,
            ean: json::optional_string(json::get(data, "ean")),
            categories: json::optional_objects(json::get(data, "categories"))?
                .into_iter()
                .map(ProductCategory::from_object)
                .collect::<Result<_>>()?,
            root_category: json::optional_string(json::get(data, "rootCategory")),
            ingredients: json::optional_strings(json::get(data, "ingredients")),
            allergens: Allergens::from_value(json::get(data, "productAllergens"))?,
            storage: json::optional_string(json::get(data, "storage")),
            nutrition: NutritionTable::from_value(json::get(data, "nutritionsTable")),
            nutri_score: json::optional_string(json::get(nutri_score, "value")),
            images: json::optional_objects(json::get(data, "images"))?
                .into_iter()
                .filter_map(ProductImage::from_object)
                .collect(),
            manufacturer: Manufacturer::from_value(json::get(data, "manufacturer"))?,
            quantity: QuantityLimits::from_value(json::get(data, "quantityDetails"))?,
        })
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{NutritionTable, UnitPrice};

    #[test]
    fn an_unusable_nutrition_table_is_none() {
        for table in [
            json!("table"),
            json!({"columns": ["a"]}),
            json!({"columns": {"a": "b"}, "rows": []}),
            json!({"columns": ["a", 1], "rows": []}),
            json!({"columns": ["a"], "rows": {"x": ["a"]}}),
            json!({"columns": ["a"], "rows": "x"}),
            json!({"columns": ["a"], "rows": [{"k": "v"}]}),
            json!({"columns": ["a"], "rows": [["v", 2]]}),
            json!([]),
            json!([1]),
            json!({"columns": null, "rows": []}),
        ] {
            assert!(
                NutritionTable::from_value(Some(&table)).is_none(),
                "{table}"
            );
        }
        assert!(NutritionTable::from_value(None).is_none());
    }

    #[test]
    fn a_nutrition_table_keeps_nulls_empty_cells_and_ragged_rows() {
        let table = NutritionTable::from_value(Some(
            &json!({"columns": ["Voedingswaarden", null], "rows": [["Energie", "", null], ["Vet"]]}),
        ))
        .unwrap();

        assert_eq!(table.columns, [Some("Voedingswaarden".to_owned()), None]);
        assert_eq!(
            table.rows,
            [
                vec![Some("Energie".to_owned()), Some(String::new()), None],
                vec![Some("Vet".to_owned())]
            ]
        );
    }

    #[test]
    fn a_unit_price_needs_a_whole_non_negative_price() {
        let unit = |value: serde_json::Value| UnitPrice::from_value(Some(&value)).unwrap();

        assert_eq!(
            unit(json!({"price": 100, "unit": "l"}))
                .unwrap()
                .price_cents,
            100
        );
        assert!(unit(json!({"unit": "l"})).is_none());
        assert!(unit(json!({"price": -1})).is_none());
        assert!(unit(json!({"price": 1.5})).is_none());
        assert!(UnitPrice::from_value(Some(&json!("x"))).is_err());
        assert!(UnitPrice::from_value(None).unwrap().is_none());
    }
}
