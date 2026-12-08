use serde::Serialize;
use serde_json::{Number, Value};

use crate::error::Result;
use crate::json::{self, Object};
use crate::text;

/// A recipe as listed in a search.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct RecipeSummary {
    /// Recipe id.
    pub id: String,
    /// Title.
    pub title: String,
    /// Preparation time in minutes.
    pub minutes: Option<i64>,
    /// Absolute recipe page URL.
    pub url: Option<String>,
    /// The number of ingredients.
    pub number_of_ingredients: Option<i64>,
    /// The number of persons the recipe is for.
    pub number_of_persons: Option<i64>,
    /// Calories, in their upstream number form.
    pub calories: Option<Number>,
    /// The course, for example `Hoofdgerecht`.
    pub course: Option<String>,
    /// Average rating, in its upstream number form.
    pub rating_value: Option<Number>,
    /// The number of ratings.
    pub rating_count: Option<i64>,
}

impl RecipeSummary {
    pub(crate) fn from_object(data: &Object) -> Result<Self> {
        let rating = json::section(json::get(data, "rating"))?;

        Ok(Self {
            id: json::string(json::get(data, "id"))?.to_owned(),
            title: json::string(json::get(data, "title"))?.to_owned(),
            minutes: json::optional_integer(json::get(data, "time")),
            url: text::absolute_url(json::get(data, "link")),
            number_of_ingredients: json::optional_integer(json::get(data, "numberOfIngredients")),
            number_of_persons: json::optional_integer(json::get(data, "numberOfPersons")),
            calories: json::optional_number(json::get(data, "calories")),
            course: json::optional_string(json::get(data, "course")),
            rating_value: json::optional_number(json::get(rating, "value")),
            rating_count: json::optional_integer(json::get(rating, "count")),
        })
    }
}

/// A page of recipes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct RecipePage {
    /// The recipes of this page.
    pub recipes: Vec<RecipeSummary>,
    /// The total number of matches upstream reports.
    pub count: u64,
    /// The offset of this page.
    pub offset: u64,
    /// The requested page size.
    pub limit: u32,
}

impl RecipePage {
    pub(crate) fn from_object(
        search: &Object,
        requested_offset: u64,
        requested_limit: u32,
    ) -> Result<Self> {
        Ok(Self {
            recipes: json::optional_objects(json::get(search, "items"))?
                .into_iter()
                .map(RecipeSummary::from_object)
                .collect::<Result<_>>()?,
            count: json::unsigned(json::get(search, "count"))?,
            offset: json::optional_unsigned(json::get(search, "start")).unwrap_or(requested_offset),
            limit: requested_limit,
        })
    }
}

/// The product Jumbo links to an ingredient. Prices are integer cents.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct RecipeProduct {
    /// The product sku.
    pub sku: String,
    /// Product title.
    pub title: Option<String>,
    /// Price in cents.
    pub price_cents: Option<i64>,
    /// Promotional price in cents.
    pub promo_price_cents: Option<i64>,
}

impl RecipeProduct {
    fn from_value(value: Option<&Value>) -> Result<Option<Self>> {
        let Some(value) = value else {
            return Ok(None);
        };
        let product = json::object(value)?;
        let price = json::section(json::get(product, "price"))?;

        Ok(Some(Self {
            sku: json::string(json::get(product, "sku"))?.to_owned(),
            title: json::optional_string(json::get(product, "title")),
            price_cents: json::cents(json::get(price, "price")),
            promo_price_cents: json::cents(json::get(price, "promoPrice")),
        }))
    }
}

/// One ingredient of a recipe.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct RecipeIngredient {
    /// The quantity text, for example `500 g`.
    pub quantity: Option<String>,
    /// The ingredient name.
    pub name: String,
    /// The linked product, if any.
    pub product: Option<RecipeProduct>,
}

impl RecipeIngredient {
    fn from_object(data: &Object) -> Result<Self> {
        Ok(Self {
            quantity: json::optional_string(json::get(data, "quantity")),
            name: json::string(json::get(data, "name"))?.to_owned(),
            product: RecipeProduct::from_value(json::get(data, "product"))?,
        })
    }
}

