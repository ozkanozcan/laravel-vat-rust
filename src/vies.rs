//! The European Commission's VIES REST API.
//!
//! Endpoints and fields follow the Commission's published contract
//! (`https://ec.europa.eu/assets/taxud/vow-information/swagger_publicVAT.yaml`).

use std::fmt;
use std::time::Duration;

use serde_json::{Value, json};

use crate::check::{Match, Service, TraderMatch, VatCheck};
use crate::error::{Error, Result};
use crate::http::build_client;
use crate::number::{FormatError, VatNumber};

/// The production REST endpoint.
pub const DEFAULT_VIES_URL: &str = "https://ec.europa.eu/taxation_customs/vies/rest-api";

/// Settings of the VIES client.
#[derive(Debug, Clone)]
pub struct ViesSettings {
    /// REST base URL without a trailing slash.
    pub base_url: String,
    /// Request timeout.
    pub timeout: Duration,
    /// Connect timeout.
    pub connect_timeout: Duration,
    /// Your own EU VAT number. With it VIES returns a consultation number as proof of the check.
    pub requester: Option<VatNumber>,
    /// Call `/check-vat-test-service`, which answers from fixed scenarios instead of real data.
    pub use_test_service: bool,
}

impl Default for ViesSettings {
    fn default() -> Self {
        Self {
            base_url: DEFAULT_VIES_URL.to_owned(),
            timeout: Duration::from_secs(10),
            connect_timeout: Duration::from_secs(5),
            requester: None,
            use_test_service: false,
        }
    }
}

/// Trader details to compare with the record (approximate matching). Every field is optional.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TraderDetails {
    /// Company name.
    pub name: Option<String>,
    /// Street and number.
    pub street: Option<String>,
    /// Postal code.
    pub postal_code: Option<String>,
    /// City.
    pub city: Option<String>,
    /// Company type, such as `GmbH`.
    pub company_type: Option<String>,
}

/// The availability of one member state's VIES service.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Availability {
    /// The member state answers.
    Available,
    /// The member state is down.
    Unavailable,
    /// The Commission does not monitor this member state.
    MonitoringDisabled,
    /// Any other value the API returns.
    Other(String),
}

/// What `/check-status` says about the service.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ViesStatus {
    /// Whether the VIES web application as a whole is available.
    pub available: bool,
    /// The state of every member state's service, by VAT prefix (`EL` for Greece).
    pub countries: Vec<(String, Availability)>,
}

impl ViesStatus {
    /// Whether the member state with this VAT prefix is reported as available.
    #[must_use]
    pub fn is_available(&self, prefix: &str) -> bool {
        self.countries
            .iter()
            .any(|(code, availability)| code == prefix && *availability == Availability::Available)
    }
}

/// A client for the VIES REST API.
///
/// `valid == false` is a normal answer. Member state downtime (`MS_UNAVAILABLE`,
/// `SERVICE_UNAVAILABLE`, `TIMEOUT`, concurrency limits) is [`Error::ServiceUnavailable`], so a
/// caller can tell "not registered" from "could not ask".
#[derive(Clone)]
pub struct ViesClient {
    settings: ViesSettings,
    http: reqwest::Client,
}

impl fmt::Debug for ViesClient {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ViesClient")
            .field("base_url", &self.settings.base_url)
            .field("requester", &self.settings.requester)
            .finish_non_exhaustive()
    }
}

impl ViesClient {
    /// Build a client from settings.
    ///
    /// # Errors
    ///
    /// [`Error::Config`] when the HTTP client cannot be built.
    pub fn new(settings: ViesSettings) -> Result<Self> {
        let http = build_client(settings.timeout, settings.connect_timeout)?;

        Ok(Self { settings, http })
    }

    /// The settings this client was built with.
    #[must_use]
    pub fn settings(&self) -> &ViesSettings {
        &self.settings
    }

