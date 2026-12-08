use std::collections::{BTreeSet, VecDeque};
use std::fmt;
use std::sync::Arc;

use serde_json::json;

use super::entity;
use crate::data::{Product, ProductPage, ProductSummary, SearchOptions, Suggestion};
use crate::documents;
use crate::error::Result;
use crate::http::HttpClient;
use crate::input;
use crate::json;

/// The hard cap of [`Products::iterate`].
pub const MAX_ITERATE_PAGES: u32 = 20;

/// Product search, detail, batch lookup and suggestions. Meant for small, occasional lookups:
/// pages are small, [`Products::iterate`] is capped and there is no bulk crawl helper.
///
/// ```no_run
/// use jumbo::{Jumbo, SearchOptions};
///
/// # async fn run() -> Result<(), jumbo::Error> {
/// let jumbo = Jumbo::new()?;
/// let page = jumbo.products().search(&SearchOptions::new("melk")?).await?;
///
/// println!("{} matches", page.count);
/// # Ok(())
/// # }
/// ```
#[derive(Clone)]
pub struct Products {
    http: Arc<HttpClient>,
}

impl fmt::Debug for Products {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Products").finish_non_exhaustive()
    }
}

async fn search_page(http: &HttpClient, options: &SearchOptions) -> Result<ProductPage> {
    let data = http
        .query(
            documents::SEARCH_PRODUCTS,
            json!({"input": options.input()}),
        )
        .await?;

    ProductPage::from_object(
        json::required(data.get("searchProducts"))?,
        options.offset(),
        options.limit(),
    )
}

impl Products {
    pub(crate) const fn new(http: Arc<HttpClient>) -> Self {
        Self { http }
    }

    /// Keyword search. The limit is soft upstream: a page can hold more products than asked for.
    ///
    /// # Errors
    ///
    /// Returns [`Error`](crate::Error) when the request fails or the response is malformed.
    pub async fn search(&self, options: &SearchOptions) -> Result<ProductPage> {
        search_page(&self.http, options).await
    }

    /// Product detail by sku.
    ///
    /// # Errors
    ///
    /// Returns `invalid_argument` for a malformed sku and `not_found` for an unknown sku.
    pub async fn get(&self, sku: &str) -> Result<Product> {
        let sku = input::sku(sku)?;
        let data = self
            .http
            .query(documents::PRODUCT, json!({"sku": sku}))
            .await?;

        Product::from_object(entity(&data, "product", "Product not found.")?)
    }

    /// List level data for 1 to 50 distinct skus, in the order of the response. Jumbo drops
    /// unknown skus silently, so the result can be shorter than the input.
    ///
    /// # Errors
    ///
    /// Returns `invalid_argument` for an empty, too long or duplicated list or a malformed sku.
    pub async fn many<S: AsRef<str> + Sync>(&self, skus: &[S]) -> Result<Vec<ProductSummary>> {
        let skus = input::skus(skus)?;
        let data = self
            .http
            .query(documents::PRODUCTS, json!({"skus": skus}))
            .await?;

        json::required_objects(data.get("products"))?
            .into_iter()
            .map(ProductSummary::from_object)
            .collect()
    }

    /// Search suggestions for a (partial) term.
    ///
    /// # Errors
    ///
    /// Returns `invalid_argument` when the terms are blank or longer than 200 characters.
    pub async fn suggest(&self, query: &str) -> Result<Vec<Suggestion>> {
        let terms = input::terms(query)?;
        let data = self
            .http
            .query(
                documents::SEARCH_SUGGESTIONS,
                json!({"input": {"searchTerms": terms}}),
            )
            .await?;
        let suggestions = json::required(data.get("searchSuggestions"))?;

        json::optional_objects(json::get(suggestions, "keywords"))?
            .into_iter()
            .map(Suggestion::from_object)
            .collect()
    }

    /// Lazy, bounded pagination over a search: at most `max_pages` pages (1 to 20), products
    /// repeated by sponsored slots are emitted once, and it stops after the last page or the
    /// first empty page. The next page starts at the offset plus the number of products
    /// returned, because the page size is soft.
    ///
    /// # Errors
    ///
    /// Returns `invalid_argument` when `max_pages` is outside 1 to 20.
    pub fn iterate(&self, options: SearchOptions, max_pages: u32) -> Result<ProductIter> {
        Ok(ProductIter {
            http: Arc::clone(&self.http),
            options,
            max_pages: input::max_pages(max_pages, MAX_ITERATE_PAGES)?,
            fetched: 0,
            finished: false,
            seen: BTreeSet::new(),
            buffer: VecDeque::new(),
        })
    }
}

/// The lazy product stream of [`Products::iterate`]. Pages are fetched on demand.
pub struct ProductIter {
    http: Arc<HttpClient>,
    options: SearchOptions,
    max_pages: u32,
    fetched: u32,
    finished: bool,
    seen: BTreeSet<String>,
    buffer: VecDeque<ProductSummary>,
}

impl fmt::Debug for ProductIter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ProductIter")
            .field("fetched", &self.fetched)
            .field("max_pages", &self.max_pages)
            .finish_non_exhaustive()
    }
}

impl ProductIter {
    fn absorb(&mut self, products: Vec<ProductSummary>) {
        for product in products {
            if self.seen.insert(product.sku.clone()) {
                self.buffer.push_back(product);
            }
        }
    }

    /// The next product, `None` when the stream is exhausted. An error ends the stream.
    pub async fn next(&mut self) -> Option<Result<ProductSummary>> {
        loop {
            if let Some(product) = self.buffer.pop_front() {
                return Some(Ok(product));
            }
            if self.finished || self.fetched >= self.max_pages {
                return None;
            }

            self.fetched += 1;
            let page = match search_page(&self.http, &self.options).await {
                Ok(page) => page,
                Err(error) => {
                    self.finished = true;

                    return Some(Err(error));
                }
            };
            let returned = u64::try_from(page.products.len()).unwrap_or(u64::MAX);

            if page.products.is_empty() || !page.has_next_page {
                self.finished = true;
            } else {
                self.options = self
                    .options
                    .clone()
                    .with_offset(page.offset.saturating_add(returned));
            }
            self.absorb(page.products);
        }
    }
}
