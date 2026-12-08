//! Upstream content never reaches error messages or debug output.

use jumbo::support::{HttpRequest, HttpResponse};
use jumbo::testing::{FakeJumbo, PRODUCT};
use jumbo::{Config, Reason};
use serde_json::json;

use super::common::{assert_reason, ok, with};

const SECRET: &str = "SECRET-UPSTREAM-BODY-5f3a";

fn leaky_responses() -> Vec<(&'static str, HttpResponse)> {
    vec![
        (
            "graphql error with message",
            ok(&json!({"data": null, "errors": [{
                "message": SECRET,
                "extensions": {"code": "BAD_THING", "stacktrace": [SECRET]}
            }]})),
        ),
        (
            "invalid shape",
            ok(&json!({"data": {"product": {"sku": SECRET, "title": 5}}})),
        ),
        (
            "html page",
            HttpResponse::new(503, format!("<html>{SECRET}</html>"))
                .with_header("content-type", "text/html"),
        ),
        (
            "challenge",
            HttpResponse::new(403, SECRET).with_header("content-type", "text/html"),
        ),
        (
            "not json",
            HttpResponse::new(200, SECRET).with_header("content-type", "application/json"),
        ),
    ]
}

fn single_attempt() -> FakeJumbo {
    with(Config::new().with_read_attempts(1))
}

#[tokio::test]
async fn upstream_content_never_reaches_messages_or_debug_output() {
    for (name, response) in leaky_responses() {
        let fake = single_attempt();
        fake.transport().on(PRODUCT, response);

        let error = fake.client().products().get("1AB").await.unwrap_err();

        assert!(!error.message().contains(SECRET), "{name}");
        assert!(!format!("{error:?}").contains(SECRET), "{name}");
        assert!(!format!("{error:#?}").contains(SECRET), "{name}");
        assert!(!error.to_string().contains(SECRET), "{name}");
    }
}

#[tokio::test]
async fn only_a_well_formed_extension_code_is_carried() {
    let fake = single_attempt();
    fake.seed_graphql_error(PRODUCT, "lower case with spaces and secrets");

    let error = fake.client().products().get("1AB").await.unwrap_err();

    assert_reason(&error, Reason::Graphql);
    assert!(!error.message().contains("secrets"));
}

#[test]
fn request_and_response_debug_output_hides_bodies_and_headers() {
    let response = HttpResponse::new(200, SECRET).with_header("x-token", SECRET);
    let request = HttpRequest {
        method: "POST".to_owned(),
        url: "https://www.jumbo.com/api/graphql".to_owned(),
        headers: vec![("x-token".to_owned(), SECRET.to_owned())],
        body: SECRET.to_owned(),
    };

    assert!(!format!("{response:?}").contains(SECRET));
    assert!(!format!("{request:?}").contains(SECRET));
    assert!(format!("{request:?}").contains("https://www.jumbo.com/api/graphql"));
}
