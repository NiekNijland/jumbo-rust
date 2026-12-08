//! The resilience layer around one [`Transport`] and the only place that talks GraphQL.
//! Everything here is a read: the single endpoint is `POST {base_url}/api/graphql`, requests are
//! spaced, retries are bounded, redirects are never followed, statuses and GraphQL errors are
//! mapped to fixed messages, and a block is reported, never bypassed.

use std::sync::Arc;
use std::time::Duration;

use serde_json::{Map, Value, json};

use crate::config::Config;
use crate::error::{Error, Reason, Result};
use crate::json::{self, Object};
use crate::support::{
    Clock, HttpRequest, HttpResponse, MAX_BODY_BYTES, Transport, TransportError, parse_retry_after,
};

/// The only path the client ever requests.
pub(crate) const PATH: &str = "/api/graphql";

const AUTHENTICATION_CODES: [&str; 3] = ["UNAUTHENTICATED", "UNAUTHORIZED", "FORBIDDEN"];

pub(crate) struct HttpClient {
    transport: Arc<dyn Transport>,
    clock: Arc<dyn Clock>,
    config: Config,
    last_exchange_end: tokio::sync::Mutex<Option<u64>>,
}

impl HttpClient {
    pub(crate) fn new(
        transport: Arc<dyn Transport>,
        clock: Arc<dyn Clock>,
        config: Config,
    ) -> Self {
        Self {
            transport,
            clock,
            config,
            last_exchange_end: tokio::sync::Mutex::new(None),
        }
    }

    /// Runs one query document and returns the `data` object. A non-empty `errors` array fails
    /// the whole call.
    pub(crate) async fn query(&self, document: &str, variables: Value) -> Result<Object> {
        let variables = match variables {
            Value::Object(map) => Value::Object(map),
            _ => Value::Object(Map::new()),
        };
        let body = json!({"query": document, "variables": variables}).to_string();
        let response = self.exchange(body).await?;

        self.data(&response)
    }

    /// One read with spacing and retries. Returns the final response of any status; only a
    /// failure to get a response is an error.
    async fn exchange(&self, body: String) -> Result<HttpResponse> {
        let request = HttpRequest {
            method: "POST".to_owned(),
            url: format!("{}{PATH}", self.config.base_url()),
            headers: vec![
                ("Content-Type".to_owned(), "application/json".to_owned()),
                ("Accept".to_owned(), "application/json".to_owned()),
                ("User-Agent".to_owned(), self.config.user_agent().to_owned()),
                (
                    "apollographql-client-name".to_owned(),
                    self.config.client_name().to_owned(),
                ),
                (
                    "apollographql-client-version".to_owned(),
                    self.config.client_version().to_owned(),
                ),
            ],
            body,
        };
        let attempts = self.config.attempts();

        for attempt in 1..=attempts {
            let response = match self.send_paced(&request).await {
                Ok(response) => response,
                Err(TransportError::TooLarge) => {
                    return Err(Error::new(
                        Reason::InvalidResponse,
                        "The Jumbo response is too large.",
                    ));
                }
                Err(TransportError::Connection { .. }) if attempt < attempts => {
                    self.clock
                        .sleep(Duration::from_millis(250 * u64::from(attempt)))
                        .await;
                    continue;
                }
                Err(TransportError::Connection { .. }) => {
                    return Err(Error::new(
                        Reason::Connection,
                        "Cannot reach Jumbo. Check connectivity and the user agent: Jumbo resets clients with a generic user agent and may block non-Dutch networks.",
                    ));
                }
            };
            let status = response.status;
            let retry_after = self.retry_after(&response);

            if (status >= 500 || status == 429)
                && attempt < attempts
                && retry_after.is_none_or(|seconds| seconds <= 2)
            {
                self.clock
                    .sleep(Duration::from_secs(retry_after.unwrap_or(1)))
                    .await;
                continue;
            }

            return Ok(response);
        }

        Err(Error::malformed())
    }

    fn data(&self, response: &HttpResponse) -> Result<Object> {
        let status = response.status;
        let is_json = response
            .header("content-type")
            .to_ascii_lowercase()
            .contains("json");

        if status == 400 && is_json {
            assert_size(response)?;
            check_errors(response, &decode(response))?;
        }
        if !response.successful() {
            return Err(self.failure(response));
        }
        if !is_json {
            return Err(Error::access_denied(status));
        }
        assert_size(response)?;
        let decoded = decode(response);
        if decoded.is_null() {
            return Err(Error::new(
                Reason::InvalidResponse,
                "Jumbo returned a non-JSON response.",
            )
            .with_status(status));
        }
        check_errors(response, &decoded)?;

        let root = json::object(&decoded)?;

        json::object(json::get(root, "data").ok_or_else(Error::malformed)?).cloned()
    }

    /// Maps a failed response to its error.
    fn failure(&self, response: &HttpResponse) -> Error {
        let status = response.status;
        let retry_after = self.retry_after(response);

        if (300..400).contains(&status) {
            return Error::new(
                Reason::Upstream,
                "Jumbo redirected the request. Redirects are not followed.",
            )
            .with_status(status);
        }

        match status {
            401 => Error::new(
                Reason::Authentication,
                "Jumbo rejected the request as unauthenticated (HTTP 401).",
            )
            .with_status(401),
            403 => Error::access_denied(403),
            404 => Error::not_found("Jumbo request failed (HTTP 404).", Some(404)),
            429 => Error::new(Reason::RateLimited, "Jumbo request failed (HTTP 429).")
                .with_status(429)
                .with_retry_after(retry_after),
            _ => Error::new(
                Reason::Upstream,
                format!("Jumbo request failed (HTTP {status})."),
            )
            .with_status(status)
            .with_retry_after(retry_after),
        }
    }

