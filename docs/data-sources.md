---
title: Data sources
weight: 4
---

Everything comes from one anonymous endpoint: `POST https://www.jumbo.com/api/graphql`, the GraphQL API that serves the jumbo.com website. It needs no cookie, key or login. It is public but undocumented and can change without notice.

## Requests

- `Content-Type: application/json` and a JSON body with `query` and `variables`. The documents are fixed, plain (non-persisted) queries named `Sdk...`, shipped in the `documents` module; no document is ever built from caller input, values travel as variables.
- `apollographql-client-name` and `apollographql-client-version` identify this client. Without them Jumbo answers HTTP 400 (older behaviour was 401).
- Introspection is disabled upstream and never used. Only queries are sent, never mutations.
- Jumbo's edge resets connections with a default or generic `User-Agent`, so the client always sends an identifying one.

## Operations

| Document | Used by |
|---|---|
| `SdkSearchProducts` | `products().search()`, `iterate()`, `categories().products()` |
| `SdkSearchSuggestions` | `products().suggest()` |
| `SdkProduct` | `products().get()` |
| `SdkProducts` | `products().many()` |
| `SdkCategoriesTree` | `categories().tree()` |
| `SdkPromotionTab` | `promotions().current()` |
| `SdkPromotion` | `promotions().get()` |
| `SdkStoresByCoordinates` | `stores().near()` |
| `SdkStore` | `stores().get()` |
| `SdkSearchRecipes` | `recipes().search()` |
| `SdkRecipe` | `recipes().get()` |

## Data notes

- Prices are integer cents; ids, latitude and longitude arrive as strings, the client turns coordinates and distances into numbers.
- Store opening hours are real UTC (`HH:MM:SS.000Z`); see [Usage](usage.md) for the local-time conversion.
- Nutrition tables are ragged and untyped: header cells can be `null`, cells can be empty strings, rows can differ in length. They are kept as sent.
- `limit` is soft: a search page can hold a few more products than asked for, so pages are de-duplicated by sku and the next offset is derived from what came back.
- The Nutri-Score is `None` for most products.
- An unknown product, promotion, store or recipe is `null` upstream with no error; the client turns it into `not_found`.

## What is not used

The mobile app API, authenticated operations (basket, lists, orders, personal offers) and any other host.
