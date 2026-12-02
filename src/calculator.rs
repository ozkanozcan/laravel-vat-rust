//! Net, tax and gross amounts with exact decimal arithmetic. No floating point is involved.

use rust_decimal::{Decimal, RoundingStrategy};

/// A calculation was asked for with an impossible rate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("a VAT rate cannot be negative")]
pub struct NegativeRate;

/// Net, tax and gross of one amount.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Amounts {
    /// The amount without VAT.
    pub net: Decimal,
    /// The VAT.
    pub tax: Decimal,
    /// The amount with VAT, always `net + tax`.
    pub gross: Decimal,
    /// The rate used, as a percentage.
    pub rate: Decimal,
}

/// Computes [`Amounts`], rounding the tax once so that `net + tax == gross` holds exactly.
///
/// Amounts are [`Decimal`]s in the currency's major unit (`19.99`). For integer minor units use
/// `Decimal::new(1999, 2)` and `.mantissa()` after rescaling. Rounding defaults to two decimal
/// places, half away from zero (the usual invoice rule). Some countries round per invoice line,
/// some per invoice total: compute on the level your jurisdiction requires.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Calculator {
    scale: u32,
    strategy: RoundingStrategy,
}

impl Default for Calculator {
    fn default() -> Self {
        Self {
            scale: 2,
            strategy: RoundingStrategy::MidpointAwayFromZero,
        }
    }
}

impl Calculator {
    /// Two decimal places, half away from zero.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Round to `scale` decimal places (for example 0 for yen).
    #[must_use]
    pub fn scale(mut self, scale: u32) -> Self {
        self.scale = scale;
        self
    }

    /// Use another rounding strategy, such as banker's rounding.
    #[must_use]
    pub fn rounding(mut self, strategy: RoundingStrategy) -> Self {
        self.strategy = strategy;
        self
    }

    fn round(&self, value: Decimal) -> Decimal {
        value.round_dp_with_strategy(self.scale, self.strategy)
    }

    /// The tax on a net amount.
    ///
    /// # Errors
    ///
    /// [`NegativeRate`] when `rate` is below zero.
    pub fn tax_from_net(&self, net: Decimal, rate: Decimal) -> Result<Decimal, NegativeRate> {
        Ok(self.from_net(net, rate)?.tax)
    }

    /// Add VAT to a net amount.
    ///
    /// ```
    /// use laravel_vat::Calculator;
    /// use rust_decimal::Decimal;
    ///
    /// let amounts = Calculator::new().from_net(Decimal::new(10000, 2), Decimal::from(19)).unwrap();
    ///
    /// assert_eq!(amounts.tax.to_string(), "19.00");
    /// assert_eq!(amounts.gross.to_string(), "119.00");
    /// ```
    ///
    /// # Errors
    ///
    /// [`NegativeRate`] when `rate` is below zero.
    pub fn from_net(&self, net: Decimal, rate: Decimal) -> Result<Amounts, NegativeRate> {
        if rate.is_sign_negative() {
            return Err(NegativeRate);
        }

        let net = self.round(net);
        let tax = self.round(net * rate / Decimal::ONE_HUNDRED);

        Ok(Amounts {
            net,
            tax,
            gross: net + tax,
            rate,
        })
    }

    /// Take VAT out of a gross amount.
    ///
    /// ```
    /// use laravel_vat::Calculator;
    /// use rust_decimal::Decimal;
    ///
    /// let amounts = Calculator::new().from_gross(Decimal::new(11900, 2), Decimal::from(19)).unwrap();
    ///
    /// assert_eq!(amounts.net.to_string(), "100.00");
    /// assert_eq!(amounts.tax.to_string(), "19.00");
    /// ```
    ///
    /// # Errors
    ///
    /// [`NegativeRate`] when `rate` is below zero.
    pub fn from_gross(&self, gross: Decimal, rate: Decimal) -> Result<Amounts, NegativeRate> {
        if rate.is_sign_negative() {
            return Err(NegativeRate);
        }

        let gross = self.round(gross);
        let tax = self.round(gross * rate / (Decimal::ONE_HUNDRED + rate));

        Ok(Amounts {
            net: gross - tax,
            tax,
            gross,
            rate,
        })
    }
}
