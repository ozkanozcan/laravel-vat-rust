//! Rate lookups, the bundled data and the CSV parser.

use laravel_vat::rates::{self, RateTable, RatesError};
use laravel_vat::{Country, RatesError as ReExported};
use rust_decimal::Decimal;
use std::str::FromStr;

fn dec(text: &str) -> Decimal {
    Decimal::from_str(text).unwrap()
}

#[test]
fn every_country_has_rates_and_a_standard_rate() {
    let table = RateTable::bundled();

    assert_eq!(table.all().len(), Country::ALL.len());

    for country in Country::ALL {
        let rates = table.get(country).unwrap_or_else(|| panic!("no rates for {country}"));

        assert!(rates.standard > Decimal::ZERO, "{country}");
        assert!(rates.reduced.iter().all(|rate| *rate < rates.standard), "{country}");
    }
}

#[test]
fn the_data_version_is_an_iso_date() {
    let version = rates::data_version();

    assert_eq!(version.len(), 10, "{version}");
    assert_eq!(version.matches('-').count(), 2);
    assert!(version.starts_with("20"));
}

#[test]
fn known_rates_match_the_sources() {
    let rate = |country| rates::standard_rate(country).unwrap();

    assert_eq!(rate(Country::De), dec("19"));
    assert_eq!(rate(Country::Hu), dec("27"));
    assert_eq!(rate(Country::Lu), dec("17"));
    assert_eq!(rate(Country::Fi), dec("25.5"));
    assert_eq!(rate(Country::Ro), dec("21"));
    assert_eq!(rate(Country::Ee), dec("24"));
    assert_eq!(rate(Country::El), dec("24"));
    assert_eq!(rate(Country::Gb), dec("20"));
    assert_eq!(rate(Country::Xi), dec("20"));
    assert_eq!(rate(Country::Ch), dec("8.1"));
    assert_eq!(rate(Country::No), dec("25"));
}

#[test]
fn reduced_rates_are_sorted_and_special_rates_are_separate() {
    let france = rates::rates(Country::Fr).unwrap();

    assert_eq!(france.reduced, [dec("10"), dec("5.5")]);
    assert_eq!(france.super_reduced, Some(dec("2.1")));

    let germany = rates::rates(Country::De).unwrap();

    assert_eq!(germany.reduced, [dec("7")]);
    assert_eq!(germany.super_reduced, None);

    let denmark = rates::rates(Country::Dk).unwrap();

    assert!(denmark.reduced.is_empty());

    let belgium = rates::rates(Country::Be).unwrap();

    assert_eq!(belgium.parking, Some(dec("12")));

    let switzerland = rates::rates(Country::Ch).unwrap();

    assert_eq!(switzerland.reduced, [dec("3.8"), dec("2.6")]);
    assert!(rates::rates(Country::No).unwrap().reduced.contains(&dec("11.11")));
}

#[test]
fn a_custom_table_can_be_parsed_from_csv() {
    let table = RateTable::from_csv(
        "country,standard,reduced,super_reduced,parking,note\nDE,16,5,,,Temporary\nGR,24,6|13,4,,\n",
    )
    .unwrap();

    assert_eq!(table.get(Country::De).unwrap().standard, dec("16"));
    assert_eq!(table.get(Country::De).unwrap().note, "Temporary");
    assert_eq!(table.get(Country::El).unwrap().reduced, [dec("13"), dec("6")]);
    assert_eq!(table.get(Country::Fr), None);
}

#[test]
fn a_malformed_csv_names_the_line() {
    let header = "country,standard,reduced,super_reduced,parking,note\n";

    assert_eq!(
        RateTable::from_csv(&format!("{header}DE,19")),
        Err(RatesError::Columns(2))
    );
    assert_eq!(
        RateTable::from_csv(&format!("{header}XX,19,,,,")),
        Err(RatesError::Country(2, "XX".to_owned()))
    );
    assert_eq!(
        RateTable::from_csv(&format!("{header}\nDE,abc,,,,")),
        Err(ReExported::Rate(3, "abc".to_owned()))
    );
}
