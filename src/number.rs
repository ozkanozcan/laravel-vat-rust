use std::fmt;
use std::str::FromStr;

use crate::checksum::{self, Reject};
use crate::country::Country;

/// How strictly a number is checked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Level {
    /// Length, characters and structure only.
    Format,
    /// Structure and the country's check digit algorithm.
    #[default]
    Checksum,
}

/// Why a VAT number was rejected offline.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum FormatError {
    /// Nothing but separators was given.
    #[error("The VAT number is empty.")]
    Empty,
    /// There is no country prefix and no default country was set.
    #[error("The VAT number has no country prefix.")]
    MissingCountry,
    /// The prefix is not a supported country.
    #[error("The country prefix `{0}` is not supported.")]
    UnknownCountry(String),
    /// The number does not have the structure of the country's VAT numbers.
    #[error("The VAT number is not a valid {0} VAT number.")]
    Malformed(Country),
    /// The structure is right, but the check digit is wrong.
    #[error("The check digit of the {0} VAT number is wrong.")]
    Checksum(Country),
}

/// A normalized VAT number: the country and the number without prefix, separators or suffix.
///
/// Greece is `EL` (`GR` is accepted), Switzerland keeps only the nine digits of `CHE-123.456.789
/// MWST` and Norway the nine digits of `123456789 MVA`.
///
/// ```
/// use laravel_vat::{Country, VatNumber};
///
/// let number = VatNumber::parse("de 136.695.976").unwrap();
///
/// assert_eq!(number.country(), Country::De);
/// assert_eq!(number.number(), "136695976");
/// assert_eq!(number.to_string(), "DE136695976");
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct VatNumber {
    country: Country,
    number: String,
}

impl VatNumber {
    /// Parse a number with its country prefix and check format and check digit.
    ///
    /// # Errors
    ///
    /// [`FormatError`] for a missing or unknown prefix, a malformed number or a wrong check digit.
    pub fn parse(input: &str) -> Result<Self, FormatError> {
        Self::parse_with(input, None, Level::Checksum)
    }

    /// Like [`parse`](Self::parse), but a number without prefix belongs to `country`.
    ///
    /// # Errors
    ///
    /// [`FormatError`], see [`parse`](Self::parse).
    pub fn parse_for(input: &str, country: Country) -> Result<Self, FormatError> {
        Self::parse_with(input, Some(country), Level::Checksum)
    }

    /// Parse and check only the format, not the check digit.
    ///
    /// # Errors
    ///
    /// [`FormatError`], except [`FormatError::Checksum`].
    pub fn parse_format(input: &str, default_country: Option<Country>) -> Result<Self, FormatError> {
        Self::parse_with(input, default_country, Level::Format)
    }

    /// Parse with an optional default country and a chosen [`Level`].
    ///
    /// An explicit prefix in the input always wins over the default country.
    ///
    /// # Errors
    ///
    /// [`FormatError`], see [`parse`](Self::parse).
    pub fn parse_with(input: &str, default_country: Option<Country>, level: Level) -> Result<Self, FormatError> {
        let cleaned = normalize(input);

        if cleaned.is_empty() {
            return Err(FormatError::Empty);
        }

        let (country, body) = split_prefix(&cleaned, default_country)?;
        let number = checksum::normalize_body(country, body);

        match checksum::check(country, &number) {
            Ok(()) => {}
            Err(Reject::Checksum) if level == Level::Format => {}
            Err(Reject::Checksum) => return Err(FormatError::Checksum(country)),
            Err(Reject::Format) => return Err(FormatError::Malformed(country)),
        }

        Ok(Self { country, number })
    }

    /// The country.
    #[must_use]
    pub fn country(&self) -> Country {
        self.country
    }

    /// The number without prefix or suffix.
    #[must_use]
    pub fn number(&self) -> &str {
        &self.number
    }

    /// The number as VIES wants it: the country prefix (`EL`, `XI`) and the number apart.
    #[must_use]
    pub fn vies_parts(&self) -> (&'static str, &str) {
        (self.country.vat_prefix(), &self.number)
    }

    /// The compact form with prefix and the national suffix: `DE136695976`, `CHE116281710MWST`,
    /// `NO923609016MVA`.
    #[must_use]
    pub fn compact(&self) -> String {
        match self.country {
            Country::Ch => format!("CHE{}MWST", self.number),
            Country::No => format!("NO{}MVA", self.number),
            country => format!("{}{}", country.vat_prefix(), self.number),
        }
    }

    /// The form people write: `CHE-116.281.710 MWST` for Switzerland, `923 609 016 MVA` for
    /// Norway and the compact form elsewhere.
    #[must_use]
    pub fn formatted(&self) -> String {
        let n = &self.number;

        match self.country {
            Country::Ch => format!("CHE-{}.{}.{} MWST", &n[..3], &n[3..6], &n[6..]),
            Country::No => format!("NO {} {} {} MVA", &n[..3], &n[3..6], &n[6..]),
            _ => self.compact(),
        }
    }
}

impl fmt::Display for VatNumber {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.compact())
    }
}

impl FromStr for VatNumber {
    type Err = FormatError;

    fn from_str(input: &str) -> Result<Self, Self::Err> {
        Self::parse(input)
    }
}

/// Remove spaces, dots, dashes, slashes and any other punctuation and upper-case the rest.
///
/// ```
/// assert_eq!(laravel_vat::normalize(" gr 094.259.216 "), "GR094259216");
/// ```
#[must_use]
pub fn normalize(input: &str) -> String {
    input
        .chars()
        .filter(|character| character.is_ascii_alphanumeric())
        .map(|character| character.to_ascii_uppercase())
        .collect()
}

/// Check format and check digit of a number with a country prefix.
///
/// # Errors
///
/// [`FormatError`].
pub fn validate(input: &str) -> Result<VatNumber, FormatError> {
    VatNumber::parse(input)
}

/// Check only the format of a number, with an optional default country for numbers without prefix.
///
/// # Errors
///
/// [`FormatError`], never [`FormatError::Checksum`].
pub fn validate_format(input: &str, default_country: Option<Country>) -> Result<VatNumber, FormatError> {
    VatNumber::parse_format(input, default_country)
}

fn split_prefix(cleaned: &str, default_country: Option<Country>) -> Result<(Country, &str), FormatError> {
    let prefixed = if cleaned.len() > 3 && cleaned.starts_with("CHE") {
        Some((Country::Ch, &cleaned[3..]))
    } else if cleaned.len() > 2 && cleaned[..2].bytes().all(|byte| byte.is_ascii_alphabetic()) {
        Country::from_code(&cleaned[..2]).map(|country| (country, &cleaned[2..]))
    } else {
        None
    };

    if let Some(found) = prefixed {
        return Ok(found);
    }

    if let Some(country) = default_country {
        return Ok((country, cleaned));
    }

    let head = &cleaned[..cleaned.len().min(2)];

    if head.len() == 2 && head.bytes().all(|byte| byte.is_ascii_alphabetic()) {
        Err(FormatError::UnknownCountry(head.to_owned()))
    } else {
        Err(FormatError::MissingCountry)
    }
}
