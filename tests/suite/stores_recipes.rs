//! Stores and recipes.

use jumbo::Reason;
use jumbo::testing::{
    FakeJumbo, RECIPE, RecipeFactory, SEARCH_RECIPES, STORE, STORES_BY_COORDINATES, StoreFactory,
};
use serde_json::json;

use super::common::{assert_reason, fake, ok, serving, variables};
use jumbo::Config;

#[tokio::test]
async fn stores_near_sends_string_coordinates_and_maps_the_page() {
    let fake = serving(STORES_BY_COORDINATES, "stores-near-page0.json");

    let page = fake
        .client()
        .stores()
        .near(52.0919, 5.1229, 0)
        .await
        .unwrap();

    assert_eq!(
        variables(&fake.requests()[0]),
        json!({"input": {"latitude": "52.0919", "longitude": "5.1229", "page": 0}})
    );
    assert_eq!((page.total_count, page.total_pages, page.page), (29, 3, 0));
    assert_eq!(page.stores.len(), 3);
    let store = &page.stores[0];
    assert_eq!(store.id, "8041");
    assert_eq!(store.latitude.as_ref().unwrap().to_string(), "52.09271");
    assert_eq!(store.distance_km.as_ref().unwrap().to_string(), "0.55");
    let monday = store.opening_hours.day("monday").unwrap();
    assert_eq!(monday.opens_at_utc.as_deref(), Some("07:00"));
    assert_eq!(monday.opens_at.as_deref(), Some("08:00"));
    assert!(store.opening_hours.day("nonday").is_none());
    assert_eq!(store.phone, None);
    assert!(store.facilities.is_none());
}

#[tokio::test]
async fn the_second_page_is_requested_and_reported() {
    let fake = serving(STORES_BY_COORDINATES, "stores-near-page1.json");

    let page = fake
        .client()
        .stores()
        .near(52.0919, 5.1229, 1)
        .await
        .unwrap();

    assert_eq!(variables(&fake.requests()[0])["input"]["page"], 1);
    assert_eq!(page.page, 1);
}

#[tokio::test]
async fn stores_near_validates_before_any_request() {
    let fake = fake();
    let stores = fake.client().stores();

    for result in [
        stores.near(91.0, 5.0, 0).await,
        stores.near(-91.0, 5.0, 0).await,
        stores.near(52.0, 181.0, 0).await,
        stores.near(52.0, 5.0, 51).await,
        stores.near(f64::NAN, 5.0, 0).await,
        stores.near(52.0, f64::INFINITY, 0).await,
    ] {
        assert_reason(&result.unwrap_err(), Reason::InvalidArgument);
    }
    assert_eq!(fake.transport().request_count(), 0);
}

#[tokio::test]
async fn coordinates_are_trimmed_to_six_decimals() {
    let fake = fake();
    fake.seed_stores(&[], None, 1, 0);

    fake.client()
        .stores()
        .near(-0.000_000_4, 5.123_456_789, 0)
        .await
        .unwrap();

    assert_eq!(
        variables(&fake.requests()[0])["input"],
        json!({"latitude": "0", "longitude": "5.123457", "page": 0})
    );
}

#[tokio::test]
async fn store_detail_maps_phone_facilities_and_exceptions() {
    let fake = serving(STORE, "store-detail.json");

    let store = fake.client().stores().get("4735").await.unwrap();

    assert_eq!(variables(&fake.requests()[0]), json!({"storeId": "4735"}));
    assert_eq!(store.phone.as_deref(), Some("0302027460"));
    assert_eq!(store.home_delivery, Some(true));
    assert_eq!(store.collection, Some(false));
    let facilities = store.facilities.as_ref().unwrap();
    assert_eq!(facilities.pick_up_type.as_deref(), Some("NONE"));
    assert_eq!(facilities.self_scan, Some(true));
    assert!(store.distance_km.is_none());
    assert_eq!(store.exceptions.len(), 9);
    assert_eq!(store.exceptions[3].starts_on, None);
    assert_eq!(
        store.exceptions[3].ends_on.as_deref(),
        Some("2026-12-24T23:01:00Z")
    );
}

async fn monday_local(fake: &FakeJumbo) -> (Option<String>, Option<String>) {
    let store = fake.client().stores().get("4735").await.unwrap();
    let monday = store.opening_hours.day("monday").unwrap();

    (monday.opens_at.clone(), monday.closes_at.clone())
}

#[tokio::test]
async fn the_local_hours_follow_dst_from_the_clock() {
    let times = |opens: &str, closes: &str| (Some(opens.to_owned()), Some(closes.to_owned()));
    let detail = StoreFactory::detail("4735", "Jumbo Utrecht Rijnkade");

    for (now, expected) in [
        (1_796_731_200, times("08:00", "20:00")),
        (1_782_043_200, times("09:00", "21:00")),
        (1_796_680_800 - 1, times("08:00", "20:00")),
    ] {
        let fake = FakeJumbo::at(now, Config::new()).unwrap();
        fake.seed_store(Some(&detail));

        assert_eq!(monday_local(&fake).await, expected, "{now}");
    }
}

