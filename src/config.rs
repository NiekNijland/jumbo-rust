use std::time::Duration;

use crate::error::{Error, Result};

/// The default `User-Agent`: honest and descriptive, and without a URL (Jumbo's edge resets user
/// agents that contain one).
pub const DEFAULT_USER_AGENT: &str =
    concat!("jumbo-rust/", env!("CARGO_PKG_VERSION"), " (read-only)");

/// The default Apollo client name, sent as `apollographql-client-name`.
pub const DEFAULT_CLIENT_NAME: &str = "jumbo-rust";

/// The default Apollo client version, sent as `apollographql-client-version`.
pub const DEFAULT_CLIENT_VERSION: &str = env!("CARGO_PKG_VERSION");

const DEFAULT_BASE_URL: &str = "https://www.jumbo.com";

const BROWSER_MARKERS: [&str; 6] = [
    "applewebkit",
    "chrome/",
    "safari/",
    "firefox/",
    "gecko/",
    "edg/",
];

/// Client configuration. Invalid values are rejected when the client is built, with reason
/// `configuration`.
///
/// The user agent and the Apollo client name identify this client honestly. Browser-like user
/// agents and the client names of Jumbo's own apps are rejected: impersonation is not supported.
///
/// ```
/// use std::time::Duration;
///
/// use jumbo::Config;
///
/// let config = Config::new()
///     .with_user_agent("my-app/1.0 (read-only)")
///     .with_client_name("my-app")
///     .with_request_interval(Duration::from_secs(1))
///     .with_read_attempts(3);
///
/// assert_eq!(config.read_attempts(), 3);
/// assert!(config.validate().is_ok());
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    user_agent: String,
    client_name: String,
    client_version: String,
    timeout: Duration,
    connect_timeout: Duration,
    read_attempts: u32,
    request_interval: Duration,
    base_url: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            user_agent: DEFAULT_USER_AGENT.to_owned(),
            client_name: DEFAULT_CLIENT_NAME.to_owned(),
            client_version: DEFAULT_CLIENT_VERSION.to_owned(),
            timeout: Duration::from_secs(20),
            connect_timeout: Duration::from_secs(5),
            read_attempts: 2,
            request_interval: Duration::from_millis(300),
            base_url: DEFAULT_BASE_URL.to_owned(),
        }
    }
}

impl Config {
    /// Creates a configuration with the defaults: [`DEFAULT_USER_AGENT`], [`DEFAULT_CLIENT_NAME`],
    /// [`DEFAULT_CLIENT_VERSION`], timeout 20 s, connect timeout 5 s, 2 read attempts, a request
    /// interval of 300 ms and the public base URL.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the `User-Agent` of every request. It must identify your application; Jumbo's edge
    /// resets generic ones and ones that contain a URL.
    #[must_use]
    pub fn with_user_agent<S: Into<String>>(mut self, user_agent: S) -> Self {
        self.user_agent = user_agent.into();
        self
    }

    /// Sets the Apollo client name (`apollographql-client-name`).
    #[must_use]
    pub fn with_client_name<S: Into<String>>(mut self, client_name: S) -> Self {
        self.client_name = client_name.into();
        self
    }

    /// Sets the Apollo client version (`apollographql-client-version`).
    #[must_use]
    pub fn with_client_version<S: Into<String>>(mut self, client_version: S) -> Self {
        self.client_version = client_version.into();
        self
    }

    /// Sets the total request timeout (at least one second).
    #[must_use]
    pub const fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    /// Sets the connect timeout (at least one second).
    #[must_use]
    pub const fn with_connect_timeout(mut self, connect_timeout: Duration) -> Self {
        self.connect_timeout = connect_timeout;
        self
    }

    /// Sets the number of attempts of reads (clamped to 1 through 3 when used).
    #[must_use]
    pub const fn with_read_attempts(mut self, read_attempts: u32) -> Self {
        self.read_attempts = read_attempts;
        self
    }

    /// Sets the minimum spacing between two requests of one client. Zero disables the spacing;
    /// the maximum is 60 seconds.
    #[must_use]
    pub const fn with_request_interval(mut self, request_interval: Duration) -> Self {
        self.request_interval = request_interval;
        self
    }

    /// Sets the origin of the GraphQL endpoint, for tests and proxies. Only `/api/graphql` is
    /// ever requested.
    #[must_use]
    pub fn with_base_url<S: Into<String>>(mut self, base_url: S) -> Self {
        self.base_url = base_url.into();
        self
    }

    /// The `User-Agent`.
    #[must_use]
    pub fn user_agent(&self) -> &str {
        &self.user_agent
    }

    /// The Apollo client name.
    #[must_use]
    pub fn client_name(&self) -> &str {
        &self.client_name
    }

    /// The Apollo client version.
    #[must_use]
    pub fn client_version(&self) -> &str {
        &self.client_version
    }

