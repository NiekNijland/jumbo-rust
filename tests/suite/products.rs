//! Product search, detail, batch lookup, suggestions and iteration.

use jumbo::testing::{
    FakeJumbo, PRODUCT, PRODUCTS, ProductFactory, SEARCH_PRODUCTS, SEARCH_SUGGESTIONS,
};
use jumbo::{Reason, SearchOptions, Sort};
use serde_json::{Value, json};

use super::common::{assert_reason, data, fake, fast, serving, variables};

fn options(query: &str, limit: u32) -> SearchOptions {
    SearchOptions::new(query)
        .unwrap()
        .with_limit(limit)
        .unwrap()
}

fn skus(products: &[jumbo::ProductSummary]) -> Vec<&str> {
    products
        .iter()
        .map(|product| product.sku.as_str())
        .collect()
}

#[tokio::test]
async fn search_sends_the_documented_variables_and_maps_the_page() {
    let fake = serving(SEARCH_PRODUCTS, "search-keyword.json");

    let page = fake
        .client()
        .products()
        .search(&options(" melk ", 4))
        .await
        .unwrap();

    let request = &fake.requests()[0];
    assert_eq!(request.operation(), "SdkSearchProducts");
    assert_eq!(
        variables(request),
        json!({"input": {"searchType": "keyword", "searchTerms": "melk", "offSet": 0, "limit": 4}})
    );
    assert_eq!((page.count, page.offset, page.limit), (321, 0, 4));
    assert_eq!(page.products.len(), 4);
    assert!(page.has_next_page);
    let first = &page.products[0];
    assert_eq!(first.sku, "293407STK");
    assert_eq!(first.title, "Campina Langlekker Halfvolle Melk 1 L");
    assert_eq!(first.subtitle.as_deref(), Some("1 liter"));
    assert_eq!(first.brand.as_deref(), Some("Campina"));
    assert_eq!(
        first.url.as_deref(),
        Some("https://www.jumbo.com/producten/campina-langlekker-halfvolle-melk-1-l-293407STK")
    );
    assert!(
        first
            .image_url
            .as_deref()
            .unwrap()
            .starts_with("https://www.jumbo.com/dam-images/fit-in/360x360/Products/")
    );
    assert_eq!(first.price_cents, Some(179));
    assert_eq!(first.promo_price_cents, None);
    let unit = first.unit_price.as_ref().unwrap();
    assert_eq!(unit.price_cents, 179);
    assert_eq!(unit.unit.as_deref(), Some("l"));
    assert_eq!(unit.quantity.as_deref(), Some("1"));
    assert_eq!(first.available, Some(true));
    assert_eq!(first.availability_reason, None);
    assert_eq!(first.promotions.len(), 0);
    assert_eq!(first.weight_measure.as_deref(), Some("ml"));
    assert_eq!(first.net_content.as_ref().unwrap().to_string(), "1000.0");
}

#[tokio::test]
async fn every_sort_and_the_promo_filter_reach_the_variables() {
    let expected = [
        (Sort::PriceAsc, "PRICE_ASC"),
        (Sort::PriceDesc, "PRICE_DESC"),
        (Sort::PricePerUnitAsc, "PRICE_PER_WEIGHT_MEASURE_ASC"),
        (Sort::RankA, "RANK_A"),
        (Sort::RankB, "RANK_B"),
    ];

    for (sort, upstream) in expected {
        let fake = fast();
        fake.seed_search(&[], None, 0);
        let options = SearchOptions::new("melk")
            .unwrap()
            .with_sort(sort)
            .with_only_promotions(true);

        fake.client().products().search(&options).await.unwrap();

        let input = &variables(&fake.requests()[0])["input"];
        assert_eq!(input["sort"], upstream);
        assert_eq!(
            input["filters"],
            json!({"key": "Aanbiedingen", "values": ["Aanbiedingen"]})
        );
    }
}

#[tokio::test]
async fn the_promo_fixture_carries_promo_prices_and_promotions() {
    let fake = serving(SEARCH_PRODUCTS, "search-promo.json");
    let options = options("melk", 3).with_only_promotions(true);

    let page = fake.client().products().search(&options).await.unwrap();

    let product = &page.products[0];
    assert_eq!(product.price_cents, Some(1116));
    assert_eq!(product.promo_price_cents, Some(1004));
    assert_eq!(product.promotions[0].id, "3024022");
    assert_eq!(product.promotions[0].tags, ["10% korting", "Alleen online"]);
    assert_eq!(
        product.promotions[0].starts_at.as_deref(),
        Some("2026-12-02T00:01:00+01:00")
    );
    assert_eq!(
        product.promotions[0].ends_at.as_deref(),
        Some("2026-12-27T23:59:59+01:00")
    );
    assert_eq!(page.count, 57);
}

