use ::laravel::console::{Console, command};
use ::laravel::container::Inject;

use crate::checker::VatChecker;
use crate::country::Country;
use crate::integration::config::VatConfig;
use crate::number::{Level, VatNumber};

/// Check a VAT number: offline first, then online with VIES or HMRC.
#[command("vat:check")]
pub async fn vat_check(
    /// The VAT number, with its country prefix.
    number: String,
    /// Country for a number without prefix, such as DE. Defaults to VAT_DEFAULT_COUNTRY.
    #[arg(long)]
    country: Option<String>,
    /// Only validate format and check digit, do not call VIES or HMRC.
    #[arg(long)]
    offline: bool,
    console: &mut Console,
    checker: Inject<VatChecker>,
) -> u8 {
    let default_country = match country.as_deref().filter(|code| !code.is_empty()) {
        Some(code) => match Country::from_code(code) {
            Some(country) => Some(country),
            None => {
                console.error(format!("Unknown country code [{code}]."));

                return 2;
            }
        },
        None => ::laravel::config().section::<VatConfig>().default_country,
    };

    let parsed = match VatNumber::parse_with(&number, default_country, Level::Checksum) {
        Ok(parsed) => parsed,
        Err(error) => {
            console.error(error.to_string());

            return 1;
        }
    };

    console.line(format!("Number: {}", parsed.formatted()));
    console.line(format!("Country: {} ({})", parsed.country().name(), parsed.country()));
    console.success("Format and check digit are valid.");

    if offline {
        return 0;
    }

    match checker.check_number(&parsed).await {
        Ok(check) if check.valid => {
            console.success(format!("{} reports the number as registered.", check.source));

            if let Some(name) = &check.name {
                console.line(format!("Name: {name}"));
            }

            if let Some(address) = &check.address {
                console.line(format!("Address: {address}"));
            }

            if let Some(consultation) = &check.consultation_number {
                console.line(format!("Consultation number: {consultation}"));
            }

            0
        }
        Ok(check) => {
            console.error(format!("{} reports the number as not registered.", check.source));

            1
        }
        Err(error) if error.is_service_unavailable() => {
            console.warn(format!("Could not ask the service: {error}"));

            3
        }
        Err(error) => {
            console.error(error.to_string());

            1
        }
    }
}
