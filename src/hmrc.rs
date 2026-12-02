//! HMRC's "Check a UK VAT number" API, version 2.
//!
//! Version 2 needs an HMRC Developer Hub application (OAuth 2.0 client credentials, scope
//! `read:vat`). Register at <https://developer.service.hmrc.gov.uk/> and test in the sandbox
//! first. Great Britain numbers (`GB`) only; Northern Ireland (`XI`) numbers go through VIES.

use std::fmt;
use std::time::{Duration, Instant};

use serde_json::Value;
use tokio::sync::Mutex;

use crate::check::{Service, VatCheck};
use crate::country::Country;
use crate::error::{Error, Result};
use crate::http::build_client;
use crate::number::{FormatError, VatNumber};

/// The production API.
pub const DEFAULT_HMRC_URL: &str = "https://api.service.hmrc.gov.uk";
/// The sandbox API, with mock VAT numbers.
pub const SANDBOX_HMRC_URL: &str = "https://test-api.service.hmrc.gov.uk";

const ACCEPT: &str = "application/vnd.hmrc.2.0+json";
const SCOPE: &str = "read:vat";

/// Settings of the HMRC client.
#[derive(Clone)]
pub struct HmrcSettings {
    /// The application's client id from the Developer Hub.
    pub client_id: String,
    /// One of the application's client secrets. Never logged and redacted from `Debug`.
    pub client_secret: String,
    /// API base URL without a trailing slash.
    pub base_url: String,
    /// Your own UK VAT number. With it HMRC returns a reference number as proof of the check.
    pub requester: Option<VatNumber>,
    /// Request timeout.
    pub timeout: Duration,
    /// Connect timeout.
    pub connect_timeout: Duration,
}

impl HmrcSettings {
    /// Settings for the production API.
    #[must_use]
    pub fn new(client_id: impl Into<String>, client_secret: impl Into<String>) -> Self {
        Self {
            client_id: client_id.into(),
            client_secret: client_secret.into(),
            base_url: DEFAULT_HMRC_URL.to_owned(),
            requester: None,
            timeout: Duration::from_secs(10),
            connect_timeout: Duration::from_secs(5),
        }
    }

    /// Use the sandbox API.
    #[must_use]
    pub fn sandbox(mut self) -> Self {
        self.base_url = SANDBOX_HMRC_URL.to_owned();
        self
    }
}

impl fmt::Debug for HmrcSettings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HmrcSettings")
            .field("client_id", &self.client_id)
            .field("client_secret", &"<redacted>")
            .field("base_url", &self.base_url)
            .field("requester", &self.requester)
            .finish_non_exhaustive()
    }
}

struct Token {
    value: String,
    expires: Instant,
}

/// A client for HMRC's Check a UK VAT number API. It fetches and caches the OAuth token itself.
pub struct HmrcClient {
    settings: HmrcSettings,
    http: reqwest::Client,
    token: Mutex<Option<Token>>,
}

impl fmt::Debug for HmrcClient {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HmrcClient")
            .field("settings", &self.settings)
            .finish_non_exhaustive()
    }
}

impl HmrcClient {
    /// Build a client from settings.
    ///
    /// # Errors
    ///
    /// [`Error::Config`] when the client id or secret is empty, the requester is not a GB number
    /// or the HTTP client cannot be built.
    pub fn new(settings: HmrcSettings) -> Result<Self> {
        if settings.client_id.is_empty() || settings.client_secret.is_empty() {
            return Err(Error::Config("the HMRC client id and secret are required".to_owned()));
        }

        if let Some(requester) = &settings.requester
            && requester.country() != Country::Gb
        {
            return Err(Error::Config("the HMRC requester must be a GB VAT number".to_owned()));
        }

        let http = build_client(settings.timeout, settings.connect_timeout)?;

        Ok(Self {
            settings,
            http,
            token: Mutex::new(None),
        })
    }

    /// The settings this client was built with.
    #[must_use]
    pub fn settings(&self) -> &HmrcSettings {
        &self.settings
    }

    /// Ask HMRC whether a UK VAT number is registered.
    ///
    /// # Errors
    ///
    /// [`Error::Unsupported`] for anything but a nine or twelve digit GB number,
    /// [`Error::Authentication`] when HMRC refuses the credentials, [`Error::ServiceUnavailable`]
    /// and [`Error::Timeout`] when HMRC cannot answer, [`Error::Rejected`] for a refused request.
    pub async fn check(&self, number: &VatNumber) -> Result<VatCheck> {
        let digits_only = number.number().bytes().all(|byte| byte.is_ascii_digit());

        if number.country() != Country::Gb || !digits_only {
            return Err(Error::Unsupported {
                country: number.country(),
                service: Service::Hmrc,
            });
        }

        let mut url = format!(
            "{}/organisations/vat/check-vat-number/lookup/{}",
            self.settings.base_url.trim_end_matches('/'),
            number.number()
        );

        if let Some(requester) = &self.settings.requester {
            url.push('/');
            url.push_str(requester.number());
        }

        // A token revoked early shows up as 401: fetch a fresh one once and retry.
        for attempt in 0..2 {
            let token = self.access_token().await?;
            let response = self
                .http
                .get(&url)
                .header("Accept", ACCEPT)
                .bearer_auth(&token)
                .send()
                .await
                .map_err(|error| Error::transport(Service::Hmrc, error))?;
            let status = response.status().as_u16();
            let body = response
                .text()
                .await
                .map_err(|error| Error::transport(Service::Hmrc, error))?;

            if status == 401 && attempt == 0 {
                *self.token.lock().await = None;

                continue;
            }

            return parse_lookup(number, status, &body);
        }

        Err(Error::Authentication {
            service: Service::Hmrc,
            reason: "the access token was refused".to_owned(),
        })
    }

