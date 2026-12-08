//! The golden files in `golden/`: canonical JSON produced from the fixtures through the real
//! client. They are shared byte for byte with the other ports. Run with `UPDATE_GOLDEN=1` to
//! rewrite them, for an intended change only.

use jumbo::testing::{
    CATEGORIES_TREE, PRODUCT, PRODUCTS, PROMOTION, PROMOTION_TAB, RECIPE, SEARCH_PRODUCTS,
    SEARCH_RECIPES, SEARCH_SUGGESTIONS, STORE, STORES_BY_COORDINATES,
};
use jumbo::{SearchOptions, to_canonical_json};
use serde::Serialize;

use super::common::serving;

const GOLDEN_FILES: [&str; 12] = [
    "product-page.json",
    "product.json",
    "products-many.json",
    "suggestions.json",
    "categories-tree.json",
    "category-products.json",
    "promotions-current.json",
    "promotion.json",
    "stores-near.json",
    "store.json",
    "recipes-search.json",
    "recipe.json",
];

fn check<T: Serialize + ?Sized>(name: &str, value: &T) {
    let actual = to_canonical_json(value).unwrap();
    let path = format!("{}/golden/{name}", env!("CARGO_MANIFEST_DIR"));
    if std::env::var_os("UPDATE_GOLDEN").is_some() {
        std::fs::write(&path, &actual).unwrap();
    }
    let expected = std::fs::read_to_string(&path).unwrap_or_else(|e| {
        panic!("golden file {name} is missing ({e}); run with UPDATE_GOLDEN=1")
    });

    assert_eq!(actual, expected, "golden file {name} differs");
    assert!(actual.ends_with("}\n") || actual.ends_with("]\n"));
    assert!(!actual.contains("\\u") && !actual.contains("\\/") && !actual.contains('\t'));
}

#[tokio::test]
async fn it_writes_the_product_page_golden() {
    let fake = serving(SEARCH_PRODUCTS, "search-keyword.json");
    let options = SearchOptions::new("melk").unwrap().with_limit(4).unwrap();

    let page = fake.client().products().search(&options).await.unwrap();

    check("product-page.json", &page);
}

#[tokio::test]
async fn it_writes_the_product_golden() {
    let fake = serving(PRODUCT, "product-milk.json");

    let product = fake.client().products().get("771364CAN").await.unwrap();

    check("product.json", &product);
}

#[tokio::test]
async fn it_writes_the_products_many_golden() {
    let fake = serving(PRODUCTS, "products-batch.json");

    let products = fake
        .client()
        .products()
        .many(&["778088ZK", "0000000XX", "429024KGR", "771364CAN"])
        .await
        .unwrap();

    check("products-many.json", &products);
}

#[tokio::test]
async fn it_writes_the_suggestions_golden() {
    let fake = serving(SEARCH_SUGGESTIONS, "suggestions.json");

    let suggestions = fake.client().products().suggest("mel").await.unwrap();

    check("suggestions.json", &suggestions);
}

#[tokio::test]
async fn it_writes_the_categories_tree_golden() {
    let fake = serving(CATEGORIES_TREE, "categories-tree.json");

    let tree = fake.client().categories().tree(4).await.unwrap();

    check("categories-tree.json", &tree);
}

#[tokio::test]
async fn it_writes_the_category_products_golden() {
    let fake = serving(SEARCH_PRODUCTS, "search-category.json");

    let page = fake
        .client()
        .categories()
        .products("1460967906576", 0, 3)
        .await
        .unwrap();

    check("category-products.json", &page);
}

#[tokio::test]
async fn it_writes_the_promotions_current_golden() {
    let fake = serving(PROMOTION_TAB, "promotion-tab.json");

    let periods = fake.client().promotions().current().await.unwrap();

    check("promotions-current.json", &periods);
}

#[tokio::test]
async fn it_writes_the_promotion_golden() {
    let fake = serving(PROMOTION, "promotion-detail.json");

    let promotion = fake.client().promotions().get("3022915").await.unwrap();

    check("promotion.json", &promotion);
}

#[tokio::test]
async fn it_writes_the_stores_near_golden() {
    let fake = serving(STORES_BY_COORDINATES, "stores-near-page0.json");

    let page = fake
        .client()
        .stores()
        .near(52.0919, 5.1229, 0)
        .await
        .unwrap();

    check("stores-near.json", &page);
}

#[tokio::test]
async fn it_writes_the_store_golden() {
    let fake = serving(STORE, "store-detail.json");

    let store = fake.client().stores().get("4735").await.unwrap();

    check("store.json", &store);
}

#[tokio::test]
async fn it_writes_the_recipes_search_golden() {
    let fake = serving(SEARCH_RECIPES, "recipes-search.json");

    let page = fake.client().recipes().search("pasta", 0, 3).await.unwrap();

    check("recipes-search.json", &page);
}

#[tokio::test]
async fn it_writes_the_recipe_golden() {
    let fake = serving(RECIPE, "recipe-detail.json");

    let recipe = fake
        .client()
        .recipes()
        .get("1001408", Some(4))
        .await
        .unwrap();

    check("recipe.json", &recipe);
}

#[test]
fn the_golden_directory_holds_exactly_the_twelve_files() {
    let mut names: Vec<String> =
        std::fs::read_dir(format!("{}/golden", env!("CARGO_MANIFEST_DIR")))
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
    names.sort();
    let mut expected: Vec<String> = GOLDEN_FILES.iter().map(|name| (*name).to_owned()).collect();
    expected.sort();

    assert_eq!(names, expected);
}
