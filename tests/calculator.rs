//! Exact decimal calculations and the reverse charge helper.

use laravel_vat::{Amounts, Calculator, Country, NegativeRate, Treatment, treatment};
use rust_decimal::{Decimal, RoundingStrategy};
use std::str::FromStr;

fn dec(text: &str) -> Decimal {
    Decimal::from_str(text).unwrap()
}

#[test]
fn net_to_gross_is_exact() {
    let amounts = Calculator::new().from_net(dec("100.00"), dec("19")).unwrap();

    assert_eq!(
        amounts,
        Amounts {
            net: dec("100.00"),
            tax: dec("19.00"),
            gross: dec("119.00"),
            rate: dec("19")
        }
    );
}

#[test]
fn gross_to_net_is_exact() {
    let amounts = Calculator::new().from_gross(dec("119.00"), dec("19")).unwrap();

    assert_eq!(amounts.net, dec("100.00"));
    assert_eq!(amounts.tax, dec("19.00"));
    assert_eq!(amounts.gross, dec("119.00"));
}

#[test]
fn small_and_huge_amounts_stay_exact() {
    let calculator = Calculator::new();
    let amounts = calculator.from_net(dec("0.10"), dec("20")).unwrap();

    assert_eq!(amounts.tax, dec("0.02"));
    assert_eq!(amounts.gross, dec("0.12"));

    // 314814811981.47975 rounds half away from zero.
    let amounts = calculator.from_net(dec("1234567890123.45"), dec("25.5")).unwrap();

    assert_eq!(amounts.tax, dec("314814811981.48"));
    assert_eq!(amounts.gross, dec("1549382702104.93"));
}

#[test]
fn net_plus_tax_is_always_gross_in_both_directions() {
    let calculator = Calculator::new();

    for cents in [1_i64, 7, 99, 100, 1_999, 33_333, 123_457] {
        for rate in ["0", "5", "5.5", "7", "9.5", "19", "20", "25.5", "27"] {
            let from_net = calculator.from_net(Decimal::new(cents, 2), dec(rate)).unwrap();
            let from_gross = calculator.from_gross(Decimal::new(cents, 2), dec(rate)).unwrap();

            assert_eq!(from_net.net + from_net.tax, from_net.gross, "{cents} {rate}");
            assert_eq!(from_gross.net + from_gross.tax, from_gross.gross, "{cents} {rate}");
            assert_eq!(from_gross.gross, Decimal::new(cents, 2));
        }
    }
}

#[test]
fn gross_rounding_assigns_the_cent_to_the_tax() {
    // 10.00 gross at 7 % : 0.654... tax.
    let amounts = Calculator::new().from_gross(dec("10.00"), dec("7")).unwrap();

    assert_eq!(amounts.tax, dec("0.65"));
    assert_eq!(amounts.net, dec("9.35"));
}

#[test]
fn rounding_mode_and_scale_are_configurable() {
    let away = Calculator::new().from_net(dec("0.50"), dec("25")).unwrap();
    let even = Calculator::new()
        .rounding(RoundingStrategy::MidpointNearestEven)
        .from_net(dec("0.50"), dec("25"))
        .unwrap();

    assert_eq!(away.tax, dec("0.13"));
    assert_eq!(even.tax, dec("0.12"));

    let yen = Calculator::new().scale(0).from_net(dec("1000"), dec("10")).unwrap();

    assert_eq!(yen.tax, dec("100"));
}

#[test]
fn negative_amounts_are_credit_notes_and_negative_rates_are_refused() {
    let credit = Calculator::new().from_net(dec("-100.00"), dec("19")).unwrap();

    assert_eq!(credit.tax, dec("-19.00"));
    assert_eq!(credit.gross, dec("-119.00"));
    assert_eq!(Calculator::new().from_net(dec("1"), dec("-1")), Err(NegativeRate));
    assert_eq!(Calculator::new().from_gross(dec("1"), dec("-1")), Err(NegativeRate));
    assert_eq!(
        Calculator::new().tax_from_net(dec("200"), dec("5")).unwrap(),
        dec("10.00")
    );
}

#[test]
fn rates_from_the_table_feed_the_calculator() {
    let rate = laravel_vat::rates::standard_rate(Country::Fi).unwrap();
    let amounts = Calculator::new().from_net(dec("100"), rate).unwrap();

    assert_eq!(amounts.gross, dec("125.50"));
}

#[test]
fn same_country_sales_are_domestic() {
    assert_eq!(treatment(Country::De, Country::De, true), Treatment::Domestic);
    assert_eq!(treatment(Country::De, Country::De, false), Treatment::Domestic);
    assert_eq!(treatment(Country::Ch, Country::Ch, false), Treatment::Domestic);
}

#[test]
fn a_business_with_a_valid_number_in_another_eu_country_reverse_charges() {
    assert_eq!(treatment(Country::De, Country::Fr, true), Treatment::ReverseCharge);
    assert_eq!(treatment(Country::El, Country::Es, true), Treatment::ReverseCharge);
    // Northern Ireland counts as part of the EU VAT area in this helper.
    assert_eq!(treatment(Country::De, Country::Xi, true), Treatment::ReverseCharge);
    // A non-EU seller to an EU business.
    assert_eq!(treatment(Country::Gb, Country::De, true), Treatment::ReverseCharge);
}

#[test]
fn a_consumer_in_another_eu_country_pays_the_destination_rate() {
    let sale = treatment(Country::De, Country::Fr, false);

    assert_eq!(sale, Treatment::Destination);
    assert_eq!(sale.tax_country(Country::De, Country::Fr), Some(Country::Fr));
    assert_eq!(sale.standard_rate(Country::De, Country::Fr), dec("20"));
    assert!(sale.charges_vat());
}

#[test]
fn exports_and_non_eu_pairs_are_outside_the_scope() {
    assert_eq!(treatment(Country::De, Country::Ch, true), Treatment::OutsideScope);
    assert_eq!(treatment(Country::De, Country::Gb, false), Treatment::OutsideScope);
    assert_eq!(treatment(Country::Ch, Country::No, true), Treatment::OutsideScope);
    assert_eq!(
        treatment(Country::De, Country::No, true).standard_rate(Country::De, Country::No),
        Decimal::ZERO
    );
}

#[test]
fn the_invoice_rate_follows_the_treatment() {
    let domestic = treatment(Country::De, Country::De, false);
    let reverse = treatment(Country::De, Country::Fr, true);

    assert_eq!(domestic.standard_rate(Country::De, Country::De), dec("19"));
    assert_eq!(reverse.standard_rate(Country::De, Country::Fr), Decimal::ZERO);
    assert!(!reverse.charges_vat());
    assert_eq!(reverse.tax_country(Country::De, Country::Fr), None);
}
