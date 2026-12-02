//! The VIES client and the checker against a mock server: results, downtime, errors, caching.

use std::sync::Arc;
use std::time::Duration;

use laravel_vat::{
    Availability, Country, Error, Match, MemoryCache, Service, TraderDetails, VatChecker, VatNumber, ViesClient,
    ViesSettings,
};
use serde_json::{Value, json};
use wiremock::matchers::{body_json, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn client(server: &MockServer) -> ViesClient {
    ViesClient::new(ViesSettings {
        base_url: server.uri(),
        timeout: Duration::from_millis(500),
        ..ViesSettings::default()
    })
    .unwrap()
}

fn german() -> VatNumber {
    VatNumber::parse("DE136695976").unwrap()
}

async fn answer(server: &MockServer, status: u16, body: Value) {
    Mock::given(method("POST"))
        .and(path("/check-vat-number"))
        .respond_with(ResponseTemplate::new(status).set_body_json(body))
        .mount(server)
        .await;
}

fn error_body(code: &str) -> Value {
    json!({"actionSucceed": false, "errorWrappers": [{"error": code}]})
}

#[tokio::test]
async fn a_registered_number_comes_back_valid_with_name_and_address() {
    let server = MockServer::start().await;

    Mock::given(method("POST"))
        .and(path("/check-vat-number"))
        .and(body_json(json!({"countryCode": "DE", "vatNumber": "136695976"})))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "countryCode": "DE",
            "vatNumber": "136695976",
            "requestDate": "2026-12-02T10:37:58.272Z",
            "valid": true,
            "requestIdentifier": "",
            "name": "Example GmbH",
            "address": "Musterstrasse 1\n10115 Berlin"
        })))
        .expect(1)
        .mount(&server)
        .await;

    let check = client(&server).check(&german()).await.unwrap();

    assert!(check.valid);
    assert_eq!(check.name.as_deref(), Some("Example GmbH"));
    assert_eq!(check.address.as_deref(), Some("Musterstrasse 1\n10115 Berlin"));
    assert_eq!(check.checked_at.as_deref(), Some("2026-12-02T10:37:58.272Z"));
    assert_eq!(check.consultation_number, None);
    assert_eq!(check.source, Service::Vies);
}

#[tokio::test]
async fn an_unregistered_number_is_an_answer_not_an_error() {
    let server = MockServer::start().await;

    answer(
        &server,
        200,
        json!({"countryCode": "DE", "vatNumber": "136695976", "valid": false, "name": "---", "address": "---",
               "requestIdentifier": ""}),
    )
    .await;

    let check = client(&server).check(&german()).await.unwrap();

    assert!(!check.valid);
    assert_eq!(check.name, None);
    assert_eq!(check.address, None);
}

#[tokio::test]
async fn greece_and_northern_ireland_use_their_vies_prefixes() {
    let server = MockServer::start().await;

    Mock::given(method("POST"))
        .and(body_json(json!({"countryCode": "EL", "vatNumber": "094259216"})))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"valid": true})))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(body_json(json!({"countryCode": "XI", "vatNumber": "980780684"})))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"valid": true})))
        .expect(1)
        .mount(&server)
        .await;

    let vies = client(&server);

    assert!(
        vies.check(&VatNumber::parse("GR094259216").unwrap())
            .await
            .unwrap()
            .valid
    );
    assert!(
        vies.check(&VatNumber::parse("XI980780684").unwrap())
            .await
            .unwrap()
            .valid
    );
}

#[tokio::test]
async fn a_requester_number_gets_a_consultation_number() {
    let server = MockServer::start().await;

    Mock::given(method("POST"))
        .and(body_json(json!({
            "countryCode": "DE",
            "vatNumber": "136695976",
            "requesterMemberStateCode": "FR",
            "requesterNumber": "40303265045"
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "valid": true,
            "requestIdentifier": "WAPIAAAAXyz",
            "name": "---",
            "address": "---"
        })))
        .expect(1)
        .mount(&server)
        .await;

    let vies = ViesClient::new(ViesSettings {
        base_url: server.uri(),
        requester: Some(VatNumber::parse("FR40303265045").unwrap()),
        ..ViesSettings::default()
    })
    .unwrap();
    let check = vies.check(&german()).await.unwrap();

    assert_eq!(check.consultation_number.as_deref(), Some("WAPIAAAAXyz"));
}

