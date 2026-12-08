---
title: Resilience and politeness
weight: 5
---

Every request goes through one layer (`HttpClient`) with the same rules as the other ports. This client is for personal, low-volume use.

## Spacing

The request interval (default 300 ms, zero disables) is the minimum time between two requests of one client. It is measured from the end of the previous exchange, so slow responses do not add extra waiting. Spacing is per client and clones share it: share one client and cache results.

## Reads

Up to `read_attempts` attempts (default 2, clamped to 1-3):

- Connection errors are retried after `250 ms x attempt`.
- HTTP 429 and 5xx are retried only when `Retry-After` is absent or at most 2 seconds, sleeping the `Retry-After` value (default 1 second).
- A longer `Retry-After` is returned by `Error::retry_after()` and never slept. `Retry-After` accepts seconds or an HTTP date, measured against the injected clock.
- Redirects are not followed: a 3xx is an `upstream` error.

## Blocks and challenges

A 403, or a 2xx answer that is not JSON (a challenge page), fails with `access_denied` and the message "... Bypassing bot protection is not supported.". It is never retried and the client does not try to get around it. If you see it, stop, wait and reduce your volume.

## GraphQL errors

Jumbo can answer HTTP 200 with `errors` (and sometimes HTTP 400). A non-empty `errors` array fails the whole call: with `authentication` when an extension code is `UNAUTHENTICATED`, `UNAUTHORIZED` or `FORBIDDEN`, otherwise with `graphql`. Upstream messages, paths and stack traces (which expose internal service names) are never carried; only an extension code made of capital letters and underscores is.

## Limits

Bodies over 8,000,000 bytes are cut off while downloading and fail with `invalid_response`. The timeout (20 s) and the connect timeout (5 s) apply to every request.

## Errors

| Reason | Meaning |
|---|---|
| `authentication` | HTTP 401, or a GraphQL error that asks for authentication |
| `access_denied` | HTTP 403 or a challenge page |
| `not_found` | HTTP 404, or an unknown product, promotion, store or recipe |
| `rate_limited` | HTTP 429 (see `retry_after()`) |
| `upstream` | Any other non-2xx status, or a redirect |
| `connection` | Jumbo could not be reached |
| `transport` | The HTTP client failed in another way (never raised by the default transport) |
| `invalid_response` | Malformed upstream data, not JSON, or a body that is too large |
| `graphql` | Jumbo rejected the GraphQL operation |
| `invalid_argument` | Invalid caller input, raised before any I/O |
| `configuration` | Invalid `Config`, raised when the client is built |

Messages are fixed English strings. They never contain response bodies, headers, upstream error messages or stack traces, and the `Debug` output of requests and responses hides bodies and header values.

## Sleeping

All sleeping goes through the `Clock` trait. Tests use `testing::FakeClock` and assert exact sleep sequences ([Testing](testing.md)).

## Being a good neighbour

Use the client for personal purposes only, cache what you fetch, keep the default spacing, keep pages small and keep the honest, descriptive `User-Agent` (without a URL, see [Introduction](introduction.md)).
