//! Offline validation: normalization, formats and check digits for every supported country.
//!
//! The valid numbers are published examples (the python-stdnum and ibericode/vat test suites, the
//! Commission's and national documentation) or numbers built from the documented algorithms. They
//! are not looked up anywhere.

use laravel_vat::{Country, FormatError, Level, VatNumber, normalize, validate, validate_format};

/// `(prefixed number, country)`
const VALID: &[(&str, Country)] = &[
    ("ATU13585627", Country::At),
    ("BE0428759497", Country::Be),
    ("BG175074752", Country::Bg),
    ("BG7523169263", Country::Bg),
    ("BG8032056031", Country::Bg),
    ("CY10259033P", Country::Cy),
    ("CZ25123891", Country::Cz),
    ("CZ640903926", Country::Cz),
    ("CZ7103192745", Country::Cz),
    ("DE136695976", Country::De),
    ("DK13585628", Country::Dk),
    ("EE100931558", Country::Ee),
    ("EL094259216", Country::El),
    ("ES54362315K", Country::Es),
    ("ESB58378431", Country::Es),
    ("ESX2482300W", Country::Es),
    ("FI20774740", Country::Fi),
    ("FR40303265045", Country::Fr),
    ("HR33392005961", Country::Hr),
    ("HU12892312", Country::Hu),
    ("IE6433435F", Country::Ie),
    ("IE8D79739I", Country::Ie),
    ("IT00743110157", Country::It),
    ("LT119511515", Country::Lt),
    ("LU15027442", Country::Lu),
    ("LV40003521600", Country::Lv),
    ("LV16117519997", Country::Lv),
    ("MT11679112", Country::Mt),
    ("NL004495445B01", Country::Nl),
    ("NL000099998B57", Country::Nl),
    ("PL8567346215", Country::Pl),
    ("PT501964843", Country::Pt),
    ("RO18547290", Country::Ro),
    ("SE556188840401", Country::Se),
    ("SI50223054", Country::Si),
    ("SK2022749619", Country::Sk),
    ("GB980780684", Country::Gb),
    ("XI980780684", Country::Xi),
    ("CHE116281710MWST", Country::Ch),
    ("NO923609016MVA", Country::No),
];

#[test]
fn every_published_example_is_valid() {
    for (text, country) in VALID {
        let number = validate(text).unwrap_or_else(|error| panic!("{text}: {error}"));

        assert_eq!(number.country(), *country, "{text}");
    }
}

#[test]
fn every_country_has_a_valid_example() {
    for country in Country::ALL {
        assert!(
            VALID.iter().any(|(_, valid)| *valid == country),
            "no example for {country}"
        );
    }
}

#[test]
fn a_changed_check_digit_is_rejected_for_every_example() {
    // Bump the last digit by one (mod 10). Numbers whose last characters are not the check digit
    // are handled below.
    for (text, country) in VALID {
        let skip = matches!(
            country,
            Country::Ch | Country::No | Country::Nl | Country::Se | Country::Cy | Country::Es | Country::Ie
        ) || (*country == Country::Lv && text.starts_with("LV1"))
            || (*country == Country::Bg && text.len() == 12)
            || (*country == Country::Cz && text.len() == 12);

        if skip {
            continue;
        }

        let mut digits: Vec<char> = text.chars().collect();
        let last = digits.len() - 1;
        let digit = digits[last].to_digit(10).unwrap_or(0);

        digits[last] = char::from_digit((digit + 1) % 10, 10).unwrap_or('0');

        let broken: String = digits.into_iter().collect();

        assert!(validate(&broken).is_err(), "{broken} should fail");
    }
}

