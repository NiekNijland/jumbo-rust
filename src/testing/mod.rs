//! Test doubles and factories for code that depends on this crate.
//!
//! Available with the `testing` cargo feature. [`FakeJumbo`] wires a real [`Jumbo`] client to a
//! scripted transport (routed by GraphQL operation name) and a clock that records sleeps, so the
//! whole request pipeline (validation, retries, spacing, error mapping, parsing) runs without
//! the network and without sleeping.
//!
//! [`Jumbo`]: crate::Jumbo

mod factories;
mod fake_clock;
mod fake_jumbo;
mod fake_transport;

pub use factories::{ProductFactory, PromotionFactory, RecipeFactory, StoreFactory};
pub use fake_clock::FakeClock;
pub use fake_jumbo::{
    CATEGORIES_TREE, FakeJumbo, PRODUCT, PRODUCTS, PROMOTION, PROMOTION_TAB, RECIPE,
    SEARCH_PRODUCTS, SEARCH_RECIPES, SEARCH_SUGGESTIONS, START_TIME, STORE, STORES_BY_COORDINATES,
};
pub use fake_transport::FakeTransport;
