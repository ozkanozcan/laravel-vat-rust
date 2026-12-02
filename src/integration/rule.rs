use ::laravel::validation::{Field, RuleError, ValidationRule};

use crate::checker::VatChecker;
use crate::country::Country;
use crate::error::Error;
use crate::integration::config::VatConfig;
use crate::number::{Level, VatNumber};

/// What the online rule does when VIES or HMRC cannot answer (member state downtime is common).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Outage {
    /// Reject the field with a "could not be verified, try again later" message. The default.
    #[default]
    Reject,
    /// Accept the number on the strength of the offline check.
    Accept,
    /// Let a `503` reach the error handler.
    Fail,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    Format,
    Checksum,
    Online,
}

/// The validation rule for VAT numbers. The field's value is the number.
///
/// Three variants share one type:
///
/// - [`VatNumberRule::format`]: structure only, no check digit.
/// - [`VatNumberRule::checksum`]: structure and check digit, offline.
/// - [`VatNumberRule::online`]: the above, then VIES (EU, `XI`) or HMRC (`GB`, when configured).
///   Numbers of countries without an online service (`CH`, `NO`, `GB` without HMRC credentials)
///   pass on the offline check.
///
/// The rule does not run on a missing or blank value, so add `required` when the field is needed.
/// A number typed without a prefix belongs to [`country`](Self::country), the value of another
/// input field ([`country_field`](Self::country_field)) or `VAT_DEFAULT_COUNTRY`, in that order.
///
/// ```ignore
/// #[laravel::input]
/// #[validate(anyone)]
/// pub struct Company {
///     #[validate(required, VatNumberRule::online().country_field("country"))]
///     vat_id: String,
///     #[validate(required)]
///     country: String,
/// }
/// ```
///
/// Replace the message like any rule's with `VatNumberRule::online().message("...")`. A request the
/// service refuses (blocked IP, bad credentials) is a `500` or `503` for the error handler.
#[derive(Debug, Clone)]
pub struct VatNumberRule {
    mode: Mode,
    country: Option<Country>,
    country_field: Option<String>,
    outage: Outage,
}

impl VatNumberRule {
    fn with_mode(mode: Mode) -> Self {
        Self {
            mode,
            country: None,
            country_field: None,
            outage: Outage::default(),
        }
    }

    /// Check the structure only.
    #[must_use]
    pub fn format() -> Self {
        Self::with_mode(Mode::Format)
    }

    /// Check structure and check digit, offline.
    #[must_use]
    pub fn checksum() -> Self {
        Self::with_mode(Mode::Checksum)
    }

    /// Check structure and check digit, then ask VIES or HMRC.
    #[must_use]
    pub fn online() -> Self {
        Self::with_mode(Mode::Online)
    }

    /// Numbers without a prefix belong to this country.
    #[must_use]
    pub fn country(mut self, country: Country) -> Self {
        self.country = Some(country);
        self
    }

    /// Numbers without a prefix belong to the country in this top-level input field (`DE`, `GR`).
    #[must_use]
    pub fn country_field(mut self, field: impl Into<String>) -> Self {
        self.country_field = Some(field.into());
        self
    }

    /// What to do when the online service cannot answer. The default is [`Outage::Reject`].
    #[must_use]
    pub fn on_outage(mut self, outage: Outage) -> Self {
        self.outage = outage;
        self
    }

    fn default_country(&self, field: &Field<'_>) -> Option<Country> {
        self.country
            .or_else(|| {
                let name = self.country_field.as_deref()?;

                Country::from_code(field.input.get(name)?.as_str()?)
            })
            .or_else(|| ::laravel::config().section::<VatConfig>().default_country)
    }
}

impl ValidationRule for VatNumberRule {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let Some(input) = field.value.and_then(|value| value.as_str()) else {
            return Ok(());
        };

        if input.trim().is_empty() {
            return Ok(());
        }

        let level = if self.mode == Mode::Format {
            Level::Format
        } else {
            Level::Checksum
        };
        let default_country = self.default_country(field);
        let Ok(number) = VatNumber::parse_with(input, default_country, level) else {
            return Err(field.reject("The :attribute must be a valid VAT number."));
        };

        if self.mode != Mode::Online {
            return Ok(());
        }

        let checker = ::laravel::resolve::<VatChecker>().await?;

        match checker.check_number(&number).await {
            Ok(check) if check.valid => Ok(()),
            Ok(_) => Err(field.reject("The :attribute is not a registered VAT number.")),
            Err(Error::Unsupported { .. }) => Ok(()),
            Err(Error::InvalidNumber(_)) => Err(field.reject("The :attribute must be a valid VAT number.")),
            Err(error) if error.is_service_unavailable() => match self.outage {
                Outage::Accept => Ok(()),
                Outage::Reject => {
                    Err(field.reject("The :attribute could not be verified right now. Please try again later."))
                }
                Outage::Fail => Err(RuleError::Failed(::laravel::Error::new(503, error))),
            },
            Err(error) => Err(RuleError::Failed(::laravel::Error::new(500, error))),
        }
    }
}