    async fn send_paced(
        &self,
        request: &HttpRequest,
    ) -> std::result::Result<HttpResponse, TransportError> {
        let mut last_end = self.last_exchange_end.lock().await;
        self.pace(*last_end).await;
        let result = self.transport.send(request.clone()).await;
        *last_end = Some(self.clock.monotonic_millis());

        result
    }

    async fn pace(&self, last_end: Option<u64>) {
        let interval = u64::try_from(self.config.request_interval().as_millis()).unwrap_or(0);
        let Some(last_end) = last_end else {
            return;
        };
        if interval == 0 {
            return;
        }

        let elapsed = self.clock.monotonic_millis().saturating_sub(last_end);
        if let Some(wait) = interval.checked_sub(elapsed).filter(|wait| *wait > 0) {
            self.clock.sleep(Duration::from_millis(wait)).await;
        }
    }

    fn retry_after(&self, response: &HttpResponse) -> Option<u64> {
        let header = response.header("retry-after");

        (!header.is_empty())
            .then(|| parse_retry_after(header, self.clock.now()))
            .flatten()
    }
}

fn assert_size(response: &HttpResponse) -> Result<()> {
    if response.body.len() > MAX_BODY_BYTES {
        return Err(
            Error::new(Reason::InvalidResponse, "The Jumbo response is too large.")
                .with_status(response.status),
        );
    }

    Ok(())
}

/// The decoded body, or JSON `null` when it is not valid JSON.
fn decode(response: &HttpResponse) -> Value {
    serde_json::from_str(&response.body).unwrap_or(Value::Null)
}

/// An extension code of capital letters and underscores, 1 to 64 characters.
fn is_valid_code(code: &str) -> bool {
    (1..=64).contains(&code.len()) && code.bytes().all(|b| b.is_ascii_uppercase() || b == b'_')
}

/// The top-level `errors[].extensions.code` values that are well formed, in order. Nested codes
/// are never read.
fn codes(errors: &[&Value]) -> Vec<String> {
    errors
        .iter()
        .filter_map(|error| {
            error
                .get("extensions")
                .and_then(|extensions| extensions.get("code"))
                .and_then(Value::as_str)
                .filter(|code| is_valid_code(code))
                .map(str::to_owned)
        })
        .collect()
}

/// Fails with the mapped error when the decoded body carries a non-empty `errors` array.
/// Upstream messages, paths and stack traces are dropped; only an extension code of capital
/// letters and underscores is carried over. An authentication code wins over any other code.
fn check_errors(response: &HttpResponse, decoded: &Value) -> Result<()> {
    let errors: Vec<&Value> = match decoded.get("errors") {
        Some(Value::Array(items)) => items.iter().collect(),
        Some(Value::Object(map)) => map.values().collect(),
        _ => return Ok(()),
    };
    if errors.is_empty() {
        return Ok(());
    }

    let codes = codes(&errors);
    let authentication = codes
        .iter()
        .find(|code| AUTHENTICATION_CODES.contains(&code.as_str()));
    let code = authentication.or_else(|| codes.first());

    Err(Error::graphql(
        code.map(String::as_str),
        authentication.is_some(),
        response.status,
    ))
}

#[cfg(test)]
#[cfg(feature = "testing")]
mod tests {
    use std::sync::Arc;

    use serde_json::{Value, json};

    use super::HttpClient;
    use crate::config::Config;
    use crate::support::HttpResponse;
    use crate::testing::{FakeClock, FakeTransport};

    const DOCUMENT: &str = "query SdkTest { ok }";

    fn client(transport: &Arc<FakeTransport>) -> HttpClient {
        HttpClient::new(
            Arc::<FakeTransport>::clone(transport),
            Arc::new(FakeClock::new()),
            Config::new(),
        )
    }

    #[tokio::test]
    async fn empty_and_non_object_variables_serialise_as_an_object() {
        let transport = Arc::new(FakeTransport::new());
        for _ in 0..2 {
            transport.queue(HttpResponse::json(200, &json!({"data": {"ok": true}})));
        }
        let http = client(&transport);

        let data = http.query(DOCUMENT, json!({})).await.unwrap();
        http.query(DOCUMENT, Value::Null).await.unwrap();

        assert_eq!(data.get("ok"), Some(&json!(true)));
        for request in transport.requests() {
            assert_eq!(
                request.body,
                r#"{"query":"query SdkTest { ok }","variables":{}}"#
            );
        }
    }

    #[tokio::test]
    async fn an_empty_data_object_is_returned_as_is() {
        let transport = Arc::new(FakeTransport::new());
        transport.queue(HttpResponse::json(200, &json!({"data": {}})));

        let data = client(&transport).query(DOCUMENT, json!({})).await.unwrap();

        assert_eq!(data.len(), 0);
    }
}