#[tokio::test]
async fn trader_details_are_sent_and_the_match_is_returned() {
    let server = MockServer::start().await;

    Mock::given(method("POST"))
        .and(body_json(json!({
            "countryCode": "DE",
            "vatNumber": "136695976",
            "traderName": "Example GmbH",
            "traderCity": "Berlin"
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "valid": true,
            "name": "EXAMPLE GMBH",
            "address": "---",
            "traderName": "EXAMPLE GMBH",
            "traderStreet": "---",
            "traderCity": "BERLIN",
            "traderNameMatch": "VALID",
            "traderStreetMatch": "NOT_PROCESSED",
            "traderCityMatch": "INVALID"
        })))
        .expect(1)
        .mount(&server)
        .await;

    let details = TraderDetails {
        name: Some("Example GmbH".to_owned()),
        city: Some("Berlin".to_owned()),
        ..TraderDetails::default()
    };
    let check = client(&server).check_with(&german(), &details).await.unwrap();
    let trader = check.trader.unwrap();

    assert_eq!(trader.name_match, Some(Match::Valid));
    assert_eq!(trader.street_match, Some(Match::NotProcessed));
    assert_eq!(trader.street, None);
    assert_eq!(trader.city_match, Some(Match::Invalid));
}

#[tokio::test]
async fn the_test_service_endpoint_can_be_selected() {
    let server = MockServer::start().await;

    Mock::given(method("POST"))
        .and(path("/check-vat-test-service"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"valid": true, "name": "John Doe"})))
        .expect(1)
        .mount(&server)
        .await;

    let vies = ViesClient::new(ViesSettings {
        base_url: server.uri(),
        use_test_service: true,
        ..ViesSettings::default()
    })
    .unwrap();

    assert_eq!(vies.check(&german()).await.unwrap().name.as_deref(), Some("John Doe"));
}

#[tokio::test]
async fn downtime_codes_are_service_unavailable_not_invalid() {
    for code in [
        "MS_UNAVAILABLE",
        "SERVICE_UNAVAILABLE",
        "TIMEOUT",
        "MS_MAX_CONCURRENT_REQ",
        "MS_MAX_CONCURRENT_REQ_TIME",
        "GLOBAL_MAX_CONCURRENT_REQ",
        "GLOBAL_MAX_CONCURRENT_REQ_TIME",
    ] {
        let server = MockServer::start().await;

        answer(&server, 200, error_body(code)).await;

        let error = client(&server).check(&german()).await.unwrap_err();

        assert!(error.is_service_unavailable(), "{code}: {error}");
        assert!(!error.is_invalid_number(), "{code}");
        assert!(matches!(error, Error::ServiceUnavailable { ref reason, .. } if reason == code));
    }
}

#[tokio::test]
async fn refusals_are_rejections() {
    for code in ["INVALID_REQUESTER_INFO", "VAT_BLOCKED", "IP_BLOCKED"] {
        let server = MockServer::start().await;

        answer(&server, 200, error_body(code)).await;

        let error = client(&server).check(&german()).await.unwrap_err();

        assert!(
            matches!(error, Error::Rejected { ref reason, .. } if reason == code),
            "{code}: {error}"
        );
        assert!(!error.is_service_unavailable());
    }
}

#[tokio::test]
async fn invalid_input_is_an_invalid_number() {
    let server = MockServer::start().await;

    answer(&server, 200, error_body("INVALID_INPUT")).await;

    let error = client(&server).check(&german()).await.unwrap_err();

    assert!(error.is_invalid_number(), "{error}");
}

#[tokio::test]
async fn http_errors_map_to_the_right_kind() {
    for (status, unavailable) in [(500, true), (502, true), (503, true), (429, true), (400, false)] {
        let server = MockServer::start().await;

        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(status).set_body_string("<html>gateway</html>"))
            .mount(&server)
            .await;

        let error = client(&server).check(&german()).await.unwrap_err();

        assert_eq!(error.is_service_unavailable(), unavailable, "{status}: {error}");
    }
}

#[tokio::test]
async fn http_errors_with_a_json_error_body_use_the_code() {
    let server = MockServer::start().await;

    answer(&server, 500, error_body("MS_UNAVAILABLE")).await;

    assert!(
        client(&server)
            .check(&german())
            .await
            .unwrap_err()
            .is_service_unavailable()
    );
}

#[tokio::test]
async fn a_slow_server_is_a_timeout() {
    let server = MockServer::start().await;

    Mock::given(method("POST"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_delay(Duration::from_secs(3))
                .set_body_json(json!({"valid": true})),
        )
        .mount(&server)
        .await;

    let error = client(&server).check(&german()).await.unwrap_err();

    assert!(matches!(error, Error::Timeout { service: Service::Vies }), "{error}");
    assert!(error.is_service_unavailable());
}

#[tokio::test]
async fn an_unreachable_server_is_a_transport_error_without_the_url() {
    let vies = ViesClient::new(ViesSettings {
        base_url: "http://127.0.0.1:1".to_owned(),
        ..ViesSettings::default()
    })
    .unwrap();
    let error = vies.check(&german()).await.unwrap_err();

    assert!(error.is_service_unavailable(), "{error}");
    assert!(!error.to_string().contains("127.0.0.1"));
}

#[tokio::test]
async fn garbage_is_an_invalid_response() {
    let server = MockServer::start().await;

    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(200).set_body_string("not json"))
        .mount(&server)
        .await;

    assert!(matches!(
        client(&server).check(&german()).await.unwrap_err(),
        Error::InvalidResponse { .. }
    ));

    let server = MockServer::start().await;

    answer(&server, 200, json!({"countryCode": "DE"})).await;

    assert!(matches!(
        client(&server).check(&german()).await.unwrap_err(),
        Error::InvalidResponse { .. }
    ));
}

