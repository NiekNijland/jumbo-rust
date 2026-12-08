# Changelog

All notable changes to `jumbo` will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## Unreleased

## 0.1.0 - Unreleased

### Added

- Unofficial, anonymous, read-only async client for the GraphQL endpoint behind jumbo.com, for personal use: `products()` (search, lazy paging, detail, batch, suggestions), `categories()` (tree, products of a category), `promotions()` (the curated tab, detail), `stores()` (nearby search, detail, opening hours with Europe/Amsterdam local times) and `recipes()` (search, detail with purchasable ingredient products).
- Honest identification: a `User-Agent` (`jumbo-rust/0.1.0 (read-only)`) and Apollo client name that name this crate; browser-like user agents and Jumbo's own client names are refused.
- Resilience: bounded read retries, `Retry-After` handling, request spacing (`with_request_interval`), no redirects, blocks and challenges are reported and never retried or bypassed.
- A single `Error` type with a `Reason`, optional HTTP status and `retry_after`; upstream messages and stack traces never reach callers.
- Pluggable `Transport` (reqwest with rustls by default) and `Clock`.
- `testing` feature with `FakeJumbo`, a scripted transport, a recording clock and factories.
- Canonical JSON serialisation (`to_canonical_json`) and `golden/` files shared with the other language ports.
