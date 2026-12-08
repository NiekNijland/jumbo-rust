//! Unofficial, anonymous, read-only async client for Jumbo Supermarkten (`www.jumbo.com`).
//!
//! **For personal use only.** Jumbo's terms restrict automated access. This crate is not
//! affiliated with Jumbo, it is built for low volume personal lookups and it does not evade
//! anything: a block (HTTP 403, a challenge page) is reported, never bypassed, and there is no
//! login, no basket, no list and no checkout.
//!
//! It reads product search and detail, search suggestions, the category tree, promotions, stores
//! and recipes through Jumbo's own GraphQL endpoint with eleven fixed documents.
//!
//! ```no_run
//! use jumbo::{Jumbo, SearchOptions};
//!
//! # async fn run() -> Result<(), jumbo::Error> {
//! let jumbo = Jumbo::new()?;
//!
//! let page = jumbo.products().search(&SearchOptions::new("melk")?).await?;
//! println!("{} matches", page.count);
//!
//! let product = jumbo.products().get("771364CAN").await?;
//! println!("{}: {:?} cents", product.title, product.price_cents);
//!
//! let stores = jumbo.stores().near(52.0919, 5.1229, 0).await?;
//! println!("{} stores", stores.total_count);
//! # Ok(())
//! # }
//! ```
//!
//! Enable the `testing` feature for `testing::FakeJumbo`, fakes and factories.

mod client;
mod config;
pub mod data;
pub mod documents;
mod error;
mod http;
mod input;
mod json;
pub mod resources;
pub mod support;
#[cfg(feature = "testing")]
pub mod testing;
mod text;

pub use client::{Jumbo, JumboBuilder};
pub use config::{Config, DEFAULT_CLIENT_NAME, DEFAULT_CLIENT_VERSION, DEFAULT_USER_AGENT};
pub use data::{
    Allergens, CategoryNode, DEFAULT_SEARCH_LIMIT, DayHours, Manufacturer, NutritionTable,
    OpeningHours, Product, ProductCategory, ProductImage, ProductPage, ProductPromotion,
    ProductSummary, Promotion, PromotionPeriod, PromotionSummary, QuantityLimits, Recipe,
    RecipeIngredient, RecipePage, RecipeProduct, RecipeSummary, SearchOptions, Sort, Store,
    StoreException, StoreFacilities, StorePage, Suggestion, UnitPrice, WEEKDAYS,
};
pub use error::{Error, Reason, Result};
pub use json::to_canonical_json;
pub use resources::{
    Categories, DEFAULT_CATEGORY_LIMIT, DEFAULT_ITERATE_PAGES, DEFAULT_RECIPE_LIMIT,
    DEFAULT_TREE_DEPTH, MAX_ITERATE_PAGES, ProductIter, Products, Promotions, Recipes, Stores,
};