#[tokio::test]
async fn an_empty_result_is_an_empty_page() {
    let fake = serving(SEARCH_PRODUCTS, "search-empty.json");

    let page = fake
        .client()
        .products()
        .search(&options("qzxwvkjh", 3))
        .await
        .unwrap();

    assert_eq!(page.products.len(), 0);
    assert_eq!(page.count, 0);
    assert!(!page.has_next_page);
}

#[tokio::test]
async fn the_page_is_deduplicated_by_sku_and_may_exceed_the_limit() {
    let fake = fake();
    fake.seed_search(
        &[
            ProductFactory::card("1AB", "First", 199, None, &[]),
            ProductFactory::card("2AB", "Second", 199, None, &[]),
            ProductFactory::card("1AB", "Duplicate", 199, None, &[]),
            ProductFactory::card("3AB", "Third", 199, None, &[]),
        ],
        Some(10),
        20,
    );
    let options = options("x", 2).with_offset(20);

    let page = fake.client().products().search(&options).await.unwrap();

    assert_eq!(skus(&page.products), ["1AB", "2AB", "3AB"]);
    assert_eq!(page.products[0].title, "First");
    assert_eq!((page.offset, page.limit), (20, 2));
}

#[tokio::test]
async fn the_offset_falls_back_to_the_requested_one_when_start_is_missing() {
    let fake = fake();
    fake.transport().on(
        SEARCH_PRODUCTS,
        data(
            "searchProducts",
            &json!({"count": 3, "products": [ProductFactory::card("1AB", "A", 1, None, &[])]}),
        ),
    );

    let page = fake
        .client()
        .products()
        .search(&options("x", 25).with_offset(7))
        .await
        .unwrap();

    assert_eq!(page.offset, 7);
}

#[tokio::test]
async fn has_next_page_follows_offset_plus_returned_against_count() {
    let cases = [
        (0_u64, 25_u32, 25_u64, 26_u64, true),
        (0, 25, 25, 25, false),
        (50, 25, 10, 60, false),
        (50, 25, 10, 61, true),
    ];

    for (offset, limit, returned, count, expected) in cases {
        let fake = fake();
        let cards: Vec<Value> = (1..=returned)
            .map(|i| ProductFactory::card(&format!("{i}AB"), "T", 1, None, &[]))
            .collect();
        fake.seed_search(&cards, Some(count), offset);

        let page = fake
            .client()
            .products()
            .search(&options("x", limit).with_offset(offset))
            .await
            .unwrap();

        assert_eq!(page.has_next_page, expected, "{offset}/{returned}/{count}");
    }
}

#[tokio::test]
async fn invalid_search_options_fail_before_any_request() {
    let fake = fake();

    assert_reason(
        &SearchOptions::new("").unwrap_err(),
        Reason::InvalidArgument,
    );
    assert_reason(
        &SearchOptions::new("x").unwrap().with_limit(0).unwrap_err(),
        Reason::InvalidArgument,
    );
    assert_eq!(fake.transport().request_count(), 0);
}