    /// The total request timeout.
    #[must_use]
    pub const fn timeout(&self) -> Duration {
        self.timeout
    }

    /// The connect timeout.
    #[must_use]
    pub const fn connect_timeout(&self) -> Duration {
        self.connect_timeout
    }

    /// The configured number of read attempts, before clamping.
    #[must_use]
    pub const fn read_attempts(&self) -> u32 {
        self.read_attempts
    }

    /// The request spacing.
    #[must_use]
    pub const fn request_interval(&self) -> Duration {
        self.request_interval
    }

    /// The base URL without trailing slashes.
    #[must_use]
    pub fn base_url(&self) -> &str {
        self.base_url.trim_end_matches('/')
    }

    /// The number of attempts used for reads: `read_attempts` clamped to 1 through 3.
    #[must_use]
    pub fn attempts(&self) -> u32 {
        self.read_attempts.clamp(1, 3)
    }

    /// Checks every value.
    ///
    /// # Errors
    ///
    /// Returns an error with reason `configuration` when the user agent is empty, not a single
    /// line or browser-like, the client name or version is malformed or impersonates a Jumbo
    /// client, a timeout is below one second, the request interval is above 60 seconds, or the
    /// base URL is not an http(s) URL without credentials, query, fragment or spaces.
    pub fn validate(&self) -> Result<()> {
        if self.user_agent.is_empty() || self.user_agent.chars().any(is_control) {
            return Err(Error::configuration(
                "The user agent must be a non-empty single line.",
            ));
        }
        let lowered = self.user_agent.to_ascii_lowercase();
        if BROWSER_MARKERS
            .iter()
            .any(|marker| lowered.contains(marker))
        {
            return Err(Error::configuration(
                "The user agent must identify your application; impersonating a browser is not supported.",
            ));
        }
        if !token(&self.client_name, false) {
            return Err(Error::configuration(
                "The client name must be 1 to 64 letters, digits, dots, underscores or hyphens.",
            ));
        }
        if self.client_name.to_ascii_lowercase().starts_with("jumbo_") {
            return Err(Error::configuration(
                "The client name must be your own; impersonating Jumbo clients is not supported.",
            ));
        }
        if !token(&self.client_version, true) {
            return Err(Error::configuration(
                "The client version must be 1 to 64 letters, digits, dots, underscores, plus signs or hyphens.",
            ));
        }
        if self.timeout < Duration::from_secs(1) || self.connect_timeout < Duration::from_secs(1) {
            return Err(Error::configuration(
                "Timeouts must be at least one second.",
            ));
        }
        if self.request_interval > Duration::from_secs(60) {
            return Err(Error::configuration(
                "The request interval must be between 0 and 60000 milliseconds.",
            ));
        }

        validate_base_url(&self.base_url)
    }
}

fn is_control(c: char) -> bool {
    c.is_ascii_control()
}

/// 1 to 64 ASCII letters, digits, dots, underscores and hyphens (and plus signs when allowed).
fn token(value: &str, allow_plus: bool) -> bool {
    (1..=64).contains(&value.len())
        && value.bytes().all(|b| {
            b.is_ascii_alphanumeric()
                || matches!(b, b'.' | b'_' | b'-')
                || (allow_plus && b == b'+')
        })
}

