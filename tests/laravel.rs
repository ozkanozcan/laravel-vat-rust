//! The Laravel Rust integration: config, provider, validation rule and `vat:check`.
#![cfg(feature = "laravel")]

use laravel::foundation::ApplicationBuilder;
use laravel::prelude::*;
use laravel::testing::prelude::*;
use laravel_vat::{Country, Outage, VatChecker, VatConfig, VatNumberRule, VatServiceProvider};
use serde_json::{Value, json};
use wiremock::matchers::{body_json, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const SECRET: &str = "hmrc-secret-value";

#[laravel::input]
#[validate(anyone)]
struct Format {
    #[validate(VatNumberRule::format())]
    vat: String,
}

#[laravel::input]
#[validate(anyone)]
struct Checksum {
    #[validate(VatNumberRule::checksum().country(Country::De))]
    vat: String,
}

#[laravel::input]
#[validate(anyone)]
struct Online {
    #[validate(required, VatNumberRule::online())]
    vat: String,
}

#[laravel::input]
#[validate(anyone)]
struct WithCountry {
    #[validate(VatNumberRule::online().country_field("country").message("Bad VAT id."))]
    vat: String,
    country: Option<String>,
}

#[laravel::input]
#[validate(anyone)]
struct Lenient {
    #[validate(VatNumberRule::online().on_outage(Outage::Accept))]
    vat: String,
}

#[laravel::input]
#[validate(anyone)]
struct Strict {
    #[validate(VatNumberRule::online().on_outage(Outage::Fail))]
    vat: String,
}

async fn format(Valid(_): Valid<Format>) -> &'static str {
    "ok"
}

async fn checksum(Valid(_): Valid<Checksum>) -> &'static str {
    "ok"
}

async fn online(Valid(_): Valid<Online>) -> &'static str {
    "ok"
}

async fn with_country(Valid(_): Valid<WithCountry>) -> &'static str {
    "ok"
}

async fn lenient(Valid(_): Valid<Lenient>) -> &'static str {
    "ok"
}

async fn strict(Valid(_): Valid<Strict>) -> &'static str {
    "ok"
}

fn configure(server: &MockServer) -> ApplicationBuilder {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| {
            providers.add(VatServiceProvider);
        })
        .with_routing(|routing, _| {
            routing.api(|route| {
                route.post("/format", format);
                route.post("/checksum", checksum);
                route.post("/online", online);
                route.post("/with-country", with_country);
                route.post("/lenient", lenient);
                route.post("/strict", strict);
            });
        })
        .with_envs([
            ("VAT_VIES_URL", server.uri()),
            ("VAT_VIES_TIMEOUT", "1".to_owned()),
            ("VAT_CACHE_TTL", "0".to_owned()),
        ])
}

async fn vies_says(server: &MockServer, body: Value) {
    Mock::given(method("POST"))
        .and(path("/check-vat-number"))
        .respond_with(ResponseTemplate::new(200).set_body_json(body))
        .mount(server)
        .await;
}

#[laravel::test]
async fn the_config_section_has_defaults() {
    let app = Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| {
            providers.add(VatServiceProvider);
        })
        .create();
    let config = app.config().section::<VatConfig>().clone();

    assert_eq!(config.default_country, None);
    assert_eq!(config.vies_url, laravel_vat::DEFAULT_VIES_URL);
    assert_eq!(config.vies_timeout.as_secs(), 10);
    assert_eq!(config.vies_connect_timeout.as_secs(), 5);
    assert_eq!(config.cache_ttl.as_secs(), 86400);
    assert!(!config.vies_test_service);
    assert!(config.hmrc_settings().unwrap().is_none());
    assert!(config.vies_settings().unwrap().requester.is_none());
}

#[laravel::test]
async fn the_config_section_reads_the_environment_and_hides_the_secret() {
    let server = MockServer::start().await;
    let app = configure(&server)
        .with_envs([
            ("VAT_DEFAULT_COUNTRY", "GR"),
            ("VAT_REQUESTER", "FR40303265045"),
            ("VAT_VIES_TEST_SERVICE", "true"),
            ("HMRC_CLIENT_ID", "client"),
            ("HMRC_CLIENT_SECRET", SECRET),
            ("HMRC_SANDBOX", "true"),
            ("HMRC_REQUESTER", "GB980780684001"),
        ])
        .create();
    let config = app.config().section::<VatConfig>().clone();
    let vies = config.vies_settings().unwrap();
    let hmrc = config.hmrc_settings().unwrap().unwrap();

    assert_eq!(config.default_country, Some(Country::El));
    assert_eq!(vies.timeout.as_secs(), 1);
    assert!(vies.use_test_service);
    assert_eq!(vies.requester.clone().unwrap().to_string(), "FR40303265045");
    assert_eq!(hmrc.base_url, laravel_vat::SANDBOX_HMRC_URL);
    assert_eq!(hmrc.requester.clone().unwrap().number(), "980780684001");
    assert!(!format!("{config:?} {hmrc:?}").contains(SECRET));
}