#[tokio::test]
async fn get_maps_the_full_detail() {
    let fake = serving(PRODUCT, "product-milk.json");

    let product = fake.client().products().get("771364CAN").await.unwrap();

    let request = &fake.requests()[0];
    assert_eq!(variables(request), json!({"sku": "771364CAN"}));
    assert_eq!(request.operation(), "SdkProduct");
    assert_eq!(product.sku, "771364CAN");
    assert_eq!(product.ean.as_deref(), Some("8717228611803"));
    assert_eq!(
        product.root_category.as_deref(),
        Some("Zuivel, boter en eieren")
    );
    assert_eq!(product.categories.len(), 3);
    assert_eq!(product.categories[2].id, "1460967906576");
    assert_eq!(product.categories[2].name, "Halfvolle melk");
    assert_eq!(
        product.categories[2].path.as_deref(),
        Some("/producten/zuivel,-boter-en-eieren/verse-melk/halfvolle-melk/")
    );
    assert_eq!(product.ingredients, ["Halfvolle MELK"]);
    assert_eq!(product.allergens.contains, ["melk", "lactose"]);
    assert_eq!(product.allergens.may_contain.len(), 0);
    assert!(
        product
            .storage
            .as_deref()
            .unwrap()
            .starts_with("Gekoeld bewaren")
    );
    let nutrition = product.nutrition.as_ref().unwrap();
    assert_eq!(
        nutrition.columns,
        [
            Some("Voedingswaarden".to_owned()),
            Some("Per 100 g".to_owned()),
            Some("Per 250 ml".to_owned())
        ]
    );
    assert_eq!(nutrition.rows[0][1].as_deref(), Some("200.0 kJ"));
    assert_eq!(nutrition.rows[1][0].as_deref(), Some(""));
    assert_eq!(nutrition.rows.len(), 9);
    assert_eq!(product.nutri_score, None);
    assert_eq!(product.images.len(), 2);
    assert_eq!(product.images[0].kind.as_deref(), Some("IDShot"));
    assert!(product.images[0].url.contains("720x720"));
    let manufacturer = product.manufacturer.as_ref().unwrap();
    assert_eq!(manufacturer.phone.as_deref(), Some("0800-0220161"));
    assert_eq!(manufacturer.website.as_deref(), Some("Jumbo.com"));
    let quantity = product.quantity.as_ref().unwrap();
    assert_eq!(quantity.min.as_ref().unwrap().to_string(), "1.0");
    assert_eq!(quantity.max.as_ref().unwrap().to_string(), "99.0");
    assert_eq!(quantity.step.as_ref().unwrap().to_string(), "1.0");
    assert_eq!(quantity.default.as_ref().unwrap().to_string(), "1.0");
    assert_eq!(product.price_cents, Some(199));
}

#[tokio::test]
async fn a_product_without_nutrition_or_ingredients_maps_to_nones_and_empty_lists() {
    let fake = serving(PRODUCT, "product-no-nutrition.json");

    let product = fake.client().products().get("778088ZK").await.unwrap();

    assert!(product.nutrition.is_none());
    assert_eq!(product.ingredients.len(), 0);
    assert!(product.storage.is_none());
    assert_eq!(product.allergens.contains.len(), 0);
    assert_eq!(product.promotions[0].tags[0], "2+1 gratis");
    assert_eq!(product.price_cents, Some(749));
    let unit = product.unit_price.as_ref().unwrap();
    assert_eq!(unit.price_cents, 62);
    assert_eq!(unit.unit.as_deref(), Some("pieces"));
}

#[tokio::test]
async fn an_untyped_nutrition_table_keeps_nulls_empty_cells_and_ragged_rows() {
    let fake = serving(PRODUCT, "product-promo.json");

    let product = fake.client().products().get("74004DSL").await.unwrap();

    let nutrition = product.nutrition.as_ref().unwrap();
    assert_eq!(nutrition.columns[1], None);
    assert_eq!(nutrition.columns[2].as_deref(), Some("Per 100 ml"));
    assert_eq!(nutrition.rows[0][1].as_deref(), Some(""));
    assert_eq!(nutrition.rows[0][5].as_deref(), Some("5.0%"));
    assert_eq!(product.promo_price_cents, Some(1004));
    assert_eq!(product.allergens.contains, ["melk"]);
}

#[tokio::test]
async fn an_unknown_sku_is_not_found() {
    let fake = serving(PRODUCT, "error-product-null.json");

    let error = fake.client().products().get("0000000XX").await.unwrap_err();

    assert_reason(&error, Reason::NotFound);
    assert_eq!(error.to_string(), "Product not found.");
    assert_eq!(error.status(), None);
}

#[tokio::test]
async fn a_response_without_the_product_field_is_invalid() {
    let fake = fake();
    fake.transport().on(PRODUCT, data("other", &json!(1)));

    let error = fake.client().products().get("771364CAN").await.unwrap_err();

    assert_reason(&error, Reason::InvalidResponse);
}

#[tokio::test]
async fn get_validates_the_sku_before_any_request() {
    let fake = fake();

    let error = fake.client().products().get("771364can").await.unwrap_err();

    assert_reason(&error, Reason::InvalidArgument);
    assert_eq!(fake.transport().request_count(), 0);
}

