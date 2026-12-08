use std::fmt;
use std::pin::Pin;

use serde_json::Value;
use thiserror::Error;

use crate::config::Config;
use crate::error::{Error, Result};

/// Boxed, sendable future used by the object safe extension traits of this crate.
pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// Response bodies larger than this many bytes are rejected as `invalid_response`.
pub const MAX_BODY_BYTES: usize = 8_000_000;

/// A single request handed to a [`Transport`]. Its `Debug` output shows the method and the URL
/// only, because the body carries the caller's search terms.
#[derive(Clone, PartialEq, Eq)]
pub struct HttpRequest {
    /// HTTP method, always `POST` for this crate.
    pub method: String,
    /// Absolute request URL.
    pub url: String,
    /// Request headers in order.
    pub headers: Vec<(String, String)>,
    /// Request body: the JSON document with `query` and `variables`.
    pub body: String,
}

impl fmt::Debug for HttpRequest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HttpRequest")
            .field("method", &self.method)
            .field("url", &self.url)
            .finish_non_exhaustive()
    }
}

impl HttpRequest {
    /// Returns the first header value with the given name (case insensitive).
    #[must_use]
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }

    /// The URL path without query string, or an empty string when the URL does not parse.
    #[must_use]
    pub fn path(&self) -> String {
        reqwest::Url::parse(&self.url)
            .map(|url| url.path().to_owned())
            .unwrap_or_default()
    }

    /// The decoded JSON body, or `None` when it is not a JSON object.
    #[must_use]
    pub fn payload(&self) -> Option<serde_json::Map<String, Value>> {
        match serde_json::from_str::<Value>(&self.body) {
            Ok(Value::Object(map)) => Some(map),
            _ => None,
        }
    }

    /// The operation name of the document, for example `SdkProduct` (empty when there is none).
    #[must_use]
    pub fn operation(&self) -> String {
        let payload = self.payload();
        let query = payload
            .as_ref()
            .and_then(|map| map.get("query"))
            .and_then(Value::as_str)
            .unwrap_or_default();

        query
            .strip_prefix("query ")
            .map(|rest| {
                rest.chars()
                    .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                    .collect()
            })
            .unwrap_or_default()
    }

    /// The `variables` object of the body (empty when there is none).
    #[must_use]
    pub fn variables(&self) -> serde_json::Map<String, Value> {
        match self.payload().and_then(|mut map| map.remove("variables")) {
            Some(Value::Object(variables)) => variables,
            _ => serde_json::Map::new(),
        }
    }
}

/// A response returned by a [`Transport`]. Its `Debug` output shows header names and the body
/// length only.
#[derive(Clone, PartialEq, Eq, Default)]
pub struct HttpResponse {
    /// HTTP status code.
    pub status: u16,
    /// Response headers with lower-case names; repeated headers are joined with `, `.
    pub headers: Vec<(String, String)>,
    /// Response body decoded as UTF-8 (lossy).
    pub body: String,
}

impl fmt::Debug for HttpResponse {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HttpResponse")
            .field("status", &self.status)
            .field(
                "headers",
                &self
                    .headers
                    .iter()
                    .map(|(name, _)| name)
                    .collect::<Vec<_>>(),
            )
            .field("body_len", &self.body.len())
            .finish()
    }
}

impl HttpResponse {
    /// Creates a response with the given status and body and no headers.
    #[must_use]
    pub fn new<S: Into<String>>(status: u16, body: S) -> Self {
        Self {
            status,
            headers: Vec::new(),
            body: body.into(),
        }
    }

    /// Creates a response with a JSON body and `Content-Type: application/json`.
    #[must_use]
    pub fn json(status: u16, body: &Value) -> Self {
        Self::new(status, body.to_string()).with_header("content-type", "application/json")
    }

    /// Creates a response with an HTML body and `Content-Type: text/html; charset=utf-8`.
    #[must_use]
    pub fn html<S: Into<String>>(status: u16, body: S) -> Self {
        Self::new(status, body).with_header("content-type", "text/html; charset=utf-8")
    }

