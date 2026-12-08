use std::fmt;
use std::sync::Arc;

use serde_json::{Map, Value, json};

use super::entity;
use crate::data::{Recipe, RecipePage};
use crate::documents;
use crate::error::Result;
use crate::http::HttpClient;
use crate::input;
use crate::json;

const MAX_LIMIT: u32 = 50;

/// Recipe search and recipe detail.
///
/// ```no_run
/// use jumbo::Jumbo;
///
/// # async fn run() -> Result<(), jumbo::Error> {
/// let jumbo = Jumbo::new()?;
/// let page = jumbo.recipes().search("pasta", 0, 10).await?;
///
/// println!("{} recipes", page.count);
/// # Ok(())
/// # }
/// ```
#[derive(Clone)]
pub struct Recipes {
    http: Arc<HttpClient>,
}

impl fmt::Debug for Recipes {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Recipes").finish_non_exhaustive()
    }
}

impl Recipes {
    pub(crate) const fn new(http: Arc<HttpClient>) -> Self {
        Self { http }
    }

    /// Searches recipes. The limit is 1 to 50 (the default is 10).
    ///
    /// # Errors
    ///
    /// Returns `invalid_argument` for blank or too long terms or a limit outside 1 to 50.
    pub async fn search(&self, query: &str, offset: u64, limit: u32) -> Result<RecipePage> {
        let search = json!({
            "searchTerms": input::terms(query)?,
            "offSet": offset,
            "limit": input::limit(limit, MAX_LIMIT)?,
        });
        let data = self
            .http
            .query(documents::SEARCH_RECIPES, json!({"input": search}))
            .await?;

        RecipePage::from_object(json::required(data.get("searchRecipes"))?, offset, limit)
    }

    /// Recipe detail by id (digits, for example `1001408`), optionally scaled to 1 to 50
    /// portions.
    ///
    /// # Errors
    ///
    /// Returns `invalid_argument` for a malformed id or portions outside 1 to 50 and
    /// `not_found` for an unknown recipe.
    pub async fn get(&self, id: &str, portions: Option<u32>) -> Result<Recipe> {
        let mut variables = Map::new();
        variables.insert("id".to_owned(), Value::from(input::recipe_id(id)?));
        if let Some(portions) = portions {
            variables.insert(
                "portions".to_owned(),
                Value::from(input::portions(portions)?),
            );
        }
        let data = self
            .http
            .query(documents::RECIPE, Value::Object(variables))
            .await?;

        Recipe::from_object(entity(&data, "recipe", "Recipe not found.")?)
    }
}