/// Recipe detail.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct Recipe {
    /// Recipe id.
    pub id: String,
    /// Title.
    pub title: String,
    /// Description.
    pub description: Option<String>,
    /// Preparation time in minutes.
    pub minutes: Option<i64>,
    /// The course.
    pub course: Option<String>,
    /// The dish type.
    pub dish_type: Option<String>,
    /// The number of persons the amounts are for.
    pub number_of_persons: Option<i64>,
    /// Absolute image URL.
    pub image_url: Option<String>,
    /// Absolute recipe page URL.
    pub url: Option<String>,
    /// The preparation steps.
    pub steps: Vec<String>,
    /// A cooking tip.
    pub tip: Option<String>,
    /// The names of the kitchen utensils.
    pub utensils: Vec<String>,
    /// The ingredients.
    pub ingredients: Vec<RecipeIngredient>,
}

impl Recipe {
    pub(crate) fn from_object(data: &Object) -> Result<Self> {
        let utensils = json::optional_objects(json::get(data, "kitchenUtensils"))?
            .into_iter()
            .filter_map(|utensil| json::optional_string(json::get(utensil, "name")))
            .collect();

        Ok(Self {
            id: json::string(json::get(data, "id"))?.to_owned(),
            title: json::string(json::get(data, "title"))?.to_owned(),
            description: json::optional_string(json::get(data, "description")),
            minutes: json::optional_integer(json::get(data, "time")),
            course: json::optional_string(json::get(data, "course")),
            dish_type: json::optional_string(json::get(data, "dishType")),
            number_of_persons: json::optional_integer(json::get(data, "numberOfPersons")),
            image_url: text::absolute_url(json::get(data, "fullImageUrl")),
            url: text::absolute_url(json::get(data, "link")),
            steps: json::optional_strings(json::get(data, "instructions")),
            tip: json::optional_string(json::get(data, "cookingTip")),
            utensils,
            ingredients: json::optional_objects(json::get(data, "ingredients"))?
                .into_iter()
                .map(RecipeIngredient::from_object)
                .collect::<Result<_>>()?,
        })
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{Recipe, RecipePage, RecipeSummary};

    fn object(value: serde_json::Value) -> crate::json::Object {
        serde_json::from_value(value).unwrap()
    }

    #[test]
    fn an_ingredient_product_is_optional_but_must_be_an_object_with_a_sku() {
        let recipe = |ingredient: serde_json::Value| {
            Recipe::from_object(&object(
                json!({"id": "1", "title": "T", "ingredients": [ingredient]}),
            ))
        };

        assert!(
            recipe(json!({"name": "a", "product": null}))
                .unwrap()
                .ingredients[0]
                .product
                .is_none()
        );
        assert!(recipe(json!({"name": "a", "product": "x"})).is_err());
        assert!(recipe(json!({"name": "a", "product": {"title": "t"}})).is_err());
        let found = recipe(
            json!({"name": "a", "product": {"sku": "S", "price": {"price": 99, "promoPrice": -1}}}),
        )
        .unwrap();
        let product = found.ingredients[0].product.as_ref().unwrap();
        assert_eq!(
            (product.price_cents, product.promo_price_cents),
            (Some(99), None)
        );
        assert!(recipe(json!({"quantity": "1"})).is_err());
    }

    #[test]
    fn utensils_keep_only_named_entries() {
        let recipe = Recipe::from_object(&object(json!({
            "id": "1", "title": "T",
            "kitchenUtensils": [{"id": "1", "name": "Pan"}, {"id": "2"}, {"id": "3", "name": 4}]
        })))
        .unwrap();

        assert_eq!(recipe.utensils, ["Pan"]);
    }

    #[test]
    fn a_summary_reads_the_rating_section() {
        let summary = RecipeSummary::from_object(&object(json!({
            "id": "1", "title": "T", "time": "30", "rating": {"value": 4.5, "count": 12.0}
        })))
        .unwrap();

        assert_eq!(
            (summary.minutes, summary.rating_count),
            (Some(30), Some(12))
        );
        assert_eq!(summary.rating_value.unwrap().to_string(), "4.5");
        assert!(
            RecipeSummary::from_object(&object(json!({"id": "1", "title": "T", "rating": 3})))
                .is_err()
        );
    }

    #[test]
    fn a_page_needs_a_count() {
        assert!(RecipePage::from_object(&object(json!({"items": []})), 0, 10).is_err());
        let page = RecipePage::from_object(&object(json!({"count": 0})), 4, 10).unwrap();
        assert_eq!((page.offset, page.limit, page.recipes.len()), (4, 10, 0));
    }
}
