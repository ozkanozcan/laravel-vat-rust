//! The VAT treatment of a B2B or B2C sale across borders.
//!
//! This is a simplification for quick decisions and display, **not tax advice**. It assumes the
//! place of supply is the buyer's country for services and distance sales (the destination
//! principle, as with the One Stop Shop), ignores thresholds, special schemes, exemptions, goods
//! that are not moved and place-of-supply exceptions, and treats Northern Ireland like an EU
//! member state. Check the rules for your products with a tax advisor.

use rust_decimal::Decimal;

use crate::country::Country;
use crate::rates::standard_rate;

/// How VAT applies to a sale.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Treatment {
    /// Seller and buyer are in the same country: charge the seller's VAT.
    Domestic,
    /// A business with a valid VAT number buys across a border into the EU area: no VAT on the
    /// invoice, the buyer accounts for it (invoice note "Reverse charge").
    ReverseCharge,
    /// A consumer buys across a border into the EU area: charge the VAT of the buyer's country
    /// (destination principle, for example through the One Stop Shop).
    Destination,
    /// The sale leaves the EU VAT area, or neither party is in it: no EU VAT is charged.
    OutsideScope,
}

impl Treatment {
    /// The country whose VAT rate applies, if VAT is charged at all.
    #[must_use]
    pub fn tax_country(self, seller: Country, buyer: Country) -> Option<Country> {
        match self {
            Self::Domestic => Some(seller),
            Self::Destination => Some(buyer),
            Self::ReverseCharge | Self::OutsideScope => None,
        }
    }

    /// Whether the invoice carries VAT.
    #[must_use]
    pub fn charges_vat(self) -> bool {
        matches!(self, Self::Domestic | Self::Destination)
    }

    /// The standard rate to put on the invoice, as a percentage: zero when no VAT is charged.
    #[must_use]
    pub fn standard_rate(self, seller: Country, buyer: Country) -> Decimal {
        self.tax_country(seller, buyer)
            .and_then(standard_rate)
            .unwrap_or(Decimal::ZERO)
    }
}

/// The EU VAT area for this helper: member states plus Northern Ireland.
fn in_vat_area(country: Country) -> bool {
    country.in_vies()
}

/// Decide the treatment of a sale from `seller` to `buyer`.
///
/// `buyer_is_business` must mean "the buyer gave a VAT number that you validated", for example with
/// the VIES check. A consumer, or a business without a valid number, is `false`.
///
/// ```
/// use laravel_vat::{Country, Treatment, treatment};
///
/// assert_eq!(treatment(Country::De, Country::Fr, true), Treatment::ReverseCharge);
/// assert_eq!(treatment(Country::De, Country::Fr, false), Treatment::Destination);
/// assert_eq!(treatment(Country::De, Country::De, true), Treatment::Domestic);
/// assert_eq!(treatment(Country::De, Country::Ch, true), Treatment::OutsideScope);
/// ```
#[must_use]
pub fn treatment(seller: Country, buyer: Country, buyer_is_business: bool) -> Treatment {
    if seller == buyer {
        return Treatment::Domestic;
    }

    if !in_vat_area(seller) && !in_vat_area(buyer) {
        return Treatment::OutsideScope;
    }

    if in_vat_area(seller) && !in_vat_area(buyer) {
        return Treatment::OutsideScope;
    }

    if buyer_is_business {
        Treatment::ReverseCharge
    } else {
        Treatment::Destination
    }
}
