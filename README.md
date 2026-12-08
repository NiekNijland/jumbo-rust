# Jumbo Rust

[![CI](https://img.shields.io/github/actions/workflow/status/NiekNijland/jumbo-rust/ci.yml?branch=main&label=ci&style=flat-square)](https://github.com/NiekNijland/jumbo-rust/actions/workflows/ci.yml)

> **For personal use only.** Jumbo's terms of use restrict automated access to its website and apps. This crate is an unofficial hobby client for personal, low-volume use. It reads anonymously, never logs in, never touches the mobile app API and never works around bot protection: a block is reported and stops you. It is not for commercial use, bulk collection or republishing data. You are responsible for how you use it and for following Jumbo's terms. It is not affiliated with, endorsed by or sponsored by Jumbo Supermarkten.

Unofficial, anonymous, read-only async Rust client for the GraphQL endpoint behind `jumbo.com`: product search and details, the category tree, the curated promotion tab, stores with opening hours and recipes. Tokio for async, reqwest behind an injectable transport, an injectable clock.

The endpoint is public but undocumented and can change or disappear without notice.

Requires Rust 1.89 or newer.

## Installation

The crate is not published on crates.io. Depend on it from GitHub:

```toml
[dependencies]
jumbo = { git = "https://github.com/NiekNijland/jumbo-rust", tag = "v0.1.0" }
tokio = { version = "1", features = ["macros", "rt-multi-thread"] }
```

Enable the `testing` feature in your dev-dependencies for the fakes ([Testing](docs/testing.md)):

```toml
[dev-dependencies]
jumbo = { git = "https://github.com/NiekNijland/jumbo-rust", tag = "v0.1.0", features = ["testing"] }
```

## Quick start

```rust,no_run
use jumbo::{Jumbo, SearchOptions};

#[tokio::main]
async fn main() -> Result<(), jumbo::Error> {
    let jumbo = Jumbo::new()?;

    let page = jumbo.products().search(&SearchOptions::new("melk")?.with_limit(5)?).await?;
    for product in &page.products {
        let cents = product.promo_price_cents.or(product.price_cents).unwrap_or(0);
        println!("{}: {}.{:02} EUR", product.title, cents / 100, cents % 100);
    }

    let product = jumbo.products().get("771364CAN").await?;      // detail: ingredients, allergens, nutrition
    let stores = jumbo.stores().near(52.0919, 5.1229, 0).await?; // nearest stores, hours in Europe/Amsterdam time
    let recipe = jumbo.recipes().get("1001408", Some(4)).await?; // rescaled to four persons
    println!("{} {} {}", product.title, stores.total_count, recipe.title);

    Ok(())
}
```

## What it can do

| Accessor | Methods |
|---|---|
| `products()` | `search(&SearchOptions)`, `iterate(SearchOptions, max_pages)`, `get(sku)`, `many(&skus)` (1 to 50), `suggest(terms)` |
| `categories()` | `tree(depth)`, `products(category_id, offset, limit)` |
| `promotions()` | `current()` (the curated "actieprijs" tab), `get(id)` |
| `stores()` | `near(latitude, longitude, page)` (ten per page), `get(store_id)` |
| `recipes()` | `search(query, offset, limit)`, `get(id, portions)` |

Results are typed read-only values that serialise to JSON in a stable key order. Prices are integer cents, ids are strings.

## Limits you should know

- Anonymous only: there is no basket, no shopping list, no checkout, no order history, no personal prices and no login. The mobile app API is never used.
- The promotion tab is a curated selection, not the complete promo catalogue. Use `SearchOptions::with_only_promotions(true)` to find promoted products.
- `limit` is soft upstream (a page can hold a few more products) and capped at 100 by this client. Pages are small on purpose.
- Opening hours come as real UTC from Jumbo. The client adds Europe/Amsterdam local times next to them.
- Jumbo's edge may reject non-Dutch networks and generic user agents; the client sends an honest, descriptive one without a URL (the edge resets user agents that contain a URL).

See [Data sources](docs/data-sources.md).

## Safety notes

- Everything is anonymous and read-only: one POST endpoint, `/api/graphql`, with fixed query documents. No cookie, no login, no write, no arbitrary URL fetch.
- A 403 or a challenge fails with `access_denied` and is never retried. Requests are spaced (default 300 ms) and use an honest `User-Agent` and Apollo client name that identify this crate. Browser-like user agents and the client names of Jumbo's own apps are refused by `Config`.
- Upstream error messages and stack traces are never surfaced; only a well-formed GraphQL error code is.
- Run the live tests only deliberately: they make about 13 real requests, spaced out ([Testing](docs/testing.md)).

## Errors

Every failure is a `jumbo::Error` with a `reason()` ([`Reason`](docs/resilience.md#errors)), a safe `message()`, an optional `status()` and an optional `retry_after()` in seconds:

```rust,no_run
use jumbo::{Jumbo, Reason};

# async fn run(jumbo: Jumbo) {
match jumbo.products().get("0000000XX").await {
    Ok(product) => println!("{}", product.title),
    Err(error) => match error.reason() {
        Reason::NotFound => println!("No such product"),
        Reason::RateLimited => println!("Retry in {:?} seconds", error.retry_after()),
        reason => println!("{reason}: {error}"),
    },
}
# }
```

## Testing your code

`testing::FakeJumbo` wires a real client to a scripted transport and a clock that records sleeps:

```rust
use jumbo::SearchOptions;
use jumbo::testing::{FakeJumbo, ProductFactory};

# #[tokio::main(flavor = "current_thread")]
# async fn main() -> Result<(), jumbo::Error> {
let fake = FakeJumbo::new();
fake.seed_search(&[ProductFactory::card("771364CAN", "Jumbo Halfvolle Melk 2 L", 199, None, &[])], None, 0);

let page = fake.client().products().search(&SearchOptions::new("melk")?).await?;
assert_eq!(page.products[0].price_cents, Some(199));
# Ok(())
# }
```

See [Testing](docs/testing.md).

## Documentation

[Introduction](docs/introduction.md), [Installation and setup](docs/installation-and-setup.md), [Usage](docs/usage.md), [Data sources](docs/data-sources.md), [Resilience](docs/resilience.md), [Testing](docs/testing.md), [Changelog](docs/changelog.md).

## Development

```bash
scripts/check.sh                  # fmt, clippy, nextest, doctests, rustdoc, deny, machete, typos
FULL=1 scripts/check.sh           # plus the coverage floor of 85%
cargo nextest run --all-features  # the offline suite only
```

## Changelog

Please see [CHANGELOG](CHANGELOG.md) for more information on what has changed recently.

## Security

Please see [SECURITY](SECURITY.md) for how to report vulnerabilities.

## License

The MIT License (MIT). Please see [License File](LICENSE.md) for more information.
