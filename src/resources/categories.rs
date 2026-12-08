use std::fmt;
use std::sync::Arc;

use serde_json::{Value, json};

use crate::data::{CategoryNode, ProductPage};
use crate::documents;
use crate::error::{Error, Result};
use crate::http::HttpClient;
use crate::input;
use crate::json;

const MAX_LIMIT: u32 = 100;

/// The category tree and the products of a category.
///
/// ```no_run
/// use jumbo::Jumbo;
///
/// # async fn run() -> Result<(), jumbo::Error> {
/// let jumbo = Jumbo::new()?;
/// let tree = jumbo.categories().tree(2).await?;
///
/// println!("{} top level categories", tree.len());
/// # Ok(())
/// # }
/// ```
#[derive(Clone)]
pub struct Categories {
    http: Arc<HttpClient>,
}

impl fmt::Debug for Categories {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Categories").finish_non_exhaustive()
    }
}

impl Categories {
    pub(crate) const fn new(http: Arc<HttpClient>) -> Self {
        Self { http }
    }

    /// The category tree, `depth` 1 to 4 (the default is 2). Levels below the requested depth
    /// have no children. The tree carries names and paths, not category ids.
    ///
    /// # Errors
    ///
    /// Returns `invalid_argument` when the depth is outside 1 to 4.
    pub async fn tree(&self, depth: u32) -> Result<Vec<CategoryNode>> {
        let depth = input::depth(depth)?;
        let data = self
            .http
            .query(
                documents::CATEGORIES_TREE,
                json!({"depth": depth, "megaMenuEnabled": true}),
            )
            .await?;
        let tree = data.get("categoriesTree").ok_or_else(Error::malformed)?;
        if matches!(tree, Value::Null) {
            return Ok(Vec::new());
        }

        json::objects(tree)?
            .into_iter()
            .map(CategoryNode::from_object)
            .collect()
    }

    /// One page of the products in a category. The id comes from a product's categories (for
    /// example `1460967906576`), never the path. The limit is 1 to 100.
    ///
    /// # Errors
    ///
    /// Returns `invalid_argument` for a malformed id or a limit outside 1 to 100.
    pub async fn products(
        &self,
        category_id: &str,
        offset: u64,
        limit: u32,
    ) -> Result<ProductPage> {
        let category_id = input::category_id(category_id)?;
        let limit = input::limit(limit, MAX_LIMIT)?;
        let search = json!({
            "searchType": "category",
            "searchTerms": category_id,
            "offSet": offset,
            "limit": limit,
        });
        let data = self
            .http
            .query(documents::SEARCH_PRODUCTS, json!({"input": search}))
            .await?;

        ProductPage::from_object(json::required(data.get("searchProducts"))?, offset, limit)
    }
}
