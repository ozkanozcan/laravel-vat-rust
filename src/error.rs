//! Typed errors for the online checks.

use crate::number::FormatError;
use crate::{Country, Service};

/// Result type used across the crate.
pub type Result<T, E = Error> = std::result::Result<T, E>;

/// Everything that can go wrong while checking a VAT number online.
///
/// An unregistered number is **not** an error: the check succeeds with `valid == false`. Errors
/// mean the question could not be answered. Use [`is_service_unavailable`](Self::is_service_unavailable)
/// to tell an outage from a bad request. No variant ever contains a client secret or token.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The number is malformed or has a wrong check digit, so no request was made (or the service
    /// itself reported invalid input).
    #[error("Invalid VAT number: {0}")]
    InvalidNumber(#[from] FormatError),
    /// The service cannot check numbers of this country (VIES does not know GB, CH or NO, HMRC
    /// only knows GB).
    #[error("{service} cannot check {country} VAT numbers.")]
    Unsupported {
        /// The country of the number.
        country: Country,
        /// The service that was asked.
        service: Service,
    },
    /// The service or the member state's database is down, overloaded or rate limiting. Try again
    /// later, or accept the number on the strength of the offline check.
    #[error("{service} is unavailable: {reason}")]
    ServiceUnavailable {
        /// The service that failed.
        service: Service,
        /// The service's error code or a short description.
        reason: String,
    },
    /// The service did not answer in time.
    #[error("{service} did not answer in time.")]
    Timeout {
        /// The service that timed out.
        service: Service,
    },
    /// The service refused the request: invalid requester data, a blocked IP address or VAT
    /// number, or an unexpected error code.
    #[error("{service} rejected the request: {reason}")]
    Rejected {
        /// The service that refused.
        service: Service,
        /// The service's error code.
        reason: String,
    },
    /// The OAuth credentials were refused or are missing (HMRC).
    #[error("{service} authentication failed: {reason}")]
    Authentication {
        /// The service that refused the credentials.
        service: Service,
        /// What went wrong, never the secret itself.
        reason: String,
    },
    /// The connection failed (DNS, TLS, reset). The URL is stripped from the underlying error.
    #[error("{service} request failed: {source}")]
    Transport {
        /// The service that was called.
        service: Service,
        /// The underlying error.
        #[source]
        source: reqwest::Error,
    },
    /// The service answered with something that is not the documented response.
    #[error("Unexpected {service} response: {reason}")]
    InvalidResponse {
        /// The service that answered.
        service: Service,
        /// What was wrong with the answer.
        reason: String,
    },
    /// The client is configured incorrectly, for example a missing HMRC client id.
    #[error("Invalid VAT configuration: {0}")]
    Config(String),
}

impl Error {
    /// Whether the service could not answer, as opposed to the request being wrong. A good moment
    /// to retry later or to fall back to the offline check.
    #[must_use]
    pub fn is_service_unavailable(&self) -> bool {
        matches!(
            self,
            Self::ServiceUnavailable { .. }
                | Self::Timeout { .. }
                | Self::Transport { .. }
                | Self::InvalidResponse { .. }
        )
    }

    /// Whether the number itself is the problem.
    #[must_use]
    pub fn is_invalid_number(&self) -> bool {
        matches!(self, Self::InvalidNumber(_))
    }

    pub(crate) fn transport(service: Service, error: reqwest::Error) -> Self {
        if error.is_timeout() {
            Self::Timeout { service }
        } else {
            Self::Transport {
                service,
                source: error.without_url(),
            }
        }
    }
}
