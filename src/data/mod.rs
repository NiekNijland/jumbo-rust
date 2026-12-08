//! Typed, read-only values returned by the client.
//!
//! All of them serialise to JSON with camelCase keys in declaration order; `None` is `null`,
//! empty lists stay `[]` and numbers keep their upstream form. Prices are integer cents.

mod category;
mod product;
mod promotion;
mod recipe;
mod search;
mod store;

pub use category::CategoryNode;
pub use product::{
    Allergens, Manufacturer, NutritionTable, Product, ProductCategory, ProductImage,
    ProductPromotion, ProductSummary, QuantityLimits, UnitPrice,
};
pub use promotion::{Promotion, PromotionPeriod, PromotionSummary};
pub use recipe::{Recipe, RecipeIngredient, RecipePage, RecipeProduct, RecipeSummary};
pub use search::{DEFAULT_SEARCH_LIMIT, ProductPage, SearchOptions, Sort, Suggestion};
pub use store::{
    DayHours, OpeningHours, Store, StoreException, StoreFacilities, StorePage, WEEKDAYS,
};
