//! VAT numbers, VIES and HMRC checks, VAT rates and VAT calculations for
//! [Laravel Rust](https://laravel.com/rust).
//!
//! The crate has two layers:
//!
//! - The **core** does not depend on any framework and compiles with `--no-default-features`:
//!   - offline validation of VAT numbers (format and check digit) for the EU member states,
//!     Northern Ireland, Great Britain, Switzerland and Norway: [`VatNumber`], [`validate`],
//!     [`validate_format`];
//!   - online checks: [`ViesClient`] (EU VIES REST API), [`HmrcClient`] (HMRC "Check a UK VAT
//!     number", OAuth) and [`VatChecker`], which routes by country and caches through [`VatCache`];
//!   - [`rates`]: standard and reduced rates with a data version date;
//!   - [`Calculator`] (exact decimal net, tax and gross) and [`treatment`] (reverse charge helper).
//! - The **`laravel` feature** (on by default) adds [`integration`]: a config section, the
//!   [`VatServiceProvider`], the [`VatNumberRule`] validation rule and the `vat:check` command.
//!
//! The HMRC client secret is never logged, never part of an error and redacted from `Debug` output.
//! Nothing here is tax advice.

mod cache;
mod calculator;
mod check;
mod checker;
mod checksum;
mod country;
mod error;
mod hmrc;
mod http;
mod number;
pub mod rates;
mod supply;
mod vies;

#[cfg(feature = "laravel")]
pub mod integration;

pub use cache::{MemoryCache, VatCache};
pub use calculator::{Amounts, Calculator, NegativeRate};
pub use check::{Match, Service, TraderMatch, VatCheck};
pub use checker::VatChecker;
pub use country::{Country, UnknownCountry};
pub use error::{Error, Result};
pub use hmrc::{DEFAULT_HMRC_URL, HmrcClient, HmrcSettings, SANDBOX_HMRC_URL};
pub use number::{FormatError, Level, VatNumber, normalize, validate, validate_format};
pub use rates::{CountryRates, RateTable, RatesError};
pub use supply::{Treatment, treatment};
pub use vies::{Availability, DEFAULT_VIES_URL, TraderDetails, ViesClient, ViesSettings, ViesStatus};

#[cfg(feature = "laravel")]
pub use integration::{Outage, VatConfig, VatNumberRule, VatServiceProvider};