#[laravel::test]
async fn an_invalid_requester_is_a_configuration_error() {
    let server = MockServer::start().await;
    let app = configure(&server).with_env("VAT_REQUESTER", "DE000000000").create();
    let config = app.config().section::<VatConfig>().clone();

    assert!(matches!(config.vies_settings(), Err(laravel_vat::Error::Config(_))));
}

#[laravel::test]
async fn the_checker_is_a_container_singleton_with_hmrc_when_configured() {
    let server = MockServer::start().await;
    let app = configure(&server)
        .with_envs([("HMRC_CLIENT_ID", "client"), ("HMRC_CLIENT_SECRET", SECRET)])
        .create();
    let checker = app.resolve::<VatChecker>().await;

    assert!(checker.has_hmrc());
    assert_eq!(checker.vies().settings().base_url, server.uri());
    assert!(!format!("{checker:?}").contains(SECRET));

    let app = configure(&server).create();

    assert!(!app.resolve::<VatChecker>().await.has_hmrc());
}

#[laravel::test]
async fn the_format_rule_accepts_a_wrong_check_digit_but_not_garbage() {
    let server = MockServer::start().await;
    let app = configure(&server).create();

    app.post("/api/format")
        .json(json!({"vat": "DE136695977"}))
        .await
        .assert_ok();
    app.post("/api/format")
        .json(json!({"vat": "DE12"}))
        .await
        .assert_status(422)
        .assert_invalid_messages(&[("vat", "valid VAT number")]);
}

#[laravel::test]
async fn the_checksum_rule_checks_the_check_digit_and_uses_its_default_country() {
    let server = MockServer::start().await;
    let app = configure(&server).create();

    app.post("/api/checksum")
        .json(json!({"vat": "DE136695976"}))
        .await
        .assert_ok();
    app.post("/api/checksum")
        .json(json!({"vat": "136 695 976"}))
        .await
        .assert_ok();
    app.post("/api/checksum")
        .json(json!({"vat": "136695977"}))
        .await
        .assert_status(422);

    assert!(server.received_requests().await.unwrap().is_empty());
}

#[laravel::test]
async fn the_online_rule_accepts_a_registered_number() {
    let server = MockServer::start().await;

    Mock::given(method("POST"))
        .and(body_json(json!({"countryCode": "DE", "vatNumber": "136695976"})))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"valid": true})))
        .expect(1)
        .mount(&server)
        .await;

    configure(&server)
        .create()
        .post("/api/online")
        .json(json!({"vat": "DE 136.695.976"}))
        .await
        .assert_ok();
}

#[laravel::test]
async fn the_online_rule_rejects_an_unregistered_number() {
    let server = MockServer::start().await;

    vies_says(&server, json!({"valid": false})).await;

    configure(&server)
        .create()
        .post("/api/online")
        .json(json!({"vat": "DE136695976"}))
        .await
        .assert_status(422)
        .assert_invalid_messages(&[("vat", "not a registered VAT number")]);
}

#[laravel::test]
async fn the_online_rule_does_not_call_vies_for_an_offline_failure() {
    let server = MockServer::start().await;

    vies_says(&server, json!({"valid": true})).await;

    configure(&server)
        .create()
        .post("/api/online")
        .json(json!({"vat": "DE136695977"}))
        .await
        .assert_status(422);

    assert!(server.received_requests().await.unwrap().is_empty());
}

#[laravel::test]
async fn the_country_comes_from_a_field_the_default_or_the_rule() {
    let server = MockServer::start().await;

    vies_says(&server, json!({"valid": true})).await;

    let app = configure(&server).create();

    // Greek numbers without prefix, the country typed as ISO `GR`.
    app.post("/api/with-country")
        .json(json!({"vat": "094259216", "country": "GR"}))
        .await
        .assert_ok();
    // No prefix, no country: not a VAT number.
    app.post("/api/with-country")
        .json(json!({"vat": "094259216"}))
        .await
        .assert_status(422)
        .assert_invalid_messages(&[("vat", "Bad VAT id.")]);

    // The environment's default country covers numbers without prefix everywhere.
    configure(&server)
        .with_env("VAT_DEFAULT_COUNTRY", "DE")
        .create()
        .post("/api/with-country")
        .json(json!({"vat": "136695976"}))
        .await
        .assert_ok();
}

