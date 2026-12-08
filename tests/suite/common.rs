//! Shared helpers for the test modules.

use std::time::Duration;

use jumbo::support::{HttpRequest, HttpResponse};
use jumbo::testing::FakeJumbo;
use jumbo::{Config, Error, Reason};
use serde_json::{Value, json};

/// 2026-12-08T12:00:00Z, a Tuesday: the clock of the golden files.
pub(crate) const NOW: u64 = 1_796_731_200;

pub(crate) fn fixture(name: &str) -> String {
    let path = format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"));

    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("fixture {path} must exist: {e}"))
}

/// A fixture served with status 200 and `application/json; charset=utf-8`.
pub(crate) fn json_response(name: &str) -> HttpResponse {
    status_response(name, 200)
}

/// A fixture served with a status and `application/json; charset=utf-8`.
pub(crate) fn status_response(name: &str, status: u16) -> HttpResponse {
    HttpResponse::new(status, fixture(name))
        .with_header("content-type", "application/json; charset=utf-8")
}

/// A JSON value served with status 200.
pub(crate) fn ok(value: &Value) -> HttpResponse {
    HttpResponse::json(200, value)
}

/// `{"data": {field: value}}` served with status 200.
pub(crate) fn data(field: &str, value: &Value) -> HttpResponse {
    ok(&json!({"data": {field: value}}))
}

/// A fake client whose clock is fixed at [`NOW`].
pub(crate) fn fake() -> FakeJumbo {
    FakeJumbo::at(NOW, Config::new()).unwrap()
}

/// A fake client without request spacing.
pub(crate) fn fast() -> FakeJumbo {
    with(Config::new().with_request_interval(Duration::ZERO))
}

/// A fake client with a custom configuration.
pub(crate) fn with(config: Config) -> FakeJumbo {
    FakeJumbo::with_config(config).unwrap()
}

/// A fake client with the given fixture served for an operation.
pub(crate) fn serving(operation: &str, name: &str) -> FakeJumbo {
    let fake = fake();
    fake.transport().on(operation, json_response(name));
    fake
}

pub(crate) fn assert_reason(error: &Error, reason: Reason) {
    assert_eq!(error.reason(), reason, "{error:?}");
}

/// The `variables` of a request as a JSON value.
pub(crate) fn variables(request: &HttpRequest) -> Value {
    Value::Object(request.variables())
}
