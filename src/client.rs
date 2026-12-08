use std::fmt;
use std::sync::Arc;

use crate::config::Config;
use crate::error::Result;
use crate::http::HttpClient;
use crate::resources::{Categories, Products, Promotions, Recipes, Stores};
use crate::support::{Clock, ReqwestTransport, TokioClock, Transport};

/// Unofficial, anonymous, read-only client for Jumbo Supermarkten (`www.jumbo.com`).
///
/// For personal use only: Jumbo's terms restrict automated access. One accessor per resource:
/// [`Jumbo::products`], [`Jumbo::categories`], [`Jumbo::promotions`], [`Jumbo::stores`] and
/// [`Jumbo::recipes`]. Cloning is cheap and clones share the request spacing, so share one client
/// and cache what you fetch.
///
/// ```no_run
/// use jumbo::{Jumbo, SearchOptions};
///
/// # async fn run() -> Result<(), jumbo::Error> {
/// let jumbo = Jumbo::new()?;
/// let page = jumbo.products().search(&SearchOptions::new("melk")?).await?;
///
/// for product in &page.products {
///     println!("{}: {:?} cents", product.title, product.price_cents);
/// }
/// # Ok(())
/// # }
/// ```
#[derive(Clone)]
pub struct Jumbo {
    products: Products,
    categories: Categories,
    promotions: Promotions,
    stores: Stores,
    recipes: Recipes,
}

impl fmt::Debug for Jumbo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Jumbo").finish_non_exhaustive()
    }
}

impl Jumbo {
    /// Creates a client with the default configuration.
    ///
    /// # Errors
    ///
    /// Returns `configuration` when the HTTP client cannot be built.
    pub fn new() -> Result<Self> {
        Self::builder().build()
    }

    /// Creates a client with the given configuration.
    ///
    /// # Errors
    ///
    /// Returns `configuration` when the configuration is invalid.
    pub fn with_config(config: Config) -> Result<Self> {
        Self::builder().config(config).build()
    }

    /// Starts a builder to inject the transport or clock.
    #[must_use]
    pub fn builder() -> JumboBuilder {
        JumboBuilder::default()
    }

    /// Product search, detail, batch lookup and suggestions.
    #[must_use]
    pub const fn products(&self) -> &Products {
        &self.products
    }

    /// The category tree and the products of a category.
    #[must_use]
    pub const fn categories(&self) -> &Categories {
        &self.categories
    }

    /// The current promotions and promotion detail.
    #[must_use]
    pub const fn promotions(&self) -> &Promotions {
        &self.promotions
    }

    /// Stores near a point and store detail.
    #[must_use]
    pub const fn stores(&self) -> &Stores {
        &self.stores
    }

    /// Recipe search and recipe detail.
    #[must_use]
    pub const fn recipes(&self) -> &Recipes {
        &self.recipes
    }
}

/// Builder of a [`Jumbo`] client.
#[derive(Default)]
pub struct JumboBuilder {
    config: Config,
    transport: Option<Arc<dyn Transport>>,
    clock: Option<Arc<dyn Clock>>,
}

impl fmt::Debug for JumboBuilder {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("JumboBuilder")
            .field("config", &self.config)
            .finish_non_exhaustive()
    }
}

impl JumboBuilder {
    /// Sets the configuration.
    #[must_use]
    pub fn config(mut self, config: Config) -> Self {
        self.config = config;
        self
    }

    /// Replaces the HTTP transport.
    #[must_use]
    pub fn transport(mut self, transport: Arc<dyn Transport>) -> Self {
        self.transport = Some(transport);
        self
    }

    /// Replaces the clock (time and sleeping).
    #[must_use]
    pub fn clock(mut self, clock: Arc<dyn Clock>) -> Self {
        self.clock = Some(clock);
        self
    }

    /// Builds the client.
    ///
    /// # Errors
    ///
    /// Returns `configuration` when the configuration is invalid or the default HTTP client
    /// cannot be built.
    pub fn build(self) -> Result<Jumbo> {
        self.config.validate()?;
        let clock = self.clock.unwrap_or_else(|| Arc::new(TokioClock::new()));
        let transport = match self.transport {
            Some(transport) => transport,
            None => Arc::new(ReqwestTransport::new(&self.config)?),
        };
        let http = Arc::new(HttpClient::new(transport, Arc::clone(&clock), self.config));

        Ok(Jumbo {
            products: Products::new(Arc::clone(&http)),
            categories: Categories::new(Arc::clone(&http)),
            promotions: Promotions::new(Arc::clone(&http)),
            stores: Stores::new(Arc::clone(&http), clock),
            recipes: Recipes::new(http),
        })
    }
}
