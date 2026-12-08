//! The category tree, category products and promotions.

use jumbo::Reason;
use jumbo::testing::{
    CATEGORIES_TREE, PROMOTION, PROMOTION_TAB, ProductFactory, PromotionFactory, SEARCH_PRODUCTS,
};
use serde_json::json;

use super::common::{assert_reason, data, fake, serving, variables};

#[tokio::test]
async fn the_category_tree_is_mapped_and_requests_the_depth() {
    let fake = serving(CATEGORIES_TREE, "categories-tree.json");

    let tree = fake.client().categories().tree(4).await.unwrap();

    assert_eq!(
        variables(&fake.requests()[0]),
        json!({"depth": 4, "megaMenuEnabled": true})
    );
    assert_eq!(tree[0].name, "Kerst");
    assert_eq!(
        tree[0].path.as_deref(),
        Some("/inspiratie/kerst/assortiment")
    );
    assert_eq!(tree[0].children.len(), 0);
    assert_eq!(tree[2].name, "Aardappelen, groente en fruit");
    assert_eq!(tree[2].children[2].name, "Aardappelen");
    assert_eq!(
        tree[2].children[2].children[0].name,
        "Ongeschilde aardappelen"
    );
}

#[tokio::test]
async fn the_tree_depth_is_validated_and_a_missing_tree_is_invalid() {
    let fake = fake();

    for depth in [0, 5] {
        let error = fake.client().categories().tree(depth).await.unwrap_err();
        assert_reason(&error, Reason::InvalidArgument);
    }
    assert_eq!(fake.transport().request_count(), 0);

    fake.transport()
        .on(CATEGORIES_TREE, data("other", &json!([])));
    let error = fake.client().categories().tree(2).await.unwrap_err();
    assert_reason(&error, Reason::InvalidResponse);
}

#[tokio::test]
async fn an_empty_or_null_tree_is_an_empty_list() {
    let fake = fake();
    fake.seed_categories(&[]);
    assert_eq!(fake.client().categories().tree(2).await.unwrap().len(), 0);

    fake.transport()
        .on(CATEGORIES_TREE, data("categoriesTree", &json!(null)));
    assert_eq!(fake.client().categories().tree(2).await.unwrap().len(), 0);
}

#[tokio::test]
async fn category_products_search_by_category_id() {
    let fake = serving(SEARCH_PRODUCTS, "search-category.json");

    let page = fake
        .client()
        .categories()
        .products("1460967906576", 0, 3)
        .await
        .unwrap();

    assert_eq!(
        variables(&fake.requests()[0]),
        json!({"input": {"searchType": "category", "searchTerms": "1460967906576", "offSet": 0, "limit": 3}})
    );
    assert_eq!(page.products.len(), 3);
    assert!(page.count > 0);
}

#[tokio::test]
async fn category_products_validate_before_any_request() {
    let fake = fake();
    let categories = fake.client().categories();

    for result in [
        categories.products("/producten/zuivel", 0, 25).await,
        categories.products("1460967906576", 0, 101).await,
        categories.products("1460967906576", 0, 0).await,
    ] {
        assert_reason(&result.unwrap_err(), Reason::InvalidArgument);
    }
    assert_eq!(fake.transport().request_count(), 0);
}

#[tokio::test]
async fn the_promotion_tab_maps_periods_with_dates_and_tags() {
    let fake = serving(PROMOTION_TAB, "promotion-tab.json");

    let periods = fake.client().promotions().current().await.unwrap();

    assert_eq!(variables(&fake.requests()[0]), json!({"id": "actieprijs"}));
    assert_eq!(periods[0].id, "actieprijs_20261202-20261208");
    assert_eq!(periods[0].starts_on.as_deref(), Some("2026-12-02"));
    assert_eq!(periods[0].ends_on.as_deref(), Some("2026-12-08"));
    assert_eq!(periods[0].promotions[0].id, "wa45_spellen");
    assert_eq!(
        periods[0].promotions[0].tags,
        ["50% korting", "Online spellen spelen"]
    );
    assert_eq!(periods[0].promotions[1].subtitle, None);
    assert_eq!(
        periods[0].promotions[1].url.as_deref(),
        Some("https://www.jumbo.com/aanbiedingen/alle-gourmet-of-pizzarette/3022726")
    );
}

#[tokio::test]
async fn the_factory_runtime_maps_through_the_client() {
    let fake = fake();
    fake.seed_promotion_tab(&[PromotionFactory::runtime(
        "actieprijs_20261202-20261208",
        "Nu in de aanbieding",
        &[],
    )]);

    let periods = fake.client().promotions().current().await.unwrap();

    assert_eq!(periods.len(), 1);
    assert_eq!(periods[0].promotions[0].id, "3022915");
}

#[tokio::test]
async fn a_missing_tab_is_invalid() {
    let fake = fake();
    fake.transport()
        .on(PROMOTION_TAB, data("promotionTab", &json!(null)));

    let error = fake.client().promotions().current().await.unwrap_err();

    assert_reason(&error, Reason::InvalidResponse);
}

#[tokio::test]
async fn a_promotion_maps_dates_tags_and_skus() {
    let fake = serving(PROMOTION, "promotion-detail.json");

    let promotion = fake.client().promotions().get("3022915").await.unwrap();

    assert_eq!(variables(&fake.requests()[0]), json!({"id": "3022915"}));
    assert_eq!(promotion.group.as_deref(), Some("Week"));
    assert_eq!(promotion.is_kies_and_mix, Some(false));
    assert_eq!(
        promotion.starts_at.as_deref(),
        Some("2026-12-02T00:01:00+01:00")
    );
    assert_eq!(promotion.tags, ["1+1 gratis"]);
    assert_eq!(
        promotion.skus,
        [
            "584567KGR",
            "337890KGR",
            "532616KGR",
            "337888KGR",
            "584558KGR"
        ]
    );
}

#[tokio::test]
async fn an_unknown_promotion_is_not_found_and_ids_are_validated() {
    let fake = serving(PROMOTION, "promotion-null.json");

    let error = fake.client().promotions().get("999").await.unwrap_err();
    assert_reason(&error, Reason::NotFound);
    assert_eq!(error.to_string(), "Promotion not found.");

    let before = fake.transport().request_count();
    let error = fake.client().promotions().get("bad id!").await.unwrap_err();
    assert_reason(&error, Reason::InvalidArgument);
    assert_eq!(fake.transport().request_count(), before);

    fake.transport()
        .on(PROMOTION, super::common::ok(&json!({"data": {}})));
    let error = fake.client().promotions().get("3022915").await.unwrap_err();
    assert_reason(&error, Reason::InvalidResponse);
}

#[tokio::test]
async fn the_promotion_factory_detail_maps_through_the_client() {
    let fake = fake();
    fake.seed_promotion(Some(&PromotionFactory::detail("55", &["1AB"])));

    let promotion = fake.client().promotions().get("55").await.unwrap();

    assert_eq!(promotion.skus, ["1AB"]);
    assert_eq!(ProductFactory::card("1AB", "T", 1, None, &[])["sku"], "1AB");
}
