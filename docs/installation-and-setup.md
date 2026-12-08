---
title: Installation and setup
weight: 2
---

Requires Rust 1.89 or newer. The crate is not published on crates.io; depend on it from GitHub:

```toml
[dependencies]
jumbo = { git = "https://github.com/NiekNijland/jumbo-rust", tag = "v0.1.0" }
tokio = { version = "1", features = ["macros", "rt-multi-thread"] }
```

Dependencies: `reqwest` (rustls) for HTTP, `tokio`, `serde` and `serde_json` (with `preserve_order`), `indexmap` and `time`. For personal use only, see the notice in the [introduction](introduction.md).

## Building a client

```rust,no_run
use std::time::Duration;

use jumbo::{Config, Jumbo};

# fn run() -> Result<(), jumbo::Error> {
let jumbo = Jumbo::with_config(
    Config::new()
        .with_user_agent("my-app/1.0 (read-only)")
        .with_client_name("my-app")
        .with_request_interval(Duration::from_millis(1000)),
)?;
# Ok(())
# }
```

| Option | Default | Meaning |
|---|---|---|
| `with_user_agent` | `jumbo-rust/0.1.0 (read-only)` | `User-Agent` of every request. Keep it honest and descriptive and do not put a URL in it (Jumbo's edge resets those). Browser-like values are refused |
| `with_client_name` | `jumbo-rust` | Sent as `apollographql-client-name`. Names starting with `jumbo_` (Jumbo's own apps) are refused |
| `with_client_version` | the crate version | Sent as `apollographql-client-version` |
| `with_timeout` | 20 s | Whole request |
| `with_connect_timeout` | 5 s | Connect timeout |
| `with_read_attempts` | 2 | Attempts for reads, clamped to 1-3 |
| `with_request_interval` | 300 ms | Minimum time between two requests of one client, zero disables, at most 60 s |
| `with_base_url` | `https://www.jumbo.com` | Origin of the endpoint, for tests and proxies; http or https, no credentials, query or fragment. Only `/api/graphql` is ever requested |

Invalid values fail when the client is built with an error of reason `configuration`.

`Jumbo::builder()` also accepts a custom `transport` and `clock`:

```rust,no_run
use std::sync::Arc;

use jumbo::support::ReqwestTransport;
use jumbo::{Config, Jumbo};

# fn run() -> Result<(), jumbo::Error> {
let config = Config::new();
let jumbo = Jumbo::builder()
    .transport(Arc::new(ReqwestTransport::new(&config)?))
    .config(config)
    .build()?;
# Ok(())
# }
```

Jumbo's edge resets connections that use a default or generic user agent (for example `curl/` or `python-requests/`) and may refuse non-Dutch networks. A `connection` error that persists is most often one of those two.

## HTTP transport

`ReqwestTransport` is the default: redirects and cookies are disabled, gzip is accepted, and bodies over 8,000,000 bytes are cut off while downloading.

Implement the `Transport` trait (`send(HttpRequest) -> BoxFuture<Result<HttpResponse, TransportError>>`) for another client. It must perform exactly one request, not follow redirects or retry, return error statuses as responses, and return `TransportError::Connection` (without URLs or secrets in the message) when no response arrived, or `TransportError::TooLarge` above the size limit.
