use std::fmt;
use std::sync::Arc;

use serde_json::{Value, json};

use super::{FakeClock, FakeTransport};
use crate::Jumbo;
use crate::config::Config;
use crate::error::Result;
use crate::support::{HttpRequest, HttpResponse};

/// The operation name of the product search (also used by category products).
pub const SEARCH_PRODUCTS: &str = "SdkSearchProducts";
/// The operation name of the search suggestions.
pub const SEARCH_SUGGESTIONS: &str = "SdkSearchSuggestions";
/// The operation name of the product detail.
pub const PRODUCT: &str = "SdkProduct";
/// The operation name of the batch product lookup.
pub const PRODUCTS: &str = "SdkProducts";
/// The operation name of the category tree.
pub const CATEGORIES_TREE: &str = "SdkCategoriesTree";
/// The operation name of the promotion tab.
pub const PROMOTION_TAB: &str = "SdkPromotionTab";
/// The operation name of the promotion detail.
pub const PROMOTION: &str = "SdkPromotion";
/// The operation name of the stores near a coordinate.
pub const STORES_BY_COORDINATES: &str = "SdkStoresByCoordinates";
/// The operation name of the store detail.
pub const STORE: &str = "SdkStore";
/// The operation name of the recipe search.
pub const SEARCH_RECIPES: &str = "SdkSearchRecipes";
/// The operation name of the recipe detail.
pub const RECIPE: &str = "SdkRecipe";

/// The unix time (2027-01-15 08:00:00 UTC) a [`FakeJumbo`] clock starts at.
pub const START_TIME: u64 = 1_800_000_000;

/// A real [`Jumbo`] client wired to a scripted transport and a clock that records sleeps.
///
/// ```
/// use jumbo::testing::{FakeJumbo, ProductFactory};
///
/// # #[tokio::main(flavor = "current_thread")]
/// # async fn main() -> Result<(), jumbo::Error> {
/// let fake = FakeJumbo::new();
/// fake.seed_product(Some(&ProductFactory::detail("771364CAN", "Jumbo Halfvolle Melk 2 L", 199)));
///
/// let product = fake.client().products().get("771364CAN").await?;
///
/// assert_eq!(product.price_cents, Some(199));
/// assert_eq!(fake.transport().request_count(), 1);
/// # Ok(())
/// # }
/// ```
pub struct FakeJumbo {
    client: Jumbo,
    transport: Arc<FakeTransport>,
    clock: Arc<FakeClock>,
}

impl fmt::Debug for FakeJumbo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FakeJumbo").finish_non_exhaustive()
    }
}

impl Default for FakeJumbo {
    fn default() -> Self {
        Self::new()
    }
}