    /// Ask VIES whether the number is registered.
    ///
    /// # Errors
    ///
    /// [`Error::Unsupported`] for GB, CH and NO numbers, [`Error::ServiceUnavailable`] and
    /// [`Error::Timeout`] when VIES or the member state cannot answer, [`Error::Rejected`] when
    /// VIES refuses the request.
    pub async fn check(&self, number: &VatNumber) -> Result<VatCheck> {
        self.check_with(number, &TraderDetails::default()).await
    }

    /// Like [`check`](Self::check), also sending trader details for approximate matching.
    ///
    /// # Errors
    ///
    /// See [`check`](Self::check).
    pub async fn check_with(&self, number: &VatNumber, trader: &TraderDetails) -> Result<VatCheck> {
        if !number.country().in_vies() {
            return Err(Error::Unsupported {
                country: number.country(),
                service: Service::Vies,
            });
        }

        let (prefix, digits) = number.vies_parts();
        let mut body = json!({ "countryCode": prefix, "vatNumber": digits });

        if let Some(requester) = &self.settings.requester {
            let (requester_prefix, requester_number) = requester.vies_parts();

            body["requesterMemberStateCode"] = json!(requester_prefix);
            body["requesterNumber"] = json!(requester_number);
        }

        for (key, value) in [
            ("traderName", &trader.name),
            ("traderStreet", &trader.street),
            ("traderPostalCode", &trader.postal_code),
            ("traderCity", &trader.city),
            ("traderCompanyType", &trader.company_type),
        ] {
            if let Some(value) = value.as_ref().filter(|value| !value.is_empty()) {
                body[key] = json!(value);
            }
        }

        let path = if self.settings.use_test_service {
            "check-vat-test-service"
        } else {
            "check-vat-number"
        };
        let url = format!("{}/{path}", self.settings.base_url.trim_end_matches('/'));
        let response = self
            .http
            .post(url)
            .json(&body)
            .send()
            .await
            .map_err(|error| Error::transport(Service::Vies, error))?;
        let status = response.status();
        let text = response
            .text()
            .await
            .map_err(|error| Error::transport(Service::Vies, error))?;

        parse_response(number, status.as_u16(), &text)
    }

    /// The availability of every member state's service (`/check-status`).
    ///
    /// # Errors
    ///
    /// [`Error::ServiceUnavailable`], [`Error::Timeout`] or [`Error::InvalidResponse`].
    pub async fn status(&self) -> Result<ViesStatus> {
        let url = format!("{}/check-status", self.settings.base_url.trim_end_matches('/'));
        let response = self
            .http
            .get(url)
            .send()
            .await
            .map_err(|error| Error::transport(Service::Vies, error))?;
        let status = response.status();
        let text = response
            .text()
            .await
            .map_err(|error| Error::transport(Service::Vies, error))?;

        if !status.is_success() {
            return Err(http_failure(status.as_u16()));
        }

        let value: Value = serde_json::from_str(&text).map_err(|error| invalid(error.to_string()))?;
        let available = value
            .pointer("/vow/available")
            .and_then(Value::as_bool)
            .ok_or_else(|| invalid("missing vow.available".to_owned()))?;
        let countries = value
            .get("countries")
            .and_then(Value::as_array)
            .map(|countries| {
                countries
                    .iter()
                    .filter_map(|entry| {
                        let code = entry.get("countryCode")?.as_str()?.to_owned();
                        let availability = match entry.get("availability")?.as_str()? {
                            "Available" => Availability::Available,
                            "Unavailable" => Availability::Unavailable,
                            "Monitoring Disabled" => Availability::MonitoringDisabled,
                            other => Availability::Other(other.to_owned()),
                        };

                        Some((code, availability))
                    })
                    .collect()
            })
            .unwrap_or_default();

        Ok(ViesStatus { available, countries })
    }
}

fn invalid(reason: String) -> Error {
    Error::InvalidResponse {
        service: Service::Vies,
        reason,
    }
}