#[test]
fn check_digit_failures_are_typed_and_format_only_ignores_them() {
    assert_eq!(validate("DE136695977"), Err(FormatError::Checksum(Country::De)));
    assert_eq!(validate("CHE116281711MWST"), Err(FormatError::Checksum(Country::Ch)));
    assert_eq!(validate("NO923609017MVA"), Err(FormatError::Checksum(Country::No)));
    assert_eq!(validate("ESB58378432"), Err(FormatError::Checksum(Country::Es)));
    assert_eq!(validate("IE6433435G"), Err(FormatError::Checksum(Country::Ie)));
    assert_eq!(validate("CY10259033Q"), Err(FormatError::Checksum(Country::Cy)));
    assert_eq!(validate("NL004495446B01"), Err(FormatError::Checksum(Country::Nl)));
    assert_eq!(validate("SE556188840501"), Err(FormatError::Checksum(Country::Se)));

    assert!(validate_format("DE136695977", None).is_ok());
    assert!(validate_format("CHE116281711MWST", None).is_ok());
}

#[test]
fn malformed_numbers_fail_the_format_check_too() {
    for text in [
        "DE12345678",
        "DE1366959760",
        "DEABCDEFGHI",
        "DE036695976",
        "AT13585627",
        "BE2428759497",
        "FR4030326504",
        "NL004495445A01",
        "NL004495445B00",
        "PL856734621",
        "SE556188840402",
        "IT00743111300",
        "SK0022749619",
        "GBGD500",
        "GBHA499",
        "CHE11628171MWST",
        "NO92360901MVA",
        "LT119511525",
        "CY12259033P",
    ] {
        assert!(
            matches!(validate_format(text, None), Err(FormatError::Malformed(_))),
            "{text}: {:?}",
            validate_format(text, None)
        );
    }
}

#[test]
fn normalization_strips_separators_and_case() {
    assert_eq!(normalize(" de 136.695-976 "), "DE136695976");
    assert_eq!(normalize("CHE-116.281.710 MWST"), "CHE116281710MWST");
    assert_eq!(normalize("NL 0044.95.445/B01"), "NL004495445B01");

    for text in [
        "de136695976",
        "DE 136 695 976",
        "DE-136.695.976",
        "  DE136695976  ",
        "de.136.695.976",
    ] {
        let number = VatNumber::parse(text).unwrap();

        assert_eq!(number.to_string(), "DE136695976", "{text}");
    }
}

#[test]
fn greece_is_el_and_gr_is_accepted() {
    let from_gr = VatNumber::parse("GR094259216").unwrap();
    let from_el = VatNumber::parse("EL 094 259 216").unwrap();

    assert_eq!(from_gr, from_el);
    assert_eq!(from_gr.country(), Country::El);
    assert_eq!(from_gr.to_string(), "EL094259216");
    assert_eq!(from_gr.vies_parts(), ("EL", "094259216"));
    assert_eq!(Country::El.iso_code(), "GR");
    assert_eq!(Country::from_code("gr"), Some(Country::El));
    assert_eq!(Country::from_code("EL"), Some(Country::El));
    assert_eq!(Country::from_code("uk"), Some(Country::Gb));
}

#[test]
fn greek_and_belgian_numbers_without_the_leading_zero_are_padded() {
    assert_eq!(VatNumber::parse("EL94259216").unwrap().number(), "094259216");
    assert_eq!(VatNumber::parse("BE428759497").unwrap().number(), "0428759497");
}

#[test]
fn a_default_country_fills_in_a_missing_prefix() {
    assert_eq!(
        VatNumber::parse_for("136 695 976", Country::De).unwrap().to_string(),
        "DE136695976"
    );
    assert_eq!(
        VatNumber::parse_for("94259216", Country::El).unwrap().to_string(),
        "EL094259216"
    );
    assert_eq!(
        VatNumber::parse_for("B58378431", Country::Es).unwrap().to_string(),
        "ESB58378431"
    );
    assert_eq!(
        VatNumber::parse_for("6433435F", Country::Ie).unwrap().to_string(),
        "IE6433435F"
    );

    // An explicit prefix wins over the default.
    assert_eq!(
        VatNumber::parse_for("FR40303265045", Country::De).unwrap().country(),
        Country::Fr
    );

    assert_eq!(VatNumber::parse("136695976"), Err(FormatError::MissingCountry));
    assert_eq!(
        VatNumber::parse("QQ136695976"),
        Err(FormatError::UnknownCountry("QQ".to_owned()))
    );
    assert_eq!(VatNumber::parse(" . "), Err(FormatError::Empty));
    assert_eq!(
        VatNumber::parse_with("136695976", Some(Country::De), Level::Format)
            .unwrap()
            .country(),
        Country::De
    );
}

