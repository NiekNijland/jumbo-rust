---
title: Testing
weight: 6
---

## In your application

Enable the `testing` feature. `testing::FakeJumbo` builds a real `Jumbo` wired to a scripted transport and a clock that records sleeps, so your code runs through the real validation, mapping and resilience layers without network or sleeping:

```rust
use jumbo::SearchOptions;
use jumbo::testing::{FakeJumbo, PRODUCT, ProductFactory, StoreFactory};

# #[tokio::main(flavor = "current_thread")]
# async fn main() -> Result<(), jumbo::Error> {
let fake = FakeJumbo::new();

fake.seed_search(&[ProductFactory::card("771364CAN", "Jumbo Halfvolle Melk 2 L", 199, None, &[])], Some(40), 0);
fake.seed_product(Some(&ProductFactory::detail("771364CAN", "Jumbo Halfvolle Melk 2 L", 199)));
fake.seed_product(None);                                  // the next product request is not_found
fake.seed_stores(&[StoreFactory::item("8041", "Jumbo Utrecht", "0.55")], None, 1, 0);
fake.seed_graphql_error(PRODUCT, "UNAUTHENTICATED");

let client = fake.client();
let page = client.products().search(&SearchOptions::new("melk")?).await?;
assert_eq!(page.count, 40);

fake.transport().requests();   // recorded HttpRequest values (method, url, headers, body)
fake.clock().sleeps_millis();  // exact sleep durations in milliseconds, nothing is slept
# Ok(())
# }
```

All requests go to one endpoint, so scripted answers are routed by operation name (the `PRODUCT` constant is `SdkProduct`). Every `seed_...` helper has a matching raw factory: `ProductFactory`, `PromotionFactory`, `StoreFactory`, `RecipeFactory`. A request without a scripted answer fails with a connection error instead of reaching the network. `FakeJumbo::at(now, config)` takes the clock start and a `Config` (for example a request interval of zero).

`fake.transport()` queues responses per operation (`on`, `on_error`, `on_failure`, `on_responder`) or globally (`queue`, `queue_error`, `queue_failure`, `queue_responder`) and records every request (`requests`, `requests_for`, `request_count`). `FakeTransport` and `FakeClock` also work on their own: pass them to `Jumbo::builder()`.

## This crate's tests

```bash
scripts/check.sh                 # fmt, clippy, nextest, doctests, rustdoc, deny, machete, typos
FULL=1 scripts/check.sh          # plus cargo llvm-cov with the 85% floor
cargo nextest run --all-features # the offline suite only
```

The suite covers the transport and its resilience rules (exact sleep sequences, request spacing, long `Retry-After` returned not slept, 403 and challenges never retried, size limit), GraphQL error mapping and redaction, every resource, the DST conversion of opening hours, configuration, the fakes, the default transport against a local server and the golden files.

### Fixtures

`tests/fixtures/` holds real, anonymous captures of December 2026 (search, product, batch, categories, promotions, stores, recipes and the error bodies), trimmed and pretty printed. They are not edited or re-recorded; the tests map them through the real client.

### Golden files

`golden/` contains canonical JSON produced from the fixtures through the real client, with the clock fixed at 2026-12-08T12:00:00Z: `product-page.json`, `product.json`, `products-many.json`, `suggestions.json`, `categories-tree.json`, `category-products.json`, `promotions-current.json`, `promotion.json`, `stores-near.json`, `store.json`, `recipes-search.json` and `recipe.json`. Keys are camelCase in declaration order, 2-space indent, UTF-8 with unescaped slashes and unicode, numbers keep their upstream form, trailing newline. The `golden` tests assert that the implementation reproduces them byte for byte. The other ports produce the same files; regenerate with `UPDATE_GOLDEN=1 cargo test --all-features --test suite golden` only for an intended change.

### Live tests

Live tests are opt-in and never run by default:

```bash
JUMBO_LIVE_TESTS=1 cargo test --all-features --test live -- --ignored --test-threads=1 --nocapture
```

Without `JUMBO_LIVE_TESTS=1` they return early and pass, so check that they really ran (with `--nocapture` each test prints a `live:` line). They are anonymous and read-only, use the default honest `User-Agent` and request spacing with an extra pause after each test, and make about 13 requests: search and suggestions, a product and a batch, an unknown product, the category tree and a category, the promotion tab and a promotion, stores near Utrecht and one store, recipes search and one recipe. If Jumbo blocks a request, the run stops and does not retry.