#[tokio::test]
async fn countries_outside_vies_are_unsupported_without_a_request() {
    let server = MockServer::start().await;
    let vies = client(&server);

    for text in ["GB980780684", "CHE116281710MWST", "NO923609016MVA"] {
        let error = vies.check(&VatNumber::parse(text).unwrap()).await.unwrap_err();

        assert!(
            matches!(
                error,
                Error::Unsupported {
                    service: Service::Vies,
                    ..
                }
            ),
            "{text}"
        );
    }

    assert!(server.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn the_status_endpoint_lists_member_state_availability() {
    let server = MockServer::start().await;

    Mock::given(method("GET"))
        .and(path("/check-status"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "vow": {"available": true},
            "countries": [
                {"countryCode": "DE", "availability": "Available"},
                {"countryCode": "ES", "availability": "Unavailable"},
                {"countryCode": "FR", "availability": "Monitoring Disabled"}
            ]
        })))
        .mount(&server)
        .await;

    let status = client(&server).status().await.unwrap();

    assert!(status.available);
    assert!(status.is_available("DE"));
    assert!(!status.is_available("ES"));
    assert_eq!(status.countries[2].1, Availability::MonitoringDisabled);
}

#[tokio::test]
async fn the_checker_validates_offline_before_calling_vies() {
    let server = MockServer::start().await;

    answer(&server, 200, json!({"valid": true})).await;

    let checker = VatChecker::new(client(&server));
    let error = checker.check("DE136695977", None).await.unwrap_err();

    assert!(error.is_invalid_number());
    assert!(server.received_requests().await.unwrap().is_empty());
    assert!(checker.check("136 695 976", Some(Country::De)).await.unwrap().valid);
}

#[tokio::test]
async fn the_checker_caches_definitive_answers_but_not_errors() {
    let server = MockServer::start().await;
    let cache = Arc::new(MemoryCache::new());
    let checker = VatChecker::new(client(&server)).with_cache(cache.clone(), Duration::from_secs(60));

    // An outage is not cached.
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(200).set_body_json(error_body("MS_UNAVAILABLE")))
        .up_to_n_times(1)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"valid": true, "name": "Example GmbH"})))
        .expect(1)
        .mount(&server)
        .await;

    assert!(
        checker
            .check_number(&german())
            .await
            .unwrap_err()
            .is_service_unavailable()
    );
    assert!(cache.is_empty());

    let first = checker.check_number(&german()).await.unwrap();
    let second = checker.check_number(&german()).await.unwrap();

    assert_eq!(first, second);
    assert_eq!(cache.len(), 1);
}

#[tokio::test]
async fn cache_entries_expire() {
    let server = MockServer::start().await;
    let checker = VatChecker::new(client(&server)).with_cache(Arc::new(MemoryCache::new()), Duration::from_millis(50));

    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"valid": false})))
        .expect(2)
        .mount(&server)
        .await;

    checker.check_number(&german()).await.unwrap();
    checker
        .check_number(&german())
        .await
        .unwrap_or_else(|error| panic!("{error}"));
    tokio::time::sleep(Duration::from_millis(80)).await;
    checker.check_number(&german()).await.unwrap();
}

#[tokio::test]
async fn consultation_numbers_are_never_served_from_the_cache() {
    let server = MockServer::start().await;
    let vies = ViesClient::new(ViesSettings {
        base_url: server.uri(),
        requester: Some(VatNumber::parse("FR40303265045").unwrap()),
        ..ViesSettings::default()
    })
    .unwrap();
    let cache = Arc::new(MemoryCache::new());
    let checker = VatChecker::new(vies).with_cache(cache.clone(), Duration::from_secs(60));

    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"valid": true, "requestIdentifier": "ABC"})))
        .expect(2)
        .mount(&server)
        .await;

    checker.check_number(&german()).await.unwrap();
    checker.check_number(&german()).await.unwrap();

    assert!(cache.is_empty());
}

#[tokio::test]
async fn great_britain_needs_hmrc_in_the_checker() {
    let server = MockServer::start().await;
    let checker = VatChecker::new(client(&server));

    assert!(!checker.has_hmrc());
    assert!(matches!(
        checker.check("GB980780684", None).await.unwrap_err(),
        Error::Unsupported {
            country: Country::Gb,
            ..
        }
    ));
    assert!(matches!(
        checker.check("CHE116281710MWST", None).await.unwrap_err(),
        Error::Unsupported {
            country: Country::Ch,
            ..
        }
    ));
}
