use std::fmt;
use std::time::Duration;

use ::laravel::config::Section;
use ::laravel::time::ExactDuration;

use crate::country::Country;
use crate::error::{Error, Result};
use crate::hmrc::HmrcSettings;
use crate::number::VatNumber;
use crate::vies::ViesSettings;

/// The `vat` configuration section, read from the environment (`config/vat.php`).
///
/// Override single fields in `src/app.rs` with
/// `config.section_mut::<VatConfig>().default_country = Some(Country::De)`.
#[derive(Clone, Section)]
pub struct VatConfig {
    /// Country assumed for numbers typed without a prefix, such as `DE`.
    #[env("VAT_DEFAULT_COUNTRY")]
    pub default_country: Option<Country>,
    /// VIES REST base URL, for proxies and tests.
    #[env("VAT_VIES_URL", default = "https://ec.europa.eu/taxation_customs/vies/rest-api")]
    pub vies_url: String,
    /// VIES request timeout.
    #[env("VAT_VIES_TIMEOUT", seconds, default = 10)]
    pub vies_timeout: ExactDuration,
    /// VIES connect timeout.
    #[env("VAT_VIES_CONNECT_TIMEOUT", seconds, default = 5)]
    pub vies_connect_timeout: ExactDuration,
    /// Your own EU VAT number: VIES then returns a consultation number as proof of each check.
    #[env("VAT_REQUESTER")]
    pub requester: Option<String>,
    /// Use VIES's test service (`/check-vat-test-service`) instead of the real data.
    #[env("VAT_VIES_TEST_SERVICE", default = false)]
    pub vies_test_service: bool,
    /// How long definitive answers are cached, in seconds. `0` turns the cache off.
    #[env("VAT_CACHE_TTL", seconds, default = 86400)]
    pub cache_ttl: ExactDuration,
    /// HMRC application client id. Without it, `GB` numbers cannot be checked online.
    #[env("HMRC_CLIENT_ID")]
    pub hmrc_client_id: Option<String>,
    /// HMRC application client secret.
    #[env("HMRC_CLIENT_SECRET")]
    pub hmrc_client_secret: Option<String>,
    /// Use the HMRC sandbox (mock numbers) instead of production.
    #[env("HMRC_SANDBOX", default = false)]
    pub hmrc_sandbox: bool,
    /// HMRC base URL override, for proxies and tests.
    #[env("HMRC_BASE_URL")]
    pub hmrc_base_url: Option<String>,
    /// Your own UK VAT number: HMRC then returns a reference number as proof of each check.
    #[env("HMRC_REQUESTER")]
    pub hmrc_requester: Option<String>,
}

impl fmt::Debug for VatConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VatConfig")
            .field("default_country", &self.default_country)
            .field("vies_url", &self.vies_url)
            .field("hmrc_client_id", &self.hmrc_client_id)
            .field(
                "hmrc_client_secret",
                &if self
                    .hmrc_client_secret
                    .as_deref()
                    .is_some_and(|secret| !secret.is_empty())
                {
                    "<redacted>"
                } else {
                    "<unset>"
                },
            )
            .finish_non_exhaustive()
    }
}

fn non_empty(value: &Option<String>) -> Option<&str> {
    value.as_deref().map(str::trim).filter(|value| !value.is_empty())
}

impl VatConfig {
    /// The framework-independent VIES settings.
    ///
    /// # Errors
    ///
    /// [`Error::Config`] when `VAT_REQUESTER` is not a valid VAT number.
    pub fn vies_settings(&self) -> Result<ViesSettings> {
        let requester = non_empty(&self.requester)
            .map(|text| {
                VatNumber::parse_for(text, self.default_country.unwrap_or(Country::De))
                    .map_err(|error| Error::Config(format!("VAT_REQUESTER: {error}")))
            })
            .transpose()?;

        Ok(ViesSettings {
            base_url: self.vies_url.clone(),
            timeout: self.vies_timeout.into(),
            connect_timeout: self.vies_connect_timeout.into(),
            requester,
            use_test_service: self.vies_test_service,
        })
    }

    /// The HMRC settings, or `None` when no client id and secret are configured.
    ///
    /// # Errors
    ///
    /// [`Error::Config`] when `HMRC_REQUESTER` is not a valid GB VAT number.
    pub fn hmrc_settings(&self) -> Result<Option<HmrcSettings>> {
        let (Some(id), Some(secret)) = (non_empty(&self.hmrc_client_id), non_empty(&self.hmrc_client_secret)) else {
            return Ok(None);
        };

        let mut settings = HmrcSettings::new(id, secret);

        if self.hmrc_sandbox {
            settings = settings.sandbox();
        }

        if let Some(url) = non_empty(&self.hmrc_base_url) {
            settings.base_url = url.to_owned();
        }

        settings.timeout = Duration::from(self.vies_timeout);
        settings.connect_timeout = Duration::from(self.vies_connect_timeout);
        settings.requester = non_empty(&self.hmrc_requester)
            .map(|text| {
                VatNumber::parse_for(text, Country::Gb)
                    .map_err(|error| Error::Config(format!("HMRC_REQUESTER: {error}")))
            })
            .transpose()?;

        Ok(Some(settings))
    }
}