    async fn access_token(&self) -> Result<String> {
        let mut cached = self.token.lock().await;

        if let Some(token) = cached.as_ref()
            && token.expires > Instant::now()
        {
            return Ok(token.value.clone());
        }

        let url = format!("{}/oauth/token", self.settings.base_url.trim_end_matches('/'));
        let response = self
            .http
            .post(url)
            .form(&[
                ("grant_type", "client_credentials"),
                ("client_id", self.settings.client_id.as_str()),
                ("client_secret", self.settings.client_secret.as_str()),
                ("scope", SCOPE),
            ])
            .send()
            .await
            .map_err(|error| Error::transport(Service::Hmrc, error))?;
        let status = response.status().as_u16();
        let body = response
            .text()
            .await
            .map_err(|error| Error::transport(Service::Hmrc, error))?;
        let value: Option<Value> = serde_json::from_str(&body).ok();

        if status == 429 || status >= 500 {
            return Err(Error::ServiceUnavailable {
                service: Service::Hmrc,
                reason: format!("token endpoint answered HTTP {status}"),
            });
        }

        if !(200..300).contains(&status) {
            let reason = value
                .as_ref()
                .and_then(|value| value.get("error").or_else(|| value.get("code")))
                .and_then(Value::as_str)
                .map_or_else(|| format!("HTTP {status}"), str::to_owned);

            return Err(Error::Authentication {
                service: Service::Hmrc,
                reason,
            });
        }

        let value = value.ok_or_else(|| invalid("the token response is not JSON"))?;
        let token = value
            .get("access_token")
            .and_then(Value::as_str)
            .ok_or_else(|| invalid("the token response has no access_token"))?
            .to_owned();
        let lifetime = value.get("expires_in").and_then(Value::as_u64).unwrap_or(3600);
        // Renew a minute early so a token never expires in flight.
        let expires = Instant::now() + Duration::from_secs(lifetime.saturating_sub(60));

        *cached = Some(Token {
            value: token.clone(),
            expires,
        });

        Ok(token)
    }
}

fn invalid(reason: &str) -> Error {
    Error::InvalidResponse {
        service: Service::Hmrc,
        reason: reason.to_owned(),
    }
}

fn parse_lookup(number: &VatNumber, status: u16, body: &str) -> Result<VatCheck> {
    let value: Option<Value> = serde_json::from_str(body).ok();
    let message = value
        .as_ref()
        .and_then(|value| value.get("message"))
        .and_then(Value::as_str)
        .unwrap_or_default();
    let code = value
        .as_ref()
        .and_then(|value| value.get("code"))
        .and_then(Value::as_str)
        .unwrap_or_default();

    match status {
        200..=299 => {}
        // `NOT_FOUND`: "targetVrn does not match a registered company".
        404 => {
            return Ok(VatCheck {
                vat_number: number.clone(),
                valid: false,
                name: None,
                address: None,
                consultation_number: None,
                checked_at: None,
                trader: None,
                source: Service::Hmrc,
            });
        }
        400 if message.contains("targetVrn") => {
            return Err(Error::InvalidNumber(FormatError::Malformed(Country::Gb)));
        }
        400 | 403 => {
            return Err(Error::Rejected {
                service: Service::Hmrc,
                reason: if message.is_empty() {
                    code.to_owned()
                } else {
                    message.to_owned()
                },
            });
        }
        401 => {
            return Err(Error::Authentication {
                service: Service::Hmrc,
                reason: "the access token was refused".to_owned(),
            });
        }
        429 | 500..=599 => {
            return Err(Error::ServiceUnavailable {
                service: Service::Hmrc,
                reason: if code.is_empty() {
                    format!("HTTP {status}")
                } else {
                    code.to_owned()
                },
            });
        }
        other => {
            return Err(Error::Rejected {
                service: Service::Hmrc,
                reason: format!("HTTP {other}"),
            });
        }
    }

    let value = value.ok_or_else(|| invalid("the body is not JSON"))?;
    let target = value.get("target").ok_or_else(|| invalid("missing `target`"))?;
    let name = target.get("name").and_then(Value::as_str).map(str::to_owned);
    let address = target.get("address").map(|address| {
        ["line1", "line2", "line3", "line4", "line5", "postcode", "countryCode"]
            .iter()
            .filter_map(|key| address.get(*key).and_then(Value::as_str))
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(", ")
    });

    Ok(VatCheck {
        vat_number: number.clone(),
        valid: true,
        name,
        address: address.filter(|address| !address.is_empty()),
        consultation_number: value
            .get("consultationNumber")
            .and_then(Value::as_str)
            .map(str::to_owned),
        checked_at: value.get("processingDate").and_then(Value::as_str).map(str::to_owned),
        trader: None,
        source: Service::Hmrc,
    })
}
