---
title: Usage
weight: 3
---

Prices are integer cents, ids are strings, and optional values are `None` when upstream sends nothing usable. Every call validates its arguments before any request and fails with an `Error` of reason `invalid_argument`. All examples assume `let jumbo = Jumbo::new()?;` inside an async function.

## Products

```rust,no_run
use jumbo::{Jumbo, SearchOptions, Sort};

# async fn run(jumbo: Jumbo) -> Result<(), jumbo::Error> {
let options = SearchOptions::new("melk")?
    .with_offset(0)
    .with_limit(25)?
    .with_sort(Sort::PriceAsc)
    .with_only_promotions(false);
let page = jumbo.products().search(&options).await?;
page.products;      // Vec<ProductSummary>, de-duplicated by sku
page.count;         // total number of matches
page.has_next_page;

let mut iter = jumbo.products().iterate(SearchOptions::new("melk")?, 3)?;
while let Some(product) = iter.next().await {
    // lazy; at most 20 pages, whatever you pass
    println!("{}", product?.title);
}

let product = jumbo.products().get("771364CAN").await?;                   // ean, categories, ingredients, allergens, nutrition, images, ...
let products = jumbo.products().many(&["771364CAN", "778088ZK"]).await?;  // 1 to 50 distinct skus; unknown skus are dropped
let suggestions = jumbo.products().suggest("mel").await?;                 // Vec<Suggestion>
# Ok(())
# }
```

- `SearchOptions::new` trims the query and fails when it is blank or longer than 200 characters; `with_limit` takes 1 to 100. `limit` is soft upstream: a page can hold a few more products.
- Sorts: `PriceAsc`, `PriceDesc`, `PricePerUnitAsc`, `RankA`, `RankB`.
- A sku looks like `771364CAN` (digits followed by 2 to 5 capital letters).
- `get` of an unknown sku fails with `not_found`.
- `iterate` validates `max_pages` (1 to 20) when it is called, and an error from a page ends the stream.

## Categories

```rust,no_run
# use jumbo::Jumbo;
# async fn run(jumbo: Jumbo) -> Result<(), jumbo::Error> {
let tree = jumbo.categories().tree(2).await?;                                // Vec<CategoryNode>, depth 1 to 4
let page = jumbo.categories().products("1460967906576", 0, 25).await?;      // by category id, never by path
# Ok(())
# }
```

The tree carries names and paths but no ids. Take category ids from `Product::categories` (`ProductCategory` has `id`, `name` and `path`).

## Promotions

```rust,no_run
# use jumbo::Jumbo;
# async fn run(jumbo: Jumbo) -> Result<(), jumbo::Error> {
let periods = jumbo.promotions().current().await?;       // Vec<PromotionPeriod> of the "actieprijs" tab, with promotion summaries
let promotion = jumbo.promotions().get("3022915").await?; // Promotion: dates, tags and the covered skus
# Ok(())
# }
```

The tab is a curated selection. Resolve the skus of a promotion with `products().many`.

## Stores

```rust,no_run
# use jumbo::Jumbo;
# async fn run(jumbo: Jumbo) -> Result<(), jumbo::Error> {
let page = jumbo.stores().near(52.0919, 5.1229, 0).await?;    // ten per page, nearest first; coordinates are sent as strings
let monday = page.stores[0].opening_hours.day("monday");      // DayHours: opens_at_utc, closes_at_utc, opens_at, closes_at
let store = jumbo.stores().get("4735").await?;                // adds phone and facilities
# Ok(())
# }
```

Jumbo sends hours as real UTC. `opens_at_utc` and `closes_at_utc` are those values as `HH:MM`; `opens_at` and `closes_at` are the Europe/Amsterdam local times for the next occurrence of that weekday on or after the current date, using the European summer time rule and the injected clock. `exceptions` lists special days (holidays) as UTC timestamps. A store id is not unique per address: a store and its online fulfilment node can share one.

## Recipes

```rust,no_run
# use jumbo::Jumbo;
# async fn run(jumbo: Jumbo) -> Result<(), jumbo::Error> {
let page = jumbo.recipes().search("pasta", 0, 10).await?;       // limit 1 to 50
let recipe = jumbo.recipes().get("1001408", Some(4)).await?;    // ingredients carry a purchasable product (or None)
# Ok(())
# }
```

## Serialising

Every result implements `serde::Serialize` with camelCase keys in declaration order. `jumbo::to_canonical_json(&value)` produces the canonical form used by the `golden/` files.
