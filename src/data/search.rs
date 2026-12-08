use std::collections::BTreeSet;

use serde::Serialize;
use serde_json::{Value, json};

use super::ProductSummary;
use crate::error::Result;
use crate::input;
use crate::json::{self, Object};

/// The default page size of a product search.
pub const DEFAULT_SEARCH_LIMIT: u32 = 25;

/// The most products a search page may ask for.
pub(crate) const MAX_LIMIT: u32 = 100;

/// A page of products. The page size is soft: a page can hold more or fewer products than asked
/// for, and products repeated by sponsored slots are listed once.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct ProductPage {
    /// The products of this page.
    pub products: Vec<ProductSummary>,
    /// The total number of matches upstream reports.
    pub count: u64,
    /// The offset of this page.
    pub offset: u64,
    /// The requested page size.
    pub limit: u32,
    /// Whether more products follow: `offset` plus the products of this page is below `count`.
    pub has_next_page: bool,
}

impl ProductPage {
    pub(crate) fn from_object(
        search: &Object,
        requested_offset: u64,
        requested_limit: u32,
    ) -> Result<Self> {
        let mut seen = BTreeSet::new();
        let mut products = Vec::new();
        for product in json::optional_objects(json::get(search, "products"))? {
            let summary = ProductSummary::from_object(product)?;
            if seen.insert(summary.sku.clone()) {
                products.push(summary);
            }
        }
        let count = json::unsigned(json::get(search, "count"))?;
        let offset =
            json::optional_unsigned(json::get(search, "start")).unwrap_or(requested_offset);
        let returned = u64::try_from(products.len()).unwrap_or(u64::MAX);

        Ok(Self {
            has_next_page: offset.saturating_add(returned) < count,
            products,
            count,
            offset,
            limit: requested_limit,
        })
    }
}

/// A search suggestion.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct Suggestion {
    /// The query to search for.
    pub query: String,
    /// The text to show.
    pub display_text: Option<String>,
}

impl Suggestion {
    pub(crate) fn from_object(data: &Object) -> Result<Self> {
        Ok(Self {
            query: json::string(json::get(data, "query"))?.to_owned(),
            display_text: json::optional_string(json::get(data, "displayText")),
        })
    }
}

/// How search results are ordered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Sort {
    /// Cheapest first.
    PriceAsc,
    /// Most expensive first.
    PriceDesc,
    /// Cheapest per unit first.
    PricePerUnitAsc,
    /// Jumbo's ranking A.
    RankA,
    /// Jumbo's ranking B.
    RankB,
}

impl Sort {
    /// The lower case name of the sort, for example `price_asc`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::PriceAsc => "price_asc",
            Self::PriceDesc => "price_desc",
            Self::PricePerUnitAsc => "price_per_unit_asc",
            Self::RankA => "rank_a",
            Self::RankB => "rank_b",
        }
    }

    /// The value Jumbo expects, for example `PRICE_ASC`.
    #[must_use]
    pub const fn upstream(self) -> &'static str {
        match self {
            Self::PriceAsc => "PRICE_ASC",
            Self::PriceDesc => "PRICE_DESC",
            Self::PricePerUnitAsc => "PRICE_PER_WEIGHT_MEASURE_ASC",
            Self::RankA => "RANK_A",
            Self::RankB => "RANK_B",
        }
    }
}

/// A keyword search: terms (1 to 200 characters after trimming), an offset, a page size of 1 to
/// 100 (default 25), an optional sort and an optional promotions only filter.
///
/// ```
/// use jumbo::{SearchOptions, Sort};
///
/// # fn run() -> Result<(), jumbo::Error> {
/// let options = SearchOptions::new("melk")?
///     .with_limit(10)?
///     .with_sort(Sort::PriceAsc)
///     .with_only_promotions(true);
///
/// assert_eq!(options.limit(), 10);
/// # Ok(())
/// # }
/// # run().unwrap();
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchOptions {
    query: String,
    offset: u64,
    limit: u32,
    sort: Option<Sort>,
    only_promotions: bool,
}

impl SearchOptions {
    /// Starts a search with offset 0 and a page size of 25.
    ///
    /// # Errors
    ///
    /// Returns `invalid_argument` when the terms are blank or longer than 200 characters.
    pub fn new(query: &str) -> Result<Self> {
        Ok(Self {
            query: input::terms(query)?,
            offset: 0,
            limit: DEFAULT_SEARCH_LIMIT,
            sort: None,
            only_promotions: false,
        })
    }

    /// Sets the offset of the first product.
    #[must_use]
    pub const fn with_offset(mut self, offset: u64) -> Self {
        self.offset = offset;
        self
    }

    /// Sets the page size (1 to 100).
    ///
    /// # Errors
    ///
    /// Returns `invalid_argument` when the limit is outside 1 to 100.
    pub fn with_limit(mut self, limit: u32) -> Result<Self> {
        self.limit = input::limit(limit, MAX_LIMIT)?;

        Ok(self)
    }

    /// Sets the sort order.
    #[must_use]
    pub const fn with_sort(mut self, sort: Sort) -> Self {
        self.sort = Some(sort);
        self
    }

    /// Restricts the search to products on promotion.
    #[must_use]
    pub const fn with_only_promotions(mut self, only_promotions: bool) -> Self {
        self.only_promotions = only_promotions;
        self
    }

    /// The trimmed search terms.
    #[must_use]
    pub fn query(&self) -> &str {
        &self.query
    }

