use std::fmt;
use std::sync::Arc;

use serde_json::json;

use super::entity;
use crate::data::{Promotion, PromotionPeriod};
use crate::documents;
use crate::error::Result;
use crate::http::HttpClient;
use crate::input;
use crate::json;

/// The current promotions and promotion detail.
///
/// ```no_run
/// use jumbo::Jumbo;
///
/// # async fn run() -> Result<(), jumbo::Error> {
/// let jumbo = Jumbo::new()?;
/// let periods = jumbo.promotions().current().await?;
///
/// println!("{} promotion periods", periods.len());
/// # Ok(())
/// # }
/// ```
#[derive(Clone)]
pub struct Promotions {
    http: Arc<HttpClient>,
}

impl fmt::Debug for Promotions {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Promotions").finish_non_exhaustive()
    }
}

impl Promotions {
    pub(crate) const fn new(http: Arc<HttpClient>) -> Self {
        Self { http }
    }

    /// The promotion periods of the `actieprijs` tab with their promotions.
    ///
    /// # Errors
    ///
    /// Returns [`Error`](crate::Error) when the request fails or the response is malformed.
    pub async fn current(&self) -> Result<Vec<PromotionPeriod>> {
        let data = self
            .http
            .query(documents::PROMOTION_TAB, json!({"id": "actieprijs"}))
            .await?;
        let tab = json::required(data.get("promotionTab"))?;

        json::optional_objects(json::get(tab, "runtimes"))?
            .into_iter()
            .map(PromotionPeriod::from_object)
            .collect()
    }

    /// Promotion detail by id (a numeric string or a code such as `wa45_spellen`).
    ///
    /// # Errors
    ///
    /// Returns `invalid_argument` for a malformed id and `not_found` for an unknown promotion.
    pub async fn get(&self, id: &str) -> Result<Promotion> {
        let id = input::promotion_id(id)?;
        let data = self
            .http
            .query(documents::PROMOTION, json!({"id": id}))
            .await?;

        Promotion::from_object(entity(&data, "promotion", "Promotion not found.")?)
    }
}