#[tokio::test]
async fn many_returns_the_response_order_and_drops_unknown_skus() {
    let fake = serving(PRODUCTS, "products-batch.json");
    let wanted = ["778088ZK", "0000000XX", "429024KGR", "771364CAN"];

    let products = fake.client().products().many(&wanted).await.unwrap();

    assert_eq!(variables(&fake.requests()[0]), json!({"skus": wanted}));
    assert_eq!(skus(&products), ["778088ZK", "429024KGR", "771364CAN"]);
    assert_eq!(products[1].promotions[0].id, "wa49_rollade");
    assert_eq!(products[1].promotions[0].tags, ["7,99 per 900 gram"]);
}

#[tokio::test]
async fn many_validates_before_any_request_and_accepts_fifty() {
    let fake = fake();
    let products = fake.client().products();
    let numbered =
        |count: usize| -> Vec<String> { (1..=count).map(|i| format!("{i}AB")).collect() };

    let none: [&str; 0] = [];
    for invalid in [
        products.many(&none).await,
        products.many(&["771364CAN", "771364CAN"]).await,
        products.many(&["nope"]).await,
        products.many(&numbered(51)).await,
    ] {
        assert_reason(&invalid.unwrap_err(), Reason::InvalidArgument);
    }
    assert_eq!(fake.transport().request_count(), 0);

    fake.seed_products(&[]);
    assert_eq!(products.many(&numbered(50)).await.unwrap().len(), 0);
    assert_eq!(fake.transport().request_count(), 1);
}

#[tokio::test]
async fn many_rejects_a_malformed_list() {
    for products in [json!("x"), Value::Null] {
        let fake = fake();
        fake.transport().on(PRODUCTS, data("products", &products));

        let error = fake
            .client()
            .products()
            .many(&["771364CAN"])
            .await
            .unwrap_err();

        assert_reason(&error, Reason::InvalidResponse);
    }
}

#[tokio::test]
async fn suggest_maps_keywords() {
    let fake = serving(SEARCH_SUGGESTIONS, "suggestions.json");

    let suggestions = fake.client().products().suggest(" mel ").await.unwrap();

    assert_eq!(
        variables(&fake.requests()[0]),
        json!({"input": {"searchTerms": "mel"}})
    );
    assert_eq!(suggestions.len(), 5);
    assert_eq!(suggestions[1].query, "halfvolle melk");
    assert_eq!(
        suggestions[1].display_text.as_deref(),
        Some("halfvolle melk")
    );
}

#[tokio::test]
async fn suggest_validates_and_tolerates_no_keywords() {
    let fake = fake();

    let error = fake.client().products().suggest("  ").await.unwrap_err();
    assert_reason(&error, Reason::InvalidArgument);
    assert_eq!(fake.transport().request_count(), 0);

    fake.respond(
        SEARCH_SUGGESTIONS,
        "searchSuggestions",
        &json!({"keywords": null}),
    );
    assert_eq!(
        fake.client().products().suggest("mel").await.unwrap().len(),
        0
    );
}

#[tokio::test]
async fn malformed_products_are_invalid_responses() {
    let cases = [
        json!({"sku": 5, "title": "x"}),
        json!({"sku": "1AB"}),
        json!({"sku": "1AB", "title": "x", "price": "free"}),
        json!({"sku": "1AB", "title": "x", "promotions": "none"}),
        json!({"sku": "1AB", "title": "x", "promotions": [{"tags": []}]}),
        json!({"sku": "1AB", "title": "x", "availability": "yes"}),
    ];

    for card in cases {
        let fake = fake();
        fake.seed_search(&[card], None, 0);

        let error = fake
            .client()
            .products()
            .search(&SearchOptions::new("x").unwrap())
            .await
            .unwrap_err();

        assert_reason(&error, Reason::InvalidResponse);
    }
}

#[tokio::test]
async fn a_missing_count_or_search_object_is_invalid() {
    for value in [json!({"products": []}), Value::Null] {
        let fake = fake();
        fake.respond(SEARCH_PRODUCTS, "searchProducts", &value);

        let error = fake
            .client()
            .products()
            .search(&SearchOptions::new("x").unwrap())
            .await
            .unwrap_err();

        assert_reason(&error, Reason::InvalidResponse);
    }
}

fn page(count: u64, start: u64, skus: &[&str]) -> jumbo::support::HttpResponse {
    let cards: Vec<Value> = skus
        .iter()
        .map(|sku| ProductFactory::card(sku, "T", 1, None, &[]))
        .collect();

    data(
        "searchProducts",
        &json!({"count": count, "start": start, "products": cards}),
    )
}