    /// Adds a header. The name is lower-cased; an existing header of the same name is replaced.
    #[must_use]
    pub fn with_header<S: Into<String>, T: Into<String>>(mut self, name: S, value: T) -> Self {
        let name = name.into().to_ascii_lowercase();
        self.headers.retain(|(key, _)| *key != name);
        self.headers.push((name, value.into()));
        self
    }

    /// Returns the header value with the given name (case insensitive), or an empty string.
    #[must_use]
    pub fn header(&self, name: &str) -> &str {
        self.headers
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map_or("", |(_, value)| value.as_str())
    }

    /// True for a status from 200 through 299.
    #[must_use]
    pub const fn successful(&self) -> bool {
        self.status >= 200 && self.status < 300
    }
}

/// A failure to obtain any HTTP response. The messages never contain URLs or secrets and are
/// never copied into [`struct@Error`] messages.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum TransportError {
    /// Connection, timeout or TLS failure.
    #[error("{message}")]
    Connection {
        /// Description of the failure.
        message: String,
    },
    /// The body exceeded [`MAX_BODY_BYTES`] while downloading.
    #[error("The response body is too large.")]
    TooLarge,
}

impl TransportError {
    /// Creates a connection failure.
    #[must_use]
    pub fn connection<S: Into<String>>(message: S) -> Self {
        Self::Connection {
            message: message.into(),
        }
    }
}

/// Performs a single request without following redirects, without cookies and without retrying.
///
/// Implementations own their timeouts and must stop reading a body after [`MAX_BODY_BYTES`]
/// bytes (returning [`TransportError::TooLarge`]). Retries and error mapping are done by the
/// crate, so a 3xx or 5xx answer must be returned as it is.
pub trait Transport: Send + Sync {
    /// Sends the request.
    fn send(
        &self,
        request: HttpRequest,
    ) -> BoxFuture<'_, std::result::Result<HttpResponse, TransportError>>;
}

/// Default transport backed by `reqwest` with rustls, without redirects and without cookies.
#[derive(Debug, Clone)]
pub struct ReqwestTransport {
    client: reqwest::Client,
}

impl ReqwestTransport {
    /// Creates a transport with the timeouts of the configuration.
    ///
    /// # Errors
    ///
    /// Returns an error with reason `configuration` when the HTTP client cannot be built.
    pub fn new(config: &Config) -> Result<Self> {
        let client = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(config.timeout())
            .connect_timeout(config.connect_timeout())
            .build()
            .map_err(|_error| Error::configuration("Failed to build the HTTP client."))?;

        Ok(Self { client })
    }

    async fn execute(
        &self,
        request: HttpRequest,
    ) -> std::result::Result<HttpResponse, TransportError> {
        let method = reqwest::Method::from_bytes(request.method.as_bytes())
            .map_err(|_error| TransportError::connection("The HTTP method is invalid."))?;
        let mut builder = self.client.request(method, &request.url).body(request.body);
        for (name, value) in &request.headers {
            builder = builder.header(name, value);
        }

        let mut response = builder
            .send()
            .await
            .map_err(|e| TransportError::connection(e.without_url().to_string()))?;
        let status = response.status().as_u16();
        let mut headers: Vec<(String, String)> = Vec::new();
        for (name, value) in response.headers() {
            let value = String::from_utf8_lossy(value.as_bytes()).into_owned();
            match headers.iter_mut().find(|(key, _)| key == name.as_str()) {
                Some((_, joined)) => {
                    joined.push_str(", ");
                    joined.push_str(&value);
                }
                None => headers.push((name.as_str().to_owned(), value)),
            }
        }
        let mut body = Vec::new();
        while let Some(chunk) = response
            .chunk()
            .await
            .map_err(|e| TransportError::connection(e.without_url().to_string()))?
        {
            if body.len().saturating_add(chunk.len()) > MAX_BODY_BYTES {
                return Err(TransportError::TooLarge);
            }
            body.extend_from_slice(&chunk);
        }

        Ok(HttpResponse {
            status,
            headers,
            body: String::from_utf8_lossy(&body).into_owned(),
        })
    }
}

impl Transport for ReqwestTransport {
    fn send(
        &self,
        request: HttpRequest,
    ) -> BoxFuture<'_, std::result::Result<HttpResponse, TransportError>> {
        Box::pin(async move { self.execute(request).await })
    }
}
