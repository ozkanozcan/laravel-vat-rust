use std::fmt;

use serde::{Deserialize, Serialize};

use crate::number::{FormatError, VatNumber};

/// The online service that produced an answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Service {
    /// The European Commission's VAT Information Exchange System.
    Vies,
    /// HMRC's "Check a UK VAT number" API.
    Hmrc,
}

impl fmt::Display for Service {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Vies => "VIES",
            Self::Hmrc => "HMRC",
        })
    }
}

/// How well a trader detail you sent matches the record (VIES approximate matching).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Match {
    /// The detail matches.
    Valid,
    /// The detail does not match.
    Invalid,
    /// The member state does not support or did not process this check.
    NotProcessed,
}

impl Match {
    pub(crate) fn from_code(code: &str) -> Option<Self> {
        match code {
            "VALID" => Some(Self::Valid),
            "INVALID" => Some(Self::Invalid),
            "NOT_PROCESSED" => Some(Self::NotProcessed),
            _ => None,
        }
    }
}

/// The trader details VIES echoes back and how they matched the ones you sent.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TraderMatch {
    /// The name on record, when the member state shares it.
    pub name: Option<String>,
    /// Whether the name you sent matches.
    pub name_match: Option<Match>,
    /// The street on record.
    pub street: Option<String>,
    /// Whether the street you sent matches.
    pub street_match: Option<Match>,
    /// The postal code on record.
    pub postal_code: Option<String>,
    /// Whether the postal code you sent matches.
    pub postal_code_match: Option<Match>,
    /// The city on record.
    pub city: Option<String>,
    /// Whether the city you sent matches.
    pub city_match: Option<Match>,
    /// The company type on record.
    pub company_type: Option<String>,
    /// Whether the company type you sent matches.
    pub company_type_match: Option<Match>,
}

/// The answer of an online check.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VatCheck {
    /// The number that was checked.
    pub vat_number: VatNumber,
    /// Whether the number is registered. `false` is an answer, not an error.
    pub valid: bool,
    /// The registered name, when the member state shares it.
    pub name: Option<String>,
    /// The registered address, when the member state shares it.
    pub address: Option<String>,
    /// The consultation (VIES `requestIdentifier`) or HMRC reference number, proof of the check.
    /// Only present when a requester VAT number was sent.
    pub consultation_number: Option<String>,
    /// When the service answered, as the service wrote it (ISO 8601).
    pub checked_at: Option<String>,
    /// The approximate matching result, when trader details were sent to VIES.
    pub trader: Option<TraderMatch>,
    /// The service that answered.
    pub source: Service,
}

impl Serialize for VatNumber {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.compact())
    }
}

impl<'de> Deserialize<'de> for VatNumber {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;

        VatNumber::parse_format(&text, None).map_err(|error: FormatError| serde::de::Error::custom(error))
    }
}
