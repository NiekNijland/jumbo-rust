//! The resilience layer, exercised through `products().suggest("mel")` as a probe operation:
//! wire format, spacing, retries, status mapping, size limits and GraphQL error mapping.

use std::time::Duration;

use jumbo::support::{HttpResponse, MAX_BODY_BYTES, TransportError};
use jumbo::testing::{FakeJumbo, SEARCH_SUGGESTIONS};
use jumbo::{Config, Error, Reason};
use serde_json::{Value, json};

use super::common::{assert_reason, data, ok, status_response, with};

fn config(interval: u64, attempts: u32) -> Config {
    Config::new()
        .with_read_attempts(attempts)
        .with_request_interval(Duration::from_millis(interval))
}

fn client(interval: u64, attempts: u32) -> FakeJumbo {
    with(config(interval, attempts))
}

fn good() -> HttpResponse {
    data("searchSuggestions", &json!({"keywords": []}))
}

fn json_body(status: u16, body: &str) -> HttpResponse {
    HttpResponse::new(status, body).with_header("content-type", "application/json")
}

async fn probe(fake: &FakeJumbo) -> Result<usize, Error> {
    fake.client()
        .products()
        .suggest("mel")
        .await
        .map(|suggestions| suggestions.len())
}

async fn failure(fake: &FakeJumbo) -> Error {
    probe(fake).await.unwrap_err()
}

#[tokio::test]
async fn requests_are_graphql_posts_with_honest_headers_and_no_cookies() {
    let fake = client(300, 2);
    fake.transport().queue(good());

    assert_eq!(probe(&fake).await.unwrap(), 0);

    let request = &fake.requests()[0];
    assert_eq!(request.method, "POST");
    assert_eq!(request.url, "https://www.jumbo.com/api/graphql");
    let headers: Vec<(&str, &str)> = request
        .headers
        .iter()
        .map(|(name, value)| (name.as_str(), value.as_str()))
        .collect();
    assert_eq!(
        headers,
        [
            ("Content-Type", "application/json"),
            ("Accept", "application/json"),
            ("User-Agent", "jumbo-rust/0.1.0 (read-only)"),
            ("apollographql-client-name", "jumbo-rust"),
            ("apollographql-client-version", "0.1.0"),
        ]
    );
    let payload = request.payload().unwrap();
    assert_eq!(
        payload.keys().map(String::as_str).collect::<Vec<_>>(),
        ["query", "variables"]
    );
    assert_eq!(
        payload["query"],
        jumbo::documents::SEARCH_SUGGESTIONS,
        "the document is sent byte for byte"
    );
    assert_eq!(
        request.body,
        format!(
            r#"{{"query":{},"variables":{{"input":{{"searchTerms":"mel"}}}}}}"#,
            serde_json::to_string(jumbo::documents::SEARCH_SUGGESTIONS).unwrap()
        )
    );
    let agent = request.header("user-agent").unwrap();
    assert!(!agent.contains("http") && !agent.contains("://"));
}