impl FakeJumbo {
    /// Creates a client with the default configuration, an empty transport and a clock at
    /// [`START_TIME`].
    ///
    /// # Panics
    ///
    /// Never in practice: the default configuration is valid.
    #[must_use]
    #[expect(
        clippy::expect_used,
        reason = "the default configuration is always valid, so building cannot fail"
    )]
    pub fn new() -> Self {
        Self::at(START_TIME, Config::new()).expect("the default configuration is valid")
    }

    /// Creates a client with a custom configuration.
    ///
    /// # Errors
    ///
    /// Returns `configuration` when the configuration is invalid.
    pub fn with_config(config: Config) -> Result<Self> {
        Self::at(START_TIME, config)
    }

    /// Creates a client with a custom configuration and a clock at the given unix time.
    ///
    /// # Errors
    ///
    /// Returns `configuration` when the configuration is invalid.
    pub fn at(now: u64, config: Config) -> Result<Self> {
        let transport = Arc::new(FakeTransport::new());
        let clock = Arc::new(FakeClock::starting_at(now));
        let client = Jumbo::builder()
            .config(config)
            .transport(Arc::<FakeTransport>::clone(&transport))
            .clock(Arc::<FakeClock>::clone(&clock))
            .build()?;

        Ok(Self {
            client,
            transport,
            clock,
        })
    }

    /// The client.
    #[must_use]
    pub const fn client(&self) -> &Jumbo {
        &self.client
    }

    /// The scripted transport.
    #[must_use]
    pub fn transport(&self) -> &FakeTransport {
        &self.transport
    }

    /// The clock that records sleeps.
    #[must_use]
    pub fn clock(&self) -> &FakeClock {
        &self.clock
    }

    /// All requests sent through the transport.
    #[must_use]
    pub fn requests(&self) -> Vec<HttpRequest> {
        self.transport.requests()
    }

    /// Queues `{"data": {field: value}}` for an operation.
    pub fn respond(&self, operation: &str, field: &str, value: &Value) {
        self.transport.on(
            operation,
            HttpResponse::json(200, &json!({"data": {field: value}})),
        );
    }

    /// Queues a search page. `count` defaults to the number of products.
    pub fn seed_search(&self, products: &[Value], count: Option<u64>, start: u64) {
        self.respond(
            SEARCH_PRODUCTS,
            "searchProducts",
            &json!({
                "count": count.unwrap_or_else(|| u64::try_from(products.len()).unwrap_or(0)),
                "start": start,
                "products": products,
            }),
        );
    }

    /// Queues search suggestions for the given queries.
    pub fn seed_suggestions(&self, queries: &[&str]) {
        let keywords: Vec<Value> = queries
            .iter()
            .map(|query| json!({"query": query, "displayText": query}))
            .collect();

        self.respond(
            SEARCH_SUGGESTIONS,
            "searchSuggestions",
            &json!({"keywords": keywords}),
        );
    }

    /// Queues a product detail; `None` is the `null` of an unknown sku.
    pub fn seed_product(&self, product: Option<&Value>) {
        self.respond(PRODUCT, "product", product.unwrap_or(&Value::Null));
    }

    /// Queues a batch product lookup.
    pub fn seed_products(&self, products: &[Value]) {
        self.respond(PRODUCTS, "products", &json!(products));
    }

    /// Queues a category tree.
    pub fn seed_categories(&self, nodes: &[Value]) {
        self.respond(CATEGORIES_TREE, "categoriesTree", &json!(nodes));
    }

    /// Queues the promotion tab with the given runtimes.
    pub fn seed_promotion_tab(&self, runtimes: &[Value]) {
        self.respond(
            PROMOTION_TAB,
            "promotionTab",
            &json!({"id": "actieprijs", "runtimes": runtimes}),
        );
    }

    /// Queues a promotion detail; `None` is the `null` of an unknown promotion.
    pub fn seed_promotion(&self, promotion: Option<&Value>) {
        self.respond(PROMOTION, "promotion", promotion.unwrap_or(&Value::Null));
    }

    /// Queues a page of stores. `total_count` defaults to the number of stores.
    pub fn seed_stores(
        &self,
        stores: &[Value],
        total_count: Option<u64>,
        total_pages: u64,
        page: u64,
    ) {
        self.respond(
            STORES_BY_COORDINATES,
            "storesByCoordinates",
            &json!({
                "totalCount": total_count.unwrap_or_else(|| u64::try_from(stores.len()).unwrap_or(0)),
                "totalPages": total_pages,
                "page": page,
                "stores": stores,
            }),
        );
    }

    /// Queues a store detail; `None` is the `null` of an unknown store.
    pub fn seed_store(&self, store: Option<&Value>) {
        self.respond(STORE, "storeV2", store.unwrap_or(&Value::Null));
    }

    /// Queues a page of recipes. `count` defaults to the number of recipes.
    pub fn seed_recipes(&self, recipes: &[Value], count: Option<u64>, start: u64) {
        self.respond(
            SEARCH_RECIPES,
            "searchRecipes",
            &json!({
                "count": count.unwrap_or_else(|| u64::try_from(recipes.len()).unwrap_or(0)),
                "start": start,
                "items": recipes,
            }),
        );
    }

    /// Queues a recipe detail; `None` is the `null` of an unknown recipe.
    pub fn seed_recipe(&self, recipe: Option<&Value>) {
        self.respond(RECIPE, "recipe", recipe.unwrap_or(&Value::Null));
    }

    /// Queues a GraphQL level error with an extension code. The upstream message is a
    /// placeholder that must never reach callers.
    pub fn seed_graphql_error(&self, operation: &str, code: &str) {
        self.transport.on(
            operation,
            HttpResponse::json(
                200,
                &json!({
                    "data": null,
                    "errors": [{
                        "message": "internal detail that never reaches callers",
                        "extensions": {"code": code},
                    }],
                }),
            ),
        );
    }
}