async fn collect(fake: &FakeJumbo, options: SearchOptions, max_pages: u32) -> Vec<String> {
    let mut iter = fake
        .client()
        .products()
        .iterate(options, max_pages)
        .unwrap();
    let mut skus = Vec::new();
    while let Some(product) = iter.next().await {
        skus.push(product.unwrap().sku);
    }

    skus
}

#[tokio::test]
async fn iterate_walks_pages_by_returned_count_and_deduplicates() {
    let fake = fast();
    fake.transport()
        .on(SEARCH_PRODUCTS, page(5, 0, &["1AB", "2AB"]));
    fake.transport()
        .on(SEARCH_PRODUCTS, page(5, 2, &["2AB", "3AB", "4AB"]));

    let skus = collect(&fake, options("x", 2), 5).await;

    assert_eq!(skus, ["1AB", "2AB", "3AB", "4AB"]);
    let offsets: Vec<Value> = fake
        .requests()
        .iter()
        .map(|request| variables(request)["input"]["offSet"].clone())
        .collect();
    assert_eq!(offsets, [json!(0), json!(2)]);
}

#[tokio::test]
async fn iterate_stops_at_max_pages_on_an_empty_page_and_is_lazy() {
    let fake = fast();
    for (start, sku) in [(0, "1AB"), (1, "2AB"), (2, "3AB")] {
        fake.transport().queue(page(100, start, &[sku]));
    }

    let mut iter = fake
        .client()
        .products()
        .iterate(options("x", 1), 2)
        .unwrap();
    assert_eq!(fake.transport().request_count(), 0);
    let mut skus = Vec::new();
    while let Some(product) = iter.next().await {
        skus.push(product.unwrap().sku);
    }

    assert_eq!(skus, ["1AB", "2AB"]);
    assert_eq!(fake.transport().request_count(), 2);

    let empty = fast();
    empty.seed_search(&[], Some(10), 0);
    assert_eq!(collect(&empty, options("x", 25), 5).await.len(), 0);
    assert_eq!(empty.transport().request_count(), 1);
}

#[tokio::test]
async fn iterate_has_a_hard_cap_and_validates_eagerly() {
    let fake = fake();
    let products = fake.client().products();
    let options = SearchOptions::new("x").unwrap();

    assert_reason(
        &products.iterate(options.clone(), 0).unwrap_err(),
        Reason::InvalidArgument,
    );
    let error = products.iterate(options, 21).unwrap_err();
    assert_reason(&error, Reason::InvalidArgument);
    assert_eq!(error.to_string(), "The maxPages must be between 1 and 20.");
    assert_eq!(fake.transport().request_count(), 0);

    let endless = fast();
    for start in 0..20_u64 {
        endless
            .transport()
            .queue(page(1000, start, &[&format!("{start}AB")]));
    }
    let all = collect(&endless, options_one(), 20).await;
    assert_eq!(all.len(), 20);
    assert_eq!(endless.transport().request_count(), 20);
}

fn options_one() -> SearchOptions {
    options("x", 1)
}

#[tokio::test]
async fn an_error_ends_the_iteration() {
    let fake = fast();
    fake.transport().on_error(SEARCH_PRODUCTS);
    fake.transport().on_error(SEARCH_PRODUCTS);
    let mut iter = fake
        .client()
        .products()
        .iterate(options("x", 1), 3)
        .unwrap();

    let first = iter.next().await.unwrap();

    assert_reason(&first.unwrap_err(), Reason::Connection);
    assert!(iter.next().await.is_none());
    assert!(format!("{iter:?}").contains("ProductIter"));
}

#[tokio::test]
async fn the_fake_factories_produce_mappable_cards() {
    let fake = fake();
    fake.seed_search(
        &[ProductFactory::card(
            "1AB",
            "Promo Melk",
            300,
            Some(250),
            &[ProductFactory::promotion("9", "2 voor 1")],
        )],
        None,
        0,
    );

    let page = fake
        .client()
        .products()
        .search(&SearchOptions::new("x").unwrap())
        .await
        .unwrap();

    let product = &page.products[0];
    assert_eq!(product.promo_price_cents, Some(250));
    assert_eq!(product.promotions[0].tags, ["2 voor 1"]);
    assert_eq!(
        product.url.as_deref(),
        Some("https://www.jumbo.com/producten/promo-melk-1AB")
    );
}