#[tokio::test]
async fn slashes_and_unicode_in_variables_are_not_escaped() {
    let fake = client(300, 2);
    fake.transport().queue(good());

    fake.client()
        .products()
        .suggest("crème/brûlée")
        .await
        .unwrap();

    assert!(
        fake.requests()[0]
            .body
            .contains(r#""searchTerms":"crème/brûlée""#)
    );
}

#[tokio::test]
async fn configured_identification_and_base_url_are_used() {
    let fake = with(
        Config::new()
            .with_user_agent("my-app/2 (+https://example.com)")
            .with_client_name("my-app")
            .with_client_version("2.0")
            .with_base_url("http://localhost:8080/"),
    );
    fake.transport().queue(good());

    probe(&fake).await.unwrap();

    let request = &fake.requests()[0];
    assert_eq!(request.url, "http://localhost:8080/api/graphql");
    assert_eq!(
        request.header("User-Agent"),
        Some("my-app/2 (+https://example.com)")
    );
    assert_eq!(request.header("apollographql-client-name"), Some("my-app"));
    assert_eq!(request.header("apollographql-client-version"), Some("2.0"));
}

#[tokio::test]
async fn requests_are_spaced_with_the_exact_sleep_sequence() {
    let fake = client(300, 2);
    fake.transport().queue(good()).queue(good()).queue(good());

    probe(&fake).await.unwrap();
    probe(&fake).await.unwrap();
    probe(&fake).await.unwrap();

    assert_eq!(fake.clock().sleeps_millis(), [300, 300]);
}

#[tokio::test]
async fn spacing_is_measured_from_the_end_of_the_previous_exchange() {
    let fake = client(300, 2);
    fake.transport().queue(good()).queue(good()).queue(good());

    probe(&fake).await.unwrap();
    fake.clock().advance_millis(120);
    probe(&fake).await.unwrap();
    fake.clock().advance_millis(400);
    probe(&fake).await.unwrap();

    assert_eq!(fake.clock().sleeps_millis(), [180]);
}

#[tokio::test]
async fn spacing_can_be_disabled() {
    let fake = client(0, 2);
    fake.transport().queue(good()).queue(good());

    probe(&fake).await.unwrap();
    probe(&fake).await.unwrap();

    assert_eq!(fake.clock().sleeps_millis().len(), 0);
}

#[tokio::test]
async fn a_connection_error_is_retried_after_250_ms_times_the_attempt_and_then_spacing() {
    let fake = client(300, 2);
    fake.transport().queue_error().queue(good());

    assert_eq!(probe(&fake).await.unwrap(), 0);

    assert_eq!(fake.clock().sleeps_millis(), [250, 50]);
    assert_eq!(fake.transport().request_count(), 2);
}

#[tokio::test]
async fn connection_errors_exhaust_the_attempts_with_a_fixed_message() {
    let fake = client(300, 3);
    fake.transport()
        .queue_failure(TransportError::connection("secret detail"))
        .queue_error()
        .queue_error();

    let error = failure(&fake).await;

    assert_reason(&error, Reason::Connection);
    assert_eq!(
        error.message(),
        "Cannot reach Jumbo. Check connectivity and the user agent: Jumbo resets clients with a generic user agent and may block non-Dutch networks."
    );
    assert_eq!(error.status(), None);
    assert_eq!(fake.clock().sleeps_millis(), [250, 50, 500]);
    assert_eq!(fake.transport().request_count(), 3);
    assert!(!format!("{error:?}").contains("secret detail"));
}

#[tokio::test]
async fn server_errors_are_retried_once_by_default_sleeping_one_second() {
    let fake = client(300, 2);
    fake.transport()
        .queue(HttpResponse::new(503, ""))
        .queue(good());

    assert_eq!(probe(&fake).await.unwrap(), 0);

    assert_eq!(fake.clock().sleeps_millis(), [1000]);
}

#[tokio::test]
async fn a_short_retry_after_is_slept_and_a_long_one_is_returned_not_slept() {
    let fake = client(300, 2);
    fake.transport()
        .queue(HttpResponse::new(429, "").with_header("Retry-After", "2"))
        .queue(good());
    probe(&fake).await.unwrap();
    assert_eq!(fake.clock().sleeps_millis(), [2000]);

    let fake = client(300, 2);
    fake.transport()
        .queue(HttpResponse::new(429, "").with_header("Retry-After", "3"));

    let error = failure(&fake).await;

    assert_reason(&error, Reason::RateLimited);
    assert_eq!(error.retry_after(), Some(3));
    assert_eq!(error.status(), Some(429));
    assert_eq!(error.message(), "Jumbo request failed (HTTP 429).");
    assert_eq!(fake.clock().sleeps_millis().len(), 0);
    assert_eq!(fake.transport().request_count(), 1);
}

#[tokio::test]
async fn an_http_date_retry_after_is_measured_against_the_clock() {
    use jumbo::support::Clock;

    let fake = client(300, 2);
    let at = fake.clock().now() + 2;
    let date = time::OffsetDateTime::from_unix_timestamp(at).unwrap();
    let weekday = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"]
        [usize::from(date.weekday().number_days_from_monday())];
    let months = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let header = format!(
        "{weekday}, {:02} {} {} {:02}:{:02}:{:02} GMT",
        date.day(),
        months[usize::from(u8::from(date.month())) - 1],
        date.year(),
        date.hour(),
        date.minute(),
        date.second()
    );
    fake.transport()
        .queue(HttpResponse::new(503, "").with_header("Retry-After", header))
        .queue(good());

    probe(&fake).await.unwrap();

    assert_eq!(fake.clock().sleeps_millis(), [2000]);
}

#[tokio::test]
async fn server_errors_after_the_last_attempt_are_upstream_errors() {
    let fake = client(300, 2);
    fake.transport()
        .queue(HttpResponse::new(502, ""))
        .queue(HttpResponse::new(502, ""));

    let error = failure(&fake).await;

    assert_reason(&error, Reason::Upstream);
    assert_eq!(error.message(), "Jumbo request failed (HTTP 502).");
    assert_eq!(error.status(), Some(502));
    assert_eq!(fake.transport().request_count(), 2);
}

#[tokio::test]
async fn a_single_attempt_is_made_when_read_attempts_is_one() {
    let fake = client(300, 1);
    fake.transport().queue(HttpResponse::new(500, ""));

    assert_reason(&failure(&fake).await, Reason::Upstream);

    assert_eq!(fake.clock().sleeps_millis().len(), 0);
}

#[tokio::test]
async fn a_403_is_access_denied_and_never_retried() {
    let fake = client(300, 2);
    fake.transport()
        .queue(HttpResponse::new(403, "Access Denied"))
        .queue(good());

    let error = failure(&fake).await;

    assert_reason(&error, Reason::AccessDenied);
    assert_eq!(
        error.message(),
        "Jumbo denied the request (HTTP 403). Bypassing bot protection is not supported."
    );
    assert_eq!(error.status(), Some(403));
    assert_eq!(fake.transport().request_count(), 1);
    assert_eq!(fake.clock().sleeps_millis().len(), 0);
}

#[tokio::test]
async fn status_mapping_never_retries_or_follows() {
    let cases = [
        (
            401,
            Reason::Authentication,
            "Jumbo rejected the request as unauthenticated (HTTP 401).",
        ),
        (404, Reason::NotFound, "Jumbo request failed (HTTP 404)."),
        (400, Reason::Upstream, "Jumbo request failed (HTTP 400)."),
        (418, Reason::Upstream, "Jumbo request failed (HTTP 418)."),
        (
            301,
            Reason::Upstream,
            "Jumbo redirected the request. Redirects are not followed.",
        ),
        (
            307,
            Reason::Upstream,
            "Jumbo redirected the request. Redirects are not followed.",
        ),
    ];

    for (status, reason, message) in cases {
        let fake = client(300, 2);
        fake.transport()
            .queue(
                HttpResponse::new(status, "upstream body text")
                    .with_header("location", "https://elsewhere.example/")
                    .with_header("content-type", "text/html"),
            )
            .queue(good());

        let error = failure(&fake).await;

        assert_reason(&error, reason);
        assert_eq!(error.message(), message, "{status}");
        assert_eq!(error.status(), Some(status));
        assert_eq!(fake.transport().request_count(), 1);
        assert!(!format!("{error:?}").contains("upstream body text"));
    }
}

#[tokio::test]
async fn a_success_that_is_not_json_is_a_challenge_or_unexpected_content() {
    let fake = client(300, 2);
    fake.transport()
        .queue(HttpResponse::html(
            200,
            "<html><title>Just a moment...</title></html>",
        ))
        .queue(good());

    let error = failure(&fake).await;

    assert_reason(&error, Reason::AccessDenied);
    assert_eq!(
        error.message(),
        "Jumbo returned a challenge or unexpected content (HTTP 200). Bypassing bot protection is not supported."
    );
    assert_eq!(error.status(), Some(200));
    assert_eq!(fake.transport().request_count(), 1);
}

#[tokio::test]
async fn a_missing_content_type_is_unexpected_content() {
    let fake = client(300, 2);
    fake.transport()
        .queue(HttpResponse::new(200, r#"{"data":{}}"#));

    assert_reason(&failure(&fake).await, Reason::AccessDenied);
}

#[tokio::test]
async fn json_that_does_not_parse_is_invalid_response() {
    for body in ["{broken", "null"] {
        let fake = client(300, 2);
        fake.transport().queue(json_body(200, body));

        let error = failure(&fake).await;

        assert_reason(&error, Reason::InvalidResponse);
        assert_eq!(error.message(), "Jumbo returned a non-JSON response.");
        assert_eq!(error.status(), Some(200));
    }
}

#[tokio::test]
async fn a_body_without_a_data_object_is_invalid_response() {
    for body in [
        "[]",
        "5",
        "{}",
        r#"{"data":null}"#,
        r#"{"data":[1]}"#,
        r#"{"data":"x"}"#,
    ] {
        let fake = client(300, 2);
        fake.transport().queue(json_body(200, body));

        let error = failure(&fake).await;

        assert_reason(&error, Reason::InvalidResponse);
        assert_eq!(
            error.message(),
            "Jumbo returned an unexpected response shape. The upstream contract may have changed.",
            "{body}"
        );
    }
}

#[tokio::test]
async fn an_oversized_body_is_invalid_response() {
    let fake = client(300, 2);
    fake.transport()
        .queue(json_body(200, &"a".repeat(MAX_BODY_BYTES + 1)));

    let error = failure(&fake).await;

    assert_reason(&error, Reason::InvalidResponse);
    assert_eq!(error.message(), "The Jumbo response is too large.");
    assert_eq!(error.status(), Some(200));

    let fake = client(300, 2);
    fake.transport()
        .queue(json_body(400, &"a".repeat(MAX_BODY_BYTES + 1)));
    assert_reason(&failure(&fake).await, Reason::InvalidResponse);
}

#[tokio::test]
async fn a_transfer_stopped_by_the_transport_is_too_large_and_not_retried() {
    let fake = client(300, 2);
    fake.transport()
        .queue_failure(TransportError::TooLarge)
        .queue(good());

    let error = failure(&fake).await;

    assert_reason(&error, Reason::InvalidResponse);
    assert_eq!(error.message(), "The Jumbo response is too large.");
    assert_eq!(fake.transport().request_count(), 1);
}

#[tokio::test]
async fn graphql_errors_fail_the_whole_call_even_with_partial_data() {
    let fake = client(300, 2);
    fake.transport().queue(ok(&json!({
        "data": {"searchSuggestions": {"keywords": []}},
        "errors": [{"message": "boom", "extensions": {"code": "INTERNAL_SERVER_ERROR"}}]
    })));

    let error = failure(&fake).await;

    assert_reason(&error, Reason::Graphql);
    assert_eq!(
        error.message(),
        "Jumbo rejected the GraphQL operation (code INTERNAL_SERVER_ERROR)."
    );
    assert_eq!(error.status(), Some(200));
}

#[tokio::test]
async fn an_empty_errors_array_is_not_an_error() {
    let fake = client(300, 2);
    fake.transport().queue(ok(&json!({
        "data": {"searchSuggestions": {"keywords": []}},
        "errors": []
    })));

    assert_eq!(probe(&fake).await.unwrap(), 0);
}

async fn assert_graphql_error(errors: Value, reason: Reason, message: &str, name: &str) {
    let fake = client(300, 2);
    fake.transport()
        .queue(ok(&json!({"data": null, "errors": errors})));

    let error = failure(&fake).await;

    assert_reason(&error, reason);
    assert_eq!(error.message(), message, "{name}");
    assert_eq!(fake.transport().request_count(), 1);
}

fn code(code: &str) -> Value {
    json!([{"extensions": {"code": code}}])
}

#[tokio::test]
async fn unusable_error_shapes_map_to_the_message_without_a_code() {
    let shapes = [
        ("no code", json!([{"message": "x"}])),
        (
            "extensions without code",
            json!([{"message": "x", "extensions": {"response": []}}]),
        ),
        ("empty extensions object", json!([{"extensions": {}}])),
        ("code is a number", json!([{"extensions": {"code": 42}}])),
        ("lower case code", code("secret-service-name")),
        (
            "code with a message in it",
            code("FAILED: checkout-service at /opt/app"),
        ),
        ("code too long", code(&"A".repeat(65))),
        ("errors are strings", json!(["boom", "bang"])),
        (
            "nested code is never read",
            json!([{"extensions": {"response": {"body": {"code": "NESTED_CODE"}}}}]),
        ),
    ];

    for (name, errors) in shapes {
        assert_graphql_error(
            errors,
            Reason::Graphql,
            "Jumbo rejected the GraphQL operation.",
            name,
        )
        .await;
    }
}

#[tokio::test]
async fn valid_codes_are_carried_and_authentication_codes_win() {
    let graphql = |code: &str| format!("Jumbo rejected the GraphQL operation (code {code}).");
    let authentication =
        |code: &str| format!("Jumbo requires authentication for this operation (code {code}).");

    assert_graphql_error(
        code("DOWNSTREAM_SERVICE_ERROR"),
        Reason::Graphql,
        &graphql("DOWNSTREAM_SERVICE_ERROR"),
        "plain code",
    )
    .await;
    assert_graphql_error(
        json!([
            {"extensions": {"code": "bad"}},
            {"extensions": {"code": "FIRST"}},
            {"extensions": {"code": "SECOND"}}
        ]),
        Reason::Graphql,
        &graphql("FIRST"),
        "first valid code wins",
    )
    .await;
    for name in ["UNAUTHENTICATED", "UNAUTHORIZED", "FORBIDDEN"] {
        assert_graphql_error(
            code(name),
            Reason::Authentication,
            &authentication(name),
            name,
        )
        .await;
    }
    assert_graphql_error(
        json!([{"extensions": {"code": "OTHER"}}, {"extensions": {"code": "FORBIDDEN"}}]),
        Reason::Authentication,
        &authentication("FORBIDDEN"),
        "authentication wins over other codes",
    )
    .await;
}

#[tokio::test]
async fn a_400_with_a_graphql_errors_body_is_a_graphql_error() {
    let fake = client(300, 2);
    fake.transport()
        .queue(status_response("error-validation-400.json", 400));

    let error = failure(&fake).await;

    assert_reason(&error, Reason::Graphql);
    assert_eq!(
        error.message(),
        "Jumbo rejected the GraphQL operation (code VALIDATION_INVALID_TYPE_VARIABLE)."
    );
    assert_eq!(error.status(), Some(400));
    assert!(!error.message().contains("limit"));
}

#[tokio::test]
async fn the_real_error_fixtures_never_leak_upstream_text() {
    let cases = [
        (
            "error-unauthenticated.json",
            200,
            Reason::Authentication,
            "Jumbo requires authentication for this operation (code UNAUTHENTICATED).",
        ),
        (
            "error-downstream-200.json",
            200,
            Reason::Graphql,
            "Jumbo rejected the GraphQL operation.",
        ),
        (
            "error-no-client-headers.json",
            400,
            Reason::Graphql,
            "Jumbo rejected the GraphQL operation.",
        ),
        (
            "error-validation-400.json",
            400,
            Reason::Graphql,
            "Jumbo rejected the GraphQL operation (code VALIDATION_INVALID_TYPE_VARIABLE).",
        ),
    ];

    for (fixture, status, reason, message) in cases {
        let fake = client(300, 2);
        fake.transport().queue(status_response(fixture, status));

        let error = failure(&fake).await;

        assert_reason(&error, reason);
        assert_eq!(error.message(), message, "{fixture}");
        let dump = format!("{error} {error:?} {error:#?}");
        for leak in [
            "checkout-service",
            "stacktrace",
            "/opt/app",
            "node_modules",
            "product-search",
            "Subgraph",
            "must not be blank",
            "client headers",
            "found JSON string",
        ] {
            assert!(!dump.contains(leak), "{fixture} leaks {leak}");
        }
    }
}

#[tokio::test]
async fn the_401_client_headers_shape_is_an_authentication_error() {
    let fake = client(300, 2);
    fake.transport().queue(HttpResponse::json(
        401,
        &json!({"errors": [{"message": "No client headers set"}]}),
    ));

    let error = failure(&fake).await;

    assert_reason(&error, Reason::Authentication);
    assert_eq!(
        error.message(),
        "Jumbo rejected the request as unauthenticated (HTTP 401)."
    );
}

#[tokio::test]
async fn a_server_error_with_an_errors_body_is_an_upstream_error() {
    let fake = client(300, 1);
    fake.transport().queue(HttpResponse::json(
        500,
        &json!({"errors": [{"extensions": {"code": "INTERNAL_SERVER_ERROR"}}]}),
    ));

    let error = failure(&fake).await;

    assert_reason(&error, Reason::Upstream);
    assert_eq!(error.message(), "Jumbo request failed (HTTP 500).");
}

#[tokio::test]
async fn the_fake_client_keeps_one_clock_for_spacing_and_retries() {
    let fake = client(0, 2);
    fake.transport().on_error(SEARCH_SUGGESTIONS);
    fake.transport().on(SEARCH_SUGGESTIONS, good());

    assert_eq!(probe(&fake).await.unwrap(), 0);

    assert_eq!(fake.clock().sleeps_millis(), [250]);
}

#[tokio::test]
async fn a_responder_sees_the_request() {
    let fake = client(300, 2);
    fake.transport()
        .on_responder(SEARCH_SUGGESTIONS, |request| {
            let terms = request.variables()["input"]["searchTerms"].clone();

            Ok(data(
                "searchSuggestions",
                &json!({"keywords": [{"query": terms, "displayText": null}]}),
            ))
        });

    let suggestions = fake.client().products().suggest("mel").await.unwrap();

    assert_eq!(suggestions[0].query, "mel");
    assert_eq!(suggestions[0].display_text, None);
}
