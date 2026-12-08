//! The accessors of the client: one per resource.

mod categories;
mod products;
mod promotions;
mod recipes;
mod stores;

use serde_json::Value;

/// The usual depth of [`Categories::tree`].
pub const DEFAULT_TREE_DEPTH: u32 = 2;

/// The usual page size of [`Categories::products`].
pub const DEFAULT_CATEGORY_LIMIT: u32 = 25;

/// The usual page size of [`Recipes::search`].
pub const DEFAULT_RECIPE_LIMIT: u32 = 10;

/// The usual `max_pages` of [`Products::iterate`].
pub const DEFAULT_ITERATE_PAGES: u32 = 5;

pub use categories::Categories;
pub use products::{MAX_ITERATE_PAGES, ProductIter, Products};
pub use promotions::Promotions;
pub use recipes::Recipes;
pub use stores::Stores;

use crate::error::{Error, Result};
use crate::json::{self, Object};

/// The object under a single entity key of `data`. A missing key is a malformed response, a
/// `null` value is `not_found` with the given message.
fn entity<'a>(data: &'a Object, key: &str, not_found: &str) -> Result<&'a Object> {
    match data.get(key) {
        None => Err(Error::malformed()),
        Some(Value::Null) => Err(Error::not_found(not_found, None)),
        Some(value) => json::object(value),
    }
}