fn validate_base_url(value: &str) -> Result<()> {
    let invalid = || {
        Error::configuration(
            "The base URL must be an http(s) URL without credentials, query or fragment.",
        )
    };
    if value.chars().any(|c| is_control(c) || c == ' ') {
        return Err(invalid());
    }
    let url = reqwest::Url::parse(value).map_err(|_error| invalid())?;
    let acceptable = matches!(url.scheme(), "http" | "https")
        && url.host_str().is_some_and(|host| !host.is_empty())
        && url.username().is_empty()
        && url.password().is_none()
        && url.query().is_none()
        && url.fragment().is_none();

    if acceptable { Ok(()) } else { Err(invalid()) }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::{Config, DEFAULT_USER_AGENT};
    use crate::error::Reason;

    #[test]
    fn it_has_the_documented_defaults() {
        let config = Config::new();

        assert_eq!(config.user_agent(), "jumbo-rust/0.1.0 (read-only)");
        assert_eq!(config.user_agent(), DEFAULT_USER_AGENT);
        assert_eq!(config.client_name(), "jumbo-rust");
        assert_eq!(config.client_version(), "0.1.0");
        assert_eq!(config.timeout(), Duration::from_secs(20));
        assert_eq!(config.connect_timeout(), Duration::from_secs(5));
        assert_eq!(config.read_attempts(), 2);
        assert_eq!(config.request_interval(), Duration::from_millis(300));
        assert_eq!(config.base_url(), "https://www.jumbo.com");
        assert!(config.validate().is_ok());
    }

    #[test]
    fn it_clamps_read_attempts_and_trims_the_base_url() {
        assert_eq!(Config::new().with_read_attempts(0).attempts(), 1);
        assert_eq!(Config::new().with_read_attempts(9).attempts(), 3);
        assert_eq!(Config::new().with_read_attempts(2).attempts(), 2);
        let config = Config::new().with_base_url("http://localhost:8080//");

        assert!(config.validate().is_ok());
        assert_eq!(config.base_url(), "http://localhost:8080");
        assert_eq!(
            Config::new()
                .with_base_url("https://example.org/prefix/")
                .base_url(),
            "https://example.org/prefix"
        );
    }

    #[test]
    fn it_accepts_the_boundaries_and_honest_custom_identification() {
        let config = Config::new()
            .with_timeout(Duration::from_secs(1))
            .with_connect_timeout(Duration::from_secs(1))
            .with_request_interval(Duration::ZERO);

        assert!(config.validate().is_ok());
        assert!(
            Config::new()
                .with_request_interval(Duration::from_secs(60))
                .with_client_name("a".repeat(64))
                .with_client_version("v".repeat(64))
                .validate()
                .is_ok()
        );
        assert!(
            Config::new()
                .with_user_agent("my-app/1.0 (+https://example.com/contact)")
                .with_client_name("my-app")
                .with_client_version("2026.12+build.7")
                .validate()
                .is_ok()
        );
    }

    #[test]
    fn it_rejects_invalid_values() {
        let invalid = [
            Config::new().with_user_agent(""),
            Config::new().with_user_agent("a\nb"),
            Config::new().with_user_agent(
                "Mozilla/5.0 (Macintosh) AppleWebKit/537.36 Chrome/120.0 Safari/537.36",
            ),
            Config::new().with_user_agent("Mozilla/5.0 Gecko/20100101 Firefox/120.0"),
            Config::new().with_user_agent("x EDG/1"),
            Config::new().with_client_name(""),
            Config::new().with_client_name("my app"),
            Config::new().with_client_name("a".repeat(65)),
            Config::new().with_client_name("JUMBO_WEB"),
            Config::new().with_client_name("jumbo_app"),
            Config::new().with_client_version(""),
            Config::new().with_client_version("1 0"),
            Config::new().with_timeout(Duration::from_millis(999)),
            Config::new().with_connect_timeout(Duration::ZERO),
            Config::new().with_request_interval(Duration::from_millis(60_001)),
            Config::new().with_base_url("ftp://example.test"),
            Config::new().with_base_url("https://"),
            Config::new().with_base_url("https://user:pass@example.test"),
            Config::new().with_base_url("https://:pass@example.test"),
            Config::new().with_base_url("https://example.test?a=1"),
            Config::new().with_base_url("https://example.test#a"),
            Config::new().with_base_url("https://example .test"),
            Config::new().with_base_url("https://example.test/\u{1}"),
            Config::new().with_base_url("not a url"),
            Config::new().with_base_url("http:///"),
            Config::new().with_base_url(""),
        ];

        for config in invalid {
            let error = config.validate().unwrap_err();

            assert_eq!(error.reason(), Reason::Configuration, "{config:?}");
        }
    }

    #[test]
    fn it_uses_the_documented_messages() {
        let message = |config: Config| config.validate().unwrap_err().message().to_owned();

        assert_eq!(
            message(Config::new().with_user_agent("")),
            "The user agent must be a non-empty single line."
        );
        assert_eq!(
            message(Config::new().with_user_agent("Chrome/1")),
            "The user agent must identify your application; impersonating a browser is not supported."
        );
        assert_eq!(
            message(Config::new().with_client_name("x y")),
            "The client name must be 1 to 64 letters, digits, dots, underscores or hyphens."
        );
        assert_eq!(
            message(Config::new().with_client_name("Jumbo_x")),
            "The client name must be your own; impersonating Jumbo clients is not supported."
        );
        assert_eq!(
            message(Config::new().with_client_version("")),
            "The client version must be 1 to 64 letters, digits, dots, underscores, plus signs or hyphens."
        );
        assert_eq!(
            message(Config::new().with_timeout(Duration::ZERO)),
            "Timeouts must be at least one second."
        );
        assert_eq!(
            message(Config::new().with_request_interval(Duration::from_secs(61))),
            "The request interval must be between 0 and 60000 milliseconds."
        );
        assert_eq!(
            message(Config::new().with_base_url("ftp://x")),
            "The base URL must be an http(s) URL without credentials, query or fragment."
        );
    }

    #[test]
    fn its_debug_output_shows_only_config_fields() {
        let debug = format!("{:?}", Config::new());

        assert!(debug.contains("jumbo-rust/0.1.0"));
        assert!(debug.contains("request_interval"));
        assert!(!debug.contains("transport"));
        assert!(!debug.contains("clock"));
    }
}