#[laravel::test]
async fn member_state_downtime_rejects_with_a_retry_message_by_default() {
    let server = MockServer::start().await;

    vies_says(
        &server,
        json!({"actionSucceed": false, "errorWrappers": [{"error": "MS_UNAVAILABLE"}]}),
    )
    .await;

    configure(&server)
        .create()
        .post("/api/online")
        .json(json!({"vat": "DE136695976"}))
        .await
        .assert_status(422)
        .assert_invalid_messages(&[("vat", "try again later")]);
}

#[laravel::test]
async fn the_outage_policy_can_accept_or_fail() {
    let server = MockServer::start().await;

    vies_says(
        &server,
        json!({"actionSucceed": false, "errorWrappers": [{"error": "SERVICE_UNAVAILABLE"}]}),
    )
    .await;

    let app = configure(&server).create();

    app.post("/api/lenient")
        .json(json!({"vat": "DE136695976"}))
        .await
        .assert_ok();
    app.post("/api/strict")
        .json(json!({"vat": "DE136695976"}))
        .await
        .assert_status(503);
}

#[laravel::test]
async fn a_refused_request_is_a_server_error_not_a_field_error() {
    let server = MockServer::start().await;

    vies_says(
        &server,
        json!({"actionSucceed": false, "errorWrappers": [{"error": "IP_BLOCKED"}]}),
    )
    .await;

    configure(&server)
        .create()
        .post("/api/online")
        .json(json!({"vat": "DE136695976"}))
        .await
        .assert_status(500);
}

#[laravel::test]
async fn countries_without_an_online_service_pass_on_the_offline_check() {
    let server = MockServer::start().await;
    let app = configure(&server).create();

    app.post("/api/online")
        .json(json!({"vat": "CHE-116.281.710 MWST"}))
        .await
        .assert_ok();
    app.post("/api/online")
        .json(json!({"vat": "NO923609016MVA"}))
        .await
        .assert_ok();
    app.post("/api/online")
        .json(json!({"vat": "GB980780684"}))
        .await
        .assert_ok();
    app.post("/api/online")
        .json(json!({"vat": "CHE-116.281.711 MWST"}))
        .await
        .assert_status(422);

    assert!(server.received_requests().await.unwrap().is_empty());
}

#[laravel::test]
async fn answers_are_cached_by_the_provider_when_a_ttl_is_set() {
    let server = MockServer::start().await;

    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"valid": true})))
        .expect(1)
        .mount(&server)
        .await;

    let app = configure(&server).with_env("VAT_CACHE_TTL", "600").create();

    app.post("/api/online")
        .json(json!({"vat": "DE136695976"}))
        .await
        .assert_ok();
    app.post("/api/online")
        .json(json!({"vat": "DE136695976"}))
        .await
        .assert_ok();
}

#[laravel::test]
async fn the_check_command_validates_offline_and_online() {
    let server = MockServer::start().await;

    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "valid": true,
            "name": "Example GmbH",
            "address": "Berlin",
            "requestIdentifier": ""
        })))
        .expect(1)
        .mount(&server)
        .await;

    let app = configure(&server).create();

    app.command("vat:check DE136695976")
        .await
        .assert_successful()
        .assert_output_contains("Example GmbH")
        .assert_output_contains("Germany");
    app.command("vat:check 136695976 --country=DE --offline")
        .await
        .assert_successful()
        .assert_output_contains("DE136695976");
    app.command("vat:check DE136695977").await.assert_failed();
    app.command("vat:check 136695976 --country=QQ").await.assert_failed();
}

#[laravel::test]
async fn the_check_command_tells_an_outage_from_an_unregistered_number() {
    let server = MockServer::start().await;

    vies_says(
        &server,
        json!({"actionSucceed": false, "errorWrappers": [{"error": "MS_UNAVAILABLE"}]}),
    )
    .await;

    let app = configure(&server).create();
    let outage = app.command("vat:check DE136695976").await;

    outage.assert_failed();

    let server = MockServer::start().await;

    vies_says(&server, json!({"valid": false})).await;
    configure(&server)
        .create()
        .command("vat:check DE136695976")
        .await
        .assert_failed();
}
