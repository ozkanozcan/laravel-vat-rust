//! The HMRC client against a mock server: OAuth token, lookups, reference numbers and failures.

use std::time::Duration;

use laravel_vat::{Country, Error, HmrcClient, HmrcSettings, Service, VatChecker, VatNumber, ViesClient, ViesSettings};
use serde_json::{Value, json};
use wiremock::matchers::{body_string_contains, header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const SECRET: &str = "very-secret-client-secret";
const LOOKUP: &str = "/organisations/vat/check-vat-number/lookup";

fn settings(server: &MockServer) -> HmrcSettings {
    let mut settings = HmrcSettings::new("client-id", SECRET);

    settings.base_url = server.uri();
    settings.timeout = Duration::from_millis(500);
    settings
}

fn number() -> VatNumber {
    VatNumber::parse("GB980780684").unwrap()
}

async fn token(server: &MockServer, expires_in: u64) {
    Mock::given(method("POST"))
        .and(path("/oauth/token"))
        .and(body_string_contains("grant_type=client_credentials"))
        .and(body_string_contains("client_id=client-id"))
        .and(body_string_contains("scope=read%3Avat"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "access_token": "token-1",
            "token_type": "bearer",
            "expires_in": expires_in,
            "scope": "read:vat"
        })))
        .mount(server)
        .await;
}

fn target() -> Value {
    json!({
        "name": "Credite Sberger Donal Inc.",
        "vatNumber": "980780684",
        "address": {"line1": "131B Barton Hamlet", "postcode": "SW97 5CK", "countryCode": "GB"}
    })
}

#[tokio::test]
async fn a_registered_number_returns_name_and_address() {
    let server = MockServer::start().await;

    token(&server, 14400).await;
    Mock::given(method("GET"))
        .and(path(format!("{LOOKUP}/980780684")))
        .and(header("accept", "application/vnd.hmrc.2.0+json"))
        .and(header("authorization", "Bearer token-1"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "target": target(),
            "processingDate": "2019-01-31T12:43:17+00:00"
        })))
        .expect(1)
        .mount(&server)
        .await;

    let check = HmrcClient::new(settings(&server))
        .unwrap()
        .check(&number())
        .await
        .unwrap();

    assert!(check.valid);
    assert_eq!(check.name.as_deref(), Some("Credite Sberger Donal Inc."));
    assert_eq!(check.address.as_deref(), Some("131B Barton Hamlet, SW97 5CK, GB"));
    assert_eq!(check.checked_at.as_deref(), Some("2019-01-31T12:43:17+00:00"));
    assert_eq!(check.consultation_number, None);
    assert_eq!(check.source, Service::Hmrc);
}

#[tokio::test]
async fn a_requester_number_gets_a_reference_number() {
    let server = MockServer::start().await;

    token(&server, 14400).await;
    Mock::given(method("GET"))
        .and(path(format!("{LOOKUP}/980780684/980780684001")))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "target": target(),
            "requester": "980780684001",
            "consultationNumber": "ypAeKRPlW",
            "processingDate": "2019-01-31T12:53:05+00:00"
        })))
        .expect(1)
        .mount(&server)
        .await;

    let mut settings = settings(&server);

    settings.requester = Some(VatNumber::parse("GB980780684001").unwrap());

    let check = HmrcClient::new(settings).unwrap().check(&number()).await.unwrap();

    assert_eq!(check.consultation_number.as_deref(), Some("ypAeKRPlW"));
}

#[tokio::test]
async fn an_unknown_number_is_an_answer_not_an_error() {
    let server = MockServer::start().await;

    token(&server, 14400).await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(404).set_body_json(json!({
            "code": "NOT_FOUND",
            "message": "targetVrn does not match a registered company"
        })))
        .mount(&server)
        .await;

    let check = HmrcClient::new(settings(&server))
        .unwrap()
        .check(&number())
        .await
        .unwrap();

    assert!(!check.valid);
    assert_eq!(check.name, None);
}

#[tokio::test]
async fn the_token_is_fetched_once_and_reused() {
    let server = MockServer::start().await;

    Mock::given(method("POST"))
        .and(path("/oauth/token"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"access_token": "token-1", "expires_in": 14400})))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"target": target(), "processingDate": "x"})))
        .expect(3)
        .mount(&server)
        .await;

    let client = HmrcClient::new(settings(&server)).unwrap();

    for _ in 0..3 {
        client.check(&number()).await.unwrap();
    }
}

#[tokio::test]
async fn an_expired_token_is_renewed() {
    let server = MockServer::start().await;

    // A lifetime under a minute is renewed on every call (renewal happens a minute early).
    Mock::given(method("POST"))
        .and(path("/oauth/token"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"access_token": "short", "expires_in": 30})))
        .expect(2)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"target": target(), "processingDate": "x"})))
        .expect(2)
        .mount(&server)
        .await;

    let client = HmrcClient::new(settings(&server)).unwrap();

    client.check(&number()).await.unwrap();
    client.check(&number()).await.unwrap();
}

#[tokio::test]
async fn a_revoked_token_is_replaced_once() {
    let server = MockServer::start().await;

    Mock::given(method("POST"))
        .and(path("/oauth/token"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"access_token": "token-1", "expires_in": 14400})))
        .expect(2)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(401).set_body_json(json!({"code": "INVALID_CREDENTIALS"})))
        .up_to_n_times(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"target": target(), "processingDate": "x"})))
        .mount(&server)
        .await;

    assert!(
        HmrcClient::new(settings(&server))
            .unwrap()
            .check(&number())
            .await
            .unwrap()
            .valid
    );
}

