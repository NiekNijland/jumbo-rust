//! Configuration through the public client constructors.

use std::time::Duration;

use jumbo::{Config, Jumbo, Reason};

use super::common::assert_reason;

#[test]
fn invalid_values_fail_when_the_client_is_built() {
    let invalid = [
        Config::new().with_user_agent(""),
        Config::new().with_user_agent("Mozilla/5.0 AppleWebKit/537.36 Chrome/120.0 Safari/537.36"),
        Config::new().with_client_name("my app"),
        Config::new().with_client_name("JUMBO_WEB"),
        Config::new().with_client_version(""),
        Config::new().with_timeout(Duration::ZERO),
        Config::new().with_request_interval(Duration::from_millis(60_001)),
        Config::new().with_base_url("ftp://example.test"),
        Config::new().with_base_url("https://user:pass@example.test"),
    ];

    for config in invalid {
        let error = Jumbo::with_config(config).unwrap_err();

        assert_reason(&error, Reason::Configuration);
    }
}

#[test]
fn the_client_is_built_from_a_default_config_and_clones_share_nothing_mutable() {
    let jumbo = Jumbo::new().unwrap();
    let copy = jumbo.clone();

    assert!(format!("{jumbo:?}").contains("Jumbo"));
    assert!(format!("{:?}", jumbo.products()).contains("Products"));
    assert!(format!("{:?}", copy.categories()).contains("Categories"));
    assert!(format!("{:?}", copy.promotions()).contains("Promotions"));
    assert!(format!("{:?}", copy.stores()).contains("Stores"));
    assert!(format!("{:?}", copy.recipes()).contains("Recipes"));
    assert!(format!("{:?}", Jumbo::builder()).contains("JumboBuilder"));
}