#[tokio::test]
async fn an_unknown_store_is_not_found_and_ids_are_validated() {
    let fake = serving(STORE, "store-null.json");

    let error = fake.client().stores().get("9999999").await.unwrap_err();
    assert_reason(&error, Reason::NotFound);
    assert_eq!(error.to_string(), "Store not found.");

    let before = fake.transport().request_count();
    let error = fake.client().stores().get("not-an-id").await.unwrap_err();
    assert_reason(&error, Reason::InvalidArgument);
    assert_eq!(fake.transport().request_count(), before);

    fake.transport().on(STORE, ok(&json!({"data": {}})));
    let error = fake.client().stores().get("4735").await.unwrap_err();
    assert_reason(&error, Reason::InvalidResponse);
}

#[tokio::test]
async fn recipe_search_maps_summaries() {
    let fake = serving(SEARCH_RECIPES, "recipes-search.json");

    let page = fake
        .client()
        .recipes()
        .search(" pasta ", 0, 3)
        .await
        .unwrap();

    assert_eq!(
        variables(&fake.requests()[0]),
        json!({"input": {"searchTerms": "pasta", "offSet": 0, "limit": 3}})
    );
    assert_eq!(page.recipes.len(), 3);
    assert_eq!(page.recipes[0].id, "1001408");
    assert_eq!(page.recipes[0].minutes, Some(20));
    assert_eq!(
        page.recipes[0].url.as_deref(),
        Some("https://www.jumbo.com/recepten/pasta-met-coquilles-1001408")
    );
    assert_eq!((page.offset, page.limit), (0, 3));
}

#[tokio::test]
async fn recipe_search_allows_fifty_and_validates() {
    let fake = fake();
    fake.seed_recipes(
        &[RecipeFactory::summary("1001408", "Pasta met Coquilles")],
        None,
        0,
    );

    fake.client()
        .recipes()
        .search("pasta", 0, 50)
        .await
        .unwrap();

    assert_eq!(variables(&fake.requests()[0])["input"]["limit"], 50);
    let before = fake.transport().request_count();
    for result in [
        fake.client().recipes().search("pasta", 0, 51).await,
        fake.client().recipes().search("", 0, 5).await,
    ] {
        assert_reason(&result.unwrap_err(), Reason::InvalidArgument);
    }
    assert_eq!(fake.transport().request_count(), before);
}

#[tokio::test]
async fn a_recipe_maps_ingredients_with_and_without_products() {
    let fake = serving(RECIPE, "recipe-detail.json");

    let recipe = fake
        .client()
        .recipes()
        .get("1001408", Some(4))
        .await
        .unwrap();

    assert_eq!(
        variables(&fake.requests()[0]),
        json!({"id": "1001408", "portions": 4})
    );
    assert_eq!(recipe.title, "Pasta met Coquilles");
    assert_eq!(recipe.number_of_persons, Some(4));
    assert_eq!(recipe.steps.len(), 2);
    let product = recipe.ingredients[0].product.as_ref().unwrap();
    assert_eq!(product.sku, "83575ZK");
    assert_eq!(product.price_cents, Some(249));
    assert!(recipe.ingredients[1].product.is_none());
}

#[tokio::test]
async fn the_portions_variable_is_omitted_when_not_given() {
    let fake = fake();
    fake.seed_recipe(Some(&RecipeFactory::detail(
        "1001408",
        "Pasta met Coquilles",
    )));

    fake.client().recipes().get("1001408", None).await.unwrap();

    assert_eq!(variables(&fake.requests()[0]), json!({"id": "1001408"}));
}

#[tokio::test]
async fn an_unknown_recipe_is_not_found_and_arguments_are_validated() {
    let fake = serving(RECIPE, "recipe-null.json");

    let error = fake.client().recipes().get("1", None).await.unwrap_err();
    assert_reason(&error, Reason::NotFound);
    assert_eq!(error.to_string(), "Recipe not found.");

    let before = fake.transport().request_count();
    for result in [
        fake.client().recipes().get("x y", None).await,
        fake.client().recipes().get("1", Some(0)).await,
        fake.client().recipes().get("1", Some(51)).await,
    ] {
        assert_reason(&result.unwrap_err(), Reason::InvalidArgument);
    }
    assert_eq!(fake.transport().request_count(), before);

    fake.transport().on(RECIPE, ok(&json!({"data": {}})));
    let error = fake.client().recipes().get("1", None).await.unwrap_err();
    assert_reason(&error, Reason::InvalidResponse);
}