#[tokio::test]
async fn refused_credentials_are_an_authentication_error_without_the_secret() {
    let server = MockServer::start().await;

    Mock::given(method("POST"))
        .and(path("/oauth/token"))
        .respond_with(ResponseTemplate::new(401).set_body_json(json!({"error": "invalid_client"})))
        .mount(&server)
        .await;

    let client = HmrcClient::new(settings(&server)).unwrap();
    let error = client.check(&number()).await.unwrap_err();

    assert!(
        matches!(error, Error::Authentication { ref reason, .. } if reason == "invalid_client"),
        "{error}"
    );
    assert!(!error.is_service_unavailable());
    assert!(!format!("{error} {error:?}").contains(SECRET));
    assert!(!format!("{client:?}").contains(SECRET));
}

#[tokio::test]
async fn outages_are_service_unavailable() {
    for status in [429, 500, 502, 503] {
        let server = MockServer::start().await;

        token(&server, 14400).await;
        Mock::given(method("GET"))
            .respond_with(
                ResponseTemplate::new(status)
                    .set_body_json(json!({"code": "INTERNAL_SERVER_ERROR", "message": "Unknown error"})),
            )
            .mount(&server)
            .await;

        let error = HmrcClient::new(settings(&server))
            .unwrap()
            .check(&number())
            .await
            .unwrap_err();

        assert!(error.is_service_unavailable(), "{status}: {error}");
    }

    // The token endpoint being down is an outage too.
    let server = MockServer::start().await;

    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(503))
        .mount(&server)
        .await;

    assert!(
        HmrcClient::new(settings(&server))
            .unwrap()
            .check(&number())
            .await
            .unwrap_err()
            .is_service_unavailable()
    );
}

#[tokio::test]
async fn bad_requests_are_told_apart() {
    let server = MockServer::start().await;

    token(&server, 14400).await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(400).set_body_json(json!({
            "code": "INVALID_REQUEST",
            "message": "Invalid targetVrn - Vrn parameters should be 9 or 12 digits"
        })))
        .mount(&server)
        .await;

    assert!(
        HmrcClient::new(settings(&server))
            .unwrap()
            .check(&number())
            .await
            .unwrap_err()
            .is_invalid_number()
    );

    let server = MockServer::start().await;

    token(&server, 14400).await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(403).set_body_json(json!({
            "code": "INVALID_REQUEST",
            "message": "requesterVrn does not match a registered company"
        })))
        .mount(&server)
        .await;

    let error = HmrcClient::new(settings(&server))
        .unwrap()
        .check(&number())
        .await
        .unwrap_err();

    assert!(
        matches!(
            error,
            Error::Rejected {
                service: Service::Hmrc,
                ..
            }
        ),
        "{error}"
    );
}

#[tokio::test]
async fn a_slow_server_is_a_timeout() {
    let server = MockServer::start().await;

    token(&server, 14400).await;
    Mock::given(method("GET"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_delay(Duration::from_secs(3))
                .set_body_json(json!({})),
        )
        .mount(&server)
        .await;

    let error = HmrcClient::new(settings(&server))
        .unwrap()
        .check(&number())
        .await
        .unwrap_err();

    assert!(matches!(error, Error::Timeout { service: Service::Hmrc }), "{error}");
}

#[tokio::test]
async fn only_great_britain_digit_numbers_are_supported() {
    let server = MockServer::start().await;
    let client = HmrcClient::new(settings(&server)).unwrap();

    for text in ["XI980780684", "DE136695976", "GBGD001"] {
        let error = client.check(&VatNumber::parse(text).unwrap()).await.unwrap_err();

        assert!(
            matches!(
                error,
                Error::Unsupported {
                    service: Service::Hmrc,
                    ..
                }
            ),
            "{text}"
        );
    }

    assert!(server.received_requests().await.unwrap().is_empty());
}

#[test]
fn the_configuration_is_validated() {
    assert!(matches!(
        HmrcClient::new(HmrcSettings::new("", "secret")),
        Err(Error::Config(_))
    ));
    assert!(matches!(
        HmrcClient::new(HmrcSettings::new("id", "")),
        Err(Error::Config(_))
    ));

    let mut settings = HmrcSettings::new("id", "secret");

    settings.requester = Some(VatNumber::parse("DE136695976").unwrap());

    assert!(matches!(HmrcClient::new(settings), Err(Error::Config(_))));
    assert_eq!(
        HmrcSettings::new("id", "secret").sandbox().base_url,
        "https://test-api.service.hmrc.gov.uk"
    );
    assert!(!format!("{:?}", HmrcSettings::new("id", SECRET)).contains(SECRET));
}

#[tokio::test]
async fn the_checker_routes_gb_to_hmrc_and_eu_numbers_to_vies() {
    let hmrc = MockServer::start().await;
    let vies = MockServer::start().await;

    token(&hmrc, 14400).await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"target": target(), "processingDate": "x"})))
        .expect(1)
        .mount(&hmrc)
        .await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"valid": true})))
        .expect(1)
        .mount(&vies)
        .await;

    let checker = VatChecker::new(
        ViesClient::new(ViesSettings {
            base_url: vies.uri(),
            ..ViesSettings::default()
        })
        .unwrap(),
    )
    .with_hmrc(HmrcClient::new(settings(&hmrc)).unwrap());

    assert!(checker.has_hmrc());
    assert_eq!(checker.check("GB980780684", None).await.unwrap().source, Service::Hmrc);
    assert_eq!(checker.check("DE136695976", None).await.unwrap().source, Service::Vies);
    assert!(matches!(
        checker.check("NO923609016MVA", None).await.unwrap_err(),
        Error::Unsupported {
            country: Country::No,
            ..
        }
    ));
}
