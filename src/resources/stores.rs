use std::fmt;
use std::sync::Arc;

use serde_json::json;

use super::entity;
use crate::data::{Store, StorePage};
use crate::documents;
use crate::error::Result;
use crate::http::HttpClient;
use crate::input;
use crate::json;
use crate::support::{Clock, amsterdam};
use crate::text;

/// Stores near a point and store detail.
///
/// ```no_run
/// use jumbo::Jumbo;
///
/// # async fn run() -> Result<(), jumbo::Error> {
/// let jumbo = Jumbo::new()?;
/// let page = jumbo.stores().near(52.0919, 5.1229, 0).await?;
///
/// println!("{} stores", page.total_count);
/// # Ok(())
/// # }
/// ```
#[derive(Clone)]
pub struct Stores {
    http: Arc<HttpClient>,
    clock: Arc<dyn Clock>,
}

impl fmt::Debug for Stores {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Stores").finish_non_exhaustive()
    }
}

impl Stores {
    pub(crate) const fn new(http: Arc<HttpClient>, clock: Arc<dyn Clock>) -> Self {
        Self { http, clock }
    }

    /// One page (page 0 to 50, ten stores) of the stores nearest to a coordinate, nearest first.
    ///
    /// # Errors
    ///
    /// Returns `invalid_argument` for a coordinate out of range or a page outside 0 to 50.
    pub async fn near(&self, latitude: f64, longitude: f64, page: u32) -> Result<StorePage> {
        let search = json!({
            "latitude": text::coordinate(input::latitude(latitude)?),
            "longitude": text::coordinate(input::longitude(longitude)?),
            "page": input::page(page)?,
        });
        let data = self
            .http
            .query(documents::STORES_BY_COORDINATES, json!({"input": search}))
            .await?;

        StorePage::from_object(
            json::required(data.get("storesByCoordinates"))?,
            page,
            self.today(),
        )
    }

    /// Store detail by id (digits, for example `4735`).
    ///
    /// # Errors
    ///
    /// Returns `invalid_argument` for a malformed id and `not_found` for an unknown store.
    pub async fn get(&self, store_id: &str) -> Result<Store> {
        let store_id = input::store_id(store_id)?;
        let data = self
            .http
            .query(documents::STORE, json!({"storeId": store_id}))
            .await?;

        Store::from_object(entity(&data, "storeV2", "Store not found.")?, self.today())
    }

    fn today(&self) -> time::Date {
        amsterdam::date_at(self.clock.now())
    }
}