fn http_failure(status: u16) -> Error {
    if status == 429 || status >= 500 {
        Error::ServiceUnavailable {
            service: Service::Vies,
            reason: format!("HTTP {status}"),
        }
    } else {
        Error::Rejected {
            service: Service::Vies,
            reason: format!("HTTP {status}"),
        }
    }
}

/// Map a VIES error code to the typed error.
fn map_code(code: &str, number: &VatNumber) -> Error {
    match code {
        "INVALID_INPUT" => Error::InvalidNumber(FormatError::Malformed(number.country())),
        "SERVICE_UNAVAILABLE"
        | "MS_UNAVAILABLE"
        | "TIMEOUT"
        | "GLOBAL_MAX_CONCURRENT_REQ"
        | "GLOBAL_MAX_CONCURRENT_REQ_TIME"
        | "MS_MAX_CONCURRENT_REQ"
        | "MS_MAX_CONCURRENT_REQ_TIME" => Error::ServiceUnavailable {
            service: Service::Vies,
            reason: code.to_owned(),
        },
        other => Error::Rejected {
            service: Service::Vies,
            reason: other.to_owned(),
        },
    }
}

fn text(value: &Value, key: &str) -> Option<String> {
    value
        .get(key)?
        .as_str()
        .map(str::trim)
        .filter(|text| !text.is_empty() && *text != "---")
        .map(str::to_owned)
}

fn matched(value: &Value, key: &str) -> Option<Match> {
    Match::from_code(value.get(key)?.as_str()?)
}

fn parse_response(number: &VatNumber, status: u16, body: &str) -> Result<VatCheck> {
    let value: Option<Value> = serde_json::from_str(body).ok();

    if let Some(value) = &value {
        let failed = value.get("actionSucceed").and_then(Value::as_bool) == Some(false);
        let code = value
            .get("errorWrappers")
            .and_then(Value::as_array)
            .and_then(|wrappers| wrappers.first())
            .and_then(|wrapper| wrapper.get("error"))
            .and_then(Value::as_str);

        if let Some(code) = code {
            return Err(map_code(code, number));
        }

        if failed {
            return Err(http_failure(status.max(400)));
        }

        // The legacy `userError` field also carries member state outages.
        if let Some(code) = value.get("userError").and_then(Value::as_str)
            && !matches!(code, "VALID" | "INVALID")
        {
            return Err(map_code(code, number));
        }
    }

    if !(200..300).contains(&status) {
        return Err(http_failure(status));
    }

    let value = value.ok_or_else(|| invalid("the body is not JSON".to_owned()))?;
    let valid = value
        .get("valid")
        .and_then(Value::as_bool)
        .ok_or_else(|| invalid("missing `valid`".to_owned()))?;

    let has_trader = [
        "traderName",
        "traderStreet",
        "traderPostalCode",
        "traderCity",
        "traderCompanyType",
    ]
    .iter()
    .any(|key| value.get(*key).is_some());
    let trader = has_trader.then(|| TraderMatch {
        name: text(&value, "traderName"),
        name_match: matched(&value, "traderNameMatch"),
        street: text(&value, "traderStreet"),
        street_match: matched(&value, "traderStreetMatch"),
        postal_code: text(&value, "traderPostalCode"),
        postal_code_match: matched(&value, "traderPostalCodeMatch"),
        city: text(&value, "traderCity"),
        city_match: matched(&value, "traderCityMatch"),
        company_type: text(&value, "traderCompanyType"),
        company_type_match: matched(&value, "traderCompanyTypeMatch"),
    });

    Ok(VatCheck {
        vat_number: number.clone(),
        valid,
        name: text(&value, "name"),
        address: text(&value, "address"),
        consultation_number: text(&value, "requestIdentifier"),
        checked_at: text(&value, "requestDate"),
        trader,
        source: Service::Vies,
    })
}
