use std::sync::Arc;
use std::time::Duration;

use crate::cache::VatCache;
use crate::check::{Service, VatCheck};
use crate::country::Country;
use crate::error::{Error, Result};
use crate::hmrc::HmrcClient;
use crate::number::VatNumber;
use crate::vies::ViesClient;

/// Checks a number with the right service and an optional cache.
///
/// EU and Northern Ireland numbers go to VIES, Great Britain numbers to HMRC when a
/// [`HmrcClient`] is set. Switzerland and Norway have no online service here and give
/// [`Error::Unsupported`].
#[derive(Debug, Clone)]
pub struct VatChecker {
    vies: ViesClient,
    hmrc: Option<Arc<HmrcClient>>,
    cache: Option<Arc<dyn VatCache>>,
    cache_ttl: Duration,
}

impl VatChecker {
    /// A checker that asks VIES, without cache and without HMRC.
    #[must_use]
    pub fn new(vies: ViesClient) -> Self {
        Self {
            vies,
            hmrc: None,
            cache: None,
            cache_ttl: Duration::from_secs(24 * 60 * 60),
        }
    }

    /// Route Great Britain numbers to HMRC.
    #[must_use]
    pub fn with_hmrc(mut self, hmrc: HmrcClient) -> Self {
        self.hmrc = Some(Arc::new(hmrc));
        self
    }

    /// Keep definitive answers in `cache` for `ttl`.
    #[must_use]
    pub fn with_cache(mut self, cache: Arc<dyn VatCache>, ttl: Duration) -> Self {
        self.cache = Some(cache);
        self.cache_ttl = ttl;
        self
    }

    /// The VIES client.
    #[must_use]
    pub fn vies(&self) -> &ViesClient {
        &self.vies
    }

    /// Whether Great Britain numbers can be checked.
    #[must_use]
    pub fn has_hmrc(&self) -> bool {
        self.hmrc.is_some()
    }

    /// Parse `input` (format and check digit, `default_country` for a missing prefix) and ask the
    /// right service.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidNumber`] before any request when the number fails the offline check, and
    /// the errors of [`check_number`](Self::check_number).
    pub async fn check(&self, input: &str, default_country: Option<Country>) -> Result<VatCheck> {
        let number = VatNumber::parse_with(input, default_country, crate::Level::Checksum)?;

        self.check_number(&number).await
    }

    /// Ask the right service about a parsed number, through the cache.
    ///
    /// # Errors
    ///
    /// [`Error::Unsupported`], [`Error::ServiceUnavailable`], [`Error::Timeout`],
    /// [`Error::Rejected`], [`Error::Authentication`], [`Error::Transport`] and
    /// [`Error::InvalidResponse`]. An unregistered number is `Ok` with `valid == false`.
    pub async fn check_number(&self, number: &VatNumber) -> Result<VatCheck> {
        let key = format!("laravel-vat:{}", number.compact());

        if let Some(cache) = &self.cache
            && let Some(stored) = cache.get(&key)
            && let Ok(hit) = serde_json::from_str::<VatCheck>(&stored)
        {
            return Ok(hit);
        }

        let result = match number.country() {
            Country::Gb => match &self.hmrc {
                Some(hmrc) => hmrc.check(number).await?,
                None => {
                    return Err(Error::Unsupported {
                        country: Country::Gb,
                        service: Service::Vies,
                    });
                }
            },
            _ => self.vies.check(number).await?,
        };

        // A consultation number is proof of one specific check, so such answers are never reused.
        if let Some(cache) = &self.cache
            && result.consultation_number.is_none()
            && let Ok(stored) = serde_json::to_string(&result)
        {
            cache.put(&key, stored, self.cache_ttl);
        }

        Ok(result)
    }
}
