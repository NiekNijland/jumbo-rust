//! Offline test suite: every module drives the crate through the fake transport and clock.
#![cfg(test)]
#![cfg(feature = "testing")]

#[path = "suite/categories_promotions.rs"]
mod categories_promotions;
#[path = "suite/common.rs"]
mod common;
#[path = "suite/config.rs"]
mod config;
#[path = "suite/documents.rs"]
mod documents;
#[path = "suite/fakes.rs"]
mod fakes;
#[path = "suite/golden.rs"]
mod golden;
#[path = "suite/http.rs"]
mod http;
#[path = "suite/products.rs"]
mod products;
#[path = "suite/redaction.rs"]
mod redaction;
#[path = "suite/stores_recipes.rs"]
mod stores_recipes;
#[path = "suite/transport.rs"]
mod transport;
