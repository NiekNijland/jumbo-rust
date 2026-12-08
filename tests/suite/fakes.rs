//! The fakes and factories shipped with the `testing` feature.

use std::time::Duration;

use jumbo::support::{Clock, HttpResponse};
use jumbo::testing::{
    FakeClock, FakeJumbo, FakeTransport, PRODUCT, ProductFactory, RecipeFactory, SEARCH_RECIPES,
    StoreFactory,
};
use jumbo::{Config, Reason, SearchOptions};
use serde_json::json;

use super::common::{assert_reason, data, fast, with};

#[tokio::test]
async fn every_seed_helper_feeds_its_resource() {
    let fake = fast();
    let client = fake.client();

    fake.seed_search(
        &[ProductFactory::card("1AB", "T", 1, None, &[])],
        Some(40),
        0,
    );
    let page = client
        .products()
        .search(&SearchOptions::new("x").unwrap())
        .await
        .unwrap();
    assert_eq!(page.count, 40);

    fake.seed_suggestions(&["melk", "melkpoeder"]);
    assert_eq!(
        client.products().suggest("mel").await.unwrap()[1].query,
        "melkpoeder"
    );

    fake.seed_product(Some(&ProductFactory::detail("1AB", "Melk", 199)));
    assert_eq!(client.products().get("1AB").await.unwrap().title, "Melk");

    fake.seed_product(None);
    let error = client.products().get("1AB").await.unwrap_err();
    assert_reason(&error, Reason::NotFound);

    fake.seed_products(&[ProductFactory::card("2AB", "T", 1, None, &[])]);
    assert_eq!(
        client.products().many(&["2AB"]).await.unwrap()[0].sku,
        "2AB"
    );

    fake.seed_categories(&[
        json!({"name": "Zuivel", "seoURL": "/producten/zuivel/", "children": []}),
    ]);
    let tree = client.categories().tree(2).await.unwrap();
    assert_eq!(tree[0].name, "Zuivel");
    assert_eq!(tree[0].path.as_deref(), Some("/producten/zuivel/"));
}

#[tokio::test]
async fn the_store_and_recipe_seeds_work_and_none_is_not_found() {
    let fake = fast();
    let client = fake.client();

    fake.seed_stores(
        &[StoreFactory::item(
            "8041",
            "Jumbo Utrecht Vredenburg",
            "0.55",
        )],
        Some(25),
        3,
        1,
    );
    let page = client.stores().near(52.0, 5.0, 1).await.unwrap();
    assert_eq!((page.total_count, page.total_pages, page.page), (25, 3, 1));

    fake.seed_store(None);
    assert_reason(
        &client.stores().get("1").await.unwrap_err(),
        Reason::NotFound,
    );

    fake.seed_recipes(
        &[RecipeFactory::summary("1001408", "Pasta met Coquilles")],
        Some(12),
        10,
    );
    let recipes = client.recipes().search("x", 10, 10).await.unwrap();
    assert_eq!((recipes.count, recipes.offset), (12, 10));
}

#[tokio::test]
async fn a_seeded_graphql_error_surfaces_only_the_code() {
    let fake = fast();
    fake.seed_graphql_error(PRODUCT, "UNAUTHENTICATED");

    let error = fake.client().products().get("1AB").await.unwrap_err();

    assert_reason(&error, Reason::Authentication);
    assert!(!error.message().contains("internal detail"));
    assert!(!format!("{error:?}").contains("internal detail"));
}

#[tokio::test]
async fn an_unscripted_request_fails_as_a_connection_error_instead_of_reaching_the_network() {
    let fake = with(Config::new().with_read_attempts(1));

    let error = fake.client().products().get("1AB").await.unwrap_err();

    assert_reason(&error, Reason::Connection);
    assert_eq!(fake.transport().request_count(), 1);
}

#[tokio::test]
async fn the_transport_prefers_operation_routes_then_the_global_queue_and_supports_responders() {
    let fake = fast();
    fake.transport().queue(data("product", &json!(null)));
    fake.transport().on_responder(PRODUCT, |request| {
        let sku = request.variables()["sku"].clone();

        Ok(data(
            "product",
            &json!({"sku": sku, "title": "Via responder"}),
        ))
    });

    assert_eq!(
        fake.client().products().get("1AB").await.unwrap().title,
        "Via responder"
    );
    assert_reason(
        &fake.client().products().get("2AB").await.unwrap_err(),
        Reason::NotFound,
    );
    assert_eq!(fake.transport().requests_for(PRODUCT).len(), 2);
    assert_eq!(fake.transport().request_count(), 2);
    assert_eq!(fake.transport().requests_for(SEARCH_RECIPES).len(), 0);
    assert!(format!("{:?}", fake.transport()).contains("FakeTransport"));
    assert!(format!("{fake:?}").contains("FakeJumbo"));
}

#[tokio::test]
async fn transport_failures_can_be_scripted() {
    let fake = with(Config::new().with_read_attempts(1));
    fake.transport().on_error(PRODUCT);
    fake.transport()
        .queue_responder(|_| Ok(HttpResponse::new(200, "")));

    let error = fake.client().products().get("1AB").await.unwrap_err();

    assert_reason(&error, Reason::Connection);
}

#[test]
fn the_request_helpers_tolerate_non_json_bodies() {
    let request = |body: &str| jumbo::support::HttpRequest {
        method: "POST".to_owned(),
        url: "https://www.jumbo.com/api/graphql".to_owned(),
        headers: Vec::new(),
        body: body.to_owned(),
    };

    assert_eq!(request("not json").operation(), "");
    assert_eq!(request("not json").variables().len(), 0);
    assert!(request("[1,2]").payload().is_none());
    assert_eq!(request(r#"{"query":"mutation X { y }"}"#).operation(), "");
    assert_eq!(request("{}").path(), "/api/graphql");
    assert_eq!(
        jumbo::support::HttpRequest {
            url: "nope".to_owned(),
            ..request("{}")
        }
        .path(),
        ""
    );
}

#[tokio::test]
async fn the_fake_clock_records_sleeps_and_advances_time() {
    let clock = FakeClock::starting_at(100);

    clock.sleep(Duration::from_millis(250)).await;
    clock.advance_millis(750);

    assert_eq!(clock.sleeps(), [Duration::from_millis(250)]);
    assert_eq!(clock.sleeps_millis(), [250]);
    assert_eq!(clock.monotonic_millis(), 101_000);
    assert_eq!(clock.now(), 101);
    clock.set_now(5);
    assert_eq!(clock.now(), 5);
    assert_eq!(FakeClock::new().now(), 0);
}

#[test]
fn the_default_fake_starts_at_the_documented_time() {
    let fake = FakeJumbo::new();

    assert_eq!(fake.clock().now(), 1_800_000_000);
    assert_eq!(FakeJumbo::default().transport().request_count(), 0);
    assert_eq!(FakeTransport::new().request_count(), 0);
}
