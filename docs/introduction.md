---
title: Introduction
weight: 1
---

> **For personal use only.** Jumbo's terms of use restrict automated access to its website and apps. This is an unofficial hobby client for personal, low-volume use. It is anonymous, never logs in, never touches the mobile app API and never works around bot protection. It is not affiliated with Jumbo Supermarkten. You are responsible for following Jumbo's terms.

Unofficial, anonymous, read-only async Rust client for the GraphQL endpoint behind `jumbo.com`.

- Searches products (keyword, optional sort and promotion filter), reads product detail (ingredients, allergens, nutrition table, images, manufacturer, quantity limits), batches up to 50 products by sku and suggests search keywords.
- Reads the category tree and the products of a category, the curated promotion tab and promotion detail, stores with opening hours (nearby search and one store) and recipes (search and detail, with ingredients mapped to purchasable products).
- Stays anonymous and read-only: no login, no basket, no list, no checkout, no personal prices, no writes. One POST endpoint with fixed query documents.
- Retries reads in a bounded way, spaces requests, and reports a block or bot challenge instead of working around it ([Resilience](resilience.md)).
- Pluggable HTTP transport and clock, so tests never need the network ([Testing](testing.md)).

```rust,no_run
use jumbo::Jumbo;

# async fn run() -> Result<(), jumbo::Error> {
let jumbo = Jumbo::new()?;
println!("{}", jumbo.products().get("771364CAN").await?.title);
# Ok(())
# }
```

This is the Rust member of a family of packages that share one behaviour (the Jumbo spec). Field names, error reasons, validation bounds and the `golden/` files are identical to the PHP port (`jumbo-php`); idioms differ.

## User-Agent

Jumbo's edge resets connections whose `User-Agent` is a default or generic one (such as `curl/` or `python-requests/`), and also ones that contain a URL (for example `my-app/1.0 (+https://example.com)`). The default is `jumbo-rust/0.1.0 (read-only)`, which is honest and descriptive and is answered normally. If you set your own user agent, keep it short, say what your application is and avoid a URL.

## Idioms and deviations from the shared specification

| Specification | Rust |
|---|---|
| `Transport` and clock | The `Transport` and `Clock` traits (boxed futures), injected through `Jumbo::builder()` |
| Error `reason` string | `Error::reason()` is the `Reason` enum; `Reason::as_str()` (and `Display`) is the snake_case string |
| `invalid_argument` | An `Error` with `Reason::InvalidArgument` |
| Config names in snake_case | `Config::new().with_user_agent(..)`, `with_client_name`, `with_client_version`, `with_timeout`, `with_connect_timeout`, `with_read_attempts`, `with_request_interval`, `with_base_url`; timeouts and the interval are `Duration` values |
| Prices | Integer cents (`price_cents`) |
| Search arguments | A validated `SearchOptions` value (`SearchOptions::new(query)?.with_limit(10)?`) |
| Optional and default arguments | There are none: pass every argument. The usual defaults are constants: `DEFAULT_SEARCH_LIMIT` (25), `DEFAULT_TREE_DEPTH` (2), `DEFAULT_CATEGORY_LIMIT` (25), `DEFAULT_RECIPE_LIMIT` (10) and `DEFAULT_ITERATE_PAGES` (5) |
| Lazy paging | `Products::iterate` returns a `ProductIter`; call `iter.next().await` until it returns `None` |
| Numbers that keep their upstream form | `Option<serde_json::Number>` (`latitude`, `distance_km`, `net_content`, `calories`, rating and quantity limits) |
| Opening hours by weekday | `OpeningHours` is an ordered map of the seven weekdays; use `day("monday")` or `days()` |

Deviations from the PHP port, all about types the language makes unrepresentable:

- Offsets, pages, limits, depths and portions are unsigned (`u64` or `u32`), so a negative value cannot be passed and "The offset must be 0 or more." never occurs. Likewise "The search terms must be valid UTF-8 text." and "Product skus must be strings." cannot occur, because the arguments are `&str`.
- A negative `start`, `page` or similar upstream value falls back to the requested offset or page instead of being reported as is.
- A `FakeTransport` without a scripted reply answers with a connection error instead of raising a logic error.

## Not supported on purpose

Login of any kind, basket, lists, checkout, orders, personal offers, the mobile app API, introspection, and any endpoint that is not listed in [Usage](usage.md).