    /// The offset of the first product.
    #[must_use]
    pub const fn offset(&self) -> u64 {
        self.offset
    }

    /// The page size.
    #[must_use]
    pub const fn limit(&self) -> u32 {
        self.limit
    }

    /// The sort order, if any.
    #[must_use]
    pub const fn sort(&self) -> Option<Sort> {
        self.sort
    }

    /// Whether only products on promotion are searched.
    #[must_use]
    pub const fn only_promotions(&self) -> bool {
        self.only_promotions
    }

    /// The `input` variable of the search document, keys in this order: `searchType`,
    /// `searchTerms`, `offSet`, `limit`, `sort`, `filters`. Unused optional keys are omitted.
    #[must_use]
    pub fn input(&self) -> Value {
        let mut input = json!({
            "searchType": "keyword",
            "searchTerms": self.query,
            "offSet": self.offset,
            "limit": self.limit,
        });

        if let (Some(sort), Some(map)) = (self.sort, input.as_object_mut()) {
            map.insert("sort".to_owned(), json!(sort.upstream()));
        }
        if let (true, Some(map)) = (self.only_promotions, input.as_object_mut()) {
            map.insert(
                "filters".to_owned(),
                json!({"key": "Aanbiedingen", "values": ["Aanbiedingen"]}),
            );
        }

        input
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{ProductPage, SearchOptions, Sort};
    use crate::json::Object;

    fn object(value: serde_json::Value) -> Object {
        serde_json::from_value(value).unwrap()
    }

    fn product(sku: &str) -> serde_json::Value {
        json!({"sku": sku, "title": "T"})
    }

    #[test]
    fn the_input_keeps_its_key_order_and_omits_unused_keys() {
        let plain = SearchOptions::new("  melk ").unwrap();
        assert_eq!(
            plain.input().to_string(),
            r#"{"searchType":"keyword","searchTerms":"melk","offSet":0,"limit":25}"#
        );

        let full = plain
            .with_offset(5)
            .with_limit(100)
            .unwrap()
            .with_sort(Sort::PricePerUnitAsc)
            .with_only_promotions(true);
        assert_eq!(
            full.input().to_string(),
            concat!(
                r#"{"searchType":"keyword","searchTerms":"melk","offSet":5,"limit":100,"#,
                r#""sort":"PRICE_PER_WEIGHT_MEASURE_ASC","#,
                r#""filters":{"key":"Aanbiedingen","values":["Aanbiedingen"]}}"#
            )
        );
        assert_eq!(full.sort(), Some(Sort::PricePerUnitAsc));
        assert!(full.only_promotions());
        assert_eq!(
            (full.query(), full.offset(), full.limit()),
            ("melk", 5, 100)
        );
    }

    #[test]
    fn it_validates_terms_and_limit() {
        assert!(SearchOptions::new("   ").is_err());
        assert!(SearchOptions::new(&"a".repeat(201)).is_err());
        assert!(SearchOptions::new(&"a".repeat(200)).is_ok());
        let options = SearchOptions::new("a").unwrap();
        assert!(options.clone().with_limit(0).is_err());
        assert!(options.clone().with_limit(101).is_err());
        assert!(options.with_limit(1).is_ok());
    }

    #[test]
    fn sorts_have_both_names() {
        let all = [
            (Sort::PriceAsc, "price_asc", "PRICE_ASC"),
            (Sort::PriceDesc, "price_desc", "PRICE_DESC"),
            (
                Sort::PricePerUnitAsc,
                "price_per_unit_asc",
                "PRICE_PER_WEIGHT_MEASURE_ASC",
            ),
            (Sort::RankA, "rank_a", "RANK_A"),
            (Sort::RankB, "rank_b", "RANK_B"),
        ];
        for (sort, name, upstream) in all {
            assert_eq!((sort.as_str(), sort.upstream()), (name, upstream));
        }
    }

    #[test]
    fn a_page_dedupes_by_sku_and_computes_has_next_page() {
        let page = ProductPage::from_object(
            &object(json!({"count": 5, "start": 0, "products": [product("A"), product("B"), product("A")]})),
            0,
            3,
        )
        .unwrap();

        assert_eq!(page.products.len(), 2);
        assert!(page.has_next_page);
        assert_eq!((page.count, page.offset, page.limit), (5, 0, 3));

        let last = ProductPage::from_object(
            &object(json!({"count": 2, "products": [product("A"), product("B")]})),
            0,
            3,
        )
        .unwrap();
        assert!(!last.has_next_page);
    }

    #[test]
    fn a_page_falls_back_to_the_requested_offset_and_needs_a_count() {
        let page =
            ProductPage::from_object(&object(json!({"count": 0, "start": -4})), 7, 3).unwrap();
        assert_eq!(page.offset, 7);
        let page =
            ProductPage::from_object(&object(json!({"count": 0, "start": "12"})), 7, 3).unwrap();
        assert_eq!(page.offset, 12);

        assert!(ProductPage::from_object(&object(json!({"products": []})), 0, 3).is_err());
        assert!(ProductPage::from_object(&object(json!({"count": 1.5})), 0, 3).is_err());
        assert!(
            ProductPage::from_object(&object(json!({"count": 1, "products": {"a": 1}})), 0, 3)
                .is_err()
        );
        assert!(
            ProductPage::from_object(
                &object(json!({"count": 1, "products": [{"title": "x"}]})),
                0,
                3
            )
            .is_err()
        );
    }
}
