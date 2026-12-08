//! Opt-in live checks. They are anonymous and read-only, run at low volume with the default
//! honest user agent and the default request spacing, and stop on any block or challenge instead
//! of working around it. For personal use only.
//!
//! Run with `JUMBO_LIVE_TESTS=1 cargo test --all-features --test live -- --ignored --test-threads=1`.
//! Without the variable the tests return early, so check that they print their `live:` lines.
#![cfg(test)]
#![cfg(feature = "testing")]

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use jumbo::{Error, Jumbo, Reason, SearchOptions};

const SKU: &str = "771364CAN";
const CATEGORY_ID: &str = "1460967906576";

static BLOCKED: AtomicBool = AtomicBool::new(false);

fn enabled() -> bool {
    if !std::env::var("JUMBO_LIVE_TESTS").is_ok_and(|value| value == "1") {
        eprintln!(
            "Opt in with JUMBO_LIVE_TESTS=1. Live tests only read public Jumbo data, for personal use."
        );

        return false;
    }
    if BLOCKED.load(Ordering::SeqCst) {
        eprintln!(
            "Jumbo blocked, challenged or reset a request earlier in this run. Stopping, not working around it."
        );

        return false;
    }

    true
}

/// Unwraps a live result. An `access_denied` or `connection` error (a reset or stall at the edge
/// counts as a block) stops the remaining tests.
fn live<T>(result: Result<T, Error>) -> T {
    match result {
        Ok(value) => value,
        Err(error) => {
            if matches!(error.reason(), Reason::AccessDenied | Reason::Connection) {
                BLOCKED.store(true, Ordering::SeqCst);
            }

            panic!("live request failed: {error:?}");
        }
    }
}

/// Pauses between tests so the whole run stays at a low request rate.
async fn pause() {
    tokio::time::sleep(Duration::from_secs(2)).await;
}

fn is_sku(value: &str) -> bool {
    value.len() >= 3
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || b.is_ascii_uppercase())
}

#[tokio::test]
#[ignore = "talks to the real Jumbo services; opt in with JUMBO_LIVE_TESTS=1"]
async fn live_search_and_suggest() {
    if !enabled() {
        return;
    }
    let jumbo = Jumbo::new().unwrap();

    let options = SearchOptions::new("melk").unwrap().with_limit(5).unwrap();
    let page = live(jumbo.products().search(&options).await);
    eprintln!(
        "live: search melk returned {} of {}",
        page.products.len(),
        page.count
    );

    assert!(page.count > 0);
    assert_ne!(page.products.len(), 0);
    assert!(is_sku(&page.products[0].sku), "{}", page.products[0].sku);
    assert!(page.products[0].price_cents.is_some());
    assert_ne!(live(jumbo.products().suggest("mel").await).len(), 0);
    pause().await;
}

#[tokio::test]
#[ignore = "talks to the real Jumbo services; opt in with JUMBO_LIVE_TESTS=1"]
async fn live_product_detail_and_batch() {
    if !enabled() {
        return;
    }
    let jumbo = Jumbo::new().unwrap();

    let product = live(jumbo.products().get(SKU).await);
    eprintln!("live: product {SKU} is {}", product.title);

    assert_eq!(product.sku, SKU);
    assert_ne!(product.title, "");
    assert_ne!(product.categories.len(), 0);
    assert_eq!(live(jumbo.products().many(&[SKU]).await)[0].sku, SKU);
    pause().await;
}

#[tokio::test]
#[ignore = "talks to the real Jumbo services; opt in with JUMBO_LIVE_TESTS=1"]
async fn live_an_unknown_product_is_not_found() {
    if !enabled() {
        return;
    }

    let result = Jumbo::new().unwrap().products().get("0000000XX").await;

    let error = result.unwrap_err();
    if matches!(error.reason(), Reason::AccessDenied | Reason::Connection) {
        BLOCKED.store(true, Ordering::SeqCst);
    }
    eprintln!("live: unknown product answered with {}", error.reason());
    assert_eq!(error.reason(), Reason::NotFound, "{error:?}");
    assert_eq!(error.message(), "Product not found.");
    pause().await;
}

#[tokio::test]
#[ignore = "talks to the real Jumbo services; opt in with JUMBO_LIVE_TESTS=1"]
async fn live_categories_tree_and_category_products() {
    if !enabled() {
        return;
    }
    let jumbo = Jumbo::new().unwrap();

    let tree = live(jumbo.categories().tree(2).await);
    eprintln!("live: category tree has {} top level nodes", tree.len());
    assert_ne!(tree.len(), 0);
    assert_ne!(tree[0].name, "");

    let page = live(jumbo.categories().products(CATEGORY_ID, 0, 5).await);
    assert_ne!(page.products.len(), 0);
    pause().await;
}

#[tokio::test]
#[ignore = "talks to the real Jumbo services; opt in with JUMBO_LIVE_TESTS=1"]
async fn live_promotions_current_and_detail() {
    if !enabled() {
        return;
    }
    let jumbo = Jumbo::new().unwrap();

    let periods = live(jumbo.promotions().current().await);
    eprintln!("live: {} promotion periods", periods.len());
    assert_ne!(periods.len(), 0);
    let first = periods
        .iter()
        .flat_map(|period| period.promotions.iter())
        .next()
        .unwrap();

    assert_eq!(live(jumbo.promotions().get(&first.id).await).id, first.id);
    pause().await;
}

#[tokio::test]
#[ignore = "talks to the real Jumbo services; opt in with JUMBO_LIVE_TESTS=1"]
async fn live_stores_near_utrecht_and_detail() {
    if !enabled() {
        return;
    }
    let jumbo = Jumbo::new().unwrap();

    let page = live(jumbo.stores().near(52.0919, 5.1229, 0).await);
    eprintln!("live: {} stores in total near Utrecht", page.total_count);

    assert_ne!(page.stores.len(), 0);
    assert_eq!(page.stores[0].opening_hours.days().count(), 7);
    assert_eq!(live(jumbo.stores().get("4735").await).id, "4735");
    pause().await;
}

#[tokio::test]
#[ignore = "talks to the real Jumbo services; opt in with JUMBO_LIVE_TESTS=1"]
async fn live_recipes_search_and_detail() {
    if !enabled() {
        return;
    }
    let jumbo = Jumbo::new().unwrap();

    let page = live(jumbo.recipes().search("pasta", 0, 3).await);
    eprintln!("live: recipe search returned {}", page.recipes.len());
    assert_ne!(page.recipes.len(), 0);

    let recipe = live(jumbo.recipes().get(&page.recipes[0].id, Some(4)).await);
    assert_eq!(recipe.id, page.recipes[0].id);
    assert_ne!(recipe.ingredients.len(), 0);
    pause().await;
}
