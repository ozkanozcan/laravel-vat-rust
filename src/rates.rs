//! VAT rates per country, bundled from `data/rates.csv`.
//!
//! The data comes from the EU's TEDB (EU member states) and the national tax authorities
//! (UK, Switzerland, Norway); see `data/SOURCES.md` for sources and how to update it. Rates change:
//! check [`data_version`] and, for anything that matters, the tax authority.

use std::str::FromStr;
use std::sync::OnceLock;

use rust_decimal::Decimal;

use crate::country::Country;

const BUNDLED_CSV: &str = include_str!("../data/rates.csv");
const BUNDLED_VERSION: &str = include_str!("../data/VERSION");

/// The rates of one country. Percentages, so `19` means 19 %.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CountryRates {
    /// The country.
    pub country: Country,
    /// The standard rate.
    pub standard: Decimal,
    /// The reduced rates, highest first.
    pub reduced: Vec<Decimal>,
    /// The super-reduced rate (below 5 %), when the country has one.
    pub super_reduced: Option<Decimal>,
    /// The parking rate (a reduced rate of at least 12 % for goods the Directive grandfathers).
    pub parking: Option<Decimal>,
    /// Remarks: territories left out, which supplies a rate covers.
    pub note: String,
}

/// A malformed rate table.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RatesError {
    /// A line does not have the six columns.
    #[error("line {0}: expected 6 columns")]
    Columns(usize),
    /// The country code is unknown.
    #[error("line {0}: unknown country `{1}`")]
    Country(usize, String),
    /// A rate is not a decimal number.
    #[error("line {0}: `{1}` is not a rate")]
    Rate(usize, String),
}

/// A set of rates, by country.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RateTable {
    rows: Vec<CountryRates>,
}

impl RateTable {
    /// Parse a table in the format of `data/rates.csv`: a header line, then
    /// `country,standard,reduced,super_reduced,parking,note`. Several reduced rates are separated by
    /// `|`. A note must not contain commas.
    ///
    /// # Errors
    ///
    /// [`RatesError`] for a line that does not parse.
    pub fn from_csv(csv: &str) -> Result<Self, RatesError> {
        let mut rows = Vec::new();

        for (index, line) in csv.lines().enumerate().skip(1) {
            let line_number = index + 1;

            if line.trim().is_empty() {
                continue;
            }

            let columns: Vec<&str> = line.splitn(6, ',').collect();

            if columns.len() != 6 {
                return Err(RatesError::Columns(line_number));
            }

            let country = Country::from_code(columns[0])
                .ok_or_else(|| RatesError::Country(line_number, columns[0].to_owned()))?;
            let rate =
                |text: &str| Decimal::from_str(text.trim()).map_err(|_| RatesError::Rate(line_number, text.to_owned()));
            let optional = |text: &str| {
                if text.trim().is_empty() {
                    Ok(None)
                } else {
                    rate(text).map(Some)
                }
            };

            let mut reduced = columns[2]
                .split('|')
                .filter(|text| !text.trim().is_empty())
                .map(rate)
                .collect::<Result<Vec<_>, _>>()?;

            reduced.sort_by(|left, right| right.cmp(left));

            rows.push(CountryRates {
                country,
                standard: rate(columns[1])?,
                reduced,
                super_reduced: optional(columns[3])?,
                parking: optional(columns[4])?,
                note: columns[5].trim().to_owned(),
            });
        }

        Ok(Self { rows })
    }

    /// The bundled table.
    #[must_use]
    pub fn bundled() -> &'static Self {
        static TABLE: OnceLock<RateTable> = OnceLock::new();

        TABLE.get_or_init(|| Self::from_csv(BUNDLED_CSV).unwrap_or_default())
    }

    /// The rates of `country`.
    #[must_use]
    pub fn get(&self, country: Country) -> Option<&CountryRates> {
        self.rows.iter().find(|row| row.country == country)
    }

    /// Every row.
    #[must_use]
    pub fn all(&self) -> &[CountryRates] {
        &self.rows
    }
}

/// The date (`YYYY-MM-DD`) the bundled rates were collected.
#[must_use]
pub fn data_version() -> &'static str {
    BUNDLED_VERSION.trim()
}

/// The bundled rates of `country`.
#[must_use]
pub fn rates(country: Country) -> Option<&'static CountryRates> {
    RateTable::bundled().get(country)
}

/// The bundled standard rate of `country`, as a percentage.
#[must_use]
pub fn standard_rate(country: Country) -> Option<Decimal> {
    rates(country).map(|rates| rates.standard)
}