#[test]
fn switzerland_accepts_every_language_suffix_and_the_official_format() {
    for text in [
        "CHE-116.281.710 MWST",
        "CHE-116.281.710 TVA",
        "CHE-116.281.710 IVA",
        "che116281710",
        "CH 116281710",
    ] {
        let number = VatNumber::parse(text).unwrap();

        assert_eq!(number.country(), Country::Ch, "{text}");
        assert_eq!(number.number(), "116281710", "{text}");
    }

    let number = VatNumber::parse("CHE116281710MWST").unwrap();

    assert_eq!(number.formatted(), "CHE-116.281.710 MWST");
    assert_eq!(number.compact(), "CHE116281710MWST");
}

#[test]
fn norway_accepts_the_mva_suffix_and_spaces() {
    let number = VatNumber::parse("NO 923 609 016 MVA").unwrap();

    assert_eq!(number.number(), "923609016");
    assert_eq!(number.formatted(), "NO 923 609 016 MVA");
    assert_eq!(VatNumber::parse("NO923609016").unwrap(), number);
}

#[test]
fn united_kingdom_numbers_cover_nine_and_twelve_digits_and_special_prefixes() {
    // The newer check (sum + 55) and the older one (sum) both pass.
    assert!(validate("GB980780684").is_ok());
    assert!(validate("GB980780684123").is_ok());
    assert!(validate("GB 980 7806 84 000").is_ok());
    assert_eq!(validate("GB980780685"), Err(FormatError::Checksum(Country::Gb)));
    assert!(validate("GBGD001").is_ok());
    assert!(validate("GBHA599").is_ok());
    assert!(validate("XIGD499").is_ok());
    assert_eq!(validate("GBGD500"), Err(FormatError::Malformed(Country::Gb)));
}

#[test]
fn the_dutch_sole_proprietor_format_uses_the_mod_97_check() {
    // NL + 9 digits + B + 2 digits, valid by mod 97 although the 11-test fails.
    let digits = "123456789";
    let found = (1_u32..=99).find(|suffix| {
        let candidate = format!("NL{digits}B{suffix:02}");

        validate(&candidate).is_ok()
    });

    // Exactly one two-digit suffix satisfies mod 97 for a given base, or none passes the format.
    assert!(found.is_some());
    assert!(validate("NL123456782B90").is_ok());
}

#[test]
fn french_numbers_with_letters_in_the_key_follow_the_alphabet_rule() {
    // Build a number with a letter key from the documented formula and check it validates.
    let alphabet = "0123456789ABCDEFGHJKLMNPQRSTUVWXYZ";
    let siren: i64 = 404_833_048;
    let mut accepted = 0;

    for first in alphabet.chars().filter(char::is_ascii_alphabetic) {
        for second in alphabet.chars() {
            let candidate = format!("FR{first}{second}{siren:09}");

            if validate(&candidate).is_ok() {
                accepted += 1;
            }
        }
    }

    // About one key in eleven is right for a given SIREN.
    assert!(accepted > 0);
    assert!(accepted < 100);
}

#[test]
fn italian_province_codes_are_checked() {
    assert!(validate("IT00743110157").is_ok());
    assert!(matches!(
        validate_format("IT00743111300", None),
        Err(FormatError::Malformed(_))
    ));
}

#[test]
fn spanish_number_types_are_told_apart() {
    // DNI, NIE, a CIF with a digit control and a CIF with a letter control.
    assert!(validate("ES12345678Z").is_ok());
    assert!(validate("ESX1234567L").is_ok());
    assert!(validate("ESA58818501").is_ok());
    assert!(validate("ESQ2826000H").is_ok());
    assert!(validate("ES12345678A").is_err());
}
